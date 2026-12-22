#!/usr/bin/env node
// Turns the pinned GameSystems car models (assets/imported/vehicles/<id>.glb, 0.5-4 MB, 8 000-34 000 triangles) into
// low-poly cars for this game: assets/cars/<id>.json (a few hundred triangles, wheels, tuning) and <id>.png (a 128 x 128 skin).
//
//   node tools/convert-cars.mjs [--preview <dir>]
//
// How: the hull is a loft. Cross sections are taken where the roof line bends and round the wheel arches; each section's points
// are ray casts from outside onto the original model. The skin is the original model drawn flat from the side, above, front and
// back into one small image, so windows, lamps and shut lines land where the real ones are. It is all CPU work and deterministic.
// Skin alpha is a code, not opacity: 255 plain, 128 body paint (tinted per car), 64 head lamp, 32 tail lamp.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { readGlb } from './lib/glb.mjs';
import { encodePng } from './lib/png.mjs';

const ROOT = resolve(fileURLToPath(new URL('../', import.meta.url)));
const lock = JSON.parse(readFileSync(join(ROOT, 'assets.lock.json'), 'utf8'));
const SIZE = 128, SS = 3;
/** The skin's regions in texels: x, y, width, height. */
const REGION = { side: [0, 0, 128, 42], top: [0, 42, 128, 42], front: [0, 84, 64, 44], back: [64, 84, 64, 44] };

// ---- materials -> skin classes ------------------------------------------------------------------------------------------
const CLASS = { paint: [232, 232, 232, 128], skin: [214, 216, 212, 255], glass: [42, 54, 70, 255], trim: [30, 31, 35, 255], metal: [150, 154, 158, 255],
  head: [246, 240, 214, 64], tail: [186, 26, 24, 32], amber: [226, 132, 34, 255], plate: [222, 222, 210, 255] };
function classOf(material, path) {
  if (/Lamp_Head|Lamp_DRL|Lamp_Reverse/.test(path)) return 'head';
  if (/Lamp_Tail|Lamp_Brake/.test(path)) return 'tail';
  if (/Lamp_Indicator/.test(path)) return /_R[LR]/.test(path) ? 'tail' : 'amber';
  if (/^Paint$/.test(material)) return 'paint';
  if (/Box_Skin/.test(material)) return 'skin';
  if (/Glass|Mirror_Glass/.test(material)) return 'glass';
  if (/Plate/.test(material)) return 'plate';
  if (/Lens_Red|LED_(Tail|Red|Brake)/.test(material)) return 'tail';
  if (/Lens_Clear|LED_(Head|DRL|White|Reverse)|Projector|Reflector/.test(material)) return 'head';
  if (/Amber|Indicator/.test(material)) return 'amber';
  if (/Chrome|Metal|Alloy|Alu|Steel|Bright/.test(material)) return 'metal';
  return 'trim';
}

const sub = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const unit = a => { const l = Math.hypot(...a) || 1; return a.map(v => v / l); };
const lerp = (a, b, t) => a + (b - a) * t;

/** Distance along `dir` to the first triangle, or Infinity. */
function cast(triangles, origin, dir) {
  let best = Infinity;
  for (const t of triangles) {
    const h = cross(dir, t.e2), det = dot(t.e1, h);
    if (Math.abs(det) < 1e-9) continue;
    const s = sub(origin, t.p[0]), u = dot(s, h) / det;
    if (u < 0 || u > 1) continue;
    const q = cross(s, t.e1), v = dot(dir, q) / det;
    if (v < 0 || u + v > 1) continue;
    const d = dot(t.e2, q) / det;
    if (d > 0 && d < best) best = d;
  }
  return best;
}

/** Draws triangles flat into a w x h buffer: `project` gives [column, row, depth] with the smallest depth in front. */
function raster(triangles, w, h, project, put) {
  const depth = new Float64Array(w * h).fill(Infinity);
  for (const t of triangles) {
    const [a, b, c] = t.p.map(project);
    const area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if (Math.abs(area) < 1e-9) continue;
    const x0 = Math.max(0, Math.floor(Math.min(a[0], b[0], c[0]))), x1 = Math.min(w - 1, Math.ceil(Math.max(a[0], b[0], c[0])));
    const y0 = Math.max(0, Math.floor(Math.min(a[1], b[1], c[1]))), y1 = Math.min(h - 1, Math.ceil(Math.max(a[1], b[1], c[1])));
    for (let y = y0; y <= y1; y++) for (let x = x0; x <= x1; x++) {
      const px = x + 0.5, py = y + 0.5;
      const u = ((b[0] - px) * (c[1] - py) - (b[1] - py) * (c[0] - px)) / area, v = ((c[0] - px) * (a[1] - py) - (c[1] - py) * (a[0] - px)) / area;
      if (u < 0 || v < 0 || u + v > 1) continue;
      const d = u * a[2] + v * b[2] + (1 - u - v) * c[2], i = y * w + x;
      if (d < depth[i]) { depth[i] = d; put(i, t, u, v); }
    }
  }
  return depth;
}

/** Ramer-Douglas-Peucker on [z, y] points. */
function simplify(points, tolerance) {
  if (points.length < 3) return points;
  const [a, b] = [points[0], points.at(-1)], len = Math.hypot(b[0] - a[0], b[1] - a[1]);
  let worst = 0, at = 0;
  points.forEach((p, i) => { const d = Math.abs((b[0] - a[0]) * (a[1] - p[1]) - (a[0] - p[0]) * (b[1] - a[1])) / len; if (d > worst) { worst = d; at = i; } });
  return worst <= tolerance ? [a, b] : [...simplify(points.slice(0, at + 1), tolerance).slice(0, -1), ...simplify(points.slice(at), tolerance)];
}

function convert(id, source, data) {
  const { triangles: all, nodes } = readGlb(source);
  const isWheel = path => /\/(Wheel|Steer|Tire)_/.test(path);
  const body = all.filter(t => !isWheel(t.path) && !/cargo_volume/i.test(t.material) && !/CargoVolume/.test(t.path));
  for (const t of body) { t.e1 = sub(t.p[1], t.p[0]); t.e2 = sub(t.p[2], t.p[0]); t.cls = classOf(t.material, t.path); }
  // The hull is cast without the mirrors: they are thin and would dent it.
  const shell = body.filter(t => !/Mirror/i.test(t.path + t.material));
  const range = axis => shell.reduce(([lo, hi], t) => [Math.min(lo, ...t.p.map(p => p[axis])), Math.max(hi, ...t.p.map(p => p[axis]))], [Infinity, -Infinity]);
  const [xl, xh] = range(0), [yl, yh] = range(1), [zl, zh] = range(2);
  const half = Math.max(-xl, xh), belly = Math.max(yl, 0.16);
  const wheels = ['FL', 'FR', 'RL', 'RR'].map(k => nodes.get(`Steer_${k}`));
  const radius = data.wheelRadiusM, front = (wheels[0][2] + wheels[1][2]) / 2, rear = (wheels[2][2] + wheels[3][2]) / 2, axle = wheels[0][1];

  // ---- sections
  const topAt = z => { let y = 0; for (const x of [0, 0.25]) { const d = cast(shell, [x + 0.013, 10, z], [0, -1, 0]); if (d < 10) y = Math.max(y, 10 - d); } return y; };
  const roof = [];
  for (let i = 0; i <= 60; i++) { const z = lerp(zl + 0.03, zh - 0.03, i / 60), y = topAt(z); if (y > 0) roof.push([z, y]); }
  const arch = radius * 1.17;
  const fixed = [front, rear].flatMap(z => [z - arch, z - arch * 0.62, z + arch * 0.62, z + arch]);
  let stations = [zl + 0.02, zl + 0.16, zh - 0.16, zh - 0.02, ...fixed].filter(z => z >= zl + 0.02 && z <= zh - 0.02);
  for (const [z] of simplify(roof, 0.035)) if (stations.every(s => Math.abs(s - z) > 0.13)) stations.push(z);
  stations.sort((a, b) => a - b);
  for (let i = 0; i + 1 < stations.length; i++) if (stations[i + 1] - stations[i] > 0.75) stations.splice(i + 1, 0, (stations[i] + stations[i + 1]) / 2);
  const angles = [-62, -28, 4, 28, 48, 66, 90].map(a => a * Math.PI / 180);
  const inArch = z => [front, rear].some(c => Math.abs(z - c) < arch * 0.8);
  const archTop = axle + radius * 1.13;
  const rings = stations.map(z => {
    const high = topAt(z) || lerp(belly, yh, 0.5), yc = lerp(belly, high, 0.42);
    let ring = angles.map((angle, k) => {
      if (k === angles.length - 1) return [0, high];
      const flat = unit([Math.cos(angle) * half, Math.sin(angle) * (angle > 0 ? high - yc : (yc - belly) * 1.15), 0]);
      // The median of three casts, on either side: a shut line or a door handle must not dent the hull.
      const found = [-0.05, 0, 0.05].flatMap(dz => [1, -1].map(side => {
        const dir = [flat[0] * side, flat[1], 0], d = cast(shell, [dir[0] * 6, yc + dir[1] * 6, z + dz], dir.map(v => -v));
        return d < 6 ? 6 - d : null;
      })).filter(d => d !== null && d > 0.12).sort((a, b) => b - a);
      const reach = found.length ? found[Math.floor(found.length / 3)] : 0.3;
      return [flat[0] * reach, Math.max(belly, yc + flat[1] * reach)];
    });
    return { z, high, ring };
  });
  // The lower side stays flush over the wheel wells (the casts fall into them) and rises over the wheels.
  const widest = Math.max(...rings.map(r => r.ring[2][0]));
  rings.forEach((r, i) => {
    const near = [rings[i - 1], rings[i + 1]].filter(Boolean);
    for (let k = 0; k < 4; k++) { const typical = Math.max(...near.map(n => n.ring[k][0])); if (r.ring[k][0] < typical * 0.9) r.ring[k][0] = Math.min(widest, typical) * 0.985; }
    const wheelZone = [front, rear].some(c => Math.abs(r.z - c) < arch * 1.05);
    if (wheelZone) { for (let k = 0; k < 3; k++) r.ring[k][0] = Math.max(r.ring[k][0], widest * 0.965); r.ring[0][1] = r.ring[1][1] > belly ? belly : r.ring[0][1]; }
    if (inArch(r.z)) for (let k = 0; k < 4; k++) r.ring[k][1] = Math.min(Math.max(r.ring[k][1], archTop + k * 0.012), Math.min(r.ring[4][1], r.high) - 0.02 * (4 - k));
  });

  // ---- skin
  const u0 = zl, u1 = zh, flipU = z => (z - u0) / (u1 - u0);
  const views = {
    side: p => [flipU(p[2]), 1 - (p[1] - yl) / (yh - yl), -p[0]],
    top: p => [flipU(p[2]), 0.5 + p[0] / (2 * half), -p[1]],
    front: p => [0.5 + p[0] / (2 * half), 1 - (p[1] - yl) / (yh - yl), -p[2]],
    back: p => [0.5 + p[0] / (2 * half), 1 - (p[1] - yl) / (yh - yl), p[2]],
  };
  // The lining of the cabin comes through the roof where the original was made coarser: it is not seen from outside.
  const outside = body.filter(t => !/^(Interior|Headliner|Carpet|Seat)/.test(t.material));
  const skin = new Uint8Array(SIZE * SIZE * 4);
  for (const [name, view] of Object.entries(views)) {
    const [rx, ry, rw, rh] = REGION[name], w = rw * SS, h = rh * SS, hit = new Array(w * h).fill(null);
    const depth = raster(outside, w, h, p => { const [u, v, d] = view(p); return [u * w, v * h, d]; }, (i, t) => { hit[i] = t.cls; });
    const cells = [];
    for (let y = 0; y < rh; y++) for (let x = 0; x < rw; x++) {
      const votes = {}; let line = 0, n = 0;
      for (let sy = 0; sy < SS; sy++) for (let sx = 0; sx < SS; sx++) {
        const cx = x * SS + sx, cy = y * SS + sy, i = cy * w + cx;
        if (!hit[i]) continue;
        n++;
        // Lamps and plates are small: they count more, so they survive in a skin this coarse.
        votes[hit[i]] = (votes[hit[i]] ?? 0) + (['head', 'tail', 'amber', 'plate'].includes(hit[i]) ? 1.7 : 1);
        for (const [ox, oy] of [[1, 0], [0, 1]]) { const j = (cy + oy) * w + cx + ox; if (cx + ox < w && cy + oy < h && hit[j] && Math.abs(depth[j] - depth[i]) > 0.018) line++; }
      }
      const best = Object.entries(votes).sort((a, b) => b[1] - a[1])[0]?.[0];
      if (!best || n < 2) { cells.push(null); continue; }
      const c = [...CLASS[best]];
      if (best === 'paint' && line >= 3) for (let k = 0; k < 3; k++) c[k] = Math.round(c[k] * 0.62);
      if (best === 'glass' && (x + y * 2) % 23 < 4 && name !== 'top') for (let k = 0; k < 3; k++) c[k] += 34; // a glint
      cells.push(c);
    }
    for (let pass = 0; pass < 24; pass++) {
      const before = [...cells];
      for (let y = 0; y < rh; y++) for (let x = 0; x < rw; x++) if (!before[y * rw + x]) {
        for (const [ox, oy] of [[-1, 0], [1, 0], [0, -1], [0, 1]]) { const nx = x + ox, ny = y + oy; if (nx >= 0 && ny >= 0 && nx < rw && ny < rh && before[ny * rw + nx]) { cells[y * rw + x] = before[ny * rw + nx]; break; } }
      }
    }
    cells.forEach((c, i) => skin.set(c ?? CLASS.trim, ((ry + Math.floor(i / rw)) * SIZE + rx + (i % rw)) * 4));
  }
  // One solid trim texel block for the parts without a view (in the bottom row of the back view, under the bumper).
  const TRIM = [SIZE - 2, SIZE - 2];
  for (let y = SIZE - 4; y < SIZE; y++) for (let x = SIZE - 4; x < SIZE; x++) skin.set(CLASS.trim, (y * SIZE + x) * 4);

  // ---- mesh: flat faces, each with its own vertices; the face's direction picks the view its colours come from
  const mesh = [];
  const uvOf = (p, n) => {
    const name = Math.abs(n[0]) > 0.62 ? 'side' : n[1] > 0.42 ? 'top' : n[2] > 0 ? 'front' : 'back';
    const [rx, ry, rw, rh] = REGION[name], clamp = (v, hi) => Math.min(hi - 0.5, Math.max(0.5, v));
    return q => { const [u, v] = views[name](q); return [(rx + clamp(u * rw, rw)) / SIZE, (ry + clamp(v * rh, rh)) / SIZE]; };
  };
  const face = (points, trim = false) => {
    const n = unit(cross(sub(points[1], points[0]), sub(points[2], points[0])));
    if (Number.isNaN(n[0]) || Math.hypot(...cross(sub(points[1], points[0]), sub(points[2], points[0]))) < 1e-5) return;
    const uv = trim || n[1] < -0.75 ? () => TRIM.map(v => v / SIZE) : uvOf(points[0], n);
    mesh.push(points.map(p => [...p, ...n, ...uv(p)].map(v => +v.toFixed(4))));
  };
  const quad = (a, b, c, d, trim) => { face([a, b, c], trim); face([a, c, d], trim); };
  const at = (r, k, side) => [r.ring[k][0] * side, r.ring[k][1], r.z];
  for (let i = 0; i + 1 < rings.length; i++) {
    const r = rings[i], s = rings[i + 1];
    for (let k = 0; k + 1 < angles.length; k++) {
      quad(at(r, k, 1), at(r, k + 1, 1), at(s, k + 1, 1), at(s, k, 1));
      quad(at(r, k, -1), at(s, k, -1), at(s, k + 1, -1), at(r, k + 1, -1));
    }
    quad(at(r, 0, 1), at(s, 0, 1), at(s, 0, -1), at(r, 0, -1), true);
  }
  for (const [r, dir] of [[rings[0], -1], [rings.at(-1), 1]]) for (let k = 0; k + 1 < angles.length; k++) {
    const [a, b, c, d] = [at(r, k, -1), at(r, k, 1), at(r, k + 1, 1), at(r, k + 1, -1)];
    if (dir > 0) quad(a, b, c, d); else quad(b, a, d, c);
  }
  // A dark core between each pair of wheels, so the arches are not see-through. It stays under the bonnet.
  const cx = Math.abs(wheels[0][0]) - 0.16, y0 = belly + 0.01, c = (x, y, z) => [x, y, z];
  for (const axleZ of [front, rear]) {
    const z0 = Math.max(zl + 0.1, axleZ - arch * 1.05), z1 = Math.min(zh - 0.1, axleZ + arch * 1.05);
    const y1 = Math.min(archTop + 0.04, ...rings.filter(r => r.z >= z0 - 0.3 && r.z <= z1 + 0.3).map(r => Math.min(r.high, r.ring[4][1]) - 0.06));
    quad(c(cx, y0, z0), c(cx, y1, z0), c(cx, y1, z1), c(cx, y0, z1), true); quad(c(-cx, y0, z0), c(-cx, y0, z1), c(-cx, y1, z1), c(-cx, y1, z0), true);
  }

  const out = {
    schema: 'opencity-bevy.car.v1', id, name: data.name, source: { ...data.source, model: `export/vehicles/${id}_lod2.glb`, sha256: lock.vehicles.files[`${id}_lod2.glb`] },
    size: [+(2 * half).toFixed(3), +yh.toFixed(3), +(zh - zl).toFixed(3)], z: [+zl.toFixed(3), +zh.toFixed(3)], belly: +belly.toFixed(3),
    wheelRadius: radius, wheels: wheels.map(w => w.map(v => +v.toFixed(3))), engineGain: data.engineGain ?? 1,
    tuning: Object.fromEntries(['massKg', 'wheelbaseM', 'trackM', 'centerM', 'grip', 'corneringStiffnessN', 'brakeN', 'handbrakeN', 'handbrakeGrip', 'maxSteerRad', 'drag', 'rollingN',
      'rearDrive', 'finalDrive', 'reverseRatio', 'efficiency', 'reverseLimitMps', 'ratios', 'torqueCurve', 'launchRpm', 'shiftUpRpm', 'shiftDownRpm'].map(k => [k, data.dynamics[k]])),
    vertices: mesh.flat(),
  };
  return { out, skin, sourceTriangles: all.length, triangles: mesh.length, mesh };
}

/** A contact sheet: the finished car, shaded, from two corners and the side. */
function preview(car) {
  const W = 960, H = 300, image = new Uint8Array(W * H * 4).fill(255);
  for (let i = 0; i < W * H; i++) image.set([120, 140, 160, 255], i * 4);
  [[0.7, 0.35], [Math.PI / 2, 0.05], [Math.PI + 0.7, 0.35]].forEach(([yaw, pitch], n) => {
    const s = 300 / (car.out.size[2] * 1.12), light = unit([0.5, 0.8, 0.45]);
    const project = p => { const x = p[0] * Math.cos(yaw) - p[2] * Math.sin(yaw), z = p[0] * Math.sin(yaw) + p[2] * Math.cos(yaw), y = p[1] - car.out.size[1] / 2;
      return [n * 320 + 160 + x * s, 150 - (y * Math.cos(pitch) - z * Math.sin(pitch)) * -1 * -s, -(z * Math.cos(pitch) + y * Math.sin(pitch))]; };
    raster(car.mesh.map(t => ({ p: t.map(v => v.slice(0, 3)), t })), W, H, project, (i, { t }, u, v) => {
      const w = 1 - u - v, tx = Math.floor((t[0][6] * u + t[1][6] * v + t[2][6] * w) * SIZE), ty = Math.floor((t[0][7] * u + t[1][7] * v + t[2][7] * w) * SIZE);
      const j = (Math.min(SIZE - 1, ty) * SIZE + Math.min(SIZE - 1, tx)) * 4, shade = 0.5 + 0.5 * Math.max(0, dot(t[0].slice(3, 6), light)), tint = car.skin[j + 3] === 128 ? [0.75, 0.25, 0.2] : [1, 1, 1];
      image.set([0, 1, 2].map(k => car.skin[j + k] * shade * tint[k]).concat(255), i * 4);
    });
  });
  return encodePng(W, H, image);
}

const previewAt = process.argv.indexOf('--preview');
mkdirSync(join(ROOT, 'assets/cars'), { recursive: true });
for (const file of Object.keys(lock.vehicles.files).filter(f => f.endsWith('.glb'))) {
  const id = file.replace('_lod2.glb', '');
  const data = JSON.parse(readFileSync(join(ROOT, 'assets/imported/vehicles', `${id}.json`), 'utf8'));
  const car = convert(id, join(ROOT, 'assets/imported/vehicles', file), data);
  writeFileSync(join(ROOT, 'assets/cars', `${id}.json`), `${JSON.stringify(car.out).replace('"vertices":', '\n"vertices":')}\n`);
  writeFileSync(join(ROOT, 'assets/cars', `${id}.png`), encodePng(SIZE, SIZE, car.skin));
  if (previewAt > 0) { const dir = resolve(process.argv[previewAt + 1]); mkdirSync(dir, { recursive: true }); writeFileSync(join(dir, `${id}.png`), preview(car)); }
  console.log(`convert-cars: ${id}: ${car.sourceTriangles} -> ${car.triangles} triangles, ${car.out.size.join(' x ')} m`);
}
