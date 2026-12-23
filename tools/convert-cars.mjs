#!/usr/bin/env node
// Turns the pinned GameSystems car models (assets/imported/vehicles/<id>.glb, 0.5-4 MB, 8 000-34 000 triangles) into
// low-poly cars for this game: assets/cars/<id>.json (a few hundred triangles, wheels, tuning) and <id>.png (a 128 x 128 skin).
//
//   node tools/convert-cars.mjs [--preview <dir>] [<id>...]
//
// How: the hull is a loft. Cross sections are taken where the roof line bends and round the wheel arches; each section's points
// are ray casts from outside onto the original model. The skin is one small image with a view from the side, from above, from the
// front and from the back. Each piece of the hull has its place in the view it looks at most, and every texel there has the colour of
// the original straight under that spot of the hull, so windows, lamps and shut lines meet at the corners. The rays bend with the
// hull, so each pane then gets its outline drawn anew, without the black seal round it, and the dark openings lose their fringe (see
// `glaze`). It is all CPU work and deterministic: the same file again, byte for byte.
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

/** The parts of the originals that open or come off: a shut line runs round each. */
const PART = /^(Door_[FR][LR]|Hood|Hatch|Trunk|Tailgate|Bumper_(Front|Rear))$/;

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

const ROUND = [[-1, 0], [1, 0], [0, -1], [0, 1]];
/** Calls `each` with the places of every patch of equal, true `of(place)` in a picture, and with the places round it. */
function patches(w, h, of, each) {
  const seen = new Set();
  for (let start = 0; start < w * h; start++) {
    if (!of(start) || seen.has(start)) continue;
    const patch = [start], round = [];
    seen.add(start);
    for (let n = 0; n < patch.length; n++) for (const [ox, oy] of ROUND) {
      const x = patch[n] % w + ox, y = Math.floor(patch[n] / w) + oy, j = y * w + x;
      if (x < 0 || y < 0 || x >= w || y >= h) continue;
      if (of(j) !== of(start)) round.push(j); else if (!seen.has(j)) { seen.add(j); patch.push(j); }
    }
    each(patch, round);
  }
}

/** Takes crumbs out of a picture: they become what most of the texels round them are. Lamps may be smaller than trim and metal. */
function tidy(cells, w, h) {
  patches(w, h, i => cells[i]?.cls, (patch, round) => {
    if (patch.length >= (['trim', 'metal'].includes(cells[patch[0]].cls) ? 7 : 3)) return;
    const by = Object.values(Object.groupBy(round.filter(j => cells[j]), j => cells[j].cls)).sort((a, b) => b.length - a.length)[0];
    if (by) for (const j of patch) cells[j] = cells[by[0]];
  });
}

/** Ramer-Douglas-Peucker on [z, y] points. */
function simplify(points, tolerance) {
  if (points.length < 3) return points;
  const [a, b] = [points[0], points.at(-1)], len = Math.hypot(b[0] - a[0], b[1] - a[1]);
  let worst = 0, at = 0;
  points.forEach((p, i) => { const d = Math.abs((b[0] - a[0]) * (a[1] - p[1]) - (a[0] - p[0]) * (b[1] - a[1])) / len; if (d > worst) { worst = d; at = i; } });
  return worst <= tolerance ? [a, b] : [...simplify(points.slice(0, at + 1), tolerance).slice(0, -1), ...simplify(points.slice(at), tolerance)];
}

/** The outline of a patch (a set of places in a picture `w` wide) as corners between its texels. The longest one: holes are not kept. */
function outline(patch, w) {
  const has = (x, y) => x >= 0 && x < w && patch.has(y * w + x), next = new Map();
  for (const i of patch) {
    const x = i % w, y = Math.floor(i / w), edge = (a, b, c, d) => { const k = `${a},${b}`; next.set(k, [...(next.get(k) ?? []), [c, d]]); };
    if (!has(x, y - 1)) edge(x, y, x + 1, y);
    if (!has(x + 1, y)) edge(x + 1, y, x + 1, y + 1);
    if (!has(x, y + 1)) edge(x + 1, y + 1, x, y + 1);
    if (!has(x - 1, y)) edge(x, y + 1, x, y);
  }
  let longest = [];
  while (next.size) {
    const loop = [];
    for (let k = next.keys().next().value; next.has(k);) {
      const ways = next.get(k), to = ways.pop();
      if (!ways.length) next.delete(k);
      loop.push(to);
      k = to.join();
    }
    if (loop.length > longest.length) longest = loop;
  }
  return longest;
}

/** The same outline with as few corners as stay within `tolerance` of it. */
function straightened(loop, tolerance) {
  const far = from => loop.reduce((best, p, i) => { const d = Math.hypot(p[0] - from[0], p[1] - from[1]); return d > best[0] ? [d, i] : best; }, [-1, 0])[1];
  const a = far(loop[0]), turned = [...loop.slice(a), ...loop.slice(0, a)], b = turned.reduce((best, p, i) => { const d = Math.hypot(p[0] - turned[0][0], p[1] - turned[0][1]); return d > best[0] ? [d, i] : best; }, [-1, 0])[1];
  return [...simplify(turned.slice(0, b + 1), tolerance).slice(0, -1), ...simplify([...turned.slice(b), turned[0]], tolerance).slice(0, -1)];
}

/** The same patch without bays and noses narrower than about twice `r`: what is there in most of the places round each one. */
function rounded(patch, w, h, r) {
  let part = new Float32Array(w * h);
  for (const i of patch) part[i] = 1;
  const at = (x, y) => part[Math.max(0, Math.min(h - 1, y)) * w + Math.max(0, Math.min(w - 1, x))];
  for (const [ox, oy] of [[1, 0], [0, 1], [1, 0], [0, 1]]) {
    part = part.map((_, i) => { let sum = 0; for (let d = -r; d <= r; d++) sum += at(i % w + ox * d, Math.floor(i / w) + oy * d); return sum / (2 * r + 1); });
  }
  return new Set([...part.keys()].filter(i => part[i] > 0.5));
}

/** Gives every pane one clean outline. The rays that made the picture bend at each edge of the hull, which leaves a pane with a zigzag round
 *  it and with crumbs of its black seal. The seal becomes glass, but for a post between two panes, and then the outline is drawn anew with
 *  straight lines. `k` is the size of a texel in this picture. */
function glaze(hit, w, h, k) {
  // What nobody sees continues what is beside it, or the outline would turn at the end of what is seen.
  const spread = (cells, from) => {
    for (let n = 0; n < from.length; n++) for (const [ox, oy] of ROUND) {
      const x = from[n] % w + ox, y = Math.floor(from[n] / w) + oy, j = y * w + x;
      if (x >= 0 && y >= 0 && x < w && y < h && !cells[j]) { cells[j] = cells[from[n]]; from.push(j); }
    }
  };
  const seen = hit.map(Boolean), all = [...hit], places = test => all.flatMap((t, i) => (t && test(t, i) ? [i] : []));
  spread(all, places(() => true));
  const glass = i => all[i]?.cls === 'glass', reach = 4 * k;
  const beside = (cells, i, ox, oy) => { for (let d = 1; d <= reach; d++) { const x = i % w + ox * d, y = Math.floor(i / w) + oy * d; if (x < 0 || y < 0 || x >= w || y >= h) return false; if (cells[y * w + x]?.cls === 'glass') return true; } return false; };
  // What is black beside a pane; a post has one on its left and one on its right.
  const fringe = cells => cells.flatMap((t, i) => (t?.cls === 'trim' && !(beside(cells, i, 1, 0) && beside(cells, i, -1, 0)) && ROUND.some(([x, y]) => beside(cells, i, x, y)) ? [i] : []));
  const seal = new Set(fringe(all));
  const pane = i => glass(i) || seal.has(i), outside = [...all], panes = [];
  patches(w, h, pane, patch => { for (const i of patch) outside[i] = null; if (patch.length >= 10 * k * k && patch.some(glass)) panes.push([straightened(outline(rounded(patch, w, h, 2 * k), w), k), all[patch.find(glass)]]); });
  spread(outside, outside.flatMap((t, i) => (t ? [i] : [])));
  // The large dark openings of a bumper and a side lose their fringe as well: only what is paint beside them changes.
  const is = cls => i => outside[i]?.cls === cls, lost = [], dark = [];
  patches(w, h, is('trim'), patch => {
    if (patch.length < 30 * k * k || patch.some(i => ROUND.some(([x, y]) => beside(all, i, x, y)))) return;
    const within = rounded(patch, w, h, 2 * k), of = outside[patch[0]];
    lost.push(...patch.filter(i => !within.has(i)));
    dark.push(...[...within].filter(is('paint')).map(i => [i, of]));
  });
  const paint = outside.map(t => (t?.cls === 'paint' ? t : null));
  spread(paint, paint.flatMap((t, i) => (t ? [i] : [])));
  for (const i of lost) outside[i] = paint[i] ?? outside[i];
  for (const [i, of] of dark) outside[i] = of;
  const made = hit.map((_, i) => {
    const x = i % w + 0.5, y = Math.floor(i / w) + 0.5;
    const within = ([loop]) => loop.reduce((is, a, n) => { const b = loop.at(n - 1); return a[1] > y !== b[1] > y && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] ? !is : is; }, false);
    return panes.find(within)?.[1] ?? outside[i];
  });
  // The panes have round corners now: a post ends where they do.
  for (const i of fringe(made)) made[i] = paint[i] ?? made[i];
  return made.map((t, i) => (seen[i] ? t : null));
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

  // ---- mesh: flat faces, each with its own vertices. A panel is a piece of the hull between two sections and two angles, with the same
  // piece on the other side. All of a panel gets its colours from one view.
  const faces = [], panels = [];
  const panel = (i, k, view) => { const p = { i, k, view, n: [0, 0, 0] }; panels.push(p); return p; };
  const face = (points, on) => {
    const c = cross(sub(points[1], points[0]), sub(points[2], points[0])), n = unit(c);
    if (Number.isNaN(n[0]) || Math.hypot(...c) < 1e-5) return;
    if (on && n[1] < -0.75) on = null;
    if (on) on.n = [on.n[0] + Math.abs(c[0]), on.n[1] + c[1], on.n[2] + c[2]];
    faces.push({ p: points, n, c, on });
  };
  const quad = (a, b, c, d, on) => { face([a, b, c], on); face([a, c, d], on); };
  const at = (r, k, side) => [r.ring[k][0] * side, r.ring[k][1], r.z];
  for (let i = 0; i + 1 < rings.length; i++) {
    const r = rings[i], s = rings[i + 1];
    for (let k = 0; k + 1 < angles.length; k++) {
      const on = panel(i, k);
      quad(at(r, k, 1), at(r, k + 1, 1), at(s, k + 1, 1), at(s, k, 1), on);
      quad(at(r, k, -1), at(s, k, -1), at(s, k + 1, -1), at(r, k + 1, -1), on);
    }
    quad(at(r, 0, 1), at(s, 0, 1), at(s, 0, -1), at(r, 0, -1), null);
  }
  for (const [r, dir] of [[rings[0], -1], [rings.at(-1), 1]]) {
    const on = panel(-1, -1, dir > 0 ? 'front' : 'back');
    for (let k = 0; k + 1 < angles.length; k++) {
      const [a, b, c, d] = [at(r, k, -1), at(r, k, 1), at(r, k + 1, 1), at(r, k + 1, -1)];
      if (dir > 0) quad(a, b, c, d, on); else quad(b, a, d, c, on);
    }
  }
  // A dark core between each pair of wheels, so the arches are not see-through. It stays under the bonnet.
  const cx = Math.abs(wheels[0][0]) - 0.16, y0 = belly + 0.01, c = (x, y, z) => [x, y, z];
  for (const axleZ of [front, rear]) {
    const z0 = Math.max(zl + 0.1, axleZ - arch * 1.05), z1 = Math.min(zh - 0.1, axleZ + arch * 1.05);
    const y1 = Math.min(archTop + 0.04, ...rings.filter(r => r.z >= z0 - 0.3 && r.z <= z1 + 0.3).map(r => Math.min(r.high, r.ring[4][1]) - 0.06));
    quad(c(cx, y0, z0), c(cx, y1, z0), c(cx, y1, z1), c(cx, y0, z1), null); quad(c(-cx, y0, z0), c(-cx, y0, z1), c(-cx, y1, z1), c(-cx, y1, z0), null);
  }

  // ---- views: a panel takes the one it looks at most, and no panel stands alone among others with less than a fifth to gain by it
  const looks = { side: n => n[0], top: n => n[1], front: n => n[2], back: n => -n[2] };
  const best = (p, of = Object.keys(looks)) => [...of].sort((a, b) => looks[b](p.n) - looks[a](p.n))[0];
  for (const p of panels) p.view ??= best(p);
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
    f.view = looks[f.on.view](own.n) < 0.45 ? best(own) : f.on.view;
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
  const boxy = /_box$/.test(id), AXES = { side: [1, 0, 0], top: [0, 1, 0], front: [0, 0, 1], back: [0, 0, -1] };
  const spot = p => p.map(v => Math.round(v * 500)).join();
  const normals = new Map();
  for (const f of faces) if (f.on) for (const p of f.p) normals.set(spot(p), (normals.get(spot(p)) ?? [0, 0, 0]).map((v, k) => v + f.c[k]));
  // The lining of the cabin comes through the roof where the original was made coarser: it is not seen from outside.
  const under = finder(shell.filter(t => !/^(Interior|Headliner|Carpet|Seat|Leather)/.test(t.material)), zl, zh, boxy);
  const skin = new Uint8Array(SIZE * SIZE * 4);
  for (const [name, view] of Object.entries(views)) {
    const [rx, ry, rw, rh] = REGION[name], w = rw * SS, h = rh * SS, hit = new Array(w * h).fill(null);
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
    if (!boxy) hit.splice(0, hit.length, ...glaze(hit, w, h, SS));
    const cells = [];
    for (let y = 0; y < rh; y++) for (let x = 0; x < rw; x++) {
      const votes = {}, parts = {};
      for (let sy = 0; sy < SS; sy++) for (let sx = 0; sx < SS; sx++) {
        const t = hit[(y * SS + sy) * w + x * SS + sx];
        if (t === null) continue;
        // Lamps and plates are small: they count more, so they survive in a skin this coarse.
        votes[t.cls] = (votes[t.cls] ?? 0) + (['head', 'tail', 'amber', 'plate'].includes(t.cls) ? 1.7 : 1);
        if (t.cls === 'paint') { const part = t.path.split('/').find(p => PART.test(p)) ?? 'Body'; parts[part] = (parts[part] ?? 0) + 1; }
      }
      const most = of => Object.entries(of).sort((a, b) => b[1] - a[1])[0]?.[0];
      cells.push(votes && most(votes) ? { cls: most(votes), part: most(parts) } : null);
    }
    tidy(cells, rw, rh);
    const colours = cells.map((cell, i) => {
      if (!cell) return null;
      // A shut line runs where two parts of the body meet, but for the slim posts between two windows.
      const post = [-3, -2, -1, 1, 2, 3].some(d => cells[i + d * rw]?.cls === 'glass' || (i % rw + d >= 0 && i % rw + d < rw && cells[i + d]?.cls === 'glass'));
      const meets = !post && [i % rw + 1 < rw && cells[i + 1], cells[i + rw]].some(o => o && o.cls === 'paint' && cell.cls === 'paint' && o.part !== cell.part);
      return CLASS[cell.cls].map((v, k) => (meets && k < 3 ? Math.round(v * 0.7) : v));
    });
    for (let pass = 0; pass < 24; pass++) {
      const before = [...colours];
      for (let y = 0; y < rh; y++) for (let x = 0; x < rw; x++) if (!before[y * rw + x]) {
        for (const [ox, oy] of [[-1, 0], [1, 0], [0, -1], [0, 1]]) { const nx = x + ox, ny = y + oy; if (nx >= 0 && ny >= 0 && nx < rw && ny < rh && before[ny * rw + nx]) { colours[y * rw + x] = before[ny * rw + nx]; break; } }
      }
    }
    colours.forEach((c, i) => skin.set(c ?? CLASS.trim, ((ry + Math.floor(i / rw)) * SIZE + rx + (i % rw)) * 4));
  }
  // One solid trim texel block for the parts without a view (in the bottom row of the back view, under the bumper).
  const TRIM = [SIZE - 2, SIZE - 2];
  for (let y = SIZE - 4; y < SIZE; y++) for (let x = SIZE - 4; x < SIZE; x++) skin.set(CLASS.trim, (y * SIZE + x) * 4);
  const uvOf = name => {
    const [rx, ry, rw, rh] = REGION[name], clamp = (v, hi) => Math.min(hi - 0.5, Math.max(0.5, v));
    return q => { const [u, v] = views[name](q); return [(rx + clamp(u * rw, rw)) / SIZE, (ry + clamp(v * rh, rh)) / SIZE]; };
  };
  const mesh = faces.map(f => { const uv = f.view ? uvOf(f.view) : () => TRIM.map(v => v / SIZE); return f.p.map(p => [...p, ...f.n, ...uv(p)].map(v => +v.toFixed(4))); });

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
