#!/usr/bin/env node
// Makes three boats from numbers: assets/boats/<id>.json and <id>.png for the cabin motor yacht `heron_cruiser`, the rowing boat
// `otter_rowboat` and the police launch `harbour_patrol`.
//
//   node crates/oc-water/tools/make-boats-c.mjs [--preview <dir>] [--check] [--only <id>] [--holes]
//
// A boat is swept from lines that run from the stern to the bow (keel, chine, sheer, deck edge, ...), each written for the left side
// and mirrored. `strip(a, b)` skins two neighbouring lines; following one section from the keel out, up, over the gunwale, down the
// inside and across the floor keeps every face pointing outwards. The checks at the end stop the script before a bad boat is written.
// `--check` writes nothing, `--holes` lists where the back of a face shows and goes on after a failure. Frame: origin amidships on the still water, y up, +z ahead, **+x is left**. All shapes, names and
// colours are our own: no real make, badge or police insignia.
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { SIZE, C, shade, sub, add, mul, cross, dot, unit, round, Mesh, encodePng } from './boatkit.mjs';

const OUT = resolve(dirname(fileURLToPath(import.meta.url)), '../../../assets/boats');
const lerp = (a, b, t) => a + (b - a) * t, clamp = (v, a, b) => Math.min(b, Math.max(a, v));
const flip = p => [-p[0], p[1], p[2]];
/** Straight lines between the points [at, value] of a table. */
const table = (...t) => at => {
  if (at <= t[0][0]) return t[0][1];
  for (let i = 1; i < t.length; i++) if (at <= t[i][0]) return lerp(t[i - 1][1], t[i][1], (at - t[i - 1][0]) / (t[i][0] - t[i - 1][0]));
  return t.at(-1)[1];
};

// ---- skins --------------------------------------------------------------------------------------------------------------

Object.assign(C, { green: [40, 150, 84, 255], teak: [178, 128, 78, 255], teakDark: [122, 82, 48, 255], oak: [196, 146, 88, 255], oakDark: [128, 84, 46, 255], cream: [226, 212, 180, 255],
  antifoul: [112, 38, 34, 255], sand: [206, 186, 150, 255], deckGrey: [122, 128, 132, 255], port: [198, 34, 30, 32], leather: [66, 42, 28, 255], lamp: [246, 240, 214, 64], paintDark: [176, 176, 176, 128] });
const SWATCH = ['trim', 'metal', 'white', 'red', 'blue', 'amber', 'yellow', 'orange', 'grey', 'black', 'glass', 'navy', 'lamp', 'port', 'paint', 'paintDark', 'green', 'teak', 'teakDark', 'oak', 'oakDark', 'cream',
  'antifoul', 'sand', 'deckGrey', 'leather'];
const colour = c => typeof c === 'string' ? C[c] : c;
const noise = (i, j) => { const s = Math.sin(i * 127.1 + j * 311.7) * 43758.5453; return s - Math.floor(s); };

const FONT = { P: ['####.', '#...#', '#...#', '####.', '#....', '#....', '#....'], O: ['.###.', '#...#', '#...#', '#...#', '#...#', '#...#', '.###.'], L: ['#....', '#....', '#....', '#....', '#....', '#....', '#####'],
  I: ['.###.', '..#..', '..#..', '..#..', '..#..', '..#..', '.###.'], C: ['.####', '#....', '#....', '#....', '#....', '#....', '.####'], E: ['#####', '#....', '#....', '####.', '#....', '#....', '#####'],
  H: ['#...#', '#...#', '#...#', '#####', '#...#', '#...#', '#...#'], R: ['####.', '#...#', '#...#', '####.', '#.#..', '#..#.', '#...#'], N: ['#...#', '##..#', '#.#.#', '#..##', '#...#', '#...#', '#...#'],
  T: ['#####', '..#..', '..#..', '..#..', '..#..', '..#..', '..#..'] };
/** Is texel (i, j) of a word set? One letter is 5 x 7 with one free column, `k` times as large. */
const letters = (word, i, j, k = 1) => {
  const x = Math.floor(i / k), y = Math.floor(j / k), at = Math.floor(x / 6);
  return x >= 0 && y >= 0 && y < 7 && at < word.length && x % 6 < 5 && FONT[word[at]][y][x % 6] === '#';
};

/** A 128 x 128 skin of named pictures and, in the bottom rows, 4 x 4 swatches of one colour. */
class Skin {
  constructor() { this.data = new Uint8Array(SIZE * SIZE * 4).fill(255); this.regions = {}; this.stretched = new Map(); SWATCH.forEach((s, k) => { for (let y = 124; y < 128; y++) for (let x = 0; x < 4; x++) this.data.set(C[s], (y * SIZE + k * 4 + x) * 4); }); }
  /** `box` in texels; `view` turns a point into (a, b), which run over `range` to the right and up; `paint(a, b, i, j)` gives colours. */
  region(name, box, view, range, paint) {
    this.regions[name] = { box, view, range };
    const [x, y, w, h] = box, [a0, a1, b0, b1] = range;
    if (y + h > 124 || x + w > 128) throw new Error(`${name} does not fit the skin`);
    if (paint) for (let j = 0; j < h; j++) for (let i = 0; i < w; i++) this.data.set(colour(paint(lerp(a0, a1, (i + 0.5) / w), lerp(b1, b0, (j + 0.5) / h), i, j)), ((y + j) * SIZE + x + i) * 4);
  }
  uv = (_, name) => {
    const k = SWATCH.indexOf(name), r = this.regions[name];
    if (k >= 0) return () => [(k * 4 + 2) / SIZE, 126 / SIZE];
    if (!r) throw new Error(`no colour ${name}`);
    const [x, y, w, h] = r.box, [a0, a1, b0, b1] = r.range;
    return p => {
      const [a, b] = r.view(p), i = (a - a0) / (a1 - a0) * w, j = (b1 - b) / (b1 - b0) * h;
      // A corner outside the picture is pulled in, which would stretch the picture over the whole face.
      const off = Math.max(-i, i - w, -j, j - h);
      if (off > 1) this.stretched.set(name, Math.max(off, this.stretched.get(name) ?? 0));
      return [(x + clamp(i, 0.5, w - 0.5)) / SIZE, (y + clamp(j, 0.5, h - 0.5)) / SIZE];
    };
  };
}

// ---- shapes -------------------------------------------------------------------------------------------------------------

/** Skins the space between two lines of the left side and its mirror image. `sw` is a colour or (index, side) => colour. */
function strip(m, a, b, sw, from = 0, to = a.length - 1) {
  for (let i = from; i < to; i++) {
    const s = side => typeof sw === 'function' ? sw(i, side) : sw;
    for (const t of [[a[i], b[i], b[i + 1]], [a[i], b[i + 1], a[i + 1]]]) {
      if (t.every(p => p[0] === 0)) continue; // both sides meet here
      m.face(t, s(1)); m.face([...t].reverse().map(flip), s(-1));
    }
  }
}
/** Closes a section across the boat: `points` of the left side from the bottom up. */
function across(m, points, ahead, sw) {
  for (let k = 0; k + 1 < points.length; k++) {
    const q = [points[k], flip(points[k]), flip(points[k + 1]), points[k + 1]];
    m.quad(...(ahead ? [q[1], q[0], q[3], q[2]] : q), sw);
  }
}
/** Corners of a level rectangle, counter-clockwise seen from above. */
const level = (x0, x1, z0, z1, y) => [[x0, y, z0], [x0, y, z1], [x1, y, z1], [x1, y, z0]];
/** A block between a lower and an upper outline, both counter-clockwise from above. */
function block(m, low, high, sw, { top = sw, bottom = true } = {}) {
  for (let i = 0; i < low.length; i++) { const j = (i + 1) % low.length; m.quad(low[i], low[j], high[j], high[i], sw); }
  for (let i = 1; i + 1 < low.length; i++) { m.face([high[0], high[i], high[i + 1]], top); if (bottom) m.face([low[0], low[i + 1], low[i]], sw); }
}
const both = f => { f(1); f(-1); };
/** The same block on the left (side 1) or mirrored to the right (side -1). */
const sided = (points, side) => side > 0 ? points : points.map(flip).reverse();
/** A thin sheet with two sides, folded along the same corner line on both. */
const pane = (m, [a, b, c, d], sw) => { for (const t of [[a, b, c], [a, c, d]]) { m.face(t, sw); m.face([...t].reverse(), sw); } };
/** A flat ring with `n` corners around `at`, facing along `axis` (a lifebuoy, a steering wheel). */
function ring(m, at, axis, r, thick, n, sw) {
  const w = unit(axis), u = unit(cross(Math.abs(w[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0], w)), v = cross(w, u);
  const p = (i, k, d) => { const t = (i % n) / n * 2 * Math.PI; return add(add(at, mul(w, d)), add(mul(u, Math.cos(t) * k), mul(v, Math.sin(t) * k))); };
  for (let i = 0; i < n; i++) {
    const s = typeof sw === 'function' ? sw(i) : sw, q = r - thick, h = thick * 0.45;
    m.quad(p(i, q, h), p(i, r, h), p(i + 1, r, h), p(i + 1, q, h), s); m.quad(p(i, q, -h), p(i + 1, q, -h), p(i + 1, r, -h), p(i, r, -h), s);
    m.quad(p(i, r, -h), p(i + 1, r, -h), p(i + 1, r, h), p(i, r, h), s); m.quad(p(i, q, -h), p(i, q, h), p(i + 1, q, h), p(i + 1, q, -h), s);
  }
}
/** Posts and rails along a line of the left side, mirrored. */
function railing(m, foot, height, rails, r, sw, posts = () => true) {
  const up = (p, h) => add(p, [0, h, 0]);
  for (const side of [1, -1]) for (let i = 0; i < foot.length; i++) {
    const q = side > 0 ? foot : foot.map(flip);
    if (posts(i)) m.tube(add(q[i], [0, -0.03, 0]), up(q[i], height), r, r, 3, sw, false);
    if (i + 1 < foot.length) for (const h of rails) m.tube(up(q[i], h), up(q[i + 1], h), r, r, 3, sw);
  }
}
/** A screw of three blades and a rudder. */
function drive(boat, z, y, r, rudderZ, deep) {
  const p = boat.part('propeller', [0, y, z], [0, 0, 1]), rud = boat.part('rudder', [0, y, rudderZ], [0, 1, 0]);
  p.tube([0, y, z - 0.07], [0, y, z + 0.09], 0.03, 0.05, 5, 'metal');
  for (let k = 0; k < 3; k++) {
    const t = k / 3 * 2 * Math.PI + 0.5, out = [Math.cos(t), Math.sin(t), 0], side = [-Math.sin(t), Math.cos(t), 0];
    const at = (d, w, dz) => add([0, y, z + dz], add(mul(out, d), mul(side, w)));
    pane(p, [at(0.03, -0.04, 0.03), at(r * 0.75, -r * 0.42, 0.05), at(r, 0.0, 0), at(r * 0.75, r * 0.42, -0.05)], 'amber');
  }
  block(rud, level(-0.02, 0.02, rudderZ - 0.2, rudderZ + 0.06, y - deep), level(-0.025, 0.025, rudderZ - 0.24, rudderZ + 0.08, -0.02), 'trim');
}
/** A light bar as on our police car: red on the left half, blue on the right, white in the middle. */
function lightBar(m, y, z, half, deep = 0.15) {
  m.box([-half, y, z - deep], [half, y + 0.05, z + deep], 'black');
  m.box([0.12, y + 0.05, z - deep * 0.9], [half, y + 0.2, z + deep * 0.9], 'red', ['-y']); m.box([-half, y + 0.05, z - deep * 0.9], [-0.12, y + 0.2, z + deep * 0.9], 'blue', ['-y']);
  m.box([-0.12, y + 0.05, z - deep * 0.8], [0.12, y + 0.17, z + deep * 0.8], 'white', ['-y']);
}

class Boat {
  constructor(facts) { this.facts = facts; this.skin = new Skin(); this.parts = []; this.shell = 0; this.hull = this.part('hull', [0, 0, 0], [0, 1, 0]); }
  part(name, pivot, axis) { const mesh = new Mesh(this.skin.uv); this.parts.push({ name, pivot, axis: unit(axis), mesh }); return mesh; }
  /** Everything put into the hull so far is the outer shell, which must be closed below the water. */
  endShell() { this.shell = this.hull.triangles.length; }
}

/** Half width along the boat: full in the middle, `aft` of it at the stern, to nothing at the stem; a small `p` makes a fine bow. */
const plan = (u, p, aft, full = 0.42) => u >= 1 ? 0 : u < full ? lerp(aft, 1, 1 - (1 - u / full) ** 2) : 1 - ((u - full) / (1 - full)) ** p;

// ---- the cabin motor yacht ----------------------------------------------------------------------------------------------

function heron() {
  const zs = [-4.7, -3.7, -2.6, -1.7, -0.6, 0.35, 1.1, 2.0, 2.9, 3.6, 4.2, 4.75, 5.25], u = z => (z + 4.7) / 9.95, SOLE = 0.42;
  const line = (x, y, z0, z1, p, aft) => zs.map(z => [x * plan(u(z), p, aft), y(u(z)), lerp(z0, z1, u(z))]);
  const sheerY = t => 0.98 + 0.72 * t ** 1.9, knuckleY = t => 0.55 + 0.5 * t ** 2;
  const keel = line(0, t => -0.6 + 0.14 * (1 - Math.min(1, t / 0.3)) + 0.5 * clamp((t - 0.55) / 0.45, 0, 1) ** 2, -4.55, 4.0, 1, 1);
  const chine = line(1.45, t => -0.16 + 0.5 * t ** 2.4, -4.6, 4.42, 1.55, 0.93), knuckle = line(1.62, knuckleY, -4.66, 4.9, 2.0, 0.93), sheer = line(1.7, sheerY, -4.7, 5.25, 2.7, 0.94);
  const boat = new Boat({ id: 'heron_cruiser', freeboard: 0.95, name: 'Heron Cruiser', size: [3.4, 3.36, 10.5], mass: 5600, drive: 'inboard', topSpeed: 15, reverse: 3, accelTime: 6.5, turnRate: 0.5, planeSpeed: 8, thrust: [0, -0.34, -4.9],
    deckY: SOLE, deck: [[-1.08, -3.95], [-1.08, 0.2], [1.08, 0.2], [1.08, -3.95]],
    seats: [{ at: [-0.55, 1.3, -0.5], yaw: 0, pose: 'sit' }, { at: [0.55, 1.3, -0.5], yaw: 0, pose: 'sit' }, { at: [-0.6, 0.94, -4.12], yaw: 0, pose: 'sit' }, { at: [0.6, 0.94, -4.12], yaw: 0, pose: 'sit' }],
    board: [[0, 0.22, -5.0], [1.62, 1.05, -3.2], [-1.62, 1.05, -3.2]],
    float: [[-1.1, -4.3], [0, -4.3], [1.1, -4.3], [-1.25, -1.6], [0, -1.6], [1.25, -1.6], [-1.05, 1.1], [0, 1.1], [1.05, 1.1], [-0.3, 2.4], [0.3, 2.4], [0, 3.1]],
    solids: [[[-1.45, -0.5, -4.6], [1.45, SOLE, 1.1]], [[-1.1, -0.35, 1.1], [1.1, SOLE, 2.6]], [[-0.55, -0.2, 2.6], [0.55, 1.35, 3.8]], [[-0.22, 0.3, 3.8], [0.22, 1.5, 4.7]],
      [[1.12, SOLE, -4.7], [1.62, 1.08, 1.6]], [[-1.62, SOLE, -4.7], [-1.12, 1.08, 1.6]], [[-1.12, SOLE, -4.7], [1.12, 0.84, -4.0]], [[-1.12, 0.84, -4.7], [1.12, 1.1, -4.45]],
      [[-1.1, SOLE, 0.35], [1.1, 1.9, 1.6]], [[-0.95, SOLE, 1.6], [0.95, 1.8, 2.9]], [[1.08, 1.08, -1.9], [1.26, 1.7, 0.35]], [[-1.26, 1.08, -1.9], [-1.08, 1.7, 0.35]],
      [[-1.1, 2.6, -2.8], [1.1, 2.76, 0.55]], [[-1.25, 0.06, -5.25], [1.25, 0.2, -4.7]]] });
  const { skin, hull: m } = boat, deckY = z => sheerY(u(z)) - 0.05;
  const roofY = table([0.35, 1.92], [1.1, 1.92], [2.0, 1.86], [2.9, 1.74], [3.6, 1.57], [4.2, 1.44]);

  skin.region('hull', [0, 0, 128, 20], p => [p[2], p[1]], [-4.75, 5.3, -0.65, 1.1], (z, y) => y < 0.05 ? shade(C.antifoul, y < -0.25 ? 0.75 : 1) : y < 0.13 ? 'white' : shade(C.paint, 0.88));
  // Above the knuckle the picture follows the sheer, so that its lines run as sweetly as the hull's.
  skin.region('topside', [0, 20, 128, 12], p => { const t = clamp((p[2] + 4.7) / 9.95, 0, 1); return [p[2], (p[1] - knuckleY(t)) / (sheerY(t) - knuckleY(t))]; }, [-4.75, 5.3, 0, 1], (z, v, i, j) => {
    if (j === 0) return 'white';
    if (j === 11) return shade(C.paint, 0.55);
    if (j > 2 && j < 7 && z > 0.55 && z < 3.55 && (z - 0.55) % 1.02 < 0.84) return j === 3 ? 'metal' : 'glass';
    return z < -3.5 && z > -4.2 && j > 4 && j < 7 ? 'trim' : 'paint';
  });
  const plank = (z, x, i, j) => j % 3 === 2 ? 'teakDark' : shade(C.teak, 0.94 + 0.12 * noise(j, Math.floor((i + j * 5) / 9)));
  skin.region('deck', [0, 32, 128, 32], p => [p[2], p[0]], [-4.75, 5.3, -1.7, 1.7], (z, x, i, j) => {
    if (z > 4.35 && z < 4.7 && Math.abs(x) < 0.17) return 'grey';
    return plank(z, x, i, j);
  });
  // The cabin roof: dark dash under the windscreen, a sun bed, a hatch.
  skin.region('trunk', [0, 108, 64, 16], p => [p[2], p[0]], [0.35, 4.2, -1.2, 1.2], (z, x) => {
    if (z < 1.38) return shade(C.trim, 1.5);
    if (z > 1.72 && z < 2.95 && Math.abs(x) < 0.7) return Math.abs(z - 2.62) < 0.04 || Math.abs(x) < 0.07 ? shade(C.sand, 0.7) : 'sand';
    return z > 3.1 && z < 3.5 && Math.abs(x) < 0.23 ? 'glass' : 'white';
  });
  skin.region('sole', [0, 64, 60, 28], p => [p[2], p[0]], [-4.6, 0.4, -1.16, 1.16], (z, x, i, j) => (i === 24 || i === 40) && j > 6 && j < 21 || (j === 6 || j === 21) && i >= 24 && i <= 40 ? shade(C.teakDark, 0.7) : plank(z, x, i, j));
  skin.region('roof', [60, 64, 40, 28], p => [p[2], p[0]], [-2.95, 0.7, -1.2, 1.2], (z, x) => {
    if (z > -1.35 && z < 0.1 && Math.abs(x) < 0.72) return Math.abs(x) < 0.05 ? 'trim' : 'glass';
    return Math.abs(x) > 1.02 ? shade(C.white, 0.86) : 'white';
  });
  skin.region('bulkhead', [100, 64, 28, 28], p => [-p[0], p[1]], [-1.14, 1.14, SOLE, 1.97], (x, y) => {
    if (Math.abs(x) < 0.27 && y < 1.66) return Math.abs(x) > 0.2 || y > 1.58 ? 'trim' : x > 0.08 && x < 0.16 && y > 0.95 && y < 1.05 ? 'metal' : 'teakDark';
    if (y > 1.66) return y > 1.74 && x > 0.3 && x < 0.95 ? (Math.floor(x * 12) % 3 ? [60, 120, 130, 255] : 'trim') : 'trim';
    return y < 0.55 ? 'grey' : 'cream';
  });
  skin.region('side', [0, 92, 84, 16], p => [p[2], (p[1] - deckY(p[2])) / Math.max(0.05, roofY(Math.max(0.35, p[2])) - deckY(p[2]))], [-2.65, 4.25, 0, 1], (z, v) =>
    z > 0.3 && z < 3.55 && v > 0.34 && v < 0.84 - Math.max(0, z - 2.6) * 0.34 ? (Math.abs(z - 1.5) < 0.05 || Math.abs(z - 2.55) < 0.05 ? 'trim' : 'glass') : v < 0.08 ? shade(C.white, 0.75) : 'white');
  skin.region('transom', [84, 92, 44, 24], p => [-p[0], p[1]], [-1.62, 1.62, -0.5, 1.02], (x, y, i, j) => {
    if (y < 0.05) return 'antifoul';
    if (y < 0.13) return 'white';
    if (letters('HERON', i - 8, j - 2)) return 'white';
    return y > 0.93 ? 'white' : Math.abs(x) > 1.36 && y > 0.5 && y < 0.72 ? 'port' : shade(C.paint, 0.95);
  });

  // The shell: bottom, topsides in two planes and the transom.
  strip(m, keel, chine, 'hull'); strip(m, chine, knuckle, 'hull'); strip(m, knuckle, sheer, 'topside');
  across(m, [keel[0], chine[0], knuckle[0], sheer[0]], false, 'transom');
  boat.endShell();
  // Toe rail, side decks, cabin trunk ahead of the bulkhead and coaming behind it.
  const inner = sheer.map(([x, y, z]) => [Math.max(0, x - 0.08), y, z]), low = inner.map(([x, y, z]) => [x, y - 0.05, z]);
  const base = zs.map(table([0.35, 1.3], [1.1, 1.26], [2.0, 1.1], [2.9, 0.82], [3.6, 0.44], [4.2, 0])).map((x, i) => [Math.min(x, low[i][0]), low[i][1] + 0.01, zs[i]]);
  strip(m, sheer, inner, 'metal'); strip(m, inner, low, 'white'); strip(m, low, base, 'deck');
  const B = zs.indexOf(0.35), top = zs.map((z, i) => [base[i][0] * 0.9, i >= B ? Math.max(roofY(z), base[i][1]) : 0, z]);
  const ridge = top.map(([x, y, z]) => [0, y + 0.05 * Math.min(1, x), z]);
  strip(m, base, top, 'side', B); strip(m, top, ridge, 'trunk', B);
  const coaming = zs.slice(0, B + 1).map((z, i) => [z < -2 ? 1.28 : 1.17, z < -2 ? base[i][1] + 0.02 : table([-1.7, 1.42], [-0.6, 1.76], [0.35, 1.92])(z), z]);
  const lip = coaming.map(([x, y, z]) => [x - 0.11, y, z]), floor = lip.map(([, , z]) => [1.1, SOLE, Math.max(-4.56, z)]), middle = floor.map(([, y, z]) => [0, y, z]);
  strip(m, base.slice(0, B + 1), coaming, i => i < 2 ? 'white' : 'side'); strip(m, coaming, lip, i => i < 2 ? 'teak' : 'white'); strip(m, lip, floor, 'cream'); strip(m, floor, middle, 'sole');
  across(m, [floor[B], lip[B], ridge[B]], false, 'bulkhead');
  // Aft bench, platform and ladder.
  block(m, level(-1.2, 1.2, -4.6, -4.46, SOLE), level(-1.2, 1.2, -4.67, -4.5, 1.1), 'cream', { top: 'teak', bottom: false });
  block(m, level(-1.59, 1.59, -4.695, -4.6, 0.9), level(-1.6, 1.6, -4.705, -4.6, 0.99), 'white', { bottom: false });
  block(m, level(-1.12, 1.12, -4.5, -3.98, SOLE), level(-1.12, 1.12, -4.5, -3.94, 0.72), 'white', { bottom: false }); block(m, level(-1.1, 1.1, -4.5, -3.94, 0.72), level(-1.1, 1.1, -4.5, -3.96, 0.84), 'navy', { bottom: false });
  block(m, level(-1.25, 1.25, -5.25, -4.6, 0.08), level(-1.32, 1.32, -5.25, -4.6, 0.2), 'white', { top: 'teak' });
  for (const x of [0.62, 0.92]) m.tube([x, -0.35, -5.27], [x, 0.24, -5.27], 0.022, 0.022, 3, 'metal');
  for (const y of [-0.28, -0.06]) m.box([0.62, y, -5.29], [0.92, y + 0.04, -5.24], 'metal');
  // Helm chairs, wheel and throttle.
  both(s => {
    const x = s * 0.55;
    m.tube([x, SOLE, -0.5], [x, 1.08, -0.5], 0.07, 0.05, 5, 'metal', false); m.box([x - 0.25, 1.08, -0.72], [x + 0.25, 1.2, -0.22], 'cream');
    block(m, level(x - 0.24, x + 0.24, -0.82, -0.7, 1.12), level(x - 0.2, x + 0.2, -0.9, -0.81, 1.72), 'cream');
  });
  ring(m, [-0.55, 1.6, 0.16], [0, 0.45, -1], 0.21, 0.05, 8, 'black'); m.tube([-0.55, 1.6, 0.16], [-0.55, 1.5, 0.36], 0.04, 0.04, 4, 'metal'); m.box([-0.95, 1.5, 0.2], [-0.86, 1.66, 0.36], 'metal');
  // Windscreen: three panes in front, one long one on each side.
  const glass = boat.part('glass', [0, 1.9, 0.8], [0, 1, 0]), A = [0.7, 1.95, 1.25], Bp = [1.1, 1.92, 0.62], At = [0.66, 2.62, 0.42], Bt = [1.04, 2.62, -0.05], D = [1.1, 1.72, -0.75], Dt = [1.05, 2.62, -1.05];
  pane(glass, [flip(A), A, At, flip(At)], 'glass');
  both(s => {
    const f = p => s > 0 ? p : flip(p);
    pane(glass, [A, Bp, Bt, At].map(f), 'glass'); pane(glass, [Bp, D, Dt, Bt].map(f), 'glass');
    for (const [a, b] of [[A, At], [Bp, Bt], [D, Dt]]) m.tube(add(f(a), [0, -0.05, 0]), f(b), 0.036, 0.036, 4, 'white', false);
    // The swept arch that carries the hard top.
    block(m, sided(level(1.05, 1.18, -2.25, -1.35, 1.36), s), sided(level(0.97, 1.08, -2.85, -2.05, 2.64), s), 'white', { bottom: false });
  });
  // The hard top.
  const rz = [-2.95, -2.2, -0.9, 0.2, 0.72], rx = [1.02, 1.15, 1.2, 1.1, 0.72], edge = rz.map((z, i) => [rx[i], 2.6, z]), brow = rz.map((z, i) => [rx[i], 2.69, z]), crown = rz.map(z => [0, 2.77, z]), under = rz.map(z => [0, 2.6, z]);
  strip(m, under, edge, 'cream'); strip(m, edge, brow, 'paint'); strip(m, brow, crown, 'roof');
  across(m, [edge[0], brow[0], crown[0]], false, 'paint'); across(m, [edge[4], brow[4], crown[4]], true, 'paint');
  // Mast, dome, lamps and aerials.
  block(m, level(-0.3, 0.3, -2.35, -1.85, 2.72), level(-0.2, 0.2, -2.65, -2.3, 3.02), 'white', { bottom: false });
  m.tube([0, 3.02, -2.47], [0, 3.1, -2.47], 0.24, 0.27, 8, 'white'); m.tube([0, 3.1, -2.47], [0, 3.26, -2.47], 0.27, 0.16, 8, 'white');
  m.tube([0, 3.2, -2.47], [0, 3.52, -2.47], 0.02, 0.02, 3, 'metal'); m.box([-0.045, 3.5, -2.52], [0.045, 3.6, -2.42], 'lamp');
  for (const x of [-0.95, 0.95]) m.tube([x, 2.66, -2.3], [x, 4.0, -2.75], 0.022, 0.014, 3, 'white');
  m.box([1.13, 2.6, -0.2], [1.23, 2.7, 0.02], 'port'); m.box([-1.23, 2.6, -0.2], [-1.13, 2.7, 0.02], 'green');
  // Bow rail, anchor and windlass; a pennant in the boat's own colour.
  const foot = inner.slice(B).map(([x, y, z]) => [Math.max(0, x - 0.03), y, z - 0.06]);
  foot[0][1] -= 0.02;
  railing(m, foot, 0.62, [0.62, 0.33], 0.024, 'metal', i => i > 0 && i !== 5);
  m.tube([foot[0][0], foot[0][1], foot[0][2] - 0.5], add(foot[0], [0, 0.62, 0]), 0.024, 0.024, 3, 'metal');
  m.box([-0.12, 1.5, 4.35], [0.12, 1.66, 4.62], 'metal', ['-y']); block(m, level(-0.05, 0.05, 4.7, 5.36, 1.58), level(-0.05, 0.05, 4.7, 5.4, 1.68), 'metal'); block(m, level(-0.16, 0.16, 5.22, 5.34, 1.28), level(-0.05, 0.05, 5.27, 5.36, 1.6), 'grey');
  m.tube([-1.2, 1.0, -4.55], [-1.2, 2.0, -4.95], 0.022, 0.018, 3, 'teak'); pane(m, [[-1.2, 1.94, -4.94], [-1.2, 1.56, -4.79], [-1.12, 1.5, -5.4], [-1.12, 1.82, -5.46]], 'paint');
  both(s => { for (const z of [-4.3, 0.9, 3.4]) { const x = s * (1.7 * plan(u(z), 2.7, 0.94) - 0.16), y = sheerY(u(z)) - 0.05; m.box([x - 0.035, y, z - 0.12], [x + 0.035, y + 0.09, z + 0.12], 'metal', ['-y']); } });
  drive(boat, -4.86, -0.33, 0.25, -5.06, 0.26);
  return boat;
}

// ---- the rowing boat ----------------------------------------------------------------------------------------------------

function otter() {
  const zs = [-2.1, -1.6, -1.0, -0.4, 0.2, 0.8, 1.3, 1.7, 1.95, 2.15], u = z => (z + 2.1) / 4.25, FLOOR = 0.04, N = zs.length - 1;
  const sheerY = t => 0.42 + 0.3 * Math.max(0, (t - 0.42) / 0.58) ** 1.9 + 0.1 * Math.max(0, 1 - t / 0.42) ** 1.7;
  const keelY = t => -0.2 + 0.07 * Math.max(0, 1 - t / 0.3) ** 2 + 0.2 * Math.max(0, (t - 0.68) / 0.32) ** 2;
  // Sections by five points from the keel to the sheer: round amidships, wineglass at the transom, a sharp V at the bow.
  const shape = (t, k) => {
    const mid = [[0, 0], [0.46, 0.08], [0.78, 0.27], [0.94, 0.58], [1, 1]][k], stern = [[0, 0], [0.34, 0.2], [0.7, 0.42], [0.94, 0.68], [1, 1]][k], bow = [[0, 0], [0.24, 0.24], [0.5, 0.48], [0.76, 0.74], [1, 1]][k];
    const a = clamp(1 - t / 0.3, 0, 1), f = clamp((t - 0.5) / 0.45, 0, 1);
    return [0, 1].map(q => lerp(lerp(mid[q], stern[q], a), bow[q], f));
  };
  const rows = [0, 1, 2, 3, 4].map(k => zs.map(z => {
    const t = u(z), [g, h] = shape(t, k), y = lerp(keelY(t), sheerY(t) - 0.05, h);
    return [0.75 * plan(t, 2.0, 0.62, 0.46) * g, y, lerp(lerp(-1.93, 1.8, t), z, h ** 0.8)];
  }));
  /** Half width inside the planks at height y, station i. */
  const inside = (i, y) => { for (let k = 0; k < 4; k++) { const [a, b] = [rows[k][i], rows[k + 1][i]]; if (y <= b[1]) return Math.max(0, lerp(a[0], b[0], clamp((y - a[1]) / (b[1] - a[1]), 0, 1)) - 0.035); } return rows[4][i][0] - 0.035; };
  const insideAt = (z, y) => { const i = clamp(zs.findIndex(v => v > z), 1, N) - 1, t = (z - zs[i]) / (zs[i + 1] - zs[i]); return lerp(inside(i, y), inside(i + 1, y), t); };
  const boat = new Boat({ id: 'otter_rowboat', freeboard: 0.34, name: 'Otter Rowing Boat', size: [1.57, 0.92, 4.25], mass: 110, drive: 'oars', topSpeed: 2.6, reverse: 1.2, accelTime: 2.2, turnRate: 0.9, planeSpeed: null, thrust: [0, 0, -0.22],
    deckY: FLOOR, deck: [[-0.3, -1.5], [-0.5, -0.7], [-0.5, 0.3], [-0.24, 1.1], [0.24, 1.1], [0.5, 0.3], [0.5, -0.7], [0.3, -1.5]],
    seats: [{ at: [0, 0.37, 0.18], yaw: Math.PI, pose: 'row' }, { at: [0, 0.37, -1.38], yaw: 0, pose: 'sit' }, { at: [0, 0.39, 1.02], yaw: Math.PI, pose: 'sit' }],
    board: [[0.78, 0.45, -0.7], [-0.78, 0.45, -0.7], [0, 0.5, -2.15]],
    float: [[-0.22, -1.7], [0.22, -1.7], [-0.42, -0.9], [0, -0.9], [0.42, -0.9], [-0.45, 0.2], [0, 0.2], [0.45, 0.2], [-0.15, 1.0], [0.15, 1.0], [0, 1.4]],
    solids: [[[-0.55, -0.18, -1.7], [0.55, FLOOR, 1.0]], [[-0.25, -0.1, 1.0], [0.25, FLOOR, 1.6]], [[0.62, FLOOR, -1.0], [0.77, 0.43, 0.7]], [[-0.77, FLOOR, -1.0], [-0.62, 0.43, 0.7]], [[0.45, FLOOR, -2.0], [0.66, 0.46, -1.0]], [[-0.66, FLOOR, -2.0], [-0.45, 0.46, -1.0]],
      [[0.36, FLOOR, 0.7], [0.62, 0.5, 1.3]], [[-0.62, FLOOR, 0.7], [-0.36, 0.5, 1.3]], [[-0.3, FLOOR, 1.3], [0.3, 0.58, 1.8]], [[-0.45, FLOOR, -2.12], [0.45, 0.5, -1.98]]] });
  const { skin, hull: m } = boat;
  const wood = (c, i, j) => shade(C[c], 0.9 + 0.16 * noise(j * 3 + 1, Math.floor((i + j * 11) / 7)));
  // One picture for a plank: a shadow line under the next plank, a light lower edge, butt joints and rivets.
  const height = (l, z) => table(...l.map(p => [p[2], p[1]]))(z), plankView = k => p => { const y0 = height(k ? lap[k] : rows[0], p[2]), y1 = height(rows[k + 1], p[2]); return [p[2], (p[1] - y0) / (y1 - y0)]; };
  for (let k = 0; k < 4; k++) skin.region(`plank${k}`, [0, k * 8, 128, 8], plankView(k), [-2.15, 2.2, 0, 1], (z, v, i, j) => {
    if (k === 3) return j === 0 ? 'oakDark' : j === 7 ? shade(C.oak, 1.12) : wood('oak', i, j);
    const c = shade(k === 0 ? C.paintDark : C.paint, [0.8, 0.9, 1][k]);
    return j <= 1 ? shade(c, 0.5) : j === 7 ? shade(c, 1.1) : i === [40, 88, 60][k] ? shade(c, 0.7) : i % 8 === 4 && j === 3 ? shade(c, 0.82) : c;
  });
  skin.region('lining', [0, 32, 128, 16], p => [p[2], (p[1] - FLOOR) / (sheerY(clamp(u(p[2]), 0, 1)) - FLOOR)], [-2.15, 2.2, 0, 1], (z, v, i, j) => j % 5 === 4 ? 'oakDark' : wood('oak', i, j));
  skin.region('floor', [0, 48, 96, 24], p => [p[2], p[0]], [-2.1, 1.75, -0.68, 0.68], (z, x, i, j) => j % 4 === 3 || i % 24 === 11 ? shade(C.oakDark, 0.72) : shade(wood('oakDark', i, j), 1.12));
  skin.region('transom', [0, 84, 44, 30], p => [-p[0], p[1]], [-0.47, 0.47, -0.22, 0.5], (x, y, i, j) => letters('OTTER', i - 8, j - 4) ? 'cream' : j % 10 === 1 ? 'leather' : shade(wood('oakDark', i, j), 0.95));
  skin.region('seat', [0, 72, 48, 8], p => [p[0], p[2]], [-0.7, 0.7, 0.05, 0.33], (x, z, i, j) => j === 4 ? 'oakDark' : shade(wood('oak', i, j), 1.1));
  skin.region('seatBow', [0, 72, 48, 8], p => [p[0], p[2]], [-0.7, 0.7, 0.9, 1.16]); skin.region('seatStern', [0, 72, 48, 8], p => [p[0], p[2]], [-0.7, 0.7, -2.0, -1.24]);

  // The shell, plank over plank: each laps outside the one below it.
  const lap = rows.map(r => r.map(([x, y, z]) => [x + 0.02 * Math.min(1, x / 0.12), y - 0.016 * Math.min(1, x / 0.12), z]));
  for (let k = 0; k < 4; k++) { strip(m, k ? lap[k] : rows[0], rows[k + 1], `plank${k}`); if (k < 3) strip(m, rows[k + 1], lap[k + 1], 'trim'); }
  across(m, [rows[0][0], rows[1][0], lap[1][0], rows[2][0], lap[2][0], rows[3][0], lap[3][0], rows[4][0]], false, 'transom');
  boat.endShell();
  // Gunwale, lining and floor boards; ahead of station F the breasthook closes the bow.
  const F = 7, out = 0.04, gun = rows[4].map(([x, y, z], i) => i < N ? [x + out * Math.min(1, x / 0.1), y, z] : [0, y, z + out]), rail = gun.map(([x, y, z]) => [x, y + 0.05, z]);
  const cap = rows[4].map(([x, y, z]) => [Math.max(0, x - 0.05), y + 0.05, z]), inz = i => i === 0 ? 0.04 : 0;
  const mid = zs.map((z, i) => [inside(i, 0.24), 0.24, lerp(rows[0][i][2], z, 0.8) + inz(i)]), edge = zs.map((z, i) => [inside(i, FLOOR), FLOOR, lerp(rows[0][i][2], z, 0.55) + inz(i)]), centre = edge.map(([, y, z]) => [0, y, z]), ridge = cap.map(([, y, z]) => [0, y, z]);
  const inCap = cap.map((p, i) => i ? p : p.map((v, k) => lerp(v, cap[1][k], 0.08)));
  strip(m, rows[4], gun, 'leather'); strip(m, gun, rail, 'oak'); strip(m, rail, cap, 'oak'); strip(m, inCap, mid, 'lining', 0, F); strip(m, mid, edge, 'lining', 0, F); strip(m, edge, centre, 'floor', 0, F);
  strip(m, cap, ridge, 'oak', F); across(m, [edge[F], mid[F], cap[F]], false, 'oakDark'); across(m, [edge[0], mid[0], inCap[0]], true, 'oakDark');
  block(m, level(-0.515, 0.515, -2.15, -2.03, cap[0][1] - 0.056), level(-0.5, 0.5, -2.15, -2.03, cap[0][1] + 0.035), 'oak');
  // Stem post and skeg.
  block(m, level(-0.025, 0.025, 1.72, 1.85, -0.06), level(-0.035, 0.035, 2.08, 2.23, 0.78), 'oakDark'); block(m, level(-0.02, 0.02, -1.98, -1.8, -0.24), level(-0.03, 0.03, -2.02, -1.0, -0.12), 'oakDark');
  // Ribs: three faces on each of two lengths.
  for (const z of [-1.0, -0.7, -0.4, 0.5, 0.8]) {
    const on = l => { const i = l.findIndex(p => p[2] > z) - 1, t = (z - l[i][2]) / (l[i + 1][2] - l[i][2]); return [lerp(l[i][0], l[i + 1][0], t) + 0.004, lerp(l[i][1], l[i + 1][1], t)]; };
    const path = [on(inCap), on(mid), on(edge)];
    both(s => { for (let k = 0; k < 2; k++) {
      const [a, b] = [path[k], path[k + 1]], f = p => s > 0 ? p : flip(p), q = (c, d, w) => f([c[0] - d, c[1], z + w]), w = 0.028, d = 0.035;
      const faces = [[q(a, d, -w), q(b, d, -w), q(b, d, w), q(a, d, w)], [q(a, 0, w), q(a, d, w), q(b, d, w), q(b, 0, w)], [q(a, 0, -w), q(b, 0, -w), q(b, d, -w), q(a, d, -w)]];
      if (!k) faces.push([q(a, d, -w), q(a, d, w), q(a, 0, w), q(a, 0, -w)]);
      for (const g of faces) m.quad(...(s > 0 ? g : [...g].reverse()), 'oakDark');
    } });
  }
  // Thwarts, stern sheets and a foot rest.
  const thwart = (z0, z1, y, top, less = -0.015) => { const x = z => insideAt(z, y) - less; block(m, [[-x(z0), y - 0.04, z0], [-x(z1), y - 0.04, z1], [x(z1), y - 0.04, z1], [x(z0), y - 0.04, z0]], [[-x(z0), y, z0], [-x(z1), y, z1], [x(z1), y, z1], [x(z0), y, z0]], 'oakDark', { top }); };
  thwart(0.05, 0.33, 0.27, 'seat'); thwart(0.9, 1.16, 0.29, 'seatBow', 0.018); thwart(-2.0, -1.24, 0.27, 'seatStern');
  m.box([-0.4, FLOOR, -0.62], [0.4, 0.13, -0.56], 'oakDark', ['-y']); m.tube([0, FLOOR, 0.19], [0, 0.24, 0.19], 0.035, 0.035, 4, 'oakDark', false);
  // Rowlocks, mooring line, ring and bailer.
  const lock = [0.785, sheerY(u(-0.22)) + 0.075, -0.22];
  both(s => {
    const x = s * (lock[0] - 0.025), y = lock[1];
    m.box([x - 0.045, y - 0.085, lock[2] - 0.12], [x + 0.045, y - 0.045, lock[2] + 0.12], 'oakDark');
    for (const d of [-0.05, 0.05]) m.box([x - 0.02, y - 0.045, lock[2] + d - 0.014], [x + 0.02, y + 0.055, lock[2] + d + 0.014], 'metal', ['-y']);
  });
  ring(m, [0, cap[8][1] + 0.03, 1.83], [0, 1, 0], 0.11, 0.045, 7, 'cream'); m.tube([0.0, cap[8][1] + 0.03, 1.92], [0, 0.68, 2.16], 0.016, 0.016, 3, 'cream', false);
  m.tube([0.24, FLOOR, -0.98], [0.24, 0.25, -0.98], 0.085, 0.11, 7, 'metal'); m.tube([0.24, 0.251, -0.98], [0.24, 0.252, -0.98], 0.09, 0.09, 7, 'trim');
  // The oars, level in the rowlocks with the blades just clear of the water.
  both(s => {
    const o = boat.part(s > 0 ? 'oar_left' : 'oar_right', [s * lock[0], lock[1], lock[2]], [0, 1, 0]), at = d => [s * (lock[0] + d), lock[1] + 0.012 - d * 0.225, lock[2]];
    o.tube(at(-0.68), at(-0.5), 0.02, 0.02, 5, 'leather'); o.tube(at(-0.5), at(1.32), 0.03, 0.022, 5, 'oak'); o.tube(at(-0.1), at(0.12), 0.038, 0.038, 5, 'leather');
    const [a, b, c] = [at(1.22), at(1.4), at(1.8)], cut = (p, h, w) => s > 0 ? [[p[0], p[1] - h, p[2] - w], [p[0], p[1] - h, p[2] + w], [p[0], p[1] + h, p[2] + w], [p[0], p[1] + h, p[2] - w]] : [[p[0], p[1] - h, p[2] + w], [p[0], p[1] - h, p[2] - w], [p[0], p[1] + h, p[2] - w], [p[0], p[1] + h, p[2] + w]];
    const [ra, rb, rc] = [cut(a, 0.022, 0.02), cut(b, 0.075, 0.016), cut(c, 0.09, 0.012)];
    for (const [p, q, sw] of [[ra, rb, 'oak'], [rb, rc, 'paint']]) for (let k = 0; k < 4; k++) { const j = (k + 1) % 4; o.quad(p[j], p[k], q[k], q[j], sw); }
    o.quad(...[...rc].reverse(), 'paint');
  });
  return boat;
}

// ---- the police launch --------------------------------------------------------------------------------------------------

function patrol() {
  const zs = [-4.2, -3.2, -2.2, -1.2, -0.2, 0.6, 1.5, 2.2, 2.85, 3.4, 3.85, 4.2], u = z => (z + 4.2) / 8.4, SOLE = 0.3, N = zs.length - 1;
  const sheerY = t => 0.95 + 0.55 * t ** 2.3;
  const line = (x, y, z0, z1, p, aft) => zs.map(z => [x * plan(u(z), p, aft), y(u(z)), lerp(z0, z1, u(z))]);
  const keel = line(0, t => -0.52 + 0.1 * (1 - Math.min(1, t / 0.3)) + 0.46 * clamp((t - 0.55) / 0.45, 0, 1) ** 2, -4.1, 3.2, 1, 1), chine = line(1.2, t => -0.06 + 0.45 * t ** 2.4, -4.14, 3.62, 2.0, 0.95), sheer = line(1.36, sheerY, -4.2, 4.2, 2.7, 0.95);
  const boat = new Boat({ id: 'harbour_patrol', freeboard: 0.62, name: 'Harbour Patrol', size: [2.9, 2.96, 8.6], mass: 3000, drive: 'inboard', topSpeed: 21, reverse: 4, accelTime: 4.2, turnRate: 0.75, planeSpeed: 7.5, thrust: [0, -0.3, -4.35],
    deckY: SOLE, deck: [[-1.08, -3.95], [-1.08, -0.95], [-0.8, -0.7], [-0.8, 1.05], [0.8, 1.05], [0.8, -0.7], [1.08, -0.95], [1.08, -3.95]],
    seats: [{ at: [-0.4, SOLE, 0.68], yaw: 0, pose: 'stand' }, { at: [0.4, SOLE, 0.55], yaw: 0, pose: 'stand' }, { at: [0.3, 0.88, -2.35], yaw: 0, pose: 'sit' }, { at: [-0.3, 0.88, -2.35], yaw: 0, pose: 'sit' }],
    board: [[0, 0.24, -4.42], [1.35, 1.0, -2.4], [-1.35, 1.0, -2.4]],
    float: [[-0.95, -3.8], [0, -3.8], [0.95, -3.8], [-1.05, -1.4], [0, -1.4], [1.05, -1.4], [-0.7, 0.9], [0, 0.9], [0.7, 0.9], [-0.25, 2.0], [0.25, 2.0], [0, 2.6]],
    solids: [[[-1.2, -0.45, -4.1], [1.2, SOLE, 1.2]], [[-0.95, -0.3, 1.2], [0.95, SOLE, 2.1]], [[-1.2, SOLE, 1.5], [1.2, 0.98, 2.1]], [[-0.85, -0.1, 2.1], [0.85, 1.1, 2.85]], [[-0.42, 0.1, 2.85], [0.42, 1.3, 3.7]],
      [[1.14, SOLE, -4.2], [1.42, 0.88, 1.5]], [[-1.42, SOLE, -4.2], [-1.14, 0.88, 1.5]], [[-1.14, SOLE, -4.2], [1.14, 0.88, -4.02]], [[-0.55, SOLE, -3.1], [0.55, 0.78, -2.1]],
      [[0.86, SOLE, -0.8], [0.97, 2.4, 1.6]], [[-0.97, SOLE, -0.8], [-0.86, 2.4, 1.6]], [[-0.86, SOLE, 1.15], [0.86, 2.4, 1.6]], [[-0.97, 2.18, -0.95], [0.97, 2.42, 1.95]], [[-0.9, 0.1, -4.6], [0.9, 0.22, -4.2]]] });
  const { skin, hull: m } = boat;
  const checks = (i, j) => (Math.floor(i / 3) + Math.floor(j / 3)) % 2 ? 'navy' : [120, 176, 226, 255];
  skin.region('hull', [0, 0, 128, 24], p => [p[2], p[1]], [-4.3, 4.35, -0.55, 1.5], (z, y) => {
    if (y < 0.0) return shade(C.antifoul, 0.8);
    if (y < 0.08) return 'white';
    // Three slanted stripes at the bow, our own livery.
    const s = z - y * 0.55;
    if (s > 0.55 && s < 0.95 || s > 1.55 && s < 1.7) return 'white';
    if (s >= 0.95 && s < 1.4) return [120, 176, 226, 255];
    return 'navy';
  });
  // The word on the sides and the roof is drawn in double size, so that it survives being shrunk.
  const word = (i, j, x, y) => letters('POLICE', i - x, j - y, 2);
  const text = [0, 24, 86, 24], T0 = -3.44, T1 = -0.2, textY = [-0.08, 1.06];
  skin.region('textLeft', text, p => [-p[2], p[1]], [-T1, -T0, ...textY], (z, y, i, j) => word(i, j, 7, 7) ? [240, 242, 238, 255] : j > 21 ? 'white' : 'navy');
  skin.region('textRight', text, p => [p[2], p[1]], [T0, T1, ...textY]);
  skin.region('transom', [86, 24, 42, 24], p => [-p[0], p[1]], [-1.3, 1.3, -0.44, 1.0], (x, y, i, j) => y < 0 ? 'antifoul' : letters('POLICE', i - 4, j - 5) ? [240, 242, 238, 255] : (i < 3 || i > 39) && j > 4 && j < 10 ? 'port' : 'navy');
  skin.region('roof', [0, 48, 76, 42], p => [-p[0], p[2]], [-1.0, 1.0, -0.95, 1.95], (x, z, i, j) => word(i, j, 3, 23) ? 'navy' : Math.abs(x) > 0.95 || z < -0.88 ? shade(C.white, 0.8) : 'white');
  skin.region('house', [76, 48, 52, 22], p => [p[2], p[1]], [-0.85, 1.75, 0.3, 1.5], (z, y, i, j) => j >= 4 && j < 10 ? checks(i, j - 4) : Math.abs(z + 0.75) < 0.04 ? 'grey' : 'white');
  skin.region('houseFront', [76, 70, 52, 20], p => [p[0], p[1]], [-0.97, 0.97, 0.3, 1.5], (x, y, i, j) => j >= 4 && j < 10 ? checks(i, j - 4) : 'white');
  skin.region('deck', [0, 90, 128, 20], p => [p[2], p[0]], [-4.3, 4.35, -1.36, 1.36], (z, x, i, j) => {
    if (z > 2.0 && z < 2.75 && Math.abs(x) < 0.4) return Math.abs(x) > 0.3 || z < 2.1 || z > 2.65 ? 'trim' : 'grey';
    if (z < -0.8 && z > -4 && (i % 22 === 6 || j === 4 || j === 15)) return shade(C.deckGrey, 0.72);
    return shade(C.deckGrey, 0.92 + 0.16 * noise(i, j));
  });
  skin.region('dash', [0, 110, 40, 14], p => [-p[0], p[1]], [-0.86, 0.86, 0.95, 1.42], (x, y, i, j) => j > 1 && j < 8 && (i > 4 && i < 13 || i > 24 && i < 35) ? (noise(i, j) > 0.72 ? [120, 220, 170, 255] : [34, 84, 92, 255]) : i > 14 && i < 23 && j % 3 === 1 && i % 2 ? 'amber' : 'black');

  // The shell; the word sits on the flat run of the topsides between stations 1 and 4.
  const P0 = zs.indexOf(-3.2), P1 = zs.indexOf(-0.2);
  strip(m, keel, chine, 'hull'); strip(m, chine, sheer, (i, s) => i >= P0 && i < P1 ? s > 0 ? 'textLeft' : 'textRight' : 'hull'); across(m, [keel[0], chine[0], sheer[0]], false, 'transom');
  boat.endShell();
  // A fat rubber fender all round the sheer.
  const swell = (dx, dy) => sheer.map(([x, y, z], i) => [i < N ? x + dx * Math.min(1, x / 0.25) : 0, y + dy, z + (i < N ? dx * 0.9 * clamp((u(zs[i]) - 0.6) / 0.4, 0, 1) : dx * 1.1)]);
  const f0 = sheer.map((p, i) => p.map((v, k) => Math.max(k ? -9 : 0, lerp(v, chine[i][k], 0.2 / (p[1] - chine[i][1])) - (k ? 0 : 0.005)))), f1 = swell(0.09, -0.16), f2 = swell(0.09, -0.02), f3 = swell(-0.02, 0.05), inner = sheer.map(([x, y, z]) => [Math.max(0, x - 0.1), y + 0.05, z]);
  strip(m, f0, f1, 'black'); strip(m, f1, f2, 'trim'); strip(m, f2, f3, 'black'); strip(m, f3, inner, 'black');
  for (const [a, b] of [[f0, f1], [f1, f2], [f2, f3]]) both(s => m.face((s > 0 ? [a[0], [sheer[0][0] - 0.1, sheer[0][1] - 0.08, -4.2], b[0]] : [flip(a[0]), flip(b[0]), [-sheer[0][0] + 0.1, sheer[0][1] - 0.08, -4.2]]), 'black'));
  m.box([-1.3, 0.83, -4.29], [1.3, 1.0, -4.1], 'black'); m.box([-1.14, SOLE, -4.16], [1.14, 0.9, -4.08], 'grey', ['-z', '-y']);
  // Side decks and foredeck, the well aft and the wheelhouse floor.
  const W = zs.indexOf(1.5), low = inner.map(([x, y, z]) => [x, y - 0.09, z]), house = low.map(([x, y, z]) => [Math.min(x, z < -0.8 ? 1.16 : z < 1.6 ? 0.9 : 0), y + 0.01, z]);
  const E = zs.indexOf(-1.2), cut = (l, z) => { const i = zs.findIndex(v => v > z) - 1, t = (z - zs[i]) / (zs[i + 1] - zs[i]); return l[i].map((v, k) => lerp(v, l[i + 1][k], t)); };
  strip(m, inner, low, 'grey');
  const cuts = [...zs.slice(0, E + 1), -0.8, ...zs.slice(E + 1, W + 1), 1.6].map(z => zs.includes(z) ? low[zs.indexOf(z)] : cut(low, z)), shelf = cuts.map(([x, y, z]) => [z < -0.85 ? 1.14 : 0.9, y, z]);
  strip(m, cuts, shelf, 'deck');
  const J = E + 1, step = [[1.14, shelf[J][1], -0.8]];
  const well = [...shelf.slice(0, J), step[0]], wellFoot = well.map(([, , z]) => [1.12, SOLE, Math.max(-4.08, z)]);
  shelf[J - 1][0] = 1.14; strip(m, well, wellFoot, 'grey'); strip(m, wellFoot, wellFoot.map(([, y, z]) => [0, y, z]), 'deck');
  both(s => { m.quad(...sided([[0.94, SOLE, -0.8], [0.94, step[0][1], -0.8], [1.14, step[0][1], -0.8], [1.13, SOLE, -0.8]], s), 'white'); m.face(sided([[0.9, step[0][1], -0.8], [1.14, step[0][1], -0.8], shelf[J - 1]], s), 'deck'); });
  m.quad([-0.88, SOLE, -0.8], [-0.78, SOLE, 1.5], [0.78, SOLE, 1.5], [0.88, SOLE, -0.8], 'deck');
  const fore = [cut(low, 1.6), ...low.slice(W + 1)]; strip(m, fore, fore.map(([, y, z]) => [0, y + 0.03, z]), 'deck');
  // Wheelhouse: solid up to the sill, then posts and glass; the front leans forward. Open behind.
  const SILL = 1.46, HEAD = 2.18, lean = 0.3;
  both(s => {
    block(m, sided([[0.84, SOLE, -0.8], [0.7, SOLE, 1.6], [0.81, SOLE, 1.6], [0.95, SOLE, -0.8]], s), sided(level(0.83, 0.94, -0.8, 1.68, SILL), s), 'house', { top: 'white', bottom: false });
    const post = (z0, z1, w, d) => block(m, sided(level(0.84, 0.94, z0, z0 + w, SILL - 0.01), s), sided(level(0.81, 0.91, z1, z1 + d, HEAD + 0.01), s), 'white', { bottom: false });
    post(-0.8, -0.8, 0.14, 0.24); post(0.42, 0.5, 0.09, 0.09); post(1.57, 1.68 + lean - 0.12, 0.11, 0.11);
    m.tube([s * 0.31, SILL - 0.02, 1.66], [s * 0.31, HEAD + 0.02, 1.66 + lean], 0.035, 0.035, 4, 'white', false);
    ring(m, [s * 1.0, 1.0, -0.52], [1, 0, 0], 0.24, 0.085, 8, i => i % 2 ? 'white' : 'orange');
    m.tube([s * 1.0, 0.95, -0.72], [s * 1.0, 2.1, -0.78], 0.022, 0.022, 3, 'metal', false);
  });
  block(m, level(-0.76, 0.76, 1.5, 1.6, SOLE), level(-0.9, 0.9, 1.55, 1.68, SILL), 'houseFront', { top: 'white', bottom: false });
  const glass = boat.part('glass', [0, SILL, 0.5], [0, 1, 0]);
  both(s => { for (const [a, b, c, d] of [[-0.66, 0.42, 0.5, -0.56], [0.51, 1.58, 1.58 + lean, 0.59]]) pane(glass, [[s * 0.89, SILL, a], [s * 0.89, SILL, b], [s * 0.86, HEAD, c], [s * 0.86, HEAD, d]], 'glass'); });
  for (const [a, b] of [[-0.86, -0.31], [-0.31, 0.31], [0.31, 0.86]]) pane(glass, [[a, SILL, 1.63], [b, SILL, 1.63], [b, HEAD, 1.63 + lean], [a, HEAD, 1.63 + lean]], 'glass');
  block(m, level(-0.97, 0.97, -0.95, 2.02, HEAD), level(-1.0, 1.0, -0.95, 2.1, HEAD + 0.13), 'navy'); block(m, level(-1.0, 1.0, -0.95, 2.1, HEAD + 0.13), level(-0.93, 0.93, -0.92, 1.95, HEAD + 0.24), 'white', { top: 'roof', bottom: false });
  // Dash and wheel.
  block(m, level(-0.76, 0.76, 1.2, 1.55, SOLE), level(-0.84, 0.84, 1.1, 1.55, 0.95), 'white', { bottom: false }); block(m, level(-0.84, 0.84, 1.1, 1.55, 0.95), level(-0.84, 0.84, 1.28, 1.55, 1.4), 'dash', { top: 'black', bottom: false });
  ring(m, [-0.4, 1.22, 1.05], [0, 0.4, -1], 0.2, 0.05, 8, 'black'); m.tube([-0.4, 1.22, 1.05], [-0.4, 1.12, 1.25], 0.035, 0.035, 4, 'metal');
  // On the roof: light bar, search lamp, mast with a turning radar.
  const R = HEAD + 0.24;
  lightBar(m, R, 1.15, 0.8); m.tube([0, R, 1.72], [0, R + 0.12, 1.72], 0.05, 0.05, 5, 'black', false); m.tube([0, R + 0.2, 1.6], [0, R + 0.2, 1.84], 0.09, 0.13, 7, 'black'); m.tube([0, R + 0.2, 1.841], [0, R + 0.2, 1.85], 0.105, 0.105, 7, 'lamp');
  both(s => m.tube([s * 0.42, R - 0.02, -0.72], [s * 0.12, R + 0.62, -0.84], 0.035, 0.03, 4, 'white', false));
  m.box([-0.2, R + 0.58, -0.96], [0.2, R + 0.64, -0.72], 'white'); m.tube([0, R + 0.64, -0.84], [0, R + 0.74, -0.84], 0.08, 0.07, 6, 'grey');
  boat.part('radar', [0, R + 0.8, -0.84], [0, 1, 0]).box([-0.6, R + 0.74, -0.91], [0.6, R + 0.87, -0.77], 'white');
  m.tube([0, R + 0.6, -0.95], [0, R + 1.12, -0.95], 0.022, 0.022, 3, 'metal'); m.box([-0.05, R + 1.1, -1.0], [0.05, R + 1.21, -0.9], 'lamp');
  m.tube([0.86, R - 0.04, -0.8], [0.86, R + 1.35, -1.15], 0.022, 0.012, 3, 'black');
  m.box([0.99, HEAD, 1.2], [1.07, HEAD + 0.1, 1.42], 'port'); m.box([-1.07, HEAD, 1.2], [-0.99, HEAD + 0.1, 1.42], 'green');
  // Aft: engine box with a bench, towing post, platform; rails ahead.
  m.box([-0.55, SOLE, -3.1], [0.55, 0.68, -2.1], 'white', ['-y']); m.box([-0.55, 0.68, -2.75], [0.55, 0.78, -2.08], 'navy', ['-y']); block(m, level(-0.55, 0.55, -2.86, -2.72, 0.68), level(-0.55, 0.55, -2.96, -2.84, 1.22), 'navy');
  m.tube([0, SOLE, -3.6], [0, 1.0, -3.6], 0.07, 0.07, 6, 'black'); m.tube([-0.22, 0.86, -3.6], [0.22, 0.86, -3.6], 0.045, 0.045, 5, 'black');
  m.box([-0.95, 0.1, -4.62], [0.95, 0.22, -4.1], 'grey');
  const foot = [1.5, 2.2, 2.85, 3.4, 3.85, 4.2].map(z => add(inner[zs.indexOf(z)], [-0.02, 0, z === 4.2 ? -0.02 : 0])).map(p => [Math.max(0, p[0]), p[1], p[2]]);
  railing(m, foot, 0.6, [0.6, 0.3], 0.024, 'metal'); railing(m, [-4.1, -3.2, -2.2].map(z => { const p = cut(inner, Math.max(-4.19, z)); return [p[0] + 0.02, p[1], z]; }), 0.42, [0.42], 0.024, 'metal');
  m.box([-0.12, low[8][1], 3.0], [0.12, low[8][1] + 0.2, 3.22], 'black', ['-y']);
  drive(boat, -4.3, -0.28, 0.23, -4.48, 0.24);
  return boat;
}

// ---- drawing on the CPU -------------------------------------------------------------------------------------------------

/** Draws `things` ({ triangles, skin, tint }) as seen from `eye`. With `find`, returns the triangle of every texel that shows the back of a face;
 *  with `backs`, paints those in magenta. */
function draw(things, { eye, at, fov, w, h, water = true, find = false, backs = false }) {
  const f = unit(sub(at, eye)), r = unit(cross(f, Math.abs(f[1]) > 0.99 ? [0, 0, 1] : [0, 1, 0])), up = cross(r, f), k = h / 2 / Math.tan(fov / 2), sun = unit([0.45, 0.8, 0.35]);
  const image = new Uint8Array(w * h * 4), depth = new Float64Array(w * h); // depth holds 1 / distance: larger is nearer
  const back = find ? new Array(w * h).fill(null) : null;
  if (!find) for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    const right = (x + 0.5 - w / 2) / k, high = -(y + 0.5 - h / 2) / k, d = q => f[q] + r[q] * right + up[q] * high, i = y * w + x, t = -eye[1] / d(1);
    if (water && t > 0) {
      const X = eye[0] + d(0) * t, Z = eye[2] + d(2) * t, s = Math.sin(X * 1.3 + Z * 0.7) + Math.sin(Z * 2.1 - X * 0.5), far = clamp(t / 90, 0, 1);
      image.set([lerp(48 + s * 5, 150, far), lerp(92 + s * 6, 176, far), lerp(112 + s * 6, 196, far), 255], i * 4); depth[i] = 1 / t;
    } else image.set([168, 190, 208, 255], i * 4);
  }
  // Backs come last and must be nearer by a hair, so that a sheet with two sides does not count.
  for (const pass of find || backs ? [false, true] : [false]) for (const { triangles, skin, tint } of things) for (const t of triangles) {
    const n = t[0], away = n[3] * (eye[0] - n[0]) + n[4] * (eye[1] - n[1]) + n[5] * (eye[2] - n[2]) <= 0;
    if (away !== pass) continue;
    const p = t.map(v => { const X = v[0] - eye[0], Y = v[1] - eye[1], Z = v[2] - eye[2], z = X * f[0] + Y * f[1] + Z * f[2]; return [w / 2 + (X * r[0] + Y * r[1] + Z * r[2]) / z * k, h / 2 - (X * up[0] + Y * up[1] + Z * up[2]) / z * k, 1 / z]; });
    if (p.some(q => q[2] <= 0)) continue;
    const [[ax, ay, az], [bx, by, bz], [cx, cy, cz]] = p, area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
    if (Math.abs(area) < 1e-9) continue;
    const light = 0.52 + 0.1 * n[4] + 0.5 * Math.max(0, n[3] * sun[0] + n[4] * sun[1] + n[5] * sun[2]), slack = away ? 1.0005 : 1;
    const x0 = Math.max(0, Math.floor(Math.min(ax, bx, cx))), x1 = Math.min(w - 1, Math.max(ax, bx, cx)), y1 = Math.min(h - 1, Math.max(ay, by, cy));
    const du = (by - cy) / area, dv = (cy - ay) / area; // how the weights change from one texel to the next
    for (let y = Math.max(0, Math.floor(Math.min(ay, by, cy))); y <= y1; y++) {
      const X = x0 + 0.5, Y = y + 0.5, u0 = ((bx - X) * (cy - Y) - (by - Y) * (cx - X)) / area, v0 = ((cx - X) * (ay - Y) - (cy - Y) * (ax - X)) / area;
      for (let x = x0; x <= x1; x++) {
        const u = u0 + du * (x - x0), v = v0 + dv * (x - x0), q = 1 - u - v;
        if (u < 0 || v < 0 || q < 0) continue;
        const d = u * az + v * bz + q * cz, i = y * w + x;
        if (d <= depth[i] * slack) continue;
        depth[i] = d;
        if (find) { back[i] = away ? t : null; continue; }
        if (away) { image[i * 4] = 255; image[i * 4 + 1] = 0; image[i * 4 + 2] = 255; continue; }
        const ku = u * az / d, kv = v * bz / d, kq = q * cz / d, j = (Math.min(127, Math.floor((ku * t[0][7] + kv * t[1][7] + kq * t[2][7]) * SIZE)) * SIZE + Math.min(127, Math.floor((ku * t[0][6] + kv * t[1][6] + kq * t[2][6]) * SIZE))) * 4;
        for (let m = 0; m < 3; m++) image[i * 4 + m] = Math.min(255, skin[j + m] * light * (skin[j + 3] === 128 ? tint[m] : 1));
      }
    }
  }
  return find ? back.filter(Boolean) : image;
}

/** People as boxes, to judge the size of seats and cabins. */
function crew(boat) {
  const m = new Mesh(boat.skin.uv);
  for (const { at: [x, y, z], yaw, pose } of boat.facts.seats) {
    const from = m.triangles.length, s = pose === 'stand';
    const hip = s ? 0.92 : 0;
    for (const e of [-0.1, 0.1]) if (s) m.box([e - 0.07, 0, -0.08], [e + 0.07, hip, 0.08], 'navy'); else { const reach = pose === 'row' ? 0.62 : 0.42; m.box([e - 0.07, -0.08, 0], [e + 0.07, 0.07, reach], 'navy'); m.box([e - 0.06, pose === 'row' ? -0.3 : -0.42, reach - 0.1], [e + 0.06, 0, reach + 0.02], 'navy'); }
    m.box([-0.2, hip, -0.12], [0.2, hip + 0.55, 0.12], 'orange'); m.box([-0.1, hip + 0.6, -0.1], [0.1, hip + 0.85, 0.12], 'sand');
    for (const e of [-0.24, 0.24]) m.box([e - 0.05, hip + 0.3, -0.02], [e + 0.05, hip + 0.42, 0.42], 'orange');
    for (const t of m.triangles.slice(from)) for (const v of t) { const [c, n] = [Math.cos(yaw), Math.sin(yaw)]; [v[0], v[2]] = [x + v[0] * c + v[2] * n, z - v[0] * n + v[2] * c]; [v[3], v[5]] = [v[3] * c + v[5] * n, -v[3] * n + v[5] * c]; v[1] += y; }
  }
  return m.triangles;
}

/** The triangles of a part turned by `angle` about its axis, and then by `lift` about the boat's long axis. */
function turned(part, angle, lift = 0) {
  const spin = (v, k, a) => add(add(mul(v, Math.cos(a)), mul(cross(k, v), Math.sin(a))), mul(k, dot(k, v) * (1 - Math.cos(a))));
  const go = v => spin(spin(v, part.axis, angle), [0, 0, 1], lift);
  return part.mesh.triangles.map(t => t.map(v => [...add(go(sub(v.slice(0, 3), part.pivot)), part.pivot), ...go(v.slice(3, 6)), v[6], v[7]]));
}

/** Pastes pictures of one size into a sheet, each texel `k` times as large. */
function sheet(images, w, h, columns, k = 1) {
  const W = columns * w * k, H = Math.ceil(images.length / columns) * h * k, out = new Uint8Array(W * H * 4).fill(255);
  images.forEach((img, n) => { const X = (n % columns) * w * k, Y = Math.floor(n / columns) * h * k; for (let y = 0; y < h * k; y++) for (let x = 0; x < w * k; x++) { const s = (Math.floor(y / k) * w + Math.floor(x / k)) * 4; out.set(img.subarray(s, s + 4), ((Y + y) * W + X + x) * 4); } });
  return encodePng(W, H, out);
}

function pictures(boat, dir) {
  const { id, size } = boat.facts, L = size[2], tint = { heron_cruiser: [0.18, 0.3, 0.5], otter_rowboat: [0.25, 0.5, 0.42], harbour_patrol: [1, 1, 1] }[id];
  const people = { triangles: crew(boat), skin: boat.skin.data, tint }, all = { triangles: boat.parts.flatMap(p => p.mesh.triangles), skin: boat.skin.data, tint };
  const mid = [0, size[1] * 0.22, 0], view = (yaw, pitch, far, w, h, fov = 0.5, target = mid, things = [all, people], extra = {}) => {
    const d = [Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)];
    return draw(things, { eye: add(target, mul(d, far)), at: target, fov, w, h, ...extra });
  };
  const save = (name, bytes) => { const file = join(dir, `${id}-${name}.png`); writeFileSync(file, bytes); return file; };
  const D = L * 1.75;
  save('views', sheet([view(0.7, 0.3, D, 760, 480), view(Math.PI / 2, 0.06, D, 760, 480), view(Math.PI + 0.55, 0.38, D, 760, 480), view(-0.35, 0.12, D * 0.95, 760, 480), view(-Math.PI / 2, 1.35, D * 1.05, 760, 480), view(Math.PI - 0.02, 0.3, D * 0.9, 760, 480)], 760, 480, 2));
  save('close', sheet([view(Math.PI - 0.5, 0.62, L * 0.95, 760, 480), view(Math.PI + 0.2, 0.42, L * 0.62, 760, 480, 0.8, [0, 0.9, -L * 0.12]), view(0.9, 0.35, L * 0.95, 760, 480, 0.5, mid, [all]), view(2.4, -0.35, L * 1.5, 760, 480, 0.5, mid, [all], { water: false })], 760, 480, 2));
  // As the game shows it: 640 x 360, behind the boat as behind a car, then from the side at 30 m and at 60 m.
  const above = [0, size[1] * 0.72 + 0.55 - boat.facts.waterline, 0], game = 60 * Math.PI / 180;
  save('game', sheet([view(Math.PI, 0.19, L * 0.62 + 3.1, 640, 360, game, above), view(2.0, 0.12, L * 0.62 + 3.1, 640, 360, game, above), view(1.2, 0.07, 30, 640, 360, game), view(-2.2, 0.05, 60, 640, 360, game)], 640, 360, 2, 1));
  if (process.argv.includes('--holes')) save('backs', sheet([[0.65, 0.6], [1.7, 0.12], [5.9, 1.2], [3.3, 0.12], [2.2, -0.5], [2.75, 0.4]].map(([a, b]) => view(a, b, D, 640, 400, 0.5, mid, [all], { water: false, backs: true })), 640, 400, 2));
  if (id === 'otter_rowboat') {
    const [left, right] = ['oar_left', 'oar_right'].map(n => boat.parts.find(p => p.name === n)), rest = boat.parts.filter(p => !p.name.startsWith('oar')).flatMap(p => p.mesh.triangles);
    const pose = (sweep, lift) => ({ triangles: [...rest, ...turned(left, sweep, lift), ...turned(right, -sweep, -lift)], skin: boat.skin.data, tint });
    save('oars', sheet([[-0.6, 0.03], [0, -0.09], [0.6, 0.03], [1.36, 0.12]].map(([a, l]) => view(2.3, 0.5, 9, 640, 400, 0.5, mid, a > 1 ? [pose(a, l)] : [pose(a, l), people])), 640, 400, 2));
  }
}

// ---- checks -------------------------------------------------------------------------------------------------------------

function finish(boat) {
  const { facts } = boat, { id } = facts, fail = why => { throw new Error(`${id}: ${why}`); };
  const parts = boat.parts, all = parts.flatMap(p => p.mesh.triangles), hull = boat.hull.triangles, shell = hull.slice(0, boat.shell), near = (a, b, e) => Math.abs(a - b) <= e;
  if (all.length < 400 || all.length > 1800) fail(`${all.length} triangles`);
  if (boat.skin.stretched.size) fail(`pictures too small for their faces, in texels: ${JSON.stringify([...boat.skin.stretched].map(([k, v]) => [k, +v.toFixed(1)]))}`);
  // Normals: unit length, true to the corners' order; skin coordinates inside the skin.
  for (const t of all) {
    const c = cross(sub(t[1], t[0]), sub(t[2], t[0])), area = Math.hypot(...c), n = t[0].slice(3, 6);
    if (!t.flat().every(Number.isFinite)) fail('a corner is not a number');
    if (!near(Math.hypot(...n), 1, 0.001) || t.some(v => v[3] !== n[0] || v[4] !== n[1] || v[5] !== n[2])) fail('bad normal');
    if (area > 1e-4 && dot(unit(c), n) < 0.98) fail('a normal disagrees with its triangle');
    if (t.some(v => v[6] < 0 || v[6] > 1 || v[7] < 0 || v[7] > 1)) fail('skin coordinates');
  }
  // The shell: every edge that touches the water is shared by exactly two faces in opposite directions, and it faces outwards.
  const edges = new Map(), key = v => v.slice(0, 3).map(q => (q + 0).toFixed(3).replace('-0.000', '0.000')).join();
  for (const t of shell) for (let i = 0; i < 3; i++) { const [a, b] = [t[i], t[(i + 1) % 3]]; if (Math.min(a[1], b[1]) < 0.15 && key(a) !== key(b)) { const k = `${key(a)}|${key(b)}`; edges.set(k, (edges.get(k) ?? 0) + 1); } }
  for (const [k, n] of edges) { const back = edges.get(k.split('|').reverse().join('|')) ?? 0; if (n !== 1 || back !== 1) fail(`the hull is open at ${k}`); }
  // Water pushed aside, from columns 5 cm square; the underside and the floor along a plumb line.
  const hits = (tris, x, z) => tris.flatMap(t => { const [a, b, c] = t, d = (b[0] - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (b[2] - a[2]); if (Math.abs(d) < 1e-9) return []; const u = ((x - a[0]) * (c[2] - a[2]) - (c[0] - a[0]) * (z - a[2])) / d, v = ((b[0] - a[0]) * (z - a[2]) - (x - a[0]) * (b[2] - a[2])) / d; return u < 0 || v < 0 || u + v > 1 ? [] : [{ y: a[1] + u * (b[1] - a[1]) + v * (c[1] - a[1]), up: a[4] > 0 }]; });
  const under = (x, z) => Math.min(...hits(shell, x + 0.0003, z + 0.0003).map(h => h.y));
  let volume = 0;
  const [W, , L] = facts.size;
  for (let x = -W / 2 + 0.025; x < W / 2; x += 0.05) for (let z = -L / 2 - 0.2; z < L / 2 + 0.2; z += 0.05) { const h = hits(shell, x, z).filter(v => v.y < 0); if (h.length % 2 && h.every(v => v.up)) fail('the shell is inside out'); if (h.length) volume += Math.max(0, -Math.min(...h.map(v => v.y))) * 0.0025; }
  const afloat = volume * 1025, lowest = Math.min(...shell.flat().map(v => v[1]));
  if (facts.mass > afloat || facts.mass < afloat * 0.25) fail(`mass ${facts.mass} kg against ${afloat.toFixed(0)} kg of water`);
  facts.waterline = round(-lowest); facts.draught = round(-Math.min(...all.flat().map(v => v[1])));
  // Nothing inside pokes through the shell.
  const wide = (y, z) => Math.max(-1, ...shell.flatMap(t => { const [a, b, c] = t, d = (b[1] - a[1]) * (c[2] - a[2]) - (c[1] - a[1]) * (b[2] - a[2]); if (Math.abs(d) < 1e-9) return []; const p = ((y - a[1]) * (c[2] - a[2]) - (c[1] - a[1]) * (z - a[2])) / d, q = ((b[1] - a[1]) * (z - a[2]) - (y - a[1]) * (b[2] - a[2])) / d; return p < 0 || q < 0 || p + q > 1 ? [] : [a[0] + p * (b[0] - a[0]) + q * (c[0] - a[0])]; }));
  const stern = Math.min(...shell.flat().map(v => v[2])) + 0.25, poking = new Map();
  for (const v of hull.slice(boat.shell).flat()) if (v[2] > stern && Math.abs(v[0]) > 0.06) { const x = wide(v[1], v[2]); if (x > 0 && Math.abs(v[0]) > x + 0.012 && v[1] < facts.freeboard) poking.set(key(v), (Math.abs(v[0]) - x).toFixed(3)); }
  if (poking.size) fail(`pokes through the hull: ${[...poking].slice(0, 12).map(p => p.join(' by ')).join('; ')}`);
  // Whole size.
  for (const [k, name] of [[0, 'width'], [2, 'length']]) { const v = hull.flat().map(p => p[k]), span = Math.max(...v) - Math.min(...v); if (!near(span, facts.size[k], 0.4)) fail(`${name} is ${span.toFixed(2)}`); }
  // Float points lie on the underside, below the water.
  facts.hull = facts.float.map(([x, z]) => { const y = under(x, z); if (!(y < -0.02)) fail(`float point ${x}, ${z} at ${y}`); return [x, z, round(y)]; });
  if (facts.hull.length < 8 || facts.hull.length > 16) fail('float points');
  // Deck: counter-clockwise, with a floor under every corner, above the water.
  const poly = facts.deck, area = poly.reduce((s, a, i) => { const b = poly[(i + 1) % poly.length]; return s + (-a[0] * b[1] + b[0] * a[1]) / 2; }, 0);
  if (area <= 0) fail('the deck runs clockwise');
  const inDeck = (x, z) => poly.reduce((o, a, i) => { const b = poly[(i + 1) % poly.length]; return a[1] > z !== b[1] > z && x < (b[0] - a[0]) * (z - a[1]) / (b[1] - a[1]) + a[0] ? !o : o; }, false);
  for (const [x, z] of poly) if (!hits(hull, x * 0.97 + 0.0003, z * 0.99 + 0.0003).some(h => h.up && near(h.y, facts.deckY, 0.03))) fail(`no floor under the deck corner ${x}, ${z}`);
  if (facts.deckY <= 0) fail('the floor is below the water');
  // Seats: in the deck, on something, with room for a body.
  const solids = facts.solids.map(([lo, hi]) => ({ at: lo.map((v, i) => round((v + hi[i]) / 2)), half: lo.map((v, i) => round((hi[i] - v) / 2)) }));
  const box = (t, lo, hi) => [0, 1, 2].every(k => Math.min(t[0][k], t[1][k], t[2][k]) < hi[k] && Math.max(t[0][k], t[1][k], t[2][k]) > lo[k]);
  for (const { at: [x, y, z], pose } of facts.seats) {
    const aft = facts.deck.some(p => p[1] < z) ? z : z + 0.25;
    if (!inDeck(x, aft)) fail(`seat ${x}, ${z} is outside the deck`);
    const under = Math.max(...hits(hull, x + 0.003, z + 0.003).filter(h => h.up && h.y < y + 0.02).map(h => h.y)), gap = y - under;
    if (pose === 'stand' ? gap > 0.03 : gap < 0.06 || gap > 0.16) fail(`seat ${x}, ${z} hangs ${gap.toFixed(2)} m above what is under it`);
    const lo = [x - 0.2, y + (pose === 'stand' ? 0.05 : 0.02), z - 0.1], hi = [x + 0.2, y + (pose === 'stand' ? 1.8 : 0.9), z + 0.12], hit = all.find(t => box(t, lo, hi));
    if (hit) fail(`no room at seat ${x}, ${z}: ${JSON.stringify(hit.map(v => v.slice(0, 3)))}`);
    for (const s of solids) if ([0, 1, 2].every(k => s.at[k] - s.half[k] < hi[k] && s.at[k] + s.half[k] > lo[k])) fail(`a solid stands in seat ${x}, ${z}`);
  }
  // Solids: inside the boat's own outline and against something you can see.
  const sheerAt = z => Math.max(0, ...hull.flatMap(t => t.map((a, i) => [a, t[(i + 1) % 3]])).filter(([a, b]) => a[2] <= z !== b[2] <= z).map(([a, b]) => Math.abs(lerp(a[0], b[0], (z - a[2]) / (b[2] - a[2])))));
  const span = [0, 1, 2].map(k => { const v = hull.flat().map(p => p[k]); return [Math.min(...v), Math.max(...v)]; });
  for (const s of solids) {
    for (const k of [0, 1, 2]) if (s.half[k] <= 0 || s.at[k] - s.half[k] < span[k][0] - 0.05 || s.at[k] + s.half[k] > span[k][1] + 0.05) fail(`solid ${JSON.stringify(s)} leaves the boat`);
    for (const e of [-0.98, 0, 0.98]) { const z = s.at[2] + e * s.half[2], x = Math.abs(s.at[0]) + s.half[0]; if (x > sheerAt(z) + 0.14) fail(`solid ${JSON.stringify(s)} sticks out ${(x - sheerAt(z)).toFixed(2)} m at z ${z.toFixed(2)}`); }
    if (!all.some(t => box(t, sub(sub(s.at, s.half), [0.05, 0.05, 0.05]), add(add(s.at, s.half), [0.05, 0.05, 0.05])))) fail(`solid ${JSON.stringify(s)} has nothing in it`);
  }
  if (facts.board.length < 2 || facts.seats.length > 4) fail('seats or boarding places');
  // Winding and holes: from all round, above and below, nobody may see the back of a face.
  let wrong = 0;
  const things = [{ triangles: all }];
  for (let i = 0; i < 12; i++) for (const pitch of [-0.5, 0.12, 0.6, 1.2]) {
    const yaw = i / 12 * 2 * Math.PI + 0.13, d = [Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)];
    const n = draw(things, { eye: mul(d, L * 1.5), at: [0, 0.6, 0], fov: 0.75, w: 320, h: 240, water: false, find: true }), at = new Set(n.map(t => t[0].slice(0, 3).join(' ')));
    if (n.length > 3 && process.argv.includes('--holes')) console.log(`  ${id}: ${n.length} texels of back faces at yaw ${yaw.toFixed(2)} pitch ${pitch}: ${[...at].slice(0, 5).join(', ')}`);
    wrong = Math.max(wrong, n.length);
  }
  if (wrong > 5 && !process.argv.includes('--holes')) fail(`${wrong} texels show the back of a face`);
  const out = { id, name: facts.name, source: { made: 'crates/oc-water/tools/make-boats-c.mjs', licence: 'MIT' }, size: facts.size, waterline: facts.waterline, mass: facts.mass, drive: facts.drive, topSpeed: facts.topSpeed, reverse: facts.reverse, accelTime: facts.accelTime,
    turnRate: facts.turnRate, planeSpeed: facts.planeSpeed, draught: facts.draught, thrust: facts.thrust, deck: facts.deck, deckY: facts.deckY, seats: facts.seats.map(s => ({ ...s, yaw: round(s.yaw) })), board: facts.board, hull: facts.hull, solids,
    parts: parts.map(p => ({ name: p.name, pivot: p.pivot.map(round), axis: p.axis.map(round), vertices: p.mesh.triangles.flat() })) };
  const top = Math.max(...hull.flat().map(v => v[1]));
  console.log(`${id}: ${all.length} triangles (${parts.map(p => `${p.name} ${p.mesh.triangles.length}`).join(', ')}), floats ${afloat.toFixed(0)} kg to the waterline, mass ${facts.mass}, waterline ${facts.waterline}, draught ${facts.draught}, floor ${facts.deckY} above water, highest ${top.toFixed(2)}, back faces ${wrong}`);
  return out;
}

const flag = process.argv.indexOf('--preview'), dir = flag > 0 ? resolve(process.argv[flag + 1]) : null;
const only = process.argv.indexOf('--only');
for (const make of [heron, otter, patrol]) {
  const boat = make();
  if (only > 0 && process.argv[only + 1] !== boat.facts.id) continue;
  let out;
  try { out = finish(boat); } catch (e) { if (!process.argv.includes("--holes")) throw e; console.log(String(e)); } finally { if (dir) { mkdirSync(dir, { recursive: true }); boat.facts.waterline ??= 0.5; pictures(boat, dir); } }
  if (process.argv.includes('--check')) continue;
  mkdirSync(OUT, { recursive: true });
  writeFileSync(join(OUT, `${out.id}.json`), JSON.stringify(out)); writeFileSync(join(OUT, `${out.id}.png`), encodePng(SIZE, SIZE, boat.skin.data));
}
