#!/usr/bin/env node
// Makes the city bus from numbers: assets/vehicles/city_bus.json and .png.
//
//   node crates/oc-transit/tools/make-transit.mjs [--preview <dir>]
//
// The format is the one of assets/cars: flat triangles and a 128 x 128 skin with a side, top, front and back view, whose alpha is
// a code (255 plain, 128 body paint, 64 head lamp, 32 tail lamp). The bottom rows of the back view hold 4 x 4 swatches. The windows
// are holes, so that the saloon and the people in it are seen. +x is the bus's left, y up, +z ahead. The doors are on the right.
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { encodePng } from '../../../tools/lib/png.mjs';

const OUT = resolve(dirname(fileURLToPath(import.meta.url)), '../../../assets/vehicles');
const SIZE = 128, PAINT = 0x1f8a86;
const REGION = { side: [0, 0, 128, 42], top: [0, 42, 128, 42], front: [0, 84, 64, 44], back: [64, 84, 64, 44] };
const C = { paint: [236, 236, 236, 128], dark: [176, 176, 176, 128], cream: [236, 226, 200, 255], black: [22, 23, 25, 255], frame: [44, 47, 50, 255], rubber: [34, 34, 36, 255], metal: [150, 154, 154, 255], steel: [70, 73, 75, 255],
  floor: [92, 94, 98, 255], lining: [206, 204, 194, 255], seat: [52, 78, 120, 255], seatback: [66, 96, 142, 255], rail: [232, 178, 52, 255], head: [250, 246, 226, 64], tail: [186, 26, 24, 32], amber: [226, 132, 34, 255] };
const SWATCH = ['paint', 'dark', 'cream', 'black', 'frame', 'rubber', 'metal', 'steel', 'floor', 'lining', 'seat', 'seatback', 'rail', 'head', 'tail', 'amber'];
const sub = (a, b) => a.map((v, i) => v - b[i]), add = (a, b) => a.map((v, i) => v + b[i]), mul = (a, k) => a.map(v => v * k);
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]], dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const unit = a => mul(a, 1 / (Math.hypot(...a) || 1)), round = v => +v.toFixed(4) || 0;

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
  /** `s` colours all faces, or is an object that gives a face ('+x') its own swatch. `skip` names faces nobody sees. */
  box([x0, y0, z0], [x1, y1, z1], s, skip = '') {
    const p = (x, y, z) => [x, y, z], on = k => !skip.split(' ').includes(k), of = k => (s && typeof s === 'object' ? s[k] : s);
    if (on('+x')) this.quad(p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1), of('+x'));
    if (on('-x')) this.quad(p(x0, y0, z1), p(x0, y1, z1), p(x0, y1, z0), p(x0, y0, z0), of('-x'));
    if (on('+y')) this.quad(p(x0, y1, z0), p(x0, y1, z1), p(x1, y1, z1), p(x1, y1, z0), of('+y'));
    if (on('-y')) this.quad(p(x0, y0, z1), p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), of('-y'));
    if (on('+z')) this.quad(p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1), of('+z'));
    if (on('-z')) this.quad(p(x1, y0, z0), p(x0, y0, z0), p(x0, y1, z0), p(x1, y1, z0), of('-z'));
  }
  tube(a, b, ra, rb, sides, s, caps = true) {
    const w = unit(sub(b, a)), u = unit(cross(Math.abs(w[1]) > 0.9 ? [1, 0, 0] : [0, 1, 0], w)), v = cross(w, u);
    const at = (c, r, i) => { const t = (i + 0.5) / sides * 2 * Math.PI; return add(c, add(mul(u, Math.cos(t) * r), mul(v, Math.sin(t) * r))); };
    for (let i = 0; i < sides; i++) {
      this.quad(at(a, ra, i), at(a, ra, i + 1), at(b, rb, i + 1), at(b, rb, i), s);
      if (caps) { this.face([a, at(a, ra, i + 1), at(a, ra, i)], s); this.face([b, at(b, rb, i), at(b, rb, i + 1)], s); }
    }
  }
  wheel([x, y, z], r, w, out) {
    this.tube([x - w / 2, y, z], [x + w / 2, y, z], r, r, 14, 'rubber');
    const o = x + out * (w / 2 + 0.012); this.tube([x, y, z], [o, y, z], r * 0.56, r * 0.52, 10, 'metal'); this.tube([o, y, z], [o + out * 0.05, y, z], r * 0.2, r * 0.16, 6, 'steel');
  }
}

const AXLES = [3.4, -2.5], RADIUS = 0.48, TRACK = 2.16;
const BUS = {
  id: 'city_bus', name: 'City Bus', size: [2.55, 3.1, 12], z: [-6, 6], belly: 0.28,
  seats: [[0.7, 0.98, 4.62], [-0.8, 0.92, 1.86], [0.8, 0.92, 1.0], [0.8, 0.92, -1.0]],
  tuning: { massKg: 11600, wheelbaseM: 5.9, trackM: TRACK, centerM: [0, 1.05, 0.1], grip: 0.78, corneringStiffnessN: 205000, brakeN: 26000, handbrakeN: 25000, handbrakeGrip: 0.6, maxSteerRad: 0.74, drag: 3.9, rollingN: 230,
    rearDrive: 1, finalDrive: 4.6, reverseRatio: 5.8, efficiency: 0.86, reverseLimitMps: 5, ratios: [6.2, 3.7, 2.4, 1.65, 1.2, 1], torqueCurve: [[600, 640], [1000, 1180], [1600, 1220], [2200, 980], [2500, 0]], launchRpm: 1050, shiftUpRpm: 2150, shiftDownRpm: 1050 },
  build(m) {
    const IN = 1.19, X = 1.275, SILL = 1.12, HEAD = 2.42, TOP = 2.9, FLOOR = 0.42;
    m.box([-IN, 0.3, -5.9], [IN, FLOOR, 5.9], { '+y': 'floor', '-y': 'steel', '+x': 'steel', '-x': 'steel', '+z': 'steel', '-z': 'steel' }, '+x -x');
    // A side is a lower wall with arches, posts between the windows, and a band above them. Its inside is lined.
    const side = sign => {
      const wall = (y0, y1, z0, z1, out, skip = '') => sign > 0
        ? m.box([IN, y0, z0], [X, y1, z1], { '+x': out, '-x': 'lining', '+y': 'frame', '-y': 'steel', '+z': 'frame', '-z': 'frame' }, skip)
        : m.box([-X, y0, z0], [-IN, y1, z1], { '-x': out, '+x': 'lining', '+y': 'frame', '-y': 'steel', '+z': 'frame', '-z': 'frame' }, skip);
      const doors = sign > 0 ? [] : [[4.14, 5.36], [-0.7, 0.72]], arch = AXLES.map(z => [z - 0.62, z + 0.62]);
      const cuts = [...doors, ...arch].sort((a, b) => a[0] - b[0]); let z = -5.92;
      for (const [a, b] of cuts) { wall(0.28, SILL, z, a); z = b; }
      wall(0.28, SILL, z, 5.92);
      for (const [a, b] of arch) { wall(1.02, SILL, a, b); const [x0, x1] = sign > 0 ? [0.7, IN] : [-IN, -0.7]; m.box([x0, FLOOR, a], [x1, 1.02, b], { '+x': sign > 0 ? 'black' : 'lining', '-x': sign > 0 ? 'lining' : 'black', '+y': 'lining', '+z': 'lining', '-z': 'lining' }, '-y'); }
      wall(HEAD, TOP, -5.92, 5.92, undefined, '');
      const posts = sign > 0 ? [-5.92, -4.35, -2.8, -1.25, 0.3, 1.85, 3.4, 5.72] : [-5.92, -4.35, -2.8, -0.92, 0.72, 2.3, 3.9, 5.36, 5.72];
      for (const p of posts) wall(SILL, HEAD, p, p + (p < -5 || p > 5 ? 0.2 : 0.12), 'frame', '+y -y');
      // Each door has two leaves: a frame, a kick plate and a rail to hold.
      for (const [a, b] of doors) for (const [p, q] of [[a, (a + b) / 2], [(a + b) / 2, b]]) {
        const leaf = (y0, y1, z0, z1, s) => m.box([-1.25, y0, z0], [-1.2, y1, z1], s);
        leaf(0.42, 0.78, p + 0.02, q - 0.02, 'frame'); leaf(2.3, HEAD, p + 0.02, q - 0.02, 'frame'); leaf(0.78, 2.3, p + 0.02, p + 0.08, 'frame'); leaf(0.78, 2.3, q - 0.08, q - 0.02, 'frame'); leaf(1.2, 1.25, p + 0.08, q - 0.08, 'rail');
      }
      m.box(sign > 0 ? [X, 2.0, 5.86] : [-X - 0.16, 2.0, 5.86], sign > 0 ? [X + 0.16, 2.4, 5.94] : [-X, 2.4, 5.94], 'black');
    };
    side(1); side(-1);
    // Front: a low panel, one wide screen with a post in the middle, and the box of the line display. The back has a high window.
    m.box([-X, 0.28, 5.9], [X, 1.06, 6], { '-z': 'frame', '+y': 'frame', '-y': 'steel', '+x': 'frame', '-x': 'frame' }); m.box([-X, 2.36, 5.72], [X, TOP, 6], { '-z': 'lining', '-y': 'frame', '+y': 'frame' }); m.box([-0.04, 1.06, 5.93], [0.04, 2.36, 5.98], 'frame', '+y -y');
    for (const x of [-1.24, 1.17]) m.box([x, 1.06, 5.9], [x + 0.07, 2.36, 5.98], 'frame', '+y -y');
    m.box([-X, 0.28, -6], [X, 1.52, -5.9], { '+z': 'lining', '+y': 'frame', '-y': 'steel', '+x': 'frame', '-x': 'frame' }); m.box([-X, 2.36, -6], [X, TOP, -5.9], { '+z': 'lining', '-y': 'frame', '+y': 'frame' }); for (const x of [-X, 1.1]) m.box([x, 1.52, -6], [x + 0.175, 2.36, -5.9], 'frame', '+y -y');
    m.box([-1.2, 0.3, 5.98], [1.2, 0.5, 6.0], 'steel', '-z'); m.box([-1.2, 0.3, -6.0], [1.2, 0.5, -5.98], 'steel', '+z');
    // Roof with a cooling pod, and two rows of lamps under it.
    m.box([-1.235, TOP - 0.02, -5.96], [1.235, 2.98, 5.96], { '-y': 'lining' }); m.box([-0.8, 2.98, -4.6], [0.8, 3.1, -1.6], undefined, '-y'); m.box([-0.7, 2.98, 1.2], [0.7, 3.06, 2.4], 'dark', '-y');
    for (const x of [-0.72, 0.62]) for (const [a, b] of [[-5.4, -2.0], [-1.6, 1.8], [2.2, 4.0]]) m.box([x, 2.84, a], [x + 0.1, 2.87, b], 'head', '+y');
    // The driver's place behind a half wall.
    const seat = (x0, x1, y, z) => { m.box([x0, y - 0.12, z - 0.22], [x1, y - 0.03, z + 0.24], 'seat'); m.box([x0, y - 0.05, z - 0.32], [x1, y + 0.62, z - 0.22], 'seatback'); m.box([(x0 + x1) / 2 - 0.05, FLOOR, z - 0.12], [(x0 + x1) / 2 + 0.05, y - 0.12, z + 0.12], 'steel', '+y -y'); };
    seat(0.45, 0.95, 0.98, 4.62); m.box([0.05, FLOOR, 4.08], [IN, 1.5, 4.14], 'frame'); m.box([0.05, 0.7, 5.42], [IN, 1.14, 5.9], 'black'); m.tube([0.7, 1.12, 5.3], [0.7, 1.17, 5.27], 0.25, 0.25, 9, 'black'); m.box([0.02, FLOOR, 5.0], [0.24, 1.3, 5.3], 'steel'); m.box([0.04, 1.3, 5.04], [0.22, 1.42, 5.26], 'amber');
    // Seats in pairs. The middle door has standing room with poles.
    for (const z of [2.0, 1.0, 0.0, -1.0, -3.7, -4.6]) seat(0.34, 1.14, 0.92, z); for (const z of [1.86, -3.7, -4.6]) seat(-1.14, -0.46, 0.92, z); m.box([-1.14, FLOOR, -5.88], [1.14, 0.9, -5.3], 'seat'); m.box([-1.14, 0.9, -5.88], [1.14, 1.5, -5.76], 'seatback');
    for (const [x, z] of [[-0.42, 4.05], [-0.42, 2.45], [-0.42, 0.8], [-0.42, -0.8], [0.26, -1.9], [-0.42, -3.1]]) m.tube([x, FLOOR, z], [x, 2.9, z], 0.022, 0.022, 4, 'rail', false);
    for (const x of [-0.42, 0.26]) m.tube([x, 2.3, -5.2], [x, 2.3, 3.9], 0.018, 0.018, 4, 'rail', false);
  },
  skin(d) {
    // Cream above, paint below, a dark skirt and a thin line of paint along the band over the windows.
    d.rect('side', -9, 2.36, 9, 9, 'cream'); d.rect('side', -9, 2.7, 9, 2.8, 'paint'); d.rect('side', -9, 0, 9, 0.42, 'frame'); d.rect('side', -9, 0.94, 9, 1.02, 'cream');
    d.fill('side', [[-6, 0.42], [-3.4, 0.42], [-4.3, 0.94], [-6, 0.94]], 'dark'); for (const z of AXLES) d.rect('side', z - 0.7, 0.9, z + 0.7, 1.12, 'frame');
    d.rect('top', -9, -9, 9, 9, 'cream'); for (let z = -4.4; z < -1.8; z += 0.4) d.rect('top', z, -0.6, z + 0.2, 0.6, 'metal');
    d.rect('front', -9, 2.36, 9, 9, 'cream'); d.rect('front', -1.0, 2.42, 1.0, 2.82, 'black'); d.rect('front', -9, 0, 9, 0.44, 'frame'); d.pair('front', 0.78, 0.62, 1.14, 0.84, 'head'); d.pair('front', 0.6, 0.64, 0.74, 0.82, 'amber'); d.rect('front', -0.5, 0.62, 0.5, 0.7, 'frame'); d.rect('front', -9, 0.94, 9, 1.02, 'cream');
    d.rect('back', -9, 2.36, 9, 9, 'cream'); d.rect('back', -0.42, 2.46, 0.42, 2.8, 'black'); d.rect('back', -9, 0, 9, 0.44, 'frame'); d.pair('back', 0.98, 0.7, 1.18, 1.16, 'tail'); d.pair('back', 0.98, 0.56, 1.18, 0.68, 'amber'); d.rect('back', -0.7, 0.62, 0.7, 1.2, 'dark'); for (let y = 0.7; y < 1.16; y += 0.16) d.rect('back', -0.62, y, 0.62, y + 0.08, 'frame');
  },
};

function skinOf(car) {
  const [w, h] = car.size, [zl, zh] = car.z, yl = car.belly, skin = new Uint8Array(SIZE * SIZE * 4);
  const up = b => 1 - (b - yl) / (h - yl), along = a => (a - zl) / (zh - zl);
  const toView = { side: (a, b) => [along(a), up(b)], top: (a, b) => [along(a), 0.5 + b / w], front: (a, b) => [0.5 + a / w, up(b)], back: (a, b) => [0.5 + a / w, up(b)] };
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
  const d = { fill, rect, pair: (view, x0, y0, x1, y1, c) => { rect(view, x0, y0, x1, y1, c); rect(view, -x1, y0, -x0, y1, c); } };
  for (const v of ['side', 'front', 'back', 'top']) rect(v, -99, -99, 99, 99, 'paint');
  car.skin(d);
  SWATCH.forEach((name, k) => { for (let y = 124; y < 128; y++) for (let x = 0; x < 4; x++) skin.set(C[name], (y * SIZE + 64 + k * 4 + x) * 4); });
  const views = { side: p => toView.side(p[2], p[1]), top: p => toView.top(p[2], p[0]), front: p => toView.front(p[0], p[1]), back: p => toView.back(p[0], p[1]) };
  const uv = (n, swatch) => {
    if (swatch) { const k = SWATCH.indexOf(swatch); if (k < 0) throw new Error(swatch); return () => [(66 + k * 4) / SIZE, 126 / SIZE]; }
    const name = Math.abs(n[0]) > 0.62 ? 'side' : Math.abs(n[1]) > 0.42 ? 'top' : n[2] > 0 ? 'front' : 'back';
    const [rx, ry, rw, rh] = REGION[name], hi = name === 'back' ? rh - 4 : rh, clamp = (v, m) => Math.min(m - 0.5, Math.max(0.5, v));
    return p => { const [u, v] = views[name](p); return [(rx + clamp(u * rw, rw)) / SIZE, (ry + clamp(v * rh, hi)) / SIZE]; };
  };
  return { skin, uv };
}

// ---- pictures -----------------------------------------------------------------------------------------------------------

/** Draws the triangles from a camera that looks along (yaw, pitch), as the game culls them. */
function draw(image, depth, W, H, [ox, oy, w, h], centre, scale, yaw, pitch, list, skin) {
  const light = unit([0.45, 0.8, 0.5]), [cy, sy, cp, sp] = [Math.cos(yaw), Math.sin(yaw), Math.cos(pitch), Math.sin(pitch)], tint = [PAINT >> 16, (PAINT >> 8) & 255, PAINT & 255];
  const project = q => { const p = sub(q.slice(0, 3), centre), x = p[0] * cy - p[2] * sy, z = p[0] * sy + p[2] * cy; return [ox + w / 2 + x * scale, oy + h / 2 - (p[1] * cp - z * sp) * scale, -(z * cp + p[1] * sp)]; };
  for (const t of list) {
    const [a, b, c] = t.map(project), area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if (area > -1e-9) continue;
    const k = 0.5 + 0.5 * Math.max(0, dot(t[0].slice(3, 6), light)), texel = (u, v, m, i) => Math.min(127, Math.floor((t[0][i] * u + t[1][i] * v + t[2][i] * m) * SIZE));
    for (let y = Math.max(oy, Math.floor(Math.min(a[1], b[1], c[1]))); y <= Math.min(oy + h - 1, Math.max(a[1], b[1], c[1])); y++) for (let x = Math.max(ox, Math.floor(Math.min(a[0], b[0], c[0]))); x <= Math.min(ox + w - 1, Math.max(a[0], b[0], c[0])); x++) {
      const px = x + 0.5, py = y + 0.5, u = ((b[0] - px) * (c[1] - py) - (b[1] - py) * (c[0] - px)) / area, v = ((c[0] - px) * (a[1] - py) - (c[1] - py) * (a[0] - px)) / area, m = 1 - u - v;
      if (u < 0 || v < 0 || m < 0) continue;
      const d = u * a[2] + v * b[2] + m * c[2], i = y * W + x;
      if (d >= depth[i]) continue;
      depth[i] = d; const j = (texel(u, v, m, 7) * SIZE + texel(u, v, m, 6)) * 4;
      image.set([...[0, 1, 2].map(q => Math.min(255, k * skin[j + q] * (skin[j + 3] === 128 ? tint[q] / 255 : 1))), 255], i * 4);
    }
  }
}

const { skin, uv } = skinOf(BUS), body = new Mesh(uv);
BUS.build(body);
const out = { schema: 'opencity-bevy.car.v1', id: BUS.id, name: BUS.name, source: { made: 'crates/oc-transit/tools/make-transit.mjs', licence: 'MIT' }, paint: PAINT, size: BUS.size, z: BUS.z, belly: BUS.belly, seats: BUS.seats, price: 2600,
  wheelRadius: RADIUS, wheels: AXLES.flatMap(z => [[-TRACK / 2, RADIUS, z], [TRACK / 2, RADIUS, z]]), engineGain: 1, tuning: BUS.tuning, vertices: body.triangles.flat() };
writeFileSync(join(OUT, 'city_bus.json'), `${JSON.stringify(out).replace('"vertices":[[', '\n"vertices":[[')}\n`);
writeFileSync(join(OUT, 'city_bus.png'), encodePng(SIZE, SIZE, skin));
console.log(`city_bus: ${body.triangles.length} triangles, ${out.vertices.length} vertices`);
const at = process.argv.indexOf('--preview');
if (at > 0) {
  const dir = resolve(process.argv[at + 1]), [cw, ch] = [760, 420], W = cw * 2, H = ch * 2, image = new Uint8Array(W * H * 4), depth = new Float64Array(W * H).fill(Infinity), wheels = new Mesh(uv);
  mkdirSync(dir, { recursive: true });
  for (let i = 0; i < W * H; i++) image.set([120, 140, 160, 255], i * 4);
  for (const [x, y, z] of out.wheels) wheels.wheel([x, y, z], RADIUS, 0.28, Math.sign(x));
  [[0.7, 0.25], [-0.75, 0.3], [Math.PI / 2, 0.02], [Math.PI - 0.6, 0.2]].forEach(([yaw, pitch], n) => draw(image, depth, W, H, [(n % 2) * cw, (n >> 1) * ch, cw, ch], [0, 1.5, 0], 62, yaw, pitch, [...body.triangles, ...wheels.triangles], skin));
  writeFileSync(join(dir, 'city-bus.png'), encodePng(W, H, image));
}
