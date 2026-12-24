#!/usr/bin/env node
// Makes our own low-poly vehicles from numbers: assets/vehicles/<id>.json and <id>.png.
//
//   node crates/oc-vehicles/tools/make-vehicles.mjs [--preview <dir>]
//
// Cars have the format of assets/cars (tools/convert-cars.mjs): flat triangles and a 128 x 128 skin with a side, top, front and
// back view, whose alpha is a code (255 plain, 128 body paint, 64 head lamp, 32 tail lamp, 200 a stripe from the works:
// plain until a second colour covers it; its lowest bits are explained in tools/lib/skin.mjs). The bottom rows of the back view hold
// 4 x 4 swatches for parts that stick out. Motorbikes are three meshes (body, steered front, one wheel) coloured from a grid of
// 16 x 16 swatches. All shapes and colours are our own; no real make, badge or police insignia. +x is the vehicle's left.
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { between } from '../../../tools/lib/arch.mjs';
import { plateHeight } from '../../../tools/lib/plate.mjs';
import { encodePng } from '../../../tools/lib/png.mjs';
import { code, innerWall, REGION, SIZE, Skin } from '../../../tools/lib/skin.mjs';
import { makeBicycles } from './bicycles.mjs';
import { moreBikes, moreCars } from './more-vehicles.mjs';

const OUT = resolve(dirname(fileURLToPath(import.meta.url)), '../../../assets/vehicles');
const C = { paint: [232, 232, 232, 128], white: [222, 224, 220, 255], glass: [42, 54, 70, 255], trim: [30, 31, 35, 255], metal: [150, 154, 158, 255],
  head: [246, 240, 214, 64], tail: [186, 26, 24, 32], amber: [226, 132, 34, 255], plate: [222, 222, 210, 255], navy: [38, 53, 82, 255],
  red: [176, 38, 32, 255], orange: [222, 92, 36, 255], yellow: [232, 178, 40, 255], blue: [52, 96, 196, 255], black: [24, 25, 28, 255], stripe: [24, 25, 28, 200], grey: [104, 108, 112, 255] };
const SWATCH = ['trim', 'metal', 'white', 'red', 'blue', 'amber', 'yellow', 'orange', 'grey', 'black', 'glass', 'navy', 'head', 'tail', 'paint', 'trim'];
const shade = (c, k) => [...c.slice(0, 3).map(v => Math.min(255, Math.round(v * k))), c[3]];
const sub = (a, b) => a.map((v, i) => v - b[i]);
const add = (a, b) => a.map((v, i) => v + b[i]);
const mul = (a, k) => a.map(v => v * k);
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const unit = a => mul(a, 1 / (Math.hypot(...a) || 1));
const round = v => +v.toFixed(4);

/** Triangles with one colour function per face: `uv(normal, swatch, points)` returns a function from a point to skin coordinates. */
class Mesh {
  constructor(uv) { this.uv = uv; this.triangles = []; }
  face(points, swatch) {
    const c = cross(sub(points[1], points[0]), sub(points[2], points[0]));
    if (Math.hypot(...c) < 1e-6) return;
    const n = unit(c), uv = this.uv(n, swatch, points);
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

function skinOf(car) {
  const [w, h] = car.size, half = w / 2, [zl, zh] = car.z, yl = car.belly;
  const skin = new Skin();
  const toView = {
    side: (a, b) => [(a - zl) / (zh - zl), 1 - (b - yl) / (h - yl)],
    top: (a, b) => [(a - zl) / (zh - zl), 0.5 + b / w],
    front: (a, b) => [0.5 + a / w, 1 - (b - yl) / (h - yl)],
    back: (a, b) => [0.5 + a / w, 1 - (b - yl) / (h - yl)],
  };
  /** Fills a polygon given in metres: (z, y) on the side, (z, x) on top, (x, y) at the ends. */
  const fill = (view, points, colour) => {
    const [, , rw, rh] = REGION[view], c = typeof colour === 'string' ? C[colour] : colour;
    const p = points.map(([a, b]) => { const [u, v] = toView[view](a, b); return [u * rw, v * rh]; });
    skin.polygon(REGION[view], p, c);
  };
  const draw = { fill, rect: (view, a0, b0, a1, b1, c) => fill(view, [[a0, b0], [a1, b0], [a1, b1], [a0, b1]], c),
    /** Both ends mirrored about the middle. */
    pair: (view, x0, y0, x1, y1, c) => { draw.rect(view, x0, y0, x1, y1, c); draw.rect(view, -x1, y0, -x0, y1, c); },
    /** Two rows of `n` checks from (z, y) on, each 6 x 3 whole texels: `colour(i)` is that of the i-th. */
    checks: (z, y, n, colour) => { const [, , rw, rh] = REGION.side, [u, v] = toView.side(z, y), x0 = Math.round(u * rw), y0 = Math.round(v * rh);
      for (let i = 0; i < n; i++) { const [x, down] = [x0 + i * 6, y0 - 3 - (i % 2) * 3]; skin.polygon(REGION.side, [[x, down], [x + 6, down], [x + 6, down + 3], [x, down + 3]], C[colour(i)]); } } };
  for (const v of ['side', 'front', 'back']) draw.rect(v, -99, -99, 99, 99, car.base);
  draw.rect('top', -99, -99, 99, 99, car.base);
  car.skin(draw, { zl, zh, yl, h, half });
  // The dark lower edge, then the swatches. The last one is a colour of the car's own, 'extra'.
  SWATCH.forEach((name, k) => skin.block(64 + k * 4, 124, 4, 4, k === 15 && car.extra ? car.extra : C[name]));
  const views = {
    side: p => toView.side(p[2], p[1]), top: p => toView.top(p[2], p[0]), front: p => toView.front(p[0], p[1]), back: p => toView.back(p[0], p[1]),
  };
  const uv = (n, swatch, points) => {
    const name = Math.abs(n[0]) > 0.62 ? 'side' : n[1] > 0.42 ? 'top' : n[2] > 0 ? 'front' : 'back';
    const at = swatch ?? (n[1] < -0.75 ? 'trim' : innerWall(car, name, points));
    if (at) { const k = at === 'extra' ? 15 : SWATCH.indexOf(at); if (k < 0) throw new Error(at); return () => [(66 + k * 4) / SIZE, 126 / SIZE]; }
    const [rx, ry, rw, rh] = REGION[name], hi = name === 'back' ? rh - 4 : rh, clamp = (v, m) => Math.min(m - 0.5, Math.max(0.5, v));
    return p => { const [u, v] = views[name](p); return [(rx + clamp(u * rw, rw)) / SIZE, (ry + clamp(v * rh, hi)) / SIZE]; };
  };
  return { skin: skin.encode(), uv };
}

/** A hull through cross sections. Each is { z, low, mid, belt, top, width, roof } : the sides go up from `low` to `belt` at full
 *  width and lean in to `roof` (half width) at `top`. The opening over a wheel has six corners: at the foot, at the knee and on top. */
function loft(mesh, car, sections) {
  const r = car.wheelRadius, FOOT = r * 1.17, KNEE = [r * 0.98, r * 1.62], TOP = [r * 0.5, r * 2.13];
  const list = [...sections], off = (z, axle) => Math.abs(z - axle);
  const at = z => {
    const i = Math.max(0, Math.min(sections.length - 2, sections.findIndex(s => s.z > z) - 1)), [a, b] = [sections[i], sections[i + 1]], t = (z - a.z) / (b.z - a.z);
    return Object.fromEntries(Object.keys(a).map(k => [k, a[k] + (b[k] - a[k]) * t]));
  };
  // A section of the car's own that is near a corner takes its place.
  for (const axle of car.axles) for (const side of [-1, 1]) for (const [o, from, to] of [[FOOT, r, r * 1.3], [TOP[0], r * 0.35, r * 0.75]]) {
    const z = axle + o * side;
    if (z > sections[0].z + 0.03 && z < sections.at(-1).z - 0.03 && !sections.some(s => (s.z - axle) * side >= from && (s.z - axle) * side <= to)) list.push({ ...at(z), z });
  }
  list.sort((a, b) => a.z - b.z);
  // At a blunt end the side goes up to the edge of the bonnet: a slope between the two would cut into the lamps there.
  for (const i of [0, list.length - 1]) { const s = list[i]; if (s.top > s.belt && s.top - s.belt < 0.13) list[i] = { ...s, belt: s.top - 0.02, roof: Math.max(s.roof, s.width * 0.985 - 0.05) }; }
  const rings = list.map(s => {
    const axle = car.axles.find(z => off(s.z, z) <= r * 1.3), o = axle === undefined ? Infinity : off(s.z, axle), over = o < r;
    const edge = Math.min(o < TOP[0] ? TOP[1] : TOP[1] + (KNEE[1] - TOP[1]) * Math.min(1, (o - TOP[0]) / (KNEE[0] - TOP[0])), s.belt - 0.06);
    const mid = over ? [s.width, edge] : axle === undefined ? [s.width, Math.max(s.low + 0.02, s.mid)] : [s.width, edge, axle + Math.sign(s.z - axle) * Math.min(KNEE[0], o)];
    if (axle !== undefined && !over) car.sill = Math.max(car.sill ?? 0, s.low);
    return { z: s.z, over, ring: [over ? mid : [s.width * 0.9, s.low], mid, [s.width * 0.985, s.belt], [s.roof, s.top], [0, s.top + 0.02]] };
  });
  const p = (r, k, side) => [r.ring[k][0] * side, r.ring[k][1], r.ring[k][2] ?? r.z];
  for (let i = 0; i + 1 < rings.length; i++) {
    const [r, s] = [rings[i], rings[i + 1]], open = r.over || s.over, under = (r, j, s, k) => mesh.quad(p(r, j, 1), p(s, k, 1), p(s, k, -1), p(r, j, -1), 'trim');
    for (let k = open ? 1 : 0; k < 4; k++) {
      mesh.quad(p(r, k, 1), p(r, k + 1, 1), p(s, k + 1, 1), p(s, k, 1));
      mesh.quad(p(r, k, -1), p(s, k, -1), p(s, k + 1, -1), p(r, k + 1, -1));
    }
    if (r.over === s.over) under(r, 0, s, 0); else if (r.over) { under(r, 0, s, 1); under(s, 1, s, 0); } else { under(r, 0, r, 1); under(r, 1, s, 0); }
  }
  for (const [r, dir] of [[rings[0], -1], [rings.at(-1), 1]]) for (let k = 0; k < 4; k++) {
    const [a, b, c, d] = [p(r, k, -1), p(r, k, 1), p(r, k + 1, 1), p(r, k + 1, -1)];
    if (dir > 0) mesh.quad(a, b, c, d); else mesh.quad(b, a, d, c);
  }
}

/** Dark cores between the wheels, so that the arches are not see-through. */
function wells(mesh, car, top) {
  const x = car.track / 2 - 0.16, r = car.wheelRadius;
  for (const z of car.axles) mesh.box([-x, Math.max(car.belly, car.sill ?? 0) + 0.02, z - r * 1.3], [x, top, z + r * 1.3], 'trim', ['+y', '-y']);
}

/** Lockers beside a wheel: a box that is dark on the side towards it. */
function locker(mesh, from, to, dark) {
  mesh.box(from, to, null, ['+y', dark]);
  mesh.box(from, to, 'trim', ['+x', '-x', '+y', '-y', '+z', '-z'].filter(s => s !== dark));
}

const window = (d, points) => d.fill('side', points, 'glass');
/** Lamps, bumpers, plate and grille, the same for all. */
function ends(d, g, { headY, tailY, x0 = 0.52, x1 = 0.9, bumper = 0.24, up = 0.09, down = 0.08 }) {
  d.rect('front', -9, g.yl - 1, 9, g.yl + bumper, 'trim'); d.rect('back', -9, g.yl - 1, 9, g.yl + bumper, 'trim');
  d.rect('front', -0.45, headY - 0.1, 0.45, headY + 0.08, 'trim');
  d.pair('front', x0, headY - down, x1, headY + up, 'head'); d.pair('back', x0, tailY - 0.09, x1, tailY + 0.1, 'tail');
  d.pair('front', x1 - 0.08, headY - down, x1 + 0.03, headY + up, 'amber');
  d.rect('back', -0.26, tailY - 0.16, 0.26, tailY - 0.03, 'plate'); d.rect('front', -0.26, g.yl + 0.1, 0.26, g.yl + 0.22, 'plate');
}

function saloon(id, name, look) {
  const car = {
    id, name, size: [1.9, look.top, 4.86], z: [-2.44, 2.42], belly: 0.2, wheelRadius: 0.345, track: 1.62, axles: [1.42, -1.42], base: look.base,
    tuning: { massKg: look.mass, wheelbaseM: 2.84, trackM: 1.62, centerM: [0, 0.55, 0.06], grip: look.grip, corneringStiffnessN: 35000, brakeN: look.brake, handbrakeN: 5800,
      handbrakeGrip: 0.55, maxSteerRad: 0.52, drag: 0.44, rollingN: 27, rearDrive: 1, finalDrive: look.final, reverseRatio: 3.2, efficiency: 0.88, reverseLimitMps: look.reverse,
      ratios: [3.9, 2.35, 1.55, 1.16, 0.87, 0.7], torqueCurve: look.torque, launchRpm: 1700, shiftUpRpm: 6000, shiftDownRpm: 2300 },
    build(mesh) {
      const s = (z, belt, top, width, roof, low = 0.24) => ({ z, low, mid: 0.5, belt, top, width, roof });
      loft(mesh, car, [s(-2.42, 0.86, 0.94, 0.84, 0.72, 0.36), s(-2.22, 0.94, 1.0, 0.92, 0.78), s(-1.62, 0.97, 1.03, 0.94, 0.72), s(-0.86, 0.96, 1.4, 0.945, 0.6),
        s(-0.1, 0.94, 1.44, 0.945, 0.61), s(0.36, 0.93, 1.4, 0.945, 0.6), s(1.06, 0.92, 0.99, 0.94, 0.72), s(2.1, 0.8, 0.86, 0.9, 0.76), s(2.4, 0.66, 0.72, 0.8, 0.7, 0.32)]);
      wells(mesh, car, 0.74);
      for (const x of [-1, 1]) mesh.box([x > 0 ? 0.92 : -1.03, 0.95, 0.6], [x > 0 ? 1.03 : -0.92, 1.06, 0.72], 'trim');
      look.extra?.(mesh);
    },
    skin(d, g) {
      look.livery?.(d, g);
      d.rect('side', -9, g.yl - 1, 9, g.yl + 0.12, 'trim');
      window(d, [[0.88, 0.99], [0.34, 1.37], [-0.06, 1.41], [-0.06, 0.99]]); window(d, [[-0.14, 0.99], [-0.14, 1.41], [-0.84, 1.37], [-1.36, 1.01]]);
      for (const z of [0.86, -0.1, -1.0]) d.rect('side', z - 0.02, 0.36, z + 0.02, 0.96, shade(look.line ?? look.shut ?? C.paint, 0.55));
      for (const z of [-0.0, -0.96]) d.rect('side', z + 0.06, 0.83, z + 0.24, 0.87, 'trim');
      d.fill('top', [[1.04, -0.7], [0.36, -0.58], [0.36, 0.58], [1.04, 0.7]], 'glass'); d.fill('top', [[-1.6, -0.68], [-0.88, -0.56], [-0.88, 0.56], [-1.6, 0.68]], 'glass');
      // The bumpers go round the corners, and the lamps end below the edge of the bonnet.
      d.rect('side', 2.2, -9, 9, g.yl + 0.24, 'trim'); d.rect('side', -9, -9, -2.24, g.yl + 0.24, 'trim');
      d.fill('side', [[2.18, 0.53], [9, 0.53], [9, 0.68], [2.42, 0.68], [2.18, 0.73]], 'head'); d.rect('side', -9, 0.72, -2.28, 0.9, 'tail');
      d.fill('front', [[-0.72, 1.0], [-0.58, 1.38], [0.58, 1.38], [0.72, 1.0]], 'glass'); d.fill('back', [[-0.7, 1.04], [-0.58, 1.36], [0.58, 1.36], [0.7, 1.04]], 'glass');
      ends(d, g, { headY: 0.6, tailY: 0.8, up: 0.08, down: 0.07 });
    },
  };
  return car;
}

/** A light bar: red on the left half, blue on the right, white in the middle. */
const bar = (mesh, y, z, half, deep = 0.13) => {
  mesh.box([-half, y, z - deep], [half, y + 0.04, z + deep], 'black');
  mesh.box([0.1, y + 0.04, z - deep * 0.9], [half, y + 0.15, z + deep * 0.9], 'red', ['-y']);
  mesh.box([-half, y + 0.04, z - deep * 0.9], [-0.1, y + 0.15, z + deep * 0.9], 'blue', ['-y']);
  mesh.box([-0.1, y + 0.04, z - deep * 0.8], [0.1, y + 0.13, z + deep * 0.8], 'white', ['-y']);
};

const CARS = [
  saloon('police_saloon', 'Patrol Saloon', {
    base: 'navy', top: 1.66, mass: 1780, grip: 1.04, brake: 7400, reverse: 13, final: 3.35, line: C.white,
    torque: [[800, 190], [1600, 330], [3000, 400], [4800, 385], [6000, 320], [6600, 0]],
    livery(d) {
      d.rect('side', -1.0, 0.32, 0.86, 1.6, 'white'); d.rect('top', -0.88, -0.62, 0.36, 0.62, 'white');
      // A band of checks along the side, ours alone.
      d.checks(-2.1, 0.62, 17, i => (i > 4 && i < 13 ? 'navy' : 'white'));
    },
    extra(mesh) { bar(mesh, 1.46, -0.1, 0.6); for (const x of [-0.28, 0.28]) mesh.box([x - 0.03, 0.4, 2.36], [x + 0.03, 0.82, 2.46], 'black'); mesh.box([-0.42, 0.52, 2.42], [0.42, 0.58, 2.47], 'black'); },
  }),
  saloon('city_taxi', 'City Taxi', {
    base: 'yellow', top: 1.62, mass: 1560, grip: 0.96, brake: 5600, reverse: 9, final: 3.7, shut: C.yellow,
    torque: [[800, 130], [1600, 195], [3000, 230], [4600, 220], [5800, 180], [6400, 0]],
    livery(d) { d.checks(-2.0, 0.68, 17, () => 'black'); },
    extra(mesh) { mesh.box([-0.3, 1.45, -0.18], [0.3, 1.48, 0.06], 'black'); mesh.box([-0.27, 1.48, -0.15], [0.27, 1.62, 0.03], 'white', ['-y']); },
  }),
  {
    id: 'ambulance_van', name: 'Ambulance', size: [2.2, 2.95, 6.3], z: [-3.35, 2.95], belly: 0.28, wheelRadius: 0.39, track: 1.78, axles: [1.95, -1.85], inner: { front: 'white', back: 'white' }, base: 'white',
    tuning: { massKg: 3900, wheelbaseM: 3.8, trackM: 1.78, centerM: [0, 0.92, 0.05], grip: 0.86, corneringStiffnessN: 76000, brakeN: 10500, handbrakeN: 9500, handbrakeGrip: 0.56, maxSteerRad: 0.6,
      drag: 1.5, rollingN: 70, rearDrive: 1, finalDrive: 3.7, reverseRatio: 4.2, efficiency: 0.86, reverseLimitMps: 8, ratios: [4.7, 2.7, 1.75, 1.25, 0.95, 0.74],
      torqueCurve: [[700, 260], [1500, 520], [2600, 540], [3600, 460], [4400, 0]], launchRpm: 1500, shiftUpRpm: 3900, shiftDownRpm: 1700 },
    build(mesh) {
      const s = (z, belt, top, width, roof, low = 0.34) => ({ z, low, mid: 0.6, belt, top, width, roof });
      loft(mesh, this, [s(0.3, 1.35, 2.28, 1.0, 0.86), s(1.12, 1.3, 2.26, 1.0, 0.82), s(1.86, 1.24, 1.36, 1.0, 0.86), s(2.7, 1.08, 1.16, 0.96, 0.84), s(2.94, 0.86, 0.96, 0.88, 0.76, 0.42)]);
      mesh.box([-1.1, 0.56, -3.32], [1.1, 2.72, 0.42], null);
      mesh.box([-0.9, 0.3, -3.3], [0.9, 0.56, -2.4], 'trim', ['+y']); mesh.box([-0.9, 0.3, -1.3], [0.9, 0.56, 0.3], 'trim', ['+y']);
      wells(mesh, this, 1.0);
      bar(mesh, 2.28, 1.0, 0.72);
      for (const x of [-1, 1]) for (const z of [-3.2, 0.2]) mesh.box([x * 0.98 - 0.12, 2.72, z - 0.1], [x * 0.98 + 0.12, 2.84, z + 0.1], x > 0 ? 'red' : 'blue', ['-y']);
      mesh.box([-0.5, 2.72, -2.2], [0.5, 2.95, -1.2], 'grey', ['-y']);
      for (const x of [-1, 1]) mesh.box([x > 0 ? 1.0 : -1.2, 1.32, 1.5], [x > 0 ? 1.2 : -1.0, 1.66, 1.62], 'trim');
    },
    skin(d, g) {
      d.rect('side', -9, g.yl - 1, 9, 0.52, 'trim');
      d.fill('side', [[-9, 0.98], [-9, 1.3], [0.8, 1.3], [1.84, 1.18], [2.6, 1.04], [2.6, 0.98]], 'orange'); d.rect('side', -9, 1.34, 0.42, 1.4, 'navy');
      window(d, [[1.72, 1.42], [1.14, 2.14], [0.62, 2.18], [0.62, 1.42]]);
      window(d, [[-1.5, 1.72], [-1.5, 2.3], [-0.55, 2.3], [-0.55, 1.72]]);
      for (const z of [0.5, -0.4, -1.7]) d.rect('side', z - 0.025, 0.6, z + 0.025, 2.5, 'grey');
      d.rect('side', 0.62, 1.2, 0.82, 1.25, 'trim'); d.rect('side', -3.3, 0.7, -3.15, 0.95, 'tail'); d.fill('side', [[2.7, 0.75], [9, 0.75], [9, 0.91], [2.92, 0.91], [2.7, 0.98]], 'head');
      d.fill('top', [[1.84, -0.82], [1.14, -0.8], [1.14, 0.8], [1.84, 0.82]], 'glass');
      d.fill('front', [[-0.84, 1.4], [-0.76, 2.18], [0.76, 2.18], [0.84, 1.4]], 'glass'); d.rect('front', -9, 2.34, 9, 2.6, 'orange');
      d.rect('back', -9, 0.98, 9, 1.3, 'orange'); d.rect('back', -0.02, 0.6, 0.02, 2.6, 'grey'); d.pair('back', 0.14, 1.7, 0.76, 2.28, 'glass');
      ends(d, g, { headY: 0.83, tailY: 0.8, x0: 0.56, x1: 0.86, bumper: 0.3 });
      d.pair('back', 0.92, 2.36, 1.06, 2.56, 'tail');
    },
  },
  {
    id: 'fire_engine', name: 'Fire Engine', size: [2.5, 3.2, 8.4], z: [-4.35, 4.05], belly: 0.34, wheelRadius: 0.5, track: 2.0, axles: [2.55, -1.95], inner: { front: 'red', back: 'red' }, base: 'red',
    tuning: { massKg: 11800, wheelbaseM: 4.5, trackM: 2.0, centerM: [0, 1.25, 0.1], grip: 0.8, corneringStiffnessN: 215000, brakeN: 27000, handbrakeN: 26000, handbrakeGrip: 0.56, maxSteerRad: 0.66,
      drag: 3.6, rollingN: 200, rearDrive: 1, finalDrive: 4.0, reverseRatio: 5.6, efficiency: 0.86, reverseLimitMps: 6, ratios: [6.6, 4.1, 2.7, 1.85, 1.35, 1],
      torqueCurve: [[650, 700], [1100, 1350], [1700, 1400], [2300, 1150], [2600, 0]], launchRpm: 1100, shiftUpRpm: 2300, shiftDownRpm: 1150 },
    build(mesh) {
      const s = (z, belt, top, width, roof, low = 0.42) => ({ z, low, mid: 0.8, belt, top, width, roof });
      loft(mesh, this, [s(0.95, 1.7, 2.86, 1.24, 1.16), s(3.3, 1.66, 2.86, 1.24, 1.14), s(3.84, 1.6, 2.72, 1.22, 1.08), s(4.02, 1.4, 1.56, 1.18, 1.12, 0.46)]);
      mesh.box([-1.25, 1.08, -4.32], [1.25, 2.72, 0.86], null);
      for (const [a, b, dark] of [[-4.3, -2.62, '+z'], [-1.28, 0.86, '-z']]) locker(mesh, [-1.2, 0.46, a], [1.2, 1.08, b], dark);
      between(mesh, this.wheelRadius, -1.95, 1.2, [-2.62, -1.28], 0.46, 1.08);
      wells(mesh, this, 1.3);
      bar(mesh, 2.88, 2.9, 1.0, 0.17);
      for (const x of [-1, 1]) mesh.box([x * 1.08 - 0.12, 2.72, -4.28], [x * 1.08 + 0.12, 2.86, -4.04], x > 0 ? 'red' : 'blue', ['-y']);
      // The ladder: two rails and rungs, with its turntable at the back.
      mesh.box([-0.55, 2.72, -3.6], [0.55, 2.86, -2.5], 'metal', ['-y']);
      for (const x of [-0.36, 0.36]) mesh.box([x - 0.05, 2.9, -4.2], [x + 0.05, 3.06, 1.9], 'metal');
      for (let z = -4.0; z < 1.8; z += 0.55) mesh.box([-0.31, 2.95, z], [0.31, 3.0, z + 0.07], 'metal');
      for (const x of [-1, 1]) mesh.box([x > 0 ? 1.24 : -1.42, 1.75, 3.5], [x > 0 ? 1.42 : -1.24, 2.25, 3.62], 'trim');
    },
    skin(d, g) {
      d.rect('side', -9, g.yl - 1, 9, 0.56, 'trim'); d.rect('side', -9, 1.14, 9, 1.34, 'white'); d.rect('side', -9, 1.2, 9, 1.26, 'yellow');
      window(d, [[3.72, 1.74], [3.4, 2.62], [2.62, 2.66], [2.62, 1.74]]); window(d, [[2.42, 1.78], [2.42, 2.66], [1.3, 2.66], [1.3, 1.78]]);
      for (const z of [2.52, 1.16]) d.rect('side', z - 0.03, 0.62, z + 0.03, 2.7, shade(C.red, 0.55));
      // Roller shutters over the lockers.
      for (const [a, b] of [[-0.4, 0.7], [-1.62, -0.55], [-2.86, -1.78], [-4.1, -3.0]]) { d.rect('side', a, 1.42, b, 2.5, 'metal'); for (let y = 1.55; y < 2.5; y += 0.24) d.rect('side', a, y, b, y + 0.07, 'grey'); }
      d.rect('top', 3.0, -9, 9, 9, 'white'); d.fill('front', [[-1.1, 1.72], [-1.04, 2.62], [1.04, 2.62], [1.1, 1.72]], 'glass'); d.rect('front', -0.03, 1.72, 0.03, 2.62, 'red');
      d.rect('front', -9, 1.3, 9, 1.42, 'white');
      d.rect('back', -0.75, 1.42, 0.75, 2.5, 'metal'); for (let y = 1.55; y < 2.5; y += 0.24) d.rect('back', -0.75, y, 0.75, y + 0.07, 'grey');
      for (let i = 0; i < 8; i++) d.rect('back', -1.25 + i * 0.32, 1.12, -1.09 + i * 0.32, 1.34, i % 2 ? 'yellow' : 'white');
      ends(d, g, { headY: 1.0, tailY: 0.96, x0: 0.72, x1: 1.08, bumper: 0.34 });
    },
  },
  {
    id: 'dray_box', name: 'Dray Box Truck', size: [2.36, 3.1, 6.7], z: [-3.75, 2.95], belly: 0.32, wheelRadius: 0.42, track: 1.86, axles: [1.95, -2.0], inner: { front: 'white' }, base: 'white',
    tuning: { massKg: 4600, wheelbaseM: 3.95, trackM: 1.86, centerM: [0, 1.05, 0.1], grip: 0.8, corneringStiffnessN: 92000, brakeN: 10800, handbrakeN: 11500, handbrakeGrip: 0.56, maxSteerRad: 0.66,
      drag: 2.7, rollingN: 95, rearDrive: 1, finalDrive: 4.1, reverseRatio: 5.2, efficiency: 0.86, reverseLimitMps: 6, ratios: [5.8, 3.4, 2.15, 1.5, 1.12, 0.88],
      torqueCurve: [[650, 260], [1300, 500], [2000, 510], [2800, 420], [3300, 0]], launchRpm: 1200, shiftUpRpm: 2900, shiftDownRpm: 1300 },
    build(mesh) {
      const s = (z, belt, top, width, roof, low = 0.38) => ({ z, low, mid: 0.7, belt, top, width, roof });
      loft(mesh, this, [s(0.92, 1.4, 2.3, 1.05, 0.94), s(1.9, 1.38, 2.28, 1.05, 0.9), s(2.6, 1.3, 1.46, 1.03, 0.92), s(2.93, 1.02, 1.1, 0.98, 0.88, 0.44)]);
      mesh.box([-1.18, 0.86, -3.72], [1.18, 3.1, 0.78], null);
      mesh.box([-0.42, 0.5, -3.7], [0.42, 0.86, 0.95], 'trim', ['+y']); mesh.box([-1.1, 0.42, -3.74], [1.1, 0.54, -3.62], 'trim');
      wells(mesh, this, 0.86);
      for (const x of [-1, 1]) mesh.box([x > 0 ? 1.05 : -1.26, 1.45, 2.1], [x > 0 ? 1.26 : -1.05, 1.9, 2.2], 'trim');
    },
    skin(d, g) {
      // The cab takes the body paint, the box stays white with a grey frame.
      d.rect('side', 0.86, -9, 9, 9, 'paint'); d.rect('top', 0.86, -9, 9, 9, 'paint'); d.rect('front', -1.04, -9, 1.04, 2.32, 'paint');
      d.rect('side', -9, g.yl - 1, 9, 0.5, 'trim');
      for (const [a, b] of [[-3.75, 0.95], [-3.75, 2.98]]) d.rect('side', a, b - 0.09, 0.8, b + 0.12, 'grey'); for (const z of [-3.7, -2.2, -0.72, 0.72]) d.rect('side', z - 0.035, 0.86, z + 0.035, 3.1, 'grey');
      d.fill('side', [[-3.3, 1.55], [-0.2, 1.55], [0.3, 2.0], [-2.8, 2.0]], 'orange');
      window(d, [[2.46, 1.5], [1.94, 2.18], [1.26, 2.2], [1.26, 1.5]]);
      for (const z of [1.16]) d.rect('side', z - 0.025, 0.6, z + 0.025, 2.2, shade(C.paint, 0.55)); d.rect('side', 1.26, 1.24, 1.46, 1.29, 'trim');
      d.rect('side', 2.72, 0.82, 9, 0.99, 'head'); d.fill('top', [[2.58, -0.9], [1.94, -0.86], [1.94, 0.86], [2.58, 0.9]], 'glass');
      d.fill('front', [[-0.9, 1.48], [-0.86, 2.2], [0.86, 2.2], [0.9, 1.48]], 'glass');
      // The box ends above the frame: lamps and plate are on its sill, under the shutter.
      d.rect('back', -1.1, 1.14, 1.1, 3.0, 'metal'); for (let y = 1.3; y < 3; y += 0.3) d.rect('back', -1.1, y, 1.1, y + 0.07, 'grey');
      ends(d, g, { headY: 0.9, tailY: 0.99, x0: 0.72, x1: 1.06, bumper: 0.2 }); d.rect('back', -0.26, 0.88, 0.26, 1.03, 'plate');
    },
  },
  {
    id: 'tow_truck', name: 'Tow Truck', size: [2.36, 2.7, 6.7], z: [-3.75, 2.95], belly: 0.32, wheelRadius: 0.42, track: 1.86, axles: [1.95, -2.0], inner: { front: 'yellow' }, pane: { back: 1.35 }, base: 'yellow',
    tuning: { massKg: 5200, wheelbaseM: 3.95, trackM: 1.86, centerM: [0, 0.95, 0.05], grip: 0.82, corneringStiffnessN: 100000, brakeN: 12200, handbrakeN: 12800, handbrakeGrip: 0.56, maxSteerRad: 0.66,
      drag: 2.4, rollingN: 105, rearDrive: 1, finalDrive: 4.3, reverseRatio: 5.4, efficiency: 0.86, reverseLimitMps: 6, ratios: [5.8, 3.4, 2.15, 1.5, 1.12, 0.88],
      torqueCurve: [[650, 320], [1300, 600], [2000, 610], [2800, 480], [3300, 0]], launchRpm: 1200, shiftUpRpm: 2900, shiftDownRpm: 1300 },
    build(mesh) {
      const s = (z, belt, top, width, roof, low = 0.38) => ({ z, low, mid: 0.7, belt, top, width, roof });
      loft(mesh, this, [s(0.92, 1.4, 2.3, 1.05, 0.94), s(1.9, 1.38, 2.28, 1.05, 0.9), s(2.6, 1.3, 1.46, 1.03, 0.92), s(2.93, 1.02, 1.1, 0.98, 0.88, 0.44)]);
      // The deck with lockers under it, and low sides.
      mesh.box([-1.18, 0.9, -3.5], [1.18, 1.12, 0.8], null);
      for (const [a, b, dark] of [[-1.3, 0.8, '-z'], [-3.5, -2.62, '+z']]) locker(mesh, [-1.12, 0.46, a], [1.12, 0.9, b], dark);
      between(mesh, this.wheelRadius, -2.0, 1.12, [-2.62, -1.3], 0.46, 0.9);
      for (const x of [-1, 1]) mesh.box([x > 0 ? 1.06 : -1.18, 1.12, -3.0], [x > 0 ? 1.18 : -1.06, 1.36, 0.8], null, ['-y']);
      mesh.box([-0.42, 0.5, -2.62], [0.42, 0.9, -1.3], 'trim', ['+y']);
      wells(mesh, this, 0.9);
      // The crane: a post with the winch, the boom, its two struts, the rope and the hook.
      mesh.box([-0.5, 1.12, -0.35], [0.5, 1.72, 0.35], 'grey', ['-y']); mesh.tube([-0.62, 1.5, 0], [0.62, 1.5, 0], 0.17, 0.17, 8, 'black');
      mesh.tube([0, 1.5, -0.2], [0, 2.56, -3.4], 0.13, 0.1, 6, 'orange');
      for (const x of [-0.62, 0.62]) mesh.tube([x, 1.12, -2.5], [0, 2.4, -2.95], 0.06, 0.05, 5, 'metal');
      mesh.tube([-0.12, 2.56, -3.4], [0.12, 2.56, -3.4], 0.14, 0.14, 8, 'black');
      mesh.tube([0, 2.5, -3.52], [0, 1.42, -3.52], 0.025, 0.025, 4, 'black'); mesh.box([-0.07, 1.22, -3.6], [0.07, 1.42, -3.45], 'metal');
      // The fork that lifts the wheels.
      mesh.box([-0.12, 0.42, -3.72], [0.12, 0.56, -3.4], 'grey'); mesh.box([-0.95, 0.4, -3.74], [0.95, 0.52, -3.6], 'grey');
      // Amber lights on the roof and at the back.
      mesh.box([-0.62, 2.28, 1.27], [0.62, 2.32, 1.53], 'black');
      for (const x of [-1, 1]) { mesh.box([x > 0 ? 0.14 : -0.6, 2.32, 1.29], [x > 0 ? 0.6 : -0.14, 2.46, 1.51], 'amber', ['-y']); mesh.box([x * 1.1 - 0.08, 1.36, -3.0], [x * 1.1 + 0.08, 1.5, -2.84], 'amber', ['-y']); }
      for (const x of [-1, 1]) mesh.box([x > 0 ? 1.05 : -1.26, 1.45, 2.1], [x > 0 ? 1.26 : -1.05, 1.9, 2.2], 'trim');
    },
    skin(d, g) {
      // The cab takes the body paint; the deck is yellow with a band of black and yellow at its edge.
      d.rect('side', 0.86, -9, 9, 9, 'paint'); d.rect('top', 0.86, -9, 9, 9, 'paint'); d.rect('front', -1.06, -9, 1.06, 9, 'paint');
      d.rect('side', -9, g.yl - 1, 9, 0.5, 'trim'); d.rect('top', -3.4, -1.02, 0.78, 1.02, 'grey');
      for (let i = 0; i < 9; i++) d.fill('side', [[-3.5 + i * 0.48, 0.9], [-3.26 + i * 0.48, 0.9], [-3.14 + i * 0.48, 1.12], [-3.38 + i * 0.48, 1.12]], 'black');
      for (const [a, b] of [[-1.2, -0.3], [-0.22, 0.7]]) d.rect('side', a, 0.54, b, 0.84, 'metal');
      window(d, [[2.46, 1.5], [1.94, 2.18], [1.26, 2.2], [1.26, 1.5]]);
      d.rect('side', 1.135, 0.6, 1.185, 2.2, shade(C.paint, 0.55)); d.rect('side', 1.26, 1.24, 1.46, 1.29, 'trim');
      d.rect('side', 2.72, 0.82, 9, 0.99, 'head'); d.fill('top', [[2.58, -0.9], [1.94, -0.86], [1.94, 0.86], [2.58, 0.9]], 'glass');
      d.fill('front', [[-0.9, 1.48], [-0.86, 2.2], [0.86, 2.2], [0.9, 1.48]], 'glass');
      d.rect('back', -1.06, 1.3, 1.06, 9, 'paint'); d.pair('back', 0.1, 1.55, 0.78, 2.16, 'glass'); for (let i = 0; i < 8; i++) d.rect('back', -1.18 + i * 0.3, 0.92, -1.03 + i * 0.3, 1.1, 'black');
      ends(d, g, { headY: 0.9, tailY: 0.72, x0: 0.7, x1: 1.02, bumper: 0.2 });
    },
  },
  {
    // The farm's: small wheels in front and big ones behind, each as large as its hub is high. The game draws all four.
    id: 'burdock_tractor', name: 'Burdock Tractor', size: [2.1, 2.62, 4.3], z: [-2.6, 1.7], ends: [-1.4, 1.7], belly: 0.36, wheelRadius: 0.42, rearHub: 0.8, track: 1.56, axles: [1.15, -1.05], base: 'paint',
    seats: [[0.24, 1.14, -0.8], [-0.28, 1.14, -0.8]],
    tuning: { massKg: 2600, wheelbaseM: 2.2, trackM: 1.56, centerM: [0, 0.8, -0.2], grip: 0.92, corneringStiffnessN: 60000, brakeN: 9000, handbrakeN: 9000, handbrakeGrip: 0.6, maxSteerRad: 0.78,
      drag: 5.5, rollingN: 110, rearDrive: 1, finalDrive: 6.4, reverseRatio: 6.0, efficiency: 0.84, reverseLimitMps: 4, ratios: [5.2, 3.5, 2.4, 1.7, 1.2],
      torqueCurve: [[600, 210], [1100, 330], [1700, 330], [2200, 260], [2600, 0]], launchRpm: 1000, shiftUpRpm: 2150, shiftDownRpm: 1000 },
    build(mesh) {
      // Bonnet with a sloped nose, the engine under it, the axle in front.
      mesh.box([-0.34, 0.86, 0.3], [0.34, 1.42, 1.3], null);
      const nose = [[-0.34, 0.86, 1.3], [0.34, 0.86, 1.3], [0.34, 1.42, 1.3], [-0.34, 1.42, 1.3], [-0.3, 0.9, 1.68], [0.3, 0.9, 1.68], [0.3, 1.32, 1.68], [-0.3, 1.32, 1.68]];
      for (const [a, b, c, d] of [[4, 5, 6, 7], [1, 2, 6, 5], [0, 4, 7, 3], [3, 7, 6, 2], [0, 1, 5, 4]]) mesh.quad(nose[a], nose[b], nose[c], nose[d]);
      mesh.box([-0.24, 0.46, -1.2], [0.24, 0.86, 1.5], 'grey'); mesh.box([-0.66, 0.36, 1.06], [0.66, 0.5, 1.24], 'trim');
      mesh.tube([-0.24, 1.42, 0.85], [-0.24, 2.05, 0.85], 0.045, 0.045, 6, 'metal'); mesh.tube([-0.24, 2.05, 0.85], [-0.24, 2.2, 0.8], 0.06, 0.05, 6, 'trim');
      // The floor, the bench for two, the wheel, and a roof on four posts.
      mesh.box([-0.56, 0.72, -1.35], [0.56, 0.86, 0.3], 'trim'); mesh.box([-0.5, 0.86, -1.1], [0.5, 1.1, -0.62], 'black'); mesh.box([-0.5, 1.1, -1.18], [0.5, 1.5, -1.06], 'black');
      mesh.tube([0.24, 1.2, 0.3], [0.24, 1.42, 0.02], 0.03, 0.03, 5, 'trim'); mesh.tube([0.24, 1.4, 0.03], [0.24, 1.43, 0.0], 0.19, 0.19, 9, 'black');
      for (const x of [-0.54, 0.54]) for (const z of [-1.22, 0.26]) mesh.box([x - 0.035, 0.86, z - 0.035], [x + 0.035, 2.5, z + 0.035], 'trim', ['+y', '-y']);
      mesh.box([-0.68, 2.5, -1.36], [0.68, 2.62, 0.42], 'white');
      mesh.box([-0.52, 1.42, 0.25], [0.52, 1.46, 0.3], 'trim'); mesh.box([-0.52, 0.86, -1.26], [0.52, 1.3, -1.2], null);
      for (const x of [-1, 1]) {
        const side = (a, b) => [Math.min(x * a, x * b), Math.max(x * a, x * b)];
        // Mudguards with a lamp each, and a step.
        const [m0, m1] = side(0.56, 1.03);
        mesh.box([m0, 1.64, -1.5], [m1, 1.7, -0.6], null); mesh.quad([m0, 1.7, -0.6], [m0, 1.4, -0.24], [m1, 1.4, -0.24], [m1, 1.7, -0.6]); mesh.quad([m1, 1.64, -0.6], [m1, 1.34, -0.24], [m0, 1.34, -0.24], [m0, 1.64, -0.6], 'trim');
        mesh.box([x * 0.92 - 0.08, 1.7, -0.7], [x * 0.92 + 0.08, 1.82, -0.6], 'amber'); mesh.box([x * 0.92 - 0.08, 1.54, -1.54], [x * 0.92 + 0.08, 1.64, -1.5], 'tail');
        mesh.box([x * 0.22 - 0.07, 1.06, 1.66], [x * 0.22 + 0.07, 1.2, 1.7], 'head'); mesh.box([x * 0.42 - 0.12, 0.5, -0.1], [x * 0.42 + 0.12, 0.54, 0.16], 'trim');
        mesh.box([x * 0.42 - 0.03, 0.5, -2.05], [x * 0.42 + 0.03, 0.56, -1.2], 'metal');
      }
      mesh.box([-0.2, 0.92, 1.66], [0.2, 1.02, 1.695], 'black'); mesh.box([-0.3, 1.24, 1.66], [0.3, 1.3, 1.7], 'metal');
      // The harrow it carries: two beams and their teeth.
      for (const z of [-2.02, -2.5]) { mesh.box([-1.02, 0.46, z - 0.05], [1.02, 0.56, z + 0.05], 'orange'); for (let i = 0; i < 8; i++) { const px = -0.96 + i * 0.274 + (z < -2.3 ? 0 : 0.03); mesh.tube([px, 0.48, z], [px, 0.1, z - 0.07], 0.035, 0.012, 3, 'metal', false); } }
      for (const px of [-0.8, 0, 0.8]) mesh.box([px - 0.04, 0.47, -2.5], [px + 0.04, 0.55, -2.02], 'orange');
      mesh.tube([0, 1.1, -1.24], [0, 0.56, -2.3], 0.03, 0.03, 4, 'metal');
    },
    skin(d) {
      // A pale stripe along the bonnet, and slits for air.
      d.rect('side', 0.3, 1.26, 9, 1.33, 'white'); for (let i = 0; i < 4; i++) d.rect('side', 0.5 + i * 0.18, 0.96, 0.6 + i * 0.18, 1.2, 'trim');
      d.rect('front', -0.26, 0.92, 0.26, 1.28, 'trim'); d.rect('back', -0.2, 1.0, 0.2, 1.16, 'plate');
    },
  },
];

CARS.push(...moreCars({ loft, wells, window, ends, shade, C }));

function makeCar(car) {
  const { skin, uv } = skinOf(car), mesh = new Mesh(uv);
  car.build(mesh);
  const x = car.track / 2, r = car.wheelRadius, [f, b] = car.axles;
  return { skin, triangles: mesh.triangles, out: {
    schema: 'opencity-bevy.car.v1', id: car.id, name: car.name, source: { made: 'crates/oc-vehicles/tools/make-vehicles.mjs', licence: 'MIT' }, size: car.size, z: car.z, belly: car.belly,
    wheelRadius: r, wheels: [[-x, r, f], [x, r, f], [-x, car.rearHub ?? r, b], [x, car.rearHub ?? r, b]], engineGain: 1, tuning: car.tuning, ...(car.seats && { seats: car.seats }),
    plates: [1, -1].map(end => plateHeight(mesh.triangles, skin, end)), vertices: mesh.triangles.flat() } };
}

// ---- motorbikes ---------------------------------------------------------------------------------------------------------

const GRID = ['paint', 'accent', 'black', 'metal', 'grey', 'seat', 'rubber', 'glass', 'head', 'tail', 'amber', 'dark'];
const BIKES = [
  { id: 'basalt_roadster', wheelbase: 1.42, radius: [0.305, 0.315], tyre: [0.12, 0.18], top: [0, 0.92, 0.3814], low: [0, 0.7, 0.4839], grip: [0.34, 1.0, 0.33], lamp: [0, 0.93, 0.55], tail: [0, 0.8, -0.93],
    seat: 0.8, peg: [0.19, 0.32, -0.14], accent: [181, 86, 46, 255], big: 1 },
  { id: 'pip_commuter', wheelbase: 1.29, radius: [0.295, 0.295], tyre: [0.09, 0.11], top: [0, 0.9, 0.32], low: [0, 0.68, 0.425], grip: [0.32, 0.98, 0.27], lamp: [0, 0.9, 0.48], tail: [0, 0.76, -0.85],
    seat: 0.77, peg: [0.18, 0.31, -0.08], accent: [210, 206, 192, 255], big: 0.78 },
];

BIKES.push(...moreBikes);

function makeBike(b) {
  const colour = { paint: C.paint, accent: b.accent, black: C.black, metal: C.metal, grey: C.grey, seat: [44, 38, 36, 255], rubber: [34, 35, 38, 255], glass: C.glass, head: C.head, tail: C.tail, amber: C.amber, dark: [58, 60, 64, 255] };
  const skin = new Uint8Array(SIZE * SIZE * 4);
  for (let y = 0; y < SIZE; y++) for (let x = 0; x < SIZE; x++) skin.set(colour[GRID[(y >> 4) * 8 + (x >> 4)]] ?? C.trim, (y * SIZE + x) * 4);
  const uv = (_, s) => { const k = GRID.indexOf(s); if (k < 0) throw new Error(`no swatch ${s}`); return () => [((k % 8) * 16 + 8) / SIZE, ((k >> 3) * 16 + 8) / SIZE]; };
  const body = new Mesh(uv), front = new Mesh(uv), wheels = [new Mesh(uv), new Mesh(uv)];
  const k = b.big, rear = [0, b.radius[1], -b.wheelbase / 2], nose = [0, b.radius[0], b.wheelbase / 2], s = b.seat, both = f => [-1, 1].forEach(f);
  // Engine, frame and swing arm.
  body.box([-0.16 * k, 0.24, -0.12], [0.16 * k, 0.52, 0.24 * k + 0.02], 'dark');
  body.box([-0.11 * k, 0.5, 0.0], [0.11 * k, 0.68, 0.22 * k], 'metal'); body.box([-0.2 * k, 0.3, -0.04], [0.2 * k, 0.42, 0.12], 'grey');
  both(x => {
    body.tube([x * 0.06, s - 0.1, 0.3], [x * 0.1, 0.42, -0.16], 0.022, 0.022, 4, 'black'); body.tube([x * 0.05, 0.72, 0.4], [x * 0.09, 0.3, 0.22], 0.02, 0.02, 4, 'black');
    body.tube([x * 0.12, 0.4, -0.14], [x * 0.13, rear[1], rear[2]], 0.028, 0.022, 4, 'metal'); body.tube([x * 0.1, 0.68, -0.3], [x * 0.13, rear[1] + 0.05, rear[2] + 0.04], 0.018, 0.018, 4, 'black');
    body.tube([x * 0.09, 0.42, -0.2], [x * 0.09, s - 0.08, b.tail[2] + 0.22], 0.018, 0.018, 4, 'black'); body.box([Math.min(x * 0.12, x * 0.25), 0.3, b.peg[2] - 0.03], [Math.max(x * 0.12, x * 0.25), 0.335, b.peg[2] + 0.03], 'black');
  });
  // Exhaust on the right (-x).
  body.tube([-0.12, 0.44, 0.24], [-0.15, 0.27, 0.05], 0.03, 0.03, 5, 'metal'); body.tube([-0.15, 0.27, 0.05], [-0.18, 0.36, rear[2] + 0.12], 0.034, 0.055 * k + 0.008, 6, 'metal');
  // Tank, seat and tail as short lofts of boxes.
  const wedge = (z0, z1, lo0, hi0, w0, lo1, hi1, w1, sw) => {
    const p = [[-w0, lo0, z0], [w0, lo0, z0], [w0 * 0.72, hi0, z0], [-w0 * 0.72, hi0, z0], [-w1, lo1, z1], [w1, lo1, z1], [w1 * 0.72, hi1, z1], [-w1 * 0.72, hi1, z1]];
    body.quad(p[1], p[0], p[3], p[2], sw); body.quad(p[4], p[5], p[6], p[7], sw); body.quad(p[1], p[2], p[6], p[5], sw); body.quad(p[0], p[4], p[7], p[3], sw); body.quad(p[3], p[7], p[6], p[2], sw); body.quad(p[0], p[1], p[5], p[4], sw);
  };
  wedge(-0.02, 0.18, s - 0.14, s + 0.05, 0.11 * k + 0.02, s - 0.16, s + 0.17, 0.16 * k + 0.02, 'paint'); wedge(0.18, 0.4, s - 0.16, s + 0.17, 0.16 * k + 0.02, s - 0.06, s + 0.1, 0.09 * k + 0.02, 'paint');
  wedge(-0.44, -0.02, s - 0.07, s + 0.02, 0.14, s - 0.1, s, 0.11, 'seat'); wedge(-0.72, -0.44, s - 0.04, s + 0.05, 0.1, s - 0.08, s + 0.04, 0.13, 'seat');
  wedge(b.tail[2] + 0.02, -0.4, s - 0.05, s + 0.03, 0.06, s - 0.14, s - 0.03, 0.13, 'paint'); wedge(-0.3, 0.06, 0.46, s - 0.1, 0.12, 0.44, s - 0.12, 0.12, 'accent');
  body.box([-0.06, b.tail[1] - 0.05, b.tail[2] - 0.01], [0.06, b.tail[1] + 0.02, b.tail[2] + 0.03], 'tail'); body.tube([0, s - 0.08, b.tail[2] + 0.08], [0, rear[1] + 0.2, b.tail[2] - 0.02], 0.02, 0.05, 4, 'black');
  both(x => body.box([x * 0.12 - 0.025, s - 0.1, b.tail[2] + 0.02], [x * 0.12 + 0.025, s - 0.05, b.tail[2] + 0.06], 'amber'));
  // What turns with the bars, in the bike's own frame with the bars straight.
  const axis = unit(sub(b.top, b.low));
  both(x => {
    front.tube(add(b.top, [x * 0.1, 0.02, 0]), [x * 0.09, nose[1], nose[2]], 0.024, 0.03, 5, 'metal');
    front.tube([x * 0.05, b.top[1] + 0.05, b.top[2]], [x * b.grip[0] * 0.62, b.grip[1], b.grip[2] + 0.05], 0.014, 0.014, 4, 'black');
    front.tube([x * b.grip[0] * 0.62, b.grip[1], b.grip[2] + 0.05], [x * (b.grip[0] + 0.05), b.grip[1], b.grip[2] - 0.01], 0.016, 0.02, 5, 'black');
    front.tube([x * b.grip[0] * 0.75, b.grip[1], b.grip[2] + 0.04], [x * b.grip[0] * 0.95, b.grip[1] + 0.13, b.grip[2] + 0.06], 0.008, 0.008, 3, 'black');
    front.box([x * b.grip[0] * 0.98 - 0.05, b.grip[1] + 0.11, b.grip[2] + 0.05], [x * b.grip[0] * 0.98 + 0.05, b.grip[1] + 0.18, b.grip[2] + 0.075], 'glass');
    front.box([x * 0.16 - 0.025, b.lamp[1] - 0.06, b.lamp[2] - 0.08], [x * 0.16 + 0.025, b.lamp[1] - 0.01, b.lamp[2] - 0.04], 'amber');
  });
  front.box([-0.13, b.low[1], b.low[2] - 0.05], [0.13, b.low[1] + 0.05, b.low[2] + 0.05], 'metal'); front.box([-0.13, b.top[1] - 0.01, b.top[2] - 0.05], [0.13, b.top[1] + 0.03, b.top[2] + 0.05], 'metal');
  front.tube(add(b.lamp, [0, 0, -0.14]), add(b.lamp, [0, 0, -0.03]), 0.05, 0.09 * k + 0.01, 8, 'black'); front.tube(add(b.lamp, [0, 0, -0.03]), b.lamp, 0.082 * k + 0.008, 0.075 * k + 0.008, 8, 'head');
  front.box([-0.07, b.lamp[1] + 0.07, b.lamp[2] - 0.14], [0.07, b.lamp[1] + 0.12, b.lamp[2] - 0.08], 'dark');
  const arc = (r, a0, a1, w, sw, hub = nose, mesh = front) => { for (let i = 0; i < 4; i++) { const p = a => { const t = a0 + (a1 - a0) * a / 4; return [hub[1] + Math.sin(t) * r, hub[2] + Math.cos(t) * r]; }, [a, c] = [p(i), p(i + 1)];
    mesh.quad([-w, ...a], [w, ...a], [w, ...c], [-w, ...c], sw); mesh.quad([w, ...a], [-w, ...a], [-w, ...c], [w, ...c], sw); } };
  // Two-wheelers of another build have a body of their own; forks, bars and wheels are as here.
  if (b.build) { body.triangles = []; b.build({ body, front, wedge, b, rear, nose, arc }); } else arc(b.radius[0] + 0.035, 0.55, 2.5, b.tyre[0] * 0.55, 'paint');
  // One wheel about the origin, axle along x.
  wheels.forEach((m, i) => {
    const r = b.radius[i], w = b.tyre[i] / 2, n = 14, at = (rr, j, x) => { const t = j / n * 2 * Math.PI; return [x, Math.cos(t) * rr, Math.sin(t) * rr]; };
    for (let j = 0; j < n; j++) {
      m.quad(at(r, j, -w * 0.45), at(r, j + 1, -w * 0.45), at(r, j + 1, w * 0.45), at(r, j, w * 0.45), 'rubber');
      both(x => {
        const [o0, o1, m0, m1, i0, i1] = [at(r, j, x * w * 0.45), at(r, j + 1, x * w * 0.45), at(r * 0.86, j, x * w), at(r * 0.86, j + 1, x * w), at(r * 0.66, j, x * w * 0.7), at(r * 0.66, j + 1, x * w * 0.7)];
        const put = (a, bb, c, d, sw) => x > 0 ? m.quad(a, bb, c, d, sw) : m.quad(d, c, bb, a, sw);
        put(o0, o1, m1, m0, 'rubber'); put(m0, m1, i1, i0, 'rubber'); put(at(r * 0.66, j, x * w * 0.7), at(r * 0.66, j + 1, x * w * 0.7), at(r * 0.58, j + 1, x * w * 0.5), at(r * 0.58, j, x * w * 0.5), 'metal');
        // The inside of the rim, seen through the spokes.
        put(at(r * 0.58, j, x * w * 0.5), at(r * 0.58, j + 1, x * w * 0.5), at(r * 0.58, j + 1, 0), at(r * 0.58, j, 0), 'dark');
      });
    }
    for (let a = 0; a < 5; a++) { const t = a / 5 * 2 * Math.PI, d = [0, Math.cos(t), Math.sin(t)]; m.tube(mul(d, 0.04), mul(d, r * 0.62), 0.03, 0.02, 4, 'accent', false); }
    m.tube([-w * 1.05, 0, 0], [w * 1.05, 0, 0], 0.045, 0.045, 6, 'metal'); m.tube([w * 0.75, 0, 0], [w * 0.8, 0, 0], r * 0.42, r * 0.42, 10, 'grey');
  });
  const place = (m, at) => m.triangles.map(t => t.map(v => [v[0], v[1] + at[1], v[2] + at[2], ...v.slice(3)]));
  return { skin, triangles: [...body.triangles, ...front.triangles, ...place(wheels[0], nose), ...place(wheels[1], rear)], out: {
    schema: 'opencity-bevy.bike.v1', id: b.id, source: { made: 'crates/oc-vehicles/tools/make-vehicles.mjs', licence: 'MIT' }, steer: { through: b.top, axis: axis.map(round) },
    axles: [nose, rear], body: body.triangles.flat(), front: front.triangles.flat(), wheels: wheels.map(w => w.triangles.flat()) } };
}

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
        const k = 0.5 + 0.5 * Math.max(0, dot(t[0].slice(3, 6), light)), tint = code(item.skin[j + 3]) === 128 ? item.tint : [1, 1, 1];
        image.set([0, 1, 2].map(q => item.skin[j + q] * k * tint[q]).concat(255), i * 4);
      }
    }
  }));
  return encodePng(W, H, image);
}
/** Plain wheels for the preview; the game draws its own. */
function wheelsOf(car, skin) {
  const m = new Mesh((_, s) => () => [(66 + SWATCH.indexOf(s) * 4) / SIZE, 126 / SIZE]);
  for (const [x, y, z] of car.wheels) { m.tube([x - 0.1, y, z], [x + 0.1, y, z], y, y, 12, 'black'); m.tube([x - 0.11, y, z], [x + 0.11, y, z], y * 0.6, y * 0.6, 10, 'metal'); }
  return m.triangles;
}
/** Where drag and drive meet, m/s: the same sum the driving model makes. */
function topSpeed({ tuning: t, wheelRadius: r }) {
  const torque = rpm => { const c = t.torqueCurve; for (let i = 1; i < c.length; i++) if (rpm <= c[i][0]) return c[i - 1][1] + (c[i][1] - c[i - 1][1]) * Math.max(0, rpm - c[i - 1][0]) / (c[i][0] - c[i - 1][0]); return 0; };
  let best = 0;
  for (const g of t.ratios) for (let v = 1; v < 95; v += 0.25) { const n = g * t.finalDrive; if (torque(v / r * n * 60 / (2 * Math.PI)) * n * t.efficiency / r > t.drag * v * v + 8 * t.rollingN) best = Math.max(best, v); }
  return best;
}

mkdirSync(OUT, { recursive: true });
const write = (id, out, skin) => {
  writeFileSync(join(OUT, `${id}.json`), `${JSON.stringify(out).replace(/"(vertices|body|front|wheels)":\[\[/g, '\n"$1":[[')}\n`);
  writeFileSync(join(OUT, `${id}.png`), encodePng(SIZE, SIZE, skin));
};
const cars = CARS.map(makeCar), bikes = BIKES.map(makeBike), bicycles = makeBicycles({ Mesh, C, SIZE, unit, sub, round });
for (const c of cars) { write(c.out.id, c.out, c.skin); console.log(`${c.out.id}: ${c.triangles.length} triangles, top ${topSpeed(c.out)} m/s`); }
for (const b of [...bikes, ...bicycles]) { write(b.out.id, b.out, b.skin); console.log(`${b.out.id}: ${b.triangles.length} triangles`); }
const at = process.argv.indexOf('--preview');
if (at > 0) {
  const dir = resolve(process.argv[at + 1]); mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, 'cars.png'), preview(cars.map(c => ({ skin: c.skin, tint: [0.3, 0.5, 0.75], length: c.out.size[2], height: c.out.size[1], triangles: [...c.triangles, ...wheelsOf(c.out, c.skin)] }))));
  writeFileSync(join(dir, 'bikes.png'), preview(bikes.map(b => ({ skin: b.skin, tint: [0.75, 0.3, 0.18], length: 2.1, height: 1.15, triangles: b.triangles }))));
  writeFileSync(join(dir, 'bicycles.png'), preview(bicycles.map((b, i) => ({ skin: b.skin, tint: [[0.37, 0.5, 0.39], [0.72, 0.27, 0.23]][i], length: 1.8, height: 1.05, triangles: b.triangles }))));
}
