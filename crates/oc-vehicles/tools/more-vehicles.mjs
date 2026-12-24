// Ten more vehicles for make-vehicles.mjs: eight cars and two two-wheelers. Shapes, names and colours are our own.
// Same frame as there: metres, +z ahead, +x left, y from the road.

/** A round lamp or badge on one of the views. */
const disc = (d, view, x, y, r, colour) => d.fill(view, Array.from({ length: 10 }, (_, i) => [x + Math.cos(i / 5 * Math.PI) * r, y + Math.sin(i / 5 * Math.PI) * r]), colour);
const discs = (d, view, x, y, r, colour) => { disc(d, view, x, y, r, colour); disc(d, view, -x, y, r, colour); };
const both = f => [-1, 1].forEach(f);

export function moreCars({ loft, wells, window, ends, shade, C }) {
  const seam = shade(C.paint, 0.55), mirrors = (mesh, x, y, z) => both(s => mesh.box([s > 0 ? x : -x - 0.13, y, z], [s > 0 ? x + 0.13 : -x, y + 0.13, z + 0.1], 'trim'));
  /** Upright seams of doors and lids on the side view. */
  const seams = (d, list, y0, y1) => { for (const z of list) d.rect('side', z - 0.018, y0, z + 0.018, y1, seam); };
  const handles = (d, list, y) => { for (const z of list) d.rect('side', z, y, z + 0.17, y + 0.04, 'trim'); };
  const sill = (d, g, y) => d.rect('side', -9, g.yl - 1, 9, y, 'trim');
  const section = (mid, low0) => (z, belt, top, width, roof, low = low0) => ({ z, low, mid, belt, top, width, roof });
  /** An open tub between two cross sections: the outer side, its rim, the inner side and the floor. */
  const tub = (mesh, a, b, floor, thick, inside) => {
    const ring = s => [[s.width * 0.9, s.low], [s.width, s.mid], [s.width * 0.985, s.belt], [s.width - thick, s.belt + 0.01], [s.width - thick, floor], [0, floor]];
    const [r, s] = [ring(a), ring(b)], p = (q, k, side, z) => [q[k][0] * side, q[k][1], z];
    for (let k = 0; k < 5; k++) {
      const swatch = k < 2 ? null : k === 2 ? 'trim' : inside;
      mesh.quad(p(r, k, 1, a.z), p(r, k + 1, 1, a.z), p(s, k + 1, 1, b.z), p(s, k, 1, b.z), swatch);
      mesh.quad(p(r, k, -1, a.z), p(s, k, -1, b.z), p(s, k + 1, -1, b.z), p(r, k + 1, -1, a.z), swatch);
    }
    mesh.quad(p(r, 0, 1, a.z), p(s, 0, 1, b.z), p(s, 0, -1, b.z), p(r, 0, -1, a.z), 'trim');
  };
  /** A flat arch over a wheel that stands out from the body. */
  const flare = (mesh, x, z, r, wide = 0.09) => both(s => {
    const arc = [[-1.32, 0.25], [-0.98, 0.98], [-0.4, 1.32], [0.4, 1.32], [0.98, 0.98], [1.32, 0.25]].map(([a, b]) => [z + a * r, r + b * r]);
    const at = (i, out, up) => [s * (out ? x + wide : x - 0.03), arc[i][1] + up, arc[i][0]];
    for (let i = 0; i + 1 < arc.length; i++) {
      const [a, b, c, e] = [at(i, 0, 0.05), at(i + 1, 0, 0.05), at(i + 1, 1, 0.03), at(i, 1, 0.03)], [f, g] = [at(i, 1, -0.04), at(i + 1, 1, -0.04)];
      if (s > 0) { mesh.quad(a, b, c, e, 'trim'); mesh.quad(e, c, g, f, 'trim'); } else { mesh.quad(e, c, b, a, 'trim'); mesh.quad(f, g, c, e, 'trim'); }
    }
  });

  const bobbin = {
    id: 'bobbin_city', name: 'Bobbin', size: [1.6, 1.56, 3.0], z: [-1.46, 1.54], belly: 0.17, wheelRadius: 0.27, track: 1.36, axles: [0.99, -0.98], base: 'paint', seats: [[0.32, 0.42, -0.12], [-0.32, 0.42, -0.12]],
    tuning: { massKg: 780, wheelbaseM: 1.97, trackM: 1.36, centerM: [0, 0.54, 0.09], grip: 0.93, corneringStiffnessN: 21500, brakeN: 2900, handbrakeN: 2800, handbrakeGrip: 0.6, maxSteerRad: 0.66,
      drag: 0.38, rollingN: 16, rearDrive: 0, finalDrive: 4.3, reverseRatio: 3.5, efficiency: 0.9, reverseLimitMps: 7, ratios: [3.6, 2.05, 1.38, 1.04, 0.84],
      torqueCurve: [[900, 58], [2000, 84], [3400, 94], [5000, 86], [6200, 68], [6900, 0]], launchRpm: 2000, shiftUpRpm: 6100, shiftDownRpm: 2500 },
    build(mesh) {
      const s = section(0.4, 0.2);
      loft(mesh, this, [s(-1.44, 0.84, 0.98, 0.7, 0.56, 0.28), s(-1.3, 0.9, 1.4, 0.76, 0.54), s(-0.96, 0.92, 1.52, 0.79, 0.55), s(-0.1, 0.91, 1.54, 0.8, 0.56), s(0.24, 0.9, 1.48, 0.8, 0.55), s(0.88, 0.87, 0.95, 0.785, 0.6),
        s(1.32, 0.74, 0.82, 0.75, 0.56), s(1.52, 0.54, 0.6, 0.68, 0.52, 0.28)]);
      wells(mesh, this, 0.62); mirrors(mesh, 0.77, 0.92, 0.5);
      // Round lamps on stalks, bumper bars front and back.
      both(x => mesh.tube([x * 0.5, 0.66, 1.34], [x * 0.5, 0.65, 1.55], 0.12, 0.12, 8, 'head'));
      mesh.box([-0.62, 0.3, 1.46], [0.62, 0.38, 1.56], 'metal'); mesh.box([-0.62, 0.32, -1.5], [0.62, 0.4, -1.42], 'metal');
    },
    skin(d, g) {
      sill(d, g, 0.27);
      window(d, [[0.72, 0.95], [0.22, 1.4], [-0.32, 1.44], [-0.32, 0.95]]); window(d, [[-0.4, 0.95], [-0.4, 1.44], [-0.92, 1.42], [-1.18, 1.3], [-1.24, 0.95]]);
      seams(d, [0.7, -0.36], 0.3, 0.93); handles(d, [-0.3], 0.8);
      d.fill('top', [[0.86, -0.6], [0.26, -0.52], [0.26, 0.52], [0.86, 0.6]], 'glass'); d.rect('top', -0.8, -0.36, 0.12, 0.36, 'black');
      d.fill('front', [[-0.64, 0.95], [-0.54, 1.45], [0.54, 1.45], [0.64, 0.95]], 'glass'); d.fill('back', [[-0.56, 0.98], [-0.5, 1.4], [0.5, 1.4], [0.56, 0.98]], 'glass');
      ends(d, g, { headY: 0.62, tailY: 0.72, x0: 0.42, x1: 0.58, bumper: 0.14 });
      d.rect('front', -0.3, 0.44, 0.3, 0.56, 'trim');
    },
  };

  const brannock = {
    id: 'brannock_muscle', name: 'Brannock 400', size: [1.96, 1.38, 4.84], z: [-2.38, 2.46], belly: 0.18, wheelRadius: 0.35, track: 1.62, axles: [1.5, -1.36], base: 'paint', seats: [[0.38, 0.3, -0.42], [-0.38, 0.3, -0.42], [0.34, 0.34, -1.08], [-0.34, 0.34, -1.08]],
    tuning: { massKg: 1690, wheelbaseM: 2.86, trackM: 1.62, centerM: [0, 0.55, 0.14], grip: 0.92, corneringStiffnessN: 34000, brakeN: 5600, handbrakeN: 6600, handbrakeGrip: 0.42, maxSteerRad: 0.54,
      drag: 0.46, rollingN: 27, rearDrive: 1, finalDrive: 3.3, reverseRatio: 2.9, efficiency: 0.88, reverseLimitMps: 11, ratios: [2.9, 1.95, 1.36, 1.0],
      torqueCurve: [[700, 380], [1600, 520], [2900, 580], [4200, 530], [5400, 410], [6000, 0]], launchRpm: 2100, shiftUpRpm: 5300, shiftDownRpm: 2200 },
    build(mesh) {
      const s = section(0.5, 0.22);
      loft(mesh, this, [s(-2.34, 0.84, 0.92, 0.88, 0.76, 0.34), s(-2.2, 0.96, 1.01, 0.93, 0.8), s(-1.86, 0.98, 1.05, 0.96, 0.76), s(-0.8, 0.97, 1.33, 0.96, 0.6), s(-0.34, 0.95, 1.36, 0.95, 0.61), s(0.06, 0.94, 1.32, 0.945, 0.6),
        s(0.62, 0.93, 1.0, 0.94, 0.76), s(1.9, 0.9, 0.96, 0.94, 0.8), s(2.36, 0.86, 0.9, 0.92, 0.8), s(2.44, 0.7, 0.76, 0.88, 0.8, 0.34)]);
      wells(mesh, this, 0.76); mirrors(mesh, 0.93, 0.96, 0.4);
      // The scoop on the bonnet, a lip on the tail, two pipes and a front blade.
      mesh.quad([-0.26, 1.13, 1.5], [0.26, 1.13, 1.5], [0.3, 0.99, 0.86], [-0.3, 0.99, 0.86], 'paint'); mesh.quad([-0.26, 0.95, 1.52], [0.26, 0.95, 1.52], [0.26, 1.13, 1.5], [-0.26, 1.13, 1.5], 'black');
      both(x => { const a = [x * 0.26, 1.13, 1.5], b = [x * 0.3, 0.99, 0.86], c = [x * 0.26, 0.95, 1.52]; if (x > 0) mesh.face([a, c, b], 'paint'); else mesh.face([a, b, c], 'paint'); });
      mesh.box([-0.86, 1.02, -2.32], [0.86, 1.1, -2.12], 'paint');
      both(x => mesh.tube([x * 0.52, 0.27, -2.2], [x * 0.52, 0.27, -2.44], 0.05, 0.055, 6, 'metal'));
      mesh.box([-0.8, 0.2, 2.3], [0.8, 0.26, 2.52], 'trim');
    },
    skin(d, g) {
      sill(d, g, 0.3);
      window(d, [[0.44, 0.98], [0.02, 1.27], [-0.42, 1.31], [-0.42, 0.98]]); window(d, [[-0.5, 0.98], [-0.5, 1.31], [-0.84, 1.28], [-1.22, 0.99]]);
      seams(d, [0.5, -0.6], 0.32, 0.95); handles(d, [-0.52], 0.84);
      // A crease that kicks up over the rear wheel, and two dark stripes from nose to tail.
      d.fill('side', [[2.3, 0.72], [-0.8, 0.68], [-1.2, 0.8], [-2.3, 0.82], [-2.3, 0.86], [-1.2, 0.84], [-0.8, 0.72], [2.3, 0.76]], seam);
      for (const x of [-1, 1]) d.rect('top', -9, Math.min(x * 0.1, x * 0.32), 9, Math.max(x * 0.1, x * 0.32), 'stripe');
      d.fill('top', [[0.6, -0.72], [0.08, -0.58], [0.08, 0.58], [0.6, 0.72]], 'glass'); d.fill('top', [[-1.8, -0.7], [-0.84, -0.57], [-0.84, 0.57], [-1.8, 0.7]], 'glass');
      d.fill('front', [[-0.72, 1.0], [-0.58, 1.3], [0.58, 1.3], [0.72, 1.0]], 'glass'); d.fill('back', [[-0.7, 1.06], [-0.58, 1.3], [0.58, 1.3], [0.7, 1.06]], 'glass');
      ends(d, g, { headY: 0.64, tailY: 0.78, x0: 0.5, x1: 0.8, bumper: 0.24 });
      // The nose is one dark mouth with four round lamps in it.
      d.rect('front', -0.86, 0.54, 0.86, 0.755, 'black'); discs(d, 'front', 0.73, 0.65, 0.09, 'head'); discs(d, 'front', 0.5, 0.65, 0.09, 'head');
      d.rect('back', -0.84, 0.7, 0.84, 0.9, 'black'); d.pair('back', 0.34, 0.75, 0.8, 0.85, 'tail'); d.rect('back', -0.26, 0.6, 0.26, 0.7, 'paint'); d.rect('back', -0.24, 0.46, 0.24, 0.6, 'plate');
    },
  };

  const sirel = {
    id: 'sirel_sport', name: 'Sirel S2', size: [1.96, 1.18, 4.3], z: [-2.14, 2.16], belly: 0.14, wheelRadius: 0.325, track: 1.64, axles: [1.32, -1.24], base: 'paint', seats: [[0.36, 0.2, 0.0], [-0.36, 0.2, 0.0]],
    tuning: { massKg: 1180, wheelbaseM: 2.56, trackM: 1.64, centerM: [0, 0.4, -0.2], grip: 1.24, corneringStiffnessN: 47000, brakeN: 7300, handbrakeN: 5200, handbrakeGrip: 0.46, maxSteerRad: 0.48,
      drag: 0.31, rollingN: 20, rearDrive: 1, finalDrive: 4.1, reverseRatio: 3.1, efficiency: 0.9, reverseLimitMps: 10, ratios: [3.1, 2.1, 1.56, 1.22, 0.99, 0.82],
      torqueCurve: [[950, 150], [2200, 235], [4200, 300], [6200, 312], [7800, 276], [8600, 0]], launchRpm: 3200, shiftUpRpm: 8000, shiftDownRpm: 4100 },
    build(mesh) {
      const s = section(0.42, 0.17);
      loft(mesh, this, [s(-2.1, 0.74, 0.8, 0.88, 0.74, 0.3), s(-1.84, 0.84, 0.9, 0.95, 0.76), s(-1.1, 0.86, 1.0, 0.965, 0.6), s(-0.5, 0.82, 1.12, 0.95, 0.52), s(0.02, 0.79, 1.12, 0.93, 0.52), s(0.3, 0.77, 1.06, 0.925, 0.53),
        s(1.06, 0.74, 0.8, 0.93, 0.66), s(1.7, 0.62, 0.66, 0.92, 0.66), s(2.12, 0.42, 0.46, 0.82, 0.62, 0.22)]);
      wells(mesh, this, 0.62); mirrors(mesh, 0.9, 0.84, 0.52);
      // A wing on two posts, the lid's slats, one wide pipe and a splitter.
      mesh.box([-0.88, 1.06, -2.12], [0.88, 1.1, -1.82], 'black'); both(x => { mesh.box([x * 0.55 - 0.03, 0.82, -2.02], [x * 0.55 + 0.03, 1.06, -1.92], 'black'); mesh.box([x * 0.88 - 0.02, 0.98, -2.12], [x * 0.88 + 0.02, 1.16, -1.8], 'black'); });
      for (let i = 0; i < 4; i++) mesh.box([-0.4, 0.985 - i * 0.025, -1.2 - i * 0.15], [0.4, 1.03 - i * 0.025, -1.12 - i * 0.15], 'black');
      mesh.tube([0, 0.36, -2.0], [0, 0.36, -2.18], 0.1, 0.11, 7, 'metal'); mesh.box([-0.86, 0.16, 1.9], [0.86, 0.2, 2.2], 'trim');
    },
    skin(d, g) {
      sill(d, g, 0.24);
      window(d, [[0.72, 0.84], [0.3, 1.02], [-0.02, 1.08], [-0.44, 1.07], [-0.6, 0.86]]); d.fill('side', [[-0.62, 0.44], [-0.62, 0.72], [-0.98, 0.76], [-0.84, 0.44]], 'black');
      seams(d, [0.66, -0.56], 0.28, 0.8); handles(d, [-0.46], 0.7);
      d.fill('top', [[1.02, -0.62], [0.32, -0.5], [0.32, 0.5], [1.02, 0.62]], 'glass'); d.rect('top', -1.72, -0.46, -0.66, 0.46, 'trim'); d.fill('top', [[2.0, -0.56], [1.62, -0.6], [1.62, -0.34], [1.9, -0.34]], 'head'); d.fill('top', [[2.0, 0.56], [1.62, 0.6], [1.62, 0.34], [1.9, 0.34]], 'head');
      d.fill('front', [[-0.6, 0.8], [-0.5, 1.06], [0.5, 1.06], [0.6, 0.8]], 'glass'); d.fill('side', [[1.78, 0.45], [2.02, 0.39], [2.02, 0.44], [1.78, 0.53]], 'head'); d.rect('side', -9, 0.66, -1.98, 0.74, 'tail');
      ends(d, g, { headY: 0.38, tailY: 0.66, x0: 0.5, x1: 0.8, bumper: 0.12, up: 0.035, down: 0.05 });
      d.rect('front', -0.5, 0.24, 0.5, 0.38, 'black'); d.rect('back', -0.84, 0.56, 0.84, 0.76, 'black'); d.pair('back', 0.36, 0.63, 0.82, 0.71, 'tail'); d.rect('back', -0.24, 0.48, 0.24, 0.6, 'plate');
    },
  };

  const merrow = {
    id: 'merrow_sedan', name: 'Merrow Grand', size: [2.06, 1.54, 5.6], z: [-2.86, 2.74], belly: 0.2, wheelRadius: 0.355, track: 1.66, axles: [1.66, -1.62], base: 'paint', seats: [[0.42, 0.44, -0.08], [-0.42, 0.44, -0.08], [0.44, 0.46, -0.98], [-0.44, 0.46, -0.98]],
    tuning: { massKg: 2080, wheelbaseM: 3.28, trackM: 1.66, centerM: [0, 0.6, 0.12], grip: 0.86, corneringStiffnessN: 33000, brakeN: 6300, handbrakeN: 6000, handbrakeGrip: 0.55, maxSteerRad: 0.55,
      drag: 0.56, rollingN: 33, rearDrive: 1, finalDrive: 3.1, reverseRatio: 2.6, efficiency: 0.84, reverseLimitMps: 8, ratios: [2.9, 1.7, 1.0, 0.78],
      torqueCurve: [[600, 390], [1400, 540], [2400, 560], [3600, 470], [4600, 340], [5000, 0]], launchRpm: 1500, shiftUpRpm: 4400, shiftDownRpm: 1500 },
    build(mesh) {
      const s = section(0.52, 0.26);
      loft(mesh, this, [s(-2.82, 0.88, 0.94, 0.94, 0.84, 0.38), s(-2.68, 0.98, 1.03, 0.98, 0.88), s(-1.72, 1.0, 1.06, 0.99, 0.82), s(-1.36, 1.0, 1.46, 0.99, 0.64), s(-0.4, 0.99, 1.52, 0.99, 0.66), s(0.28, 0.98, 1.48, 0.985, 0.65),
        s(0.86, 0.97, 1.03, 0.98, 0.8), s(2.5, 0.92, 0.98, 0.97, 0.86), s(2.68, 0.86, 0.92, 0.95, 0.86, 0.36)]);
      wells(mesh, this, 0.78); mirrors(mesh, 0.98, 0.98, 0.62);
      // Upright grille, bright bumpers, fins over the tail lamps.
      mesh.box([-0.42, 0.5, 2.62], [0.42, 1.0, 2.74], 'metal'); for (const x of [-0.28, -0.14, 0, 0.14, 0.28]) mesh.box([x - 0.03, 0.54, 2.7], [x + 0.03, 0.95, 2.755], 'trim');
      mesh.box([-0.98, 0.34, 2.6], [0.98, 0.46, 2.74], 'metal'); mesh.box([-0.98, 0.36, -2.88], [0.98, 0.48, -2.74], 'metal');
      both(x => { const [a, b, c] = [[x * 0.93, 1.0, -1.9], [x * 0.95, 1.14, -2.72], [x * 0.95, 0.96, -2.72]], [e, f] = [[x * 0.86, 1.02, -1.9], [x * 0.89, 1.14, -2.72]];
        if (x > 0) { mesh.face([a, c, b], 'paint'); mesh.quad(a, b, f, e, 'paint'); mesh.face([e, f, [x * 0.86, 0.98, -2.72]], 'paint'); } else { mesh.face([a, b, c], 'paint'); mesh.quad(e, f, b, a, 'paint'); mesh.face([f, e, [x * 0.86, 0.98, -2.72]], 'paint'); }
        mesh.box([x * 0.9 - 0.05, 0.82, -2.84], [x * 0.9 + 0.05, 1.12, -2.72], 'tail'); });
    },
    skin(d, g) {
      sill(d, g, 0.3);
      // The roof is covered in dark cloth.
      d.rect('side', -1.6, 1.03, 0.9, 2, 'black'); d.rect('top', -1.66, -9, 0.34, 9, 'black'); d.rect('back', -9, 1.08, 9, 2, 'black');
      window(d, [[0.72, 1.03], [0.26, 1.42], [-0.3, 1.46], [-0.3, 1.03]]); window(d, [[-0.4, 1.03], [-0.4, 1.46], [-1.06, 1.42], [-1.16, 1.03]]);
      seams(d, [0.76, -0.35, -1.3], 0.34, 0.98); handles(d, [-0.27, -1.2], 0.86); d.rect('side', -9, 0.66, 9, 0.71, 'metal');
      d.fill('top', [[0.84, -0.78], [0.32, -0.62], [0.32, 0.62], [0.84, 0.78]], 'glass'); d.fill('top', [[-1.7, -0.74], [-1.38, -0.6], [-1.38, 0.6], [-1.7, 0.74]], 'glass');
      d.fill('front', [[-0.76, 1.03], [-0.62, 1.44], [0.62, 1.44], [0.76, 1.03]], 'glass'); d.fill('back', [[-0.7, 1.1], [-0.58, 1.4], [0.58, 1.4], [0.7, 1.1]], 'glass');
      ends(d, g, { headY: 0.72, tailY: 0.72, x0: 0.56, x1: 0.9, bumper: 0.24 }); d.pair('front', 0.71, 0.62, 0.75, 0.82, 'trim');
    },
  };

  const marlow = {
    id: 'marlow_cabrio', name: 'Marlow Tideway', size: [1.84, 1.3, 4.28], z: [-2.14, 2.14], belly: 0.17, wheelRadius: 0.32, track: 1.52, axles: [1.32, -1.28], base: 'paint', extra: [158, 104, 62, 255], seats: [[0.36, 0.5, -0.34], [-0.36, 0.5, -0.34]],
    tuning: { massKg: 1220, wheelbaseM: 2.6, trackM: 1.52, centerM: [0, 0.48, 0.02], grip: 1.03, corneringStiffnessN: 31500, brakeN: 5000, handbrakeN: 5000, handbrakeGrip: 0.52, maxSteerRad: 0.54,
      drag: 0.42, rollingN: 21, rearDrive: 1, finalDrive: 3.9, reverseRatio: 3.3, efficiency: 0.9, reverseLimitMps: 9, ratios: [3.5, 2.05, 1.42, 1.08, 0.86],
      torqueCurve: [[850, 120], [1900, 178], [3400, 205], [5200, 192], [6400, 160], [7000, 0]], launchRpm: 2200, shiftUpRpm: 6300, shiftDownRpm: 2700 },
    build(mesh) {
      const s = section(0.46, 0.2), rear = s(-0.94, 0.87, 0.92, 0.9, 0.74), dash = s(0.44, 0.86, 0.93, 0.9, 0.72);
      loft(mesh, this, [s(-2.1, 0.74, 0.8, 0.82, 0.7, 0.32), s(-1.86, 0.84, 0.9, 0.87, 0.74), rear]); tub(mesh, rear, dash, 0.3, 0.1, 'trim');
      loft(mesh, this, [dash, s(0.72, 0.85, 0.92, 0.9, 0.72), s(1.7, 0.76, 0.82, 0.87, 0.7), s(2.1, 0.58, 0.64, 0.78, 0.64, 0.3)]);
      wells(mesh, this, 0.68); mirrors(mesh, 0.88, 0.88, 0.5);
      // Inside: dash and rear panel, two seats, the wheel. Behind them lies the folded hood.
      mesh.box([-0.8, 0.5, 0.34], [0.8, 0.93, 0.46], 'black', ['-y']); mesh.box([-0.8, 0.3, -0.96], [0.8, 0.9, -0.9], 'extra', ['-y', '-z']);
      both(x => { mesh.box([x * 0.36 - 0.23, 0.3, -0.6], [x * 0.36 + 0.23, 0.44, -0.08], 'extra', ['-y']); mesh.quad([x * 0.36 - 0.22, 0.42, -0.56], [x * 0.36 + 0.22, 0.42, -0.56], [x * 0.36 + 0.2, 0.98, -0.74], [x * 0.36 - 0.2, 0.98, -0.74], 'extra');
        mesh.box([x * 0.36 - 0.2, 0.42, -0.86], [x * 0.36 + 0.2, 1.0, -0.74], 'extra', ['-y']); });
      mesh.box([-0.66, 0.92, -1.3], [0.66, 1.04, -0.98], 'black', ['-y']); mesh.tube([0.36, 0.78, 0.14], [0.36, 0.76, 0.17], 0.17, 0.17, 8, 'trim');
      // The windscreen, seen from both sides, in a bright frame.
      const [a, b, c, e] = [[-0.68, 0.92, 0.66], [0.68, 0.92, 0.66], [0.58, 1.27, 0.32], [-0.58, 1.27, 0.32]];
      mesh.quad(a, b, c, e, 'glass'); mesh.quad(e, c, b, a, 'glass'); mesh.tube(e, c, 0.025, 0.025, 4, 'metal'); mesh.tube(a, e, 0.025, 0.025, 4, 'metal', false); mesh.tube(b, c, 0.025, 0.025, 4, 'metal', false);
      both(x => mesh.tube([x * 0.58, 0.61, 1.92], [x * 0.58, 0.58, 2.13], 0.13, 0.12, 8, 'head')); mesh.box([-0.74, 0.32, 2.02], [0.74, 0.4, 2.14], 'metal'); mesh.box([-0.76, 0.34, -2.14], [0.76, 0.42, -2.04], 'metal');
    },
    skin(d, g) {
      sill(d, g, 0.27); seams(d, [0.4, -0.72], 0.3, 0.84); handles(d, [-0.64], 0.74); d.rect('side', -9, 0.56, 9, 0.59, 'metal');
      d.rect('top', 0.9, -0.02, 2.0, 0.02, seam); d.rect('top', -1.94, -0.5, -1.36, 0.5, seam); d.rect('top', -1.9, -0.46, -1.4, 0.46, 'paint');
      ends(d, g, { headY: 0.56, tailY: 0.66, x0: 0.48, x1: 0.68, bumper: 0.16 });
      d.fill('front', [[-0.42, 0.42], [-0.34, 0.62], [0.34, 0.62], [0.42, 0.42]], 'black');
    },
  };

  const tarn = {
    id: 'tarn_offroad', name: 'Tarn Fellrunner', size: [2.02, 2.1, 4.3], z: [-2.24, 2.06], belly: 0.44, wheelRadius: 0.44, track: 1.64, axles: [1.3, -1.3], base: 'paint', seats: [[0.4, 0.86, -0.06], [-0.4, 0.86, -0.06], [0.42, 0.88, -0.92], [-0.42, 0.88, -0.92]],
    tuning: { massKg: 1920, wheelbaseM: 2.6, trackM: 1.64, centerM: [0, 0.88, 0.0], grip: 0.9, corneringStiffnessN: 27000, brakeN: 6200, handbrakeN: 7200, handbrakeGrip: 0.58, maxSteerRad: 0.6,
      drag: 0.92, rollingN: 46, rearDrive: 0.5, finalDrive: 4.6, reverseRatio: 4.0, efficiency: 0.83, reverseLimitMps: 7, ratios: [4.4, 2.5, 1.6, 1.15, 0.86],
      torqueCurve: [[650, 250], [1300, 390], [2200, 430], [3400, 390], [4400, 290], [4900, 0]], launchRpm: 1500, shiftUpRpm: 4300, shiftDownRpm: 1700 },
    build(mesh) {
      const s = section(0.62, 0.5);
      loft(mesh, this, [s(-1.98, 1.2, 1.86, 0.88, 0.78), s(-1.0, 1.2, 1.9, 0.89, 0.79), s(0.42, 1.2, 1.88, 0.89, 0.78), s(0.72, 1.19, 1.26, 0.88, 0.76), s(1.9, 1.14, 1.2, 0.87, 0.78), s(1.98, 1.08, 1.12, 0.86, 0.78, 0.56)]);
      wells(mesh, this, 0.98); mirrors(mesh, 0.88, 1.24, 0.56);
      for (const z of this.axles) flare(mesh, 0.88, z, this.wheelRadius);
      // Steel bumpers with a winch, side steps, the spare wheel, a rack with lamps, and an air pipe up the right pillar.
      mesh.box([-0.92, 0.56, 1.94], [0.92, 0.74, 2.06], 'black'); mesh.box([-0.24, 0.74, 1.96], [0.24, 0.86, 2.06], 'metal'); mesh.box([-0.88, 0.56, -2.1], [0.88, 0.7, -1.96], 'black');
      both(x => mesh.box([x > 0 ? 0.78 : -0.98, 0.42, -0.66], [x > 0 ? 0.98 : -0.78, 0.48, 0.66], 'black'));
      mesh.tube([-0.12, 1.14, -1.98], [-0.12, 1.14, -2.22], 0.4, 0.4, 12, 'black'); mesh.tube([-0.12, 1.14, -2.2], [-0.12, 1.14, -2.24], 0.2, 0.2, 8, 'metal');
      both(x => mesh.box([x * 0.72 - 0.025, 1.9, -1.8], [x * 0.72 + 0.025, 2.02, 0.3], 'black')); for (const z of [-1.8, -1.1, -0.4, 0.27]) mesh.box([-0.72, 1.97, z], [0.72, 2.02, z + 0.05], 'black');
      for (const x of [-0.5, -0.17, 0.17, 0.5]) mesh.box([x - 0.1, 1.98, 0.3], [x + 0.1, 2.1, 0.4], 'head'); mesh.box([-0.98, 1.1, 0.62], [-0.9, 1.94, 0.7], 'black'); mesh.box([-0.99, 1.88, 0.58], [-0.87, 2.0, 0.78], 'black');
      mesh.box([0.12, 2.02, -1.5], [0.6, 2.1, -0.7], 'extra', ['-y']);
    },
    extra: [96, 104, 66, 255],
    skin(d, g) {
      sill(d, g, 0.56); d.rect('side', -9, 0.56, 9, 0.68, 'black');
      window(d, [[0.44, 1.26], [0.36, 1.78], [-0.3, 1.8], [-0.3, 1.26]]); window(d, [[-0.42, 1.26], [-0.42, 1.8], [-1.1, 1.8], [-1.1, 1.26]]); window(d, [[-1.24, 1.26], [-1.24, 1.78], [-1.84, 1.76], [-1.84, 1.26]]);
      seams(d, [0.5, -0.36, -1.17], 0.7, 1.2); handles(d, [-0.28, -1.09], 1.08);
      d.rect('top', 0.4, -0.72, 0.74, 0.72, 'glass'); d.rect('top', 0.96, -0.5, 1.84, -0.46, seam); d.rect('top', 0.96, 0.46, 1.84, 0.5, seam); d.rect('top', -9, -9, 0.3, 9, 'white');
      d.fill('front', [[-0.72, 1.28], [-0.7, 1.8], [0.7, 1.8], [0.72, 1.28]], 'glass'); d.rect('front', -0.02, 1.28, 0.02, 1.8, 'trim'); d.rect('back', -0.62, 1.3, 0.62, 1.76, 'glass');
      ends(d, g, { headY: 0.98, tailY: 0.94, x0: 0.6, x1: 0.8, bumper: 0.1 });
      d.rect('front', -0.8, 0.8, 0.8, 1.12, 'black'); for (const y of [0.86, 0.94, 1.02]) d.rect('front', -0.44, y, 0.44, y + 0.04, 'trim'); discs(d, 'front', 0.64, 0.97, 0.13, 'head'); d.rect('back', 0.36, 0.72, 0.74, 0.86, 'plate');
    },
  };

  const harrow = {
    id: 'harrow_pickup', name: 'Harrow Pickup', size: [1.98, 1.86, 5.3], z: [-2.68, 2.62], belly: 0.3, wheelRadius: 0.385, track: 1.68, axles: [1.72, -1.6], pane: { back: 1.07 }, base: 'paint', extra: [142, 100, 58, 255], seats: [[0.4, 0.68, 0.14], [-0.4, 0.68, 0.14]],
    tuning: { massKg: 1780, wheelbaseM: 3.32, trackM: 1.68, centerM: [0, 0.68, 0.26], grip: 0.86, corneringStiffnessN: 31000, brakeN: 5900, handbrakeN: 6800, handbrakeGrip: 0.5, maxSteerRad: 0.55,
      drag: 0.72, rollingN: 36, rearDrive: 1, finalDrive: 3.9, reverseRatio: 3.7, efficiency: 0.85, reverseLimitMps: 8, ratios: [3.8, 2.2, 1.48, 1.08, 0.82],
      torqueCurve: [[650, 250], [1400, 370], [2400, 400], [3800, 350], [4900, 260], [5400, 0]], launchRpm: 1600, shiftUpRpm: 4800, shiftDownRpm: 1900 },
    build(mesh) {
      const s = section(0.6, 0.36), back = s(-0.42, 1.08, 1.12, 0.94, 0.8);
      loft(mesh, this, [s(-0.4, 1.1, 1.78, 0.94, 0.72), s(-0.24, 1.1, 1.83, 0.945, 0.73), s(0.42, 1.09, 1.82, 0.945, 0.73), s(1.02, 1.07, 1.15, 0.94, 0.8), s(2.3, 1.0, 1.07, 0.93, 0.82), s(2.54, 0.9, 0.96, 0.9, 0.8, 0.44)]);
      // The bed: its sides rise above the floor, so the profile dips to the middle.
      loft(mesh, this, [{ ...back, z: -2.62, belt: 1.06, top: 0.7, roof: 0.8, low: 0.46 }, { ...back, belt: 1.06, top: 0.7, roof: 0.8 }]);
      mesh.quad([-0.8, 0.7, -2.58], [0.8, 0.7, -2.58], [0.86, 1.06, -2.58], [-0.86, 1.06, -2.58], 'trim'); mesh.box([-0.9, 1.04, -2.66], [0.9, 1.09, -2.57], 'trim'); both(x => mesh.box([x * 0.87 - 0.05, 1.05, -2.6], [x * 0.87 + 0.05, 1.1, -0.42], 'trim'));
      wells(mesh, this, 0.7); both(x => mesh.box([x * 0.7 - 0.16, 0.7, -2.06], [x * 0.7 + 0.16, 0.88, -1.14], 'trim', ['-y'])); mirrors(mesh, 0.94, 1.12, 0.72);
      // Bumpers, a tool chest and two crates.
      mesh.box([-0.95, 0.42, 2.46], [0.95, 0.58, 2.62], 'metal'); mesh.box([-0.9, 0.42, -2.68], [0.9, 0.54, -2.6], 'metal'); mesh.box([-0.72, 0.72, -0.82], [0.72, 1.16, -0.46], 'metal', ['-y']); mesh.box([-0.46, 0.7, -1.56], [0.06, 1.08, -1.06], 'extra', ['-y']); mesh.box([0.02, 0.7, -2.3], [0.44, 0.98, -1.86], 'extra', ['-y']);
    },
    skin(d, g) {
      sill(d, g, 0.42);
      window(d, [[0.86, 1.14], [0.4, 1.72], [-0.24, 1.75], [-0.24, 1.14]]); seams(d, [0.92, -0.32], 0.44, 1.08); d.rect('side', -0.43, 0.4, -0.39, 1.08, 'trim'); handles(d, [-0.2], 0.96); d.rect('side', -9, 0.74, 9, 0.82, 'white');
      d.fill('top', [[1.0, -0.76], [0.46, -0.7], [0.46, 0.7], [1.0, 0.76]], 'glass'); d.rect('top', -9, -9, -0.44, 9, shade(C.metal, 0.72)); for (let x = -0.7; x < 0.75; x += 0.28) d.rect('top', -9, x, -0.44, x + 0.1, 'grey');
      d.fill('front', [[-0.76, 1.16], [-0.68, 1.74], [0.68, 1.74], [0.76, 1.16]], 'glass'); d.rect('back', -0.6, 1.2, 0.6, 1.7, 'glass');
      ends(d, g, { headY: 0.82, tailY: 0.86, x0: 0.6, x1: 0.86, bumper: 0.18 });
      d.rect('front', -0.56, 0.68, 0.56, 0.94, 'black'); d.rect('front', -0.56, 0.79, 0.56, 0.83, 'metal'); d.rect('back', -0.26, 0.7, 0.26, 0.84, 'paint'); d.rect('back', -0.22, 0.6, 0.22, 0.72, 'plate'); d.pair('back', 0.59, 0.76, 0.75, 0.97, 'paint'); d.pair('back', 0.75, 0.7, 0.9, 1.0, 'tail');
    },
  };

  const carter = {
    id: 'carter_van', name: 'Carter Parcel Van', size: [2.12, 2.64, 5.6], z: [-3.12, 2.48], belly: 0.27, wheelRadius: 0.36, track: 1.7, axles: [1.62, -1.8], inner: { front: 'white' }, base: 'paint', extra: [176, 136, 90, 255], seats: [[0.46, 0.92, 0.72], [-0.46, 0.92, 0.72]],
    tuning: { massKg: 2450, wheelbaseM: 3.42, trackM: 1.7, centerM: [0, 0.92, 0.1], grip: 0.84, corneringStiffnessN: 47000, brakeN: 7000, handbrakeN: 7400, handbrakeGrip: 0.56, maxSteerRad: 0.64,
      drag: 1.35, rollingN: 48, rearDrive: 1, finalDrive: 4.2, reverseRatio: 4.3, efficiency: 0.86, reverseLimitMps: 7, ratios: [4.4, 2.6, 1.7, 1.24, 0.94],
      torqueCurve: [[700, 170], [1400, 320], [2300, 345], [3300, 300], [4000, 220], [4400, 0]], launchRpm: 1500, shiftUpRpm: 3900, shiftDownRpm: 1700 },
    build(mesh) {
      const s = section(0.6, 0.34), [x, y0, y1, z0, z1] = [1.06, 0.6, 2.56, -3.1, 0.3];
      loft(mesh, this, [s(0.26, 1.24, 2.12, 0.97, 0.84), s(1.0, 1.22, 2.1, 0.97, 0.82), s(1.72, 1.16, 1.26, 0.965, 0.84), s(2.3, 1.0, 1.07, 0.93, 0.8), s(2.46, 0.82, 0.9, 0.87, 0.76, 0.42)]);
      // The box: skin outside, grey lining inside, nothing at the back but the rolled-up shutter.
      mesh.box([-x, y0, z0], [x, y1, z1], null, ['-z']); const [a, b, c, e, f] = [x - 0.06, 0.66, y1 - 0.08, z0, z1 - 0.06];
      mesh.quad([a, b, f], [a, c, f], [a, c, e], [a, b, e], 'grey'); mesh.quad([-a, b, e], [-a, c, e], [-a, c, f], [-a, b, f], 'grey'); mesh.quad([-a, b, f], [-a, c, f], [a, c, f], [a, b, f], 'grey');
      mesh.quad([-a, c, e], [a, c, e], [a, c, f], [-a, c, f], 'white'); mesh.quad([-a, b, f], [a, b, f], [a, b, e], [-a, b, e], 'trim');
      both(s => mesh.box([s * (x - 0.03) - 0.04, y0, z0 - 0.02], [s * (x - 0.03) + 0.04, y1, z0 + 0.02], 'trim')); mesh.box([-x - 0.005, y1 - 0.3, z0 - 0.02], [x + 0.005, y1 + 0.02, z0 + 0.12], 'trim'); mesh.box([-x - 0.005, y0 - 0.08, z0 - 0.015], [x + 0.005, b, z0 + 0.04], 'metal');
      mesh.box([-0.8, 0.42, z0], [0.8, 0.6, -2.5], 'trim', ['+y']); mesh.box([-0.4, 0.32, -2.6], [0.4, 0.6, 0.4], 'trim', ['+y']); wells(mesh, this, 0.7); mirrors(mesh, 0.97, 1.3, 1.24);
      // Shelves on the right with parcels, more of them on the floor.
      for (const y of [1.2, 1.76]) mesh.box([-a, y, -2.9], [-a + 0.42, y + 0.04, 0.1], 'metal');
      const parcels = [[-0.98, 0.66, -2.8, 0.36, 0.4, 0.5], [-0.98, 0.66, -2.1, 0.4, 0.3, 0.6], [-0.98, 1.24, -2.86, 0.36, 0.28, 0.42], [-0.98, 1.24, -2.2, 0.3, 0.42, 0.5], [-0.98, 1.8, -2.7, 0.34, 0.3, 0.6], [-0.98, 1.24, -1.2, 0.34, 0.3, 0.7], [0.42, 0.66, -2.4, 0.5, 0.5, 0.6], [0.5, 1.16, -2.3, 0.38, 0.32, 0.42], [0.3, 0.66, -1.5, 0.66, 0.9, 0.7]];
      parcels.forEach(([px, py, pz, w, h, l], i) => { mesh.box([px, py, pz], [px + w, py + h, pz + l], i % 4 === 3 ? 'white' : 'extra', ['-y']); mesh.box([px + w * 0.42, py, pz - 0.004], [px + w * 0.58, py + h + 0.004, pz + l], i % 3 ? 'metal' : 'red', ['-y', '+x', '-x', '+z']); });
    },
    skin(d, g) {
      sill(d, g, 0.44); d.rect('side', -9, 0.6, 0.28, 0.72, 'trim');
      // White flanks with a parcel mark: an open box over two bars.
      d.rect('side', -2.96, 1.0, 0.16, 2.42, 'white'); d.rect('side', -2.96, 1.0, 0.16, 1.12, 'orange'); d.rect('side', -2.96, 1.16, 0.16, 1.2, 'orange');
      d.fill('side', [[-1.9, 1.42], [-1.0, 1.42], [-1.0, 1.98], [-1.9, 1.98]], 'orange'); d.fill('side', [[-1.9, 2.02], [-1.5, 2.02], [-1.74, 2.26], [-2.12, 2.26]], 'orange'); d.fill('side', [[-1.4, 2.02], [-1.0, 2.02], [-0.78, 2.26], [-1.16, 2.26]], 'orange'); d.rect('side', -1.52, 1.42, -1.38, 1.98, 'white');
      window(d, [[1.54, 1.3], [1.04, 1.98], [0.5, 2.0], [0.5, 1.3]]); seams(d, [1.62, 0.4], 0.46, 1.24); handles(d, [0.5], 1.08); d.rect('side', 2.28, 0.7, 9, 0.86, 'head');
      d.fill('top', [[1.7, -0.8], [1.02, -0.78], [1.02, 0.78], [1.7, 0.8]], 'glass'); d.rect('top', -9, -9, 0.3, 9, 'white'); d.fill('front', [[-0.8, 1.28], [-0.76, 2.02], [0.76, 2.02], [0.8, 1.28]], 'glass'); d.rect('front', -9, 2.14, 9, 9, 'white');
      ends(d, g, { headY: 0.78, tailY: 0.5, x0: 0.54, x1: 0.84, bumper: 0.18 });
    },
  };
  // Lamps and the plate of the open van sit on its sill, which is a swatch: they are boxes of their own.
  const build = carter.build;
  carter.build = function (mesh) { build.call(this, mesh); both(x => mesh.box([x * 0.88 - 0.14, 0.44, -3.12], [x * 0.88 + 0.14, 0.58, -3.08], 'tail')); mesh.box([-0.26, 0.45, -3.12], [0.26, 0.57, -3.09], 'white'); };

  return [bobbin, harrow, marlow, brannock, merrow, tarn, carter, sirel];
}

// ---- two wheels -----------------------------------------------------------------------------------------------------------

/** The frame of the scooter: a floor to stand the feet on, a shield before the knees, everything else under the seat. */
function scooter({ body, front, wedge, b, rear, nose, arc }) {
  const s = b.seat;
  wedge(-0.12, 0.36, 0.19, 0.27, 0.19, 0.2, 0.28, 0.17, 'paint'); body.box([-0.13, 0.275, -0.1], [0.13, 0.285, 0.3], 'black', ['-y']);
  // The shield: a leaning slab, paint before and dark behind, with a chrome lip.
  body.quad([-0.2, 0.26, 0.42], [0.2, 0.26, 0.42], [0.21, 0.84, 0.31], [-0.21, 0.84, 0.31], 'paint'); body.quad([0.2, 0.26, 0.35], [-0.2, 0.26, 0.35], [-0.21, 0.84, 0.25], [0.21, 0.84, 0.25], 'dark');
  both(x => { const [p, q, r, t] = [[x * 0.2, 0.26, 0.42], [x * 0.2, 0.26, 0.35], [x * 0.21, 0.84, 0.25], [x * 0.21, 0.84, 0.31]]; if (x > 0) body.quad(p, q, r, t, 'metal'); else body.quad(t, r, q, p, 'metal'); });
  body.quad([-0.21, 0.84, 0.31], [0.21, 0.84, 0.31], [0.21, 0.84, 0.25], [-0.21, 0.84, 0.25], 'metal'); body.box([-0.06, 0.3, 0.34], [0.06, 0.8, 0.45], 'paint', ['-y']); body.box([-0.14, 0.42, 0.2], [0.14, 0.6, 0.3], 'accent');
  // Side covers that swell round the rear wheel, seat, tail.
  wedge(-0.44, -0.1, 0.26, s - 0.08, 0.2, 0.24, s - 0.09, 0.15, 'paint'); wedge(-0.84, -0.44, 0.38, s - 0.1, 0.13, 0.26, s - 0.08, 0.2, 'paint'); wedge(-0.4, 0.0, s - 0.09, s, 0.15, s - 0.1, s - 0.02, 0.12, 'seat'); wedge(-0.76, -0.4, s - 0.1, s + 0.04, 0.12, s - 0.09, s, 0.15, 'seat');
  both(x => { body.box([x * 0.16 - 0.03, 0.47, -0.86], [x * 0.16 + 0.03, 0.53, -0.8], 'amber'); body.box([Math.min(x * 0.19, x * 0.215), 0.4, -0.62], [Math.max(x * 0.19, x * 0.215), 0.44, -0.24], 'accent'); });
  body.box([-0.08, b.tail[1] - 0.05, b.tail[2] - 0.02], [0.08, b.tail[1] + 0.05, b.tail[2] + 0.06], 'tail'); body.box([-0.1, 0.32, -0.9], [0.1, 0.42, -0.85], 'black');
  // Engine and pipe on the right, a rack behind the seat with a small case on it.
  body.box([-0.2, 0.16, rear[2] - 0.12], [-0.08, 0.3, rear[2] + 0.22], 'grey'); body.tube([-0.2, 0.2, -0.28], [-0.22, 0.24, -0.86], 0.03, 0.045, 6, 'metal');
  body.box([-0.13, s - 0.02, -0.96], [0.13, s + 0.0, -0.72], 'metal'); body.box([-0.15, s, -0.98], [0.15, s + 0.2, -0.74], 'accent', ['-y']); body.box([-0.155, s + 0.11, -0.985], [0.155, s + 0.13, -0.735], 'black');
  // A cover before the fork and a full mudguard turn with the front wheel.
  const [c0, c1, c2, c3] = [[0.115, 0.4, 0.6], [0.1, 0.87, 0.385], [0.115, 0.4, 0.46], [0.1, 0.87, 0.27]], m = p => [-p[0], p[1], p[2]];
  front.quad(m(c0), c0, c1, m(c1), 'paint'); front.quad(c0, c2, c3, c1, 'paint'); front.quad(m(c2), m(c0), m(c1), m(c3), 'paint'); front.quad(m(c1), c1, c3, m(c3), 'metal'); front.box([-0.03, 0.62, 0.49], [0.03, 0.68, 0.53], 'metal');
  both(x => { for (let i = 0; i < 4; i++) { const p = k => { const t = 0.35 + 2.1 * k / 4, r = b.radius[0] + 0.045; return [nose[1] + Math.sin(t) * r, nose[2] + Math.cos(t) * r]; }, [a, c] = [p(i), p(i + 1)], hub = [x * 0.075, nose[1] + 0.06, nose[2]], u = [x * 0.075, ...a], v = [x * 0.075, ...c]; if (x > 0) front.face([hub, v, u], 'paint'); else front.face([hub, u, v], 'paint'); } });
  arc(b.radius[0] + 0.045, 0.35, 2.45, 0.075, 'paint');
}

/** The frame of the long low one: a teardrop tank, a big twin with bright pipes, a low saddle and a high back rest. */
function chopper({ body, wedge, b, rear, nose, arc }) {
  const s = b.seat, top = b.top;
  // The backbone and two lower rails.
  body.tube([0, 0.8, 0.36], [0, s - 0.06, -0.3], 0.03, 0.03, 5, 'black');
  both(x => { body.tube([x * 0.03, 0.8, 0.42], [x * 0.12, 0.22, 0.34], 0.022, 0.022, 4, 'black'); body.tube([x * 0.12, 0.22, 0.34], [x * 0.13, 0.22, -0.34], 0.022, 0.022, 4, 'black'); body.tube([x * 0.13, 0.22, -0.34], [x * 0.14, rear[1], rear[2]], 0.026, 0.026, 4, 'metal'); body.tube([x * 0.1, s - 0.08, -0.34], [x * 0.14, rear[1] + 0.03, rear[2]], 0.022, 0.022, 4, 'black');
    body.tube([x * 0.1, 0.24, 0.4], [x * 0.3, b.peg[1] - 0.03, b.peg[2]], 0.018, 0.018, 4, 'metal'); body.box([Math.min(x * 0.18, x * 0.32), b.peg[1] - 0.04, b.peg[2] - 0.05], [Math.max(x * 0.18, x * 0.32), b.peg[1] - 0.01, b.peg[2] + 0.05], 'black'); });
  // Engine: a round case and two cylinders in a V with fins.
  body.box([-0.13, 0.22, -0.26], [0.13, 0.42, 0.2], 'grey'); body.tube([-0.16, 0.33, -0.04], [0.16, 0.33, -0.04], 0.13, 0.13, 8, 'metal');
  for (const [z, lean] of [[0.05, 0.1], [-0.11, -0.12]]) for (let i = 0; i < 5; i++) { const y = 0.42 + i * 0.05, c = z + lean * (i / 4); body.box([-0.1, y, c - 0.075], [0.1, y + 0.03, c + 0.075], i % 2 ? 'metal' : 'dark'); }
  body.box([-0.19, 0.48, -0.06], [-0.1, 0.6, 0.06], 'metal');
  // Two long pipes on the right.
  for (const [y, z] of [[0.3, 0.16], [0.4, -0.1]]) { body.tube([-0.12, 0.56, z], [-0.2, y, z - 0.08], 0.026, 0.028, 5, 'metal'); body.tube([-0.2, y, z - 0.08], [-0.22, y + 0.02, -1.0], 0.034, 0.05, 6, 'metal'); }
  // Tank, saddle, mudguard, back rest.
  wedge(0.08, 0.4, 0.76, 0.95, 0.15, 0.82, 0.96, 0.06, 'paint'); wedge(-0.22, 0.08, 0.7, 0.78, 0.05, 0.76, 0.95, 0.15, 'paint'); body.box([-0.02, 0.955, 0.1], [0.02, 0.965, 0.34], 'accent', ['-y']); body.tube([0, 0.95, 0.2], [0, 0.985, 0.2], 0.035, 0.03, 6, 'metal');
  both(x => body.box([Math.min(x * 0.125, x * 0.145), 0.82, 0.02], [Math.max(x * 0.125, x * 0.145), 0.87, 0.2], 'accent'));
  wedge(-0.52, -0.16, s - 0.08, s + 0.04, 0.17, s - 0.09, s, 0.1, 'seat'); wedge(-0.84, -0.52, s + 0.02, s + 0.12, 0.1, s, s + 0.1, 0.12, 'seat'); both(x => body.tube([x * 0.09, s + 0.04, -0.8], [x * 0.07, s + 0.5, -0.98], 0.014, 0.014, 4, 'metal')); wedge(-1.0, -0.88, s + 0.28, s + 0.52, 0.09, s + 0.22, s + 0.48, 0.09, 'seat');
  arc(b.radius[1] + 0.05, 0.6, 3.05, 0.13, 'paint', rear, body);
  both(x => { for (let i = 0; i < 4; i++) { const p = (k, r) => { const t = 0.6 + 2.45 * k / 4; return [x * 0.13, rear[1] + Math.sin(t) * r, rear[2] + Math.cos(t) * r]; }, [o, q] = [b.radius[1] + 0.05, b.radius[1] - 0.05], f = [p(i, o), p(i + 1, o), p(i + 1, q), p(i, q)]; if (x < 0) f.reverse(); body.quad(...f, 'paint'); } });  body.box([-0.06, b.tail[1] - 0.05, b.tail[2] - 0.02], [0.06, b.tail[1] + 0.04, b.tail[2] + 0.05], 'tail'); both(x => { body.box([x * 0.14 - 0.03, b.tail[1] - 0.03, b.tail[2] + 0.04], [x * 0.14 + 0.03, b.tail[1] + 0.03, b.tail[2] + 0.09], 'amber'); });
  // Leather bags on both sides of the rear wheel.
  both(x => { body.box([Math.min(x * 0.15, x * 0.3), 0.42, -1.02], [Math.max(x * 0.15, x * 0.3), 0.66, -0.62], 'accent'); body.box([Math.min(x * 0.15, x * 0.31), 0.58, -1.03], [Math.max(x * 0.15, x * 0.31), 0.68, -0.61], 'seat'); });
}

export const moreBikes = [
  { id: 'wisp_scooter', wheelbase: 1.24, radius: [0.225, 0.225], tyre: [0.1, 0.1], top: [0, 0.92, 0.3], low: [0, 0.62, 0.441], grip: [0.31, 0.98, 0.22], lamp: [0, 0.95, 0.4], tail: [0, 0.56, -0.85],
    seat: 0.76, peg: [0.13, 0.3, 0.16], accent: [226, 214, 184, 255], big: 0.8, build: scooter },
  { id: 'drover_chopper', wheelbase: 1.78, radius: [0.34, 0.32], tyre: [0.1, 0.21], top: [0, 0.98, 0.36], low: [0, 0.8, 0.509], grip: [0.37, 1.16, 0.04], lamp: [0, 0.94, 0.62], tail: [0, 0.6, -1.17],
    seat: 0.62, peg: [0.25, 0.35, 0.4], accent: [150, 96, 52, 255], big: 0.95, build: chopper },
];
