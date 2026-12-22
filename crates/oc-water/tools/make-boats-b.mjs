#!/usr/bin/env node
// Makes three of our own boats from numbers: assets/boats/{harbour_rib,cormorant_trawler,tern_sloop}.json and .png.
//
//   node crates/oc-water/tools/make-boats-b.mjs [--preview <dir>] [--only <id>|game]
//
// The origin is the middle of the hull at the still waterline; y up, +z ahead, **+x is left**. The skin is 128 x 128 and its alpha is
// a code (255 plain, 128 body paint, 64 head lamp, 32 tail lamp). Every boat is checked before it is written; a failed check stops
// the script. All shapes, names and colours are our own.
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { SIZE, C, shade, sub, add, mul, cross, dot, unit, round, Mesh, encodePng } from './boatkit.mjs';

const OUT = resolve(dirname(fileURLToPath(import.meta.url)), '../../../assets/boats');
const lerp = (a, b, t) => a + (b - a) * t;
const mirror = p => [-p[0], p[1], p[2]];

// ---- skin ---------------------------------------------------------------------------------------------------------------

const P = { ...C, cream: [236, 226, 200, 255], canvas: [242, 236, 220, 255], wood: [168, 116, 66, 255], woodDark: [116, 74, 42, 255], deck: [128, 134, 132, 255],
  deckDark: [92, 98, 98, 255], antifoul: [138, 46, 38, 255], net: [38, 104, 88, 255], netDark: [24, 70, 62, 255], buff: [222, 158, 66, 255], seat: [44, 48, 56, 255],
  inside: [74, 62, 52, 255], light: [196, 202, 202, 255], steel: [188, 194, 198, 255] };
const SWATCH = ['trim', 'metal', 'white', 'red', 'blue', 'amber', 'yellow', 'orange', 'grey', 'black', 'glass', 'navy', 'head', 'tail', 'paint', 'cream',
  'canvas', 'wood', 'woodDark', 'deck', 'deckDark', 'antifoul', 'net', 'netDark', 'buff', 'seat', 'inside', 'light', 'steel', 'plate'];
const FONT = { A: '25755', B: '65656', C: '34443', E: '74647', H: '55755', M: '57755', N: '65555', O: '75557', R: '65655', T: '72222', U: '55557', 0: '75557', 1: '22222', 2: '71747', 4: '55711', 7: '71122', ' ': '00000' };

class Skin {
  constructor() {
    this.pixels = new Uint8Array(SIZE * SIZE * 4).fill(255);
    SWATCH.forEach((name, k) => { for (let y = 0; y < 8; y++) for (let x = 0; x < 8; x++) this.pixels.set(P[name], ((112 + (k >> 4) * 8 + y) * SIZE + (k % 16) * 8 + x) * 4); });
  }
  /** A picture of part of the boat: `rect` in pixels, `span` = [left, right, bottom, top] in metres, `of` picks both from a point. */
  region(rect, span, of, base = 'white') {
    const [x, y, w, h] = rect, [a0, a1, b0, b1] = span, skin = this;
    const r = {
      px: (a, b) => [x + (a - a0) / (a1 - a0) * w, y + (b1 - b) / (b1 - b0) * h],
      fill(points, colour) {
        const c = typeof colour === 'string' ? P[colour] : colour, p = points.map(q => r.px(...q));
        for (let j = y; j < y + h; j++) for (let i = x; i < x + w; i++) {
          let inside = false;
          for (let m = 0, n = p.length - 1; m < p.length; n = m++) if (p[m][1] > j + 0.5 !== p[n][1] > j + 0.5 && i + 0.5 < (p[n][0] - p[m][0]) * (j + 0.5 - p[m][1]) / (p[n][1] - p[m][1]) + p[m][0]) inside = !inside;
          if (inside) skin.pixels.set(c, (j * SIZE + i) * 4);
        }
        return r;
      },
      rect: (a, b, c, d, colour) => r.fill([[a, b], [c, b], [c, d], [a, d]], colour),
      disc: (a, b, radius, colour) => r.fill(Array.from({ length: 16 }, (_, i) => [a + Math.cos(i * Math.PI / 8) * radius, b + Math.sin(i * Math.PI / 8) * radius]), colour),
      /** Three by five pixel letters, always read from left to right in the picture, starting at a point in metres. */
      text(string, a, b, colour) {
        const [px, py] = r.px(a, b).map(Math.round);
        [...string].forEach((ch, n) => [...FONT[ch]].forEach((row, j) => { for (let i = 0; i < 3; i++) {
          const u = px + n * 4 + i, v = py + j;
          if (+row & (4 >> i) && u >= x && u < x + w && v >= y && v < y + h) skin.pixels.set(P[colour], (v * SIZE + u) * 4);
        } }));
        return r;
      },
      uv: p => { const [u, v] = r.px(...of(p)); return [Math.min(x + w - 0.5, Math.max(x + 0.5, u)) / SIZE, Math.min(y + h - 0.5, Math.max(y + 0.5, v)) / SIZE]; },
    };
    return r.rect(a0, b0, a1, b1, base);
  }
  /** Skin coordinates for a colour name, or for a function from a point to coordinates. */
  static uv(_, s) {
    if (typeof s === 'function') return s;
    const k = SWATCH.indexOf(s);
    if (k < 0) throw new Error(`no colour ${s}`);
    const at = [((k % 16) * 8 + 4) / SIZE, (116 + (k >> 4) * 8) / SIZE];
    return () => at;
  }
}

// ---- shapes -------------------------------------------------------------------------------------------------------------

/** Adds what a boat needs to the shared mesh: mirrored pairs, two-sided sheets and closed rings. */
class Shape extends Mesh {
  constructor() { super(Skin.uv); }
  /** A face on the left side and its mirror image on the right. */
  pair(a, b, c, d, left, right = left) { this.quad(a, b, c, d, left); this.quad(...[d, c, b, a].map(mirror), right); }
  /** A thin sheet, seen from both sides. */
  sheet(a, b, c, d, front, back = front) { this.quad(a, b, c, d, front); this.quad(a, d, c, b, back); }
  /** A flat round plate that looks along `way`. */
  disc(at, way, r, sides, colour) {
    const w = unit(way), u = unit(cross(Math.abs(w[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0], w)), v = cross(w, u), p = Array.from({ length: sides }, (_, i) => add(at, add(mul(u, Math.cos(i / sides * 2 * Math.PI) * r), mul(v, Math.sin(i / sides * 2 * Math.PI) * r))));
    for (let i = 1; i + 1 < sides; i++) this.face([p[0], p[i], p[i + 1]], colour);
  }
  /** A tyre or a life ring: a low drum and a smaller plate as its hole. */
  ring(at, way, r, hole, colour, inner) {
    const w = unit(way), u = unit(cross([0, 1, 0], w)), v = cross(w, u), round = (d, k) => Array.from({ length: 8 }, (_, i) => add(add(at, mul(w, d)), add(mul(u, Math.cos((i + 0.5) * Math.PI / 4) * k), mul(v, Math.sin((i + 0.5) * Math.PI / 4) * k))));
    this.rings([round(0, r), round(0.18 * r / 0.34, r * 0.92)], colour); this.disc(add(at, mul(w, 0.18 * r / 0.34 + 0.012)), w, hole, 6, inner);
  }
  /** A body through closed rings of points, turned outside by itself. `colour` is a name or (ring, point, corners) => name or skin function. */
  rings(list, colour, caps = [true, true]) {
    const body = new Shape(), n = list[0].length, pick = (i, j, q) => typeof colour === 'function' ? colour(i, j, q) : colour;
    for (let i = 0; i + 1 < list.length; i++) for (let j = 0; j < n; j++) {
      const q = [list[i][j], list[i][(j + 1) % n], list[i + 1][(j + 1) % n], list[i + 1][j]];
      body.quad(...q, pick(i, j, q));
    }
    if (caps[0]) for (let j = 1; j + 1 < n; j++) { const q = [list[0][0], list[0][j + 1], list[0][j]]; body.face(q, pick(-1, j, q)); }
    if (caps[1]) for (let j = 1; j + 1 < n; j++) { const q = [list.at(-1)[0], list.at(-1)[j], list.at(-1)[j + 1]]; body.face(q, pick(list.length, j, q)); }
    const middle = mul(list.flat().reduce(add), 1 / list.flat().length);
    const volume = body.triangles.reduce((s, t) => s + dot(sub(t[0].slice(0, 3), middle), cross(sub(t[1].slice(0, 3), middle), sub(t[2].slice(0, 3), middle))), 0);
    if (volume < 0) for (const t of body.triangles) { t.reverse(); for (const v of t) for (const k of [3, 4, 5]) v[k] = -v[k] || 0; }
    this.triangles.push(...body.triangles);
  }
  /** A side view [[z, y], ...] drawn out between two x. */
  slab(outline, x0, x1, colour) { this.rings([outline.map(([z, y]) => [x0, y, z]), outline.map(([z, y]) => [x1, y, z])], colour); }
  /** A wire or rail through points, one skin round its bends; three sides are enough for its size. */
  wire(points, r, colour, sides = 3) {
    const along = points.map((_, i) => unit(sub(points[Math.min(points.length - 1, i + 1)], points[Math.max(0, i - 1)])));
    const [ref] = [[0, 1, 0], [1, 0, 0], [0, 0, 1], unit([1, 1, 1]), unit([1, -1, 1])].map(a => [a, Math.max(...along.map(w => Math.abs(dot(a, w))))]).sort((a, b) => a[1] - b[1])[0];
    const rings = points.map((p, i) => { const w = along[i], u = unit(cross(ref, w)), v = cross(w, u); return Array.from({ length: sides }, (_, k) => { const t = k / sides * 2 * Math.PI; return add(p, add(mul(u, Math.cos(t) * r), mul(v, Math.sin(t) * r))); }); });
    for (let i = 0; i + 1 < rings.length; i++) for (let k = 0; k < sides; k++) { const n = (k + 1) % sides; this.quad(rings[i][k], rings[i][n], rings[i + 1][n], rings[i + 1][k], colour); }
  }
  add(other) { this.triangles.push(...other.triangles); return this; }
}

/** A smooth curve through [[t, value], ...] that never overshoots its points. */
function curve(points) {
  const n = points.length, d = points.slice(1).map((p, i) => (p[1] - points[i][1]) / (p[0] - points[i][0]));
  const m = points.map((_, i) => i === 0 ? d[0] : i === n - 1 ? d[n - 2] : d[i - 1] * d[i] <= 0 ? 0 : 2 * d[i - 1] * d[i] / (d[i - 1] + d[i]));
  return t => {
    if (t <= points[0][0]) return points[0][1];
    if (t >= points[n - 1][0]) return points[n - 1][1];
    const i = points.findIndex(p => p[0] > t) - 1, h = points[i + 1][0] - points[i][0], s = (t - points[i][0]) / h;
    return (2 * s ** 3 - 3 * s ** 2 + 1) * points[i][1] + (s ** 3 - 2 * s ** 2 + s) * h * m[i] + (3 * s ** 2 - 2 * s ** 3) * points[i + 1][1] + (s ** 3 - s ** 2) * h * m[i + 1];
  };
}

/** A hull from lines that run from the stern (t = 0) to the stem (t = 1), lowest first: { z: [stern, stem], x: half width, y }. */
class Hull {
  constructor(lines, stations) {
    this.lines = lines.map(l => ({ z: l.z, x: curve(l.x), y: curve(l.y) }));
    this.stations = stations;
    this.shell = new Shape();
  }
  at(k, t) { const l = this.lines[k]; return [l.x(t), l.y(t), lerp(...l.z, t)]; }
  /** The outside at a height: a point between two lines. */
  side(t, y) {
    for (let k = this.lines.length - 1; k > 0; k--) {
      const [a, b] = [this.at(k - 1, t), this.at(k, t)];
      if (y >= a[1] || k === 1) { const s = Math.min(1, (y - a[1]) / (b[1] - a[1])); return [lerp(a[0], b[0], s), y, lerp(a[2], b[2], s)]; }
    }
  }
  /** `colours[k]` paints the strip above line k: a name or [left, right]. */
  build(colours, transom) {
    const s = this.shell, n = this.lines.length;
    for (let i = 0; i + 1 < this.stations.length; i++) for (let k = 0; k + 1 < n; k++) {
      const [t, u] = [this.stations[i], this.stations[i + 1]], c = [colours[k]].flat();
      s.pair(this.at(k, t), this.at(k + 1, t), this.at(k + 1, u), this.at(k, u), c[0], c[1] ?? c[0]);
    }
    for (let k = 0; k + 1 < n; k++) { const [a, b] = [this.at(k, 0), this.at(k + 1, 0)]; s.quad(a, mirror(a), mirror(b), b, a[1] < 0 && b[1] < 0.1 ? 'antifoul' : transom); }
    return s;
  }
}

/** A wall by four corners (bottom a to b, top c above b, d above a) with a row of openings between heights v0 and v1. */
function wall(mesh, glass, [a, b, c, d], v0, v1, holes, front, back) {
  const at = (u, v) => add(mul(add(mul(a, 1 - u), mul(b, u)), 1 - v), mul(add(mul(d, 1 - u), mul(c, u)), v));
  const put = (u0, w0, u1, w1) => mesh.sheet(at(u0, w0), at(u1, w0), at(u1, w1), at(u0, w1), front, back);
  if (v0 > 0) put(0, 0, 1, v0);
  if (v1 < 1) put(0, v1, 1, 1);
  let u = 0;
  for (const [l, r] of holes) { put(u, v0, l, v1); u = r; glass?.sheet(at(l, v0), at(r, v0), at(r, v1), at(l, v1), 'glass'); }
  put(u, v0, 1, v1);
}

const part = (name, mesh, pivot = [0, 0, 0], axis = [0, 1, 0]) => ({ name, pivot, axis: unit(axis).map(round), mesh });
const box = (x0, y0, z0, x1, y1, z1) => ({ at: [(x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2].map(round), half: [(x1 - x0) / 2, (y1 - y0) / 2, (z1 - z0) / 2].map(round) });
const both = f => { f(1); f(-1); };

// ---- the rigid inflatable -----------------------------------------------------------------------------------------------

function harbourRib() {
  const skin = new Skin(), hull = new Shape(), glass = new Shape(), motor = new Shape();
  const FLOOR = 0.14, BENCH = 0.56, SADDLE = 0.8, SIDES = 10;
  // The tube: left half from the stern cone to the bow, then mirrored.
  const X = curve([[-3.2, 0.96], [-2.7, 1.0], [0, 1.0], [0.9, 0.95], [1.7, 0.76], [2.35, 0.47], [2.75, 0.18]]), Y = curve([[-3.2, 0.33], [-2, 0.32], [0, 0.34], [1.2, 0.42], [2.2, 0.58], [2.9, 0.76]]);
  const half = [[-3.2, 0.05], [-3.08, 0.17], [-2.78, 0.25], [-1.6, 0.25], [-0.4, 0.25], [0.7, 0.25], [1.3, 0.245], [1.8, 0.24], [2.25, 0.235], [2.58, 0.23], [2.8, 0.23]].map(([z, r]) => ({ p: [X(z), Y(z), z], r }));
  const path = [...half, { p: [0, 0.77, 2.94], r: 0.225 }, ...half.map(q => ({ p: mirror(q.p), r: q.r })).reverse()], middle = half.length;
  const run = [0]; for (let i = 1; i < path.length; i++) run.push(run[i - 1] + Math.hypot(...sub(path[i].p, path[i - 1].p)));
  const long = run[middle];
  const rings = path.map(({ p, r }, i) => {
    const t = unit(sub(path[Math.min(path.length - 1, i + 1)].p, path[Math.max(0, i - 1)].p)), out = unit(cross([0, 1, 0], t)), up = cross(t, out);
    return Array.from({ length: SIDES }, (_, j) => { const a = (j - 0.5) / SIDES * 2 * Math.PI; return add(p, add(mul(out, Math.cos(a) * r), mul(up, Math.sin(a) * r))); });
  });
  // Skin of a tube: along its length, and round it facet by facet. Facet 0 looks straight outboard, 2 nearly up; facet 1, which carries
  // the name, gets three times the room so that the letters lie flat on it.
  const facet = f => f > 6 ? f - SIDES : f, roomy = f => f <= 1 ? f : f < 2 ? 1 + (f - 1) * 3 : f + 2;
  const tubeSkin = (row, left) => {
    const r = skin.region([0, row, 128, 28], left ? [long, 0, -3, 9] : [0, long, -3, 9], p => [p[0], roomy(p[1])], 'paint');
    r.rect(0, -1, long, 0, 'black').rect(0, -3, long, -1, shade(C.paint, 0.75));                         // rubbing strake and the shaded belly
    for (const a of [1.45, 3.0, 4.75, 5.6]) r.rect(a - 0.05, -3, a + 0.05, 9, shade(C.paint, 0.72));     // glued seams
    for (const a of [2.0, 3.55, 5.0]) r.rect(a, 5, a + 0.42, 6, 'black');                                // grab handles
    r.rect(0, -3, 0.42, 9, 'black').rect(long - 0.34, -3, long, 9, 'black').rect(long - 0.52, 0, long - 0.42, 7, 'white').rect(0.5, 0, 0.78, 5.2, 'white').rect(0.9, 0, 1.04, 5.2, 'white');
    return r.text('HARBOUR', left ? 4.6 : 3.14, 3.57, 'white');
  };
  const tubes = [tubeSkin(0, true), tubeSkin(28, false)];
  hull.rings(rings, (i, j, q) => {
    if (i < 0 || i >= path.length) return 'black';
    const left = i < middle, s = k => left ? run[k] : run.at(-1) - run[k], f = facet(j), to = new Map([[q[0], [s(i), f]], [q[1], [s(i), f + 1]], [q[2], [s(i + 1), f + 1]], [q[3], [s(i + 1), f]]]);
    return p => tubes[left ? 0 : 1].uv(to.get(p));
  });
  // The rigid bottom: a deep V with a chine, up to the tubes.
  const v = new Hull([
    { z: [-2.62, 2.5], x: [[0, 0], [1, 0]], y: [[0, -0.36], [0.55, -0.35], [0.78, -0.25], [0.92, 0.02], [1, 0.34]] },
    { z: [-2.62, 2.6], x: [[0, 0.82], [0.5, 0.86], [0.72, 0.68], [0.88, 0.38], [1, 0]], y: [[0, -0.06], [0.55, -0.03], [0.8, 0.12], [1, 0.46]] },
    { z: [-2.62, 2.72], x: [[0, 0.9], [0.5, 0.95], [0.72, 0.8], [0.88, 0.5], [1, 0]], y: [[0, 0.2], [0.55, 0.22], [0.8, 0.36], [1, 0.58]] },
  ], [0, 0.3, 0.55, 0.7, 0.82, 0.92, 1]);
  hull.add(v.build(['light', 'white'], 'white'));
  // Inside: a non-slip floor well above the water, the bow locker and the transom.
  const floor = skin.region([0, 56, 76, 36], [-2.6, 1.75, -1, 1], p => [p[2], p[0]], 'deck');
  for (let i = 0; i < 9; i++) for (let k = 0; k < 4; k++) floor.rect(-2.4 + i * 0.46 + (k % 2) * 0.2, -0.72 + k * 0.4, -2.2 + i * 0.46 + (k % 2) * 0.2, -0.6 + k * 0.4, 'deckDark');
  floor.rect(-2.6, -1, 1.75, -0.74, 'deckDark').rect(-2.6, 0.74, 1.75, 1, 'deckDark');
  const F = v.stations.slice(0, 5).map(t => add(v.side(t, FLOOR), [-0.012, 0, 0]));
  for (let i = 0; i + 1 < F.length; i++) hull.quad(mirror(F[i]), mirror(F[i + 1]), F[i + 1], F[i], floor.uv);
  // The inside of the hull between the floor and the tubes, which would otherwise let the water show through.
  for (let i = 0; i < 4; i++) { const [a, b] = [v.stations[i], v.stations[i + 1]].map(t => add(v.at(2, t), [-0.012, 0.02, 0])); hull.pair(F[i], F[i + 1], b, a, 'light'); }
  const locker = [1.62, 2.2, 2.86].map((z, i) => [i < 2 ? X(z) : 0, Y(z) + (i < 2 ? 0 : 0.02), z]), [B0, B1] = locker;
  hull.pair([0, B0[1], B0[2]], [0, B1[1], B1[2]], B1, B0, 'light'); hull.pair([0, B1[1], B1[2]], locker[2], locker[2], B1, 'light');
  hull.quad([0.46, FLOOR, 1.6], [-0.46, FLOOR, 1.6], mirror(B0), B0, 'white');
  hull.slab([[1.72, Y(1.72)], [2.12, Y(2.12)], [2.12, Y(2.12) + 0.05], [1.72, Y(1.72) + 0.05]], -0.24, 0.24, 'seat');
  hull.box([-0.86, FLOOR, -2.62], [0.86, 0.6, -2.54], 'white', ['-y']);
  hull.quad([0.86, 0.06, -2.625], [-0.86, 0.06, -2.625], [-0.86, FLOOR + 0.02, -2.625], [0.86, FLOOR + 0.02, -2.625], 'white');
  // The console with its wheel, and a screen of dark glass in a steel frame.
  const face = skin.region([76, 56, 24, 20], [-0.36, 0.36, 0.1, 1.1], p => [p[0], p[1]], 'white');
  face.rect(-0.36, 0.1, 0.36, 0.26, 'black').rect(-0.26, 0.42, 0.26, 0.74, 'seat').rect(-0.36, 0.86, 0.36, 0.94, 'paint');
  hull.slab([[0.1, FLOOR], [0.82, FLOOR], [0.74, 0.92], [0.5, 1.08], [0.16, 0.98]], -0.36, 0.36, (i, j, q) => i === 0 && j === 1 ? face.uv : i === 0 && j === 3 ? 'black' : i === 0 && j === 4 ? 'light' : 'white');
  hull.box([-0.3, FLOOR, 0.8], [0.3, 0.5, 1.12], 'seat', ['-y', '-z']);
  glass.sheet([0.34, 1.0, 0.68], [0.28, 1.46, 0.46], [-0.28, 1.46, 0.46], [-0.34, 1.0, 0.68], 'glass');
  both(s => glass.sheet([s * 0.34, 1.0, 0.68], [s * 0.36, 1.0, 0.36], [s * 0.31, 1.3, 0.3], [s * 0.28, 1.46, 0.46], 'glass'));
  hull.wire([[0.36, 1.0, 0.36], [0.31, 1.32, 0.29], [0.285, 1.48, 0.46], [-0.285, 1.48, 0.46], [-0.31, 1.32, 0.29], [-0.36, 1.0, 0.36]], 0.018, 'steel', 4);
  const hub = [0, 1.06, 0.12], tilt = unit([0, 0.6, -0.8]), rim = Array.from({ length: 9 }, (_, i) => { const a = i / 8 * 2 * Math.PI; return add(hub, add([Math.cos(a) * 0.17, 0, 0], mul(cross(tilt, [1, 0, 0]), Math.sin(a) * 0.17))); });
  hull.wire(rim, 0.018, 'black'); hull.wire([rim[0], rim[4]], 0.014, 'steel'); hull.wire([hub, [0, 1.0, 0.24]], 0.03, 'black', 4);
  // Two saddles in line and a bench across the stern.
  for (const z of [-0.45, -1.3]) {
    hull.slab([[z - 0.28, FLOOR], [z + 0.3, FLOOR], [z + 0.24, 0.66], [z - 0.24, 0.66]], -0.15, 0.15, 'white');
    hull.rings([[-0.17, 0.64], [-0.2, 0.7], [-0.12, SADDLE], [0.12, SADDLE], [0.2, 0.7], [0.17, 0.64]].map(([x, y]) => [x, y]).reduce((r, [x, y]) => [[...r[0], [x, y, z - 0.3]], [...r[1], [x * 0.85, y - 0.02, z + 0.32]]], [[], []]), 'seat');
    hull.slab([[z - 0.36, 0.7], [z - 0.24, 0.7], [z - 0.3, 1.16], [z - 0.38, 1.16]], -0.17, 0.17, 'seat');
  }
  hull.box([-0.76, FLOOR, -2.3], [0.76, 0.46, -1.86], 'white', ['-y']); hull.box([-0.78, 0.46, -2.32], [0.78, BENCH, -1.84], 'seat');
  hull.slab([[-2.44, 0.6], [-2.34, 0.6], [-2.4, 0.98], [-2.48, 0.98]], -0.74, 0.74, 'paint');
  // The arch over the stern with its lamps and aerial, and the lifeline eyes on the tubes.
  hull.wire([[0.86, 0.52, -2.5], [0.74, 1.62, -2.72], [0.6, 1.8, -2.75], [-0.6, 1.8, -2.75], [-0.74, 1.62, -2.72], [-0.86, 0.52, -2.5]], 0.035, 'steel', 5);
  hull.wire([[0.86, 0.52, -2.05], [0.8, 1.08, -2.62]], 0.026, 'steel', 4); hull.wire([[-0.86, 0.52, -2.05], [-0.8, 1.08, -2.62]], 0.026, 'steel', 4);
  hull.box([-0.09, 1.82, -2.84], [0.09, 1.9, -2.66], 'black'); hull.box([-0.06, 1.9, -2.81], [0.06, 2.02, -2.69], 'head', ['-y']);
  hull.wire([[0.5, 1.8, -2.75], [0.52, 2.75, -2.95]], 0.012, 'white'); both(s => hull.box([s * 0.4 - 0.07, 1.62, -2.72], [s * 0.4 + 0.07, 1.75, -2.6], 'head'));
  // The outboard: a sharp cowl on a leg, with its propeller. All of it turns about the steering pin.
  const cowl = skin.region([100, 56, 28, 24], [-3.62, -2.66, 0.56, 1.34], p => [p[2], p[1]], 'black');
  cowl.fill([[-3.7, 0.86], [-2.6, 0.98], [-2.6, 1.06], [-3.7, 0.98]], 'white').fill([[-3.7, 1.02], [-2.6, 1.1], [-2.6, 1.14], [-3.7, 1.08]], 'paint').rect(-3.7, 0.5, -2.6, 0.64, 'grey');
  const deckOf = (y, z0, z1, w) => [[w * 0.6, z1], [w, lerp(z1, z0, 0.25)], [w, lerp(z1, z0, 0.7)], [w * 0.55, z0], [-w * 0.55, z0], [-w, lerp(z1, z0, 0.7)], [-w, lerp(z1, z0, 0.25)], [-w * 0.6, z1]].map(([x, z]) => [x, y + (z1 - z) * 0.07, z]);
  motor.rings([deckOf(0.56, -3.3, -2.8, 0.13), deckOf(0.66, -3.5, -2.72, 0.21), deckOf(0.96, -3.56, -2.72, 0.23), deckOf(1.16, -3.5, -2.78, 0.2), deckOf(1.24, -3.36, -2.88, 0.12)], (i) => i >= 0 && i < 4 ? cowl.uv : 'black');
  motor.box([-0.13, 0.42, -2.82], [0.13, 0.74, -2.63], 'grey');
  motor.slab([[-3.24, 0.62], [-2.84, 0.62], [-2.84, -0.2], [-3.16, -0.2]], -0.075, 0.075, 'black');
  motor.box([-0.14, -0.23, -3.42], [0.14, -0.19, -2.82], 'black'); motor.slab([[-3.12, -0.2], [-2.88, -0.2], [-2.9, -0.5], [-3.1, -0.5]], -0.045, 0.045, 'black');
  motor.tube([0, -0.5, -3.26], [0, -0.5, -2.9], 0.085, 0.075, 6, 'black'); motor.tube([0, -0.5, -2.9], [0, -0.5, -2.76], 0.075, 0.01, 6, 'black', false);
  motor.slab([[-3.12, -0.54], [-2.92, -0.54], [-3.08, -0.74], [-3.16, -0.74]], -0.02, 0.02, 'black');
  propeller(motor, [0, -0.5, -3.32], 0.19, 3, 'steel');
  return {
    id: 'harbour_rib', name: 'Harbour RIB', skin, shell: v.shell, tint: [0.92, 0.36, 0.14],
    facts: { mass: 920, drive: 'outboard', topSpeed: 21, reverse: 3, accelTime: 3.4, turnRate: 1.1, planeSpeed: 7, thrust: [0, -0.5, -3.32],
      deck: [[-0.72, -2.5], [-0.72, 0.4], [-0.62, 1.55], [0.62, 1.55], [0.72, 0.4], [0.72, -2.5]].map(([x, z]) => [x, z]), deckY: FLOOR,
      seats: [{ at: [0, SADDLE + 0.1, -0.42], yaw: 0, pose: 'astride' }, { at: [0, SADDLE + 0.1, -1.27], yaw: 0, pose: 'astride' }, { at: [0.42, BENCH + 0.1, -2.08], yaw: 0, pose: 'sit' }, { at: [-0.42, BENCH + 0.1, -2.08], yaw: 0, pose: 'sit' }],
      board: [[1.0, 0.59, -0.9], [-1.0, 0.59, -0.9], [1.0, 0.59, 0.6], [-1.0, 0.59, 0.6], [0, 0.98, 2.86]] },
    floats: [[0, -2.1], [0, 0.8], [0, 1.5], [0.42, -1.5], [0.42, 0.95], [0.22, 1.4], [0.72, -0.4], [0.72, 0.5]],
    solids: [box(-0.88, -0.3, -2.6, 0.88, FLOOR, 1.1), box(-0.55, -0.1, 1.1, 0.55, FLOOR, 1.66), box(0.76, 0.1, -3.05, 1.24, 0.57, 0.9), box(-1.24, 0.1, -3.05, -0.76, 0.57, 0.9), box(0.56, 0.18, 0.9, 1.08, 0.64, 1.66), box(-1.08, 0.18, 0.9, -0.56, 0.64, 1.66),
      box(-0.7, 0.18, 1.66, 0.7, 0.56, 2.35), box(-0.36, FLOOR, 0.12, 0.36, 1.05, 0.8), box(-0.17, FLOOR, -0.7, 0.17, 0.78, -0.18), box(-0.17, FLOOR, -1.55, 0.17, 0.78, -1.03), box(-0.76, FLOOR, -2.62, 0.76, 0.54, -1.86), box(-0.2, 0.56, -3.5, 0.2, 1.2, -2.7)],
    parts: [part('hull', hull), part('glass', glass), part('outboard', motor, [0, 0.6, -2.72])],
    span: 'rim',
  };
}

/** Bent blades about an axle along z. Thin, so both sides are drawn. */
function propeller(mesh, at, r, blades, colour) {
  mesh.tube(add(at, [0, 0, -0.06]), add(at, [0, 0, 0.06]), r * 0.16, r * 0.24, 5, colour);
  for (let i = 0; i < blades; i++) {
    const a = i / blades * 2 * Math.PI, p = (angle, radius, z) => add(at, [Math.cos(a + angle) * radius, Math.sin(a + angle) * radius, z]);
    mesh.sheet(p(-0.25, r * 0.2, 0.03), p(-0.42, r * 0.8, 0.05), p(0.1, r, 0), p(0.45, r * 0.7, -0.05), colour);
  }
}

// ---- the trawler --------------------------------------------------------------------------------------------------------

function cormorantTrawler() {
  const skin = new Skin(), boat = new Shape(), glass = new Shape(), radar = new Shape(), screw = new Shape(), rudder = new Shape();
  const DECK = 0.5, FORE = 1.5, STEP = 0.85, BREAK = 2.95;
  const hull = new Hull([
    { z: [-4.7, 4.1], x: [[0, 0], [1, 0]], y: [[0, -0.5], [0.14, -0.86], [0.4, -1.12], [0.8, -1.08], [1, -0.72]] },
    { z: [-5.2, 4.5], x: [[0, 1.05], [0.2, 1.34], [0.5, 1.42], [0.7, 1.05], [0.86, 0.5], [1, 0]], y: [[0, -0.2], [0.3, -0.62], [0.6, -0.66], [0.85, -0.55], [1, -0.4]] },
    { z: [-5.45, 4.85], x: [[0, 1.5], [0.15, 1.72], [0.5, 1.8], [0.7, 1.45], [0.86, 0.75], [1, 0]], y: [[0, 0.08], [1, 0.08]] },
    { z: [-5.6, 5.28], x: [[0, 1.62], [0.15, 1.86], [0.5, 1.95], [0.7, 1.72], [0.86, 1.05], [0.95, 0.46], [1, 0]], y: [[0, 0.78], [0.4, 0.74], [0.7, 0.98], [1, 1.52]] },
    { z: [-5.7, 5.7], x: [[0, 1.56], [0.15, 1.82], [0.5, 1.95], [0.7, 1.84], [0.86, 1.3], [0.95, 0.66], [1, 0]], y: [[0, 1.24], [0.35, 1.12], [0.55, 1.26], [0.75, 1.72], [1, 2.5]] },
  ], []);
  // One station lies exactly where the working deck ends and the raised foredeck begins.
  let lo = 0.5, hi = 0.95; for (let i = 0; i < 40; i++) { const m = (lo + hi) / 2; if (hull.side(m, FORE)[2] < BREAK) lo = m; else hi = m; }
  hull.stations = [0, 0.05, 0.16, 0.32, 0.48, 0.62, lo, 0.84, 0.91, 0.96, 1];
  const sheer = z => hull.lines[4].y((z + 5.7) / 11.4);
  const sides = [1, -1].map((s, n) => {
    const r = skin.region([0, n * 30, 128, 30], s > 0 ? [5.75, -5.75, -0.1, 2.55] : [-5.75, 5.75, -0.1, 2.55], p => [p[2], p[1]], 'paint');
    r.rect(-6, -1, 6, 0.14, 'antifoul').rect(-6, 0.14, 6, 0.24, 'white');
    for (const z of [-4.75, -2.95, -1.2, 0.8]) r.rect(z - 0.14, 0.6, z + 0.14, 0.7, 'black').rect(z - 0.05, 0.28, z + 0.05, 0.6, shade(C.paint, 0.7)); // scuppers and their stains
    return r.text('OC 214', s > 0 ? 4.05 : 2.0, 0.93, 'white').rect(4.5, 1.05, 4.68, 1.25, 'black').uv;
  });
  const stern = skin.region([76, 92, 40, 20], [1.75, -1.75, 0, 1.3], p => [p[0], p[1]], 'paint');
  stern.rect(-2, 0, 2, 0.14, 'antifoul').rect(-2, 0.14, 2, 0.24, 'white').rect(-2, 0.8, 2, 1.4, 'white').text('CORMORANT', 1.53, 0.62, 'white');
  hull.build(['antifoul', 'antifoul', sides, 'white'], stern.uv);
  boat.add(hull.shell);
  // The inside of the bulwark, the cap rail and both decks.
  const planks = skin.region([0, 60, 128, 32], [-5.7, 5.7, -1.95, 1.95], p => [p[2], p[0]], 'deck');
  for (let x = -1.9; x < 2; x += 0.49) planks.rect(-5.7, x, 5.7, x + 0.12, 'deckDark');
  planks.rect(-2.35, -0.8, -0.75, 0.8, 'light').rect(-2.2, -0.65, -0.9, 0.65, 'deckDark').rect(-1.62, -0.65, -1.5, 0.65, 'light').rect(3.5, -0.4, 4.1, 0.4, 'light').rect(3.6, -0.3, 4.0, 0.3, 'deckDark').rect(-5.6, -1.2, -4.6, 1.2, 'woodDark');
  const inner = (t, y) => { const p = hull.side(t, y), room = Math.min(1, (1 - t) / 0.06); return [Math.max(0, p[0] - 0.1), y, p[2] + (t === 0 ? 0.1 : 0) - (1 - room) * 0.12]; };
  const top = t => { const [, y] = hull.at(4, t); return inner(t, y); };
  const S = hull.stations, step = S.indexOf(lo);
  for (let i = 0; i + 1 < S.length; i++) {
    const y = i < step ? DECK : FORE, [a, b] = [S[i], S[i + 1]], [d, e] = [inner(a, y), inner(b, y)];
    boat.pair(d, e, top(b), top(a), 'light'); boat.pair(top(a), top(b), hull.at(4, b), hull.at(4, a), 'wood'); boat.quad(mirror(d), mirror(e), e, d, planks.uv);
    // The rubbing strake, a black half-round.
    const g = t => { const p = hull.at(3, t), k = Math.min(1, (1 - t) / 0.05); const lie = y => { const q = hull.side(t, y); return [Math.max(0, q[0] - 0.012), y, q[2]]; }; return [lie(p[1] + 0.1), add(p, [0.09 * k, 0, k < 1 ? 0.1 : 0]), lie(p[1] - 0.1)]; }, [q, r] = [g(a), g(b)];
    boat.pair(q[1], q[0], r[0], r[1], 'black'); boat.pair(q[2], q[1], r[1], r[2], 'black'); if (i === 0) for (const m of [p => p, mirror]) boat.sheet(...[q[0], q[1], q[2], q[2]].map(m), 'black');
  }
  { const [a, b, c] = [hull.at(3, 0), inner(0, DECK), top(0)]; boat.quad(mirror(b), b, c, mirror(c), 'light'); boat.quad(mirror(c), c, hull.at(4, 0), mirror(hull.at(4, 0)), 'wood');
    boat.quad([a[0], a[1] - 0.1, a[2]], [-a[0], a[1] - 0.1, a[2]], [-a[0], a[1], a[2] - 0.09], [a[0], a[1], a[2] - 0.09], 'black'); boat.quad([a[0], a[1], a[2] - 0.09], [-a[0], a[1], a[2] - 0.09], [-a[0], a[1] + 0.1, a[2]], [a[0], a[1] + 0.1, a[2]], 'black'); }
  { const [d, e] = [inner(lo, DECK), inner(lo, FORE)]; boat.quad(d, mirror(d), mirror(e), e, 'white'); boat.sheet(d, e, top(lo), top(lo), 'light'); boat.sheet(...[d, e, top(lo), top(lo)].map(mirror), 'light'); }
  // The wheelhouse: walls with real openings, forward-leaning front windows, a door in the back.
  const W = 1.14, Z0 = 0.4, Z1 = 2.72, SILL = 1.92, ROOF = 2.94, LEAN = 0.3, wall0 = y => (y - DECK) / (ROOF - DECK);
  const house = [1, -1].map((s, n) => {
    const r = skin.region([n * 28, 92, 28, 20], s > 0 ? [3.05, 0.4, 0.5, 2.94] : [0.4, 3.05, 0.5, 2.94], p => [p[2], p[1]], 'white');
    r.rect(0, 0.5, 4, 0.72, 'grey').rect(0, 1.62, 4, 1.78, 'paint');
    return r.rect(1.75, 0.72, 2.45, 1.6, 'light').rect(2.3, 1.1, 2.38, 1.2, 'black').uv;
  });
  wall(boat, glass, [[-W, DECK, Z1], [W, DECK, Z1], [W - 0.02, ROOF, Z1 + LEAN], [-W + 0.02, ROOF, Z1 + LEAN]], wall0(SILL), wall0(2.72), [[0.05, 0.32], [0.365, 0.635], [0.68, 0.95]], 'white', 'inside');
  both(s => {
    const c = [[s * W, DECK, Z1], [s * W, DECK, Z0], [s * (W - 0.02), ROOF, Z0], [s * (W - 0.02), ROOF, Z1 + LEAN]];
    const f = [c[1], c[0], c[3], c[2]];
    wall(boat, glass, s > 0 ? c : f, wall0(SILL), wall0(2.72), s > 0 ? [[0.06, 0.46], [0.53, 0.9]] : [[0.1, 0.47], [0.54, 0.94]], house[s > 0 ? 0 : 1], 'inside');
  });
  wall(boat, null, [[W, DECK, Z0], [-W, DECK, Z0], [-W + 0.02, ROOF, Z0], [W - 0.02, ROOF, Z0]], 0, wall0(2.7), [[0.32, 0.68]], 'white', 'inside');
  boat.quad([-W + 0.03, STEP, Z0 + 0.01], [-W + 0.03, STEP, Z1], [W - 0.03, STEP, Z1], [W - 0.03, STEP, Z0 + 0.01], 'woodDark'); boat.quad([0.42, DECK, Z0 + 0.01], [-0.42, DECK, Z0 + 0.01], [-0.42, STEP, Z0 + 0.01], [0.42, STEP, Z0 + 0.01], 'grey');
  boat.slab([[Z0 - 0.16, ROOF - 0.02], [Z1 + LEAN + 0.24, ROOF - 0.02], [Z1 + LEAN + 0.2, ROOF + 0.13], [Z0 - 0.12, ROOF + 0.13]], -W - 0.12, W + 0.12, (i, j) => j === 2 && i === 0 ? 'light' : 'buff');
  boat.slab([[2.42, STEP], [Z1, STEP], [Z1, 1.8], [2.5, 1.72]], -0.8, 0.8, 'wood');
  { const c = [0, 1.78, 2.38], rim = Array.from({ length: 9 }, (_, i) => add(c, [Math.cos(i * Math.PI / 4) * 0.27, Math.sin(i * Math.PI / 4) * 0.27, 0])); boat.wire(rim, 0.022, 'woodDark'); boat.wire([rim[0], rim[4]], 0.016, 'woodDark'); boat.wire([rim[2], rim[6]], 0.016, 'woodDark'); }
  // On the roof: funnel, raft canister, searchlight, radar on its post.
  const R = ROOF + 0.13;
  boat.tube([-0.78, R, 0.72], [-0.78, R + 0.72, 0.62], 0.15, 0.13, 6, 'paint', false); boat.tube([-0.78, R + 0.7, 0.62], [-0.78, R + 0.92, 0.59], 0.14, 0.13, 6, 'black');
  boat.tube([0.42, R + 0.2, 0.95], [1.1, R + 0.2, 0.95], 0.2, 0.2, 7, 'white'); boat.tube([0, R + 0.18, 2.72], [0, R + 0.18, 2.96], 0.12, 0.14, 6, 'head'); boat.box([-0.05, R, 2.78], [0.05, R + 0.1, 2.88], 'black', ['-y']);
  boat.tube([0, R, 1.9], [0, R + 0.42, 1.9], 0.09, 0.07, 5, 'white', false); boat.box([-0.16, R + 0.42, 1.74], [0.16, R + 0.6, 2.06], 'white');
  radar.box([-0.72, R + 0.63, 1.83], [0.72, R + 0.79, 1.97], 'white'); radar.quad([-0.7, R + 0.66, 1.975], [0.7, R + 0.66, 1.975], [0.7, R + 0.76, 1.975], [-0.7, R + 0.76, 1.975], 'red'); radar.tube([0, R + 0.58, 1.9], [0, R + 0.64, 1.9], 0.05, 0.05, 5, 'grey', false);
  // The mast behind the wheelhouse, its derrick over the working deck, and the wires.
  const head = [0, 6.5, 0.1];
  boat.tube([0, DECK, 0.12], head, 0.1, 0.06, 6, 'buff'); boat.tube([-0.8, 5.1, 0.1], [0.8, 5.1, 0.1], 0.035, 0.035, 4, 'buff'); boat.tube([0, 2.35, 0.02], [0, 4.5, -3.3], 0.065, 0.05, 5, 'buff');
  boat.box([-0.09, 5.66, 0.14], [0.09, 5.86, 0.32], 'head'); boat.box([0.72, 5.13, 0.03], [0.86, 5.3, 0.17], 'red'); boat.box([-0.86, 5.13, 0.03], [-0.72, 5.3, 0.17], 'net');
  boat.wire([[0, 6.3, 0.1], [0, 4.5, -3.25]], 0.027, 'trim'); boat.wire([[0, 6.35, 0.1], [0, 2.5, 5.55]], 0.027, 'trim'); boat.wire([[0, 4.5, -3.25], [0, 2.1, -3.25]], 0.027, 'trim'); boat.box([-0.07, 1.98, -3.32], [0.07, 2.14, -3.18], 'yellow');
  both(s => boat.wire([[0, 5.9, 0.1], [s * 1.86, 1.3, -0.6]], 0.027, 'trim'));
  // The net drum between its stands, with floats in the net.
  const mesh = skin.region([56, 92, 20, 20], [0, 1, 0, 1], p => p, 'net');
  for (let i = 0; i < 20; i++) for (let j = 0; j < 20; j++) if ((i + j) % 5 === 0 || (i - j + 20) % 5 === 0) mesh.rect(i / 20, j / 20, (i + 1) / 20, (j + 1) / 20, 'netDark');
  for (const [a, b] of [[0.1, 0.1], [0.4, 0.35], [0.7, 0.15], [0.2, 0.65], [0.55, 0.75], [0.85, 0.55]]) mesh.rect(a, b, a + 0.15, b + 0.1, 'orange');
  const drum = [0, 1.42, -3.35], round8 = (x, r) => Array.from({ length: 9 }, (_, i) => add(drum, [x, Math.cos(i / 9 * 2 * Math.PI) * r, Math.sin(i / 9 * 2 * Math.PI) * r]));
  boat.rings([round8(-0.88, 0.54), round8(-0.3, 0.64), round8(0.3, 0.6), round8(0.88, 0.54)], (i, j, q) => { const to = new Map(q.map((p, n) => [p, [(i + (n > 1 ? 1 : 0)) / 3, ((j % 3) + (n === 1 || n === 2 ? 1 : 0)) / 3]])); return p => mesh.uv(to.get(p) ?? [0, 0]); }, [false, false]);
  both(s => { boat.rings([round8(s * 0.88, 0.7), round8(s * 0.95, 0.7)], 'blue'); boat.slab([[-3.62, DECK], [-3.08, DECK], [-3.25, 1.52], [-3.45, 1.52]], s * 0.96, s * 1.1, 'steel'); });
  // The stern gallows with a trawl door hanging on each side.
  const G = -4.95;
  both(s => { boat.tube([s * 1.38, DECK, G + 0.2], [s * 1.2, 3.25, G - 0.1], 0.08, 0.07, 5, 'buff'); boat.tube([s * 1.34, DECK, G + 1.1], [s * 1.24, 2.5, G], 0.05, 0.05, 4, 'buff', false);
    boat.slab([[G - 0.52, 0.98], [G - 0.38, 0.98], [G - 0.38, 2.1], [G - 0.52, 2.1]], s * 0.62, s * 1.3, 'antifoul'); boat.box([Math.min(s * 0.6, s * 1.32), 1.46, G - 0.55], [Math.max(s * 0.6, s * 1.32), 1.6, G - 0.35], 'steel');
    boat.wire([[s * 0.96, 3.2, G - 0.1], [s * 0.96, 2.1, G - 0.45]], 0.027, 'trim'); });
  boat.tube([-1.3, 3.25, G - 0.1], [1.3, 3.25, G - 0.1], 0.08, 0.08, 5, 'buff'); boat.box([-0.12, 3.33, G - 0.18], [0.12, 3.47, G + 0.02], 'head', ['-y']);
  // Catch boxes, winch, bollards, bow rail, tyres along the side.
  for (const [x, y, z, c] of [[1.18, 0, -1.6, 'yellow'], [1.18, 0.3, -1.62, 'blue'], [1.18, 0, -0.75, 'orange'], [-1.18, 0, -1.7, 'blue']]) { const [a, b, d] = [[x - 0.3, DECK + y, z - 0.36], [x + 0.3, DECK + y + 0.28, z + 0.36], 0.05]; boat.box(a, b, c, ['-y', '+y']); boat.quad([a[0], b[1], a[2]], [a[0], b[1], b[2]], [b[0], b[1], b[2]], [b[0], b[1], a[2]], c); if (y > 0 || z > -1) boat.quad([a[0] + d, b[1] + 0.01, a[2] + d], [a[0] + d, b[1] + 0.01, b[2] - d], [b[0] - d, b[1] + 0.01, b[2] - d], [b[0] - d, b[1] + 0.01, a[2] + d], 'steel'); }
  boat.tube([-0.42, FORE + 0.28, 4.35], [0.42, FORE + 0.28, 4.35], 0.17, 0.17, 6, 'steel'); boat.box([-0.2, FORE, 4.2], [0.2, FORE + 0.3, 4.5], 'grey', ['-y']);
  const rail = [[1.72, 3.0], [1.36, 3.9], [0.76, 4.86], [0, 5.52]].map(([x, z]) => [x, sheer(z), z]), up = rail.map(p => add(p, [0, 0.42, 0]));
  boat.wire([...up, ...up.slice(0, -1).reverse().map(mirror)], 0.03, 'white', 4); for (const i of [0, 1, 2, 3]) { boat.wire([rail[i], up[i]], 0.024, 'white'); if (i < 3) boat.wire([mirror(rail[i]), mirror(up[i])], 0.024, 'white'); }
  for (const z of [-4.1, -2.0, 0.1]) { const t = (z + 5.6) / 10.88, [x, y] = hull.at(3, t); both(s => { boat.ring([s * (x + 0.02), y - 0.12, z], [s, 0, 0], 0.34, 0.15, 'black', 'grey'); boat.wire([[s * (x + 0.1), y + 0.08, z], [s * (hull.at(4, t)[0] - 0.04), hull.at(4, t)[1] - 0.03, z]], 0.02, 'cream'); }); }
  both(s => boat.ring([s * W, 1.32, 1.0], [s, 0, 0], 0.32, 0.17, 'orange', 'white'));
  // Below: keel, screw and rudder.
  boat.slab([[-4.3, -0.72], [3.7, -0.9], [3.2, -1.24], [-4.3, -1.24]], -0.07, 0.07, 'antifoul');
  boat.tube([0, -0.88, -4.72], [0, -0.88, -4.25], 0.05, 0.07, 5, 'metal'); propeller(screw, [0, -0.88, -4.8], 0.36, 4, 'amber');
  rudder.slab([[-5.42, -0.24], [-5.0, -0.24], [-5.0, -1.2], [-5.5, -1.2]], -0.035, 0.035, 'antifoul'); rudder.tube([0, -0.3, -5.06], [0, 0.0, -5.06], 0.04, 0.04, 5, 'metal');
  return {
    id: 'cormorant_trawler', name: 'Cormorant Trawler', skin, shell: hull.shell, tint: [0.12, 0.42, 0.55],
    facts: { mass: 19000, drive: 'inboard', topSpeed: 5.5, reverse: 2, accelTime: 9, turnRate: 0.3, planeSpeed: null, thrust: [0, -0.88, -4.8],
      deck: [[-1.3, -5.4], [-1.68, -4.0], [-1.74, 0.4], [-1.42, 2.85], [1.42, 2.85], [1.74, 0.4], [1.68, -4.0], [1.3, -5.4]], deckY: DECK,
      seats: [{ at: [0, STEP, 1.98], yaw: 0, pose: 'stand' }, { at: [-0.68, STEP, 1.35], yaw: 0, pose: 'stand' }, { at: [0.55, DECK, -0.62], yaw: 0, pose: 'stand' }, { at: [-0.55, DECK, -2.1], yaw: 0, pose: 'stand' }],
      board: [[1.8, 1.15, -1.1], [-1.8, 1.15, -1.1], [1.8, 1.15, -2.7], [-1.8, 1.15, -2.7], [0, 1.24, -5.6]] },
    floats: [[0, -4.2], [0, 3.6], [1.0, -4.8], [1.35, -2.6], [1.45, 0], [1.05, 2.2], [0.5, 3.3]],
    solids: [box(-1.72, -0.6, -5.4, 1.72, DECK, 1.6), box(-1.5, -0.6, 1.6, 1.5, DECK, BREAK), box(-1.25, -0.4, BREAK, 1.25, FORE, 4.0), box(-0.6, -0.2, 4.0, 0.6, FORE, 4.95),
      box(1.72, 0.3, -5.1, 1.94, 1.14, 1.6), box(-1.94, 0.3, -5.1, -1.72, 1.14, 1.6), box(1.5, 0.4, 1.6, 1.84, 1.5, BREAK), box(-1.84, 0.4, 1.6, -1.5, 1.5, BREAK), box(-1.55, 0.3, -5.68, 1.55, 1.22, -5.42),
      box(-W, DECK, Z1, W, ROOF, Z1 + 0.2), box(W - 0.06, DECK, Z0, W + 0.04, ROOF, Z1), box(-W - 0.04, DECK, Z0, -W + 0.06, ROOF, Z1), box(0.42, DECK, Z0 - 0.05, W, ROOF, Z0 + 0.05), box(-W, DECK, Z0 - 0.05, -0.42, ROOF, Z0 + 0.05), box(-W - 0.1, ROOF, Z0 - 0.1, W + 0.1, R, Z1 + LEAN + 0.2),
      box(-W, DECK, Z0 + 0.05, W, STEP, Z1), box(-0.8, STEP, 2.44, 0.8, 1.76, Z1), box(-0.09, DECK, 0.02, 0.09, 6.4, 0.22), box(-1.1, DECK, -4.0, 1.1, 2.1, -2.7), box(0.88, DECK, -1.98, 1.48, 1.08, -0.4), box(-1.48, DECK, -2.06, -0.88, 0.78, -1.34),
      box(1.12, DECK, -5.1, 1.46, 3.3, -4.7), box(-1.46, DECK, -5.1, -1.12, 3.3, -4.7)],
    parts: [part('hull', boat), part('glass', glass), part('radar', radar, [0, R + 0.7, 1.9]), part('propeller', screw, [0, -0.88, -4.8], [0, 0, 1]), part('rudder', rudder, [0, -0.7, -5.06])],
  };
}

// ---- the sailing boat ---------------------------------------------------------------------------------------------------

function ternSloop() {
  const skin = new Skin(), boat = new Shape(), main = new Shape(), boom = new Shape(), jib = new Shape(), rudder = new Shape();
  const SOLE = 0.2, BENCH = 0.6, L = 4.3, AFT = -3.7, FWD = -1.25;
  const hull = new Hull([
    { z: [-4.1, 3.5], x: [[0, 0], [1, 0]], y: [[0, -0.06], [0.25, -0.36], [0.5, -0.5], [0.75, -0.42], [1, -0.12]] },
    { z: [-4.22, 3.72], x: [[0, 0.6], [0.25, 0.86], [0.5, 0.92], [0.72, 0.62], [0.88, 0.26], [1, 0]], y: [[0, 0.0], [0.25, -0.2], [0.5, -0.3], [0.75, -0.24], [1, -0.02]] },
    { z: [-4.26, 3.84], x: [[0, 0.86], [0.25, 1.1], [0.5, 1.18], [0.72, 0.84], [0.88, 0.38], [1, 0]], y: [[0, 0.09], [1, 0.09]] },
    { z: [-4.28, 4.06], x: [[0, 0.98], [0.25, 1.25], [0.5, 1.34], [0.72, 1.06], [0.88, 0.55], [1, 0]], y: [[0, 0.48], [0.5, 0.46], [1, 0.62]] },
    { z: [-4.295, 4.24], x: [[0, 0.98], [0.25, 1.245], [0.5, 1.348], [0.72, 1.12], [0.88, 0.635], [1, 0]], y: [[0, 0.74], [0.35, 0.68], [0.65, 0.78], [1, 1.07]] },
    { z: [-L, L], x: [[0, 0.98], [0.25, 1.24], [0.5, 1.35], [0.72, 1.14], [0.88, 0.66], [1, 0]], y: [[0, 0.88], [0.35, 0.82], [0.65, 0.92], [1, 1.22]] },
  ], []);
  const T = z => (z + L) / (2 * L);
  const Zs = [-L, AFT, -2.5, FWD, 0, 1.2, 2.0, 2.65, 3.3, 3.85, L];
  hull.stations = Zs.map(T);
  const sheer = z => hull.lines[5].y(T(z));
  const sides = [1, -1].map((s, n) => {
    const r = skin.region([0, n * 18, 128, 18], s > 0 ? [4.35, -4.35, 0, 1.24] : [-4.35, 4.35, 0, 1.24], p => [p[2], p[1]], 'paint');
    r.rect(-5, 0, 5, 0.1, 'antifoul').rect(-5, 0.1, 5, 0.21, 'white');
    r.text('TERN', s > 0 ? -2.75 : -3.75, 0.64, 'white');
    return r.uv;
  });
  const stern = skin.region([88, 98, 28, 14], [1, -1, 0, 0.9], p => [p[0], p[1]], 'paint');
  stern.rect(-1, 0, 1, 0.1, 'antifoul').rect(-1, 0.1, 1, 0.2, 'white').rect(-1, 0.8, 1, 0.9, 'wood').text('TERN', 0.56, 0.68, 'white');
  hull.build(['antifoul', 'antifoul', sides, sides, 'white'], stern.uv); boat.add(hull.shell);
  // Laid deck with a toe rail; open in the middle where the cabin and the cockpit are.
  const teak = skin.region([0, 36, 128, 32], [-L, L, -1.36, 1.36], p => [p[2], p[0]], 'cream');
  for (let x = -1.32; x < 1.4; x += 0.34) teak.rect(-L, x, L, x + 0.085, shade(P.cream, 0.84));
  teak.rect(2.85, -0.26, 3.3, 0.26, 'light').rect(2.92, -0.18, 3.23, 0.18, 'glass').rect(-3.7, -0.42, -1.25, 0.42, 'wood').rect(-L, -1.4, -4.1, 1.4, 'wood');
  for (let z = -3.6; z < -1.3; z += 0.27) teak.rect(z, -0.42, z + 0.07, 0.42, 'woodDark');
  const CAB = [[FWD, 0.86, 0.72, 1.5], [0, 0.88, 0.72, 1.5], [1.2, 0.74, 0.58, 1.42], [2.0, 0.54, 0.4, 1.28], [2.65, 0.3, 0.26, 0.99]]; // z, half width at the deck and on top, height
  const edge = z => { const p = hull.at(5, T(z)); return [Math.max(0, p[0] - 0.06), p[1] - 0.05, z >= L ? L - 0.06 : z <= -L ? -L + 0.05 : z]; };
  const inside = z => z < AFT || z > 2.65 ? 0 : z < FWD ? 0.86 : CAB.find(c => c[0] === z)[1];
  for (let i = 0; i + 1 < Zs.length; i++) {
    const [a, b] = [Zs[i], Zs[i + 1]], [d, e] = [edge(a), edge(b)], [oa, ob] = [hull.at(5, T(a)), hull.at(5, T(b))], [ta, tb] = [[d[0], oa[1], d[2]], [e[0], ob[1], e[2]]];
    const wide = z => i === 0 || i >= 7 ? 0 : z === AFT ? 0.86 : inside(z) - (i >= 3 ? 0.03 : 0), [m, n] = [[wide(a), d], [wide(b), e]].map(([x, p]) => [x, p[1] + (p[0] ? 0.03 * (1 - x / p[0]) : 0), p[2]]);
    boat.pair(m, n, e, d, teak.uv); boat.pair(d, e, tb, ta, 'wood'); boat.pair(ta, tb, ob, oa, 'wood');
  }
  { const [o, t] = [hull.at(5, 0), edge(-L)]; boat.quad(mirror(t), t, [t[0], o[1], t[2]], [-t[0], o[1], t[2]], 'wood'); boat.quad([-t[0], o[1], t[2]], [t[0], o[1], t[2]], o, mirror(o), 'wood'); }
  { const y = edge(2.65)[1]; boat.quad([-0.3, y - 0.02, 2.65], [0.3, y - 0.02, 2.65], [0.26, 0.99, 2.65], [-0.26, 0.99, 2.65], 'white'); }
  // The cabin: long dark windows, a sliding hatch, the way down at the back.
  const cabin = skin.region([0, 98, 60, 14], [-1.3, 2.7, 0.75, 1.55], p => [p[2], p[1]], 'white');
  cabin.fill([[-1.0, 1.05], [-1.0, 1.34], [0.35, 1.34], [0.45, 1.05]], 'glass').rect(0.6, 1.05, 1.25, 1.34, 'glass').rect(-1.3, 0.75, 2.7, 0.92, 'wood');
  const roof = skin.region([60, 98, 28, 14], [-1.3, 2.7, -0.75, 0.75], p => [p[2], p[0]], 'white');
  roof.rect(-1.3, -0.36, 0.0, 0.36, 'light').rect(-1.3, -0.3, -0.1, 0.3, 'wood').rect(1.05, -0.24, 1.6, 0.24, 'glass').rect(-1.3, 0.5, 1.8, 0.62, 'wood').rect(-1.3, -0.62, 1.8, -0.5, 'wood');
  for (let i = 0; i + 1 < CAB.length; i++) {
    const [[z, w, t, h], [z2, w2, t2, h2]] = [CAB[i], CAB[i + 1]], y = edge(z)[1] - 0.02, y2 = edge(z2)[1] - 0.02;
    boat.pair([w, y, z], [t, h, z], [t2, h2, z2], [w2, y2, z2], cabin.uv); boat.pair([t, h, z], [0, h + 0.045, z], [0, h2 + 0.045, z2], [t2, h2, z2], roof.uv);
  }
  { const [z, w, t, h] = CAB[0], y = edge(z)[1]; boat.quad([w, SOLE, z], [-w, SOLE, z], [-w, y, z], [w, y, z], 'white'); boat.quad([w, y, z], [-w, y, z], [-t, h, z], [t, h, z], 'white'); boat.face([[t, h, z], [-t, h, z], [0, h + 0.045, z]], 'white');
    boat.quad([0.3, 0.5, z - 0.012], [-0.3, 0.5, z - 0.012], [-0.28, 1.46, z - 0.012], [0.28, 1.46, z - 0.012], 'inside'); boat.box([-0.34, h + 0.03, z - 0.05], [0.34, h + 0.09, -0.35], 'wood', ['-y']); }
  // The cockpit: sole above the water, benches, backs with a wooden coaming.
  const y0 = Math.min(edge(AFT)[1], edge(FWD)[1]);
  boat.quad([-0.42, SOLE, AFT], [-0.42, SOLE, FWD], [0.42, SOLE, FWD], [0.42, SOLE, AFT], teak.uv);
  boat.pair([0.42, SOLE, AFT], [0.42, SOLE, FWD], [0.42, BENCH, FWD], [0.42, BENCH, AFT], 'white'); boat.pair([0.42, BENCH, AFT], [0.42, BENCH, FWD], [0.86, BENCH, FWD], [0.86, BENCH, AFT], 'wood');
  boat.pair([0.86, BENCH, AFT], [0.86, BENCH, FWD], [0.86, 1.02, FWD], [0.86, 1.02, AFT], 'white'); boat.pair([0.86, 1.02, AFT], [0.86, 1.02, FWD], [0.94, 1.02, FWD], [0.94, 1.02, AFT], 'wood'); boat.pair([0.94, y0, AFT], [0.94, 1.02, AFT], [0.94, 1.02, FWD], [0.94, y0, FWD], 'white');
  both(s => { const [a, b] = [Math.min(s * 0.86, s * 0.94), Math.max(s * 0.86, s * 0.94)]; boat.quad([b, y0, AFT], [a, y0, AFT], [a, 1.02, AFT], [b, 1.02, AFT], 'white'); boat.quad([a, y0, FWD], [b, y0, FWD], [b, 1.02, FWD], [a, 1.02, FWD], 'white'); boat.tube([s * 0.92, 1.02, -2.0], [s * 0.92, 1.17, -2.0], 0.08, 0.065, 6, 'steel'); });
  { const [x, e] = edge(AFT), y = e + 0.03 * (1 - 0.86 / x); boat.quad([-0.86, SOLE, AFT], [0.86, SOLE, AFT], [0.86, y, AFT], [-0.86, y, AFT], 'white'); boat.face([[-0.86, y, AFT], [0.86, y, AFT], [0, e + 0.03, AFT]], 'white'); }
  // The spray hood over the way down, in the colour of the boat.
  for (const m of [p => p, mirror]) {
    const [a0, a1, a2] = [[0.76, 1.44, FWD + 0.02], [0.7, 1.84, FWD - 0.04], [0, 1.92, FWD - 0.04]].map(p => m(p)), [b0, b1, b2] = [[0.7, 1.46, FWD + 0.8], [0.6, 1.7, FWD + 0.68], [0, 1.77, FWD + 0.68]].map(p => m(p)), [d0, d1] = [[0.62, 1.47, FWD + 1.02], [0, 1.52, FWD + 1.06]].map(p => m(p));
    boat.sheet(a0, a1, b1, b0, 'paint', 'navy'); boat.sheet(a1, a2, b2, b1, 'paint', 'navy'); boat.sheet(b1, b2, d1, d0, 'glass'); boat.sheet(b0, b1, d0, d0, 'paint', 'navy');
  }
  // Mast, spreaders, wires.
  const MZ = 0.85, HEAD = 10.4, mast = 0.075, FOOT = [0, 1.28, 4.16], TOP = [0, 10.1, MZ + 0.08];
  boat.tube([0, 1.44, MZ], [0, HEAD, MZ], mast, mast * 0.72, 6, 'steel'); boat.box([-0.05, HEAD, MZ - 0.05], [0.05, HEAD + 0.1, MZ + 0.05], 'head');
  boat.wire([[0, HEAD, MZ], [0, HEAD + 0.42, MZ]], 0.012, 'trim'); boat.sheet([0, HEAD + 0.34, MZ], [0, HEAD + 0.34, MZ - 0.34], [0, HEAD + 0.42, MZ - 0.34], [0, HEAD + 0.42, MZ], 'red');
  both(s => { const plate = [s * 1.24, sheer(0.55), 0.55], arm = [s * 0.72, 6.1, 0.74]; boat.tube([0, 6.1, MZ], arm, 0.035, 0.025, 4, 'steel'); boat.wire([[s * 0.05, 10.0, MZ], arm, plate], 0.021, 'trim'); boat.wire([[s * 0.05, 6.0, MZ], [s * 1.2, sheer(0.3), 0.3]], 0.021, 'trim'); });
  boat.wire([add(FOOT, [0, -0.2, 0]), TOP], 0.021, 'trim'); boat.wire([[0, 10.3, MZ - 0.06], [0, 0.92, -4.2]], 0.021, 'trim');
  // Pulpit, stanchions with one line, and a pushpit at the stern.
  const rail = [[1.24, -2.6], [1.29, -1.0], [1.27, 0.55], [1.0, 1.95], [0.6, 3.1], [0.14, 4.12]].map(([x, z]) => [x, sheer(z), z]), up = rail.map((p, i) => add(p, [0, 0.52, i === 5 ? 0.1 : 0]));
  both(s => { const m = p => [s * p[0], p[1], p[2]]; rail.forEach((p, i) => boat.wire([m(p), m(up[i])], 0.018, 'steel')); boat.wire(up.slice(0, 5).map(m), 0.012, 'steel'); boat.wire([up[4], up[5]].map(m), 0.024, 'steel');
    boat.wire([[s * 1.2, 0.86, -3.2], [s * 1.2, 1.4, -3.2], [s * 0.9, 1.4, -4.2], [s * 0.35, 1.4, -4.24]], 0.022, 'steel'); boat.wire([[s * 0.35, 1.4, -4.24], [s * 0.35, 0.88, -4.24]], 0.022, 'steel'); boat.wire([[s * 0.9, 1.4, -4.2], [s * 0.9, 0.88, -4.2]], 0.022, 'steel'); boat.wire([up[0], [1.2, 1.4, -3.2]].map(m), 0.012, 'steel'); });
  boat.wire([up[5], mirror(up[5])], 0.024, 'steel'); boat.ring([0.98, 1.2, -4.0], [1, 0, -0.35], 0.27, 0.14, 'orange', 'white');
  // Below: fin keel with a bulb, and the rudder on the transom with its tiller.
  const fin = (y, z0, z1, w) => [[0, y, z1], [w, y, lerp(z1, z0, 0.35)], [0, y, z0], [-w, y, lerp(z1, z0, 0.35)]];
  boat.rings([fin(-0.34, -0.75, 0.95, 0.1), fin(-1.42, -0.62, 0.5, 0.075)], 'antifoul'); boat.rings([[-0.95, 0.03], [-0.4, 0.13], [0.35, 0.15], [0.75, 0.03]].map(([z, r]) => Array.from({ length: 6 }, (_, i) => [Math.cos(i * Math.PI / 3) * r, -1.5 + Math.sin(i * Math.PI / 3) * r * 0.8, z])), 'antifoul');
  rudder.slab([[-4.66, 0.98], [-4.36, 0.98], [-4.36, 0.1], [-4.72, 0.1]], -0.035, 0.035, 'wood'); rudder.slab([[-4.72, 0.1], [-4.36, 0.1], [-4.38, -0.98], [-4.7, -0.98]], -0.035, 0.035, 'antifoul');
  rudder.tube([0, 1.0, -4.5], [0, 1.08, -2.95], 0.036, 0.028, 5, 'woodDark'); for (const y of [0.3, 0.72]) rudder.box([-0.05, y, -4.42], [0.05, y + 0.05, -4.3], 'steel');
  // The mainsail: panels with a belly to the left, a roach held by battens, and our tern in body paint.
  const TACK = 2.28, BOOM = 3.72, LUFF = MZ - 0.09;
  const cloth = skin.region([0, 68, 72, 30], [2.1, 10.1, -3.1, 0.9], p => [p[1], p[2]], 'canvas');
  for (let y = 2.9; y < 10; y += 0.9) cloth.rect(y, -4, y + 0.09, 1, shade(P.canvas, 0.86));
  for (const [y, z] of [[3.8, -1.3], [5.4, -0.9], [7.0, -0.4], [8.4, 0]]) cloth.rect(y, -4, y + 0.12, z, shade(P.canvas, 0.66));
  cloth.rect(9.05, -4, 10.2, 1, 'paint').rect(2.1, -4, 2.48, 1, 'paint');
  // The bird: long bent wings, forked tail, seen in flight across the panels.
  cloth.fill([[5.35, 0.42], [6.15, -0.05], [6.35, -0.98], [5.9, -0.3], [5.55, -0.3], [4.8, -0.95], [5.1, -0.08]], 'paint').fill([[5.15, 0.5], [5.45, 0.52], [5.72, -0.2], [5.65, -0.85], [5.5, -0.5], [5.32, -0.85], [5.3, -0.2]], 'paint');
  const spread = (mesh, at, rows, cuts, colour) => { for (let i = 0; i < rows; i++) for (let j = 0; j + 1 < cuts.length; j++) mesh.sheet(at(cuts[j], i / rows), at(cuts[j + 1], i / rows), at(cuts[j + 1], (i + 1) / rows), at(cuts[j], (i + 1) / rows), colour(j)); };
  const chord = v => (BOOM - 0.12) * (1 - v) + 0.34 * Math.sin(Math.PI * v) ** 0.8 * (1 - v * 0.4) + 0.12 * v;
  spread(main, (u, v) => [0.42 * Math.sin(Math.PI * u ** 0.75) * (1 - v) ** 0.6 * Math.min(1, 0.35 + v * 3), lerp(TACK, 9.8, v) + (1 - v) * u * 0.06, LUFF - chord(v) * u], 8, [0, 0.25, 0.5, 0.75, 1], () => cloth.uv);
  boom.rings([[LUFF + 0.02, 0.05], [LUFF - 1.8, 0.075], [LUFF - BOOM, 0.055]].map(([z, r]) => [[r, -r], [r, r], [-r, r], [-r, -r]].map(([x, y]) => [x, 2.17 + y * 1.3 - (z - LUFF) * 0.015, z])), 'steel');
  boom.wire([[0, 2.12, -0.3], [0, 1.66, 0.7]], 0.025, 'trim');
  // The jib turns about the forestay, which it is hanked to; its corner stays ahead of the mast.
  const stay = y => add(FOOT, mul(sub(TOP, FOOT), (y - FOOT[1]) / (TOP[1] - FOOT[1]))), [J0, J1, CLEW] = [stay(1.62), stay(9.0), [0, 1.98, 1.12]];
  const white = skin.region([72, 68, 56, 30], [1.5, 9.1, 0.9, 4.2], p => [p[1], p[2]], 'canvas');
  for (let y = 2.4; y < 9; y += 0.9) white.rect(y, 0, y + 0.13, 5, shade(P.canvas, 0.86));
  spread(jib, (u, v) => { const a = add(mul(J0, 1 - v), mul(J1, v)), leech = add(mul(CLEW, 1 - v), mul(J1, v)), p = add(mul(a, 1 - u), mul(leech, u)); return [0.36 * Math.sin(Math.PI * u ** 0.75) * (1 - v) ** 0.7 * Math.min(1, 0.4 + v * 3), p[1], p[2] + 0.18 * u * Math.sin(Math.PI * v)]; }, 7, [0, 0.16, 0.44, 0.72, 1], j => j ? white.uv : 'paint');
  return {
    id: 'tern_sloop', name: 'Tern Sloop', skin, shell: hull.shell, tint: [0.1, 0.24, 0.46],
    facts: { mass: 3100, drive: 'sail', topSpeed: 4.2, reverse: 0.8, accelTime: 7, turnRate: 0.55, planeSpeed: null, thrust: [0, 0, -4.2],
      deck: [[-0.84, -3.68], [-0.84, -1.28], [0.84, -1.28], [0.84, -3.68]], deckY: SOLE,
      seats: [{ at: [0.62, BENCH + 0.1, -2.85], yaw: round(-Math.PI / 2), pose: 'sit' }, { at: [-0.62, BENCH + 0.1, -2.85], yaw: round(Math.PI / 2), pose: 'sit' }, { at: [0.62, BENCH + 0.1, -1.8], yaw: round(-Math.PI / 2), pose: 'sit' }, { at: [-0.62, BENCH + 0.1, -1.8], yaw: round(Math.PI / 2), pose: 'sit' }],
      board: [[1.2, 0.86, -2.6], [-1.2, 0.86, -2.6], [0.6, 0.9, -4.28], [-0.6, 0.9, -4.28], [1.3, 0.85, 0], [-1.3, 0.85, 0]] },
    floats: [[0, -3.6], [0, -1.4], [0, 1.4], [0, 2.9], [0.6, -2.8], [0.85, -1.2], [0.85, 0.5], [0.45, 2.2]],
    solids: [box(-1.0, -0.25, -4.2, 1.0, SOLE, -1.25), box(-1.15, -0.3, -1.25, 1.15, 0.8, 1.4), box(-0.75, -0.2, 1.4, 0.75, 0.88, 2.6), box(-0.36, 0, 2.6, 0.36, 0.98, 3.7), box(0.86, SOLE, -3.7, 1.2, 0.98, FWD), box(-1.2, SOLE, -3.7, -0.86, 0.98, FWD), box(-0.95, SOLE, -4.28, 0.95, 0.84, -3.7),
      box(0.42, SOLE, -3.7, 0.86, BENCH, FWD), box(-0.86, SOLE, -3.7, -0.42, BENCH, FWD), box(-0.78, 0.8, FWD, 0.78, 1.5, 1.2), box(-0.5, 0.85, 1.2, 0.5, 1.32, 2.2), box(-0.08, 1.4, MZ - 0.08, 0.08, HEAD, MZ + 0.08), box(-0.1, -1.6, -0.65, 0.1, -0.3, 0.65)],
    parts: [part('hull', boat), part('sail', main, [0, 2.17, LUFF]), part('boom', boom, [0, 2.17, LUFF]), part('jib', jib, J0.map(round), sub(J1, J0)), part('rudder', rudder, [0, 0.3, -4.34])],
    rig: { mast: [MZ, HEAD], backstay: [[-4.2, 0.92], [MZ - 0.06, 10.3]], shrouds: [[[0.72, 6.1, 0.74], [1.24, sheer(0.55), 0.55]], [[0.05, 6.0, MZ], [1.2, sheer(0.3), 0.3]]], swing: 55, jibSwing: 60 },
  };
}

// ---- checks -------------------------------------------------------------------------------------------------------------

const xyz = v => v.slice(0, 3);
/** Triangles as plain numbers, twelve each: a corner, two edges and the normal, so that many thousand rays take a second. */
const prepare = tris => Float64Array.from(tris.flatMap(t => { const [a, b, c] = t.map(xyz), e = sub(b, a), f = sub(c, a); return [...a, ...e, ...f, ...unit(cross(e, f))]; }));
/** The nearest hit of a ray, from either side: { t, front }. A thin sheet counts as front when its front lies in the same place. */
function cast(m, [ox, oy, oz], [dx, dy, dz]) {
  let near = Infinity, front = Infinity;
  for (let i = 0; i < m.length; i += 12) {
    const nx = m[i + 9], ny = m[i + 10], nz = m[i + 11], facing = nx * dx + ny * dy + nz * dz;
    if (facing < 1e-9 && facing > -1e-9) continue;
    const sx = ox - m[i], sy = oy - m[i + 1], sz = oz - m[i + 2], t = -(nx * sx + ny * sy + nz * sz) / facing;
    if (t < 0 || t > near + 0.004) continue;
    const ex = m[i + 3], ey = m[i + 4], ez = m[i + 5], fx = m[i + 6], fy = m[i + 7], fz = m[i + 8], qx = sx + dx * t, qy = sy + dy * t, qz = sz + dz * t;
    const ee = ex * ex + ey * ey + ez * ez, ef = ex * fx + ey * fy + ez * fz, ff = fx * fx + fy * fy + fz * fz, qe = qx * ex + qy * ey + qz * ez, qf = qx * fx + qy * fy + qz * fz, det = ee * ff - ef * ef;
    const u = (ff * qe - ef * qf) / det, v = (ee * qf - ef * qe) / det;
    if (u < -1e-6 || v < -1e-6 || u + v > 1 + 1e-6) continue;
    if (t < near) near = t;
    if (facing < 0 && t < front) front = t;
  }
  return near < Infinity ? { t: near, front: front < near + 0.004 } : null;
}
const bounds = tris => { const p = tris.flat(); return [0, 1, 2].map(k => [Math.min(...p.map(v => v[k])), Math.max(...p.map(v => v[k]))]); };
const within = (outline, x, z) => { let c = false; for (let i = 0, j = outline.length - 1; i < outline.length; j = i++) { const [a, b] = [outline[i], outline[j]]; if (a[1] > z !== b[1] > z && x < (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]) + a[0]) c = !c; } return c; };

function finish(boat) {
  const faults = [], need = (ok, text) => { if (!ok) faults.push(text); };
  const { facts, solids, shell } = boat, all = boat.parts.flatMap(p => p.mesh.triangles), body = boat.parts.filter(p => p.name === 'hull' || p.name === 'glass').flatMap(p => p.mesh.triangles);
  const rays = prepare(all), under = prepare(shell.triangles), hullOnly = prepare(boat.parts[0].mesh.triangles);
  // Triangles: number, unit normals that agree with the winding, skin coordinates inside the picture.
  need(all.length >= 400 && all.length <= 1800, `${all.length} triangles`);
  for (const t of all) {
    const n = unit(cross(sub(xyz(t[1]), xyz(t[0])), sub(xyz(t[2]), xyz(t[0]))));
    if (!t.flat().every(Number.isFinite) || t.some(v => dot(n, v.slice(3, 6)) < 0.98 || Math.abs(Math.hypot(...v.slice(3, 6)) - 1) > 0.002)) { need(false, `bad normal near ${xyz(t[0])}`); break; }
    if (t.some(v => v[6] <= 0 || v[6] >= 1 || v[7] <= 0 || v[7] >= 1)) { need(false, `skin coordinate near ${xyz(t[0])}`); break; }
  }
  // Turned outside: looked at from 26 sides, the first thing hit is never the back of a face.
  let wrong = 0, looks = 0; const where = [];
  for (let i = -1; i <= 1; i++) for (let j = -1; j <= 1; j++) for (let k = -1; k <= 1; k++) if (i || j || k) {
    const d = unit([i + 0.137, j + 0.071, k - 0.093]);
    for (let m = 0; m < rays.length; m += 12) { const [a, e, f, n] = [0, 3, 6, 9].map(o => Array.from(rays.subarray(m + o, m + o + 3))); if (dot(n, d) <= 0.05) continue; const c = add(a, mul(add(e, f), 0.34)), hit = cast(rays, add(c, mul(d, 40)), mul(d, -1)); looks++; if (hit && !hit.front) { wrong++; if (where.length < 4) where.push(add(c, mul(d, 40 - hit.t)).map(v => +v.toFixed(2)).join(' ')); } }
  }
  need(wrong === 0, `${wrong} of ${looks} looks see the back of a face, at ${where.join(' | ')}`);
  // The hull below the water is one closed skin: every edge has its neighbour.
  const key = v => xyz(v).map(c => Math.round(c * 1000)).join(), edges = new Map();
  for (const t of shell.triangles) t.forEach((v, i) => { const w = t[(i + 1) % 3]; edges.set(`${key(v)}|${key(w)}`, [v, w]); });
  let open = 0; for (const [k, [v, w]] of edges) if (Math.min(v[1], w[1]) < 0.05 && !edges.has(k.split('|').reverse().join('|'))) open++;
  need(open === 0, `${open} open edges below the water`);
  // Seen from above there is floor or deck everywhere inside the hull, above the water.
  const [bx, , bz] = bounds(shell.triangles); let lowest = Infinity;
  for (let x = bx[0] + 0.05; x < bx[1]; x += 0.09) for (let z = bz[0] + 0.05; z < bz[1]; z += 0.13) {
    if (!cast(under, [x, 30, z], [0, -1, 0])) continue;
    const hit = cast(hullOnly, [x, 30, z], [0, -1, 0]), y = 30 - hit.t;
    if (!hit.front || y < 0.02) { need(false, `water shows inside at ${x.toFixed(2)}, ${z.toFixed(2)} (y ${y.toFixed(2)})`); break; }
    lowest = Math.min(lowest, y);
  }
  // The same at a slant: whoever looks into the boat from any side sees something solid before the water.
  let leaks = 0; const wet = [];
  for (let x = bx[0] + 0.1; x < bx[1]; x += 0.13) for (let z = bz[0] + 0.1; z < bz[1]; z += 0.19) {
    if (!cast(under, [x, 30, z], [0, -1, 0]) || !cast(under, [x, 0, z], [0, -1, 0])) continue;
    for (let a = 0; a < 8; a++) for (const up of [0.3, 0.7]) { const d = unit([Math.cos(a * Math.PI / 4 + 0.2), up, Math.sin(a * Math.PI / 4 + 0.2)]), hit = cast(rays, add([x, 0, z], mul(d, 30)), mul(d, -1)); if (!hit?.front || hit.t > 30) { leaks++; if (wet.length < 3) wet.push(`${x.toFixed(2)} ${z.toFixed(2)} from ${d.map(v => v.toFixed(1))} at ${add([x, 0, z], mul(d, 30 - (hit?.t ?? 30))).map(v => v.toFixed(2))}`); } }
  }
  need(leaks === 0, `${leaks} slanting looks see through the boat: ${wet.join(' | ')}`);
  // Seats: over the deck, something under them, no solid through the person.
  const deck = facts.deck, turn = deck.reduce((s, a, i) => { const b = deck[(i + 1) % deck.length]; return s + a[1] * b[0] - a[0] * b[1]; }, 0);
  need(turn > 0, 'the deck runs clockwise');
  facts.seats.forEach((s, i) => {
    const [x, y, z] = s.at, hit = cast(hullOnly, [x, y + 0.02, z], [0, -1, 0]), gap = hit ? hit.t - 0.02 : 9;
    need(within(deck, x, z), `seat ${i} is off the deck`);
    need(s.pose === 'stand' ? Math.abs(gap) < 0.03 : gap > 0.06 && gap < 0.16, `seat ${i} floats ${gap.toFixed(2)} m`);
    for (let h = 0.06; h < (s.pose === 'stand' ? 1.8 : 0.85); h += 0.1) for (const b of solids) if (Math.abs(b.at[0] - x) < b.half[0] + 0.1 && Math.abs(b.at[1] - y - h) < b.half[1] && Math.abs(b.at[2] - z) < b.half[2] + 0.1) { need(false, `seat ${i} is inside the solid at ${b.at}`); h = 9; }
  });
  // The deck lies inside the hull and stands on solids; no solid sticks out of what is drawn.
  for (const [x, z] of deck) need(cast(under, [x, 30, z], [0, -1, 0]) , `deck corner ${x}, ${z} is outside the hull`);
  const [lx, ly, lz] = bounds(all);
  for (const b of solids) {
    for (const [k, l] of [[0, lx], [1, ly], [2, lz]]) need(b.at[k] - b.half[k] > l[0] - 0.06 && b.at[k] + b.half[k] < l[1] + 0.06, `solid at ${b.at} sticks out`);
    if (b.at[1] - b.half[1] < 0.3) for (const s of [-1, 1]) for (const t of [-1, 1]) { const [x, z] = [b.at[0] + s * b.half[0], b.at[2] + t * b.half[2]]; let near = false; for (const o of [0, 0.12, 0.25]) for (const q of [0, 0.12, 0.25]) near ||= !!cast(rays, [x - Math.sign(b.at[0] || s) * o * (s === Math.sign(b.at[0] || s) ? 1 : -1), 30, z - t * q], [0, -1, 0]); need(near, `the corner ${x.toFixed(2)}, ${z.toFixed(2)} of a solid hangs outside the hull`); }
  }
  for (let x = bx[0]; x < bx[1]; x += 0.2) for (let z = bz[0]; z < bz[1]; z += 0.2) if (within(deck, x, z)) need(solids.some(b => Math.abs(b.at[0] - x) <= b.half[0] && Math.abs(b.at[2] - z) <= b.half[2] && Math.abs(b.at[1] + b.half[1] - facts.deckY) < 0.03) || solids.some(b => Math.abs(b.at[0] - x) <= b.half[0] && Math.abs(b.at[2] - z) <= b.half[2] && b.at[1] + b.half[1] > facts.deckY), `nothing solid under the deck at ${x.toFixed(1)}, ${z.toFixed(1)}`);
  // Float points: on the underside, in pairs, balanced about the middle.
  const hull = boat.floats.flatMap(([x, z]) => (x ? [x, -x] : [0]).map(s => { const hit = cast(under, [s, -30, z], [0, 1, 0]); need(hit?.front, `float point ${s}, ${z} misses the hull`); return [s, z, round(hit ? hit.t - 30 : 0)]; }));
  need(hull.length >= 8 && hull.length <= 16, `${hull.length} float points`); need(hull.every(p => p[2] < 0), `a float point is above the water: ${hull.filter(p => p[2] >= 0)}`);
  const depth = hull.reduce((s, p) => s - p[2], 0), trim = hull.reduce((s, p) => s - p[2] * p[1], 0) / depth;
  need(Math.abs(trim) < (bz[1] - bz[0]) * 0.035, `the float points push ${trim.toFixed(2)} m off the middle`);
  // The water the hull pushes aside weighs about what the boat does.
  let volume = 0;
  for (const t of shell.triangles) {
    let p = t.map(xyz), q = [];
    p.forEach((a, i) => { const b = p[(i + 1) % 3]; if (a[1] <= 0) q.push(a); if (a[1] < 0 !== b[1] < 0) q.push(add(a, mul(sub(b, a), a[1] / (a[1] - b[1])))); });
    for (let i = 1; i + 1 < q.length; i++) volume += cross(sub(q[i], q[0]), sub(q[i + 1], q[0]))[1] / 2 * (q[0][1] + q[i][1] + q[i + 1][1]) / 3;
  }
  const floats = volume * 1025;
  need(floats > facts.mass * 0.9 && floats < facts.mass * 1.6, `pushes ${floats.toFixed(0)} kg of water aside but weighs ${facts.mass}`);
  // Where people climb in is at the edge.
  for (const [x, y, z] of facts.board) { const out = [x + Math.sign(x) * 0.45, z + (Math.abs(z) > lz[1] * 0.75 ? Math.sign(z) * 0.45 : 0)]; need(cast(hullOnly, [x, 30, z], [0, -1, 0]) && !cast(under, [out[0], 30, out[1]], [0, -1, 0]), `boarding point ${x}, ${z} is not at the edge`); need(y > 0 && y < 1.6, 'boarding height'); }
  // A swinging rig clears everything.
  if (boat.rig) {
    const { mast, backstay, shrouds, swing, jibSwing } = boat.rig, find = n => boat.parts.find(p => p.name === n);
    const spin = (p, { pivot, axis }, a) => { const r = sub(p, pivot), [c, s] = [Math.cos(a), Math.sin(a)]; return add(pivot, add(add(mul(r, c), mul(cross(axis, r), s)), mul(axis, dot(axis, r) * (1 - c)))); };
    for (const n of ['sail', 'boom']) for (const t of find(n).mesh.triangles) for (const v of t) { const s = (v[1] - backstay[0][1]) / (backstay[1][1] - backstay[0][1]), stay = lerp(backstay[0][0], backstay[1][0], s); need(Math.hypot(v[0], v[2] - find(n).pivot[2]) < mast[0] - stay - 0.04, `${n} meets the backstay at y ${v[1]}`); }
    // At every angle each corner of the boom is above whatever lies under it: cabin, hood, rails, people's seats.
    for (let deg = -swing; deg <= swing; deg += 5) for (const t of find('boom').mesh.triangles) for (const v of t) {
      const p = spin(xyz(v), find('boom'), deg * Math.PI / 180); if (Math.hypot(p[0], p[2] - mast[0]) < 0.3) continue;
      const hit = cast(hullOnly, [p[0], p[1] + 0.2, p[2]], [0, -1, 0]); need(!hit || hit.t > 0.22, `the boom touches something at ${deg} degrees, ${p.map(v => v.toFixed(2))}`);
    }
    for (let deg = -swing; deg <= swing; deg += 5) for (const n of ['sail', 'boom']) for (const t of find(n).mesh.triangles) for (const v of t) { const p = spin(xyz(v), find(n), deg * Math.PI / 180); for (const [a, b] of shrouds) if (p[1] < a[1] && p[1] > b[1]) { const k = (p[1] - a[1]) / (b[1] - a[1]), x = lerp(a[0], b[0], k), z = lerp(a[2], b[2], k); need(Math.abs(p[0]) < x || p[2] < z - 0.01, `${n} meets a shroud at ${deg} degrees`); } }
    for (let deg = -jibSwing; deg <= jibSwing; deg += 5) for (const t of find('jib').mesh.triangles) for (const v of t) { const p = spin(xyz(v), find('jib'), deg * Math.PI / 180); need(p[2] > mast[0] + 0.1 || Math.abs(p[0]) > 0.2, `the jib meets the mast at ${deg} degrees`); }
  }
  for (let i = 3; i < boat.skin.pixels.length; i += 4) if (![255, 128, 64, 32].includes(boat.skin.pixels[i])) { need(false, 'skin code'); break; }
  // Sizes are measured, not typed in.
  const outer = boat.span ? bounds(boat.parts[0].mesh.triangles) : bounds(shell.triangles), deepest = Math.min(...boat.parts[0].mesh.triangles.flat().map(v => v[1]));
  need(Math.abs(outer[2][0] + outer[2][1]) < 0.12, `the middle is ${((outer[2][0] + outer[2][1]) / 2).toFixed(2)} m off`);
  const house = { harbour_rib: 1.08, cormorant_trawler: 3.07, tern_sloop: 1.55 }[boat.id];
  const out = { id: boat.id, name: boat.name, size: [outer[0][1] - outer[0][0], house - deepest, outer[2][1] - outer[2][0]].map(v => +v.toFixed(2)), waterline: +(-deepest).toFixed(2), mass: facts.mass, drive: facts.drive, topSpeed: facts.topSpeed, reverse: facts.reverse, accelTime: facts.accelTime,
    turnRate: facts.turnRate, planeSpeed: facts.planeSpeed, draught: +(-ly[0]).toFixed(2), thrust: facts.thrust, deck, deckY: facts.deckY, seats: facts.seats, board: facts.board, hull, solids,
    parts: boat.parts.map(p => ({ name: p.name, pivot: p.pivot.map(round), axis: p.axis, vertices: p.mesh.triangles.flat() })) };
  console.log(`${boat.id}: ${all.length} triangles (${boat.parts.map(p => `${p.name} ${p.mesh.triangles.length}`).join(', ')}); size ${out.size.join(' x ')} m; draught ${out.draught}; mass ${facts.mass}, displaces ${floats.toFixed(0)} kg; lowest floor ${lowest.toFixed(2)}; trim ${trim.toFixed(2)}; ${looks} looks`);
  for (const f of new Set(faults)) console.error(`  FAULT ${f}`);
  return { out, faults, triangles: all, body };
}

// ---- preview ------------------------------------------------------------------------------------------------------------

const SEA = [44, 92, 112], SKY = [150, 178, 196], BELOW = [96, 112, 124];
/** One picture in perspective with the sea at y = 0: `subjects` = [{ triangles, skin, tint, at, yaw }]. */
function picture(W, H, subjects, eye, target, fov, sea = true) {
  const image = new Uint8Array(W * H * 4), depth = new Float64Array(W * H).fill(Infinity), light = unit([0.5, 0.8, 0.35]);
  const f = unit(sub(target, eye)), r = unit(cross(f, [0, 1, 0])), u = cross(r, f), scale = H / 2 / Math.tan(fov * Math.PI / 360);
  for (const { triangles, skin, tint, at = [0, 0, 0], yaw = 0 } of subjects) {
    const [c, s] = [Math.cos(yaw), Math.sin(yaw)], turn = p => [p[0] * c + p[2] * s, p[1], p[2] * c - p[0] * s];
    for (const t of triangles) {
      const n = turn(t[0].slice(3, 6)), p = t.map(v => { const q = sub(add(turn(xyz(v)), at), eye), w = dot(q, f); return [W / 2 + dot(q, r) / w * scale, H / 2 - dot(q, u) / w * scale, 1 / w]; });
      if (p.some(q => q[2] <= 0)) continue;
      const [[ax, ay, aw], [bx, by, bw], [dx, dy, dw]] = p, area = (bx - ax) * (dy - ay) - (by - ay) * (dx - ax);
      if (area > -1e-9) continue; // seen from behind, as the game culls it
      const k = 0.42 + 0.2 * (n[1] * 0.5 + 0.5) + 0.46 * Math.max(0, dot(n, light)), [[,,,,,, au, av], [,,,,,, bu, bv], [,,,,,, du, dv]] = t;
      const y1 = Math.min(H - 1, Math.max(ay, by, dy)), x0 = Math.max(0, Math.floor(Math.min(ax, bx, dx))), x1 = Math.min(W - 1, Math.max(ax, bx, dx));
      for (let y = Math.max(0, Math.floor(Math.min(ay, by, dy))); y <= y1; y++) for (let x = x0; x <= x1; x++) {
        const px = x + 0.5, py = y + 0.5, g = ((bx - px) * (dy - py) - (by - py) * (dx - px)) / area, h = ((dx - px) * (ay - py) - (dy - py) * (ax - px)) / area, m = 1 - g - h;
        if (g < 0 || h < 0 || m < 0) continue;
        const w = g * aw + h * bw + m * dw, i = y * W + x; if (1 / w >= depth[i]) continue;
        depth[i] = 1 / w;
        const j = (Math.floor((av * g * aw + bv * h * bw + dv * m * dw) / w * SIZE) * SIZE + Math.floor((au * g * aw + bu * h * bw + du * m * dw) / w * SIZE)) * 4, painted = skin[j + 3] === 128;
        for (let q = 0; q < 3; q++) image[i * 4 + q] = Math.min(255, skin[j + q] * k * (painted ? tint[q] : 1));
      }
    }
  }
  for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
    const i = y * W + x, dy = f[1] + r[1] * (x + 0.5 - W / 2) / scale + u[1] * (H / 2 - y - 0.5) / scale, t = dy < 0 ? -eye[1] / dy : Infinity;
    const hit = depth[i] < Infinity, water = sea && t > 0 && t < Math.min(depth[i], 400);
    for (let q = 0; q < 3; q++) { const back = water ? SEA[q] : dy < 0 && !sea ? BELOW[q] : SKY[q] - dy * 60, o = i * 4 + q; image[o] = water && hit ? image[o] * 0.22 + back * 0.78 : hit && !water ? image[o] : back; }
    image[i * 4 + 3] = 255;
  }
  return { W, H, image };
}
function sheet(columns, pictures) {
  const w = pictures[0].W, h = pictures[0].H, W = w * columns, H = h * Math.ceil(pictures.length / columns), out = new Uint8Array(W * H * 4).fill(255);
  pictures.forEach((p, n) => { for (let y = 0; y < p.H; y++) out.set(p.image.subarray(y * p.W * 4, (y + 1) * p.W * 4), (((n / columns | 0) * h + y) * W + (n % columns) * w) * 4); });
  return encodePng(W, H, out);
}
const enlarge = ({ W, H, image }, k) => { const from = new Uint32Array(image.buffer, 0, W * H), out = new Uint32Array(W * H * k * k); for (let y = 0; y < H * k; y++) for (let x = 0; x < W * k; x++) out[y * W * k + x] = from[(y / k | 0) * W + (x / k | 0)]; return { W: W * k, H: H * k, image: new Uint8Array(out.buffer) }; };
/** Plain people on the seats, to judge size and reach. */
function people(boat, most = 4) {
  const m = new Shape();
  boat.facts.seats.slice(0, most).forEach(({ at, yaw, pose }, i) => {
    const one = new Shape(), shirt = ['yellow', 'red', 'blue', 'white'][i], hip = pose === 'stand' ? 0.92 : 0;
    one.box([-0.2, hip - 0.08, -0.12], [0.2, hip + 0.52, 0.12], shirt); one.box([-0.1, hip + 0.56, -0.1], [0.1, hip + 0.82, 0.12], 'buff');
    both(s => { const x = s * (pose === 'astride' ? 0.2 : 0.1); if (pose === 'stand') one.box([x - 0.08, 0, -0.08], [x + 0.08, 0.86, 0.08], 'navy'); else { one.box([x - 0.08, -0.09, 0], [x + 0.08, 0.07, 0.44], 'navy'); one.box([x - 0.07, -0.5, 0.34], [x + 0.07, -0.08, 0.48], 'navy'); } one.box([s * 0.26 - 0.05, hip + 0.2, -0.02], [s * 0.26 + 0.05, hip + 0.5, 0.1], shirt); one.box([s * 0.24 - 0.05, hip + 0.18, 0.04], [s * 0.24 + 0.05, hip + 0.28, 0.4], 'buff'); });
    const [c, s] = [Math.cos(yaw), Math.sin(yaw)], turn = p => [p[0] * c + p[2] * s, p[1], p[2] * c - p[0] * s];
    m.triangles.push(...one.triangles.map(t => t.map(v => [...add(turn(xyz(v)), at), ...turn(v.slice(3, 6)), v[6], v[7]])));
  });
  return m.triangles;
}

// `--only <id>` makes one boat; `--only game` checks all and draws just the pictures at the size of the game.
const option = name => { const i = process.argv.indexOf(name); return i > 0 ? process.argv[i + 1] : undefined; };
const only = option('--only'), MAKE = { harbour_rib: harbourRib, cormorant_trawler: cormorantTrawler, tern_sloop: ternSloop };
const boats = Object.entries(MAKE).filter(([id]) => !MAKE[only] || id === only).map(([, make]) => { const b = make(); return { ...b, ...finish(b) }; });
if (option('--preview')) {
  const dir = resolve(option('--preview')); mkdirSync(dir, { recursive: true });
  const show = (b, extra = {}) => ({ triangles: [...b.triangles, ...(extra.bare ? [] : people(b, extra.most))], skin: b.skin.pixels, tint: b.tint, ...extra });
  for (const b of only === 'game' ? [] : boats) {
    const L = b.out.size[2], tall = b.rig ? 11 : b.id.includes('trawler') ? 6.5 : 2.6, mid = [0, tall * 0.42, 0], far = Math.max(L * 1.25, tall * 1.9), W = 640, H = b.rig ? 640 : 460;
    const look = (yaw, pitch, k = 1, aim = mid, sea = true, bare = false) => picture(W, H, [show(b, { bare })], add(aim, mul([Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)], far * k)), aim, 44, sea);
    writeFileSync(join(dir, `${b.id}.png`), sheet(3, [look(0.75, 0.24), look(Math.PI / 2, 0.03), look(2.45, 0.32), look(-0.02, 0.06), look(Math.PI + 0.02, 0.1), look(-2.2, 0.95, 0.95, [0, 0.5, 0])]));
    writeFileSync(join(dir, `${b.id}-close.png`), sheet(3, [look(2.5, 0.5, 0.42, [0, 1.0, -L * 0.2]), look(0.7, 0.35, 0.42, [0, 1.0, L * 0.2]), look(1.2, -0.3, 0.9, [0, 0, 0], false, true), look(-0.9, 0.5, 0.3, [0, 1.0, 0], true, true), look(-2.6, 0.45, 0.3, [0, 1.0, 0], true, true), look(1.9, 0.75, 0.42, [0, 0.8, 0], true, true)]));
    writeFileSync(join(dir, `${b.id}-skin.png`), sheet(1, [enlarge({ W: SIZE, H: SIZE, image: Uint8Array.from(b.skin.pixels, (v, i) => i % 4 === 3 ? 255 : v) }, 6)]));
  }
  if (boats.length === 3) {
  // The size they have in the game: 640 x 360, a 60 degree view from a person's height, 30 m and then 15 m away.
  const row = d => enlarge(picture(640, 360, boats.map((b, i) => show(b, { most: 1, at: [[-11, 0, 0], [0, 0, 4], [12, 0, 0]][i].map((v, k) => k === 0 ? -v * d / 30 : v), yaw: [2.2, -1.2, 1.1][i] })), [0, 3, d], [0, 2.6 * d / 30, 0], 60), 2);
  writeFileSync(join(dir, 'game-30m.png'), sheet(1, [row(30)]));
  const plain = Object.entries({ harbour_rib: [[0.85, 0.75, 0.15], [0.25, 0.28, 0.32]], cormorant_trawler: [[0.7, 0.14, 0.12], [0.16, 0.45, 0.25]], tern_sloop: [[0.75, 0.13, 0.12], [0.1, 0.5, 0.5]] }).flatMap(([id, tints]) => tints.map(tint => { const b = boats.find(x => x.id === id), k = b.rig ? 19 : id.includes('trawler') ? 15 : 9; return picture(640, 360, [show(b, { most: 1, tint, yaw: 0.8 })], [0, 3, k], [0, b.rig ? 5 : 1.2, 0], 50); }));
  writeFileSync(join(dir, 'game-near.png'), sheet(2, plain));
  }
}
if (boats.some(b => b.faults.length)) { console.error('Nothing written.'); process.exit(1); }
mkdirSync(OUT, { recursive: true });
for (const b of boats) {
  writeFileSync(join(OUT, `${b.id}.json`), `${JSON.stringify(b.out).replace(/\{"name":"(\w+)","pivot"/g, '\n{"name":"$1","pivot"')}\n`);
  writeFileSync(join(OUT, `${b.id}.png`), encodePng(SIZE, SIZE, b.skin.pixels));
}
