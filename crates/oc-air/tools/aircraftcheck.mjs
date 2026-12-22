// The checks every aircraft passes before it is written: triangles, winding, normals, closed bodies, seats in the cabin, gear on the ground,
// hinges, rotors that turn free, solids that fit, and floats that carry the seaplane.
import { add, cross, dot, len, round, sub, turned, unit, volume } from './aircraftkit.mjs';

const TURNS = /rotor$|^propeller|_blur$/, SWING = /^(aileron|elevator|rudder)/, HEAD = 0.84;
const key = p => p.slice(0, 3).map(v => Math.round(v * 2000)).join();
const points = list => list.flat().map(p => p.slice(0, 3)), box = list => [0, 1, 2].map(i => [Math.min(...list.map(p => p[i])), Math.max(...list.map(p => p[i]))]);
const names = (craft, test) => craft.parts.filter(p => test(p.name));

/** Fills in what can be measured: size without rotors, and the short forms of seats and solids. */
export function measure(craft) {
  const { out } = craft, b = box(names(craft, n => !/rotor$|_blur$/.test(n)).flatMap(p => points(p.pen.triangles)));
  out.seats = out.seats.map(at => ({ at, yaw: 0, pose: 'sit' })); out.solids = out.solids.map(([at, half]) => ({ at, half }));
  const { id, name, kind, ...rest } = out; const whole = box(craft.parts.flatMap(p => points(p.pen.triangles))); craft.span = Math.max(...whole.map(([l, h]) => h - l)); craft.middle = [0, round((b[1][0] + whole[1][1]) / 2), round((whole[2][0] + whole[2][1]) / 2)]; craft.out = { id, name, kind, size: b.map(([l, h]) => round(h - l)), ...rest };
}
/** Heights at which the vertical through (x, z) cuts triangles. */
const cuts = (list, x, z) => list.flatMap(([a, b, c]) => { const s = (p, q) => (q[0] - p[0]) * (z - p[2]) - (q[2] - p[2]) * (x - p[0]), [u, v, w] = [s(b, c), s(c, a), s(a, b)], d = u + v + w; return Math.abs(d) < 1e-9 || Math.min(u, v, w) * Math.max(u, v, w) < 0 ? [] : [(u * a[1] + v * b[1] + w * c[1]) / d]; }).sort((p, q) => p - q);
/** Volume of a closed body below y = 0: every triangle is clipped at the water and closed towards the origin, which lies on it. */
function sunk(list) { return list.reduce((s, t) => { const p = t.map(q => q.slice(0, 3)), poly = p.flatMap((a, i) => { const b = p[(i + 1) % 3], out = a[1] <= 0 ? [a] : []; if (a[1] <= 0 !== b[1] <= 0) out.push(add(a, sub(b, a).map(v => v * a[1] / (a[1] - b[1])))); return out; }); let v = 0; for (let i = 1; i + 1 < poly.length; i++) v += dot(poly[0], cross(poly[i], poly[i + 1])) / 6; return s + v; }, 0); }

export function check(craft) {
  const { out, form, floor, wall = 0.035 } = craft, errors = [], fail = m => errors.push(m), all = craft.parts.flatMap(p => p.pen.triangles), solidBody = names(craft, n => !TURNS.test(n)).flatMap(p => p.pen.triangles), part = n => craft.parts.find(p => p.name === n), body = part('body').pen.triangles;
  if (all.length < 500 || all.length > 2200) fail(`${all.length} triangles`);
  for (const { name, pen } of craft.parts) {
    for (const t of pen.triangles) {
      const n = unit(cross(sub(t[1].slice(0, 3), t[0].slice(0, 3)), sub(t[2].slice(0, 3), t[0].slice(0, 3))));
      if (t.some(p => p.length !== 8 || p.some(q => !Number.isFinite(q)) || p[6] < 0 || p[6] > 1 || p[7] < 0 || p[7] > 1)) { fail(`${name}: a bad vertex`); break; }
      if (t.some(p => Math.abs(len(p.slice(3, 6)) - 1) > 0.002) || (len(cross(sub(t[1].slice(0, 3), t[0].slice(0, 3)), sub(t[2].slice(0, 3), t[0].slice(0, 3)))) > 1e-4 && dot(n, t[0].slice(3, 6)) < 0.97)) { fail(`${name}: a normal does not fit its winding at ${t[0].slice(0, 3)}`); break; }
    }
    for (const [what, from, to] of pen.solid) {
      const list = pen.triangles.slice(from, to), edges = new Map();
      for (const t of list) { const k = t.map(key); for (let i = 0; i < 3; i++) if (k[i] !== k[(i + 1) % 3]) { const e = `${k[i]}|${k[(i + 1) % 3]}`; edges.set(e, (edges.get(e) ?? 0) + 1); } }
      const loose = [...edges].filter(([e, n]) => edges.get(e.split('|').reverse().join('|')) !== n);
      if (loose.length) fail(`${name}/${what}: ${loose.length} open edges, first ${loose[0][0].split('|').map(p => p.split(',').map(q => q / 2000).join(' ')).join(' to ')}`);
      if (volume(list) <= 0) fail(`${name}/${what}: inside out`);
    }
  }
  // Seats: the body fits between floor, walls and roof, and a cushion lies under every hip.
  out.seats.forEach(({ at: [x, y, z] }, i) => {
    const under = cuts(body, x + 0.003, z + 0.05).filter(h => h < y + 0.02).at(-1); if (under === undefined || y - under > 0.2 || y - under < 0.03) fail(`seat ${i}: hip ${y}, cushion ${under}`);
    if (y - 0.32 - floor < 0.03) fail(`seat ${i}: the feet go through the floor`);
    const over = cuts(body, x + 0.003, z - 0.03).find(h => h > y + 0.62); if (over !== undefined && over < y + HEAD) fail(`seat ${i}: head at ${round(y + HEAD)}, something at ${over}`);
    const room = (h, half, dz) => { const w = form.wide(z + dz, y + h, h < 0 ? 0.01 : wall); if (w < Math.abs(x) + half) fail(`seat ${i}: ${half} m half width does not fit at height ${round(y + h)}: ${round(w)} from the middle, seat at ${x}`); };
    if (!craft.open) { room(0, 0.17, 0); room(0.5, 0.21, -0.05); room(0.78, 0.09, -0.03); room(0.8, 0.085, -0.13); }
    if (!craft.open) for (const p of points(body)) if (Math.abs(p[0] - x) < 0.24 && Math.abs(p[2] - z - 0.1) < 0.241 && p[1] > floor + 0.005 && p[1] < y - 0.08 && Math.abs(p[0]) < Math.abs(x) + 0.23 && Math.abs(Math.abs(p[2] - z - 0.1) - 0.24) < 1e-3 && form.wide(p[2], p[1]) < Math.abs(p[0])) { fail(`seat ${i} pokes through the belly at ${p}`); break; }
    if (z > form.z1 || z < form.z0) fail(`seat ${i} lies outside the fuselage`);
    out.seats.forEach((o, j) => { if (j > i && Math.hypot(o.at[0] - x, o.at[2] - z) < 0.44) fail(`seats ${i} and ${j} overlap`); });
  });
  // The gear stands on the ground: every point lies on the lowest skin, and nothing lies deeper.
  const low = Math.min(...points(solidBody).map(p => p[1])), feet = points(names(craft, n => /^(body|wheel|float)$/.test(n)).flatMap(p => p.pen.triangles)), wet = out.kind === 'seaplane';
  if (!wet && Math.abs(low) > 0.002) fail(`the lowest point lies at ${low}`);
  for (const [x, y, z] of out.gear) { const skin = wet ? cuts(names(craft, n => n === 'float').flatMap(p => p.pen.triangles), x + 1e-3, z + 1e-3)[0] : cuts(names(craft, n => /^(body|wheel)$/.test(n)).flatMap(p => p.pen.triangles), x + 1e-3, z + 1e-3)[0] ?? Math.min(...feet.filter(p => Math.hypot(p[0] - x, p[2] - z) < 0.12).map(p => p[1])); if (!(Math.abs(skin - y) < 0.02)) fail(`gear point ${[x, y, z]}: the skin is at ${skin}`); }
  const gz = out.gear.map(p => p[2]); if (Math.min(...gz) >= 0 || Math.max(...gz) <= 0) fail('the centre of mass lies outside the gear');
  const facts = { triangles: all.length, size: out.size.map(v => +v.toFixed(2)).join(' x '), parts: craft.parts.map(p => `${p.name} ${p.pen.triangles.length}`).join(', ') };
  // Hinged surfaces: nothing ahead of the hinge but the round nose, the pivot in the middle of it.
  for (const { name, pen, pivot, axis } of names(craft, n => SWING.test(n))) {
    const p = points(pen.triangles).map(q => sub(q, pivot)), along = p.map(q => dot(q, axis)), ahead = p.map((q, i) => sub(q, axis.map(v => v * along[i]))[2]);
    if (Math.max(...ahead) > 0.02 || Math.max(...ahead) < -0.05) fail(`${name}: reaches ${round(Math.max(...ahead))} m ahead of its hinge`); if (Math.min(...ahead) > -0.12) fail(`${name}: too narrow`);
    const edge = along.filter((_, i) => ahead[i] > -0.05); if (Math.abs(Math.max(...edge) + Math.min(...edge)) > 0.05) fail(`${name}: the pivot is not in the middle of the hinge`);
    const nose = p.filter((_, i) => ahead[i] > -0.02).map((q, i) => len(cross(q, axis))); if (Math.max(...nose) > 0.09) fail(`${name}: its front edge strays ${round(Math.max(...nose))} m from the hinge line`);
    // One sign for all: a positive turn lifts the trailing edge of ailerons and elevator, and takes that of a rudder to the right.
    const edge2 = p.reduce((a, q) => q[2] < a[2] ? q : a), to = sub(turned(add(edge2, pivot), pivot, axis, 0.4), add(edge2, pivot)); if (/rudder/.test(name) ? to[0] > -0.04 : to[1] < 0.04) fail(`${name}: turns the wrong way`);
    if (Math.abs(len(axis) - 1) > 1e-3 || axis[/rudder/.test(name) ? 1 : 0] < 0.8) fail(`${name}: odd axis ${axis}`);
  }
  for (const { pen, pivot } of names(craft, n => n === 'wheel')) { const p = points(pen.triangles), r = Math.max(...p.map(q => Math.hypot(q[1] - pivot[1], q[2] - pivot[2]))); if (Math.abs(r - pivot[1]) > 0.003 || Math.abs(Math.min(...p.map(q => q[1]))) > 0.003) fail(`a wheel of ${round(r)} m turns about ${pivot}`); }
  // Rotors and propellers: balanced, clear of the ground and of everything else in their disc.
  for (const { name, pen, pivot, axis } of names(craft, n => TURNS.test(n))) {
    const p = points(pen.triangles).map(q => sub(q, pivot)), h = p.map(q => dot(q, axis)), r = p.map((q, i) => len(sub(q, axis.map(v => v * h[i])))), R = Math.max(...r), [h0, h1] = [Math.min(...h.filter((_, i) => r[i] > R * 0.3)) - 0.02, Math.max(...h.filter((_, i) => r[i] > R * 0.3)) + 0.02], sum = p.reduce((s, q) => add(s, q), [0, 0, 0]).map(v => v / p.length), off = len(sub(sum, axis.map(v => v * dot(sum, axis))));
    if (off > R * 0.02 + 0.01 && !/_blur/.test(name)) fail(`${name}: out of balance by ${round(off)} m`);
    if (name === 'main_rotor' && Math.abs(R - out.rotorRadius) > 0.02) fail(`main rotor radius ${round(R)}, rotorRadius ${out.rotorRadius}`);
    const hit = points(solidBody).find(q => { const d = sub(q, pivot), k = dot(d, axis), e = len(sub(d, axis.map(v => v * k))); return k > h0 && k < h1 && e < R + 0.01 && e > R * 0.3; }); if (hit) fail(`${name}: sweeps through ${hit}`);
    const ground = pivot[1] - (Math.abs(axis[1]) > 0.9 ? 0 : R); if (ground < 0.14) fail(`${name}: only ${round(ground)} m above the ground`);
    if (!/_blur/.test(name)) facts[`${name} clearance`] = round(ground);
  }
  // Solids: every box is filled by the aircraft on all six sides, and together they hold nearly all of it. Cut the triangles small first.
  const fine = []; const split = t => { const [a, b, c] = t, l = [len(sub(a, b)), len(sub(b, c)), len(sub(c, a))], m = Math.max(...l); if (m < 0.3) return void fine.push(t); const i = l.indexOf(m), [p, q, r] = [t[i], t[(i + 1) % 3], t[(i + 2) % 3]], h = p.map((v, k) => (v + q[k]) / 2); split([p, h, r]); split([h, q, r]); }; solidBody.forEach(t => split(t.map(p => p.slice(0, 3))));
  const spots = fine.map(([a, b, c]) => [a.map((v, i) => (v + b[i] + c[i]) / 3), len(cross(sub(b, a), sub(c, a))) / 2]), corners = fine.flat(), in_ = (q, s, m) => q.every((v, i) => Math.abs(v - s.at[i]) <= s.half[i] + m);
  out.solids.forEach((s, n) => { const inside = corners.filter(q => in_(q, s, 0.02)); if (!inside.length) return fail(`solid ${n} is empty`); box(inside).forEach(([l, h], i) => { const [a, b] = [s.at[i] - s.half[i], s.at[i] + s.half[i]]; if (l - a > 0.3 || b - h > 0.3) fail(`solid ${n} sticks out along ${'xyz'[i]}: box ${round(a)}..${round(b)}, body ${round(l)}..${round(h)}`); }); });
  const total = spots.reduce((s, q) => s + q[1], 0), held = spots.filter(([q]) => out.solids.some(s => in_(q, s, 0.12))).reduce((s, q) => s + q[1], 0) / total; facts.inSolids = `${Math.round(held * 100)} %`; if (held < 0.85) fail(`only ${facts.inSolids} of the skin lies in the solids; e.g. ${spots.filter(([q]) => !out.solids.some(s => in_(q, s, 0.12))).sort((a, b) => b[1] - a[1]).slice(0, 4).map(q => q[0].map(v => +v.toFixed(1)).join(' ')).join(' / ')}`);
  for (const b of out.board) { if (out.solids.some(s => in_(add(b, [0, 0.9, 0]), { at: s.at, half: s.half }, -0.02))) fail(`boarding place ${b} lies inside a solid`); if (!out.seats.some(s => Math.hypot(s.at[0] - b[0], s.at[2] - b[2]) < 1.7)) fail(`boarding place ${b} is far from every seat`); }
  if (wet) { const list = names(craft, n => n === 'float'), keep = list.reduce((s, p) => s + p.pen.solid.reduce((v, [, a, b]) => v + sunk(p.pen.triangles.slice(a, b)), 0), 0) * 1000; facts.floatsCarryKg = Math.round(keep); facts.draught = -low; if (keep < out.mass || keep > out.mass + out.seats.length * 85 + 250) fail(`the floats carry ${Math.round(keep)} kg at the waterline, the aircraft weighs ${out.mass}`); }
  for (const [k, lo, hi] of [['cruise', 10, 70], ['topSpeed', out.cruise + 3, 90], ['climb', 2, 20]]) if (!(out[k] >= lo && out[k] <= hi)) fail(`${k} ${out[k]}`);
  if (out.kind !== 'heli' && !(out.stallSpeed < out.cruise * 0.7 && out.wingArea > 5 && out.takeOff > 20)) fail('odd flight numbers');
  return { errors: [...new Set(errors)].slice(0, 14), facts };
}
