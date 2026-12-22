#!/usr/bin/env node
// Makes three of our own boats from numbers: assets/boats/<id>.json and <id>.png for the open speedboat, the jet ski and the
// swamp airboat. Shapes, colours and names are ours; no real make is copied.
//
//   node crates/oc-water/tools/make-boats-a.mjs [--preview <dir>] [--only <id> | --only lineup]
//
// Frame: y up with y = 0 at the still water, +z ahead, +x left (port). Every hull is one closed skin: outer planking, gunwale,
// inner sides and floor, so water never shows through. The script checks every boat and writes nothing when a check fails.
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { SIZE, C, shade, sub, add, mul, cross, dot, unit, round, Mesh, encodePng } from './boatkit.mjs';

const OUT = resolve(dirname(fileURLToPath(import.meta.url)), '../../../assets/boats');
const lerp = (a, b, t) => a + (b - a) * t;
const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
const mirror = p => [-p[0], p[1], p[2]];
const both = f => { f(1); f(-1); };
const inside = (p, x, y) => { let hit = false; for (let i = 0, j = p.length - 1; i < p.length; j = i++) if (p[i][1] > y !== p[j][1] > y && x < (p[j][0] - p[i][0]) * (y - p[i][1]) / (p[j][1] - p[i][1]) + p[i][0]) hit = !hit; return hit; };

/** A smooth curve through a table without overshoot (Fritsch-Carlson). */
function curve(knots, values) {
  const n = knots.length, d = Array.from({ length: n - 1 }, (_, i) => (values[i + 1] - values[i]) / (knots[i + 1] - knots[i]));
  const m = values.map((_, i) => i === 0 ? d[0] : i === n - 1 ? d[n - 2] : d[i - 1] * d[i] <= 0 ? 0 : 2 * d[i - 1] * d[i] / (d[i - 1] + d[i]));
  return u => {
    const i = clamp(knots.findIndex(k => k > u) - 1, 0, n - 2) || (u >= knots[n - 1] ? n - 2 : 0), h = knots[i + 1] - knots[i], t = clamp((u - knots[i]) / h, 0, 1);
    return values[i] * (1 + 2 * t) * (1 - t) ** 2 + m[i] * h * t * (1 - t) ** 2 + values[i + 1] * t * t * (3 - 2 * t) + m[i + 1] * h * t * t * (t - 1);
  };
}
/** A line along the boat: `at(u)` is a point on its left side, u = 0 at the stern and 1 at the bow. */
function line(knots, { z, x, y }) {
  const fx = Array.isArray(x) ? curve(knots, x) : () => x, fy = Array.isArray(y) ? curve(knots, y) : () => y;
  const at = u => [Math.max(0, fx(u)), fy(u), lerp(z[0], z[1], u)];
  return { at, atZ: v => at(clamp((v - z[0]) / (z[1] - z[0]), 0, 1)), z };
}

// ---- skin ---------------------------------------------------------------------------------------------------------------

const FONT = { A: '010101111101101', B: '110101110101110', D: '110101101101110', E: '111100110100111', G: '111100101101111', I: '111010010010111', K: '101101110101101',
  N: '101111111111101', O: '010101101101010', R: '110101110101101', S: '111100111001111', T: '111010010010010', Y: '101101010010010', W: '101101111111101', 0: '111101101101111',
  1: '010110010010111', 3: '111001011001111', 7: '111001010010010', 9: '111101111001111', '-': '000000111000000' };

/** The 128 x 128 skin: views of the boat above, and in the last eight rows a 4 x 4 field for every flat colour. */
class Skin {
  constructor(views) { this.data = new Uint8Array(SIZE * SIZE * 4); this.views = views; this.flat = []; for (let i = 0; i < SIZE * SIZE; i++) this.data.set(C.trim, i * 4); }
  colour(c) { return typeof c === 'string' ? C[c] : c; }
  /** Metres to texels within a view: a view is { at: [x, y, w, h], from: [a0, b0], to: [a1, b1], on: point => [a, b] }. */
  texel(v, [a, b]) { return [(a - v.from[0]) / (v.to[0] - v.from[0]) * v.at[2], (b - v.from[1]) / (v.to[1] - v.from[1]) * v.at[3]]; }
  fill(name, points, colour) {
    for (const one of [].concat(name)) {
      const v = this.views[one], c = this.colour(colour), p = points.map(q => this.texel(v, q)), [x0, y0, w, h] = v.at;
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) if (inside(p, x + 0.5, y + 0.5)) this.data.set(typeof c === 'function' ? c(x, y) : c, ((y0 + y) * SIZE + x0 + x) * 4);
    }
  }
  rect(name, a0, b0, a1, b1, c) { this.fill(name, [[a0, b0], [a1, b0], [a1, b1], [a0, b1]], c); }
  /** A band along the boat on a view that runs from line to line: `lo` and `hi` are levels, or functions of 0 (at z0) to 1. */
  band(name, z0, z1, lo, hi, c) {
    const at = (l, t) => typeof l === 'function' ? l(t) : l, up = [], down = [];
    for (let i = 0; i <= 24; i++) { const t = i / 24, z = lerp(z0, z1, t); up.push([z, at(hi, t)]); down.unshift([z, at(lo, t)]); }
    this.fill(name, [...up, ...down], c);
  }
  /** Letters of 3 x 5 texels with the middle at (a, b); always readable from left to right. */
  text(name, words, a, b, c, sx = 1, sy = sx) {
    const v = this.views[name], [cx, cy] = this.texel(v, [a, b]), col = this.colour(c), x0 = Math.round(cx - (words.length * 4 - 1) * sx / 2), y0 = Math.round(cy - 2.5 * sy);
    [...words].forEach((l, k) => { for (let y = 0; y < 5 * sy; y++) for (let x = 0; x < 3 * sx; x++) if (FONT[l][Math.floor(y / sy) * 3 + Math.floor(x / sx)] === '1') this.put(v, x0 + k * 4 * sx + x, y0 + y, col); });
  }
  put(v, x, y, c) { if (x >= 0 && y >= 0 && x < v.at[2] && y < v.at[3]) this.data.set(c, ((v.at[1] + y) * SIZE + v.at[0] + x) * 4); }
  uv(n, swatch) {
    const v = this.views[swatch];
    if (v) return p => { const [a, b] = this.texel(v, v.on(p, n)); return [(v.at[0] + clamp(a, 0.5, v.at[2] - 0.5)) / SIZE, (v.at[1] + clamp(b, 0.5, v.at[3] - 0.5)) / SIZE]; };
    const c = this.colour(swatch); if (!c) throw new Error(`no colour ${swatch}`);
    let k = this.flat.indexOf(c.join());
    if (k < 0) { k = this.flat.push(c.join()) - 1; if (k >= 64) throw new Error('too many flat colours'); for (let i = 0; i < 16; i++) this.data.set(c, ((120 + (k >> 5) * 4 + (i >> 2)) * SIZE + (k & 31) * 4 + (i & 3)) * 4); }
    return () => [((k & 31) * 4 + 2) / SIZE, (122 + (k >> 5) * 4) / SIZE];
  }
}
/** Levels between lines of the hull: a point on line i has level i / (n - 1). Stripes drawn on it run with the hull, without steps. */
const between = lines => p => {
  const ys = lines.map(l => l.atZ(p[2])[1]); let i = 0; while (i < ys.length - 2 && p[1] > ys[i + 1]) i++;
  return [p[2], (i + clamp((p[1] - ys[i]) / Math.max(1e-4, ys[i + 1] - ys[i]), 0, 1)) / (ys.length - 1)];
};
/** Both sides of the boat, each with its own picture, so that names read right. */
const sides = (name, lines, z0, z1, [x, y, w, h], next) => ({
  [`left${name}`]: { at: [x, y, w, h], from: [z1, 1], to: [z0, 0], on: between(lines) }, [`right${name}`]: { at: [x + next[0], y + next[1], w, h], from: [z0, 1], to: [z1, 0], on: between(lines) },
});
const above = (at, z0, z1, half) => ({ at, from: [z0, half], to: [z1, -half], on: p => [p[2], p[0]] });
const flat = (at, from, to, on) => ({ at, from, to, on });

// ---- shapes -------------------------------------------------------------------------------------------------------------

const area2 = p => p.reduce((s, a, i) => { const b = p[(i + 1) % p.length]; return s + a[0] * b[1] - b[0] * a[1]; }, 0);
/** Ear clipping of a simple polygon: triangles as indices, counter-clockwise. */
function ears(p) {
  const left = p.map((_, i) => i), out = []; if (area2(p) < 0) left.reverse();
  const turn = (a, b, c) => (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
  for (let guard = 0; left.length > 3 && guard < 999; guard++) {
    const n = left.length;
    for (let i = 0; i < n; i++) {
      const [a, b, c] = [left[(i + n - 1) % n], left[i], left[(i + 1) % n]];
      if (turn(p[a], p[b], p[c]) < 1e-9 || left.some(k => k !== a && k !== b && k !== c && turn(p[a], p[b], p[k]) >= 0 && turn(p[b], p[c], p[k]) >= 0 && turn(p[c], p[a], p[k]) >= 0)) continue;
      out.push([a, b, c]); left.splice(i, 1); break;
    }
  }
  return left.length === 3 ? [...out, left] : out;
}

/** Draws shapes into one part of a boat. */
class Pen extends Mesh {
  constructor(skin) { super((n, s) => skin.uv(n, s)); this.solid = []; }
  /** Remembers which triangles make one closed body, for the checks. */
  body(name, make) { const from = this.triangles.length; make(); this.solid.push([name, from, this.triangles.length]); }
  sheet(points, swatch, back = swatch) { for (let i = 1; i + 1 < points.length; i++) { this.face([points[0], points[i], points[i + 1]], swatch); this.face([points[0], points[i + 1], points[i]], back); } }
  /** A closed skin through rings. A ring lists its left half from the keel to the middle of the deck; the right half mirrors it.
   *  `swatches[k]` colours the strip between line k and k + 1: a name, or (left, z) => name. */
  loft(name, rings, swatches, caps = ['trim', 'trim']) {
    this.body(name, () => {
      const pick = (k, left, z) => typeof swatches[k] === 'function' ? swatches[k](left, z) : swatches[k];
      for (let i = 0; i + 1 < rings.length; i++) for (let k = 0; k + 1 < rings[i].length; k++) {
        const [a, b, c, d] = [rings[i][k], rings[i][k + 1], rings[i + 1][k + 1], rings[i + 1][k]], z = (a[2] + b[2] + c[2] + d[2]) / 4;
        const flip = Math.hypot(...sub(a, c)) > Math.hypot(...sub(b, d)) + 1e-6;
        for (const left of [true, false]) {
          const [p, q, r, s] = left ? [a, b, c, d] : [a, b, c, d].map(mirror), t = left ? f => this.face(f, pick(k, true, z)) : f => this.face([f[0], f[2], f[1]], pick(k, false, z));
          if (flip) { t([p, q, s]); t([q, r, s]); } else { t([p, q, r]); t([p, r, s]); }
        }
      }
      [rings[0], rings.at(-1)].forEach((r, end) => {
        const rim = [...r, ...r.map(mirror).reverse()].filter((p, i, l) => Math.hypot(...sub(p, l[(i + 1) % l.length])) > 1e-6);
        if (rim.length > 2 && r.some(p => p[0] > 1e-4)) for (const t of ears(rim)) this.face((end ? t : [...t].reverse()).map(i => rim[i]), caps[end]);
      });
    });
  }
  /** A box, turned about its middle by yaw (about y) and pitch (about x). `taper` narrows the top. */
  block(at, half, swatch, { yaw = 0, pitch = 0, taper = [1, 1], top = swatch } = {}) {
    const [cy, sy, cp, sp] = [Math.cos(yaw), Math.sin(yaw), Math.cos(pitch), Math.sin(pitch)];
    const p = (i, j, k) => { const x = i * half[0] * (j > 0 ? taper[0] : 1), y0 = j * half[1], z0 = k * half[2] * (j > 0 ? taper[1] : 1), y = y0 * cp - z0 * sp, z = y0 * sp + z0 * cp; return add(at, [x * cy + z * sy, y, z * cy - x * sy]); };
    this.body('block', () => {
      this.quad(p(1, -1, -1), p(1, 1, -1), p(1, 1, 1), p(1, -1, 1), swatch); this.quad(p(-1, -1, 1), p(-1, 1, 1), p(-1, 1, -1), p(-1, -1, -1), swatch);
      this.quad(p(-1, 1, -1), p(-1, 1, 1), p(1, 1, 1), p(1, 1, -1), top); this.quad(p(-1, -1, 1), p(-1, -1, -1), p(1, -1, -1), p(1, -1, 1), swatch);
      this.quad(p(-1, -1, 1), p(1, -1, 1), p(1, 1, 1), p(-1, 1, 1), swatch); this.quad(p(1, -1, -1), p(-1, -1, -1), p(-1, 1, -1), p(1, 1, -1), swatch);
    });
  }
  /** A bent pipe with mitred corners; closed into a ring when `loop`. */
  pipe(points, r, swatch, { sides = 4, loop = false, up = [0, 1, 0] } = {}) {
    const n = points.length, rings = points.map((p, i) => {
      const before = loop || i > 0 ? unit(sub(p, points[(i + n - 1) % n])) : null, after = loop || i < n - 1 ? unit(sub(points[(i + 1) % n], p)) : null;
      const w = unit(add(before ?? after, after ?? before)), stretch = 1 / Math.max(0.5, dot(w, after ?? before));
      let ref = up; if (Math.abs(dot(ref, w)) > 0.95) ref = Math.abs(w[0]) > 0.8 ? [0, 0, 1] : [1, 0, 0];
      const u = unit(cross(ref, w)), v = cross(w, u), rr = Array.isArray(r) ? r[i] : r;
      return Array.from({ length: sides }, (_, k) => { const t = (k + 0.5) / sides * 2 * Math.PI; return add(p, add(mul(u, Math.cos(t) * rr * (sides < 5 ? stretch ** 0.5 : 1)), mul(v, Math.sin(t) * rr * (sides < 5 ? stretch ** 0.5 : 1)))); });
    });
    this.body('pipe', () => {
      for (let i = 0; i < (loop ? n : n - 1); i++) for (let k = 0; k < sides; k++) { const a = rings[i], b = rings[(i + 1) % n], l = (k + 1) % sides; this.quad(a[k], a[l], b[l], b[k], swatch); }
      if (!loop) for (let k = 1; k + 1 < sides; k++) { this.face([rings[0][0], rings[0][k + 1], rings[0][k]], swatch); this.face([rings.at(-1)[0], rings.at(-1)[k], rings.at(-1)[k + 1]], swatch); }
    });
  }
  /** A side outline [z, y, half width] drawn out to both sides of x = `x`. `edge(i)` colours the face after corner i. */
  slab(points, x, edge, side = edge(0)) {
    const tri = ears(points), p = area2(points) > 0 ? points : [...points].reverse(), order = area2(points) > 0;
    this.body('slab', () => {
      for (const [a, b, c] of tri) { const [l, m, n] = [a, b, c].map(i => points[i]); const at = (q, s) => [x + s * q[2], q[1], q[0]];
        this.face([at(l, 1), at(n, 1), at(m, 1)], side); this.face([at(l, -1), at(m, -1), at(n, -1)], side); }
      p.forEach((a, i) => { const b = p[(i + 1) % p.length], k = order ? i : (points.length * 2 - 2 - i) % points.length; this.quad([x - a[2], a[1], a[0]], [x + a[2], a[1], a[0]], [x + b[2], b[1], b[0]], [x - b[2], b[1], b[0]], edge(k)); });
    });
  }
  /** Turned on a lathe about the z axis through `at`: a list of [z, radius] from the back to the front. */
  lathe(at, profile, sides, swatch) {
    const p = ([z, r], k) => { const t = k / sides * 2 * Math.PI; return add(at, [Math.cos(t) * r, Math.sin(t) * r, z]); };
    this.body('lathe', () => {
      for (let k = 0; k < sides; k++) for (let i = 0; i + 1 < profile.length; i++) this.quad(p(profile[i], k), p(profile[i], k + 1), p(profile[i + 1], k + 1), p(profile[i + 1], k), typeof swatch === 'function' ? swatch(i) : swatch);
    });
  }
}

const circle = (c, r, n, phase = 0) => Array.from({ length: n }, (_, i) => { const t = (i + phase) / n * 2 * Math.PI; return [c[0] + Math.sin(t) * r, c[1] + Math.cos(t) * r, c[2]]; });
/** Places on a sloping disc, for steering wheels: `axis` is the column. */
const wheelAt = (c, axis, r, n) => { const u = [1, 0, 0], v = cross(unit(axis), u); return Array.from({ length: n }, (_, i) => { const t = i / n * 2 * Math.PI; return add(c, add(mul(u, Math.cos(t) * r), mul(v, Math.sin(t) * r))); }); };

// ---- the open speedboat -------------------------------------------------------------------------------------------------

function speedboat() {
  const K = [0, 0.25, 0.5, 0.7, 0.85, 0.95, 1], z0 = -3.0, bow = 3.42, FLOOR = 0.05, back = -2.12, front = 0.95;
  const L = {
    keel: line(K, { z: [z0, 2.62], x: 0, y: [-0.36, -0.38, -0.38, -0.34, -0.2, -0.02, 0.14] }),
    chine: line(K, { z: [z0, 2.98], x: [0.92, 0.96, 0.93, 0.74, 0.44, 0.18, 0], y: [-0.07, -0.08, -0.07, 0.01, 0.14, 0.29, 0.4] }),
    spray: line(K, { z: [z0, 3.02], x: [0.99, 1.03, 1.0, 0.81, 0.51, 0.23, 0], y: [-0.04, -0.05, -0.03, 0.05, 0.18, 0.33, 0.44] }),
    flare: line(K, { z: [z0, 3.2], x: [1.05, 1.1, 1.08, 0.9, 0.58, 0.26, 0], y: [0.22, 0.24, 0.28, 0.36, 0.49, 0.62, 0.7] }),
    sheer: line(K, { z: [z0, bow], x: [1.07, 1.16, 1.18, 1.09, 0.84, 0.49, 0], y: [0.5, 0.54, 0.61, 0.72, 0.83, 0.91, 0.95] }),
  };
  const crown = curve([-3, 0.9, 1.35, 2.2, bow], [0.05, 0.2, 0.2, 0.11, 0.03]);
  const deckAt = (x, z) => { const [xs, ys] = L.sheer.atZ(z), t = clamp(Math.abs(x) / Math.max(0.01, xs - 0.05), 0, 1); return ys + 0.03 + crown(z) * (1 - t * t); };
  const wall = z => L.sheer.atZ(z)[0] - 0.2;
  const v = { ...sides('', [L.spray, L.sheer], -3.02, 3.44, [0, 0, 128, 28], [0, 28]), deck: above([0, 56, 128, 40], -3.02, 3.44, 1.2), dash: flat([0, 96, 32, 16], [0.95, 0.93], [-0.95, 0.45], p => [p[0], p[1]]),
    transom: flat([32, 96, 48, 24], [1.1, 0.56], [-1.1, -0.4], p => [p[0], p[1]]), cowl: flat([80, 96, 32, 24], [-3.0, 1.16], [-3.68, 0.4], p => [p[2], p[1]]), lining: flat([0, 112, 32, 8], [back, 0.75], [front, FLOOR], p => [p[2], p[1]]) };
  const s = new Skin(v), cream = [232, 219, 192, 255], tan = [164, 94, 52, 255], teak = [186, 132, 80, 255], seam = [122, 78, 46, 255], hood = [50, 54, 62, 255], pane = [104, 146, 168, 255], under = [40, 48, 66, 255];
  // Topsides: body paint, a white flash that grows towards the stern with a thin line below it, a dark rub rail.
  for (const side of ['left', 'right']) {
    s.rect(side, -9, -9, 9, 9, 'paint');
    s.band(side, -3.1, 2.9, t => 0.56 + 0.13 * t, t => 0.8 - 0.09 * t, 'white'); s.band(side, -3.1, 2.2, 0.46, 0.5, 'white');
    s.band(side, -3.1, 3.6, 0.88, 2, hood); s.band(side, -3.1, 3.6, -1, 0.05, shade(C.paint, 0.6));
    s.text(side, 'SKERRY', -1.75, 0.25, 'white', 1, 2); s.text(side, 'S-19', 1.75, 0.27, 'white', 1, 2);
  }
  // Deck: white with two racing stripes, teak in the cockpit.
  s.rect('deck', -9, -9, 9, 9, 'white'); both(k => s.rect('deck', 0.9, k * 0.13, 3.3, k * 0.37, 'paint'));
  s.rect('deck', back - 0.02, -9, front + 0.02, 9, (x, y) => y % 4 === 1 ? seam : shade(teak, 1 + (((x + (y >> 2) * 11) >> 4) * 5 + (y >> 2) * 3) % 4 * 0.05 - 0.08));
  s.rect('deck', 1.72, -0.27, 2.3, 0.27, 'grey'); s.rect('deck', 1.8, -0.2, 2.24, 0.2, [150, 176, 186, 255]);
  s.rect('deck', -9, -9, back - 0.02, 9, cream);
  // Lining of the cockpit: cream with a tan pad and a dark foot.
  s.rect('lining', -9, -9, 9, 9, cream); s.rect('lining', -9, 0.28, 9, 0.5, tan); s.rect('lining', -9, -9, 9, 0.13, hood);
  // Dashboard: dark panel, round clocks, a chart plotter with a blue sea, a glove box.
  s.rect('dash', -9, -9, 9, 9, cream); s.rect('dash', -0.9, 0.58, 0.9, 0.88, hood);
  for (const x of [-0.7, -0.52, -0.34]) { s.rect('dash', x - 0.06, 0.68, x + 0.06, 0.8, 'white'); s.rect('dash', x - 0.01, 0.72, x + 0.05, 0.75, 'red'); }
  s.rect('dash', -0.2, 0.62, 0.16, 0.84, 'blue'); s.rect('dash', -0.02, 0.68, 0.1, 0.78, [96, 168, 92, 255]); s.rect('dash', 0.36, 0.62, 0.82, 0.8, tan);
  s.rect('transom', -9, -9, 9, 9, 'paint'); s.rect('transom', -9, -9, 9, -0.02, under); s.rect('transom', -9, 0.42, 9, 9, 'white'); s.rect('transom', -0.32, -9, 0.32, 0.46, hood);
  both(k => { s.rect('transom', k * 0.94, 0.3, k * 1.06, 0.4, 'tail'); s.text('transom', 'S-19', k * 0.66, 0.26, 'white'); });
  // Outboard: dark hood, a slash of body paint, a white line, air slots.
  s.rect('cowl', 9, -9, -9, 9, hood); s.fill('cowl', [[-2.9, 0.8], [-3.7, 0.94], [-3.7, 1.1], [-2.9, 0.92]], 'paint'); s.fill('cowl', [[-2.9, 0.75], [-3.7, 0.89], [-3.7, 0.93], [-2.9, 0.79]], 'white');
  for (let i = 0; i < 4; i++) s.rect('cowl', -3.5 - i * 0.045, 0.62, -3.52 - i * 0.045, 0.78, 'black');

  const hull = new Pen(s);
  const cut = [back, front], zs = [z0, -2.6, back, -1.4, -0.7, 0, 0.5, front, 1.3, 1.75, 2.2, 2.6, 2.95, 3.22, bow];
  const rings = zs.flatMap(z => {
    const u = (z - z0) / (bow - z0), outer = [L.keel, L.chine, L.spray, L.flare, L.sheer].map(l => l.at(u)), [xs, ys] = outer[4], w = Math.max(0, wall(z));
    const lip = [Math.max(0, xs - 0.05), ys + 0.03, z], deck = [lip, [xs * 0.62, deckAt(xs * 0.62, z), z], [xs * 0.3, deckAt(xs * 0.3, z), z], [0, deckAt(0, z), z]];
    const well = [lip, [w, ys + 0.03, z], [w - 0.05, FLOOR, z], [0, FLOOR, z]];
    return z === back ? [[...outer, ...deck], [...outer, ...well]] : z === front ? [[...outer, ...well], [...outer, ...deck]] : [[...outer, ...(z > back && z < front ? well : deck)]];
  });
  const flank = left => left ? 'left' : 'right', open = z => z > back && z < front;
  // The deck lines change meaning in the cockpit: top of the coaming, inner wall, floor. The two steps are the end walls.
  hull.loft('shell', rings, ['bottom', 'white', flank, flank, 'white', (l, z) => z === front ? 'dash' : open(z) ? 'white' : z === back ? cream : 'deck', (l, z) => z === front ? 'dash' : z === back ? cream : open(z) ? 'lining' : 'deck', (l, z) => z === front ? 'dash' : z === back ? cream : 'deck']
    .map(c => c === 'bottom' ? under : c), ['transom', 'white']);
  // Windscreen: a wrapped, raked pane with a metal frame.
  const foot = [[0, 1.36], [0.46, 1.26], [0.8, 0.86], [0.93, 0.1]].map(([x, z]) => [x, deckAt(Math.min(x, 0.95), z) - 0.02, z]), crest = [[0, 1.42, 0.94], [0.42, 1.4, 0.86], [0.74, 1.3, 0.5], [0.92, 0.82, -0.12]];
  const glass = new Pen(s);
  for (let i = 0; i < 3; i++) both(k => { const q = [foot[i], foot[i + 1], crest[i + 1], crest[i]].map(p => k > 0 ? p : mirror(p)); if (k < 0) q.reverse();
    glass.sheet(q, pane); const at = (a, b, t) => add(mul(a, 1 - t), mul(b, t)), [a, b, c, d] = q, off = mul(unit(cross(sub(b, a), sub(d, a))), 0.006);
    if (i < 2) glass.face([at(a, b, 0.25), at(a, b, 0.5), at(d, c, 0.7)].map(p => add(at(p, at(a, c, 0.5), 0.12), off)), [176, 208, 218, 255]); });
  hull.pipe([...crest.slice(1).reverse().map(mirror), ...crest], 0.022, 'metal', { sides: 4 });
  both(k => { for (const i of [1, 2]) hull.pipe([foot[i], crest[i]].map(p => k > 0 ? p : mirror(p)), 0.018, 'metal', { sides: 3 }); });
  // Seats: two buckets in front, a bench behind.
  const bucket = (x, z) => {
    hull.block([x, 0.16, z - 0.06], [0.13, 0.12, 0.16], hood);
    hull.slab([[z + 0.24, 0.29, 0.22], [z + 0.28, 0.36, 0.24], [z + 0.24, 0.43, 0.25], [z - 0.17, 0.4, 0.26], [z - 0.3, 0.86, 0.24], [z - 0.35, 0.99, 0.17], [z - 0.41, 0.97, 0.17], [z - 0.42, 0.84, 0.22], [z - 0.31, 0.28, 0.24]], x, i => i === 6 || i === 7 ? hood : cream, cream);
    hull.block([x, 0.45, z + 0.04], [0.15, 0.015, 0.19], tan); hull.block([x, 0.7, z - 0.235], [0.14, 0.2, 0.02], tan, { pitch: -0.27, taper: [0.85, 1] });
  };
  bucket(-0.46, 0.0); bucket(0.46, 0.0);
  hull.slab([[-1.36, FLOOR - 0.01, 0.86], [-1.33, 0.42, 0.86], [-1.84, 0.4, 0.86], [-1.96, 0.8, 0.86], [-2.14, 0.8, 0.86], [-2.14, FLOOR - 0.01, 0.86]], 0, i => i === 0 ? 'white' : cream, cream);
  both(k => { hull.block([k * 0.42, 0.425, -1.59], [0.33, 0.015, 0.2], tan); hull.block([k * 0.42, 0.62, -1.89], [0.33, 0.13, 0.02], tan, { pitch: -0.28 }); });
  // Console by the helm, throttle, engine box pad.
  hull.slab([[1.0, 0.3, 0.3], [1.0, 0.82, 0.3], [0.8, 0.8, 0.27], [0.7, 0.64, 0.27], [0.86, 0.3, 0.26]], -0.46, i => i === 2 ? 'dash' : cream, cream);
  hull.pipe([[-0.86, 0.5, 0.34], [-0.86, 0.72, 0.42]], 0.02, 'metal', { sides: 3 }); hull.block([-0.86, 0.74, 0.43], [0.03, 0.035, 0.03], 'red');
  hull.block([0, 0.62, -2.52], [0.82, 0.05, 0.36], cream, { taper: [0.95, 0.9] }); both(k => hull.block([k * 0.41, 0.68, -2.52], [0.34, 0.015, 0.29], tan));
  // Rails, cleats, side lamps (red to port), swimming platforms with a ladder.
  both(k => {
    const at = (z, out, up) => { const [x, y] = L.sheer.atZ(z); return [k * (x - out), y + up, z]; };
    hull.pipe([at(1.5, 0.1, 0.03), at(1.75, 0.1, 0.22), at(2.5, 0.12, 0.25), at(3.08, 0.12, 0.24), [0, 1.17, 3.3]], 0.02, 'metal', { sides: 4 });
    hull.pipe([at(2.5, 0.12, 0.02), at(2.5, 0.12, 0.25)], 0.017, 'metal', { sides: 3 });
    hull.block(at(3.02, 0.17, 0.08), [0.04, 0.035, 0.08], k > 0 ? 'tail' : [40, 150, 76, 255]);
    for (const z of [-2.75, 0.6]) hull.block(at(z, 0.09, 0.06), [0.025, 0.03, 0.1], 'metal');
    hull.block([k * 0.69, 0.15, -3.2], [0.3, 0.03, 0.22], 'white', { top: teak });
    hull.pipe([[k * 0.5, 0.0, -3.0], [k * 0.5, 0.13, -3.3]], 0.025, 'metal', { sides: 3 });
  });
  both(k => hull.pipe([[-0.69 + k * 0.13, 0.42, -3.03], [-0.69 + k * 0.13, 0.42, -3.44], [-0.69 + k * 0.13, -0.34, -3.44]], 0.018, 'metal', { sides: 3 }));
  for (const y of [-0.05, -0.28]) hull.pipe([[-0.82, y, -3.44], [-0.56, y, -3.44]], 0.018, 'metal', { sides: 3 });
  hull.pipe([[0.0, 0.93, 3.36], [0.0, 1.0, 3.44]], 0.03, 'metal', { sides: 4 });
  hull.pipe([[0.98, 0.56, -2.86], [0.98, 1.34, -2.94]], 0.014, 'metal', { sides: 3 }); hull.block([0.98, 1.36, -2.94], [0.03, 0.035, 0.03], 'head');
  hull.block([0, 0.24, -3.03], [0.2, 0.26, 0.05], 'metal');

  const motor = new Pen(s), px = -3.28;
  motor.loft('cowl', [[-3.66, 0.62, 0.98, 0.15, 0.1], [-3.58, 0.54, 1.1, 0.2, 0.13], [-3.3, 0.5, 1.15, 0.23, 0.15], [-3.12, 0.52, 1.08, 0.22, 0.14], [-3.04, 0.6, 0.94, 0.17, 0.11]].map(([z, lo, hi, w, t]) => [[0, lo, z], [w * 0.8, lo, z], [w, lo + 0.1, z], [w, hi - 0.14, z], [t, hi, z], [0, hi + 0.01, z]]),
    [hood, hood, 'cowl', 'cowl', 'cowl'], [hood, hood]);
  motor.slab([[-3.18, 0.56, 0.1], [-3.5, 0.56, 0.1], [-3.44, -0.3, 0.055], [-3.2, -0.3, 0.055]], 0, () => [66, 70, 78, 255]);
  motor.block([0, -0.12, -3.38], [0.13, 0.015, 0.22], [66, 70, 78, 255]);
  motor.lathe([0, -0.42, 0], [[-3.52, 0], [-3.5, 0.075], [-3.2, 0.085], [-3.02, 0]], 6, [66, 70, 78, 255]);
  motor.slab([[-3.3, -0.3, 0.05], [-3.42, -0.3, 0.05], [-3.42, -0.45, 0.04], [-3.3, -0.45, 0.04]], 0, () => [66, 70, 78, 255]); motor.slab([[-3.2, -0.48, 0.015], [-3.34, -0.64, 0.015], [-3.42, -0.64, 0.015], [-3.42, -0.48, 0.015]], 0, () => [66, 70, 78, 255]);
  const prop = new Pen(s); prop.lathe([0, -0.42, 0], [[-3.62, 0], [-3.6, 0.05], [-3.51, 0.06], [-3.5, 0]], 6, 'metal');
  for (let i = 0; i < 3; i++) blade(prop, [0, -0.42, -3.56], i / 3 * 2 * Math.PI, [[0.04, 0.05, 0.9], [0.13, 0.09, 0.7], [0.19, 0.04, 0.5]], 0.012, () => 'metal');
  const wheel = new Pen(s), hub = [-0.46, 0.77, 0.42], axis = unit([0, 0.5, -0.87]);
  wheel.pipe(wheelAt(hub, axis, 0.17, 10), 0.02, 'black', { sides: 3, loop: true, up: axis });
  const spokes = wheelAt(hub, axis, 0.16, 3); for (const p of spokes) wheel.pipe([hub, p], 0.016, 'metal', { sides: 3 });
  wheel.pipe([add(hub, mul(axis, 0.02)), add(hub, mul(axis, -0.36))], [0.045, 0.03], hood, { sides: 4 });

  return {
    skin: s, lines: L, tint: [0.86, 0.16, 0.15],
    out: { id: 'skerry_speedboat', name: 'Skerry Speedboat', size: [2.36, 1.33, 6.42], waterline: 0.38, mass: 1250, drive: 'outboard', topSpeed: 25, reverse: 4, accelTime: 4.2, turnRate: 0.85, planeSpeed: 8.5, draught: 0.64,
      thrust: [0, -0.42, -3.58], deckY: FLOOR,
      deck: outline(back + 0.02, front - 0.02, 9, z => wall(z) - 0.07),
      seats: [{ at: [-0.46, 0.51, -0.02], yaw: 0, pose: 'sit' }, { at: [0.46, 0.51, -0.02], yaw: 0, pose: 'sit' }, { at: [-0.42, 0.5, -1.66], yaw: 0, pose: 'sit' }, { at: [0.42, 0.5, -1.66], yaw: 0, pose: 'sit' }],
      board: [[-0.69, 0.18, -3.25], [0.69, 0.18, -3.25], [-1.12, 0.62, -0.7], [1.12, 0.62, -0.7]] },
    floats: [[0, -2.8], [0.85, -2.8], [0, -1.2], [0.9, -1.2], [0, 0.4], [0.82, 0.4], [0, 1.6], [0.45, 1.6], [0, 2.4]],
    solids: [[[0, -0.14, -1.4], [0.98, 0.18, 1.58]], [[0, -0.1, 0.95], [0.78, 0.14, 0.77]], [[1.05, 0.33, -1.0], [0.09, 0.26, 1.95]], [[-1.05, 0.33, -1.0], [0.09, 0.26, 1.95]], [[0, 0.33, -2.56], [0.95, 0.3, 0.42]],
      [[0, 0.5, 1.4], [0.88, 0.36, 0.44]], [[0, 0.56, 2.3], [0.55, 0.36, 0.48]], [[0, 0.68, 3.0], [0.18, 0.26, 0.26]], [[0, 0.8, -3.35], [0.22, 0.36, 0.3]]],
    parts: [['hull', hull, [0, 0, 0], [0, 1, 0]], ['glass', glass, [0, 1, 1], [0, 1, 0]], ['outboard', motor, [0, 0, px], [0, 1, 0]], ['propeller', prop, [0, -0.42, -3.56], [0, 0, 1]], ['handlebar', wheel, hub, axis]],
  };
}

/** A propeller blade in the x-y plane about the z axis: `list` of [radius, half chord, pitch angle]. */
function blade(pen, c, angle, list, thick, swatch) {
  const out = [Math.sin(angle), Math.cos(angle), 0], side = [Math.cos(angle), -Math.sin(angle), 0];
  const ring = ([r, h, a]) => { const chord = add(mul(side, Math.cos(a)), [0, 0, Math.sin(a)]), n = cross(out, chord), m = add(c, mul(out, r)); return [add(m, mul(chord, h)), add(m, mul(n, thick)), add(m, mul(chord, -h)), add(m, mul(n, -thick))]; };
  const rings = list.map(ring);
  pen.body('blade', () => {
    for (let i = 0; i + 1 < rings.length; i++) for (let k = 0; k < 4; k++) { const l = (k + 1) % 4; pen.quad(rings[i][k], rings[i][l], rings[i + 1][l], rings[i + 1][k], swatch(i)); }
    pen.quad(...[...rings[0]].reverse(), swatch(0)); pen.quad(...rings.at(-1), swatch(rings.length - 2));
  });
}

/** A walkable outline, symmetric, counter-clockwise seen from above (ahead, left, back, right). */
function outline(z0, z1, n, half) {
  const left = Array.from({ length: n }, (_, i) => { const z = lerp(z1, z0, i / (n - 1)); return [half(z), z]; });
  return [...left, ...[...left].reverse().map(([x, z]) => [-x, z])].map(p => p.map(round));
}

// ---- the jet ski --------------------------------------------------------------------------------------------------------

function jetski() {
  const K = [0, 0.3, 0.55, 0.75, 0.92, 1], z0 = -1.55, bow = 1.62, WELL = 0.09;
  const L = {
    keel: line(K, { z: [z0, 1.16], x: 0, y: [-0.29, -0.3, -0.29, -0.22, -0.05, 0.08] }),
    chine: line(K, { z: [z0, 1.38], x: [0.43, 0.47, 0.45, 0.34, 0.14, 0], y: [-0.13, -0.13, -0.1, -0.01, 0.15, 0.24] }),
    low: line(K, { z: [z0, 1.55], x: [0.52, 0.57, 0.56, 0.46, 0.23, 0], y: [0.06, 0.07, 0.09, 0.17, 0.31, 0.38] }),
    rail: line(K, { z: [z0, 1.62], x: [0.55, 0.61, 0.6, 0.5, 0.26, 0], y: [0.13, 0.15, 0.17, 0.25, 0.38, 0.44] }),
    top: line(K, { z: [z0, 1.6], x: [0.5, 0.55, 0.54, 0.44, 0.21, 0], y: [0.18, 0.24, 0.27, 0.34, 0.45, 0.49] }),
  };
  // The hood in front of the rider rises to the handlebar; the saddle stands in two steps on its box.
  const H = [0, 0.22, 0.45, 0.78, 1], hood = {
    base: line(H, { z: [-0.12, 1.55], x: [0.24, 0.43, 0.43, 0.27, 0], y: [0.2, 0.24, 0.27, 0.36, 0.44] }), crease: line(H, { z: [0.0, 1.53], x: [0.2, 0.41, 0.41, 0.24, 0], y: [0.46, 0.55, 0.56, 0.52, 0.49] }),
    brow: line(H, { z: [0.12, 1.46], x: [0.13, 0.21, 0.24, 0.13, 0], y: [0.62, 0.82, 0.77, 0.62, 0.53] }), ridge: line(H, { z: [0.14, 1.44], x: 0, y: [0.64, 0.86, 0.82, 0.66, 0.54] }),
  };
  const saddle = [[-1.26, 0.58, 0.13], [-1.18, 0.74, 0.15], [-0.86, 0.735, 0.17], [-0.6, 0.71, 0.17], [-0.52, 0.63, 0.17], [-0.12, 0.6, 0.14], [0.2, 0.68, 0.1]], SK = saddle.map(p => (p[0] + 1.26) / 1.46);
  const cushion = line(SK, { z: [-1.26, 0.2], x: 0.2, y: saddle.map(p => p[1] - 0.13) }), boxFoot = line([0, 1], { z: [-1.26, 0.2], x: 0.2, y: 0.4 });
  const v = { ...sides('', [L.chine, L.low, L.top], -1.6, 1.64, [0, 0, 128, 20], [0, 20]), ...sides('hood', [hood.base, hood.crease, hood.brow], -0.14, 1.56, [0, 40, 64, 24], [64, 0]), deck: above([0, 64, 128, 32], -1.6, 1.64, 0.64),
    seat: above([0, 96, 48, 24], -1.26, 0.2, 0.2), ...sides('box', [boxFoot, cushion], -1.26, 0.2, [48, 96, 40, 12], [40, 0]) };
  const s = new Skin(v), dark = [38, 40, 46, 255], mat = [66, 70, 78, 255], sun = [244, 188, 44, 255], glow = [58, 84, 104, 255];
  for (const side of ['left', 'right']) {
    // Hull: dark below with the name, a yellow line, a dark rub rail; the paint begins above.
    s.rect(side, -9, -9, 9, 9, 'paint'); s.band(side, -1.7, 1.7, -1, 0.5, dark); s.band(side, -1.7, 1.7, 0.5, 0.62, sun); s.band(side, -1.7, 1.7, 0.62, 0.8, dark); 
    s.fill(side, [[0.6, -1], [0.92, 0.62], [1.7, 0.62], [1.7, -1]], 'paint');
    // Hood: a white wing over a dark crease, lamps at its tip.
    const h = `${side}hood`; s.rect(h, -9, -9, 9, 9, 'paint'); s.band(h, -0.2, 1.6, -1, 0.1, dark); s.band(h, -0.2, 1.36, 0.43, 0.5, dark); s.fill(h, [[-0.05, 0.5], [0.14, 0.8], [0.78, 0.8], [0.98, 0.5]], 'white'); s.fill(h, [[0.86, 0.8], [1.02, 0.8], [1.2, 0.5], [1.06, 0.5]], sun);
    s.band(h, 1.2, 1.44, 0.5, 0.84, 'head');
    const b = `${side}box`; s.rect(b, -9, -9, 9, 9, 'paint'); s.band(b, -2, 1, -1, 0.1, dark); s.band(b, -2, 1, 0.86, 2, 'white'); s.text(b, 'GANNET', -0.7, 0.47, 'white');
  }
  s.rect('deck', -9, -9, 9, 9, (x, y) => (x + (y & 1)) % 3 === 0 ? dark : mat); // ribbed foot mats
  s.rect('deck', 0.1, -0.5, 1.7, 0.5, 'paint'); both(k => s.rect('deck', 0.9, k * 0.03, 1.7, k * 0.1, 'white')); for (const z of [0.98, 1.08]) s.rect('deck', z, -0.12, z + 0.05, 0.12, dark);
  s.rect('seat', -9, -9, 9, 9, dark); both(k => s.rect('seat', -9, k * 0.09, 9, k * 0.13, sun)); for (const z of [-1.0, -0.88, -0.76, -0.4, -0.28, -0.16]) s.rect('seat', z, -0.08, z + 0.03, 0.08, [84, 86, 94, 255]);

  const hull = new Pen(s), flank = left => left ? 'left' : 'right', wing = left => left ? 'lefthood' : 'righthood';
  const zs = [z0, -1.27, -0.8, -0.3, 0.1, 0.45, 0.75, 1.0, 1.22, 1.4, 1.53, bow], stern = -1.27;
  const rings = zs.flatMap(z => {
    const u = (z - z0) / (bow - z0), outer = [L.keel, L.chine, L.low, L.rail, L.top].map(l => l.at(u)), [xt, yt, zt] = outer[4], low = L.top.at(0)[1];
    const step = Math.max(0, xt - 0.05), up = curve([-1.27, 0.1, 0.45, bow], [WELL, WELL, 0.24, 0.48])(z), bed = curve([-1.27, 0, 0.45, 0.8, bow], [0.42, 0.44, 0.44, 0.4, 0.49])(z), w = Math.min(0.21, xt * 0.5);
    const riding = [[step, yt - 0.01, zt], [Math.max(w, step - 0.03), Math.min(up, yt), zt], [w, Math.min(up, yt), zt], [w * 0.95, Math.max(bed, yt - 0.01), zt], [0, Math.max(bed, yt - 0.01), zt]];
    const plate = [[step, low, zt], [0.4, low, zt], [0.22, low, zt], [0.2, low, zt], [0, low, zt]];
    return z === z0 ? [[...outer, ...plate]] : z === stern ? [[...outer, ...plate], [...outer, ...riding]] : [[...outer, ...riding]];
  });
  hull.loft('shell', rings, [dark, flank, flank, flank, 'paint', 'paint', 'deck', () => 'paint', (l, z) => z === stern ? 'paint' : z < stern ? 'deck' : 'paint'], [dark, 'paint']);
  hull.loft('hood', [0, 0.1, 0.2, 0.32, 0.46, 0.6, 0.74, 0.87, 0.95, 1].map(u => { const p = [hood.base, hood.crease, hood.brow, hood.ridge].map(l => l.at(u)); return [[0, p[0][1], p[0][2]], ...p]; }), [dark, wing, wing, 'deck'], [dark, 'paint']);
  hull.loft('saddle', saddle.map(([z, y, w]) => [[0, 0.4, z], [0.195, 0.4, z], [0.215, y - 0.13, z], [w, y - 0.015, z], [0, y, z]]), [dark, left => left ? 'leftbox' : 'rightbox', dark, 'seat'], [dark, dark]);
  hull.block([0, 0.5, -1.27], [0.13, 0.03, 0.02], 'tail');
  // A dark low screen, mirrors, grab handle, rails under the nose, side sponsons, the pump.
  const screen = [[[0.235, 0.78, 0.8], [0, 0.8, 0.94]], [[0.2, 1.0, 0.5], [0, 1.05, 0.56]]], glass = new Pen(s);
  both(k => { const m = p => k > 0 ? p : mirror(p), [[a, b], [c, d]] = screen, q = [b, a, c, d].map(m); if (k < 0) q.reverse(); glass.sheet(q, glow);
    const e = [a, [0.26, 0.76, 0.5], c].map(m); if (k < 0) e.reverse(); glass.sheet(e, glow); });
  both(k => {
    hull.pipe([[k * 0.24, 0.7, 0.66], [k * 0.4, 0.86, 0.62]], 0.022, dark, { sides: 3 }); hull.block([k * 0.43, 0.9, 0.61], [0.09, 0.05, 0.045], 'paint', { yaw: -k * 0.25, taper: [0.8, 0.8] });
    hull.block([k * 0.43, 0.9, 0.563], [0.07, 0.036, 0.006], [170, 196, 210, 255], { yaw: -k * 0.25 });
    hull.slab([[-1.4, -0.1, 0.03], [-0.75, -0.1, 0.03], [-0.6, 0.0, 0.02], [-1.42, 0.02, 0.03]], k * 0.53, () => sun);
    hull.block([k * 0.42, 0.21, -1.42], [0.05, 0.035, 0.12], sun);
  });
  hull.pipe([[-0.17, 0.62, -1.18], [-0.17, 0.78, -1.34], [0.17, 0.78, -1.34], [0.17, 0.62, -1.18]], 0.025, sun, { sides: 4 });
  hull.pipe([[-0.14, 0.18, -1.57], [-0.14, -0.12, -1.62], [0.14, -0.12, -1.62], [0.14, 0.18, -1.57]], 0.018, 'metal', { sides: 3 });
  hull.pipe([[0, 0.4, 1.57], [0, 0.42, 1.67], [0, 0.49, 1.58]], 0.016, 'metal', { sides: 3 });
  hull.lathe([0, -0.08, 0], [[-1.66, 0], [-1.66, 0.1], [-1.5, 0.12], [-1.5, 0]], 8, 'grey');
  const nozzle = new Pen(s); nozzle.lathe([0, -0.08, 0], [[-1.8, 0], [-1.8, 0.065], [-1.65, 0.085], [-1.62, 0]], 8, i => i === 0 ? 'black' : 'metal');
  const bar = new Pen(s), pivot = [0, 0.84, 0.42], axis = unit([0, 0.9, -0.42]);
  bar.pipe([[0, 0.8, 0.44], [0, 0.95, 0.37]], [0.07, 0.055], dark, { sides: 6 });
  bar.pipe([[-0.24, 1.0, 0.27], [-0.1, 0.96, 0.36], [0.1, 0.96, 0.36], [0.24, 1.0, 0.27]], 0.024, 'metal', { sides: 4 });
  both(k => { bar.pipe([[k * 0.22, 0.995, 0.28], [k * 0.39, 1.01, 0.2]], 0.032, 'black', { sides: 5 }); bar.pipe([[k * 0.23, 0.99, 0.33], [k * 0.37, 1.0, 0.28]], 0.012, 'metal', { sides: 3 }); });
  bar.block([0, 0.99, 0.35], [0.1, 0.035, 0.07], dark, { pitch: 0.45, taper: [0.85, 0.85], top: [70, 150, 190, 255] });

  return {
    skin: s, lines: L, tint: [0.12, 0.62, 0.68],
    out: { id: 'gannet_jetski', name: 'Gannet Jet Ski', size: [1.22, 1.16, 3.17], waterline: 0.3, mass: 330, drive: 'jet', topSpeed: 29, reverse: 3, accelTime: 2.6, turnRate: 1.5, planeSpeed: 6, draught: 0.3,
      thrust: [0, -0.08, -1.8], deckY: WELL, deck: outline(-1.5, 0.42, 7, z => L.top.atZ(z)[0] - 0.06),
      seats: [{ at: [0, 0.71, -0.22], yaw: 0, pose: 'astride' }, { at: [0, 0.8, -0.82], yaw: 0, pose: 'astride' }], board: [[0, 0.2, -1.5], [0.5, 0.26, -0.5], [-0.5, 0.26, -0.5]] },
    floats: [[0, -1.4], [0.4, -1.4], [0, -0.5], [0.43, -0.5], [0, 0.4], [0.34, 0.4], [0, 0.9]],
    solids: [[[0, -0.08, -0.55], [0.5, 0.19, 0.98]], [[0, 0.08, 0.8], [0.32, 0.22, 0.4]], [[0, 0.44, -0.5], [0.21, 0.27, 0.74]], [[0, 0.52, 0.6], [0.32, 0.3, 0.42]], [[0, 0.42, 1.25], [0.15, 0.14, 0.24]]],
    parts: [['hull', hull, [0, 0, 0], [0, 1, 0]], ['glass', glass, [0, 0.8, 0.8], [0, 1, 0]], ['handlebar', bar, pivot, axis], ['rudder', nozzle, [0, -0.08, -1.62], [0, 1, 0]]],
  };
}

// ---- the swamp airboat --------------------------------------------------------------------------------------------------

function airboat() {
  const K = [0, 0.15, 0.5, 0.72, 0.88, 1], z0 = -2.6, bow = 2.6, FLOOR = 0.03, HUB = [0, 1.46, -1.86], CAGE = 1.12;
  const L = {
    keel: line(K, { z: [z0, 2.44], x: 0, y: [-0.13, -0.14, -0.14, -0.12, 0.04, 0.27] }),
    bilge: line(K, { z: [z0, 2.46], x: [0.98, 1.0, 1.0, 0.98, 0.92, 0.84], y: [-0.13, -0.14, -0.14, -0.12, 0.04, 0.27] }),
    side: line(K, { z: [z0, 2.5], x: [1.06, 1.08, 1.08, 1.06, 1.0, 0.91], y: [-0.05, -0.06, -0.06, -0.04, 0.12, 0.35] }),
    top: line(K, { z: [z0, bow], x: [1.11, 1.14, 1.14, 1.12, 1.06, 0.96], y: [0.36, 0.36, 0.37, 0.41, 0.51, 0.6] }),
  };
  const v = { ...sides('', [L.side, L.top], -2.62, 2.62, [0, 0, 128, 28], [0, 28]), deck: above([0, 56, 128, 40], -2.62, 2.62, 1.16), fin: flat([0, 96, 24, 24], [-2.12, 2.24], [-2.68, 0.68], p => [p[2], p[1]]), fin2: flat([24, 96, 24, 24], [-2.68, 2.24], [-2.12, 0.68], p => [p[2], p[1]]),
    back: flat([48, 96, 40, 12], [1.12, 0.38], [-1.12, -0.14], p => [p[0], p[1]]), front: flat([48, 108, 40, 12], [-1.0, 0.6], [1.0, 0.2], p => [p[0], p[1]]), tank: flat([88, 96, 24, 16], [-0.4, 0.8], [0.4, 0.4], p => [Math.abs(p[0]) > 0.39 ? p[2] : p[0], p[1]]) };
  const s = new Skin(v), alu = [178, 184, 186, 255], plate = [128, 134, 136, 255], tan = [186, 138, 82, 255], hide = [122, 80, 46, 255], dark = [44, 46, 50, 255], wire = [188, 194, 196, 255], rust = [152, 82, 46, 255];
  for (const side of ['left', 'right']) {
    s.rect(side, -9, -9, 9, 9, 'paint'); s.band(side, -2.7, 2.7, 0.88, 2, alu); s.band(side, -2.7, 2.7, 0.83, 0.88, shade(C.paint, 0.55)); s.band(side, -2.7, 2.7, -1, 0.1, alu);
    for (const z of [-2.5, -1.02, 0.86]) s.rect(side, z, 0.1, z + 0.04, 0.83, shade(C.paint, 0.62));
    // Three broad reed blades sweep up to the bow; the name and number are big enough to read from the bank.
    for (let i = 0; i < 3; i++) s.fill(side, [[1.02 + i * 0.4, 0.1], [1.24 + i * 0.4, 0.1], [1.72 + i * 0.4, 0.83], [1.6 + i * 0.4, 0.83]], 'white');
    s.text(side, 'REED', -0.08, 0.47, 'white', 2, 3); s.text(side, 'A-73', -1.75, 0.47, 'white', 2, 3);
  }
  // Tread plate on the floor with welded ribs, painted front deck.
  s.rect('deck', -9, -9, 9, 9, (x, y) => (x + y * 2) % 4 === 0 ? alu : plate); for (let z = -2.4; z < 1.6; z += 0.8) s.rect('deck', z, -9, z + 0.05, 9, dark);
  s.rect('deck', 1.72, -9, 9, 9, 'paint'); s.rect('deck', 1.72, -9, 1.8, 9, alu); s.fill('deck', [[1.9, 0.72], [2.45, 0.66], [2.45, -0.66], [1.9, -0.72]], (x, y) => (x + y) % 2 ? dark : [70, 74, 78, 255]);
  s.rect('back', -9, -9, 9, 9, 'paint'); s.rect('back', -9, 0.3, 9, 9, alu); s.rect('back', -9, -9, 9, -0.06, alu); s.rect('front', -9, -9, 9, 9, 'paint'); s.rect('front', -9, 0.54, 9, 9, alu); both(k => s.rect('front', k * 0.62, 0.4, k * 0.82, 0.5, 'head')); s.text('front', 'A-73', 0, 0.42, 'white'); s.text('back', 'REED', 0, 0.12, 'white'); both(k => s.rect('back', k * 0.86, 0.06, k * 1.02, 0.2, 'tail'));
  for (const f of ['fin', 'fin2']) { s.rect(f, -9, -9, 9, 9, 'paint'); s.rect(f, -9, 1.86, 9, 9, 'white'); s.rect(f, -9, 1.78, 9, 1.86, dark); s.rect(f, -9, 0, 9, 0.84, dark); s.text(f, '73', -2.4, 1.36, 'white', 2); }
  s.rect('tank', -9, -9, 9, 9, 'red'); s.rect('tank', -9, 0.56, 9, 0.62, 'white'); s.rect('tank', -9, 0.44, 9, 0.46, shade(C.red, 0.6));

  const hull = new Pen(s), flank = left => left ? 'left' : 'right', head = 1.72;
  const rings = [z0, -1.8, -0.6, 0.6, 1.15, head, 2.1, 2.4, bow].flatMap(z => {
    const u = (z - z0) / (bow - z0), outer = [L.keel, L.bilge, L.side, L.top].map(l => l.at(u)), [x, y] = outer[3], lip = [x - 0.07, y, z];
    const tray = [lip, [x - 0.12, FLOOR, z], [0, FLOOR, z]], deck = [lip, [x * 0.5, y + 0.02, z], [0, y + 0.03, z]], shut = [lip, [x - 0.12, y, z], [0, y, z]];
    return z === z0 ? [[...outer, ...shut], [...outer, ...shut].map(([a, b, c], i) => [a, b, i > 3 ? c + 0.06 : c]), [...outer, ...tray].map(([a, b, c], i) => [a, b, i > 3 ? c + 0.06 : c])] : z === head ? [[...outer, ...tray], [...outer, ...deck]] : [[...outer, ...(z < head ? tray : deck)]];
  });
  hull.loft('shell', rings, [[96, 102, 106, 255], alu, flank, alu, (l, z) => z < head ? alu : 'deck', (l, z) => z === head || z < z0 + 0.1 ? alu : 'deck'], ['back', 'front']);
  // Bow: a grab rail and two cleats. Runners along the bottom are left to the texture.
  hull.pipe([[-0.8, 0.6, 2.3], [-0.74, 0.86, 2.42], [0.74, 0.86, 2.42], [0.8, 0.6, 2.3]], 0.026, wire, { sides: 4 }); both(k => hull.pipe([[k * 0.3, 0.6, 2.42], [k * 0.3, 0.86, 2.42]], 0.02, wire, { sides: 3 }));

  // The front bench on its red fuel tank.
  hull.block([0, 0.24, 0.62], [0.72, 0.22, 0.2], dark); hull.block([0, 0.49, 0.64], [0.78, 0.045, 0.27], hide); both(k => hull.block([k * 0.39, 0.55, 0.65], [0.35, 0.03, 0.24], tan));
  both(k => { hull.block([k * 0.39, 0.86, 0.36], [0.34, 0.24, 0.045], hide, { pitch: -0.15 }); hull.block([k * 0.39, 0.88, 0.408], [0.29, 0.18, 0.02], tan, { pitch: -0.15 }); });
  // The driver's chair, high on a frame of pipes, with a foot rest.
  const chair = 1.26, legs = [[0.44, 0.34], [0.44, -0.86]];
  both(k => {
    hull.pipe([[k * legs[0][0], FLOOR, 0.16], [k * 0.27, chair, 0.06]], 0.03, wire, { sides: 3 }); hull.pipe([[k * legs[1][0], FLOOR, -0.72], [k * 0.27, chair, -0.42]], 0.03, wire, { sides: 3 });
    hull.pipe([[k * 0.4, 0.46, 0.12], [k * 0.38, 0.62, -0.56]], 0.022, wire, { sides: 3 }); hull.pipe([[k * 0.3, chair - 0.02, 0.1], [k * 0.26, 0.86, 0.46]], 0.026, wire, { sides: 3 });
  });
  hull.block([0, 0.85, 0.42], [0.3, 0.02, 0.11], plate, { pitch: 0.12 });
  hull.block([0, chair + 0.01, -0.18], [0.3, 0.05, 0.27], hide); hull.block([0, chair + 0.075, -0.16], [0.24, 0.03, 0.23], tan);
  hull.block([0, chair + 0.42, -0.47], [0.27, 0.35, 0.05], hide, { pitch: -0.13, taper: [0.85, 1] }); hull.block([0, chair + 0.43, -0.415], [0.2, 0.27, 0.02], tan, { pitch: -0.13, taper: [0.85, 1] });
  both(k => hull.pipe([[k * 0.31, chair + 0.05, -0.42], [k * 0.31, chair + 0.26, -0.38], [k * 0.31, chair + 0.26, 0.0]], 0.022, dark, { sides: 3 }));
  hull.block([0, 0.6, -0.3], [0.4, 0.17, 0.24], 'tank');

  // The engine: an air-cooled flat six on a stand, its fins, pipes and belt drive.
  hull.block([0, 1.36, -1.12], [0.2, 0.2, 0.36], [112, 118, 124, 255]); hull.block([0, 1.62, -1.1], [0.15, 0.08, 0.2], 'red', { taper: [0.75, 0.85] });
  both(k => {
    for (let i = 0; i < 3; i++) { const z = -0.88 - i * 0.24; hull.block([k * 0.3, 1.38, z], [0.11, 0.09, 0.085], dark); hull.block([k * 0.45, 1.38, z], [0.045, 0.11, 0.1], 'red'); hull.pipe([[k * 0.38, 1.3, z], [k * 0.42, 1.1, z - 0.04]], 0.03, rust, { sides: 3 }); }
    hull.pipe([[k * 0.42, 1.1, -0.8], [k * 0.42, 1.09, -1.5], [k * 0.58, 0.9, -1.6]], 0.05, rust, { sides: 5 });
    hull.pipe([[k * 0.5, FLOOR, -0.92], [k * 0.18, 1.2, -0.98]], 0.032, wire, { sides: 3 }); hull.pipe([[k * 0.5, FLOOR, -1.46], [k * 0.18, 1.2, -1.36]], 0.032, wire, { sides: 3 });
  });
  hull.lathe([0, HUB[1], 0], [[-1.76, 0], [-1.76, 0.1], [-1.46, 0.16], [-1.44, 0]], 8, 'grey');

  // The cage: two hoops, bars between them, and a guard of rings and spokes on both faces.
  const [za, zb] = [-1.56, -2.08], hoop = (r, z, w, n, sides = 3) => hull.pipe(circle([0, HUB[1], z], r, n, 0.5), w, wire, { sides, loop: true, up: [0, 0, 1] }), at = (r, t, z) => [Math.sin(t) * r, HUB[1] + Math.cos(t) * r, z];
  hoop(CAGE, za, 0.045, 20); hoop(CAGE, zb, 0.045, 20); hoop(0.74, za, 0.02, 12); hoop(0.4, za, 0.02, 8); hoop(0.62, zb, 0.02, 10);
  for (let i = 0; i < 10; i++) { const t = (i + 0.5) / 10 * 2 * Math.PI; hull.pipe([at(0.17, t, za + 0.02), at(CAGE, t, za)], 0.017, wire, { sides: 3 }); hull.pipe([at(CAGE, t, za), at(CAGE, t, zb)], 0.02, wire, { sides: 3 }); }
  for (let i = 0; i < 8; i++) { const t = (i + 0.5) / 8 * 2 * Math.PI; hull.pipe([at(0.05, t, zb), at(CAGE, t, zb)], 0.017, wire, { sides: 3 }); }
  both(k => { hull.pipe([[k * 0.86, 0.3, -1.4], [k * 0.86, 0.76, za]], 0.036, wire, { sides: 3 }); hull.pipe([[k * 0.86, 0.3, -2.3], [k * 0.86, 0.76, zb]], 0.036, wire, { sides: 3 }); });
  // Two booms carry the rudders.
  for (const y of [0.76, 2.16]) { const w = Math.sqrt(CAGE ** 2 - (y - HUB[1]) ** 2); hull.pipe([[-w, y, zb], [-0.5, y, -2.2], [0.5, y, -2.2], [w, y, zb]], 0.028, wire, { sides: 3 }); }

  const prop = new Pen(s); prop.lathe(HUB, [[-0.16, 0], [-0.1, 0.09], [0.06, 0.12], [0.07, 0]], 8, 'red');
  for (let i = 0; i < 3; i++) blade(prop, HUB, i / 3 * 2 * Math.PI, [[0.08, 0.06, 0.95], [0.4, 0.125, 0.6], [0.84, 0.12, 0.34], [1.0, 0.07, 0.28]], 0.022, k => k === 2 ? 'yellow' : [52, 46, 44, 255]);
  const rudder = k => { const pen = new Pen(s); const x = k * 0.5;
    pen.slab([[-2.16, 0.8, 0.025], [-2.16, 2.16, 0.025], [-2.52, 2.2, 0.012], [-2.66, 2.06, 0.01], [-2.66, 0.9, 0.01], [-2.56, 0.72, 0.012]], x, i => 'paint', 'fin');
    // The right face has its own picture, so that the number reads right on both.
    for (const t of pen.triangles) if (t[0][3] < -0.8) { const uv = s.uv(null, 'fin2'); for (const p of t) [p[6], p[7]] = uv(p).map(round); }
    pen.pipe([[x, 0.72, -2.2], [x, 2.24, -2.2]], 0.03, dark, { sides: 4 }); return pen; };
  const stick = new Pen(s), root = [0.4, 1.2, 0.02]; stick.pipe([root, [0.4, 1.72, 0.18]], 0.022, 'metal', { sides: 4 }); stick.pipe([[0.4, 1.7, 0.174], [0.4, 1.86, 0.222]], 0.034, 'red', { sides: 5 });

  return {
    skin: s, lines: L, tint: [0.42, 0.62, 0.22],
    out: { id: 'reed_airboat', name: 'Reed Airboat', size: [2.28, 0.74, 5.2], waterline: 0.14, mass: 880, drive: 'airprop', topSpeed: 21, reverse: 0, accelTime: 5, turnRate: 0.95, planeSpeed: 5, draught: 0.14,
      thrust: [HUB[0], HUB[1], -2.1], deckY: FLOOR, deck: outline(-2.5, 1.7, 7, z => L.top.atZ(z)[0] - 0.14),
      seats: [{ at: [0, 1.44, -0.2], yaw: 0, pose: 'sit' }, { at: [0.39, 0.67, 0.6], yaw: 0, pose: 'sit' }, { at: [-0.39, 0.67, 0.6], yaw: 0, pose: 'sit' }], board: [[1.08, 0.4, 1.1], [-1.08, 0.4, 1.1], [0, 0.64, 2.45]] },
    floats: [[0, -2.4], [0.9, -2.4], [0, -0.8], [0.92, -0.8], [0, 0.8], [0.9, 0.8], [0, 2.0], [0.8, 2.0]],
    solids: [[[0, -0.05, -0.55], [1.02, 0.08, 2.0]], [[0, 0.22, 2.0], [0.88, 0.3, 0.5]], [[1.06, 0.2, -0.5], [0.06, 0.2, 2.05]], [[-1.06, 0.2, -0.5], [0.06, 0.2, 2.05]], [[0, 0.5, 0.56], [0.76, 0.5, 0.26]], [[0, 0.95, -0.3], [0.34, 0.85, 0.32]], [[0, 1.0, -1.1], [0.48, 0.7, 0.42]], [[0, HUB[1], -1.84], [1.0, 1.08, 0.3]], [[0, 1.46, -2.42], [0.56, 0.74, 0.24]]],
    parts: [['hull', hull, [0, 0, 0], [0, 1, 0]], ['propeller', prop, HUB, [0, 0, 1]], ['rudder', rudder(1), [0.5, 1.46, -2.2], [0, 1, 0]], ['rudder', rudder(-1), [-0.5, 1.46, -2.2], [0, 1, 0]], ['handlebar', stick, root, [1, 0, 0]]],
  };
}

// ---- checks -------------------------------------------------------------------------------------------------------------

const key = p => p.slice(0, 3).map(v => Math.round(v * 2000)).join();
const volume = list => list.reduce((s, [a, b, c]) => s + dot(a, cross(b, c)) / 6, 0);
/** What lies below y = `level`, by adding up the water column under every triangle (the body must be closed). */
function sunk(list, level) {
  let v = 0;
  for (const t of list) {
    let p = t.map(q => [q[0], Math.min(q[1], level) - level, q[2]]);
    const cut = []; t.forEach((q, i) => { const r = t[(i + 1) % 3]; cut.push(q); if ((q[1] - level) * (r[1] - level) < 0) { const k = (level - q[1]) / (r[1] - q[1]); cut.push(q.map((c, j) => lerp(c, r[j], k))); } });
    p = cut.filter(q => q[1] <= level + 1e-9);
    for (let i = 1; i + 1 < p.length; i++) { const [a, b, c] = [p[0], p[i], p[i + 1]], n = cross(sub(b.slice(0, 3), a.slice(0, 3)), sub(c.slice(0, 3), a.slice(0, 3))); v += (a[1] + b[1] + c[1] - 3 * level) / 3 * n[1] / 2; }
  }
  return v;
}
/** The heights where a vertical line cuts the triangles, with +1 where the face looks up. */
function cuts(list, x, z) {
  const out = [];
  for (const [a, b, c] of list) {
    const d = (b[2] - c[2]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[2] - c[2]); if (Math.abs(d) < 1e-9) continue;
    const u = ((b[2] - c[2]) * (x - c[0]) + (c[0] - b[0]) * (z - c[2])) / d, v = ((c[2] - a[2]) * (x - c[0]) + (a[0] - c[0]) * (z - c[2])) / d;
    if (u >= 0 && v >= 0 && u + v <= 1) out.push([u * a[1] + v * b[1] + (1 - u - v) * c[1], Math.sign(a[4])]);
  }
  return out.sort((p, q) => p[0] - q[0]);
}

function check(boat) {
  const errors = [], fail = m => errors.push(m), { out } = boat, all = boat.parts.flatMap(p => p[1].triangles), hull = boat.parts[0][1];
  if (all.length < 400 || all.length > 1800) fail(`${all.length} triangles`);
  for (const [name, pen] of boat.parts) {
    for (const t of pen.triangles) {
      const n = unit(cross(sub(t[1].slice(0, 3), t[0].slice(0, 3)), sub(t[2].slice(0, 3), t[0].slice(0, 3))));
      if (t.some(p => p.length !== 8 || p.some(q => !Number.isFinite(q)) || p[6] < 0 || p[6] > 1 || p[7] < 0 || p[7] > 1)) { fail(`${name}: a bad vertex`); break; }
      if (Math.abs(Math.hypot(t[0][3], t[0][4], t[0][5]) - 1) > 0.002 || dot(n, t[0].slice(3, 6)) < 0.97) { fail(`${name}: a normal does not fit its winding at ${t[0].slice(0, 3)}`); break; }
    }
    // Every body: closed, each edge met once in each direction, and turned outwards.
    for (const [what, from, to] of pen.solid) {
      const list = pen.triangles.slice(from, to), edges = new Map();
      for (const t of list) { const k = t.map(key); for (let i = 0; i < 3; i++) { const [a, b] = [k[i], k[(i + 1) % 3]]; if (a === b) continue; edges.set(`${a}|${b}`, (edges.get(`${a}|${b}`) ?? 0) + 1); } }
      const loose = [...edges].filter(([e, n]) => edges.get(e.split('|').reverse().join('|')) !== n);
      if (loose.length) fail(`${name}/${what}: ${loose.length} open edges, first ${loose[0][0].split('|').map(p => p.split(',').map(q => q / 2000).join(' ')).join(' to ')}`);
      if (volume(list) <= 0) fail(`${name}/${what}: inside out at ${list[0]?.[0].slice(0, 3)}`);
    }
  }
  const [, from, to] = hull.solid.find(p => p[0] === 'shell'), shell = hull.triangles.slice(from, to), ys = shell.flat().map(p => p[1]);
  const low = Math.min(...ys), carried = sunk(shell, 0) * 1000;
  if (Math.abs(-low - out.waterline) > 0.011) fail(`lowest point ${low}, waterline ${out.waterline}`);
  // The deck: right way round, on the floor of the hull, seats and the driver within it, no water inside.
  if (area2(out.deck.map(([x, z]) => [z, x])) <= 0) fail('deck runs clockwise');
  const pad = (p, k) => inside(out.deck, p[0], p[2]) || Math.min(...out.deck.map((a, i) => { const b = out.deck[(i + 1) % out.deck.length], d = [b[0] - a[0], b[1] - a[1]], t = clamp(((p[0] - a[0]) * d[0] + (p[2] - a[1]) * d[1]) / (d[0] ** 2 + d[1] ** 2 || 1), 0, 1); return Math.hypot(p[0] - a[0] - d[0] * t, p[2] - a[1] - d[1] * t); })) <= k;
  out.seats.forEach((q, i) => { if (!inside(out.deck, q.at[0], q.at[2])) fail(`seat ${i} lies outside the deck`); const top = cuts(all, q.at[0], q.at[2]).filter(c => c[0] < q.at[1] + 0.02).at(-1); if (!top || q.at[1] - top[0] > 0.2 || q.at[1] - top[0] < 0.02) fail(`seat ${i}: hip ${q.at[1]}, cushion ${top?.[0]}`); });
  let dry = Infinity;
  for (let z = -4; z < 4; z += 0.09) for (let x = -1.5; x < 1.5; x += 0.09) {
    const c = cuts(shell, x + 0.0013, z + 0.0017); if (!c.length) continue;
    if (c.length % 2 || c[0][1] !== -1) fail(`hull not closed at ${x.toFixed(2)} ${z.toFixed(2)}`);
    if (c[0][0] < 0) dry = Math.min(dry, c.at(-1)[0]);
    if (inside(out.deck, x, z) && c.at(-1)[0] < out.deckY - 0.02) fail(`floor below deckY at ${x.toFixed(2)} ${z.toFixed(2)}`);
  }
  if (dry < 0) fail(`the floor lies ${dry} below the water`);
  // Floats sit on the skin; solids and boarding places stay close to the boat.
  for (const [x, z, y] of out.hull) { const c = cuts(shell, x + 1e-4, z + 1e-4)[0]; if (!c || Math.abs(c[0] - y) > 0.01 || y > 0.35) fail(`float ${x} ${z} is not on the hull`); }
  if (out.hull.length < 8 || out.hull.length > 16) fail(`${out.hull.length} floats`);
  for (const q of out.solids) for (const a of [-1, 1]) for (const b of [-1, 1]) {
    const x = q.at[0] + a * q.half[0], z = q.at[2] + b * q.half[2], near = all.some(t => t.some(p => Math.abs(p[0] - x) < 0.32 && Math.abs(p[2] - z) < 0.45 && p[1] > q.at[1] - q.half[1] - 0.3 && p[1] < q.at[1] + q.half[1] + 0.3));
    const edge = boat.lines[boat.lines.sheer ? 'sheer' : 'top'], half = z > edge.z[1] + 0.05 || z < edge.z[0] - 0.75 ? -1 : edge.atZ(z)[0]; if (!near || Math.abs(x) > Math.max(half, 0) + 0.12) fail(`solid at ${q.at} sticks out of the hull at ${x.toFixed(2)} ${z.toFixed(2)}`);
  }
  for (const b of out.board) if (!pad(b, 1.3)) fail(`boarding place ${b} is far away`);
  const people = out.seats.length * 80;
  if (carried < out.mass * 0.85 || carried > (out.mass + people) * 1.35) fail(`floats ${carried.toFixed(0)} kg at the waterline, weighs ${out.mass}`);
  const box = [0, 1, 2].map(i => [Math.min(...all.flat().map(p => p[i])), Math.max(...all.flat().map(p => p[i]))]);
  return { errors: [...new Set(errors)].slice(0, 12), facts: { triangles: all.length, parts: boat.parts.map(p => `${p[0]} ${p[1].triangles.length}`).join(', '), carriesKg: Math.round(carried), driestFloorAboveWater: round(dry), box: box.map(b => b.map(v => +v.toFixed(2)).join('..')).join('  '), colours: boat.skin.flat.length } };
}

// ---- preview ------------------------------------------------------------------------------------------------------------

/** Stand-ins at the seats, drawn only here, to judge the size of things. */
function people(boat, skin) {
  const pen = new Pen(skin), cloth = [[52, 74, 116, 255], [150, 60, 48, 255], [70, 104, 70, 255], [196, 190, 176, 255]], face = [206, 160, 128, 255], jeans = [58, 62, 76, 255];
  boat.out.seats.forEach(({ at, pose }, i) => {
    const p = (x, y, z) => add(at, [x, y, z]), lean = pose === 'astride' ? 0.16 : -0.05, shirt = cloth[i];
    pen.pipe([p(0, 0, 0), p(0, 0.28, lean * 0.6), p(0, 0.5, lean)], [0.15, 0.16, 0.17], shirt, { sides: 6 }); pen.block(p(0, 0.66, lean + 0.02), [0.08, 0.13, 0.1], face, { top: [70, 48, 34, 255] });
    both(k => {
      const knee = pose === 'astride' ? p(k * 0.27, -0.1, 0.34) : p(k * 0.12, 0.06, 0.42), foot = pose === 'astride' ? [k * 0.33, 0.14, at[2] + 0.1] : p(k * 0.12, -0.34, 0.52), driver = i === 0;
      pen.pipe([p(k * 0.09, 0, 0), knee, foot], [0.085, 0.07, 0.05], jeans, { sides: 5 }); pen.block(add(foot, [0, -0.02, 0.05]), [0.045, 0.04, 0.12], C.black);
      const hand = driver && boat.out.drive === 'jet' ? [k * 0.33, 1.02, 0.22] : driver && boat.out.drive === 'outboard' ? p(k * 0.15, 0.3, 0.4) : p(k * 0.15, 0.1, 0.3);
      pen.pipe([p(k * 0.2, 0.46, lean), p(k * 0.27, 0.24, lean + 0.08), hand], [0.055, 0.05, 0.04], shirt, { sides: 5 });
    });
  });
  return pen.triangles;
}

/** Draws triangles as the game does: flat light, nearest texel, back faces left out, the sea as a half clear plane. Returns the picture
 *  and how many pixels show the back of a face, which is a hole or a wrong winding. */
const SEA = [58, 104, 122], AIR = [168, 194, 208];
function shot(items, { w, h, eye, to, focal, sea = true, grow = 1, picture = true }) {
  const f = unit(sub(to, eye)), r = unit(cross(f, [0, 1, 0])), u = cross(r, f), light = unit([0.5, 0.75, 0.42]), depth = new Float64Array(w * h).fill(Infinity), rgb = new Float64Array(w * h * 3), backs = new Float64Array(w * h).fill(Infinity);
  for (const { triangles, skin: { data }, tint } of items) for (const t of triangles) {
    const [A, B, D] = t.map(p => { const x = p[0] - eye[0], y = p[1] - eye[1], z = p[2] - eye[2], far = x * f[0] + y * f[1] + z * f[2]; return [w / 2 + (x * r[0] + y * r[1] + z * r[2]) / far * focal, h / 2 - (x * u[0] + y * u[1] + z * u[2]) / far * focal, far]; }); if (A[2] < 0.05 || B[2] < 0.05 || D[2] < 0.05) continue;
    const area = (B[0] - A[0]) * (D[1] - A[1]) - (B[1] - A[1]) * (D[0] - A[0]); if (Math.abs(area) < 1e-9) continue;
    const back = area > 0, n = t[0].slice(3, 6), k = lerp(0.4, 0.62, n[1] * 0.5 + 0.5) + 0.52 * Math.max(0, dot(n, light)), [ia, ib, id] = [1 / A[2] / area, 1 / B[2] / area, 1 / D[2] / area];
    const x0 = Math.max(0, Math.floor(Math.min(A[0], B[0], D[0]))), x1 = Math.min(w - 1, Math.max(A[0], B[0], D[0])), y1 = Math.min(h - 1, Math.max(A[1], B[1], D[1])), sign = Math.sign(area);
    for (let y = Math.max(0, Math.floor(Math.min(A[1], B[1], D[1]))); y <= y1; y++) for (let x = x0; x <= x1; x++) {
      const px = x + 0.5, py = y + 0.5, a = (B[0] - px) * (D[1] - py) - (B[1] - py) * (D[0] - px); if (a * sign < 0) continue;
      const b = (D[0] - px) * (A[1] - py) - (D[1] - py) * (A[0] - px); if (b * sign < 0) continue; const g = area - a - b; if (g * sign < 0) continue;
      const z = 1 / (a * ia + b * ib + g * id), i = y * w + x;
      if (back) { if (z < backs[i]) backs[i] = z; continue; }
      if (z >= depth[i]) continue; depth[i] = z; if (!picture) continue;
      const tx = Math.floor((a * ia * t[0][6] + b * ib * t[1][6] + g * id * t[2][6]) * z * SIZE), ty = Math.floor((a * ia * t[0][7] + b * ib * t[1][7] + g * id * t[2][7]) * z * SIZE), j = (Math.min(127, ty) * SIZE + Math.min(127, tx)) * 4, paint = data[j + 3] === 128;
      for (let m = 0; m < 3; m++) rgb[i * 3 + m] = Math.min(255, data[j + m] * k * (paint ? tint[m] : 1));
    }
  }
  const image = new Uint8Array(w * grow * h * grow * 4).fill(255); let holes = 0, seen = 0;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const i = y * w + x, down = f[1] + r[1] * (x + 0.5 - w / 2) / focal + u[1] * (h / 2 - y - 0.5) / focal, level = down < 0 ? -eye[1] / down : Infinity, none = depth[i] === Infinity;
    if (!none) { seen++; if (backs[i] < depth[i] - 0.012) holes++; }
    if (!picture) continue;
    for (let m = 0; m < 3; m++) {
      const c = none ? (down < 0 && sea ? SEA : AIR)[m] : sea && level < depth[i] ? lerp(rgb[i * 3 + m], SEA[m], 0.72) : rgb[i * 3 + m];
      for (let a = 0; a < grow; a++) for (let b = 0; b < grow; b++) image[((y * grow + a) * w * grow + x * grow + b) * 4 + m] = c;
    }
  }
  return { image, w: w * grow, h: h * grow, holes: holes / Math.max(1, seen) };
}
function sheet(rows) {
  const W = Math.max(...rows.map(r => r.reduce((s, p) => s + p.w + 4, -4))), H = rows.reduce((s, r) => s + Math.max(...r.map(p => p.h)) + 4, -4), image = new Uint8Array(W * H * 4).fill(255); let y = 0;
  for (const r of rows) { let x = 0; for (const p of r) { for (let j = 0; j < p.h; j++) image.set(p.image.subarray(j * p.w * 4, (j + 1) * p.w * 4), ((y + j) * W + x) * 4); x += p.w + 4; } y += Math.max(...r.map(p => p.h)) + 4; }
  return encodePng(W, H, image);
}
/** A camera on a circle about the boat: angle 0 looks at the bow, positive towards its left side. */
const orbit = (angle, up, far, to = [0, 0.4, 0]) => ({ eye: add(to, [Math.sin(angle) * Math.cos(up) * far, Math.sin(up) * far, Math.cos(angle) * Math.cos(up) * far]), to });

function preview(dir, boat) {
  const { out, skin, tint } = boat, long = out.size[2], solid = boat.parts.flatMap(p => p[1].triangles), item = { triangles: solid, skin, tint }, crew = { triangles: people(boat, skin), skin, tint };
  const air = out.drive === 'airprop', mid = [0, air ? 1.05 : 0.35, 0], big = (a, up, to = mid, far = 3.2, fit = 1.0, extra = []) => shot([item, ...extra], { w: 700, h: 430, ...orbit(a, up, long * far, to), focal: 700 * far * fit * (air ? 0.8 : 0.95) });
  const small = (a, up, fit = 0.82, sea = true) => shot([item], { w: 348, h: 250, ...orbit(a, up, long * 8, mid), focal: 348 * 8 * fit, sea });
  writeFileSync(join(dir, `${out.id}.png`), sheet([[big(0.75, 0.3), big(Math.PI - 0.7, 0.42)], [small(Math.PI / 2, 0.03), small(0, 0.05, 1.2), small(Math.PI, 0.05, 1.2), small(Math.PI / 2, Math.PI / 2 - 0.01)], [big(-0.6, 0.35, mid, 2.2, 1.05, [crew]), big(Math.PI + 0.45, 0.75, [0, 0.4, -long * 0.08], 1.5, 1.35)]]));
  // As the game shows it: 60 degrees high on 360 rows, cut out and enlarged three times.
  const real = (a, up, far, w = 154, h = 104) => shot([item, crew], { w, h, ...orbit(a, up, far, mid), focal: 312, grow: 3 });
  const from = [0.7, Math.PI / 2, Math.PI - 0.6];
  writeFileSync(join(dir, `${out.id}-game.png`), sheet([[real(Math.PI, 0.25, long + 5), real(0.75, 0.12, long + 5), real(-1.9, 0.2, long + 5)], from.map(a => real(a, 0.1, 20)), from.map(a => real(a, 0.08, 30, 154, 60))]));
  // Look for holes all around, above the water and below it.
  let worst = 0; for (const up of [-0.5, 0.1, 0.5, 1.1]) for (let i = 0; i < 8; i++) worst = Math.max(worst, shot([item], { w: 200, h: 150, ...orbit(i * Math.PI / 4 + 0.2, up, long * 3, mid), focal: 500, sea: false, picture: false }).holes);
  return worst;
}

// ---- go -----------------------------------------------------------------------------------------------------------------

const args = process.argv.slice(2), option = n => { const i = args.indexOf(n); return i < 0 ? null : args[i + 1]; }, dir = option('--preview'), only = option('--only');
if (dir) mkdirSync(dir, { recursive: true });
mkdirSync(OUT, { recursive: true });
const boats = [speedboat, jetski, airboat].map(f => f()).filter(b => !only || only === 'lineup' || b.out.id === only); let bad = false;
for (const b of boats) {
  const hull = b.parts[0][1], [, from, to] = hull.solid.find(p => p[0] === 'shell'), shell = hull.triangles.slice(from, to);
  b.out.hull = b.floats.flatMap(([x, z]) => (x ? [x, -x] : [0]).map(q => [q, z, round(cuts(shell, q + 1e-4, z + 1e-4)[0]?.[0] ?? NaN)]));
  b.out.solids = b.solids.map(([at, half]) => ({ at, half }));
  b.out.parts = b.parts.map(([name, pen, pivot, axis]) => ({ name, pivot, axis: axis.map(round), vertices: pen.triangles.flat() }));
  const { errors, facts } = check(b); if (dir && only !== 'lineup') { const holes = preview(dir, b); facts.holes = `${(holes * 100).toFixed(2)} %`; if (holes > 0.004) errors.push(`backs of faces show in ${facts.holes} of the picture`); }
  console.log(b.out.id, facts); for (const e of errors) { console.error(`  BAD ${e}`); bad = true; }
}
if (dir && (!only || only === 'lineup')) { // All three at one scale.
  let x = 6.2; const items = boats.map(b => { x -= b.out.size[2] / 2 + 0.4; const at = x; x -= b.out.size[2] / 2 + 0.4; return { skin: b.skin, tint: b.tint, triangles: [...b.parts.flatMap(p => p[1].triangles), ...people(b, b.skin)].map(t => t.map(p => [p[0] * 0.5 + p[2] * 0.87 + at - 0.3, p[1], p[2] * 0.5 - p[0] * 0.87, p[3] * 0.5 + p[5] * 0.87, p[4], p[5] * 0.5 - p[3] * 0.87, p[6], p[7]])) }; });
  writeFileSync(join(dir, 'boats-a.png'), sheet([[shot(items, { w: 1400, h: 520, eye: [-1, 5, 17], to: [-1, 0.7, 0], focal: 1500 })]]));
}
if (bad) { console.error('nothing written'); process.exit(1); }
for (const b of boats) { writeFileSync(join(OUT, `${b.out.id}.json`), JSON.stringify(b.out)); writeFileSync(join(OUT, `${b.out.id}.png`), encodePng(SIZE, SIZE, b.skin.data)); }
