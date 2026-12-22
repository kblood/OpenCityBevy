// Shared by the boat makers: colours, small vector maths, a triangle mesh and a CPU preview. Same frame as the cars:
// y up, +z ahead, **+x is left**. Taken from crates/oc-vehicles/tools/make-vehicles.mjs.
import { encodePng } from '../../../tools/lib/png.mjs';

const SIZE = 128;
const C = { paint: [232, 232, 232, 128], white: [222, 224, 220, 255], glass: [42, 54, 70, 255], trim: [30, 31, 35, 255], metal: [150, 154, 158, 255],
  head: [246, 240, 214, 64], tail: [186, 26, 24, 32], amber: [226, 132, 34, 255], plate: [222, 222, 210, 255], navy: [38, 53, 82, 255],
  red: [176, 38, 32, 255], orange: [222, 92, 36, 255], yellow: [232, 178, 40, 255], blue: [52, 96, 196, 255], black: [24, 25, 28, 255], grey: [104, 108, 112, 255] };
const shade = (c, k) => [...c.slice(0, 3).map(v => Math.min(255, Math.round(v * k))), c[3]];
const sub = (a, b) => a.map((v, i) => v - b[i]);
const add = (a, b) => a.map((v, i) => v + b[i]);
const mul = (a, k) => a.map(v => v * k);
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const unit = a => mul(a, 1 / (Math.hypot(...a) || 1));
const round = v => +v.toFixed(4);

/** Triangles with one colour function per face: `uv(normal)` returns a function from a point to skin coordinates. */
class Mesh {
  constructor(uv) { this.uv = uv; this.triangles = []; }
  face(points, swatch) {
    const c = cross(sub(points[1], points[0]), sub(points[2], points[0]));
    if (Math.hypot(...c) < 1e-6) return;
    const n = unit(c), uv = this.uv(n, swatch);
    this.triangles.push(points.map(p => [...p, ...n, ...uv(p)].map(round)));
  }
  quad(a, b, c, d, swatch) { this.face([a, b, c], swatch); this.face([a, c, d], swatch); }
  /** A box by its corners, counter-clockwise seen from outside; `skip` leaves out sides such as '-y'. */
  box([x0, y0, z0], [x1, y1, z1], swatch, skip = []) {
    const p = (x, y, z) => [x, y, z], on = s => !skip.includes(s);
    if (on('+x')) this.quad(p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1), swatch);
    if (on('-x')) this.quad(p(x0, y0, z1), p(x0, y1, z1), p(x0, y1, z0), p(x0, y0, z0), swatch);
    if (on('+y')) this.quad(p(x0, y1, z0), p(x0, y1, z1), p(x1, y1, z1), p(x1, y1, z0), swatch);
    if (on('-y')) this.quad(p(x0, y0, z1), p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), swatch);
    if (on('+z')) this.quad(p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1), swatch);
    if (on('-z')) this.quad(p(x1, y0, z0), p(x0, y0, z0), p(x0, y1, z0), p(x1, y1, z0), swatch);
  }
  /** A tapered tube from a to b with round-ish ends. */
  tube(a, b, ra, rb, sides, swatch, caps = true) {
    const w = unit(sub(b, a)), u = unit(cross(Math.abs(w[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0], w)), v = cross(w, u);
    const at = (c, r, i) => { const t = i / sides * 2 * Math.PI; return add(c, add(mul(u, Math.cos(t) * r), mul(v, Math.sin(t) * r))); };
    for (let i = 0; i < sides; i++) {
      this.quad(at(a, ra, i), at(a, ra, i + 1), at(b, rb, i + 1), at(b, rb, i), swatch);
      if (caps) { this.face([a, at(a, ra, i + 1), at(a, ra, i)], swatch); this.face([b, at(b, rb, i), at(b, rb, i + 1)], swatch); }
    }
  }
}

// ---- cars ---------------------------------------------------------------------------------------------------------------

// ---- preview ------------------------------------------------------------------------------------------------------------

function preview(items) {
  const W = 1280, ROW = 300, H = ROW * items.length, image = new Uint8Array(W * H * 4), depth = new Float64Array(W * H).fill(Infinity), light = unit([0.45, 0.8, 0.5]);
  for (let i = 0; i < W * H; i++) image.set([120, 140, 160, 255], i * 4);
  items.forEach((item, row) => [[-0.75, 0.32], [-Math.PI / 2, 0.02], [Math.PI - 0.75, 0.32], [0, 0.05]].forEach(([yaw, pitch], n) => {
    const s = 285 / (item.length * 1.08), [cy, sy, cp, sp] = [Math.cos(yaw), Math.sin(yaw), Math.cos(pitch), Math.sin(pitch)];
    const project = p => { const x = p[0] * cy - p[2] * sy, z = p[0] * sy + p[2] * cy, y = p[1] - item.height / 2; return [n * 320 + 160 + x * s, row * ROW + 150 - (y * cp - z * sp) * s, -(z * cp + y * sp)]; };
    for (const t of item.triangles) {
      const [a, b, c] = t.map(project), area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
      if (area > -1e-9) continue; // seen from behind, as the game culls it
      for (let y = Math.max(row * ROW, Math.floor(Math.min(a[1], b[1], c[1]))); y <= Math.min((row + 1) * ROW - 1, Math.max(a[1], b[1], c[1])); y++) for (let x = Math.max(n * 320, Math.floor(Math.min(a[0], b[0], c[0]))); x <= Math.min(n * 320 + 319, Math.max(a[0], b[0], c[0])); x++) {
        const px = x + 0.5, py = y + 0.5, u = ((b[0] - px) * (c[1] - py) - (b[1] - py) * (c[0] - px)) / area, v = ((c[0] - px) * (a[1] - py) - (c[1] - py) * (a[0] - px)) / area, w = 1 - u - v;
        if (u < 0 || v < 0 || w < 0) continue;
        const d = u * a[2] + v * b[2] + w * c[2], i = y * W + x;
        if (d >= depth[i]) continue;
        depth[i] = d;
        const tx = Math.min(127, Math.floor((t[0][6] * u + t[1][6] * v + t[2][6] * w) * SIZE)), ty = Math.min(127, Math.floor((t[0][7] * u + t[1][7] * v + t[2][7] * w) * SIZE)), j = (ty * SIZE + tx) * 4;
        const k = 0.5 + 0.5 * Math.max(0, dot(t[0].slice(3, 6), light)), tint = item.skin[j + 3] === 128 ? item.tint : [1, 1, 1];
        image.set([0, 1, 2].map(q => item.skin[j + q] * k * tint[q]).concat(255), i * 4);
      }
    }
  }));
  return encodePng(W, H, image);
}
export { SIZE, C, shade, sub, add, mul, cross, dot, unit, round, Mesh, preview, encodePng };
