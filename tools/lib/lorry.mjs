// The hull and the picture of a box truck, from the measures of the original. A loft like that of the cars would run cab, gap and box into one another:
// its walls slant there, and would wear lamps. So it is shapes that stand apart, and each wall is told which view it is seen in.
//
// A face is { p, n, view } with the view its colours come from, or { p, n, solid } for one plain colour, a name in `PLAIN`.
import { CLASS } from './car-picture.mjs';
import { REGION } from './skin.mjs';

const sub = (a, b) => a.map((v, i) => v - b[i]);
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];

/** Where the plain colours lie in the picture: blocks of 4 x 4 texels in the bottom rows of the ends, where the truck shows nothing. */
export const PLAIN = { trim: [124, 124], paint: [0, 124], metal: [60, 124] };

/** All that is flat on it has straight edges: they are drawn, in texels of each view. */
export function drawLorry(skin) {
  const fill = (view, points, colour) => skin.polygon(REGION[view], points, CLASS[colour]);
  const rect = (view, x0, y0, x1, y1, colour) => fill(view, [[x0, y0], [x1, y0], [x1, y1], [x0, y1]], colour);
  const pair = (view, x0, y0, x1, y1, colour) => { rect(view, x0, y0, x1, y1, colour); rect(view, 64 - x1, y0, 64 - x0, y1, colour); };
  // The load: white panels in a frame of steel with a strip of reflectors along its foot.
  rect('side', 0, 0, 95, 42, 'metal'); rect('side', 2, 1, 93, 23, 'skin'); rect('side', 2, 24, 93, 28, 'skin');
  for (let x = 4; x < 90; x += 12) { rect('side', x, 29, x + 4, 30, 'red'); rect('side', x + 6, 29, x + 10, 30, 'skin'); }
  rect('top', 0, 0, 95, 42, 'metal'); rect('top', 2, 1, 93, 41, 'skin');
  // The cab: a door with its window and handle.
  rect('side', 95, 0, 128, 42, 'paint'); rect('top', 95, 0, 128, 42, 'paint');
  rect('side', 101, 20, 102, 29, 'line'); rect('side', 121, 20, 122, 29, 'line'); rect('side', 101, 29, 122, 30, 'line');
  fill('side', [[104, 9], [117, 9], [120, 12], [120, 19], [104, 19]], 'glass'); rect('side', 103, 22, 107, 23, 'trim');
  // Ahead the windscreen, the grille, the lamps, and the bumper with the plate.
  rect('front', 0, 0, 64, 33, 'paint'); rect('front', 0, 33, 64, 44, 'metal');
  rect('front', 6, 10, 58, 20, 'glass'); for (const y of [23, 25, 27, 29]) rect('front', 16, y, 48, y + 1, 'trim');
  pair('front', 4, 26, 11, 30, 'head'); rect('front', 25, 35, 39, 38, 'plate');
  // Behind the shutter between posts with reflectors, and the beam with the lamps.
  rect('back', 0, 0, 64, 32, 'metal'); rect('back', 0, 32, 64, 44, 'trim');
  rect('back', 5, 3, 59, 30, 'skin'); for (const y of [9, 16, 23]) rect('back', 5, y, 59, y + 1, 'metal');
  for (const [y, c] of [[7, 'red'], [14, 'skin'], [21, 'red'], [28, 'skin']]) pair('back', 1, y, 4, y + 3, c);
  pair('back', 2, 34, 11, 37, 'tail'); pair('back', 11, 34, 14, 37, 'head'); rect('back', 25, 34, 39, 37, 'plate');
}

export function lorry({ wheels, radius: r }) {
  const faces = [];
  /** Corners counter-clockwise from outside. */
  const face = (p, on) => {
    const c = cross(sub(p[1], p[0]), sub(p[2], p[0])), l = Math.hypot(...c);
    if (l > 1e-5) faces.push({ p, n: c.map(v => v / l), ...(on in PLAIN ? { solid: on } : { view: on }) });
  };
  const shape = (points, on) => { for (let i = 1; i + 1 < points.length; i++) face([points[0], points[i], points[i + 1]], on); };
  const over = ([x, y, z]) => [-x, y, z];
  /** The same on both sides of the truck. */
  const pair = (points, on) => { shape(points, on); shape(points.map(over).reverse(), on); };
  /** From one side to the other: a and b are on the left, b further along. */
  const across = (a, b, on) => shape([over(a), a, b, over(b)], on);
  /** A box: `on` names the colours of its walls, and one that is not named is left out. */
  const box = ([x0, y0, z0], [x1, y1, z1], on) => {
    const wall = (name, ...points) => { if (on[name]) shape(points, on[name]); };
    wall('left', [x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]); wall('right', [x0, y0, z1], [x0, y1, z1], [x0, y1, z0], [x0, y0, z0]);
    wall('top', [x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]); wall('under', [x0, y0, z1], [x0, y0, z0], [x1, y0, z0], [x1, y0, z1]);
    wall('front', [x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]); wall('back', [x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]);
  };
  const all = on => ({ left: on, right: on, top: on, under: on, front: on, back: on });

  // The load.
  box([-1.23, 1.12, -4.07], [1.23, 3.4, 1.5], { left: 'side', right: 'side', top: 'top', back: 'back', front: 'metal', under: 'trim' });

  // The cab: upright sides, a chamfer at the front, and on the roof a wind deflector.
  const FOOT = 1.14, REAR = 1.62, FRONT = 3.35;
  const [a, b, c, d, e] = [[1.15, FOOT, REAR], [1.15, 2.78, REAR], [1.15, 2.78, 3.16], [1.15, 1.92, 3.23], [1.15, FOOT, 3.23]];
  const [back, front] = [[1.06, 2.9, REAR], [1.06, 2.9, 3.06]], [low, middle, high] = [[1.06, FOOT, FRONT], [1.06, 1.92, FRONT], [1.04, 2.76, 3.26]];
  pair([a, b, c, d, e], 'side'); pair([b, back, front, c], 'side'); pair([e, d, middle, low], 'side'); pair([d, c, high, middle], 'side'); pair([c, front, high], 'side');
  across(low, middle, 'front'); across(middle, high, 'front'); across(high, front, 'front'); across(front, back, 'top');
  across(b, a, 'paint'); across(back, b, 'paint'); across(a, e, 'trim'); across(e, low, 'trim');
  const [heel, crest, tip] = [[1.02, 2.9, 1.7], [0.98, 3.33, 1.78], [1.0, 2.9, 2.45]];
  pair([heel, crest, tip], 'side'); across(tip, crest, 'top'); across(crest, heel, 'paint');

  // The frame: a beam along the middle, and one under the edge of the load.
  box([-0.42, 0.56, -3.9], [0.42, 0.86, 3.28], { ...all('trim'), top: null });
  box([-1.12, 0.86, -3.9], [1.12, FOOT, REAR], { ...all('trim'), top: null, front: null });
  // The guards of the wheels: an apron with an opening like those of the cars, straight up at the foot and flat on top.
  const top = FOOT + 0.01, arch = [[1.17 * r, 0.5], [0.95 * r, 1.62 * r], [0.5 * r, 2.09 * r]];
  for (const [axle, from, to, x] of [[wheels[0][2], 1.42, 3.3, 1.16], [wheels[2][2], -2.86, -1.42, 1.2]]) {
    const line = [[from, 0.5], ...arch.map(([z, y]) => [axle - z, y]), ...arch.map(([z, y]) => [axle + z, y]).reverse(), [to, 0.5]].map(([z, y]) => [x, y, z]);
    line.slice(1).forEach((q, i) => { const p = line[i]; pair([p, [x, top, p[2]], [x, top, q[2]], q], 'trim'); across(p, q, 'trim'); });
    across([x, top, from], line[0], 'trim'); across(line.at(-1), [x, top, to], 'trim');
  }

  // Bumpers, the beam with the rear lamps, tanks and mirrors.
  box([-1.2, 0.55, 3.28], [1.2, 0.92, 3.48], { ...all('metal'), front: 'front', back: 'trim' });
  box([-1.13, 0.76, -3.98], [1.13, FOOT, -3.9], { ...all('trim'), top: null, front: null, back: 'back' });
  box([-1.1, 0.5, -4.1], [1.1, 0.72, -3.98], all('metal'));
  for (const s of [1, -1]) {
    const beside = (x0, x1, [y0, z0], [y1, z1], on) => box([Math.min(s * x0, s * x1), y0, z0], [Math.max(s * x0, s * x1), y1, z1], on);
    beside(0.62, 1.06, [0.46, 0.46], [0.84, 1.18], all('metal'));
    const ring = z => Array.from({ length: 6 }, (_, i) => [s * 0.84 + Math.cos(i * Math.PI / 3) * 0.2, 0.65 + Math.sin(i * Math.PI / 3) * 0.2, z]), [rear, ahead] = [ring(-1.24), ring(0.1)];
    rear.forEach((p, i) => shape([p, rear[(i + 1) % 6], ahead[(i + 1) % 6], ahead[i]], 'metal'));
    shape(ahead, 'metal'); shape(rear.reverse(), 'metal');
    beside(1.15, 1.4, [2.12, 3.0], [2.48, 3.1], all('trim')); beside(1.15, 1.4, [1.9, 3.0], [2.06, 3.1], all('trim'));
  }
  return faces;
}
