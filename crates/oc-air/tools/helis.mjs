// The two helicopters. All own shapes; no real make, badge or insignia.
import { Pen, Skin, add, blades, board, boardView, both, craft, dials, fuselage, pod, profile, seat, settle, shape, streaks, unrolled, wing } from './aircraftkit.mjs';

/** Two skids on bent cross tubes. */
function skids(pen, x, z0, z1, belly, r, colour) {
  const from = pen.triangles.length;
  both(s => pen.pipe([[s * x, 0, z0], [s * x, 0, z1 - 0.5], [s * x, 0.1, z1 - 0.15], [s * x, 0.3, z1]], r, colour, 5));
  for (const z of [z0 + 0.55, z1 - 0.95]) pen.pipe([[-x, 0.02, z], [-x * 0.76, belly * 0.8, z], [-x * 0.4, belly + 0.04, z], [x * 0.4, belly + 0.04, z], [x * 0.76, belly * 0.8, z], [x, 0.02, z]], r * 0.9, colour, 4);
  settle(pen, from);
}
const rotorHub = (pen, hub, r) => { pen.lathe(hub, [0, 1, 0], [[-0.16, r * 0.7], [-0.05, r], [0.05, r], [0.16, r * 0.45]], 8, i => i === 2 ? 'silver' : 'blade'); };

export function kestrel() {
  const skin = new Skin({ ...unrolled(-5.4, 2.2, 38), fin: profile([0, 76, 28, 26], -5.75, -4.5, 0.75, 2.6), board: boardView([30, 76, 18, 10]) }), sides = ['left', 'right'];
  const form = shape([[-5.35, 0.1, 1.42, 1.62, 1.52, 2, 2], [-3.6, 0.15, 1.3, 1.62, 1.47, 2, 2], [-2.2, 0.25, 1.1, 1.7, 1.42, 2.1, 2.1], [-1.35, 0.5, 0.76, 1.86, 1.3, 2.3, 2.6], [-0.65, 0.68, 0.5, 1.96, 1.2, 2.5, 3], [0.3, 0.74, 0.42, 1.98, 1.15, 2.6, 3], [1.0, 0.7, 0.43, 1.87, 1.08, 2.5, 2.7],
    [1.6, 0.53, 0.5, 1.53, 1.0, 2.3, 2.3], [2.0, 0.28, 0.66, 1.17, 0.92, 2.1, 2.1], [2.16, 0.08, 0.82, 0.98, 0.9, 2, 2]]);
  // White below, a dark line that sweeps from the nose up into the boom, paint above.
  skin.band(sides, [[-5.4, -0.1, 0.3], [-3.4, -0.1, 0.32], [-1.6, -0.1, 0.43], [0, -0.1, 0.36], [2.2, -0.1, 0.4]], 'white').band(sides, [[-5.4, 0.3, 0.44], [-3.4, 0.32, 0.5], [-1.6, 0.43, 0.54], [0, 0.36, 0.42], [2.2, 0.4, 0.43]], 'navy');
  skin.line(sides, [[0.06, 0.2], [0.06, 0.78], [0.96, 0.78], [1.0, 0.42], [0.86, 0.2]], 'grey').line(sides, [[-0.02, 0.22], [-0.02, 0.78], [-0.62, 0.78], [-0.66, 0.42], [-0.5, 0.22]], 'grey').rect(sides, 0.12, 0.33, 0.27, 0.37, 'trim').rect(sides, -0.6, 0.33, -0.46, 0.37, 'trim');
  skin.text(sides, 'K-417', -3.1, 0.74, 'white', { scale: [1, 3] }).rect(sides, 2.06, 0, 2.3, 1, 'head');
  skin.rect('fin', -9, 0, 0, 9, 'paint').rect('fin', -9, 2.2, 0, 9, 'white').rect('fin', -9, 2.08, 0, 2.2, 'navy').rect('fin', -9, 0, 0, 1.2, 'navy'); dials(skin, 3);
  const body = new Pen(skin), glass = new Pen(skin), main = new Pen(skin), tail = new Pen(skin), blur = new Pen(skin), blurTail = new Pen(skin);
  fuselage(body, glass, form, { zs: [-5.35, -3.6, -2.2, -1.35, -0.72, -0.6, -0.04, 0.08, 0.92, 1.02, 1.4, 1.74, 1.98, 2.16], ts: [0, 0.16, 0.29, 0.42, 0.5, 0.62, 0.75, 0.88, 1], cabin: { from: -0.72, to: 1.74, floor: 0.56, wall: 0.045, lining: 'inside', front: 'trim' },
    cell: (z, t) => z > 1.02 && z < 1.74 && t > 0.29 ? 'glass' : t > 0.42 && t < 0.75 && ((z > -0.6 && z < -0.04) || (z > 0.08 && z < 0.92)) ? 'glass' : null });
  // Engine cowl with intakes and an exhaust, the mast.
  fuselage(body, null, shape([[-1.95, 0.16, 1.72, 1.98, 1.8, 5, 2.2], [-1.2, 0.34, 1.86, 2.24, 1.95, 5, 2.4], [-0.3, 0.38, 1.94, 2.33, 2.0, 6, 2.6], [0.3, 0.27, 1.95, 2.2, 2.0, 6, 2.4], [0.62, 0.12, 1.93, 2.02, 1.95, 5, 2]]), { zs: [-1.95, -1.2, -0.3, 0.3, 0.62], ts: [0, 0.4, 0.6, 0.8, 1], cell: (z, t) => z > 0.3 ? 'trim' : t < 0.4 ? 'trim' : z < -1.2 && t < 0.8 ? 'grey' : 'paint', name: 'cowl' });
  both(s => body.pipe([[s * 0.16, 2.0, -1.6], [s * 0.2, 2.06, -2.0], [s * 0.26, 2.14, -2.2]], [0.075, 0.075, 0.085], 'grey', 6));
  body.pipe([[0, 2.25, -0.15], [0, 2.68, -0.15]], 0.055, 'metal', 6); body.lathe([0, 2.4, -0.15], [0, 1, 0], [[-0.08, 0.17], [0.0, 0.17], [0.05, 0.1]], 8, 'trim');
  rotorHub(main, [0, 2.74, -0.15], 0.17); blades(main, [0, 2.74, -0.15], [0, 1, 0], 3, [[0.1, 0.12, 0], [0.55, 0.14, 0.1], [0.8, 0.29, 0.1], [4.1, 0.27, 0.04], [4.6, 0.24, 0.02]], { thick: 0.045, droop: 0.004, phase: 0.18 });
  streaks(blur, [0, 2.7, -0.15], [0, 1, 0], 3, [[4.1, 4.6, 1.6, 'tip'], [2.7, 3.4, 1.1, 'streak'], [1.2, 1.8, 0.8, 'blade']], 0, 0.27);
  // Tail: a raked fin above and below the boom, a stabiliser with end plates, the tail rotor on the left.
  wing(body, [{ at: [0, 0.8, -5.2], chord: 0.36, thick: 0.06 }, { at: [0, 1.5, -4.78], chord: 0.74, thick: 0.13 }, { at: [0, 2.5, -5.24], chord: 0.42, thick: 0.06 }], { upright: true, kind: 'tail', top: 'fin', tip: 'white' });
  wing(body, [{ at: [1.0, 1.5, -4.0], chord: 0.4, thick: 0.06 }, { at: [-1.0, 1.5, -4.0], chord: 0.4, thick: 0.06 }], { kind: 'tail', top: 'white' });
  both(s => wing(body, [{ at: [s, 1.25, -4.16], chord: 0.34, thick: 0.05 }, { at: [s, 1.85, -4.02], chord: 0.42, thick: 0.05 }], { upright: true, kind: 'tail', top: 'paint', tip: 'navy' }));
  body.pipe([[0, 1.62, -5.2], [0.19, 1.62, -5.2]], 0.06, 'metal', 5); body.pipe([[0, 0.98, -5.4], [0, 0.7, -5.62]], 0.025, 'trim', 4);
  tail.lathe([0.24, 1.62, -5.2], [1, 0, 0], [[-0.06, 0.08], [0.06, 0.07]], 6, 'silver'); blades(tail, [0.24, 1.62, -5.2], [1, 0, 0], 2, [[0.04, 0.08, 0], [0.18, 0.13, 0.15], [0.56, 0.13, 0.08], [0.72, 0.12, 0.05]], { thick: 0.025, phase: 0.2 });
  streaks(blurTail, [0.24, 1.62, -5.2], [1, 0, 0], 2, [[0.62, 0.72, 1.9, 'tip'], [0.3, 0.42, 1.4, 'streak']], 0, 0.38);
  skids(body, 1.02, -1.35, 1.75, 0.42, 0.05, 'silver'); both(s => body.block([s * 0.9, 0.3, 0.5], [0.12, 0.018, 0.24], 'trim'));
  const seats = [[-0.32, 0.98, 0.52], [0.32, 0.98, 0.52], [0.3, 1.0, -0.26], [-0.3, 1.0, -0.26]]; seats.forEach((p, i) => seat(body, p, form, { base: 0.56, cloth: i < 2 ? 'seat' : 'seatDark', back: 0.66 }));
  body.block([0, 0.78, 1.34], [0.1, 0.23, 0.1], 'trim'); board(body, [0, 1.12, 1.36], [0.27, 0.12, 0.05]);
  both(s => body.pipe([[s * 0.32, 0.56, 1.02], [s * 0.32, 0.98, 0.9], [s * 0.32, 1.16, 0.88]], 0.018, 'black', 4));
  body.block([0, 0.42, 1.5], [0.08, 0.07, 0.08], 'head'); body.block([0, 2.52, -5.5], [0.03, 0.05, 0.06], 'red');
  return craft({ id: 'kestrel_heli', name: 'Kestrel Light Helicopter', kind: 'heli', mass: 720, cruise: 28, topSpeed: 40, stallSpeed: null, climb: 6.5, takeOff: 0, wingArea: 0, rotorRadius: 4.6, door: 'a front door on each side, the pilot sits on the right', gear: [[1.02, 0, 1.2], [-1.02, 0, 1.2], [1.02, 0, -1.3], [-1.02, 0, -1.3]],
    seats, board: [[-1.35, 0, 0.5], [1.35, 0, 0.5], [1.35, 0, -0.35], [-1.35, 0, -0.35]], solids: [[[0, 1.18, 0.25], [0.7, 0.76, 1.1]], [[0, 0.97, 1.72], [0.42, 0.45, 0.4]], [[0, 1.45, -1.2], [0.42, 0.6, 0.5]], [[0, 2.1, -0.5], [0.32, 0.2, 1.05]], [[0, 1.47, -3.6], [0.18, 0.2, 1.8]], [[0, 1.65, -5.2], [0.08, 0.85, 0.42]], [[0, 1.55, -4.2], [1.0, 0.28, 0.2]], [[1.0, 0.15, 0.1], [0.08, 0.15, 1.55]], [[-1.0, 0.15, 0.1], [0.08, 0.15, 1.55]]] },
  skin, [0.12, 0.56, 0.62], [['body', body], ['glass', glass, [0, 1.2, 0.6]], ['main_rotor', main, [0, 2.74, -0.15]], ['rotor_blur', blur, [0, 2.7, -0.15]], ['tail_rotor', tail, [0.24, 1.62, -5.2], [1, 0, 0]], ['rotor_blur', blurTail, [0.24, 1.62, -5.2], [1, 0, 0]]], { form, floor: 0.56, wall: 0.045 });
}

export function osprey() {
  const skin = new Skin({ ...unrolled(-6.7, 3.1, 40, 0, 'navy'), fin: profile([0, 80, 30, 24], -8.0, -6.4, 1.2, 3.5, 'navy'), belly: { at: [32, 80, 56, 16], from: [-0.8, -2.0], to: [0.8, 1.6], on: p => [p[0], p[2]], base: 'navy' }, board: boardView([90, 80, 24, 10]) }), sides = ['left', 'right'];
  const form = shape([[-6.6, 0.12, 1.84, 2.12, 1.98, 2, 2], [-4.4, 0.2, 1.6, 2.12, 1.86, 2, 2], [-2.9, 0.42, 1.22, 2.18, 1.7, 2.2, 2.2], [-1.95, 0.74, 0.84, 2.24, 1.5, 2.6, 2.8], [-1.2, 0.89, 0.62, 2.27, 1.4, 3, 3.4], [0.4, 0.92, 0.55, 2.29, 1.38, 3.2, 3.6], [1.35, 0.88, 0.55, 2.2, 1.33, 3, 3.2],
    [2.05, 0.74, 0.6, 1.86, 1.2, 2.7, 2.6], [2.65, 0.5, 0.7, 1.42, 1.05, 2.3, 2.3], [3.0, 0.22, 0.86, 1.15, 0.98, 2, 2]]);
  // Navy and white with a band of checks, as on our patrol car; an orange tail for rescue work.
  skin.fill(sides, [[1.3, -0.1], [1.0, 1.1], [-2.2, 1.1], [-1.5, -0.1]], 'white');
  for (const [a, n] of [[2.72, 34]]) for (let i = 0; i < n; i++) for (let k = 0; k < 2; k++) skin.rect(sides, a - i * 0.23, 0.485 + k * 0.025, a - 0.23 - i * 0.23, 0.51 + k * 0.025, (i + k) % 2 ? 'navy' : 'white');
  skin.text(sides, 'POLICE', -3.7, 0.72, 'white', { scale: [1, 2] }).rect(sides, -6.7, -0.1, -5.7, 1.1, 'orange').rect(sides, -5.7, -0.1, -5.5, 1.1, 'white');
  skin.line(sides, [[1.08, 0.2], [1.08, 0.8], [1.8, 0.8], [1.8, 0.42], [1.7, 0.2]], 'grey').line(sides, [[0.98, 0.14], [0.98, 0.84], [-1.02, 0.84], [-1.02, 0.14]], 'grey').rect(sides, 1.14, 0.42, 1.34, 0.45, 'silver').text(sides, 'POLICE', -0.3, 0.37, 'navy', { large: true });
  skin.rect('fin', -9, 0, 0, 9, 'orange').rect('fin', -9, 2.95, 0, 3.12, 'white').rect('fin', -9, 3.12, 0, 9, 'navy'); dials(skin, 4);
  const body = new Pen(skin), glass = new Pen(skin), main = new Pen(skin), tail = new Pen(skin), blur = new Pen(skin), blurTail = new Pen(skin), lamp = new Pen(skin);
  fuselage(body, glass, form, { zs: [-6.6, -4.4, -2.9, -1.95, -1.3, -0.94, 0.9, 1.14, 1.72, 1.82, 2.2, 2.5, 3.0], ts: [0, 0.16, 0.31, 0.44, 0.535, 0.76, 0.88, 1], cabin: { from: -1.3, to: 2.5, floor: 0.7, wall: 0.045, lining: 'inside', front: 'trim' },
    cell: (z, t) => z > 1.82 && z < 2.5 && t > 0.44 ? 'glass' : z > 2.2 && z < 2.5 && t > 0.3 ? 'glass' : t > 0.535 && t < 0.76 && ((z > -0.94 && z < 0.9) || (z > 1.14 && z < 1.72)) ? 'glass' : null });
  // Two turbines side by side under one broad cowl.
  fuselage(body, null, shape([[-2.6, 0.24, 2.1, 2.4, 2.2, 5, 2.4], [-1.7, 0.6, 2.2, 2.74, 2.35, 6, 3], [-0.3, 0.66, 2.24, 2.86, 2.4, 7, 3.2], [0.6, 0.56, 2.24, 2.7, 2.36, 7, 2.8], [1.05, 0.34, 2.22, 2.44, 2.28, 5, 2.2]]), { zs: [-2.6, -1.7, -0.3, 0.6, 1.05], ts: [0, 0.4, 0.55, 0.77, 1], cell: (z, t) => t < 0.4 ? 'trim' : z > -1.7 && z < -0.3 && t < 0.55 ? 'grey' : t < 0.55 && z > 0 ? 'white' : 'navy', name: 'cowl' });
  both(s => { pod(body, s * 0.34, [[0.66, 0.14, 2.44, 2.68], [0.98, 0.17, 2.42, 2.7]], 'navy', { sides: 6, caps: ['navy', 'black'] }); body.pipe([[s * 0.36, 2.52, -1.7], [s * 0.42, 2.56, -2.25], [s * 0.56, 2.6, -2.45]], [0.13, 0.13, 0.14], 'grey', 5); });
  body.pipe([[0, 2.75, -0.1], [0, 3.2, -0.1]], 0.08, 'metal', 6); body.lathe([0, 2.94, -0.1], [0, 1, 0], [[-0.1, 0.24], [0, 0.24], [0.06, 0.13]], 8, 'trim');
  rotorHub(main, [0, 3.26, -0.1], 0.24); blades(main, [0, 3.26, -0.1], [0, 1, 0], 4, [[0.12, 0.17, 0], [0.8, 0.36, 0.1], [4.85, 0.34, 0.04], [5.4, 0.28, 0.02]], { thick: 0.055, droop: 0.0035, phase: 0.16 });
  streaks(blur, [0, 3.22, -0.1], [0, 1, 0], 4, [[4.85, 5.4, 1.2, 'tip'], [3.1, 3.9, 0.8, 'streak'], [1.4, 2.1, 0.6, 'blade']], 0, 0.4);
  // The tail fan turns in a ring; a tall fin stands on it, a stabiliser with slanted end plates sits ahead.
  const eye = [0, 1.98, -7.15], ring = [[-0.13, 0.56], [-0.1, 0.8], [0.1, 0.8], [0.13, 0.56]], n = 12, on = (k, [x, r]) => { const t = k / n * 2 * Math.PI; return add(eye, [x, Math.cos(t) * r, Math.sin(t) * r]); };
  body.body('duct', () => { for (let k = 0; k < n; k++) for (let i = 0; i < 4; i++) body.patch(on(k, ring[i]), on(k, ring[(i + 1) % 4]), on((k + 1) % n, ring[(i + 1) % 4]), on((k + 1) % n, ring[i]), i === 3 ? 'trim' : 'fin'); });
  wing(body, [{ at: [0, 2.6, -6.62], chord: 1.02, thick: 0.2 }, { at: [0, 3.5, -7.4], chord: 0.55, thick: 0.08 }], { upright: true, kind: 'tail', top: 'fin', tip: 'navy' });
  body.pipe([eye.with(2, -6.5), eye.with(0, 0.05), [0, 1.98, -7.75]], 0.045, 'metal', 4);
  tail.lathe(eye, [1, 0, 0], [[-0.11, 0.09], [-0.06, 0.15], [0.06, 0.15], [0.13, 0.05]], 8, 'silver'); blades(tail, eye, [1, 0, 0], 7, [[0.1, 0.1, 0.5], [0.53, 0.15, 0.35]], { thick: 0.02, tip: 'metal' });
  streaks(blurTail, eye, [1, 0, 0], 4, [[0.4, 0.53, 1.0, 'metal'], [0.2, 0.3, 0.9, 'streak']], 0, 0.5);
  wing(body, [{ at: [1.35, 1.9, -5.0], chord: 0.5, thick: 0.08 }, { at: [-1.35, 1.9, -5.0], chord: 0.5, thick: 0.08 }], { kind: 'tail', top: 'white' });
  both(s => wing(body, [{ at: [s * 1.35, 1.5, -5.16], chord: 0.42, thick: 0.06 }, { at: [s * 1.35, 2.45, -5.02], chord: 0.55, thick: 0.06 }], { upright: true, kind: 'tail', top: 'navy', tip: 'orange' }));
  skids(body, 1.2, -1.5, 2.35, 0.54, 0.06, 'grey'); both(s => body.block([s * 1.02, 0.36, 0.4], [0.13, 0.02, 0.85], 'trim'));
  // Rescue winch over the left door, camera ball under the nose, beacons, loudspeaker.
  body.pipe([[0.5, 2.36, 0.45], [1.0, 2.5, 0.45], [1.24, 2.42, 0.45]], 0.055, 'orange', 4); body.block([1.2, 2.34, 0.45], [0.09, 0.09, 0.15], 'orange'); body.pipe([[1.24, 2.26, 0.45], [1.24, 2.06, 0.45]], 0.02, 'black', 4);
  body.lathe([0, 0.52, 2.32], [0, 1, 0], [[-0.17, 0.09], [-0.06, 0.18], [0.16, 0.14]], 7, 'black'); body.block([0, 0.48, 2.49], [0.07, 0.06, 0.03], 'sky');
  both(s => body.block([s * 0.5, form.skinAt(-0.6, 0.5) - 0.02, -0.6], [0.1, 0.05, 0.14], s > 0 ? 'red' : 'blue')); body.block([0.26, 2.9, -0.75], [0.09, 0.07, 0.12], 'red'); body.block([-0.26, 2.9, -0.75], [0.09, 0.07, 0.12], 'blue'); body.block([-0.5, 0.52, 1.45], [0.14, 0.09, 0.1], 'black');
  body.pipe([[0.5, 0.62, 1.78], [0.5, 0.5, 1.78]], 0.05, 'trim', 5); lamp.pipe([[0.5, 0.52, 1.78], [0.5, 0.36, 1.78]], 0.05, 'metal', 4); lamp.lathe([0.5, 0.34, 1.7], [0, -0.12, 1], [[-0.12, 0.09], [0, 0.17], [0.22, 0.19], [0.225, 0.16], [0.226, 0.001]], 7, i => i >= 3 ? 'head' : 'black');
  const seats = [[-0.4, 1.14, 1.3], [0.4, 1.14, 1.3], [0.56, 1.14, -0.52], [-0.56, 1.14, -0.52], [0, 1.14, -0.72]]; seats.forEach((p, i) => seat(body, p, form, { base: 0.7, cloth: i < 2 ? 'seatDark' : 'orange', back: 0.68, half: 0.22 }));
  body.block([0, 0.94, 1.98], [0.14, 0.24, 0.26], 'trim'); board(body, [0, 1.28, 2.08], [0.52, 0.13, 0.05]); both(s => body.pipe([[s * 0.4, 0.7, 1.82], [s * 0.4, 1.1, 1.7], [s * 0.4, 1.32, 1.68]], 0.02, 'black', 4));
  return craft({ id: 'osprey_heli', name: 'Osprey Patrol Helicopter', kind: 'heli', mass: 1950, cruise: 34, topSpeed: 48, stallSpeed: null, climb: 8, takeOff: 0, wingArea: 0, rotorRadius: 5.4, door: 'front doors for the crew, a sliding door on each side for the back', gear: [[1.2, 0, 1.7], [-1.2, 0, 1.7], [1.2, 0, -1.4], [-1.2, 0, -1.4]],
    seats, board: [[-1.6, 0, 1.4], [1.6, 0, 1.4], [1.6, 0, 0], [-1.6, 0, 0]], solids: [[[0, 1.42, 0.35], [0.9, 0.84, 1.65]], [[0, 1.05, 2.5], [0.52, 0.42, 0.5]], [[0, 1.7, -2.1], [0.6, 0.6, 0.85]], [[0, 2.55, -0.7], [0.62, 0.3, 1.7]], [[0, 1.87, -4.7], [0.24, 0.28, 1.8]], [[0, 2.35, -7.15], [0.14, 1.12, 0.8]], [[0, 1.95, -5.25], [1.38, 0.45, 0.26]], [[1.2, 0.2, 0.4], [0.1, 0.2, 1.95]], [[-1.2, 0.2, 0.4], [0.1, 0.2, 1.95]]] },
  skin, [1, 1, 1], [['body', body], ['glass', glass, [0, 1.6, 1]], ['main_rotor', main, [0, 3.26, -0.1]], ['rotor_blur', blur, [0, 3.22, -0.1]], ['tail_rotor', tail, eye, [1, 0, 0]], ['rotor_blur', blurTail, eye, [1, 0, 0]], ['searchlight', lamp, [0.5, 0.36, 1.78]]], { form, floor: 0.7, wall: 0.045 });
}
