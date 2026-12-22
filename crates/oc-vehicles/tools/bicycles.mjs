// The bicycles, drawn from numbers for make-vehicles.mjs. The measures are those of `BICYCLES` in crates/oc-vehicles/src/bikes.rs.
// Besides what a motorbike has (body, steered front, two wheels) a file holds `cranks`: the chainring with both cranks about their
// axle, the left one hanging down; the left and the right pedal about their own; and the stand, folded down, about its hinge.
// Our own designs; no real make.

const GRID = ['paint', 'accent', 'black', 'metal', 'grey', 'seat', 'rubber', 'glass', 'head', 'tail', 'amber', 'dark', 'basket', 'rim', 'grip', 'dark'];
const BICYCLES = [
  { id: 'tallow_city', wheelbase: 1.08, radius: 0.35, top: [0, 0.93, 0.2844], low: [0, 0.62, 0.3912], crank: [0, 0.28, -0.1], pedal: 0.155, stand: [0.05, 0.27, -0.17],
    accent: [233, 228, 214, 255], rim: [176, 180, 184, 255], grip: [92, 58, 38, 255], build: city },
  { id: 'tallow_sprint', wheelbase: 1.0, radius: 0.34, top: [0, 0.9, 0.262], low: [0, 0.66, 0.3362], crank: [0, 0.28, -0.05], pedal: 0.14, stand: [0.045, 0.27, -0.12],
    accent: [238, 236, 230, 255], rim: [34, 35, 40, 255], grip: [30, 31, 34, 255], deep: true, build: racer },
];

const both = f => [1, -1].forEach(f);

/** A town bicycle: a low frame, mudguards, a rack, a chain guard, and a basket on the bars. */
function city({ body, front, b, nose, rear, arc, plate, wedge, chain }) {
  const saddle = [0, 0.84, -0.335];
  body.tube(b.crank, [0, 0.68, -0.268], 0.019, 0.019, 6, 'paint'); body.tube([0, 0.67, -0.264], saddle, 0.014, 0.014, 5, 'metal');
  body.tube([0, 0.61, 0.3946], [0, 0.81, 0.3257], 0.025, 0.025, 6, 'paint');
  body.tube(b.crank, [0, 0.645, 0.383], 0.021, 0.021, 6, 'paint'); body.tube([0, 0.53, -0.21], [0, 0.765, 0.342], 0.018, 0.018, 6, 'paint');
  both(x => {
    body.tube([x * 0.03, b.crank[1], b.crank[2]], [x * 0.062, rear[1], rear[2]], 0.012, 0.01, 4, 'paint');
    body.tube([x * 0.02, 0.65, -0.258], [x * 0.062, rear[1], rear[2]], 0.01, 0.009, 4, 'paint');
    // The rack.
    body.tube([x * 0.06, 0.735, -0.33], [x * 0.06, 0.735, -0.79], 0.008, 0.008, 4, 'dark'); body.tube([x * 0.06, 0.735, -0.66], [x * 0.066, rear[1], rear[2]], 0.007, 0.007, 4, 'dark');
  });
  for (const z of [-0.36, -0.5, -0.64, -0.78]) body.box([-0.066, 0.732, z - 0.012], [0.066, 0.746, z + 0.012], 'dark');
  body.tube([0, 0.735, -0.34], [0, 0.66, -0.262], 0.008, 0.008, 4, 'dark');
  arc(b.radius + 0.03, 0.35, 3.05, 0.03, 'paint', rear, body, 9);
  body.box([-0.03, 0.62, -0.86], [0.03, 0.68, -0.825], 'tail');
  // The chain guard, on the right, over the upper half of the chain.
  plate([[0.19, 0.03], [0.26, 0.08], [0.4, 0.055], [0.41, -0.54], [0.335, -0.6], [0.3, -0.56], [0.25, -0.3], [0.2, -0.1]], -0.073, -0.061, 'accent');
  wedge(body, [-0.47, 0.862, 0.892, 0.088], [-0.36, 0.848, 0.888, 0.078], 'seat'); wedge(body, [-0.36, 0.848, 0.888, 0.078], [-0.18, 0.858, 0.884, 0.022], 'seat');
  both(x => body.tube([x * 0.05, 0.85, -0.44], [x * 0.05, 0.81, -0.4], 0.02, 0.02, 5, 'metal'));
  // What turns with the bars.
  both(x => {
    front.tube([x * 0.052, 0.6, 0.405], [x * 0.058, nose[1], nose[2]], 0.013, 0.01, 5, 'paint');
    front.tube([x * 0.008, 0.95, 0.282], [x * 0.15, 1.02, 0.275], 0.0125, 0.0125, 5, 'metal'); front.tube([x * 0.15, 1.02, 0.275], [x * 0.245, 1.04, 0.2], 0.0125, 0.0125, 5, 'metal');
    front.tube([x * 0.24, 1.04, 0.205], [x * 0.3, 1.04, 0.105], 0.018, 0.018, 6, 'grip'); front.tube([x * 0.19, 1.02, 0.27], [x * 0.285, 1.01, 0.165], 0.006, 0.006, 3, 'black');
    // The stays of the mudguard and of the basket.
    front.tube([x * 0.035, 0.6, 0.77], [x * 0.062, nose[1], nose[2]], 0.005, 0.005, 3, 'metal'); front.tube([x * 0.1, 0.735, 0.55], [x * 0.062, nose[1], nose[2]], 0.006, 0.006, 3, 'metal');
  });
  front.box([-0.062, 0.592, 0.378], [0.062, 0.622, 0.428], 'paint'); front.tube([0, 0.8, 0.329], [0, 0.955, 0.276], 0.015, 0.014, 5, 'metal');
  front.box([0.105, 1.012, 0.268], [0.15, 1.052, 0.308], 'metal');
  arc(b.radius + 0.03, 0.75, 2.6, 0.03, 'paint', nose, front, 7);
  front.tube([0, 0.665, 0.43], [0, 0.665, 0.475], 0.03, 0.045, 7, 'black'); front.tube([0, 0.665, 0.475], [0, 0.665, 0.49], 0.042, 0.036, 7, 'head');
  // The basket, wider at the brim.
  const at = (x, y, z) => [x * (0.13 + (y - 0.735) * 0.18), y, z === 0 ? 0.43 - (y - 0.735) * 0.05 : 0.66 + (y - 0.735) * 0.2], lo = 0.735, hi = 0.94;
  const wall = (p, q, r, s, sw = 'basket') => { front.quad(p, q, r, s, sw); front.quad(s, r, q, p, 'grip'); };
  wall(at(1, lo, 1), at(1, hi, 1), at(-1, hi, 1), at(-1, lo, 1)); wall(at(-1, lo, 0), at(-1, hi, 0), at(1, hi, 0), at(1, lo, 0));
  wall(at(1, lo, 0), at(1, hi, 0), at(1, hi, 1), at(1, lo, 1)); wall(at(-1, lo, 1), at(-1, hi, 1), at(-1, hi, 0), at(-1, lo, 0)); wall(at(1, lo, 0), at(1, lo, 1), at(-1, lo, 1), at(-1, lo, 0));
  const brim = [at(1, hi, 0), at(1, hi, 1), at(-1, hi, 1), at(-1, hi, 0)]; brim.forEach((p, i) => front.tube(p, brim[(i + 1) % 4], 0.011, 0.011, 4, 'grip'));
  chain(0.085, 0.04);
}

/** A light one: a tight frame, drop bars, a deep rim, a bottle, and nothing that is not needed. */
function racer({ body, front, b, nose, rear, wedge, chain }) {
  body.tube(b.crank, [0, 0.79, -0.215], 0.02, 0.017, 6, 'paint'); body.tube([0, 0.78, -0.212], [0, 0.895, -0.25], 0.013, 0.013, 5, 'black');
  body.tube([0, 0.65, 0.3393], [0, 0.82, 0.2867], 0.026, 0.024, 6, 'paint'); body.tube([0, 0.7, 0.3238], [0, 0.755, 0.3068], 0.0275, 0.0265, 6, 'accent');
  const down = t => [0, 0.28 + (0.69 - 0.28) * t, -0.05 + (0.327 + 0.05) * t];
  body.tube(down(0), down(0.3), 0.027, 0.027, 6, 'paint'); body.tube(down(0.3), down(0.72), 0.027, 0.027, 6, 'accent'); body.tube(down(0.72), down(1), 0.027, 0.026, 6, 'paint');
  body.tube([0, 0.765, -0.207], [0, 0.785, 0.298], 0.017, 0.02, 6, 'paint');
  both(x => {
    body.tube([x * 0.03, b.crank[1], b.crank[2]], [x * 0.06, rear[1], rear[2]], 0.012, 0.009, 4, 'paint');
    body.tube([x * 0.018, 0.72, -0.193], [x * 0.06, rear[1], rear[2]], 0.01, 0.008, 4, 'accent');
  });
  // The bottle on the lower tube.
  body.tube([0, 0.445, 0.04], [0, 0.6, 0.182], 0.034, 0.034, 7, 'accent'); body.tube([0, 0.6, 0.182], [0, 0.63, 0.21], 0.02, 0.014, 6, 'black');
  wedge(body, [-0.4, 0.915, 0.94, 0.07], [-0.29, 0.9, 0.93, 0.055], 'seat'); wedge(body, [-0.29, 0.9, 0.93, 0.055], [-0.12, 0.905, 0.928, 0.018], 'seat');
  body.box([-0.022, 0.8, -0.262], [0.022, 0.85, -0.235], 'tail');
  both(x => {
    front.tube([x * 0.045, 0.64, 0.345], [x * 0.052, nose[1], nose[2]], 0.015, 0.009, 5, 'paint');
    // Drop bars: across, out over the hoods, down and back again.
    const way = [[0.008, 0.915, 0.35], [0.19, 0.915, 0.35], [0.21, 0.905, 0.425], [0.215, 0.85, 0.45], [0.22, 0.79, 0.42], [0.222, 0.775, 0.33]];
    way.slice(1).forEach((p, i) => front.tube([x * way[i][0], ...way[i].slice(1)], [x * p[0], p[1], p[2]], 0.0145, 0.0145, 5, i ? 'grip' : 'black'));
    front.tube([x * 0.209, 0.918, 0.4], [x * 0.212, 0.945, 0.468], 0.018, 0.014, 5, 'black'); front.tube([x * 0.212, 0.925, 0.468], [x * 0.216, 0.82, 0.478], 0.007, 0.006, 3, 'metal');
  });
  front.box([-0.056, 0.63, 0.318], [0.056, 0.665, 0.368], 'paint'); front.tube([0, 0.81, 0.29], [0, 0.89, 0.265], 0.018, 0.018, 5, 'black'); front.tube([0, 0.88, 0.262], [0, 0.915, 0.36], 0.017, 0.016, 5, 'black');
  front.box([-0.024, 0.858, 0.35], [0.024, 0.9, 0.392], 'black'); front.box([-0.02, 0.862, 0.392], [0.02, 0.896, 0.4], 'head');
  chain(0.1, 0.035);
}

export function makeBicycles({ Mesh, C, SIZE, unit, sub, round }) {
  return BICYCLES.map(b => {
    const colour = { paint: C.paint, accent: b.accent, black: C.black, metal: C.metal, grey: C.grey, seat: [66, 44, 32, 255], rubber: [34, 35, 38, 255], glass: C.glass, head: C.head, tail: C.tail, amber: C.amber,
      dark: [58, 60, 64, 255], basket: [164, 120, 72, 255], rim: b.rim, grip: b.grip };
    const skin = new Uint8Array(SIZE * SIZE * 4);
    for (let y = 0; y < SIZE; y++) for (let x = 0; x < SIZE; x++) skin.set(colour[GRID[(y >> 4) * 8 + (x >> 4)]] ?? C.trim, (y * SIZE + x) * 4);
    const uv = (_, s) => { const k = GRID.indexOf(s); if (k < 0) throw new Error(`no swatch ${s}`); return () => [((k % 8) * 16 + 8) / SIZE, ((k >> 3) * 16 + 8) / SIZE]; };
    const mesh = () => new Mesh(uv), body = mesh(), front = mesh(), cranks = mesh(), pedal = mesh(), stand = mesh();
    const nose = [0, b.radius, b.wheelbase / 2], rear = [0, b.radius, -b.wheelbase / 2];
    /** A strip bent about a hub, seen from both sides; 0 is ahead, a half turn is behind. */
    const arc = (r, a0, a1, w, sw, hub, m, parts) => { for (let i = 0; i < parts; i++) { const p = a => { const t = a0 + (a1 - a0) * a / parts; return [hub[1] + Math.sin(t) * r, hub[2] + Math.cos(t) * r]; }, [a, c] = [p(i), p(i + 1)];
      m.quad([-w, ...a], [w, ...a], [w, ...c], [-w, ...c], sw); m.quad([w, ...a], [-w, ...a], [-w, ...c], [w, ...c], 'dark'); } };
    /** An upright board between two x, its outline as [y, z] in order. */
    const plate = (line, x0, x1, sw) => { const n = line.length, area = line.reduce((s, p, i) => { const q = line[(i + 1) % n]; return s + p[0] * q[1] - q[0] * p[1]; }, 0), p = area > 0 ? line : [...line].reverse();
      for (let i = 1; i + 1 < n; i++) { body.face([p[0], p[i], p[i + 1]].map(q => [x1, ...q]), sw); body.face([p[0], p[i + 1], p[i]].map(q => [x0, ...q]), sw); }
      p.forEach((q, i) => { const r = p[(i + 1) % n]; body.quad([x0, ...q], [x0, ...r], [x1, ...r], [x1, ...q], sw); }); };
    /** A block between two cross sections [z, bottom, top, half width], narrower at the top. */
    const wedge = (m, [z0, lo0, hi0, w0], [z1, lo1, hi1, w1], sw) => { const p = [[-w0, lo0, z0], [w0, lo0, z0], [w0 * 0.8, hi0, z0], [-w0 * 0.8, hi0, z0], [-w1, lo1, z1], [w1, lo1, z1], [w1 * 0.8, hi1, z1], [-w1 * 0.8, hi1, z1]];
      m.quad(p[1], p[0], p[3], p[2], sw); m.quad(p[4], p[5], p[6], p[7], sw); m.quad(p[1], p[2], p[6], p[5], sw); m.quad(p[0], p[4], p[7], p[3], sw); m.quad(p[3], p[7], p[6], p[2], sw); m.quad(p[0], p[1], p[5], p[4], sw); };
    /** The chain runs round the ring and the sprocket, on the right; the cranks belong to the ring. */
    const chain = (ring, sprocket) => {
      [1, -1].forEach(y => body.tube([-0.05, b.crank[1] + y * ring, b.crank[2]], [-0.05, rear[1] + y * sprocket, rear[2]], 0.006, 0.006, 4, 'dark'));
      body.tube([-0.056, rear[1], rear[2]], [-0.044, rear[1], rear[2]], sprocket, sprocket, 8, 'metal');
      cranks.tube([-0.057, 0, 0], [-0.045, 0, 0], ring, ring, 12, 'dark'); cranks.tube([-0.0585, 0, 0], [-0.0435, 0, 0], ring * 0.6, ring * 0.6, 8, 'metal');
      cranks.tube([-0.094, 0, 0], [0.084, 0, 0], 0.016, 0.016, 6, 'metal');
      cranks.tube([0.078, 0, 0], [b.pedal - 0.058, -0.17, 0], 0.014, 0.01, 5, 'metal'); cranks.tube([-0.088, 0, 0], [0.058 - b.pedal, 0.17, 0], 0.014, 0.01, 5, 'metal');
    };
    b.build({ body, front, b, nose, rear, arc, plate, wedge, chain });
    pedal.box([-0.044, -0.011, -0.036], [0.044, 0.011, 0.036], 'black'); pedal.box([-0.032, -0.007, -0.039], [0.032, 0.007, 0.039], 'amber', ['+x', '-x', '+y', '-y']); pedal.tube([-0.06, 0, 0], [0.06, 0, 0], 0.007, 0.007, 4, 'metal', false);
    stand.tube([0, 0, 0], [0.13 - b.stand[0] / 2, 0.012 - b.stand[1], -0.05], 0.011, 0.009, 4, 'metal'); stand.tube([0.125 - b.stand[0] / 2, 0.014 - b.stand[1], -0.075], [0.125 - b.stand[0] / 2, 0.014 - b.stand[1], -0.02], 0.012, 0.012, 4, 'black');
    // One wheel about the origin, axle along x.
    const wheel = mesh(), n = 18, r = b.radius, w = b.deep ? 0.014 : 0.02, inner = b.deep ? 0.8 : 0.89, at = (rr, j, x) => { const t = j / n * 2 * Math.PI; return [x, Math.cos(t) * rr, Math.sin(t) * rr]; };
    for (let j = 0; j < n; j++) {
      wheel.quad(at(r, j, -w * 0.5), at(r, j + 1, -w * 0.5), at(r, j + 1, w * 0.5), at(r, j, w * 0.5), 'rubber');
      both(x => {
        const put = (p, q, s, t, sw) => x > 0 ? wheel.quad(p, q, s, t, sw) : wheel.quad(t, s, q, p, sw);
        put(at(r, j, x * w * 0.5), at(r, j + 1, x * w * 0.5), at(r * 0.935, j + 1, x * w), at(r * 0.935, j, x * w), 'rubber');
        put(at(r * 0.935, j, x * w), at(r * 0.935, j + 1, x * w), at(r * inner, j + 1, x * w * 0.6), at(r * inner, j, x * w * 0.6), 'rim');
      });
      wheel.quad(at(r * inner, j, w * 0.6), at(r * inner, j + 1, w * 0.6), at(r * inner, j + 1, -w * 0.6), at(r * inner, j, -w * 0.6), 'rim');
    }
    const spokes = b.deep ? 8 : 12;
    for (let a = 0; a < spokes; a++) { const t = (a + 0.5) / spokes * 2 * Math.PI, x = a % 2 ? 0.022 : -0.022; wheel.tube([x, Math.cos(t) * 0.02, Math.sin(t) * 0.02], [0, Math.cos(t) * r * (inner + 0.01), Math.sin(t) * r * (inner + 0.01)], 0.0045, 0.0045, 3, b.deep ? 'dark' : 'metal', false); }
    wheel.tube([-0.045, 0, 0], [0.045, 0, 0], 0.018, 0.018, 6, 'metal'); wheel.box([-0.008, r * 0.5, -0.014], [0.008, r * 0.62, 0.014], 'amber');
    const place = (m, p) => m.triangles.map(t => t.map(v => [v[0] + p[0], v[1] + p[1], v[2] + p[2], ...v.slice(3)]));
    // For the picture: the cranks a quarter turned, as they stand.
    const side = (x, z) => [b.crank[0] + x * b.pedal, b.crank[1], b.crank[2] + z * 0.17], quarter = { triangles: cranks.triangles.map(t => t.map(v => [v[0], -v[2], v[1], v[3], -v[5], v[4], ...v.slice(6)])) };
    const triangles = [...body.triangles, ...front.triangles, ...place(wheel, nose), ...place(wheel, rear), ...place(quarter, b.crank), ...place(pedal, side(1, -1)), ...place(pedal, side(-1, 1)), ...place(stand, b.stand)];
    return { skin, triangles, out: { schema: 'opencity-bevy.bike.v1', id: b.id, source: { made: 'crates/oc-vehicles/tools/bicycles.mjs', licence: 'MIT' }, steer: { through: b.top, axis: unit(sub(b.top, b.low)).map(round) },
      axles: [nose, rear], body: body.triangles.flat(), front: front.triangles.flat(), wheels: [wheel, wheel].map(m => m.triangles.flat()), cranks: [cranks, pedal, pedal, stand].map(m => m.triangles.flat()) } };
  });
}
