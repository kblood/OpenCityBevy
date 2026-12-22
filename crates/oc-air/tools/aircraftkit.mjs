// Shapes for our aircraft, on top of the boats' kit: a painted skin, fuselages with real window openings and a cabin inside, wings with
// hinged surfaces, propellers, rotors, wheels. Frame: y up, +z ahead, +x left. Every shape is a closed body that turns itself outwards.
import { SIZE, C, shade, sub, add, mul, cross, dot, unit, round, Mesh } from '../../oc-water/tools/boatkit.mjs';

export const lerp = (a, b, t) => a + (b - a) * t;
export const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
export const mix = (a, b, t) => a.map((v, i) => lerp(v, b[i], t));
export const mirror = p => [-p[0], ...p.slice(1)];
export const both = f => { f(1); f(-1); };
export const at3 = v => v.slice(0, 3);
export const len = v => Math.hypot(v[0], v[1], v[2]);
export const volume = list => list.reduce((s, [a, b, c]) => s + dot(a, cross(b, c)) / 6, 0);
const within = (p, x, y) => { let hit = false; for (let i = 0, j = p.length - 1; i < p.length; j = i++) if (p[i][1] > y !== p[j][1] > y && x < (p[j][0] - p[i][0]) * (y - p[i][1]) / (p[j][1] - p[i][1]) + p[i][0]) hit = !hit; return hit; };

/** Colours of our own next to the kit's. `pane` is the glass part's: the game may draw that part half clear. */
export const INK = { ...C, pane: [92, 128, 150, 255], shine: [168, 200, 212, 255], cream: [232, 222, 194, 255], inside: [92, 94, 98, 255], floor: [62, 62, 66, 255], seat: [120, 78, 50, 255], seatDark: [60, 64, 74, 255],
  dial: [206, 220, 206, 255], sky: [92, 160, 206, 255], green: [54, 120, 84, 255], paintDark: [150, 150, 150, 128], tyre: [36, 36, 39, 255], blade: [58, 60, 66, 255], streak: [122, 128, 134, 255], tip: [236, 206, 74, 255], silver: [186, 190, 194, 255] };

/** A smooth curve through a table without overshoot (Fritsch-Carlson). Knots rise. */
export function curve(knots, values) {
  const n = knots.length, d = Array.from({ length: n - 1 }, (_, i) => (values[i + 1] - values[i]) / (knots[i + 1] - knots[i]));
  const m = values.map((_, i) => i === 0 ? d[0] : i === n - 1 ? d[n - 2] : d[i - 1] * d[i] <= 0 ? 0 : 2 * d[i - 1] * d[i] / (d[i - 1] + d[i]));
  return u => {
    let i = 0; while (i < n - 2 && u > knots[i + 1]) i++;
    const h = knots[i + 1] - knots[i], t = clamp((u - knots[i]) / h, 0, 1);
    return values[i] * (1 + 2 * t) * (1 - t) ** 2 + m[i] * h * t * (1 - t) ** 2 + values[i + 1] * t * t * (3 - 2 * t) + m[i + 1] * h * t * t * (t - 1);
  };
}

// ---- skin ---------------------------------------------------------------------------------------------------------------

const SMALL = { A: '010101111101101', C: '011100100100011', D: '110101101101110', E: '111100110100111', F: '111100110100100', G: '011100101101011', I: '111010010010111', K: '101101110101101', L: '100100100100111',
  N: '110101101101101', O: '111101101101111', P: '110101110100100', R: '110101110101101', S: '111100111001111', T: '111010010010010', U: '101101101101111', W: '101101111111101', X: '101101010101101', Y: '101101010010010',
  0: '111101101101111', 1: '010110010010111', 2: '111001111100111', 3: '111001011001111', 4: '101101111001001', 5: '111100111001111', 6: '111100111101111', 7: '111001001010010', 8: '111101111101111', 9: '111101111001111', '-': '000000111000000', ' ': '000000000000000' };
const LARGE = { P: '11110110111101111110110001100011000', O: '01110110111101111011110111101101110', L: '11000110001100011000110001100011111', I: '11110011000110001100011000110011110', C: '01111110001100011000110001100001111', E: '11111110001100011110110001100011111' };

/** The 128 x 128 skin. A view is a field { at: [x, y, w, h], from: [a, b], to: [a, b], on?, base }; the last eight rows hold a 4 x 4 field
 *  for every flat colour used. Views without `on` take their place from the two extra numbers a point carries. */
export class Skin {
  constructor(views) {
    this.data = new Uint8Array(SIZE * SIZE * 4); this.views = views; this.flat = [];
    for (let i = 0; i < SIZE * SIZE; i++) this.data.set(C.trim, i * 4);
    for (const v of Object.values(views)) { if (v.at[0] + v.at[2] > SIZE || v.at[1] + v.at[3] > 120) throw new Error('a view leaves the skin'); for (let y = 0; y < v.at[3]; y++) for (let x = 0; x < v.at[2]; x++) this.put(v, x, y, this.colour(v.base ?? 'paint')); }
  }
  colour(c) { const v = typeof c === 'string' ? INK[c] : c; if (!v) throw new Error(`no colour ${c}`); return v; }
  texel(v, [a, b]) { return [(a - v.from[0]) / (v.to[0] - v.from[0]) * v.at[2], (b - v.from[1]) / (v.to[1] - v.from[1]) * v.at[3]]; }
  put(v, x, y, c) { if (x >= 0 && y >= 0 && x < v.at[2] && y < v.at[3]) this.data.set(c, ((v.at[1] + y) * SIZE + v.at[0] + x) * 4); }
  fill(names, points, colour) {
    for (const name of [].concat(names)) {
      const v = this.views[name], p = points.map(q => this.texel(v, q));
      for (let y = 0; y < v.at[3]; y++) for (let x = 0; x < v.at[2]; x++) if (within(p, x + 0.5, y + 0.5)) this.put(v, x, y, this.colour(typeof colour === 'function' ? colour(x, y) : colour));
    }
    return this;
  }
  rect(names, a0, b0, a1, b1, c) { return this.fill(names, [[a0, b0], [a1, b0], [a1, b1], [a0, b1]], c); }
  /** A band of changing width: rows [a, low, high], joined by smooth curves. */
  band(names, rows, c) {
    const r = [...rows].sort((p, q) => p[0] - q[0]), k = r.map(q => q[0]), lo = curve(k, r.map(q => q[1])), hi = curve(k, r.map(q => q[2])), up = [], down = [];
    for (let i = 0; i <= 40; i++) { const a = lerp(k[0], k.at(-1), i / 40); up.push([a, hi(a)]); down.unshift([a, lo(a)]); }
    return this.fill(names, [...up, ...down], c);
  }
  /** A thin closed line, one texel wide, for doors and flaps. */
  line(names, points, c, closed = true) {
    for (const name of [].concat(names)) {
      const v = this.views[name], p = points.map(q => this.texel(v, q));
      p.forEach((a, i) => { if (!closed && i === p.length - 1) return; const b = p[(i + 1) % p.length], n = Math.ceil(Math.max(Math.abs(a[0] - b[0]), Math.abs(a[1] - b[1]), 1)); for (let k = 0; k <= n; k++) this.put(v, Math.floor(lerp(a[0], b[0], k / n)), Math.floor(lerp(a[1], b[1], k / n)), this.colour(c)); });
    }
    return this;
  }
  /** Letters with their middle at (a, b), always readable from left to right. */
  text(names, words, a, b, c, { large = false, scale = [1, 1] } = {}) {
    const [font, w, h] = large ? [LARGE, 5, 7] : [SMALL, 3, 5], [sx, sy] = scale;
    for (const name of [].concat(names)) {
      const v = this.views[name], [cx, cy] = this.texel(v, [a, b]), x0 = Math.round(cx - (words.length * (w + 1) - 1) * sx / 2), y0 = Math.round(cy - h * sy / 2);
      [...words].forEach((l, k) => { for (let y = 0; y < h * sy; y++) for (let x = 0; x < w * sx; x++) if (font[l][Math.floor(y / sy) * w + Math.floor(x / sx)] === '1') this.put(v, x0 + k * (w + 1) * sx + x, y0 + y, this.colour(c)); });
    }
    return this;
  }
  uv(p, swatch) {
    const v = this.views[swatch];
    if (v) { const [a, b] = this.texel(v, v.on ? v.on(p) : p.slice(3, 5)); return [(v.at[0] + clamp(a, 0.5, v.at[2] - 0.5)) / SIZE, (v.at[1] + clamp(b, 0.5, v.at[3] - 0.5)) / SIZE]; }
    const c = this.colour(swatch), id = c.join(); let k = this.flat.indexOf(id);
    if (k < 0) { k = this.flat.push(id) - 1; if (k >= 64) throw new Error('too many flat colours'); for (let i = 0; i < 16; i++) this.data.set(c, ((120 + (k >> 5) * 4 + (i >> 2)) * SIZE + (k & 31) * 4 + (i & 3)) * 4); }
    return [((k & 31) * 4 + 2) / SIZE, (122 + (k >> 5) * 4) / SIZE];
  }
}
/** Both sides of a fuselage, unrolled: along it in metres, round it from 0 (keel) to 1 (top). Each side has its own picture. */
export const unrolled = (z0, z1, h, y = 0, base = 'paint') => ({ left: { at: [0, y, 128, h], from: [z1, 1], to: [z0, 0], base }, right: { at: [0, y + h, 128, h], from: [z0, 1], to: [z1, 0], base } });
export const planform = (at, half, z0, z1, base = 'paint') => ({ at, from: [half, z1], to: [-half, z0], on: p => [p[0], p[2]], base });
export const profile = (at, z0, z1, y0, y1, base = 'paint') => ({ at, from: [z1, y1], to: [z0, y0], on: p => [p[2], p[1]], base });

// ---- shapes -------------------------------------------------------------------------------------------------------------

export class Pen extends Mesh {
  constructor(skin) { super(null); this.skin = skin; this.solid = []; }
  face(points, swatch) {
    const c = cross(sub(at3(points[1]), at3(points[0])), sub(at3(points[2]), at3(points[0]))); if (len(c) < 1e-7) return;
    const n = unit(c); this.triangles.push(points.map(p => [...at3(p), ...n, ...this.skin.uv(p, swatch)].map(round)));
  }
  /** A quad split along its shorter diagonal, so that round shapes stay round. */
  patch(a, b, c, d, swatch) { if (len(sub(a, c)) > len(sub(b, d)) + 1e-6) { this.face([a, b, d], swatch); this.face([b, c, d], swatch); } else { this.face([a, b, c], swatch); this.face([a, c, d], swatch); } }
  /** One closed body: turned outwards when it came out inside out, and remembered for the checks. */
  body(name, make) {
    const from = this.triangles.length; make();
    if (volume(this.triangles.slice(from)) < 0) for (let i = from; i < this.triangles.length; i++) { const [a, b, c] = this.triangles[i].map(p => [p[0], p[1], p[2], -p[3] || 0, -p[4] || 0, -p[5] || 0, p[6], p[7]]); this.triangles[i] = [a, c, b]; }
    this.solid.push([name, from, this.triangles.length]);
  }
  sheet(points, swatch, back = swatch) { for (let i = 1; i + 1 < points.length; i++) { this.face([points[0], points[i], points[i + 1]], swatch); this.face([points[0], points[i + 1], points[i]], back); } }
  /** A closed skin through closed rings of equally many points; `colour(i, k)` for the strip from ring i, corner k. */
  rings(name, rings, colour, caps = [null, null]) {
    const pick = (i, k) => typeof colour === 'function' ? colour(i, k) : colour, n = rings[0].length;
    this.body(name, () => {
      for (let i = 0; i + 1 < rings.length; i++) for (let k = 0; k < n; k++) { const l = (k + 1) % n; this.patch(rings[i][k], rings[i][l], rings[i + 1][l], rings[i + 1][k], pick(i, k)); }
      for (const [r, end] of [[rings[0], 0], [rings.at(-1), 1]]) for (let k = 1; k + 1 < n; k++) this.face(end ? [r[0], r[k], r[k + 1]] : [r[0], r[k + 1], r[k]], caps[end] ?? pick(end ? rings.length - 2 : 0, 0));
    });
  }
  /** A box, turned about its middle by pitch (about x) and yaw (about y). `taper` narrows the top. */
  block(at, half, swatch, { yaw = 0, pitch = 0, taper = [1, 1], front = swatch, top = swatch } = {}) {
    const [cy, sy, cp, sp] = [Math.cos(yaw), Math.sin(yaw), Math.cos(pitch), Math.sin(pitch)];
    const p = (i, j, k) => { const x = i * half[0] * (j > 0 ? taper[0] : 1), y0 = j * half[1], z0 = k * half[2] * (j > 0 ? taper[1] : 1), y = y0 * cp - z0 * sp, z = y0 * sp + z0 * cp; return add(at, [x * cy + z * sy, y, z * cy - x * sy]); };
    this.body('block', () => {
      this.quad(p(1, -1, -1), p(1, 1, -1), p(1, 1, 1), p(1, -1, 1), swatch); this.quad(p(-1, -1, 1), p(-1, 1, 1), p(-1, 1, -1), p(-1, -1, -1), swatch);
      this.quad(p(-1, 1, -1), p(-1, 1, 1), p(1, 1, 1), p(1, 1, -1), top); this.quad(p(-1, -1, 1), p(-1, -1, -1), p(1, -1, -1), p(1, -1, 1), swatch);
      const f = [p(-1, -1, 1), p(1, -1, 1), p(1, 1, 1), p(-1, 1, 1)]; if (this.skin.views[front]) [[1, 0], [0, 0], [0, 1], [1, 1]].forEach((q, i) => f[i].push(...q)); this.quad(...f, front);
      this.quad(p(1, -1, -1), p(-1, -1, -1), p(-1, 1, -1), p(1, 1, -1), swatch);
    });
  }
  /** A bent pipe. `r` is a radius, one per point, or [wide, thick] for a flat strut lying along the aircraft. */
  pipe(points, r, swatch, sides = 5) {
    const n = points.length; let u0 = null;
    const rings = points.map((p, i) => {
      const before = i > 0 ? unit(sub(p, points[i - 1])) : null, after = i < n - 1 ? unit(sub(points[i + 1], p)) : null, w = unit(add(before ?? after, after ?? before));
      const flat = Array.isArray(r) && Array.isArray(r[0]) ? r[i] : null, ref = u0 ?? (Math.abs(w[2]) > 0.9 ? [0, 1, 0] : [0, 0, 1]), u = unit(sub(ref, mul(w, dot(ref, w)))), v = cross(w, u); u0 = u;
      const [ru, rv] = flat ?? (Array.isArray(r) ? [r[i], r[i]] : [r, r]);
      return Array.from({ length: sides }, (_, k) => { const t = (flat ? k : k + 0.5) / sides * 2 * Math.PI; return add(p, add(mul(u, Math.cos(t) * ru), mul(v, Math.sin(t) * rv))); });
    });
    this.rings('pipe', rings, swatch);
  }
  /** Turned on a lathe: a list of [along, radius] on an axis through `at`. A radius of 0 closes the end to a point. */
  lathe(at, axis, list, sides, swatch, phase = 0) {
    const w = unit(axis), u = unit(cross(Math.abs(w[1]) > 0.9 ? [0, 0, 1] : [0, 1, 0], w)), v = cross(w, u), pick = i => typeof swatch === 'function' ? swatch(i) : swatch;
    const p = ([d, r], k) => { const t = (k + phase) / sides * 2 * Math.PI; return add(at, add(mul(w, d), add(mul(u, Math.cos(t) * r), mul(v, Math.sin(t) * r)))); };
    this.body('lathe', () => {
      for (let i = 0; i + 1 < list.length; i++) for (let k = 0; k < sides; k++) this.quad(p(list[i], k), p(list[i], k + 1 === sides ? 0 : k + 1), p(list[i + 1], k + 1 === sides ? 0 : k + 1), p(list[i + 1], k), pick(i));
      for (const [q, end] of [[list[0], 0], [list.at(-1), 1]]) if (q[1] > 1e-5) for (let k = 1; k + 1 < sides; k++) this.face(end ? [p(q, 0), p(q, k), p(q, k + 1)] : [p(q, 0), p(q, k + 1), p(q, k)], pick(end ? list.length - 2 : 0));
    });
  }
}

/** The shape of a fuselage: rows [z, half width, bottom, top, height of the widest place, roundness below, roundness above], z rising.
 *  Roundness 2 is an ellipse, 4 nearly a box. */
export function shape(rows) {
  const f = [1, 2, 3, 4, 5, 6].map(i => curve(rows.map(r => r[0]), rows.map(r => r[i])));
  const ring = z => { const [w, y0, y1, yc, n, m] = f.map(g => g(z)); return { w, y0, y1, yc, at: (t, inset = 0) => {
    const s = Math.sin(Math.PI * t), c = Math.cos(Math.PI * t), e = 2 / (c > 0 ? n : m), x = (w - inset) * (t <= 0 || t >= 1 ? 0 : s ** e);
    return [x, c > 0 ? yc - (yc - y0 - inset) * c ** e : yc + (y1 - yc - inset) * (-c) ** e, z]; } }; };
  /** Where round the ring a height lies: below or above the widest place it is found by halving. */
  const turn = (z, y) => { const r = ring(z); let [a, b] = [0, 1]; for (let i = 0; i < 30; i++) { const m = (a + b) / 2; if (r.at(m)[1] < y) a = m; else b = m; } return (a + b) / 2; };
  /** The half width at a height. */
  const wide = (z, y, inset = 0) => { const r = ring(z); if (y <= r.y0 + inset || y >= r.y1 - inset) return 0; let [a, b] = [0, 1]; for (let i = 0; i < 30; i++) { const m = (a + b) / 2; if (r.at(m, inset)[1] < y) a = m; else b = m; } return r.at((a + b) / 2, inset)[0]; };
  /** The height of the underside, or of the back, at a distance from the middle. */
  const skinAt = (z, x, back = false) => { const r = ring(z); let [a, b] = back ? [1, 0.5] : [0, 0.5]; for (let i = 0; i < 30; i++) { const m = (a + b) / 2; if (r.at(m)[0] < x) a = m; else b = m; } return r.at((a + b) / 2)[1]; };
  return { ring, turn, wide, skinAt, z0: rows[0][0], z1: rows.at(-1)[0] };
}

/** A fuselage over stations `zs` (rising) and turns `ts` (0 keel to 1 top). `cell(z, t)` names a colour, 'glass' for an opening with a pane, 'open' for
 *  one without, or nothing for the painted side. `cabin` { from, to, floor, wall, lining, carpet, back, front } hollows out the stations between. */
export function fuselage(pen, glass, form, { zs, ts, cell = () => null, cabin = null, caps = ['trim', 'trim'], name = 'shell', views = ['left', 'right'] }) {
  const K = ts.length - 1, N = zs.length - 1, wall = cabin?.wall ?? 0.035;
  const outer = zs.map(z => { const r = form.ring(z); return ts.map(t => [...r.at(t), z, t]); }), inner = zs.map(z => { const r = form.ring(z); return ts.map(t => { const p = r.at(t, wall); if (cabin) p[1] = Math.max(p[1], cabin.floor); return p; }); });
  const [c0, c1] = cabin ? [cabin.from, cabin.to].map(v => { const i = zs.findIndex(z => Math.abs(z - v) < 1e-6); if (i < 0) throw new Error(`no station at ${v}`); return i; }) : [-1, -1];
  const kind = (i, k) => i < 0 || i >= N || k < 0 || k >= K ? null : cell((zs[i] + zs[i + 1]) / 2, (ts[k] + ts[k + 1]) / 2), hole = (i, k) => ['glass', 'open'].includes(k >= K ? kind(i, K - 1) : k < 0 ? kind(i, 0) : kind(i, k));
  pen.body(name, () => both(s => {
    const m = s > 0 ? p => p : mirror, put = (p, a, b, c, d, w) => s > 0 ? p.patch(a, b, c, d, w) : p.patch(...[a, d, c, b].map(m), w);
    for (let i = 0; i < N; i++) for (let k = 0; k < K; k++) {
      const [a, b, c, d] = [outer[i][k], outer[i][k + 1], outer[i + 1][k + 1], outer[i + 1][k]], [p, q, r, o] = [inner[i][k], inner[i][k + 1], inner[i + 1][k + 1], inner[i + 1][k]], what = kind(i, k), in_ = i >= c0 && i < c1;
      if (hole(i, k)) {
        if (!in_) throw new Error(`an opening outside the cabin at ${zs[i]} ${ts[k]}`);
        if (what === 'glass') put(glass, a, b, c, d, 'pane');
        const frame = cabin.frame ?? 'trim'; if (!hole(i - 1, k)) put(pen, a, b, q, p, frame); if (!hole(i, k + 1)) put(pen, b, c, r, q, frame); if (!hole(i + 1, k)) put(pen, c, d, o, r, frame); if (!hole(i, k - 1)) put(pen, d, a, p, o, frame);
      } else { put(pen, a, b, c, d, what ?? views[s > 0 ? 0 : 1]); if (in_) put(pen, p, o, r, q, (p[1] + q[1]) / 2 < cabin.floor + 0.02 ? cabin.carpet ?? 'floor' : cabin.lining ?? 'inside'); }
    }
    for (const [r, end, what] of [[outer[0], 0, caps[0]], [outer[N], 1, caps[1]], ...(cabin ? [[inner[c0], 1, cabin.back ?? 'inside'], [inner[c1], 0, cabin.front ?? 'trim']] : [])]) {
      const mid = [0, (r[0][1] + r[K][1]) / 2, r[0][2]]; for (let k = 0; k < K; k++) { const f = [mid, r[k], r[k + 1]].map(at3).map(m); pen.face(end === (s > 0 ? 1 : 0) ? f : [f[0], f[2], f[1]], what); }
    }
  }));
}

// A wing's cut: [place along the chord, height as a share of the thickness], from the trailing edge over the top to the nose and back below.
const FOIL = { wing: [[1, 0.05], [0.66, 0.5], [0.34, 0.7], [0.09, 0.42], [0, 0.06], [0.1, -0.2], [0.5, -0.3], [1, -0.05]], tail: [[1, 0.06], [0.55, 0.42], [0.08, 0.34], [0.08, -0.34], [0.55, -0.42], [1, -0.06]] };
/** A wing, tail plane or fin through sections { at: nose of the section, chord, thick }, from one end to the other. `hinge` { from, to, cut } leaves room for
 *  a moving surface over that stretch and draws it into `pen` of the hinge. Returns { pivot, axis } of it, the axis towards the left or upwards. */
export function wing(pen, sections, { upright = false, kind = 'wing', top, under = top, tip = under, hinge = null, name = 'wing' }) {
  const s = p => p.at[upright ? 1 : 0], dir = upright ? [1, 0, 0] : [0, 1, 0], foil = FOIL[kind];
  const between = v => { const i = clamp(sections.findIndex((q, j) => j > 0 && (s(q) - v) * (s(sections[0]) - v) <= 1e-12) - 1, 0, sections.length - 2), [a, b] = [sections[i], sections[i + 1]], t = (v - s(a)) / (s(b) - s(a)); return { at: mix(a.at, b.at, t), chord: lerp(a.chord, b.chord, t), thick: lerp(a.thick, b.thick, t) }; };
  const level = (upper, f) => { const l = upper ? foil.slice(0, foil.length / 2 + (foil.length % 2)) : foil.slice(foil.length / 2 | 0); for (let i = 0; i + 1 < l.length; i++) { const [a, b] = [l[i], l[i + 1]]; if ((a[0] - f) * (b[0] - f) <= 0 && a[0] !== b[0]) return lerp(a[1], b[1], (f - a[0]) / (b[0] - a[0])); } return 0; };
  const point = (q, [f, h]) => add(q.at, add(mul(dir, h * q.thick), [0, 0, -f * q.chord])), ring = (q, cut) => foil.map(([f, h], i) => point(q, cut && f > cut - 0.02 ? [cut - (i > 0 && i < foil.length - 1 ? 0.03 : 0), level(i < foil.length / 2, cut) * 0.85] : [f, h]));
  let list = sections.map(q => [q, 0]), out = null;
  if (hinge) {
    const { from, to, cut } = hinge, [a, b] = [between(from), between(to)], sign = Math.sign(s(sections.at(-1)) - s(sections[0])), lo = sign > 0 ? [a, b] : [b, a], v = [s(lo[0]) * sign, s(lo[1]) * sign];
    if (v[0] > v[1]) { lo.reverse(); v.reverse(); }
    const before = list.filter(([q]) => s(q) * sign < v[0] - 1e-6), inside = list.filter(([q]) => s(q) * sign > v[0] + 1e-6 && s(q) * sign < v[1] - 1e-6).map(([q]) => [q, cut]), after = list.filter(([q]) => s(q) * sign > v[1] + 1e-6);
    list = [...before, ...(before.length ? [[lo[0], 0]] : []), [lo[0], cut], ...inside, [lo[1], cut], ...(after.length ? [[lo[1], 0]] : []), ...after];
    const nose = cut + 0.012, gap = q => [[1, 0.06], [nose + 0.03, level(true, nose + 0.03)], [nose, 0.02], [nose + 0.03, level(false, nose + 0.03)], [1, -0.06]].map(p => point(q, p));
    const shrink = (q, r, d) => between(s(q) + Math.sign(s(r) - s(q)) * d), qs = [shrink(lo[0], lo[1], 0.015), ...inside.map(([q]) => q), shrink(lo[1], lo[0], 0.015)];
    hinge.pen.rings(hinge.name ?? 'flap', qs.map(gap), (_, k) => k < 2 ? top : k === 4 ? tip : under, [tip, tip]);
    const [p, q] = [qs[0], qs.at(-1)].map(e => point(e, [cut, (level(true, cut) + level(false, cut)) / 2])), axis = unit(sub(q, p)); out = { pivot: mix(p, q, 0.5), axis: axis[upright ? 1 : 0] < 0 ? mul(axis, -1) : axis, ends: [p, q] };
  }
  pen.rings(name, list.map(([q, cut]) => ring(q, cut)), (_, k) => kind === 'wing' ? (k < 4 ? top : k === 7 ? tip : under) : k < 2 ? top : k === 2 || k === 5 ? tip : under, [tip, tip]);
  return out;
}

/** Points of a circle in the plane across `axis`. */
export const rim = (axis, t) => { const w = unit(axis), u = unit(cross(Math.abs(w[1]) > 0.9 ? [0, 0, 1] : [0, 1, 0], w)), v = cross(w, u); return [add(mul(u, Math.cos(t)), mul(v, Math.sin(t))), add(mul(u, -Math.sin(t)), mul(v, Math.cos(t))), w]; };
/** Blades about `hub`: rows [radius, chord, twist], `tip` is the colour of the last stretch. */
export function blades(pen, hub, axis, count, rows, { thick = 0.03, droop = 0, colour = 'blade', tip = 'tip', phase = 0 } = {}) {
  for (let b = 0; b < count; b++) {
    const [out, along, w] = rim(axis, (b + phase) / count * 2 * Math.PI);
    pen.rings('blade', rows.map(([r, chord, twist]) => { const c = add(hub, add(mul(out, r), mul(w, -droop * r * r))), d = add(mul(along, Math.cos(twist)), mul(w, Math.sin(twist))), h = add(mul(w, Math.cos(twist)), mul(along, -Math.sin(twist)));
      return [add(c, mul(d, chord * 0.4)), add(c, mul(h, thick / 2)), add(c, mul(d, -chord * 0.6)), add(c, mul(h, -thick / 2))]; }), i => i === rows.length - 2 ? tip : colour, [colour, tip]);
  }
}
/** What a turning rotor looks like: arcs that trail from every blade, both sides, with clear air between. Bands [inner, outer, sweep in radians, colour]. */
export function streaks(pen, hub, axis, count, bands, phase = 0, step = 0.24) {
  for (let b = 0; b < count; b++) for (const [r0, r1, sweep, colour] of bands) {
    const n = Math.max(2, Math.round(sweep / step)), t0 = (b + phase) / count * 2 * Math.PI, p = (r, i) => add(hub, mul(rim(axis, t0 - sweep * i / n)[0], r));
    for (let i = 0; i < n; i++) { const [k, l] = [i / n, (i + 1) / n], thin = q => lerp(r1, r0, q * 0.55); pen.sheet([p(r0, i), p(thin(k), i), p(thin(l), i + 1), p(r0, i + 1)], colour); }
  }
}
/** A wheel in its own part, its lowest corner on the ground. */
export function wheel(pen, at, r, half, sides = 10, hub = 'silver') {
  pen.lathe(at, [1, 0, 0], [[-half, r * 0.72], [-half * 0.7, r], [half * 0.7, r], [half, r * 0.72]], sides, 'tyre', sides % 4 ? 0.5 : 0);
  both(s => pen.lathe(add(at, [s * half * 0.98, 0, 0]), [s, 0, 0], [[0, r * 0.52], [half * 0.25, r * 0.4]], 5, hub));
}
/** A seat under a hip point, down to the floor or as far as the belly of `form` leaves room. */
export function seat(pen, hip, form, { half = 0.21, cloth = 'seat', back = 0.62, base }) {
  const top = hip[1] - 0.085; let foot = base; while (foot < top - 0.1 && [-0.14, 0.34].some(z => form.wide(hip[2] + z, foot, 0.03) < Math.abs(hip[0]) + half)) foot += 0.02; pen.block([hip[0], (top + foot) / 2, hip[2] + 0.1], [half, (top - foot) / 2, 0.24], cloth); pen.block(add(hip, [0, back / 2 - 0.06, -0.2]), [half, back / 2, 0.055], cloth, { pitch: -0.16, taper: [0.8, 0.8] });
}
export { SIZE, C, shade, sub, add, mul, cross, dot, unit, round };

/** Moves everything drawn since triangle `from`. */
export function shift(pen, from, v) { for (const t of pen.triangles.slice(from)) for (const p of t) for (let i = 0; i < 3; i++) p[i] = round(p[i] + v[i]); }
/** Lets everything drawn since triangle `from` down (or up) until its lowest corner lies at height `y`. */
export const settle = (pen, from, y = 0) => shift(pen, from, [0, y - Math.min(...pen.triangles.slice(from).flat().map(p => p[1])), 0]);
/** A rounded fairing: rows [z, half width, bottom, top] about x. */
export function pod(pen, x, rows, colour, { sides = 8, caps = [null, null] } = {}) {
  pen.rings('pod', rows.map(([z, w, y0, y1]) => Array.from({ length: sides }, (_, k) => { const t = (k + 0.5) / sides * 2 * Math.PI, q = v => Math.sign(v) * Math.abs(v) ** 0.8; return [x + w * q(Math.sin(t)), (y0 + y1) / 2 - (y1 - y0) / 2 * q(Math.cos(t)), z]; })), colour, caps);
}
/** The instrument board, its face towards the crew, with a hood above. Needs the view `board`. */
export function board(pen, at, half) {
  pen.block(at, half, 'trim', { yaw: Math.PI, front: 'board' }); pen.block(add(at, [0, half[1] + 0.015, -0.06]), [half[0] * 1.04, 0.02, half[2] + 0.06], 'trim');
}
export const boardView = at => ({ at, from: [0, 1], to: [1, 0], base: 'trim' });
export function dials(skin, count = 3) {
  const [, , w, h] = skin.views.board.at; for (let i = 0; i < count; i++) for (const y of [0.3, 0.72]) skin.rect('board', (i + 0.5) / count - 1.6 / w, y - 1.5 / h, (i + 0.5) / count + 1.4 / w, y + 1.5 / h, i % 3 === 1 && y > 0.5 ? 'sky' : i % 3 === 2 && y < 0.5 ? 'amber' : 'dial');
}
/** A point turned about an axis through a pivot, as the game turns a part (right hand rule). */
export function turned(p, pivot, axis, angle) { const v = sub(p, pivot), c = Math.cos(angle), s = Math.sin(angle); return add(pivot, add(add(mul(v, c), mul(cross(axis, v), s)), mul(axis, dot(axis, v) * (1 - c)))); }
export const craft = (out, skin, tint, parts, more) => ({ out: { ...out }, skin, tint, parts: parts.filter(p => p).map(([name, pen, pivot = [0, 0, 0], axis = [0, 1, 0]]) => ({ name, pen, pivot, axis })), ...more });
