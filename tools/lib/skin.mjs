// The picture on the outside of a vehicle, 128 x 128 texels, drawn with real outlines.
//
// A texel is 3.5 to 10 cm of a vehicle, so an edge that slants is a stair if a texel is wholly the one colour or the other. Here the
// outlines are drawn eight times finer. A texel gets the colour that has most of it, and the lowest three bits of its alpha say by how
// much: 0 when it is all of one colour, up to 7 when two colours have half of it each. `voted` in assets/sky/retro.wesl lets each texel
// count by that when it draws the edges, and so a straight line is straight again.
//
// Alpha is a code, not opacity: 255 plain, 128 body paint, 64 head lamp, 32 tail lamp, 200 a stripe from the works. The three bits are
// taken off 255 and added to the others. `skin_code` in src/look.rs and `skin_key` in the shader read it: whoever changes one changes all.
import { away, patches } from './outline.mjs';

export const SIZE = 128;
/** The regions of the picture in texels: x, y, width, height. */
export const REGION = { side: [0, 0, 128, 42], top: [0, 42, 128, 42], front: [0, 84, 64, 44], back: [64, 84, 64, 44] };
const FINE = 8, WIDE = SIZE * FINE;

export class Skin {
  constructor() { this.cells = new Uint16Array(WIDE * WIDE); this.colours = []; this.numbers = new Map(); }
  number(colour) {
    const key = colour.join();
    if (!this.numbers.has(key)) { this.numbers.set(key, this.colours.length); this.colours.push([...colour]); }
    return this.numbers.get(key);
  }
  /** Fills what lies between `edges`, a list of [a, b] with points in texels from the corner of `region`: a cell is inside when an odd
   *  number of them is left of it. The edges may come in any order. With `on` only cells of these colours change. */
  fill([rx, ry, rw, rh], edges, colour, on) {
    const c = this.number(colour), over = on?.map(o => this.number(o));
    for (let row = 0; row < rh * FINE; row++) {
      const y = (row + 0.5) / FINE, cuts = [];
      for (const [a, b] of edges) if (a[1] > y !== b[1] > y) cuts.push((b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0]);
      cuts.sort((a, b) => a - b);
      for (let k = 0; k + 1 < cuts.length; k += 2) {
        const from = Math.max(0, Math.ceil(cuts[k] * FINE - 0.5)), to = Math.min(rw * FINE, Math.ceil(cuts[k + 1] * FINE - 0.5));
        for (let x = from; x < to; x++) { const i = (ry * FINE + row) * WIDE + rx * FINE + x; if (!over || over.includes(this.cells[i])) this.cells[i] = c; }
      }
    }
  }
  /** Fills a polygon. Where a side of it is level or upright it goes to the nearest border between texels, so that it stays sharp. */
  polygon(region, points, colour, on) {
    const p = points.map(q => [...q]), snap = v => Math.ceil(v - 0.5);
    points.forEach((a, i) => {
      const j = (i + 1) % points.length, b = points[j];
      for (const k of [0, 1]) if (Math.abs(a[k] - b[k]) < 1e-6) p[i][k] = p[j][k] = snap(a[k]);
    });
    this.fill(region, p.map((a, i) => [a, p[(i + 1) % p.length]]), colour, on);
  }
  /** Fills where `inside(x, y)` holds, in texels from the corner of `region`. Instead of a colour it takes an earlier copy of `cells`, and
   *  brings that back. */
  where([rx, ry, rw, rh], inside, colour, on) {
    const old = colour instanceof Uint16Array ? colour : null, c = old ? 0 : this.number(colour), over = on?.map(o => this.number(o));
    for (let y = 0; y < rh * FINE; y++) for (let x = 0; x < rw * FINE; x++) {
      const i = (ry * FINE + y) * WIDE + rx * FINE + x;
      if ((!over || over.includes(this.cells[i])) && inside((x + 0.5) / FINE, (y + 0.5) / FINE)) this.cells[i] = old ? old[i] : c;
    }
  }
  /** A line through `points`, `wide` texels across. Under 1.3 one that slants comes out in pieces. */
  line(region, points, wide, colour, on) {
    const half = wide / 2;
    points.slice(1).forEach((b, n) => {
      const a = points[n], [x0, x1, y0, y1] = [Math.min(a[0], b[0]) - half, Math.max(a[0], b[0]) + half, Math.min(a[1], b[1]) - half, Math.max(a[1], b[1]) + half];
      this.where(region, (x, y) => x >= x0 && x <= x1 && y >= y0 && y <= y1 && away([x, y], a, b) <= half, colour, on);
    });
  }
  /** Turns the pieces of a colour that are smaller than `least` texels into another. */
  weed([rx, ry, rw, rh], colour, least, into) {
    const w = rw * FINE, at = i => (ry * FINE + Math.floor(i / w)) * WIDE + rx * FINE + i % w, [c, to] = [this.number(colour), this.number(into)];
    patches(w, rh * FINE, i => this.cells[at(i)] === c, patch => { if (patch.length < least * FINE * FINE) for (const i of patch) this.cells[at(i)] = to; });
  }
  /** Whole texels, counted in the picture and not in a region. */
  block(x, y, w, h, colour) { this.polygon([0, 0, SIZE, SIZE], [[x, y], [x + w, y], [x + w, y + h], [x, y + h]], colour); }
  /** Copies one half of a region to the other, turned round: across x for the ends, across y for the top. */
  mirror([rx, ry, rw, rh], across, low) {
    const w = rw * FINE, h = rh * FINE, at = (x, y) => (ry * FINE + y) * WIDE + rx * FINE + x;
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
      const [tx, ty, first] = across === 'x' ? [w - 1 - x, y, x < w / 2] : [x, h - 1 - y, y < h / 2];
      if (first === low) this.cells[at(tx, ty)] = this.cells[at(x, y)];
    }
  }
  /** The picture, RGBA. */
  encode() {
    const out = new Uint8Array(SIZE * SIZE * 4), all = FINE * FINE;
    for (let y = 0; y < SIZE; y++) for (let x = 0; x < SIZE; x++) {
      const count = new Map();
      for (let k = 0; k < all; k++) { const c = this.cells[(y * FINE + Math.floor(k / FINE)) * WIDE + x * FINE + k % FINE]; count.set(c, (count.get(c) ?? 0) + 1); }
      const [first, second] = [...count].sort((a, b) => b[1] - a[1] || a[0] - b[0]), [r, g, b, a] = this.colours[first[0]];
      // With this the edge that `voted` draws goes through the texel where the outline does.
      const lead = (first[1] - (second?.[1] ?? 0)) / all / 2, doubt = Math.round((1 - lead / (0.75 - lead * lead)) * 7);
      out.set([r, g, b, a === 255 ? a - doubt : a + doubt], (y * SIZE + x) * 4);
    }
    return out;
  }
}
/** The view at an end shows its lamps, its bumper and its plate. A wall that looks the same way but is this far inside of the end, metres,
 *  as behind a cab, has none of them. */
const INSIDE = 0.9;
/** The plain colour of such a wall: what the vehicle has as `inner[view]`, or its paint. Null for all other faces, and for what is above
 *  `pane[view]`: there the cab has a window. `ends` are those of the body, if something hangs on it that makes the vehicle longer. */
export function innerWall({ z, ends = z, inner, pane }, view, points) {
  const at = points.reduce((sum, p) => sum + p[2], 0) / points.length, deep = { front: ends[1] - at, back: at - ends[0] }[view] ?? 0;
  return deep > INSIDE && !points.every(p => p[1] > (pane?.[view] ?? Infinity)) ? inner?.[view] ?? 'paint' : null;
}

/** The code in an alpha, without what it says about the edge. */
export const code = a => (a >= 248 ? 255 : a & 248);
