// The five fixed-wing aircraft. All own shapes; no real make, badge or type is copied.
import { Pen, Skin, add, blades, board, boardView, both, craft, dials, fuselage, lerp, planform, pod, profile, seat, shape, shift, streaks, unrolled, wheel, wing } from './aircraftkit.mjs';

const SIDES = ['left', 'right'];
/** Both wings from sections of the left one, root first. `hinge` { from, to, cut } makes the ailerons; returns their pens and hinges. */
function wings(pen, skin, sections, hinge, look) {
  const out = {};
  both(s => { const flap = new Pen(skin), h = wing(pen, sections.map(q => ({ ...q, at: [s * q.at[0], q.at[1], q.at[2]] })), { ...look, hinge: hinge && { ...hinge, from: s * hinge.from, to: s * hinge.to, pen: flap } }); out[s > 0 ? 'left' : 'right'] = [flap, h?.pivot, h?.axis]; });
  return out;
}
/** Tail plane through both sides with one elevator, its hinge straight across. */
function tailplane(pen, skin, { y, half, root, tip, hingeZ, cut = 0.6, thick = 0.1, rise = 0 }, look) {
  const flap = new Pen(skin), section = (x, chord, t) => ({ at: [x, y + Math.abs(x) * rise, hingeZ + cut * chord], chord, thick: t });
  const h = wing(pen, [section(half, tip, thick * 0.6), section(0, root, thick), section(-half, tip, thick * 0.6)], { kind: 'tail', ...look, hinge: { from: half * 0.96, to: -half * 0.96, cut, pen: flap } }); return [flap, h.pivot, [1, 0, 0]];
}
/** A fin through sections [y, nose z, chord, thickness] with its rudder. */
function fin(pen, skin, x, rows, hinge, look) {
  const flap = new Pen(skin), h = wing(pen, rows.map(([y, z, chord, thick]) => ({ at: [x, y, z], chord, thick })), { upright: true, kind: 'tail', ...look, hinge: { ...hinge, pen: flap } }); return [flap, h.pivot, h.axis];
}
/** Spinner and blades, and the picture of them turning. */
function propeller(skin, hub, r, count, { spin = 0.17, chord = 0.17, colour = 'silver', phase = 0.1, tip = 'tip', inner = true } = {}) {
  const prop = new Pen(skin), blur = new Pen(skin); for (const p of [prop, blur]) p.lathe(hub, [0, 0, 1], [[-0.1, spin], [0.08, spin * 0.92], [0.2, spin * 0.6], [0.3, 0.001]], 7, colour);
  blades(prop, hub, [0, 0, 1], count, [[spin * 0.6, chord * 0.6, 0.9], [r * 0.5, chord, 0.5], [r * 0.87, chord * 0.9, 0.3], [r, chord * 0.6, 0.25]], { thick: 0.035, phase, tip });
  const turn = 2 * Math.PI / count; streaks(blur, hub, [0, 0, 1], count, [[r * 0.88, r, turn * 0.8, tip], ...(inner ? [[r * 0.5, r * 0.68, turn * 0.5, 'streak']] : [])], phase, 0.45); return [prop, blur];
}
const lights = (pen, [x, y, z]) => { pen.block([x, y, z], [0.035, 0.035, 0.08], 'red'); pen.block([-x, y, z], [0.035, 0.035, 0.08], 'green'); };

// ---- the light high-wing ------------------------------------------------------------------------------------------------

export function plover() {
  const skin = new Skin({ ...unrolled(-4.8, 2.15, 34), wing: planform([0, 68, 128, 20], 5.1, -1.1, 0.5, 'white'), fin: profile([0, 88, 34, 24], -5.05, -3.0, 1.4, 2.85), stab: planform([36, 88, 48, 14], 1.7, -4.95, -3.85, 'white'), board: boardView([86, 88, 20, 10]) });
  const form = shape([[-4.75, 0.05, 1.3, 1.56, 1.43, 2, 2], [-3.2, 0.2, 1.02, 1.62, 1.35, 2.2, 2.2], [-1.75, 0.42, 0.76, 1.74, 1.24, 2.6, 2.5], [-1.0, 0.55, 0.66, 2.05, 1.16, 3, 3.4], [-0.2, 0.58, 0.62, 2.09, 1.14, 3.2, 3.8], [0.42, 0.58, 0.61, 2.08, 1.14, 3.2, 3.6], [0.8, 0.57, 0.61, 1.82, 1.12, 3.1, 3],
    [1.15, 0.55, 0.62, 1.52, 1.1, 3, 2.7], [1.85, 0.48, 0.68, 1.42, 1.08, 2.6, 2.4], [2.12, 0.36, 0.8, 1.32, 1.07, 2.2, 2.2]]);
  skin.band(SIDES, [[-4.8, -0.1, 0.55], [-2, -0.1, 0.42], [2.2, -0.1, 0.36]], 'white').band(SIDES, [[-4.8, 0.55, 0.72], [-2, 0.42, 0.5], [2.2, 0.36, 0.42]], 'navy').rect(SIDES, 0.92, 0.72, 2.1, 1.1, 'trim');
  skin.line(SIDES, [[-0.27, 0.22], [-0.27, 0.84], [0.42, 0.84], [0.6, 0.55], [0.6, 0.22]], 'grey').rect(SIDES, -0.18, 0.5, -0.02, 0.53, 'silver').text(SIDES, 'OC-31', -2.55, 0.68, 'white', { scale: [1, 2] });
  skin.rect('wing', 5.2, -2, 4.2, 2, 'paint').rect('wing', -4.2, -2, -5.2, 2, 'paint').rect('wing', 4.1, -2, 3.95, 2, 'navy').rect('wing', -3.95, -2, -4.1, 2, 'navy').line('wing', [[2.4, -0.62], [0.6, -0.62], [0.6, -1.2]], 'grey', false).line('wing', [[-2.4, -0.62], [-0.6, -0.62], [-0.6, -1.2]], 'grey', false).text('wing', 'OC-31', 2.7, 0.05, 'navy', { scale: [2, 1] });
  skin.rect('fin', -9, 0, 0, 2.1, 'paint').rect('fin', -9, 2.35, 0, 2.5, 'white').rect('stab', 1.8, -9, 1.35, 0, 'paint').rect('stab', -1.35, -9, -1.8, 0, 'paint'); dials(skin, 4);
  const body = new Pen(skin), glass = new Pen(skin);
  fuselage(body, glass, form, { zs: [-4.75, -3.2, -1.75, -1.02, -0.92, -0.32, -0.22, 0.36, 0.46, 0.8, 1.15, 1.85, 2.12], ts: [0, 0.18, 0.34, 0.46, 0.555, 0.68, 0.82, 0.91, 1], cabin: { from: -1.75, to: 1.15, floor: 0.72, wall: 0.035, front: 'trim', lining: 'cream' }, caps: ['trim', 'paint'],
    cell: (z, t) => (z > 0.46 && z < 0.8 && t > 0.555) || (z > 0.8 && z < 1.15 && t > 0.68) || (t > 0.555 && t < 0.82 && ((z > -0.92 && z < -0.32) || (z > -0.22 && z < 0.36))) || (z > -1.75 && z < -1.02 && t > 0.82) ? 'glass' : null });
  const wide = wings(body, skin, [{ at: [0, 2.12, 0.42], chord: 1.45, thick: 0.22 }, { at: [2.4, 2.17, 0.42], chord: 1.45, thick: 0.21 }, { at: [4.75, 2.23, 0.3], chord: 1.12, thick: 0.15 }, { at: [5.02, 2.25, 0.12], chord: 0.75, thick: 0.07 }], { from: 2.6, to: 4.6, cut: 0.74 }, { top: 'wing', under: 'white', tip: 'paint' });
  both(s => body.pipe([[s * 0.53, 0.86, 0.0], [s * 2.45, 2.11, -0.12]], [[0.08, 0.04], [0.08, 0.04]], 'white', 4));
  const elevator = tailplane(body, skin, { y: 1.45, half: 1.62, root: 0.98, tip: 0.68, hingeZ: -4.42 }, { top: 'stab', under: 'white', tip: 'paint' });
  const rudder = fin(body, skin, 0, [[1.5, -3.05, 1.8, 0.06], [1.76, -3.85, 1.03, 0.1], [2.72, -4.4, 0.62, 0.07]], { from: 1.8, to: 2.66, cut: 0.6 }, { top: 'fin', tip: 'white' });
  // Cowl: air intakes, lamp, exhaust. Undercarriage with fairings over three wheels.
  both(s => body.block([s * 0.2, 1.17, 2.11], [0.1, 0.06, 0.03], 'trim')); body.block([0, 0.86, 2.09], [0.13, 0.05, 0.03], 'head'); body.pipe([[-0.2, 0.72, 1.7], [-0.22, 0.6, 1.5]], 0.04, 'grey', 5);
  const wheels = [[0.98, 0.2, -0.36], [-0.98, 0.2, -0.36], [0, 0.19, 1.6]], tyres = wheels.map(at => { const p = new Pen(skin); wheel(p, at, at[1], 0.07, 10); return ['wheel', p, at, [1, 0, 0]]; });
  both(s => body.pipe([[s * 0.36, 0.72, -0.34], [s * 0.98, 0.33, -0.36]], [[0.1, 0.035], [0.07, 0.035]], 'white', 4)); body.pipe([[0, 0.72, 1.5], [0, 0.34, 1.58]], 0.045, 'metal', 5);
  for (const [x, y, z] of wheels) pod(body, x, [[z - 0.42, 0.025, y + 0.02, y + 0.09], [z - 0.12, 0.105, y - 0.07, y + 0.2], [z + 0.16, 0.1, y - 0.06, y + 0.17], [z + 0.29, 0.04, y - 0.01, y + 0.1]], 'paint', { sides: 6 });
  const [prop, blur] = propeller(skin, [0, 1.09, 2.24], 0.92, 2), seats = [[0.26, 1.15, 0.22], [-0.26, 1.15, 0.22], [0.26, 1.15, -0.6], [-0.26, 1.15, -0.6]]; seats.forEach(p => seat(body, p, form, { half: 0.2, base: 0.72, back: 0.6 }));
  board(body, [0, 1.26, 0.98], [0.44, 0.13, 0.04]); both(s => { body.pipe([[s * 0.26, 1.2, 0.95], [s * 0.26, 1.24, 0.76]], 0.016, 'black', 4); body.block([s * 0.26, 1.27, 0.75], [0.12, 0.05, 0.012], 'black'); }); lights(body, [5.04, 2.25, -0.1]);
  return craft({ id: 'plover_plane', name: 'Plover Light Plane', kind: 'plane', mass: 620, cruise: 27, topSpeed: 38, stallSpeed: 13.5, climb: 5, takeOff: 95, wingArea: 13.6, rotorRadius: null, door: 'a door on each side under the wing, the pilot sits on the left', gear: wheels.map(([x, , z]) => [x, 0, z]), seats, board: [[1.25, 0, 0.75], [-1.25, 0, 0.75], [1.25, 0, -0.95], [-1.25, 0, -0.95]],
    solids: [[[0, 1.34, -0.3], [0.56, 0.72, 1.15]], [[0, 1.08, 1.45], [0.5, 0.42, 0.68]], [[0, 1.25, -2.3], [0.34, 0.42, 0.95]], [[0, 1.4, -3.95], [0.16, 0.28, 0.85]], [[2.52, 2.2, -0.32], [2.5, 0.14, 0.74]], [[-2.52, 2.2, -0.32], [2.5, 0.14, 0.74]], [[0, 1.45, -4.35], [1.62, 0.1, 0.5]], [[0, 2.15, -4.45], [0.07, 0.58, 0.6]], [[0, 0.35, -0.4], [1.08, 0.35, 0.4]], [[0, 0.35, 1.55], [0.12, 0.35, 0.4]]] },
  skin, [0.2, 0.46, 0.86], [['body', body], ['glass', glass, [0, 1.6, 0.4]], ['propeller', prop, [0, 1.09, 2.24], [0, 0, 1]], ['propeller_blur', blur, [0, 1.09, 2.24], [0, 0, 1]], ['aileron_left', ...wide.left], ['aileron_right', ...wide.right], ['elevator', ...elevator], ['rudder', ...rudder], ...tyres], { form, floor: 0.72 });
}

// ---- the aerobatic low-wing ---------------------------------------------------------------------------------------------

export function swift() {
  const skin = new Skin({ ...unrolled(-3.8, 2.3, 32, 0, 'white'), wing: planform([0, 64, 128, 28], 3.85, -1.0, 0.75, 'white'), fin: profile([0, 92, 34, 28], -4.1, -2.4, 0.9, 2.35), stab: planform([36, 92, 48, 16], 1.45, -3.95, -2.95, 'white'), board: boardView([86, 92, 14, 10]) });
  const form = shape([[-3.75, 0.05, 0.62, 1.1, 0.86, 2, 2], [-2.6, 0.18, 0.6, 1.32, 0.94, 2.1, 2.1], [-1.55, 0.33, 0.57, 1.5, 1.02, 2.5, 2.1], [-1.0, 0.4, 0.57, 1.95, 1.05, 2.8, 2], [-0.45, 0.43, 0.56, 2.03, 1.06, 3, 2], [0.15, 0.44, 0.56, 2.01, 1.06, 3, 2], [0.7, 0.44, 0.57, 1.72, 1.06, 3, 2],
    [1.1, 0.44, 0.59, 1.46, 1.06, 2.9, 2.4], [1.9, 0.43, 0.66, 1.42, 1.05, 2.6, 2.4], [2.18, 0.33, 0.77, 1.33, 1.05, 2.2, 2.2]]);
  // A dart along the side, rays on the wings and checks under them.
  skin.fill(SIDES, [[2.3, 0.2], [2.3, 0.62], [-3.8, 0.56], [-3.8, 0.4]], 'paint').fill(SIDES, [[1.7, 0.5], [2.3, 0.62], [2.3, 1.1], [0.68, 1.1], [0.68, 0.72], [-1.2, 0.5]], 'navy').fill(SIDES, [[-1.3, 0.72], [-3.8, 0.3], [-3.8, 1.1], [-1.3, 1.1]], 'paint').fill(SIDES, [[-1.7, 0.72], [-3.8, 0.42], [-3.8, 0.56], [-1.5, 0.82]], 'yellow');
  skin.text(SIDES, '07', -2.35, 0.6, 'white', { scale: [2, 2] });
  both(s => { for (let i = 0; i < 6; i++) { const a = -0.62 + i * 0.27, r = 9, o = [s * 0.2, 0.75], ray = t => [o[0] + s * r * Math.cos(t), o[1] + r * Math.sin(t)]; skin.fill('wing', [o, ray(a), ray(a + 0.135)], i % 3 === 1 ? 'navy' : 'paint'); } });
  for (let i = 0; i < 8; i++) for (let k = 0; k < 4; k++) if ((i + k) % 2) skin.rect('stab', 1.5 - i * 0.375, -3.9 + k * 0.25, 1.125 - i * 0.375, -3.65 + k * 0.25, 'paint');
  for (let i = 0; i < 4; i++) for (let k = 0; k < 5; k++) if ((i + k) % 2) skin.rect('fin', -4.1 + i * 0.22, 1.35 + k * 0.2, -3.88 + i * 0.22, 1.55 + k * 0.2, 'white'); dials(skin, 2);
  const body = new Pen(skin), glass = new Pen(skin);
  fuselage(body, glass, form, { zs: [-3.75, -2.6, -1.55, -1.0, -0.38, -0.3, 0.3, 0.72, 0.8, 1.1, 1.9, 2.18], ts: [0, 0.18, 0.34, 0.48, 0.58, 0.7, 0.84, 1], cabin: { from: -1.55, to: 1.1, floor: 0.64, wall: 0.03, front: 'trim', lining: 'grey' }, caps: ['trim', 'navy'],
    cell: (z, t) => z > 0.8 && z < 1.1 && t > 0.7 ? 'glass' : t > 0.58 && z > -1.55 && z < 0.72 && !(z > -0.38 && z < -0.3) ? 'glass' : t > 0.58 && z > -0.38 && z < -0.3 ? 'navy' : null });
  const wide = wings(body, skin, [{ at: [0.37, 0.78, 0.66], chord: 1.55, thick: 0.2 }, { at: [3.62, 0.86, 0.46], chord: 1.0, thick: 0.11 }, { at: [3.74, 0.87, 0.36], chord: 0.8, thick: 0.05 }], { from: 0.95, to: 3.5, cut: 0.73 }, { top: 'wing', tip: 'paint' });
  const elevator = tailplane(body, skin, { y: 0.98, half: 1.36, root: 0.88, tip: 0.58, hingeZ: -3.48, cut: 0.54, thick: 0.09 }, { top: 'stab', tip: 'paint' });
  const rudder = fin(body, skin, 0, [[1.06, -2.5, 1.62, 0.05], [1.32, -2.98, 1.12, 0.1], [2.26, -3.4, 0.6, 0.06]], { from: 1.36, to: 2.2, cut: 0.52 }, { top: 'fin', tip: 'white' });
  both(s => { body.block([s * 0.22, 1.12, 2.17], [0.09, 0.06, 0.03], 'trim'); body.pipe([[s * 0.3, 0.7, 1.55], [s * 0.36, 0.6, 1.3]], 0.045, 'grey', 5); body.pipe([[s * 0.28, 0.62, 0.62], [s * 0.86, 0.3, 0.74]], [[0.09, 0.03], [0.06, 0.03]], 'paint', 4); });
  const wheels = [[0.9, 0.2, 0.74], [-0.9, 0.2, 0.74], [0, 0.1, -3.62]], tyres = wheels.map((at, i) => { const p = new Pen(skin); wheel(p, at, at[1], i < 2 ? 0.065 : 0.03, i < 2 ? 10 : 8); return ['wheel', p, at, [1, 0, 0]]; });
  for (const [x, y, z] of wheels.slice(0, 2)) pod(body, x, [[z - 0.4, 0.025, y + 0.0, y + 0.07], [z - 0.12, 0.1, y - 0.06, y + 0.18], [z + 0.15, 0.095, y - 0.05, y + 0.16], [z + 0.28, 0.035, y - 0.01, y + 0.09]], 'paint', { sides: 6 });
  body.pipe([[0, 0.68, -3.2], [0, 0.36, -3.5], [0, 0.22, -3.62]], [[0.06, 0.03], [0.05, 0.03], [0.03, 0.05]], 'metal', 4);
  const [prop, blur] = propeller(skin, [0, 1.06, 2.3], 0.88, 3, { spin: 0.24, colour: 'paint', chord: 0.18 }), seats = [[0, 1.02, 0.1], [0, 1.05, -0.72]]; seats.forEach(p => seat(body, p, form, { half: 0.2, base: 0.64, cloth: 'seatDark', back: 0.58 }));
  board(body, [0, 1.3, 0.9], [0.24, 0.1, 0.04]); for (const [, , z] of seats) body.pipe([[0, 0.64, z + 0.36], [0, 1.18, z + 0.3]], 0.018, 'black', 4); lights(body, [3.76, 0.875, 0]);
  return craft({ id: 'swift_stunt', name: 'Swift Stunt Plane', kind: 'plane', mass: 590, cruise: 36, topSpeed: 54, stallSpeed: 16, climb: 11, takeOff: 80, wingArea: 9.4, rotorRadius: null, door: 'over the wing, under the canopy; the pilot sits in front', gear: wheels.map(([x, , z]) => [x, 0, z]), seats, board: [[1.1, 0, -1.15], [-1.1, 0, -1.15]],
    solids: [[[0, 1.22, -0.15], [0.4, 0.68, 0.95]], [[0, 1.02, 1.5], [0.42, 0.42, 0.72]], [[0, 1.0, -2.0], [0.26, 0.38, 0.95]], [[0, 0.95, -3.3], [0.12, 0.25, 0.45]], [[2.05, 0.83, -0.05], [1.7, 0.12, 0.72]], [[-2.05, 0.83, -0.05], [1.7, 0.12, 0.72]], [[0, 0.98, -3.45], [1.36, 0.1, 0.44]], [[0, 1.75, -3.55], [0.07, 0.52, 0.5]], [[0.7, 0.32, 0.7], [0.3, 0.32, 0.34]], [[-0.7, 0.32, 0.7], [0.3, 0.32, 0.34]], [[0, 0.35, -3.5], [0.06, 0.35, 0.22]]] },
  skin, [0.92, 0.17, 0.14], [['body', body], ['glass', glass, [0, 1.6, 0]], ['propeller', prop, [0, 1.06, 2.3], [0, 0, 1]], ['propeller_blur', blur, [0, 1.06, 2.3], [0, 0, 1]], ['aileron_left', ...wide.left], ['aileron_right', ...wide.right], ['elevator', ...elevator], ['rudder', ...rudder], ...tyres], { form, floor: 0.64, wall: 0.03 });
}

// ---- the seaplane -------------------------------------------------------------------------------------------------------

export function pelican() {
  const skin = new Skin({ ...unrolled(-6.05, 2.25, 34), wing: planform([0, 68, 128, 18], 6.5, -1.2, 0.7), fin: profile([0, 86, 34, 32], -6.4, -4.0, 1.5, 4.3), stab: planform([36, 86, 48, 14], 2.05, -6.2, -4.85, 'white'), board: boardView([86, 86, 20, 10]) });
  const form = shape([[-6.0, 0.06, 2.08, 2.42, 2.24, 2, 2], [-4.2, 0.25, 1.74, 2.52, 2.12, 2.2, 2.2], [-2.4, 0.55, 1.38, 2.68, 1.98, 2.7, 2.6], [-1.6, 0.69, 1.27, 2.94, 1.92, 3.2, 3.6], [-0.4, 0.73, 1.2, 2.99, 1.88, 3.6, 4], [0.72, 0.73, 1.2, 2.98, 1.86, 3.6, 3.9], [1.12, 0.72, 1.21, 2.74, 1.84, 3.4, 3.4],
    [1.5, 0.68, 1.23, 2.36, 1.8, 3, 2.7], [2.2, 0.6, 1.27, 2.34, 1.8, 2.3, 2.3]]);
  // Colour above, cream below with a wave between, like a bird's breast.
  skin.band(SIDES, [[-6.1, -0.1, 0.3], [-3.5, -0.1, 0.36], [-1.2, -0.1, 0.46], [1, -0.1, 0.4], [2.3, -0.1, 0.5]], 'cream').band(SIDES, [[-6.1, 0.3, 0.4], [-3.5, 0.36, 0.43], [-1.2, 0.46, 0.51], [1, 0.4, 0.45], [2.3, 0.5, 0.56]], 'navy').rect(SIDES, 1.3, 0.76, 2.3, 1.1, 'trim');
  skin.line(SIDES, [[0.18, 0.2], [0.18, 0.86], [0.98, 0.86], [0.98, 0.2]], 'grey').line(SIDES, [[-1.42, 0.2], [-1.42, 0.86], [-0.66, 0.86], [-0.66, 0.2]], 'grey').rect(SIDES, 0.26, 0.51, 0.4, 0.54, 'silver').rect(SIDES, -0.9, 0.52, -0.76, 0.55, 'silver').text(SIDES, 'SEA-6', -3.35, 0.66, 'navy', { scale: [1, 2] }).fill(SIDES, [[-1.3, 0.62], [-1.3, 0.76], [-1.2, 0.82], [-0.9, 0.82], [-0.8, 0.76], [-0.8, 0.62], [-0.9, 0.57], [-1.2, 0.57]], 'trim').fill(SIDES, [[-1.22, 0.64], [-1.22, 0.75], [-1.16, 0.79], [-0.94, 0.79], [-0.88, 0.75], [-0.88, 0.64], [-0.94, 0.6], [-1.16, 0.6]], 'pane');
  skin.rect('wing', 6.6, -2, 5.4, 2, 'navy').rect('wing', -5.4, -2, -6.6, 2, 'navy').rect('wing', 5.35, -2, 5.1, 2, 'cream').rect('wing', -5.1, -2, -5.35, 2, 'cream').text('wing', 'SEA-6', 3.4, 0.0, 'navy', { scale: [2, 1] }).line('wing', [[3.0, -0.72], [0.8, -0.72], [0.8, -1.4]], 'paintDark', false).line('wing', [[-3.0, -0.72], [-0.8, -0.72], [-0.8, -1.4]], 'paintDark', false);
  skin.rect('fin', -9, 3.35, 0, 3.6, 'cream').rect('fin', -9, 3.6, 0, 9, 'navy').rect('fin', -9, 0, 0, 2.05, 'cream').rect('stab', 2.1, -9, 1.7, 0, 'navy').rect('stab', -1.7, -9, -2.1, 0, 'navy'); dials(skin, 4);
  const body = new Pen(skin), glass = new Pen(skin);
  fuselage(body, glass, form, { zs: [-6.0, -4.2, -2.4, -1.6, -0.72, -0.6, 0.1, 0.24, 0.72, 0.82, 1.12, 1.5, 2.2], ts: [0, 0.2, 0.36, 0.48, 0.565, 0.7, 0.83, 0.91, 1], cabin: { from: -0.72, to: 1.5, floor: 1.33, wall: 0.04, front: 'trim', lining: 'cream' }, caps: ['trim', 'trim'],
    cell: (z, t) => (z > 0.82 && z < 1.5 && t > 0.565) || (t > 0.565 && t < 0.83 && ((z > -0.6 && z < 0.1) || (z > 0.24 && z < 0.72))) ? 'glass' : null });
  // A short round engine in a ring cowl.
  const E = [0, 1.8, 0]; body.lathe(E, [0, 0, 1], [[2.06, 0.55], [2.2, 0.66], [2.72, 0.64], [2.9, 0.54]], 12, i => i === 0 ? 'trim' : i === 1 ? 'paint' : 'navy'); body.lathe(E, [0, 0, 1], [[2.86, 0.45], [2.92, 0.42]], 10, 'black'); body.lathe(E, [0, 0, 1], [[2.88, 0.22], [3.0, 0.14]], 8, 'metal');
  for (let k = 0; k < 7; k++) { const t = (k + 0.5) / 7 * 2 * Math.PI; const [x, y] = [Math.sin(t), Math.cos(t)], q = (r, w) => [x * r + y * w, 1.8 + y * r - x * w, 2.93]; body.sheet([q(0.2, -0.05), q(0.42, -0.07), q(0.42, 0.07), q(0.2, 0.05)], 'silver'); } body.pipe([[-0.42, 1.28, 2.0], [-0.46, 1.14, 1.6]], 0.07, 'grey', 5);
  const wide = wings(body, skin, [{ at: [0, 3.04, 0.62], chord: 1.75, thick: 0.28 }, { at: [3.2, 3.1, 0.62], chord: 1.75, thick: 0.27 }, { at: [6.1, 3.17, 0.5], chord: 1.4, thick: 0.18 }, { at: [6.42, 3.2, 0.25], chord: 0.9, thick: 0.08 }], { from: 3.3, to: 5.95, cut: 0.74 }, { top: 'wing', under: 'cream', tip: 'navy' });
  both(s => body.pipe([[s * 0.68, 1.42, 0.0], [s * 3.1, 3.03, -0.05]], [[0.1, 0.05], [0.1, 0.05]], 'cream', 4));
  const elevator = tailplane(body, skin, { y: 2.32, half: 1.95, root: 1.2, tip: 0.85, hingeZ: -5.6, thick: 0.12 }, { top: 'stab', under: 'cream', tip: 'navy' });
  const rudder = fin(body, skin, 0, [[2.4, -4.05, 2.15, 0.08], [2.72, -4.85, 1.35, 0.14], [4.05, -5.42, 0.85, 0.09]], { from: 2.78, to: 3.98, cut: 0.6 }, { top: 'fin', tip: 'navy' });
  wing(body, [{ at: [0, 1.55, -5.35], chord: 0.55, thick: 0.05 }, { at: [0, 2.12, -4.6], chord: 1.3, thick: 0.09 }], { upright: true, kind: 'tail', top: 'fin', tip: 'navy' });
  // The floats: V-bottomed, with a step under the centre of mass, bumpers and water rudders. Struts and steps belong to the body.
  const hull = shape([[-3.5, 0.13, -0.08, 0.32, 0.2, 1.6, 5], [-2.4, 0.34, -0.22, 0.37, 0.08, 1.7, 5], [-0.62, 0.43, -0.32, 0.4, 0.02, 1.7, 5], [-0.52, 0.44, -0.42, 0.4, 0.0, 1.7, 5], [0.9, 0.44, -0.42, 0.42, 0.02, 1.7, 5], [2.3, 0.36, -0.3, 0.46, 0.18, 1.5, 4], [3.1, 0.18, 0.02, 0.5, 0.34, 1.6, 3], [3.4, 0.07, 0.26, 0.47, 0.38, 2, 2]]);
  const floats = [1, -1].map(s => { const p = new Pen(skin); fuselage(p, null, hull, { zs: [-3.5, -2.4, -0.62, -0.52, 0.9, 2.3, 3.1, 3.4], ts: [0, 0.3, 0.66, 1], cell: (z, t) => z > 3.05 ? 'trim' : t < 0.3 ? 'silver' : t < 0.66 ? 'paint' : 'cream', caps: ['silver', 'trim'], name: 'float' }); shift(p, 0, [s * 1.4, 0, 0]);
    p.pipe([[s * 1.4, 0.3, -3.44], [s * 1.4, 0.3, -3.62]], 0.04, 'metal', 4); p.block([s * 1.4, 0.05, -3.64], [0.02, 0.28, 0.12], 'navy'); return ['float', p, [s * 1.4, 0, 0], [1, 0, 0]]; });
  both(s => { for (const [z, u] of [[1.25, 1.05], [-1.35, -1.1]]) body.pipe([[s * 0.6, 1.34, u], [s * 1.36, 0.38, z]], [[0.08, 0.04], [0.08, 0.04]], 'silver', 4); body.pipe([[s * 0.62, 1.34, -1.0], [s * 1.3, 0.38, 1.1]], 0.025, 'metal', 4); body.block([s * 0.98, 0.86, 0.55], [0.12, 0.02, 0.18], 'trim'); });
  for (const z of [1.22, -1.32]) body.pipe([[1.2, 0.26, z], [-1.2, 0.26, z]], [[0.07, 0.04], [0.07, 0.04]], 'silver', 4);
  const hub = [0, 1.8, 3.04], [prop, blur] = propeller(skin, hub, 1.18, 3, { spin: 0.15, chord: 0.2, colour: 'cream' }), seats = [[0.34, 1.78, 0.56], [-0.34, 1.78, 0.56], [0.34, 1.78, -0.32], [-0.34, 1.78, -0.32]]; seats.forEach((p, i) => seat(body, p, form, { base: 1.33, back: 0.6, cloth: i < 2 ? 'seat' : 'seatDark' }));
  board(body, [0, 1.98, 1.33], [0.54, 0.15, 0.04]); both(s => { body.block([s * 0.34, 1.98, 1.09], [0.13, 0.05, 0.014], 'black'); }); lights(body, [6.45, 3.2, 0]); body.block([0, 4.08, -5.9], [0.03, 0.04, 0.07], 'red'); both(s => body.block([s * 4.6, 3.12, 0.55], [0.12, 0.05, 0.05], 'head'));
  const under = z => hull.ring(z).y0;
  return craft({ id: 'pelican_seaplane', name: 'Pelican Seaplane', kind: 'seaplane', mass: 1450, cruise: 30, topSpeed: 42, stallSpeed: 15, climb: 4.5, takeOff: 170, wingArea: 21, rotorRadius: null, door: 'from the float or the quay: a front and a rear door on each side', gear: [1, -1].flatMap(s => [[s * 1.4, under(2.3), 2.3], [s * 1.4, under(0.4), 0.4], [s * 1.4, under(-0.52), -0.52], [s * 1.4, under(-2.4), -2.4]].map(p => p.map(v => +v.toFixed(3)))), seats,
    board: [[1.42, 0.42, 0.6], [-1.42, 0.42, 0.6], [1.42, 0.42, -0.5], [-1.42, 0.42, -0.5]],
    solids: [[[0, 2.08, -0.5], [0.68, 0.88, 1.6]], [[0, 1.8, 2.0], [0.62, 0.56, 0.95]], [[0, 2.02, -3.05], [0.4, 0.58, 0.95]], [[0, 2.2, -4.95], [0.18, 0.34, 1.05]], [[3.2, 3.12, -0.22], [3.2, 0.17, 0.88]], [[-3.2, 3.12, -0.22], [3.2, 0.17, 0.88]], [[0, 2.32, -5.5], [1.95, 0.12, 0.62]], [[0, 3.25, -5.6], [0.08, 0.82, 0.75]], [[0, 1.82, -5.3], [0.05, 0.3, 0.6]], [[1.4, 0.02, -0.1], [0.42, 0.42, 3.2]], [[-1.4, 0.02, -0.1], [0.42, 0.42, 3.2]]] },
  skin, [0.98, 0.7, 0.12], [['body', body], ['glass', glass, [0, 2.4, 0.6]], ['propeller', prop, hub, [0, 0, 1]], ['propeller_blur', blur, hub, [0, 0, 1]], ['aileron_left', ...wide.left], ['aileron_right', ...wide.right], ['elevator', ...elevator], ['rudder', ...rudder], ...floats], { form, floor: 1.33, wall: 0.04 });
}

// ---- the cargo twin -----------------------------------------------------------------------------------------------------

export function courier() {
  const skin = new Skin({ ...unrolled(-7.0, 5.7, 38, 0, 'white'), wing: planform([0, 76, 128, 20], 7.9, -1.3, 1.15, 'white'), fin: profile([0, 96, 30, 24], -8.3, -6.2, 2.4, 4.9), stab: planform([32, 96, 52, 14], 2.6, -8.1, -6.3, 'white'), board: boardView([86, 96, 24, 10]) });
  const form = shape([[-6.95, 0.35, 2.62, 3.02, 2.84, 2.4, 3], [-5.4, 0.72, 1.95, 3.06, 2.55, 3, 3.6], [-3.6, 1.02, 1.12, 3.08, 2.0, 3.8, 4], [-2.5, 1.1, 0.74, 3.08, 1.85, 4.2, 4.2], [0, 1.1, 0.72, 3.08, 1.85, 4.2, 4.2], [2.9, 1.1, 0.72, 3.06, 1.85, 4, 4], [3.6, 1.06, 0.74, 2.9, 1.82, 3.8, 3.5], [4.2, 0.97, 0.78, 2.38, 1.72, 3.4, 3],
    [4.9, 0.76, 0.9, 1.94, 1.5, 2.8, 2.5], [5.4, 0.46, 1.06, 1.68, 1.4, 2.3, 2.2], [5.65, 0.14, 1.26, 1.48, 1.37, 2, 2]]);
  // Colour on the back and the tail, a white side with a broad arrow, a grey belly; the ramp is drawn into the raised tail.
  skin.rect(SIDES, -8, -0.1, 6, 0.18, 'silver').band(SIDES, [[-7, 0.45, 1.1], [-5, 0.5, 1.1], [-3, 0.76, 1.1], [2, 0.78, 1.1], [3.9, 0.8, 1.1]], 'paint').band(SIDES, [[4.2, 0.6, 0.66], [5.7, 0.6, 0.66]], 'amber').band(SIDES, [[-7, 0.4, 0.45], [-5, 0.45, 0.5], [-3, 0.72, 0.76], [1.95, 0.74, 0.78]], 'amber').fill(SIDES, [[5.8, 0.18], [5.8, 0.35], [-2.5, 0.35], [-3.6, 0.18]], 'paint').rect(SIDES, 4.05, 0.76, 5.5, 1.1, 'trim');
  skin.line(SIDES, [[-2.5, 0.22], [-2.5, 0.72], [-0.7, 0.72], [-0.7, 0.22]], 'grey').line(SIDES, [[2.0, 0.22], [2.0, 0.74], [2.72, 0.74], [2.72, 0.22]], 'grey').line(SIDES, [[-6.6, 0.3], [-3.3, 0.3], [-2.9, 0.0]], 'grey', false).text(SIDES, 'CARGO', -0.1, 0.55, 'navy', { scale: [2, 1] }).text(SIDES, 'CT-7', -4.55, 0.62, 'white', { scale: [1, 2] });
  both(s => { skin.rect('wing', s * 8, -2, s * 6.9, 2, 'paint').rect('wing', s * 6.85, -2, s * 6.65, 2, 'amber').line('wing', [[s * 4.5, -0.62], [s * 1.2, -0.62]], 'grey', false).line('wing', [[s * 2.85, -0.62], [s * 2.85, -1.4]], 'grey', false); skin.rect('stab', s * 2.7, -9, s * 2.0, 0, 'paint'); }); skin.text('wing', 'CT-7', 5.2, 0.12, 'navy', { scale: [2, 1] });
  skin.rect('fin', -9, 4.2, 0, 4.42, 'amber').rect('fin', -9, 4.42, 0, 9, 'white'); dials(skin, 5);
  const body = new Pen(skin), glass = new Pen(skin);
  fuselage(body, glass, form, { zs: [-6.95, -5.4, -3.6, -2.5, 2.15, 2.95, 3.56, 3.66, 4.2, 4.9, 5.4, 5.65], ts: [0, 0.18, 0.35, 0.57, 0.8, 0.9, 1], cabin: { from: 2.15, to: 4.9, floor: 1.2, wall: 0.045, front: 'trim', lining: 'inside' }, caps: ['trim', 'black'],
    cell: (z, t) => (z > 3.66 && z < 4.2 && t > 0.57) || (z > 2.95 && z < 3.56 && t > 0.57 && t < 0.8) ? 'glass' : null });
  const wide = wings(body, skin, [{ at: [0, 3.13, 0.95], chord: 2.15, thick: 0.34 }, { at: [2.7, 3.16, 0.95], chord: 2.15, thick: 0.34 }, { at: [7.45, 3.34, 0.68], chord: 1.4, thick: 0.2 }, { at: [7.8, 3.38, 0.42], chord: 0.95, thick: 0.08 }], { from: 4.7, to: 7.25, cut: 0.74 }, { top: 'wing', under: 'silver', tip: 'paint' });
  // Two engines under the wing, sponsons with double wheels at the sides.
  both(s => { const x = s * 2.65; pod(body, x, [[-1.5, 0.1, 2.78, 2.98], [-0.4, 0.36, 2.5, 3.2], [1.2, 0.44, 2.36, 3.26], [1.95, 0.38, 2.42, 3.14]], i => i === 2 ? 'paint' : 'white', { sides: 7, caps: ['trim', 'trim'] }); body.block([x, 2.36, 1.62], [0.2, 0.1, 0.32], 'trim'); body.pipe([[x + s * 0.3, 2.7, 0.45], [x + s * 0.48, 2.68, -0.15]], 0.11, 'grey', 4);
    pod(body, s * 1.12, [[-2.0, 0.08, 0.72, 0.95], [-1.3, 0.34, 0.42, 1.22], [0.35, 0.34, 0.42, 1.22], [1.15, 0.08, 0.66, 0.92]], i => i === 2 ? 'paint' : 'silver', { sides: 6 }); });
  // A tail plane on the raised tail with a fin at each end.
  const elevator = tailplane(body, skin, { y: 3.0, half: 2.45, root: 1.35, tip: 1.2, hingeZ: -7.3, thick: 0.16 }, { top: 'stab', under: 'silver', tip: 'paint' }), rudders = [1, -1].map(s => ['rudder', ...fin(body, skin, s * 2.5, [[2.45, -6.75, 1.0, 0.09], [3.0, -6.4, 1.6, 0.13], [4.75, -7.0, 0.95, 0.09]], { from: 3.12, to: 4.66, cut: 0.62 }, { top: 'fin', tip: 'white' })]);
  const wheels = [[1.28, 0.42, -0.55], [-1.28, 0.42, -0.55], [0, 0.34, 4.0]], tyres = wheels.map((at, i) => { const p = new Pen(skin); wheel(p, at, at[1], i < 2 ? 0.15 : 0.12, i < 2 ? 10 : 8); return ['wheel', p, at, [1, 0, 0]]; }); body.pipe([[0, 0.95, 3.85], [0, 0.5, 3.96]], 0.07, 'metal', 5);
  const hubs = [2.65, -2.65].map(x => [x, 2.78, 2.06]), props = hubs.map(h => propeller(skin, h, 1.3, 3, { spin: 0.24, chord: 0.24, colour: 'paint', inner: false }));
  const seats = [[0.46, 1.64, 3.36], [-0.46, 1.64, 3.36], [0.5, 1.64, 2.42], [-0.5, 1.64, 2.42]]; seats.forEach((p, i) => seat(body, p, form, { base: 1.2, cloth: i < 2 ? 'seatDark' : 'orange', half: 0.22 })); body.block([0, 1.52, 3.75], [0.13, 0.32, 0.4], 'trim'); board(body, [0, 1.84, 4.24], [0.72, 0.16, 0.05]);
  both(s => { body.block([s * 0.46, 1.86, 3.9], [0.15, 0.06, 0.016], 'black'); body.block([s * 0.52, 1.24, 5.12], [0.1, 0.07, 0.16], 'head'); }); lights(body, [7.84, 3.385, 0]); body.block([0, 3.18, 2.6], [0.04, 0.12, 0.1], 'red');
  return craft({ id: 'courier_twin', name: 'Courier Twin Cargo Plane', kind: 'plane', mass: 3900, cruise: 34, topSpeed: 50, stallSpeed: 18, climb: 5.5, takeOff: 190, wingArea: 29, rotorRadius: null, door: 'the crew door on each side behind the cockpit; freight goes in over the tail ramp', gear: wheels.map(([x, , z]) => [x, 0, z]), seats, board: [[1.7, 0, 2.4], [-1.7, 0, 2.4]],
    solids: [[[0, 1.9, 0.5], [1.06, 1.16, 3.1]], [[0, 1.62, 4.35], [0.8, 0.8, 0.8]], [[0, 2.05, -3.2], [0.98, 1.0, 0.75]], [[0, 2.5, -5.2], [0.72, 0.6, 1.4]], [[4.4, 3.24, -0.15], [3.4, 0.24, 1.05]], [[-4.4, 3.24, -0.15], [3.4, 0.24, 1.05]], [[2.65, 2.82, 0.55], [0.44, 0.44, 1.5]], [[-2.65, 2.82, 0.55], [0.44, 0.44, 1.5]], [[0, 3.0, -7.1], [2.45, 0.12, 0.75]], [[2.5, 3.6, -7.2], [0.08, 1.15, 0.7]], [[-2.5, 3.6, -7.2], [0.08, 1.15, 0.7]], [[0, 0.62, -0.4], [1.46, 0.62, 1.3]], [[0, 0.45, 4.0], [0.2, 0.45, 0.36]]] },
  skin, [0.16, 0.42, 0.36], [['body', body], ['glass', glass, [0, 2.2, 3.7]], ['propeller_left', props[0][0], hubs[0], [0, 0, 1]], ['propeller_right', props[1][0], hubs[1], [0, 0, 1]], ['propeller_blur', props[0][1], hubs[0], [0, 0, 1]], ['propeller_blur', props[1][1], hubs[1], [0, 0, 1]], ['aileron_left', ...wide.left], ['aileron_right', ...wide.right], ['elevator', ...elevator], ...rudders, ...tyres], { form, floor: 1.2, wall: 0.045 });
}

// ---- the ultralight -----------------------------------------------------------------------------------------------------

export function drift() {
  const skin = new Skin({ ...unrolled(-0.95, 1.85, 24), sail: planform([0, 48, 128, 58], 5.05, -1.75, 1.6, 'white'), board: boardView([0, 106, 14, 8]) });
  const form = shape([[-0.9, 0.16, 0.42, 0.74, 0.56, 2.4, 3], [-0.5, 0.27, 0.34, 0.86, 0.56, 2.8, 3], [0.2, 0.31, 0.32, 0.8, 0.55, 3, 3], [0.8, 0.31, 0.33, 0.86, 0.56, 3, 3], [1.2, 0.27, 0.36, 1.02, 0.6, 2.7, 2.6], [1.6, 0.17, 0.44, 0.82, 0.58, 2.3, 2.3], [1.82, 0.06, 0.52, 0.66, 0.58, 2, 2]]);
  skin.fill(SIDES, [[1.9, 0.3], [1.9, 0.5], [-1, 0.62], [-1, 0.42]], 'white').text(SIDES, 'D3', 1.02, 0.7, 'white', { scale: [2, 2] }); dials(skin, 2);
  // The sail: bright panels that run out from the nose, dark seams along the battens.
  const lead = [[0, 1.5], [0.4, 1.32], [1.4, 0.74], [2.6, 0.08], [3.8, -0.55], [4.9, -1.05]], trail = [[0, -1.6], [0.4, -1.5], [1.4, -1.12], [2.6, -1.06], [3.8, -1.18], [4.9, -1.3]], along = (l, x) => { let i = 0; while (i < l.length - 2 && x > l[i + 1][0]) i++; return lerp(l[i][1], l[i + 1][1], (x - l[i][0]) / (l[i + 1][0] - l[i][0])); };
  both(s => { const strip = (a, b, c) => { const up = [], down = []; for (let i = 0; i <= 12; i++) { const x = 5 * i / 12, lo = along(trail, x) - 0.05, hi = along(lead, x) + 0.05; up.push([s * x, lerp(hi, lo, a)]); down.unshift([s * x, lerp(hi, lo, b)]); } skin.fill('sail', [...up, ...down], c); };
    strip(-0.1, 0.36, 'paint'); strip(0.36, 0.5, 'yellow'); strip(0.5, 0.62, 'orange'); skin.fill('sail', [[s * 3.7, 3], [s * 6, 3], [s * 6, -3], [s * 3.7, -3]], 'paint').fill('sail', [[s * 3.45, 3], [s * 3.7, 3], [s * 3.7, -3], [s * 3.45, -3]], 'white'); for (const x of [0.9, 1.9, 2.9, 4.1]) skin.line('sail', [[s * x, along(lead, x)], [s * x, along(trail, x)]], 'grey', false); });
  const body = new Pen(skin), top = 2.62, height = x => top + 0.05 * x - 0.012 * x * x, camber = [0, 0.16, 0.13, 0.02], cuts = [0, 0.28, 0.6, 1];
  const p = (s, i, k) => { const [x, z0] = lead[i], z1 = trail[i][1], f = cuts[k]; return [s * x, height(x) + camber[k] * (1 - x / 7) + f * x * 0.035, lerp(z0, z1, f)]; };
  both(s => { for (let i = 0; i + 1 < lead.length; i++) for (let k = 0; k < 3; k++) body.sheet([p(s, i, k), p(s, i + 1, k), p(s, i + 1, k + 1), p(s, i, k + 1)], 'sail'); });
  both(s => body.pipe([0, 2, 3, 5].map(i => add(p(s, i, 0), [0, -0.01, 0])), [0.045, 0.045, 0.045, 0.03], 'navy', 5));
  // Frame of the wing: keel, cross tube, king post, control bar, wires.
  const hang = [0, 2.52, -0.15], bar = [0.72, 1.2, 0.86], end = [2.6, height(2.6) - 0.03, 0.05], wire = (a, b) => body.pipe([a, b], 0.011, 'grey', 3);
  body.pipe([[0, 2.6, 1.5], [0, 2.56, -1.68]], 0.04, 'silver', 5); body.pipe([[2.6, end[1], end[2]], [0, 2.53, 0.25], [-2.6, end[1], end[2]]], 0.035, 'silver', 5); body.pipe([[0, 2.6, 0.1], [0, 3.5, 0.0]], 0.03, 'silver', 5);
  body.pipe([[0.03, 2.54, 0.3], bar, [-bar[0], bar[1], bar[2]], [-0.03, 2.54, 0.3]], 0.028, 'silver', 5); both(s => body.pipe([[s * 0.2, bar[1], bar[2]], [s * 0.6, bar[1], bar[2]]], 0.036, 'black', 5));
  both(s => { wire([0, 3.46, 0], [s * 2.6, end[1] + 0.05, end[2]]); wire([s * bar[0], bar[1], bar[2]], [s * 2.6, end[1], end[2]]); }); wire([0, 3.46, 0], [0, 2.62, 1.48]); wire([0, 3.46, 0], [0, 2.6, -1.62]); both(s => { wire([s * bar[0], bar[1], bar[2]], [0, 2.58, 1.46]); wire([s * bar[0], bar[1], bar[2]], [0, 2.54, -1.6]); });
  // The open pod with two seats behind each other, mast, engine, axle.
  fuselage(body, null, form, { zs: [-0.9, -0.5, 0.2, 0.8, 1.2, 1.6, 1.82], ts: [0, 0.2, 0.38, 0.52, 0.66, 0.8, 1], cabin: { from: -0.5, to: 1.2, floor: 0.36, wall: 0.03, lining: 'inside', front: 'trim', frame: 'trim' }, caps: ['trim', 'white'], cell: (z, t) => z > -0.5 && z < 0.8 && t > 0.66 ? 'open' : null });
  body.pipe([[0, 0.6, -0.82], [0, 1.5, -0.62], hang], 0.045, 'silver', 5); both(s => body.pipe([[s * 0.24, 0.72, 0.88], [s * 0.2, 1.7, 0.4], [s * 0.03, 2.5, -0.1]], 0.022, 'silver', 4)); body.block([0, 1.14, 1.19], [0.2, 0.15, 0.01], 'shine', { pitch: -0.5 }); body.block([0, 1.02, 1.08], [0.17, 0.07, 0.05], 'trim', { yaw: Math.PI, front: 'board' });
  body.block([0, 1.18, -1.0], [0.17, 0.17, 0.2], 'black'); body.block([0, 1.18, -1.0], [0.3, 0.09, 0.1], 'silver'); body.block([0.24, 0.92, -0.98], [0.07, 0.07, 0.26], 'metal'); body.block([0, 1.45, -0.95], [0.17, 0.12, 0.035], 'grey'); body.lathe([0, 1.18, -1.3], [0, 0, 1], [[0, 0.06], [0.12, 0.09]], 6, 'metal'); body.pipe([[0, 0.7, -0.8], [0, 1.05, -1.0]], 0.05, 'metal', 4);
  const wheels = [[0.86, 0.2, -0.62], [-0.86, 0.2, -0.62], [0, 0.2, 1.42]], tyres = wheels.map(at => { const w = new Pen(skin); wheel(w, at, at[1], 0.065, 10, 'yellow'); return ['wheel', w, at, [1, 0, 0]]; });
  both(s => { body.pipe([[s * 0.2, 0.5, -0.55], [s * 0.84, 0.22, -0.62]], [[0.06, 0.025], [0.05, 0.025]], 'silver', 6); body.pipe([[0, 0.95, -0.76], [s * 0.78, 0.26, -0.62]], 0.018, 'silver', 4); pod(body, s * 0.86, [[-1.0, 0.03, 0.24, 0.32], [-0.72, 0.09, 0.2, 0.44], [-0.42, 0.085, 0.2, 0.4], [-0.32, 0.04, 0.22, 0.3]], 'paint', { sides: 6 }); body.block([s * 0.095, 0.3, 1.42], [0.015, 0.16, 0.035], 'silver'); }); body.block([0, 0.44, 1.42], [0.11, 0.02, 0.2], 'paint');
  const hub = [0, 1.18, -1.42], prop = new Pen(skin), blur = new Pen(skin), nut = q => q.lathe(hub, [0, 0, -1], [[-0.1, 0.09], [0.08, 0.08]], 6, 'silver'); nut(prop); nut(blur); blades(prop, hub, [0, 0, 1], 3, [[0.05, 0.08, 0.9], [0.4, 0.15, 0.5], [0.68, 0.13, 0.3], [0.8, 0.08, 0.25]], { thick: 0.03, phase: 0.1 }); streaks(blur, hub, [0, 0, 1], 3, [[0.7, 0.8, 1.6, 'tip'], [0.4, 0.54, 1.0, 'streak']], 0.1, 0.36);
  const seats = [[0, 0.74, 0.32], [0, 0.98, -0.34]]; body.block([0, 0.51, 0.38], [0.2, 0.145, 0.24], 'seatDark'); body.block([0, 0.9, 0.09], [0.18, 0.2, 0.035], 'seatDark', { pitch: -0.2 }); body.block([0, 0.64, -0.29], [0.17, 0.255, 0.25], 'seatDark'); body.block([0, 1.13, -0.575], [0.18, 0.28, 0.035], 'seatDark', { pitch: -0.12 });
  return craft({ id: 'drift_ultralight', name: 'Drift Ultralight', kind: 'plane', mass: 210, cruise: 17, topSpeed: 24, stallSpeed: 8.5, climb: 3.5, takeOff: 45, wingArea: 14.5, rotorRadius: null, door: 'open: step in from the side; the passenger sits behind the pilot', gear: wheels.map(([x, , z]) => [x, 0, z]), seats, board: [[1.0, 0, 0.45], [-1.0, 0, 0.45]],
    solids: [[[0, 0.66, 0.35], [0.28, 0.34, 1.4]], [[0, 1.25, -0.85], [0.26, 0.5, 0.36]], [[0, 0.32, -0.62], [0.95, 0.3, 0.32]], [[0, 2.68, -0.1], [1.4, 0.16, 1.5]], [[2.6, 2.74, -0.45], [1.25, 0.12, 0.75]], [[-2.6, 2.74, -0.45], [1.25, 0.12, 0.75]], [[4.3, 2.7, -0.95], [0.6, 0.12, 0.4]], [[-4.3, 2.7, -0.95], [0.6, 0.12, 0.4]], [[0, 3.05, 0.03], [0.05, 0.45, 0.08]]] },
  skin, [0.93, 0.24, 0.42], [['body', body], ['propeller', prop, hub, [0, 0, 1]], ['propeller_blur', blur, hub, [0, 0, 1]], ...tyres], { form, floor: 0.36, wall: 0.03, open: true });
}
