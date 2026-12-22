#!/usr/bin/env node
// Makes the army's low-poly vehicles and its depot from numbers: assets/army/<id>.json and <id>.png, and depot.json.
//
//   node crates/oc-army/tools/make-army.mjs [--preview <dir>]
//
// Vehicles have the format of assets/cars: flat triangles and a 128 x 128 skin with a side, top, front and back view, whose alpha
// is a code (255 plain, 128 body paint, 64 head lamp, 32 tail lamp). The bottom rows of the back view hold 4 x 4 swatches. What
// turns (a turret, a gun) is in `parts`, each about its own `pivot` and `axis`. The helicopter has the aircraft format: all of
// it is in `parts`. The army is made up: a level dash and a square dot in sand are all it wears. +x is the vehicle's left, y up, +z ahead.
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { encodePng } from '../../../tools/lib/png.mjs';

const OUT = resolve(dirname(fileURLToPath(import.meta.url)), '../../../assets/army');
const MADE = { made: 'crates/oc-army/tools/make-army.mjs', licence: 'MIT' };
const SIZE = 128, PAINT = 0x7d875a;
const REGION = { side: [0, 0, 128, 42], top: [0, 42, 128, 42], front: [0, 84, 64, 44], back: [64, 84, 64, 44] };
// Greys with alpha 128 are multiplied with the paint of the vehicle.
const C = { paint: [232, 232, 232, 128], dark: [184, 184, 184, 128], deep: [138, 138, 138, 128], canvas: [134, 128, 94, 255], fold: [112, 108, 80, 255], sand: [196, 180, 134, 255],
  glass: [38, 52, 58, 255], black: [22, 23, 24, 255], rubber: [34, 34, 36, 255], metal: [118, 122, 120, 255], steel: [66, 68, 66, 255], track: [46, 46, 46, 255],
  head: [246, 240, 214, 64], tail: [186, 26, 24, 32], amber: [226, 132, 34, 255], seat: [58, 60, 46, 255] };
const SWATCH = ['paint', 'dark', 'deep', 'canvas', 'fold', 'sand', 'glass', 'black', 'rubber', 'metal', 'steel', 'track', 'head', 'tail', 'amber', 'seat'];
const sub = (a, b) => a.map((v, i) => v - b[i]), add = (a, b) => a.map((v, i) => v + b[i]), mul = (a, k) => a.map(v => v * k);
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]], dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const unit = a => mul(a, 1 / (Math.hypot(...a) || 1)), round = v => +v.toFixed(4) || 0, both = f => [1, -1].forEach(f);

/** Flat triangles. A face without a swatch takes its colour from the view it faces. */
class Mesh {
  constructor(uv) { this.uv = uv; this.triangles = []; }
  face(points, swatch) {
    const c = cross(sub(points[1], points[0]), sub(points[2], points[0]));
    if (Math.hypot(...c) < 1e-6) return;
    const n = unit(c), uv = this.uv(n, swatch);
    this.triangles.push(points.map(p => [...p, ...n, ...uv(p)].map(round)));
  }
  quad(a, b, c, d, s) { this.face([a, b, c], s); this.face([a, c, d], s); }
  box([x0, y0, z0], [x1, y1, z1], s, skip = '') {
    const p = (x, y, z) => [x, y, z], on = k => !skip.split(' ').includes(k);
    if (on('+x')) this.quad(p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1), s);
    if (on('-x')) this.quad(p(x0, y0, z1), p(x0, y1, z1), p(x0, y1, z0), p(x0, y0, z0), s);
    if (on('+y')) this.quad(p(x0, y1, z0), p(x0, y1, z1), p(x1, y1, z1), p(x1, y1, z0), s);
    if (on('-y')) this.quad(p(x0, y0, z1), p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), s);
    if (on('+z')) this.quad(p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1), s);
    if (on('-z')) this.quad(p(x1, y0, z0), p(x0, y0, z0), p(x0, y1, z0), p(x1, y1, z0), s);
  }
  /** The same box on both sides. */
  pair([x0, y0, z0], [x1, y1, z1], s, skip) { this.box([x0, y0, z0], [x1, y1, z1], s, skip); this.box([-x1, y0, z0], [-x0, y1, z1], s, skip); }
  tube(a, b, ra, rb, sides, s, caps = true) {
    const w = unit(sub(b, a)), u = unit(cross(Math.abs(w[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0], w)), v = cross(w, u);
    const at = (c, r, i) => { const t = (i + 0.5) / sides * 2 * Math.PI; return add(c, add(mul(u, Math.cos(t) * r), mul(v, Math.sin(t) * r))); };
    for (let i = 0; i < sides; i++) {
      this.quad(at(a, ra, i), at(a, ra, i + 1), at(b, rb, i + 1), at(b, rb, i), s);
      if (caps) { this.face([a, at(a, ra, i + 1), at(a, ra, i)], s); this.face([b, at(b, rb, i), at(b, rb, i + 1)], s); }
    }
  }
  /** A convex skin through rings along z. Each ring is { z, ring: [[x, y], ...] }, the right half's mirror is made here: points
   *  go from the bottom to the top on the left side. */
  loft(rings, s) {
    const loop = r => [...r.ring.map(([x, y]) => [x, y, r.z]), ...[...r.ring].reverse().map(([x, y]) => [-x, y, r.z])];
    const all = rings.map(loop), n = all[0].length;
    for (let i = 0; i + 1 < all.length; i++) for (let k = 0; k < n; k++) { const j = (k + 1) % n; this.quad(all[i][k], all[i][j], all[i + 1][j], all[i + 1][k], s); }
    const cap = (l, front) => { const m = n / 2; for (let k = 0; k + 1 < m; k++) { const q = [l[k], l[k + 1], l[n - 2 - k], l[n - 1 - k]]; if (front) this.quad(q[0], q[1], q[2], q[3], s); else this.quad(q[3], q[2], q[1], q[0], s); } };
    cap(all[0], false); cap(all.at(-1), true);
  }
  /** A side view (z, y), clockwise seen from the left, pushed out from x0 to x1. */
  slab(outline, x0, x1, s, rim = s) {
    const n = outline.length, at = (i, x) => [x, outline[i % n][1], outline[i % n][0]], mid = [0, 1].map(k => outline.reduce((t, p) => t + p[k], 0) / n);
    for (let i = 0; i < n; i++) {
      this.quad(at(i, x0), at(i + 1, x0), at(i + 1, x1), at(i, x1), rim);
      this.face([[x1, mid[1], mid[0]], at(i, x1), at(i + 1, x1)], s); this.face([[x0, mid[1], mid[0]], at(i + 1, x0), at(i, x0)], s);
    }
  }
  wheel([x, y, z], r, w, out) {
    this.tube([x - w / 2, y, z], [x + w / 2, y, z], r, r, 14, 'rubber');
    const o = x + out * (w / 2 + 0.012); this.tube([x, y, z], [o, y, z], r * 0.56, r * 0.52, 10, 'dark'); this.tube([o, y, z], [o + out * 0.05, y, z], r * 0.2, r * 0.16, 6, 'steel');
  }
}

function skinOf(car) {
  const [w, h] = car.size, half = w / 2, [zl, zh] = car.z, yl = car.belly, skin = new Uint8Array(SIZE * SIZE * 4);
  const toView = { side: (a, b) => [(a - zl) / (zh - zl), 1 - (b - yl) / (h - yl)], top: (a, b) => [(a - zl) / (zh - zl), 0.5 + b / w],
    front: (a, b) => [0.5 + a / w, 1 - (b - yl) / (h - yl)], back: (a, b) => [0.5 + a / w, 1 - (b - yl) / (h - yl)] };
  /** Fills a polygon given in metres: (z, y) on the side, (z, x) on top, (x, y) at the ends. */
  const fill = (view, points, colour) => {
    const [rx, ry, rw, rh] = REGION[view], c = C[colour], p = points.map(([a, b]) => { const [u, v] = toView[view](a, b); return [u * rw, v * rh]; });
    for (let y = 0; y < rh; y++) for (let x = 0; x < rw; x++) {
      const px = x + 0.5, py = y + 0.5; let inside = false;
      for (let i = 0, j = p.length - 1; i < p.length; j = i++) if (p[i][1] > py !== p[j][1] > py && px < (p[j][0] - p[i][0]) * (py - p[i][1]) / (p[j][1] - p[i][1]) + p[i][0]) inside = !inside;
      if (inside) skin.set(c, ((ry + y) * SIZE + rx + x) * 4);
    }
  };
  const rect = (view, a0, b0, a1, b1, c) => fill(view, [[a0, b0], [a1, b0], [a1, b1], [a0, b1]], c);
  const d = { fill, rect, pair: (view, x0, y0, x1, y1, c) => { rect(view, x0, y0, x1, y1, c); rect(view, -x1, y0, -x0, y1, c); },
    /** The army's mark: a level dash and a square dot. Nothing leans and nothing is doubled, so that it recalls no real sign. */
    mark: (view, a, b, s = 1) => { rect(view, a, b, a + 0.42 * s, b + 0.17 * s, 'sand'); rect(view, a + 0.54 * s, b, a + 0.71 * s, b + 0.17 * s, 'sand'); } };
  for (const v of ['side', 'front', 'back', 'top']) rect(v, -99, -99, 99, 99, 'paint');
  // Two tones of paint in slanting patches: the same pattern on every vehicle, scaled to it.
  const patch = (view, u, v, su, sv, c) => {
    const [rx, ry, rw, rh] = REGION[view];
    for (let y = 0; y < rh; y++) for (let x = 0; x < rw; x++) { const a = (x / rw - u) / su, b = (y / rh - v) / sv; if (Math.abs(a + b * 0.35) + Math.abs(b) * 0.7 + 0.16 * Math.sin(a * 5 + b * 3) < 1) skin.set(C[c], ((ry + y) * SIZE + rx + x) * 4); }
  };
  for (const [v, list] of Object.entries({ side: [[0.13, 0.35, 0.1, 0.5], [0.4, 0.75, 0.13, 0.42], [0.66, 0.2, 0.12, 0.36], [0.9, 0.62, 0.09, 0.5]], top: [[0.1, 0.7, 0.1, 0.4], [0.35, 0.2, 0.13, 0.35], [0.58, 0.8, 0.12, 0.3], [0.85, 0.35, 0.1, 0.4]], front: [[0.2, 0.3, 0.2, 0.3], [0.75, 0.7, 0.24, 0.3]], back: [[0.3, 0.6, 0.22, 0.4], [0.85, 0.25, 0.16, 0.3]] }))
    list.forEach((p, i) => patch(v, ...p, i % 2 ? 'dark' : 'deep'));
  car.skin(d, { zl, zh, yl, h, half });
  SWATCH.forEach((name, k) => { for (let y = 124; y < 128; y++) for (let x = 0; x < 4; x++) skin.set(C[name], (y * SIZE + 64 + k * 4 + x) * 4); });
  const views = { side: p => toView.side(p[2], p[1]), top: p => toView.top(p[2], p[0]), front: p => toView.front(p[0], p[1]), back: p => toView.back(p[0], p[1]) };
  const uv = (n, swatch) => {
    const at = swatch ?? (n[1] < -0.75 ? 'steel' : null);
    if (at) { const k = SWATCH.indexOf(at); if (k < 0) throw new Error(at); return () => [(66 + k * 4) / SIZE, 126 / SIZE]; }
    const name = Math.abs(n[0]) > 0.62 ? 'side' : n[1] > 0.42 ? 'top' : n[2] > 0 ? 'front' : 'back';
    const [rx, ry, rw, rh] = REGION[name], hi = name === 'back' ? rh - 4 : rh, clamp = (v, m) => Math.min(m - 0.5, Math.max(0.5, v));
    return p => { const [u, v] = views[name](p); return [(rx + clamp(u * rw, rw)) / SIZE, (ry + clamp(v * rh, hi)) / SIZE]; };
  };
  return { skin, uv };
}

const tuning = (mass, base, track, height, more) => ({ massKg: mass, wheelbaseM: base, trackM: track, centerM: [0, height, 0], grip: 0.84, corneringStiffnessN: mass * 21, brakeN: mass * 2, handbrakeN: mass * 2.2,
  handbrakeGrip: 0.6, maxSteerRad: 0.62, drag: 3.2, rollingN: mass * 0.02, rearDrive: 0.5, finalDrive: 4.6, reverseRatio: 6, efficiency: 0.86, reverseLimitMps: 6, ratios: [6.4, 4, 2.6, 1.8, 1.3, 1],
  torqueCurve: [[650, 420], [1200, 820], [1900, 840], [2500, 700], [2900, 0]], launchRpm: 1150, shiftUpRpm: 2500, shiftDownRpm: 1250, ...more });

// ---- the four -----------------------------------------------------------------------------------------------------------

const TRUCK = {
  id: 'army_truck', name: 'Bastion Hauler', size: [2.5, 3.05, 7.3], z: [-3.8, 3.5], belly: 0.55, radius: 0.55, track: 2.06, axles: [2.35, -2.2], tuning: tuning(7800, 4.55, 2.06, 1.2, {}), price: 1900, seats: [[0.5, 1.35, 1.0], [-0.5, 1.35, 1.0], [0.72, 1.4, -1.2], [-0.72, 1.4, -1.2]],
  build(m) {
    m.box([-0.5, 0.62, -3.6], [0.5, 0.95, 3.3], 'steel');
    // Bonnet, wings and a square cab with an upright windscreen.
    m.loft([{ z: 1.7, ring: [[0.78, 0.95], [0.8, 1.62], [0.62, 1.74]] }, { z: 3.2, ring: [[0.7, 0.95], [0.72, 1.5], [0.56, 1.6]] }, { z: 3.32, ring: [[0.64, 1.0], [0.66, 1.42], [0.5, 1.5]] }]);
    both(x => m.slab([[1.45, 0.95], [1.7, 1.28], [3.0, 1.28], [3.34, 0.98], [3.34, 0.86], [2.95, 1.14], [1.8, 1.14], [1.55, 0.86]], x > 0 ? 0.74 : -1.2, x > 0 ? 1.2 : -0.74, 'dark'));
    m.loft([{ z: 0.42, ring: [[1.12, 0.9], [1.16, 1.78], [1.02, 2.58], [0.7, 2.64]] }, { z: 1.45, ring: [[1.12, 0.9], [1.16, 1.78], [1.02, 2.58], [0.7, 2.64]] }, { z: 1.72, ring: [[1.12, 0.9], [1.16, 1.78], [1.0, 1.84], [0.7, 1.86]] }]);
    m.box([-1.12, 0.62, 3.36], [1.12, 0.9, 3.5], 'steel'); both(x => { m.box([x * 0.5 - 0.05, 0.9, 3.36], [x * 0.5 + 0.05, 1.5, 3.44], 'steel'); m.box([Math.min(x * 1.16, x * 1.34), 1.75, 1.42], [Math.max(x * 1.16, x * 1.34), 2.15, 1.5], 'black'); });
    // The bed: boards, benches inside and a canvas roof over hoops, open at the back.
    m.box([-1.2, 0.98, -3.78], [1.2, 1.12, 0.3], 'steel'); m.pair([1.14, 1.12, -3.78], [1.22, 1.72, 0.3]); m.box([-1.22, 1.12, 0.22], [1.22, 1.72, 0.3]);
    m.box([-1.14, 1.12, -3.8], [1.14, 1.5, -3.72]); m.pair([0.72, 1.12, -3.5], [1.12, 1.46, 0.1], 'seat');
    const hoop = [[1.2, 1.72], [1.2, 2.5], [0.95, 2.88], [0.4, 3.05], [0, 3.05]];
    for (let i = 0; i < 4; i++) for (let k = 0; k + 1 < hoop.length; k++) {
      const [z0, z1] = [-3.74 + i, -2.74 + i], [a, b] = [hoop[k], hoop[k + 1]], s = i % 2 ? 'canvas' : 'fold', dip = 0;
      both(x => { const p = (q, z) => [x * (q[0] - dip), q[1] - dip, z], q = [p(a, z0), p(b, z0), p(b, z1), p(a, z1)]; m.quad(...(x > 0 ? q : [...q].reverse()), k === 0 ? s : 'canvas'); m.quad(...(x > 0 ? [...q].reverse() : q), 'fold'); });
    }
    m.loft([{ z: 0.2, ring: hoop.slice(0, 4) }, { z: 0.29, ring: hoop.slice(0, 4) }], 'canvas');
    // Spare wheel, cans and steps.
    m.tube([-0.98, 1.0, -0.4], [-1.2, 1.0, -0.4], 0.42, 0.42, 10, 'rubber'); m.box([0.9, 0.62, -0.75], [1.2, 0.98, 0.1], 'deep'); m.pair([1.0, 0.6, 0.55], [1.22, 0.68, 1.25], 'steel');
    m.tube([-0.9, 0.95, 0.36], [-0.9, 2.85, 0.36], 0.07, 0.07, 6, 'steel');
  },
  skin(d) {
    d.fill('side', [[0.62, 1.82], [1.4, 1.82], [1.3, 2.46], [0.62, 2.46]], 'glass'); d.rect('side', 0.5, 0.9, 0.55, 2.5, 'deep'); d.rect('side', 1.46, 0.9, 1.51, 1.8, 'deep'); d.rect('side', 0.62, 1.6, 0.86, 1.67, 'black');
    d.mark('side', 0.8, 1.05, 1); d.rect('side', -3.8, 1.4, 0.3, 1.44, 'deep'); for (let z = -3.2; z < 0.3; z += 0.75) d.rect('side', z, 1.12, z + 0.06, 1.72, 'deep');
    d.rect('front', -0.86, 1.95, -0.05, 2.45, 'glass'); d.rect('front', 0.05, 1.95, 0.86, 2.45, 'glass'); d.fill('top', [[1.5, -0.86], [1.74, -0.9], [1.74, 0.9], [1.5, 0.86]], 'glass');
    d.rect('front', -0.4, 1.02, 0.4, 1.4, 'black'); for (let x = -0.35; x < 0.4; x += 0.14) d.rect('front', x, 1.02, x + 0.05, 1.4, 'dark'); d.pair('front', 0.42, 1.14, 0.64, 1.38, 'head');
    d.pair('back', 0.9, 1.2, 1.1, 1.36, 'tail'); d.mark('back', -0.2, 1.05, 0.9); d.rect('top', 2.0, -0.06, 3.0, 0.06, 'deep');
  } };

const SCOUT = {
  id: 'army_scout', name: 'Bastion Outrider', size: [2.42, 2.62, 5.5], z: [-2.7, 2.8], belly: 0.5, radius: 0.56, track: 2.02, axles: [1.62, -1.55], tuning: tuning(6200, 3.17, 2.02, 0.95, { drag: 2.6, finalDrive: 4.0 }), price: 2600, seats: [[0.45, 1.05, 0.95], [-0.45, 1.05, 0.95], [0.5, 1.05, -0.4], [-0.5, 1.05, -0.4]],
  build(m) {
    // A faceted hull that leans in from the waist: nothing on it is upright.
    m.loft([{ z: -2.7, ring: [[0.55, 0.75], [0.74, 1.15], [0.6, 1.5]] }, { z: -2.35, ring: [[0.68, 0.62], [0.84, 1.18], [0.66, 1.72]] }, { z: -0.9, ring: [[0.72, 0.55], [1.02, 1.2], [0.76, 1.92]] },
      { z: 0.75, ring: [[0.72, 0.55], [1.02, 1.2], [0.76, 1.92]] }, { z: 1.45, ring: [[0.7, 0.58], [0.92, 1.2], [0.7, 1.5]] }, { z: 2.5, ring: [[0.6, 0.72], [0.78, 1.08], [0.6, 1.28]] }, { z: 2.78, ring: [[0.5, 0.86], [0.62, 1.02], [0.5, 1.1]] }]);
    for (const z of [1.62, -1.55]) both(x => m.slab([[z - 0.82, 0.98], [z - 0.5, 1.26], [z + 0.5, 1.26], [z + 0.82, 0.98], [z + 0.76, 0.9], [z + 0.46, 1.16], [z - 0.46, 1.16], [z - 0.76, 0.9]], x > 0 ? 0.66 : -1.2, x > 0 ? 1.2 : -0.66, 'dark'));
    m.pair([0.98, 0.72, -0.62], [1.18, 1.12, 0.66], 'dark'); m.pair([0.95, 0.5, -0.5], [1.16, 0.58, 0.6], 'steel');
    // Visors under raised flaps, wire cutter, tow hooks, cans, exhaust and an aerial.
    both(x => { m.quad([x * 0.44 + 0.24, 1.6, 1.32], [x * 0.44 + 0.24, 1.86, 0.92], [x * 0.44 - 0.24, 1.86, 0.92], [x * 0.44 - 0.24, 1.6, 1.32], 'glass'); m.box([x * 0.44 - 0.26, 1.88, 0.66], [x * 0.44 + 0.26, 1.95, 1.0], 'dark'); m.box([x * 0.45 - 0.06, 0.86, 2.72], [x * 0.45 + 0.06, 0.96, 2.9], 'steel');
      m.box([x * 0.52 - 0.12, 1.1, 2.52], [x * 0.52 + 0.12, 1.28, 2.72], 'head'); m.box([x * 0.52 - 0.12, 1.0, -2.76], [x * 0.52 + 0.12, 1.12, -2.68], 'tail'); });
    m.box([-0.34, 1.1, -2.94], [0.34, 1.52, -2.66], 'deep'); m.tube([0.82, 1.1, -2.3], [0.9, 1.5, -1.0], 0.07, 0.07, 6, 'steel'); m.tube([-0.6, 1.9, -1.2], [-0.62, 3.4, -1.5], 0.016, 0.008, 3, 'black');
  },
  skin(d) {
    d.rect('side', 0.22, 0.7, 0.27, 1.85, 'deep'); d.rect('side', -0.52, 0.7, -0.47, 1.85, 'deep'); d.rect('side', -0.12, 1.5, 0.12, 1.66, 'glass'); d.rect('side', -1.3, 1.45, -1.05, 1.58, 'glass'); d.mark('side', -0.3, 1.24, 0.6); d.mark('back', -0.5, 1.2, 0.8);
    d.rect('top', 1.6, -0.5, 2.3, 0.5, 'deep'); for (let z = 1.66; z < 2.3; z += 0.16) d.rect('top', z, -0.46, z + 0.08, 0.46, 'steel'); d.rect('top', -2.2, -0.5, -1.5, 0.5, 'deep');
  },
  parts(make) {
    // A small ring turret with a shielded heavy machine gun.
    const turret = make('turret', [0, 1.92, -0.3], [0, 1, 0]);
    turret.loft([{ z: -0.62, ring: [[0.34, 0], [0.42, 0.24], [0.32, 0.44]] }, { z: 0.24, ring: [[0.46, 0], [0.54, 0.22], [0.4, 0.46]] }, { z: 0.62, ring: [[0.3, 0], [0.34, 0.16], [0.28, 0.3]] }], 'paint');
    turret.box([-0.2, 0.44, -0.4], [0.2, 0.5, 0.06], 'dark'); turret.box([0.4, 0.3, -0.1], [0.56, 0.42, 0.24], 'steel'); both(x => turret.tube([x * 0.42, 0.24, 0.3], [x * 0.56, 0.34, 0.5], 0.05, 0.05, 5, 'steel'));
    const gun = make('gun', [0, 2.12, 0.24], [1, 0, 0]);
    gun.box([-0.11, -0.1, -0.1], [0.11, 0.12, 0.34], 'deep'); gun.tube([0, 0, 0.3], [0, 0, 1.45], 0.045, 0.035, 6, 'steel'); gun.tube([0, 0, 1.4], [0, 0, 1.56], 0.06, 0.06, 6, 'black');
  }, muzzle: [0, 2.12, 1.8] };

const oval = (z0, z1, y0, y1, k) => [[z0, (y0 + y1) / 2], [z0 + k * 0.4, y1 - 0.12], [z0 + k, y1], [z1 - k, y1], [z1 - k * 0.3, y1 - 0.14], [z1, (y0 + y1) / 2 + 0.06], [z1 - k * 1.25, y0], [z0 + k * 1.1, y0]];
const TRACKED = {
  id: 'army_tracked', name: 'Bastion Crawler', size: [3.1, 2.55, 6.4], z: [-3.2, 3.2], belly: 0.42, radius: 0.36, track: 2.48, axles: [1.7, -1.7],
  tuning: tuning(24000, 3.4, 2.48, 0.9, { grip: 0.95, maxSteerRad: 0.7, drag: 9, finalDrive: 7.6, torqueCurve: [[650, 900], [1200, 1700], [1900, 1750], [2500, 1400], [2800, 0]], reverseLimitMps: 4 }), price: 6000, seats: [[0.4, 0.95, 1.3], [-0.45, 1.2, -0.3], [0.45, 1.2, -0.3], [0, 1.1, -1.4]],
  build(m) {
    m.loft([{ z: -3.0, ring: [[0.95, 0.62], [0.95, 1.2], [0.92, 1.34]] }, { z: -2.7, ring: [[0.95, 0.44], [0.95, 1.2], [0.92, 1.5]] }, { z: 1.2, ring: [[0.95, 0.44], [0.95, 1.2], [0.92, 1.44]] }, { z: 2.7, ring: [[0.95, 0.5], [0.95, 0.96], [0.92, 1.06]] }, { z: 3.1, ring: [[0.92, 0.74], [0.92, 0.86], [0.9, 0.92]] }]);
    both(x => {
      const [a, b] = x > 0 ? [0.94, 1.5] : [-1.5, -0.94];
      m.slab(oval(-3.18, 3.18, 0.0, 0.98, 0.55), a, b, 'black', 'track');
      // Links across the running surface, road wheels, and skirts of plates over the upper half.
      for (let z = -2.4; z < 2.4; z += 0.4) { m.box([a - 0.01, -0.0, z], [b + 0.01, 0.05, z + 0.16], 'rubber', '-y'); }
      for (let i = 0; i < 6; i++) { const z = -2.1 + i * 0.82; m.tube([x * 1.4, 0.36, z], [x * 1.53, 0.36, z], 0.32, 0.3, 9, 'dark'); m.tube([x * 1.53, 0.36, z], [x * 1.56, 0.36, z], 0.1, 0.09, 5, 'steel'); }
      for (const [z, r] of [[2.72, 0.27], [-2.78, 0.27]]) m.tube([x * 1.4, 0.56, z], [x * 1.52, 0.56, z], r, r, 8, 'steel');
      const [c, d] = x > 0 ? [1.45, 1.55] : [-1.55, -1.45];
      for (let i = 0; i < 5; i++) m.box([c, 0.66, -2.75 + i * 1.08], [d, 1.16, -1.71 + i * 1.08]);
      m.box([Math.min(x * 0.9, x * 1.52), 1.0, -3.1], [Math.max(x * 0.9, x * 1.52), 1.18, 2.72]); m.box([x * 1.2 - 0.12, 1.18, 2.4], [x * 1.2 + 0.12, 1.34, 2.62], 'head'); m.box([x * 1.2 - 0.12, 1.02, -3.16], [x * 1.2 + 0.12, 1.14, -3.08], 'tail');
      m.box([x * 1.2 - 0.26, 1.18, -2.4], [x * 1.2 + 0.26, 1.42, -1.0], 'deep');
    });
    m.box([-0.7, 1.5, -2.6], [0.7, 1.56, -1.7], 'steel'); m.box([0.2, 1.38, 1.0], [0.62, 1.5, 1.4], 'dark'); m.box([0.26, 1.42, 1.34], [0.56, 1.5, 1.46], 'glass');
    both(x => m.box([x * 0.6 - 0.08, 0.72, 3.02], [x * 0.6 + 0.08, 0.86, 3.2], 'steel')); m.box([-0.5, 0.96, -3.18], [0.5, 1.26, -3.0], 'deep');
  },
  skin(d) { d.mark('side', 1.35, 0.7, 0.85); for (let z = -2.5; z < -1.7; z += 0.14) d.rect('top', z, -0.7, z + 0.07, 0.7, 'black'); d.rect('top', 1.9, -0.8, 1.96, 0.8, 'deep'); d.mark('back', -0.2, 0.8, 0.8); d.rect('front', -0.9, 0.86, 0.9, 0.9, 'deep'); },
  parts(make) {
    const turret = make('turret', [0, 1.46, -0.35], [0, 1, 0]);
    turret.loft([{ z: -1.35, ring: [[0.6, 0.08], [0.78, 0.4], [0.62, 0.66]] }, { z: -0.7, ring: [[0.92, 0], [1.1, 0.34], [0.84, 0.76]] }, { z: 0.5, ring: [[0.92, 0], [1.08, 0.32], [0.8, 0.72]] }, { z: 1.25, ring: [[0.4, 0.06], [0.5, 0.24], [0.4, 0.44]] }], 'paint');
    turret.tube([0.36, 0.7, -0.4], [0.36, 0.92, -0.4], 0.3, 0.28, 8, 'dark'); turret.box([-0.6, 0.72, -0.5], [-0.2, 0.8, -0.05], 'deep'); turret.box([-0.62, 0.7, 0.3], [-0.38, 0.92, 0.55], 'dark'); turret.box([-0.6, 0.76, 0.54], [-0.4, 0.88, 0.57], 'glass');
    turret.box([-0.8, 0.12, -1.75], [0.8, 0.5, -1.3], 'canvas'); both(x => { for (let i = 0; i < 3; i++) turret.tube([x * 0.98, 0.36, 0.3 + i * 0.16], [x * 1.18, 0.46, 0.4 + i * 0.16], 0.05, 0.05, 5, 'steel'); }); turret.tube([-0.7, 0.6, -1.0], [-0.72, 2.2, -1.3], 0.018, 0.008, 3, 'black');
    const gun = make('gun', [0, 1.72, 0.75], [1, 0, 0]);
    gun.box([-0.24, -0.18, -0.1], [0.24, 0.2, 0.4], 'dark'); gun.tube([0, 0, 0.36], [0, 0, 1.6], 0.12, 0.1, 8, 'dark'); gun.tube([0, 0, 1.55], [0, 0, 2.0], 0.14, 0.14, 8, 'steel'); gun.tube([0, 0, 1.98], [0, 0, 3.3], 0.085, 0.075, 8, 'dark'); gun.tube([0, 0, 3.26], [0, 0, 3.55], 0.12, 0.12, 8, 'black');
  }, muzzle: [0, 1.72, 4.35] };

const HELI = {
  id: 'army_heli', name: 'Bastion Hornet', kind: 'heli', size: [2.9, 3.3, 11.2], z: [-6.9, 3.3], belly: 0.4, mass: 3900, cruise: 34, topSpeed: 52, stallSpeed: null, climb: 8, takeOff: 0, wingArea: 0, rotorRadius: 5.4,
  seats: [[0, 1.55, 0.85], [0, 1.1, 2.0]], board: [1.6, 0, 1.0], gear: [[0.95, 0, 0.9], [-0.95, 0, 0.9], [0, 0.35, -5.9]], door: 'up',
  solids: [{ at: [0, 1.4, 0.2], half: [0.7, 0.95, 3.0] }, { at: [0, 1.75, -4.3], half: [0.3, 0.45, 2.3] }, { at: [0, 1.35, -0.1], half: [1.45, 0.15, 0.45] }],
  parts(make) {
    const body = make('body', [0, 0, 0], [0, 1, 0]);
    // Narrow, with two seats behind each other; a hump for the engines; the tail boom rises.
    body.loft([{ z: -2.3, ring: [[0.24, 1.35], [0.36, 1.75], [0.26, 2.1]] }, { z: -1.3, ring: [[0.42, 0.85], [0.62, 1.5], [0.46, 2.2]] }, { z: 0.35, ring: [[0.42, 0.62], [0.62, 1.3], [0.46, 2.1]] }, { z: 0.5, ring: [[0.42, 0.62], [0.6, 1.2], [0.52, 1.5]] },
      { z: 2.4, ring: [[0.34, 0.6], [0.46, 0.92], [0.4, 1.1]] }, { z: 3.1, ring: [[0.2, 0.72], [0.26, 0.86], [0.2, 0.98]] }, { z: 3.26, ring: [[0.1, 0.78], [0.12, 0.84], [0.1, 0.9]] }]);
    body.loft([{ z: -6.5, ring: [[0.09, 1.98], [0.14, 2.12], [0.09, 2.26]] }, { z: -2.2, ring: [[0.2, 1.48], [0.3, 1.78], [0.22, 2.06]] }]);
    body.slab([[-6.9, 3.3], [-6.45, 3.3], [-5.7, 2.2], [-5.9, 2.0], [-6.6, 2.0]], -0.05, 0.05, 'dark'); body.slab([[-6.3, 2.02], [-5.95, 2.02], [-6.1, 1.42], [-6.4, 1.42]], -0.04, 0.04, 'dark'); body.box([-1.0, 2.02, -5.75], [1.0, 2.08, -5.3], 'dark');
    both(x => {
      body.loft; body.tube([x * 0.56, 1.95, -1.7], [x * 0.56, 1.95, 0.3], 0.26, 0.3, 8, 'dark'); body.tube([x * 0.56, 1.95, 0.28], [x * 0.56, 1.95, 0.34], 0.22, 0.22, 8, 'black'); body.tube([x * 0.58, 1.98, -1.7], [x * 0.78, 2.06, -2.1], 0.18, 0.2, 7, 'steel');
      body.box([Math.min(x * 0.5, x * 1.42), 1.3, -0.55], [Math.max(x * 0.5, x * 1.42), 1.4, 0.2], 'dark');
      body.tube([x * 1.2, 1.12, -0.75], [x * 1.2, 1.12, 0.5], 0.17, 0.17, 8, 'deep'); body.tube([x * 1.2, 1.12, 0.5], [x * 1.2, 1.12, 0.56], 0.14, 0.14, 8, 'black');
      body.tube([x * 0.5, 0.85, 0.4], [x * 0.95, 0.3, 0.9], 0.06, 0.05, 5, 'steel'); body.wheel([x * 0.95, 0.28, 0.9], 0.28, 0.18, x);
    });
    body.tube([0, 1.5, -5.6], [0, 0.42, -5.9], 0.05, 0.04, 5, 'steel'); body.wheel([0, 0.35, -5.9], 0.17, 0.12, 1); body.tube([0, 2.15, -0.35], [0, 2.92, -0.35], 0.16, 0.11, 8, 'steel'); body.box([-0.3, 2.1, -1.6], [0.3, 2.34, 0.2], 'dark');
    // Seats and the two crew stations behind flat panes.
    for (const [y, z] of [[1.42, 0.78], [1.05, 1.95]]) { body.box([-0.24, y, z - 0.2], [0.24, y + 0.1, z + 0.22], 'seat'); body.box([-0.24, y, z - 0.3], [0.24, y + 0.62, z - 0.2], 'seat'); body.box([-0.28, y + 0.14, z + 0.5], [0.28, y + 0.4, z + 0.58], 'black'); }
    const glass = make('glass', [0, 0, 0], [0, 1, 0]);
    glass.loft([{ z: 0.42, ring: [[0.5, 1.5], [0.44, 1.86], [0.28, 2.16]] }, { z: 1.05, ring: [[0.5, 1.4], [0.42, 1.78], [0.28, 2.08]] }, { z: 1.42, ring: [[0.48, 1.28], [0.38, 1.5], [0.26, 1.66]] }], 'glass');
    glass.loft([{ z: 1.42, ring: [[0.46, 1.24], [0.38, 1.5], [0.26, 1.68]] }, { z: 2.1, ring: [[0.42, 1.12], [0.34, 1.4], [0.22, 1.56]] }, { z: 2.72, ring: [[0.34, 1.0], [0.22, 1.08], [0.12, 1.12]] }], 'glass');
    glass.box([-0.03, 2.08, 0.42], [0.03, 2.18, 1.08], 'dark'); both(x => glass.box([x * 0.46 - 0.03, 1.3, 1.38], [x * 0.46 + 0.03, 1.7, 1.45], 'dark'));
    const gun = make('gun', [0, 0.62, 2.5], [0, 1, 0]);
    gun.tube([0, 0.08, 0], [0, -0.14, 0], 0.17, 0.15, 7, 'steel'); gun.tube([0, -0.12, -0.2], [0, -0.12, 1.0], 0.05, 0.04, 6, 'black');
    const main = make('main_rotor', [0, 2.95, -0.35], [0, 1, 0]);
    main.tube([0, -0.08, 0], [0, 0.12, 0], 0.22, 0.16, 8, 'steel');
    for (let i = 0; i < 4; i++) { const t = i * Math.PI / 2, u = [Math.cos(t), 0, Math.sin(t)], v = [-u[2], 0, u[0]], at = (r, w, y) => add(add(mul(u, r), mul(v, w)), [0, y, 0]);
      const [a, b, c, d] = [at(0.15, -0.14, 0.05), at(0.15, 0.14, 0.05), at(5.4, 0.16, 0.0), at(5.4, -0.16, 0.0)], low = p => add(p, [0, -0.05, 0]); main.quad(a, b, c, d, 'black'); main.quad(low(d), low(c), low(b), low(a), 'steel'); main.quad(low(a), a, d, low(d), 'black'); main.quad(b, low(b), low(c), c, 'black'); }
    const tail = make('tail_rotor', [0.16, 3.0, -6.6], [1, 0, 0]);
    tail.tube([-0.12, 0, 0], [0.08, 0, 0], 0.09, 0.07, 6, 'steel'); tail.box([0.0, -0.95, -0.08], [0.03, 0.95, 0.08], 'black'); tail.box([0.0, -0.08, -0.95], [0.03, 0.08, 0.95], 'black');
    const blur = make('rotor_blur', [0, 2.97, -0.35], [0, 1, 0]);
    for (let i = 0; i < 9; i++) { const a = i / 9 * 2 * Math.PI, b = a + 0.24, p = (r, t) => [Math.cos(t) * r, 0, Math.sin(t) * r]; blur.quad(p(0.5, a), p(0.5, b), p(5.4, b), p(5.4, a), 'steel'); blur.quad(p(5.4, a), p(5.4, b), p(0.5, b), p(0.5, a), 'steel'); }
  }, muzzle: [0, 0.5, 3.5],
  skin(d) { d.mark('side', -1.0, 1.3, 1); d.mark('side', -5.0, 1.78, 0.6); d.rect('side', -2.2, 1.2, -2.15, 2.2, 'deep'); d.rect('side', 0.36, 0.7, 0.42, 1.5, 'deep'); d.rect('front', -0.1, 0.76, 0.1, 0.92, 'head'); } };

function make(car) {
  const { skin, uv } = skinOf(car), parts = [];
  const part = (name, pivot, axis) => {
    const m = new Mesh((n, s) => { const f = uv(n, s); return p => f(add(p, pivot)); });
    parts.push({ name, pivot, axis, mesh: m });
    return m;
  };
  const body = new Mesh(uv);
  car.build?.(body); car.parts?.(part);
  const out = { schema: `opencity-bevy.${car.kind ? 'aircraft' : 'car'}.v1`, id: car.id, name: car.name, source: MADE, paint: PAINT, size: car.size, z: car.z, belly: car.belly, muzzle: car.muzzle, seats: car.seats };
  if (car.kind) for (const k of ['kind', 'mass', 'cruise', 'topSpeed', 'stallSpeed', 'climb', 'takeOff', 'wingArea', 'rotorRadius', 'board', 'gear', 'door', 'solids']) out[k] = car[k];
  else Object.assign(out, { price: car.price, wheelRadius: car.radius, wheels: car.axles.flatMap(z => [[-car.track / 2, car.radius, z], [car.track / 2, car.radius, z]]), engineGain: 1, tuning: car.tuning });
  // As in all aircraft files, a part's vertices are where they are on the whole vehicle, not about the pivot.
  const inPlace = p => p.mesh.triangles.map(t => t.map(v => [round(v[0] + p.pivot[0]), round(v[1] + p.pivot[1]), round(v[2] + p.pivot[2]), ...v.slice(3)]));
  out.parts = parts.map(p => ({ name: p.name, pivot: p.pivot, axis: p.axis, vertices: inPlace(p).flat() }));
  if (!car.kind) out.vertices = body.triangles.flat();
  const placed = parts.filter(p => p.name !== 'rotor_blur').flatMap(inPlace);
  return { car, out, skin, count: body.triangles.length + parts.reduce((n, p) => n + p.mesh.triangles.length, 0), triangles: [...body.triangles, ...placed] };
}

// ---- the depot ----------------------------------------------------------------------------------------------------------
// It lies east of the dead end in the south of the main north-south road. World metres; a block is [centre], [size], yaw, colour, solid.

function depot() {
  const blocks = [], P = { x0: 34, x1: 126, z0: 544, z1: 640 }, GATE = 601;
  const put = (at, size, colour, solid = true, yaw = 0) => blocks.push({ at: at.map(round), size: size.map(round), yaw, colour, solid });
  const paint = (x0, z0, x1, z1, colour, top = 0.02) => put([(x0 + x1) / 2, top - 0.05, (z0 + z1) / 2], [x1 - x0, 0.1, z1 - z0], colour, false);
  const WALL = 0x5c6350, POST = 0x3e4338, ROOF = 0x474b42, SAND = 0xa89870, CONCRETE = 0x8b8d86, ASPHALT = 0x4b4d4e, LINE = 0xc8c2a0;
  // The ground, the way in from the main road over the kerb, and the parking bays.
  paint(P.x0, P.z0, P.x1, P.z1, CONCRETE); paint(10.6, GATE - 4.6, 15.4, GATE + 4.6, ASPHALT, 0.175); paint(15.4, GATE - 4.6, P.x0, GATE + 4.6, ASPHALT, 0.03); paint(P.x0, GATE - 4.6, 92, GATE + 4.6, ASPHALT, 0.03);
  for (let x = 58; x <= 88; x += 7.5) paint(x - 0.08, 610, x + 0.08, 620, LINE, 0.04);
  // A wall of steel panels between posts, a rail on top.
  const wall = (ax, az, bx, bz) => {
    const far = Math.hypot(bx - ax, bz - az), n = Math.round(far / 6), along = bx !== ax;
    put([(ax + bx) / 2, 1.3, (az + bz) / 2], along ? [far, 2.6, 0.12] : [0.12, 2.6, far], WALL);
    put([(ax + bx) / 2, 2.86, (az + bz) / 2], along ? [far, 0.05, 0.05] : [0.05, 0.05, far], POST, false);
    for (let i = 0; i <= n; i++) put([ax + (bx - ax) * i / n, 1.5, az + (bz - az) * i / n], [0.24, 3, 0.24], POST);
  };
  wall(P.x0, P.z0, P.x1, P.z0); wall(P.x1, P.z0, P.x1, P.z1); wall(P.x0, P.z1, P.x1, P.z1); wall(P.x0, P.z0, P.x0, GATE - 6.4); wall(P.x0, GATE + 4.6, P.x0, P.z1);
  // Guard house by the gate, with a window band.
  put([38, 1.35, 590.6], [3.2, 2.7, 3.6], 0x7a7c6c); put([38, 2.8, 590.6], [3.8, 0.22, 4.2], ROOF); put([38, 1.7, 592.43], [2.2, 0.8, 0.06], 0x2c3a40, false); put([36.37, 1.7, 590.6], [0.06, 0.8, 2.4], 0x2c3a40, false);
  // Sandbags that give cover on both sides of the way in.
  for (const [x, z, l] of [[46, 593.5, 5], [46, 608.5, 5], [66, 594, 4], [72, 577, 5], [92, 586, 5]]) { put([x, 0.3, z], [0.9, 0.6, l], SAND); put([x, 0.8, z], [0.7, 0.4, l - 0.5], 0x988962); }
  // Quarters, a store, and a vehicle shed that is open to the north.
  const house = (x, z, w, d, h, colour) => { put([x, h / 2, z], [w, h, d], colour); put([x, h + 0.12, z], [w + 0.6, 0.24, d + 0.6], ROOF); for (let i = -1; i <= 1; i++) put([x + i * w * 0.3, h * 0.56, z + d / 2 + 0.02], [w * 0.16, 0.9, 0.06], 0x2c3a40, false); put([x + w * 0.44 - 0.5, 1.05, z + d / 2 + 0.03], [1.0, 2.1, 0.06], POST, false); };
  house(56, 552, 22, 8, 3.6, 0x7a7c6c); house(84, 552, 18, 8, 3.6, 0x72755f);
  put([112, 2.6, 622], [0.3, 5.2, 20], WALL); put([96, 2.6, 634], [32, 5.2, 0.3], WALL); put([80, 2.6, 629], [0.3, 5.2, 10], WALL); put([96, 5.35, 623.5], [33, 0.3, 21.6], ROOF); for (const x of [80, 90.7, 101.3]) put([x, 2.6, 613.2], [0.35, 5.2, 0.35], POST);
  // The watch tower: legs, cabin, roof and a ladder.
  for (const [x, z] of [[118.6, 549.6], [121.4, 549.6], [118.6, 552.4], [121.4, 552.4]]) put([x, 2.6, z], [0.28, 5.2, 0.28], POST);
  put([120, 5.3, 551], [3.8, 0.25, 3.8], ROOF); for (const [dx, dz, w, d] of [[0, 1.8, 3.8, 0.15], [0, -1.8, 3.8, 0.15], [1.8, 0, 0.15, 3.8], [-1.8, 0, 0.15, 3.8]]) put([120 + dx, 5.95, 551 + dz], [w, 1.1, d], WALL);
  for (const [dx, dz] of [[1.75, 1.75], [-1.75, 1.75], [1.75, -1.75], [-1.75, -1.75]]) put([120 + dx, 7.1, 551 + dz], [0.16, 1.4, 0.16], POST); put([120, 7.9, 551], [4.4, 0.2, 4.4], ROOF);
  // Where the helicopter stands.
  for (const [x0, z0, x1, z1] of [[88, 566, 108, 567], [88, 585, 108, 586], [88, 567, 89, 585], [107, 567, 108, 585], [97.4, 572, 98.6, 580], [94, 575.4, 102, 576.6]]) paint(x0, z0, x1, z1, LINE, 0.04);
  // Crates, drums and the fuel tank on its cradle.
  for (const [x, z, s, h] of [[60, 566, 1.6, 1.3], [62, 567, 1.6, 1.3], [60.6, 566.5, 1.2, 2.3], [76, 566, 2, 1.4], [118, 600, 1.8, 1.5], [118, 603, 1.8, 1.5], [54, 626, 1.8, 1.4]]) put([x, h / 2, z], [s, h, s], 0x6f6a4c);
  for (const [x, z] of [[116, 584], [116.8, 584.4], [116.3, 585.2]]) put([x, 0.45, z], [0.6, 0.9, 0.6], 0x4a5a3a);
  put([119, 1.5, 572], [2.2, 2.0, 6.4], 0x9a9c92); put([119, 0.3, 570], [2.4, 0.6, 0.6], POST); put([119, 0.3, 574], [2.4, 0.6, 0.6], POST);
  // Lamps on masts, with no light of their own.
  for (const [x, z] of [[50, 611], [72, 588], [112, 598]]) { put([x, 3, z], [0.2, 6, 0.2], POST); put([x, 6.05, z], [1.4, 0.16, 0.4], 0xd8d4bc, false); }
  // Boards that say, without words, whose ground this is.
  for (const z of [584, 612]) { put([33.8, 1.6, z], [0.06, 1.1, 1.8], 0xc23a2a, false); put([33.76, 1.6, z], [0.06, 0.24, 1.4], 0xe8e4d8, false); }
  const boom = [];
  for (let i = 0; i < 6; i++) boom.push({ at: [P.x0, 1.0, GATE - 3.75 + i * 1.5], size: [0.14, 0.18, 1.5], yaw: 0, colour: i % 2 ? 0xe8e4d8 : 0xc23a2a, solid: true });
  boom.push({ at: [P.x0, 0.55, GATE - 4.7], size: [0.4, 1.1, 0.4], yaw: 0, colour: POST, solid: true });
  return { schema: 'opencity-bevy.army-depot.v1', source: MADE, area: [P.x0, P.z0, P.x1, P.z1], gate: [P.x0, GATE], road: [4.1, GATE], blocks, boom,
    // Bays for the vehicles that stand here, the place columns start from, the helicopter's pad, and the guards' posts and rounds.
    bays: [{ model: 'army_truck', at: [61.7, 615], yaw: Math.PI }, { model: 'army_scout', at: [69.2, 615], yaw: Math.PI }, { model: 'army_tracked', at: [96, 624], yaw: Math.PI }],
    start: { at: [84, GATE], yaw: -Math.PI / 2 }, pad: [98, 576], tower: [120, 5.43, 551],
    guards: [[[37.2, 595.2]], [[37, 607.5]], [[50, 586], [50, 562], [70, 562], [70, 586]], [[104, 590], [110, 562], [88, 562], [88, 590]], [[92, 608], [58, 607]], [[100, 611]]] };
}

// ---- pictures -----------------------------------------------------------------------------------------------------------

/** Draws coloured triangles from a camera that looks along (yaw, pitch). `colour(t, u, v, w)` gives a pixel. */
function draw(image, depth, W, H, [ox, oy, w, h], centre, scale, yaw, pitch, list, colour) {
  const light = unit([0.45, 0.8, 0.5]), [cy, sy, cp, sp] = [Math.cos(yaw), Math.sin(yaw), Math.cos(pitch), Math.sin(pitch)];
  const project = q => { const p = sub(q.slice(0, 3), centre), x = p[0] * cy - p[2] * sy, z = p[0] * sy + p[2] * cy; return [ox + w / 2 + x * scale, oy + h / 2 - (p[1] * cp - z * sp) * scale, -(z * cp + p[1] * sp)]; };
  for (const t of list) {
    const [a, b, c] = t.map(project), area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if (area > -1e-9) continue; // seen from behind, as the game culls it
    const k = 0.5 + 0.5 * Math.max(0, dot(t[0].slice(3, 6), light));
    for (let y = Math.max(oy, Math.floor(Math.min(a[1], b[1], c[1]))); y <= Math.min(oy + h - 1, Math.max(a[1], b[1], c[1])); y++) for (let x = Math.max(ox, Math.floor(Math.min(a[0], b[0], c[0]))); x <= Math.min(ox + w - 1, Math.max(a[0], b[0], c[0])); x++) {
      const px = x + 0.5, py = y + 0.5, u = ((b[0] - px) * (c[1] - py) - (b[1] - py) * (c[0] - px)) / area, v = ((c[0] - px) * (a[1] - py) - (c[1] - py) * (a[0] - px)) / area, m = 1 - u - v;
      if (u < 0 || v < 0 || m < 0) continue;
      const d = u * a[2] + v * b[2] + m * c[2], i = y * W + x;
      if (d >= depth[i]) continue;
      depth[i] = d;
      image.set([...colour(t, u, v, m).map(q => Math.min(255, q * k)), 255], i * 4);
    }
  }
}
const canvas = (W, H) => { const image = new Uint8Array(W * H * 4); for (let i = 0; i < W * H; i++) image.set([120, 140, 160, 255], i * 4); return [image, new Float64Array(W * H).fill(Infinity)]; };
const rgb = c => [c >> 16, (c >> 8) & 255, c & 255];
const skinned = skin => (t, u, v, w) => {
  const at = k => Math.min(127, Math.floor((t[0][k] * u + t[1][k] * v + t[2][k] * w) * SIZE)), j = (at(7) * SIZE + at(6)) * 4;
  return [0, 1, 2].map(q => skin[j + q] * (skin[j + 3] === 128 ? rgb(PAINT)[q] / 255 : 1));
};
function pictures(made) {
  const [cw, ch] = [420, 300], W = cw * 4, H = ch * made.length, [image, depth] = canvas(W, H);
  made.forEach((m, row) => {
    const plain = new Mesh((_, s) => () => [(66 + SWATCH.indexOf(s) * 4) / SIZE, 126 / SIZE]);
    if (!m.car.kind) for (const [x, y, z] of m.out.wheels) plain.wheel([x, y, z], m.car.radius, m.car.radius * 0.5, Math.sign(x));
    const list = [...m.triangles, ...plain.triangles];
    [[-0.75, 0.32], [-Math.PI / 2, 0.02], [Math.PI - 0.75, 0.32], [0, 0.05]].forEach(([yaw, pitch], n) => draw(image, depth, W, H, [n * cw, row * ch, cw, ch], [0, m.car.size[1] / 2, (m.car.z[0] + m.car.z[1]) / 2], (cw - 20) / (m.car.size[2] * 1.02), yaw, pitch, list, skinned(m.skin)));
  });
  return encodePng(W, H, image);
}
function depotPicture(d) {
  const W = 1400, H = 900, [image, depth] = canvas(W, H), tris = [];
  for (const b of [...d.blocks, ...d.boom, { at: [60, -0.2, 590], size: [150, 0.1, 130], colour: 0x7c8a5c }, { at: [0, -0.1, 590], size: [21.4, 0.14, 130], colour: 0x3a3c40 }]) {
    const m = new Mesh(() => () => [0, 0]); m.box(sub(b.at, mul(b.size, 0.5)), add(b.at, mul(b.size, 0.5)), 'x'); m.triangles.forEach(t => tris.push(Object.assign(t, { colour: rgb(b.colour) })));
  }
  for (const bay of d.bays) { const m = MADE_ALL.find(q => q.car.id === bay.model), [c, s] = [Math.cos(bay.yaw), Math.sin(bay.yaw)], turn = (x, z) => [x * c + z * s, z * c - x * s]; m.triangles.forEach(t => tris.push(Object.assign(t.map(v => { const [x, z] = turn(v[0], v[2]), [nx, nz] = turn(v[3], v[5]); return [x + bay.at[0], v[1], z + bay.at[1], nx, v[4], nz, v[6], v[7]]; }), { skin: skinned(m.skin) }))); }
  draw(image, depth, W, H, [0, 0, W, H], [66, 0, 592], 9.2, 0.62 + Math.PI, 0.62, tris, (t, u, v, w) => t.skin ? t.skin(t, u, v, w) : t.colour);
  return encodePng(W, H, image);
}

mkdirSync(OUT, { recursive: true });
const MADE_ALL = [TRUCK, SCOUT, TRACKED, HELI].map(make), yard = depot();
for (const m of MADE_ALL) {
  writeFileSync(join(OUT, `${m.car.id}.json`), `${JSON.stringify(m.out).replace(/"vertices":\[\[/g, '\n"vertices":[[')}\n`);
  writeFileSync(join(OUT, `${m.car.id}.png`), encodePng(SIZE, SIZE, m.skin));
  console.log(`${m.car.id}: ${m.count} triangles`);
}
writeFileSync(join(OUT, 'depot.json'), `${JSON.stringify(yard).replace(/\{"at"/g, '\n{"at"')}\n`);
console.log(`depot: ${yard.blocks.length} blocks`);
const at = process.argv.indexOf('--preview');
if (at > 0) {
  const dir = resolve(process.argv[at + 1]); mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, 'army-vehicles.png'), pictures(MADE_ALL)); writeFileSync(join(dir, 'army-depot.png'), depotPicture(yard));
}
