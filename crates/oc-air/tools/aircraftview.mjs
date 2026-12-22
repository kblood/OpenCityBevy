// Pictures of an aircraft on the CPU, drawn as the game does: flat light, nearest texel, back faces left out, the glass part half clear.
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { encodePng } from '../../oc-water/tools/boatkit.mjs';
import { SIZE, INK, Pen, add, both, cross, dot, lerp, mul, sub, turned, unit } from './aircraftkit.mjs';

const GROUND = [112, 118, 110], WATER = [58, 104, 122], AIR = [168, 194, 208], LIGHT = unit([0.5, 0.75, 0.42]);

/** Stand-ins at the seats, drawn only here and used by the checks: hip, head and feet as the game's figures have them in a car. */
export function people(craft) {
  const pen = new Pen(craft.skin), cloth = [[52, 74, 116, 255], [150, 60, 48, 255], [70, 104, 70, 255], [196, 190, 176, 255], [90, 70, 110, 255], [160, 120, 60, 255]], face = [206, 160, 128, 255];
  craft.out.seats.forEach(({ at }, i) => {
    const p = (x, y, z) => add(at, [x, y, z]), shirt = cloth[i % 6];
    pen.pipe([p(0, 0, 0), p(0, 0.28, -0.03), p(0, 0.5, -0.06)], [0.15, 0.16, 0.17], shirt, 6); pen.block(p(0, 0.68, -0.03), [0.08, 0.13, 0.1], face, { top: [70, 48, 34, 255] });
    both(k => { pen.pipe([p(k * 0.09, 0, 0), p(k * 0.12, 0.06, 0.42), p(k * 0.12, -0.3, 0.52)], [0.085, 0.07, 0.05], [58, 62, 76, 255], 5); pen.pipe([p(k * 0.2, 0.46, -0.06), p(k * 0.25, 0.22, 0.06), p(k * 0.12, 0.22, 0.34)], [0.055, 0.05, 0.04], shirt, 5); });
  });
  return pen.triangles;
}

/** Draws items { triangles, skin, tint, glass }. Returns the picture and the share of it that shows the back of a face: a hole. */
export function shot(items, { w, h, eye, to, focal, ground = null, grow = 1, picture = true }) {
  const f = unit(sub(to, eye)), r = unit(cross(f, Math.abs(f[1]) > 0.999 ? [0, 0, 1] : [0, 1, 0])), u = cross(r, f), depth = new Float64Array(w * h).fill(Infinity), rgb = new Float64Array(w * h * 3), backs = new Float64Array(w * h).fill(Infinity), panes = [];
  for (const { triangles, skin: { data }, tint, glass } of items) for (const t of triangles) {
    const [A, B, D] = t.map(p => { const v = sub(p.slice(0, 3), eye), far = dot(v, f); return [w / 2 + dot(v, r) / far * focal, h / 2 - dot(v, u) / far * focal, far]; }); if (A[2] < 0.05 || B[2] < 0.05 || D[2] < 0.05) continue;
    const area = (B[0] - A[0]) * (D[1] - A[1]) - (B[1] - A[1]) * (D[0] - A[0]); if (Math.abs(area) < 1e-9) continue;
    const back = area > 0; if (back && glass) continue;
    const n = t[0].slice(3, 6), k = lerp(0.4, 0.62, n[1] * 0.5 + 0.5) + 0.52 * Math.max(0, dot(n, LIGHT)), [ia, ib, id] = [1 / A[2] / area, 1 / B[2] / area, 1 / D[2] / area], sign = Math.sign(area);
    const x0 = Math.max(0, Math.floor(Math.min(A[0], B[0], D[0]))), x1 = Math.min(w - 1, Math.max(A[0], B[0], D[0])), y1 = Math.min(h - 1, Math.max(A[1], B[1], D[1]));
    for (let y = Math.max(0, Math.floor(Math.min(A[1], B[1], D[1]))); y <= y1; y++) for (let x = x0; x <= x1; x++) {
      const px = x + 0.5, py = y + 0.5, a = (B[0] - px) * (D[1] - py) - (B[1] - py) * (D[0] - px); if (a * sign < 0) continue;
      const b = (D[0] - px) * (A[1] - py) - (D[1] - py) * (A[0] - px); if (b * sign < 0) continue; const g = area - a - b; if (g * sign < 0) continue;
      const z = 1 / (a * ia + b * ib + g * id), i = y * w + x;
      if (back) { if (z < backs[i]) backs[i] = z; continue; }
      if (glass) { panes.push([i, z, k]); continue; }
      if (z >= depth[i]) continue; depth[i] = z; if (!picture) continue;
      const tx = Math.floor((a * ia * t[0][6] + b * ib * t[1][6] + g * id * t[2][6]) * z * SIZE), ty = Math.floor((a * ia * t[0][7] + b * ib * t[1][7] + g * id * t[2][7]) * z * SIZE), j = (Math.min(127, ty) * SIZE + Math.min(127, tx)) * 4, paint = data[j + 3] === 128;
      for (let m = 0; m < 3; m++) rgb[i * 3 + m] = Math.min(255, data[j + m] * k * (paint ? tint[m] : 1));
    }
  }
  const image = new Uint8Array(w * grow * h * grow * 4).fill(255); let holes = 0, seen = 0;
  for (let i = 0; i < w * h; i++) {
    if (depth[i] !== Infinity) { seen++; if (backs[i] < depth[i] - 0.03) holes++; continue; }
    if (backs[i] !== Infinity) { seen++; holes++; }
    const x = i % w, y = (i - x) / w, down = f[1] + r[1] * (x + 0.5 - w / 2) / focal + u[1] * (h / 2 - y - 0.5) / focal, c = down < 0 && ground ? ground : AIR; for (let m = 0; m < 3; m++) rgb[i * 3 + m] = c[m];
  }
  if (picture) for (const [i, z, k] of panes) if (z < depth[i]) for (let m = 0; m < 3; m++) rgb[i * 3 + m] = lerp(rgb[i * 3 + m], Math.min(255, INK.pane[m] * k), 0.45);
  if (picture) for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) for (let a = 0; a < grow; a++) for (let b = 0; b < grow; b++) for (let m = 0; m < 3; m++) image[((y * grow + a) * w * grow + x * grow + b) * 4 + m] = rgb[(y * w + x) * 3 + m];
  return { image, w: w * grow, h: h * grow, holes: holes / Math.max(1, seen) };
}
function sheet(rows) {
  const W = Math.max(...rows.map(r => r.reduce((s, p) => s + p.w + 4, -4))), H = rows.reduce((s, r) => s + Math.max(...r.map(p => p.h)) + 4, -4), image = new Uint8Array(W * H * 4).fill(255); let y = 0;
  for (const r of rows) { let x = 0; for (const p of r) { for (let j = 0; j < p.h; j++) image.set(p.image.subarray(j * p.w * 4, (j + 1) * p.w * 4), ((y + j) * W + x) * 4); x += p.w + 4; } y += Math.max(...r.map(p => p.h)) + 4; }
  return encodePng(W, H, image);
}
/** A camera on a circle: angle 0 looks at the nose, positive towards the left side. */
const orbit = (angle, up, far, to) => ({ eye: add(to, [Math.sin(angle) * Math.cos(up) * far, Math.sin(up) * far, Math.cos(angle) * Math.cos(up) * far]), to });
const flat = t => t.map(p => [...p]);
// With `stick` the hinged parts are turned that far, the right aileron the other way.
const swing = ({ name, pen, pivot, axis }, stick) => { const a = /^(aileron_left|elevator|rudder)/.test(name) ? stick : name === 'aileron_right' ? -stick : 0; return a ? pen.triangles.map(t => t.map(p => [...turned(p.slice(0, 3), pivot, axis, a), ...turned(p.slice(3, 6), [0, 0, 0], axis, a), p[6], p[7]])) : pen.triangles; };
const parts = (craft, blur, stick) => craft.parts.filter(p => p.name !== 'glass' && (blur ? !/^(main_rotor|tail_rotor|propeller(_left|_right)?)$/.test(p.name) : !/_blur$/.test(p.name))).flatMap(p => swing(p, stick));
const items = (craft, { blur = false, crew = true, stick = 0 } = {}) => [{ triangles: parts(craft, blur, stick), skin: craft.skin, tint: craft.tint }, ...(crew ? [{ triangles: people(craft), skin: craft.skin, tint: craft.tint }] : []), { triangles: craft.parts.filter(p => p.name === 'glass').flatMap(p => p.pen.triangles), skin: craft.skin, tint: craft.tint, glass: true }];

/** Three sheets: large views, the cabin, and cut-outs of a 640 x 360 game picture (60 degrees high) enlarged three times. */
export function preview(dir, craft) {
  const { out } = craft, span = craft.span, mid = craft.middle, ground = out.kind === 'seaplane' ? WATER : GROUND, all = items(craft), turning = items(craft, { blur: true });
  const big = (a, up, from = all, w = 760, h = 480) => shot(from, { w, h, ...orbit(a, up, span * 3, mid), focal: w * 3 * 0.92, ground });
  const small = (a, up) => shot(all, { w: 378, h: 300, ...orbit(a, up, span * 9, mid), focal: 378 * 9 * 0.94, ground: up < 0.5 ? ground : GROUND });
  writeFileSync(join(dir, `${out.id}.png`), sheet([[big(0.7, 0.22), big(Math.PI - 0.75, 0.4)], [small(Math.PI / 2, 0.02), small(0, 0.03), small(Math.PI, 0.05), small(Math.PI, Math.PI / 2 - 0.0005)], [big(-0.85, 0.12, turning), big(Math.PI + 0.9, -0.25, items(craft, { stick: 0.4 }))]]));
  const c = craft.cockpit ?? [0, out.seats[0].at[1] + 0.35, out.seats[0].at[2]], near = (a, up, crew, k = 1) => shot(items(craft, { crew }), { w: 760, h: 480, ...orbit(a, up, 5.5 * k, c), focal: 1350, ground }), hip = out.seats[0].at;
  const inside = shot(items(craft, { crew: false }), { w: 760, h: 480, eye: add(hip, [0, 0.72, 0.02]), to: add(hip, [0, 0.5, 2]), focal: 420, ground });
  writeFileSync(join(dir, `${out.id}-cabin.png`), sheet([[near(0.8, 0.25, true), near(1.45, 0.1, false)], [near(Math.PI - 0.9, 0.35, true), inside]]));
  const real = (a, up, far, w = 168, h = 104) => shot(turning, { w, h, ...orbit(a, up, far, mid), focal: 312, ground, grow: 3 }), from = [0.7, Math.PI / 2, Math.PI - 0.6];
  writeFileSync(join(dir, `${out.id}-game.png`), sheet([[real(Math.PI, 0.25, span * 1.15 + 3), real(0.75, 0.12, span * 1.15 + 3), real(-1.9, 0.2, span * 1.15 + 3)], from.map(a => real(a, 0.12, 30)), from.map(a => real(a, 0.08, 60, 168, 50))]));
}
/** The largest share of the picture, over many directions, in which the back of a face shows. */
export function holes(craft) {
  let worst = [0]; const list = items(craft, { crew: false }), span = craft.span;
  // Panes cover their openings here, or one would look into the thin walls.
  for (const up of [-0.5, 0.1, 0.5, 1.1]) for (let i = 0; i < 8; i++) { const h = shot(list, { w: 260, h: 200, ...orbit(i * Math.PI / 4 + 0.2, up, span * 3, craft.middle), focal: 700, picture: false }).holes; if (h > worst[0]) worst = [h, i, up]; }
  return worst;
}
/** All aircraft in one 640 x 360 picture, twice its size, and side by side at one scale. */
export function lineup(dir, list) {
  const place = (craft, [x, y, z], yaw) => { const [c, s] = [Math.cos(yaw), Math.sin(yaw)], turn = ([a, b, d]) => [a * c + d * s, b, d * c - a * s], move = t => flat(t).map(p => [...add(turn(p), [x, y, z]), ...turn(p.slice(3, 6)), p[6], p[7]]); return items(craft, { blur: true }).map(i => ({ ...i, triangles: i.triangles.map(move) })); };
  const n = list.length, spots = [[13, 0, 9], [0, 0, 11], [-13, 0, 9], [22, 0, -9], [7, 0, -10], [-9, 0, -12], [-26, 0, -8]];
  const all = list.flatMap((c, i) => place(c, spots[i % spots.length], 0.6 + (i % 3) * 0.35)), eye = [0, 9, 46];
  writeFileSync(join(dir, 'aircraft.png'), sheet([[shot(all, { w: 1500, h: 640, eye: [0, 14, 60], to: [-1, 1, 0], focal: 1500, ground: GROUND })]]));
  const sky = list.flatMap((c, i) => place(c, [lerp(26, -26, i / Math.max(1, n - 1)), 14 + (i % 2) * 7, -4 - (i % 3) * 8], i * 0.9 + 0.5));
  writeFileSync(join(dir, 'aircraft-game.png'), sheet([[shot(all, { w: 640, h: 360, eye, to: [-1, 3, 0], focal: 312, ground: GROUND, grow: 2 })], [shot(sky, { w: 640, h: 200, eye: [0, 3, 42], to: [0, 16, 0], focal: 312, ground: GROUND, grow: 2 })]]));
}
