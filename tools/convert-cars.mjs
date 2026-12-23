#!/usr/bin/env node
// Turns the pinned GameSystems car models (assets/imported/vehicles/<id>.glb, 0.5-4 MB, 8 000-34 000 triangles) into
// low-poly cars for this game: assets/cars/<id>.json (a few hundred triangles, wheels, tuning) and <id>.png (a 128 x 128 skin).
//
//   node tools/convert-cars.mjs [--preview <dir>] [<id>...]
//
// How: the hull is a loft. Cross sections are taken where the roof line bends and round the wheel arches; each section's points
// are ray casts from outside onto the original model. The last two sections at a rounded end are bent: their points lie on the surface
// one sees from ahead (or from behind), so that the corners are as round as the original's. The skin is one small image with a view from the side, from above, from the
// front and from the back. Each piece of the hull has its place in the view it looks at most, and every texel there has the colour of
// the original straight under that spot of the hull, so windows, lamps and shut lines meet at the corners. The rays bend with the
// hull, so what they find is drawn anew with clean outlines (lib/car-picture.mjs). It is all CPU work and deterministic: the same file
// again, byte for byte. Skin alpha is a code, not opacity: see lib/skin.mjs.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { CLASS, drawView, finish } from './lib/car-picture.mjs';
import { readGlb } from './lib/glb.mjs';
import { patches, simplify } from './lib/outline.mjs';
import { encodePng } from './lib/png.mjs';
import { code, REGION, SIZE, Skin } from './lib/skin.mjs';

const ROOT = resolve(fileURLToPath(new URL('../', import.meta.url)));
const lock = JSON.parse(readFileSync(join(ROOT, 'assets.lock.json'), 'utf8'));
/** Rays to a texel, each way. */
const SS = 3;
/** The ends of a car whose corners are round: 1 ahead, -1 behind. The others end square, or in a tailgate that the usual sections follow. */
const ROUND = { skarv_gt: [1, -1], linden_saloon: [1, -1], vireo_coupe: [1, -1], mote_hatch: [1], halden_suv: [1] };

/** Where the workshop's plate goes at the front and at the rear when the skin has none drawn there; elsewhere it finds a flat place. */
const PLATES = { vireo_coupe: [0.48, null] };

// ---- materials -> skin classes ------------------------------------------------------------------------------------------
function classOf(material, path) {
  if (/Lamp_Head|Lamp_DRL|Lamp_Reverse/.test(path + material)) return 'head';
  if (/Lamp_Tail|Lamp_Brake/.test(path + material)) return 'tail';
  if (/Lamp_Indicator/.test(path)) return /_R[LR]/.test(path) ? 'tail' : 'amber';
  if (/^Paint$/.test(material)) return 'paint';
  if (/Box_Skin/.test(material)) return 'skin';
  // A pane has a part of its own; what else is of glass covers a lamp.
  if (/Glass/.test(material)) return /\/Glass_|Mirror/.test(path + material) ? 'glass' : 'head';
  if (/Plate/.test(material)) return 'plate';
  if (/Lens_Red|LED_(Tail|Red|Brake)/.test(material)) return 'tail';
  if (/Lens_Clear|LED_(Head|DRL|White|Reverse)|Projector|Reflector/.test(material)) return 'head';
  if (/Amber|Indicator/.test(material)) return 'amber';
  // The strip under the windows of a door is in wedges where the original was made coarser.
  if (/Chrome/.test(material) && /\/Door_/.test(path)) return 'trim';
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

/** The surface seen along z from ahead (`dir` 1) or from behind (-1): how far out it comes at (x, y), both sides in one, -Infinity where
 *  there is none. Openings less than a foot wide, such as a grille, are closed. */
function surface(triangles, dir, half, height) {
  const CELL = 0.02, PAD = 10, w = Math.ceil(half / CELL) + 2 * PAD, h = Math.ceil(height / CELL) + 2 * PAD, seen = new Float64Array(w * h).fill(-Infinity);
  for (const side of [1, -1]) raster(triangles, w, h, p => [p[0] * side / CELL + PAD, p[1] / CELL + PAD, -p[2] * dir], () => {}).forEach((d, i) => { if (i % w >= PAD) seen[i] = Math.max(seen[i], -d); });
  // The left edge is the middle of the car: beyond it is the other side.
  for (let y = 0; y < h; y++) for (let x = 0; x < PAD; x++) seen[y * w + x] = seen[y * w + 2 * PAD - 1 - x];
  const R = 7, disc = []; for (let y = -R; y <= R; y++) for (let x = -R; x <= R; x++) if (x * x + y * y <= R * R) disc.push([x, y]);
  const sweep = (from, pick, none) => from.map((_, i) => disc.reduce((v, [x, y]) => { const a = i % w + x, b = Math.floor(i / w) + y; return pick(v, a < 0 || b < 0 || a >= w || b >= h ? none : from[b * w + a]); }, none === Infinity ? Infinity : -Infinity));
  const closed = sweep(sweep(seen, Math.max, -Infinity), Math.min, Infinity);
  const cell = (x, y) => closed[y * w + x];
  return (x, y) => {
    const [a, b] = [Math.abs(x) / CELL + PAD - 0.5, y / CELL + PAD - 0.5], [i, j] = [Math.floor(a), Math.floor(b)], [s, t] = [a - i, b - j];
    const mean = lerp(lerp(cell(i, j), cell(i + 1, j), s), lerp(cell(i, j + 1), cell(i + 1, j + 1), s), t);
    return Number.isFinite(mean) ? mean : cell(Math.round(a), Math.round(b));
  };
}

const box = points => [0, 1].map(top => [0, 1, 2].map(k => points.reduce((v, p) => (top ? Math.max(v, p[k]) : Math.min(v, p[k])), top ? -Infinity : Infinity)));

/** Finds what of `triangles` lies straight under a spot `p` of the hull with the normal `n`: `near` it, and what stands out by more than a
 *  hand (`far`), such as a mirror. With `first` it is simply what one sees first from there. */
function finder(triangles, z0, z1, first) {
  const [OUT, IN] = first ? [2, 1.2] : [0.3, 0.35];
  const BIN = 0.04, bins = Array.from({ length: Math.ceil((z1 - z0) / BIN) + 1 }, () => []);
  const bin = z => Math.min(bins.length - 1, Math.max(0, Math.floor((z - z0) / BIN)));
  for (const t of triangles) { const [low, high] = box(t.p); for (let b = bin(low[2]); b <= bin(high[2]); b++) bins[b].push({ t, low, high }); }
  return (p, n) => {
    const from = p.map((v, k) => v + n[k] * OUT), dir = n.map(v => -v), [low, high] = box([from, p.map((v, k) => v - n[k] * IN)]);
    let near = null, nearest = Infinity, far = null, farthest = -Infinity;
    for (let i = bin(low[2]); i <= bin(high[2]); i++) for (const { t, low: l, high: h } of bins[i]) {
      if (l[0] > high[0] || h[0] < low[0] || l[1] > high[1] || h[1] < low[1] || l[2] > high[2] || h[2] < low[2]) continue;
      const d = cast([t], from, dir);
      if (d > OUT + IN) continue;
      if (first || d > OUT - 0.1) { if (d < nearest) { nearest = d; near = t; } } else if (d > farthest) { farthest = d; far = t; }
    }
    return { near, far };
  };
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
  const boxy = /_box$/.test(id);
  const topAt = z => { let y = 0; for (const x of [0, 0.25]) { const d = cast(shell, [x + 0.013, 10, z], [0, -1, 0]); if (d < 10) y = Math.max(y, 10 - d); } return y; };
  const roof = [];
  for (let i = 0; i <= 60; i++) { const z = lerp(zl + 0.03, zh - 0.03, i / 60), y = topAt(z); if (y > 0) roof.push([z, y]); }
  // The opening over a wheel has six corners: at the foot, at the knee (a point of the outer section that leans in) and on top.
  const arch = radius * 1.17, KNEE = [radius * 0.98, axle + radius * 0.62], round = ROUND[id] ?? [];
  const fixed = [front, rear].flatMap(z => [z - arch, z - radius * 0.5, z + radius * 0.5, z + arch]);
  let stations = [zl + 0.02, zl + 0.16, zh - 0.16, zh - 0.02, ...fixed].filter(z => z >= zl + 0.02 && z <= zh - 0.02);
  for (const [z] of simplify(roof, 0.035)) if (stations.every(s => Math.abs(s - z) > 0.13)) stations.push(z);
  for (const dir of round) stations = stations.filter(z => z * dir <= (dir > 0 ? front : -rear) + arch + 0.01);
  stations.sort((a, b) => a - b);
  for (let i = 0; i + 1 < stations.length; i++) if (stations[i + 1] - stations[i] > 0.75) stations.splice(i + 1, 0, (stations[i] + stations[i + 1]) / 2);
  const angles = [-62, -28, 4, 28, 48, 66, 90].map(a => a * Math.PI / 180);
  const inArch = z => [front, rear].some(c => Math.abs(z - c) < arch * 0.8);
  const archTop = axle + radius * 1.13;
  /** How far the hull is from (0, y, z) in a direction across the car. The median of three casts, on either side: a shut line or a door
   *  handle must not dent it. */
  const reach = (y, z, flat) => {
    const found = [-0.05, 0, 0.05].flatMap(dz => [1, -1].map(side => {
      const dir = [flat[0] * side, flat[1], 0], d = cast(shell, [dir[0] * 6, y + dir[1] * 6, z + dz], dir.map(v => -v));
      return d < 6 ? 6 - d : null;
    })).filter(d => d !== null && d > 0.12).sort((a, b) => b - a);
    return found.length ? found[Math.floor(found.length / 3)] : 0.3;
  };
  let rings = stations.map(z => {
    const high = topAt(z) || lerp(belly, yh, 0.5), yc = lerp(belly, high, 0.42);
    let ring = angles.map((angle, k) => {
      if (k === angles.length - 1) return [0, high];
      const flat = unit([Math.cos(angle) * half, Math.sin(angle) * (angle > 0 ? high - yc : (yc - belly) * 1.15), 0]), d = reach(yc, z, flat);
      return [flat[0] * d, Math.max(belly, yc + flat[1] * d)];
    });
    return { z, high, ring };
  });
  // The lower side stays flush over the wheel wells (the casts fall into them) and rises over the wheels.
  const widest = Math.max(...rings.map(r => r.ring[2][0]));
  rings.forEach((r, i) => {
    const near = [rings[i - 1], rings[i + 1]].filter(Boolean);
    for (let k = 0; k < 4; k++) { const typical = Math.max(...near.map(n => n.ring[k][0])); if (r.ring[k][0] < typical * 0.9) r.ring[k][0] = Math.min(widest, typical) * 0.985; }
    const wheelZone = [front, rear].some(c => Math.abs(r.z - c) < arch * 1.05);
    const cover = inArch(r.z) || boxy ? widest * 0.965 : Math.abs(wheels[0][0]) + Math.min(0.19, Math.max(0.105, radius * 0.5 - 0.1)) + 0.01;
    if (wheelZone) { for (let k = 0; k < 3; k++) r.ring[k][0] = Math.max(r.ring[k][0], cover); r.ring[0][1] = r.ring[1][1] > belly ? belly : r.ring[0][1]; }
    r.over = inArch(r.z);
    // The lower edge is where the side ends: between the wheels a level sill, before and behind them the foot of a bumper.
    if (!r.over && !boxy) {
      const off = [front, rear].find(c => Math.abs(Math.abs(r.z - c) - arch) < 1e-6), z = off === undefined ? r.z : r.z + Math.sign(r.z - off) * 0.05;
      for (let y = belly + 0.01; y < 0.45; y += 0.01) { const x = reach(y, z, [1, 0]); if (x > widest * 0.82 && x < widest * 1.05) { r.ring[0] = [Math.max(r.ring[0][0], x), y]; break; } }
      if (r.ring[1][1] < r.ring[0][1] + 0.1) r.ring[1] = [r.ring[1][0], r.ring[0][1] + 0.1];
    }
    // Over a wheel the side begins at the edge of the opening, and the two points above it share out what is left.
    const axleZ = [front, rear].find(c => Math.abs(Math.abs(r.z - c) - arch) < 1e-6), top = Math.min(r.ring[4][1], r.high);
    if (r.over || axleZ !== undefined) {
      const edge = Math.min(r.over ? archTop : KNEE[1], top - 0.045);
      for (const k of [2, 3]) { const y = lerp(edge, top, (k - 1) / 3); r.ring[k] = [Math.max(reach(y, r.z, [1, 0]), k < 3 ? cover : 0), y]; }
      // A wing that ends right over the wheel has only a narrow lip there: it is rolled in evenly, or every strip of it would catch the light.
      if (top - edge < 0.08) { const x = r.ring[1][0], most = Math.min(r.ring[4][0], x - 0.035); [[2, 0.12], [3, 0.45], [4, 1]].forEach(([k, t]) => { r.ring[k][0] = lerp(x, most, t); }); }
      if (r.over) r.ring[0] = r.ring[1] = [r.ring[1][0], edge]; else r.ring[1] = [r.ring[1][0], edge, axleZ + Math.sign(r.z - axleZ) * KNEE[0]];
    }
  });

  // ---- round ends: a section where the side turns to the front, one where the front begins, and a line down the middle. In both the
  // fifth point is on the edge of the bonnet or the boot, and the two after it lie on the lid.
  for (const dir of round) {
    const last = dir > 0 ? rings.at(-1) : rings[0], from = last.z * dir, wide = last.ring[2][0], out = surface(shell, dir, half, yh);
    const near = (x, slack) => {
      const list = []; for (let y = belly + 0.01; y < yh; y += 0.005) if (out(x, y) > from) list.push([y, out(x, y)]);
      const far = Math.max(...list.map(p => p[1])); return list.filter(p => p[1] > far - slack).map(p => p[0]);
    };
    const foot = Math.max(...[0, 0.25, 0.5, 0.7].map(x => near(x * wide, 0.12)[0])), brow = x => near(x, 0.14).at(-1);
    // The two corners in the line that follows the plan best. The plan is the middle one of five heights: at one of them there may be a duct.
    const plan = Array.from({ length: 41 }, (_, i) => { const x = i * wide / 40; return [x, i < 40 ? [0.1, 0.3, 0.5, 0.65, 0.8].map(t => Math.max(from, out(x, lerp(foot, brow(0), t)))).sort((a, b) => a - b)[2] : from]; });
    // The surface at a height, found along a slant through a corner: straight from ahead it is too steep to be read there.
    const point = ([x, z], y, slant) => { const v = Math.max(y, foot + 0.03); let t = slant ? 0.3 : 0; if (slant) while (t > -0.3 && out(x + t, v) < z + t) t -= 0.005; return slant ? [x + t, y, Math.max(from + 0.04, z + t) * dir] : [x, y, out(x, v) * dir]; };
    // A corner next to an arch shares out its height half as the arch does: else the side would be twisted between the two.
    const level = [0, 0.28, 0.54, 0.78, 1], beside = level.map((t, k) => (t + (last.ring[k][1] - last.ring[0][1]) / (last.ring[4][1] - last.ring[0][1])) / 2);
    const column = (at, slant) => {
      const top = brow(at[0]), all = (slant ? beside : level).map(t => point(at, lerp(foot, top, t), slant));
      // It may lean in towards the foot, but not so far that the side looks down.
      if (slant) for (let k = 3; k-- > 0;) { const over = all[k + 1][0] - all[k][0] - (all[k + 1][1] - all[k][1]) / 2; if (over > 0) { all[k][0] += over; all[k][2] += over * dir; } }
      return all;
    };
    // The game draws a fold of less than 40 degrees round. A corner that is no harder than that may be a finger's breadth off the plan.
    const inners = plan.map(p => column(p)), outers = plan.map((p, j) => (j > 23 && j < 38 ? column(p, true) : null));
    const heading = (a, b) => Math.atan2((a[2] - b[2]) * dir, b[0] - a[0]) * 180 / Math.PI;
    const trimmed = ([x, y, z], by) => [x - by, y, z - by * dir];
    const hard = (i, j, by = 0) => Math.max(0, ...[1, 2, 3].flatMap(k => {
      const [mid, one, two] = [inners[0][k], inners[i][k], trimmed(outers[j][k], by)], [a, b, c] = [heading(mid, one), heading(one, two), heading(two, [last.ring[k][0], 0, last.z])];
      return [b - a, c - b, 90 - c];
    }).map(v => v - 38));
    let best = Infinity, inner = 0, outer = 0;
    for (let i = 16; i < 32; i++) for (let j = i + 8; j < 38; j++) {
      const line = [0, i, j, 40]; let off = 0.003 * hard(i, j);
      for (let n = 0; n < 3; n++) for (let m = line[n]; m <= line[n + 1]; m++) off = Math.max(off, Math.abs(lerp(plan[line[n]][1], plan[line[n + 1]][1], (m - line[n]) / (line[n + 1] - line[n])) - plan[m][1]) + 0.003 * hard(i, j));
      if (off < best) { best = off; [inner, outer] = [i, j]; }
    }
    // What is still a hard edge is filed off, up to 4 cm to either side.
    let by = 0;
    for (let v = 0.005; v < 0.041; v += 0.005) if (hard(inner, outer, v) < hard(inner, outer, by) - 0.5) by = v;
    const front = inners[inner], side = outers[outer].map(p => trimmed(p, by));
    const mid = inners[0], edge = [point([plan[inner][0] / 2, 0], brow(plan[inner][0] / 2)), mid[4]], z = (from * dir + mid[4][2]) / 2;
    const above = x => { const d = [1, -1].map(s => cast(shell, [x * s + 0.013, 10, z], [0, -1, 0])).filter(v => v < 10); return d.length ? 10 - Math.min(...d) : last.high; };
    const lid = [(last.ring[5][0] + edge[0][0]) / 2, 0].map(x => [x, above(x), z]);
    const pair = [{ z, high: lid[1][1], ring: [...side, ...lid] }, { z: mid[4][2], high: mid[4][1], ring: [...front, ...edge], mid }];
    rings = dir > 0 ? [...rings, ...pair] : [...pair.reverse(), ...rings];
  }

  // ---- mesh: flat faces, each with its own vertices. A panel is a piece of the hull between two sections and two angles, with the same
  // piece on the other side. All of a panel gets its colours from one view.
  const faces = [], panels = [];
  const panel = (i, k, view) => { const p = { i, k, view, n: [0, 0, 0] }; panels.push(p); return p; };
  const face = (points, on) => {
    const c = cross(sub(points[1], points[0]), sub(points[2], points[0])), n = unit(c);
    if (Number.isNaN(n[0]) || Math.hypot(...c) < 1e-5) return;
    // What looks down is the dark underside. Only the lip over a wheel is a part of the side: dark, it would be specks along the arch.
    const lip = on !== null && n[1] < -0.75 && Math.min(...points.map(p => p[1])) > axle + radius * 0.4;
    if (on && n[1] < -0.75) on = null;
    if (on) on.n = [on.n[0] + Math.abs(c[0]), on.n[1] + c[1], on.n[2] + c[2]];
    faces.push({ p: points, n, c, on, lip });
  };
  // Of its two diagonals a piece of the hull has the usual one, unless that folds it sharply and the other does not: one half would be a
  // splinter which catches the light alone.
  const flat = (a, b, c, d, e, f) => dot(unit(cross(sub(b, a), sub(c, a))), unit(cross(sub(e, d), sub(f, d))));
  const quad = (a, b, c, d, on, round) => {
    const usual = flat(a, b, c, a, c, d), other = flat(a, b, d, b, c, d);
    if (on && (round ? other > usual + 0.02 : usual < 0.5 && other > usual + 0.4)) { face([a, b, d], on); face([b, c, d], on); } else { face([a, b, c], on); face([a, c, d], on); }
  };
  const at = (r, k, side) => [r.ring[k][0] * side, r.ring[k][1], r.ring[k][2] ?? r.z];
  for (let i = 0; i + 1 < rings.length; i++) {
    const r = rings[i], s = rings[i + 1];
    const open = r.over || s.over, bent = [r, s].some(ring => ring.ring[0].length > 2);
    for (let k = open ? 1 : 0; k + 1 < angles.length; k++) {
      const on = panel(i, k);
      quad(at(r, k, 1), at(r, k + 1, 1), at(s, k + 1, 1), at(s, k, 1), on, bent);
      quad(at(r, k, -1), at(s, k, -1), at(s, k + 1, -1), at(r, k + 1, -1), on, bent);
    }
    const under = (r, j, s, k) => quad(at(r, j, 1), at(s, k, 1), at(s, k, -1), at(r, j, -1), null);
    if (r.over === s.over || !open) under(r, 0, s, 0); else if (r.over) { under(r, 0, s, 1); under(s, 1, s, 0); } else { under(r, 0, r, 1); under(r, 1, s, 0); }
  }
  for (const [r, dir] of [[rings[0], -1], [rings.at(-1), 1]]) {
    const on = panel(-1, -1, dir > 0 ? 'front' : 'back');
    if (r.mid) {
      const turn = (side, ...p) => face(side * dir > 0 ? p : p.reverse(), on);
      for (const side of [1, -1]) {
        for (const k of [0, 1, 2]) { turn(side, r.mid[k], at(r, k, side), at(r, k + 1, side)); turn(side, r.mid[k], at(r, k + 1, side), r.mid[k + 1]); }
        turn(side, at(r, 3, side), at(r, 4, side), at(r, 5, side)); turn(side, r.mid[3], at(r, 3, side), at(r, 5, side)); turn(side, r.mid[3], at(r, 5, side), r.mid[4]);
      }
      continue;
    }
    for (let k = 0; k + 1 < angles.length; k++) {
      const [a, b, c, d] = [at(r, k, -1), at(r, k, 1), at(r, k + 1, 1), at(r, k + 1, -1)];
      if (dir > 0) quad(a, b, c, d, on); else quad(b, a, d, c, on);
    }
  }
  // A dark core between each pair of wheels, so the arches are not see-through. It stays under the bonnet.
  const cx = Math.abs(wheels[0][0]) - 0.16, c = (x, y, z) => [x, y, z];
  for (const axleZ of [front, rear]) {
    const z0 = Math.max(zl + 0.1, axleZ - arch * 1.05), z1 = Math.min(zh - 0.1, axleZ + arch * 1.05);
    const y0 = Math.max(...rings.filter(r => !r.over && Math.abs(Math.abs(r.z - axleZ) - arch) < 0.01).map(r => r.ring[0][1]), belly) + 0.01;
    const y1 = Math.min(archTop + 0.04, ...rings.filter(r => r.z >= z0 - 0.3 && r.z <= z1 + 0.3).map(r => Math.min(r.high, r.ring[4][1]) - 0.06));
    quad(c(cx, y0, z0), c(cx, y1, z0), c(cx, y1, z1), c(cx, y0, z1), null); quad(c(-cx, y0, z0), c(-cx, y0, z1), c(-cx, y1, z1), c(-cx, y1, z0), null);
  }

  // ---- views: a panel takes the one it looks at most, and no panel stands alone among others with less than a fifth to gain by it
  const looks = { side: n => n[0], top: n => n[1], front: n => n[2], back: n => -n[2] };
  const best = (p, of = Object.keys(looks)) => [...of].sort((a, b) => looks[b](p.n) - looks[a](p.n))[0];
  for (const p of panels) p.view ??= best(p);
  // The corner itself shows what the end does, a lamp or a duct, even where it looks a little more to the side.
  for (const p of panels) for (const [i, dir, view] of [[0, -1, 'back'], [rings.length - 2, 1, 'front']]) if (p.i === i && round.includes(dir)) {
    if (p.view === 'side' && looks[view](p.n) > 0.7 * looks.side(p.n)) p.view = view;
    // Below the edge of the lid what is steep is not looked at from above, or a lamp would have a step there.
    if (p.k < 4 && Math.max(looks.side(p.n), looks[view](p.n)) > 0.75 * looks.top(p.n)) { p.end = view; if (p.view === 'top') p.view = best(p, ['side', view]); }
  }
  const hull = panels.filter(p => p.i >= 0);
  for (let pass = 0; pass < 3; pass++) for (const p of hull) {
    const near = hull.filter(q => Math.abs(q.i - p.i) + Math.abs(q.k - p.k) === 1).map(q => q.view);
    const other = Object.keys(looks).find(v => v !== p.view && near.filter(n => n === v).length > near.length / 2 && !near.includes(p.view));
    if (other && looks[other](p.n) > 0.8 * looks[p.view](p.n)) p.view = other;
  }
  // One half of a folded panel may still be seen edge-on: that one looks for itself. What lies under another face, as below a lamp that
  // stands out, is not looked at from above: it would get the colours of the upper one.
  const roofs = faces.filter(f => f.on && f.n[1] > 0.05).map(f => ({ p: f.p, e1: sub(f.p[1], f.p[0]), e2: sub(f.p[2], f.p[0]) }));
  for (const f of faces) if (f.on) {
    const own = { n: [Math.abs(f.n[0]), f.n[1], f.n[2]] }, middle = [0, 1, 2].map(k => (f.p[0][k] + f.p[1][k] + f.p[2][k]) / 3);
    f.view = looks[f.on.view](own.n) < (f.on.end ? 0.3 : 0.45) ? best(own, f.on.end && ['side', f.on.end]) : f.on.view;
    if (f.view === 'top' && cast(roofs, [middle[0], middle[1] + 0.02, middle[2]], [0, 1, 0]) < Infinity) f.view = best(own, ['side', 'front', 'back']);
  }
  const flipU = z => (z - zl) / (zh - zl);
  const views = {
    side: p => [flipU(p[2]), 1 - (p[1] - yl) / (yh - yl), -p[0]],
    top: p => [flipU(p[2]), 0.5 + p[0] / (2 * half), -p[1]],
    front: p => [0.5 + p[0] / (2 * half), 1 - (p[1] - yl) / (yh - yl), -p[2]],
    back: p => [0.5 + p[0] / (2 * half), 1 - (p[1] - yl) / (yh - yl), p[2]],
  };

  // ---- skin: every texel is a spot on the hull, and has the colour of the original straight under it. Seen from the side or from above
  // only, a slope would be a smear of what little shows of it.
  // A lorry is a box on a frame. Its hull is dented between the two, but its walls are flat: it is looked at squarely.
  const AXES = { side: [1, 0, 0], top: [0, 1, 0], front: [0, 0, 1], back: [0, 0, -1] };
  const spot = p => p.map(v => Math.round(v * 500)).join();
  const normals = new Map();
  for (const f of faces) if (f.on) for (const p of f.p) normals.set(spot(p), (normals.get(spot(p)) ?? [0, 0, 0]).map((v, k) => v + f.c[k]));
  // The lining of the cabin comes through the roof where the original was made coarser: it is not seen from outside.
  const under = finder(shell.filter(t => !/^(Interior|Headliner|Carpet|Seat|Leather)/.test(t.material)), zl, zh, boxy);
  const skin = new Skin();
  for (const [name, view] of Object.entries(views)) {
    const [, , rw, rh] = REGION[name], w = rw * SS, h = rh * SS, hit = new Array(w * h).fill(null);
    // Both sides have one picture, the left one's.
    const mine = faces.filter(f => f.view === name && (name !== 'side' || f.n[0] > 0));
    for (const f of mine) f.corners = f.p.map(p => unit(normals.get(spot(p))));
    raster(mine, w, h, p => { const [u, v, d] = view(p); return [u * w, v * h, d]; }, (i, f, u, v) => { hit[i] = [f, u, v]; });
    for (let i = 0; i < hit.length; i++) if (hit[i]) {
      const [f, u, v] = hit[i], mix = list => [0, 1, 2].map(k => u * list[0][k] + v * list[1][k] + (1 - u - v) * list[2][k]);
      hit[i] = under(mix(f.p), boxy ? AXES[name] : unit(mix(f.corners)));
    }
    // What stands out is a mirror when it is small. When it is large, the hull is dented there and it is the wall.
    const out = Array.from({ length: rw * rh }, (_, i) => {
      let n = 0;
      for (let k = 0; k < SS * SS; k++) if (hit[((Math.floor(i / rw)) * SS + Math.floor(k / SS)) * w + (i % rw) * SS + k % SS]?.far) n++;
      return n > SS * SS / 2;
    });
    const wall = new Set();
    patches(rw, rh, i => out[i], patch => { if (patch.length > 45) for (const i of patch) wall.add(i); });
    // Where the original is open at an end, as in a grille, it is dark. Elsewhere an opening is a gap between two parts.
    const open = name === 'front' || name === 'back' ? { cls: 'trim', path: '' } : null;
    for (let i = 0; i < hit.length; i++) if (hit[i]) {
      const { near, far } = hit[i];
      hit[i] = (wall.has(Math.floor(i / w / SS) * rw + Math.floor(i % w / SS)) ? far ?? near : near ?? far) ?? open;
    }
    drawView(skin, name, hit, w, h, SS, boxy);
  }
  finish(skin, id);
  // One solid trim texel block for the parts without a view (in the bottom row of the back view, under the bumper).
  const TRIM = [SIZE - 2, SIZE - 2];
  skin.block(SIZE - 4, SIZE - 4, 4, 4, CLASS.trim);
  const uvOf = name => {
    const [rx, ry, rw, rh] = REGION[name], clamp = (v, hi) => Math.min(hi - 0.5, Math.max(0.5, v));
    return q => { const [u, v] = views[name](q); return [(rx + clamp(u * rw, rw)) / SIZE, (ry + clamp(v * rh, rh)) / SIZE]; };
  };
  const mesh = faces.map(f => { const view = f.view ?? (f.lip ? 'side' : null), uv = view ? uvOf(view) : () => TRIM.map(v => v / SIZE); return f.p.map(p => [...p, ...f.n, ...uv(p)].map(v => +v.toFixed(4))); });

  const pixels = skin.encode();
  const out = {
    schema: 'opencity-bevy.car.v1', id, name: data.name, source: { ...data.source, model: `export/vehicles/${id}_lod2.glb`, sha256: lock.vehicles.files[`${id}_lod2.glb`] },
    size: [+(2 * half).toFixed(3), +yh.toFixed(3), +(zh - zl).toFixed(3)], z: [+zl.toFixed(3), +zh.toFixed(3)], belly: +belly.toFixed(3),
    plates: [1, -1].map((end, i) => plateHeight(mesh, pixels, end) ?? PLATES[id]?.[i] ?? null),
    wheelRadius: radius, wheels: wheels.map(w => w.map(v => +v.toFixed(3))), engineGain: data.engineGain ?? 1,
    tuning: Object.fromEntries(['massKg', 'wheelbaseM', 'trackM', 'centerM', 'grip', 'corneringStiffnessN', 'brakeN', 'handbrakeN', 'handbrakeGrip', 'maxSteerRad', 'drag', 'rollingN',
      'rearDrive', 'finalDrive', 'reverseRatio', 'efficiency', 'reverseLimitMps', 'ratios', 'torqueCurve', 'launchRpm', 'shiftUpRpm', 'shiftDownRpm'].map(k => [k, data.dynamics[k]])),
    vertices: mesh.flat(),
  };
  return { out, skin: pixels, sourceTriangles: all.length, triangles: mesh.length, mesh };
}

/** The height at which a plate of the workshop covers the one that is drawn at an end, as near to its middle as the body holds it
 *  (`plate_place` in crates/oc-workshop/src/shape.rs), or null when none is drawn. */
function plateHeight(mesh, pixels, end) {
  const touch = (x, y) => {
    let best = null;
    for (const [a, b, c] of mesh) {
      const area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
      if (Math.abs(area) < 1e-9) continue;
      const u = ((x - a[0]) * (c[1] - a[1]) - (y - a[1]) * (c[0] - a[0])) / area, v = ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])) / area;
      if (u < 0 || v < 0 || u + v > 1) continue;
      const mix = k => a[k] + u * (b[k] - a[k]) + v * (c[k] - a[k]);
      if (!best || mix(2) * end > best[0]) best = [mix(2) * end, (Math.floor(mix(7) * SIZE) * SIZE + Math.floor(mix(6) * SIZE)) * 4];
    }
    return best;
  };
  const drawn = [];
  for (let y = 0.2; y < 1.3; y += 0.005) if ([-0.15, 0, 0.15].every(x => { const t = touch(x, y); return t && CLASS.plate.every((v, k) => Math.abs(v - pixels[t[1] + k]) < 8); })) drawn.push(y);
  if (!drawn.length) return null;
  const middle = (drawn[0] + drawn.at(-1)) / 2;
  for (let off = 0; off < 0.06; off += 0.005) for (const y of [middle + off, middle - off]) {
    const deep = [[0, 0], [-0.26, -0.075], [0.26, -0.075], [-0.26, 0.075], [0.26, 0.075]].map(p => touch(p[0], y + p[1])?.[0] ?? -Infinity);
    if (Math.max(...deep) - Math.min(...deep) < 0.07) return +y.toFixed(3);
  }
  return null;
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
      const j = (Math.min(SIZE - 1, ty) * SIZE + Math.min(SIZE - 1, tx)) * 4, shade = 0.5 + 0.5 * Math.max(0, dot(t[0].slice(3, 6), light)), tint = code(car.skin[j + 3]) === 128 ? [0.75, 0.25, 0.2] : [1, 1, 1];
      image.set([0, 1, 2].map(k => car.skin[j + k] * shade * tint[k]).concat(255), i * 4);
    });
  });
  return encodePng(W, H, image);
}

const previewAt = process.argv.indexOf('--preview');
const only = process.argv.slice(2).filter((_, i) => previewAt < 0 || i + 2 !== previewAt && i + 1 !== previewAt);
mkdirSync(join(ROOT, 'assets/cars'), { recursive: true });
for (const file of Object.keys(lock.vehicles.files).filter(f => f.endsWith('.glb'))) {
  const id = file.replace('_lod2.glb', '');
  if (only.length && !only.includes(id)) continue;
  const data = JSON.parse(readFileSync(join(ROOT, 'assets/imported/vehicles', `${id}.json`), 'utf8'));
  const car = convert(id, join(ROOT, 'assets/imported/vehicles', file), data);
  writeFileSync(join(ROOT, 'assets/cars', `${id}.json`), `${JSON.stringify(car.out).replace('"vertices":', '\n"vertices":')}\n`);
  writeFileSync(join(ROOT, 'assets/cars', `${id}.png`), encodePng(SIZE, SIZE, car.skin));
  if (previewAt > 0) { const dir = resolve(process.argv[previewAt + 1]); mkdirSync(dir, { recursive: true }); writeFileSync(join(dir, `${id}.png`), preview(car)); }
  console.log(`convert-cars: ${id}: ${car.sourceTriangles} -> ${car.triangles} triangles, ${car.out.size.join(' x ')} m`);
}
