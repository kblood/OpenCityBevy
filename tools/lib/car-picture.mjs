// Draws one view of a converted car from what rays hit on the original model: what is seen is noisy, what is drawn has clean outlines.
import { ROUND, area, away, borders, hull, patches, rounded, settled, spread, straight, within } from './outline.mjs';
import { REGION } from './skin.mjs';

export const CLASS = { paint: [232, 232, 232, 128], line: [162, 162, 162, 128], skin: [214, 216, 212, 255], glass: [42, 54, 70, 255], trim: [30, 31, 35, 255], metal: [150, 154, 158, 255],
  head: [246, 240, 214, 64], tail: [186, 26, 24, 32], amber: [226, 132, 34, 255], plate: [222, 222, 210, 255] };
/** The parts of the originals that open or come off: a shut line runs round each. */
const PART = /^(Door_[FR][LR]|Hood|Hatch|Trunk|Tailgate|Bumper_(Front|Rear))$/;
/** What has a shape of its own and lies on the rest. */
const MARK = ['plate', 'amber', 'tail', 'head'];
const labelOf = t => (t.cls === 'paint' ? `paint ${t.path.split('/').find(p => PART.test(p)) ?? 'Body'}` : t.cls);
const classOf = label => label?.split(' ')[0];

/** Both halves of an end or of the top become the same: the one with fewer borders in it is the cleaner one. */
function evened(cells, w, h, across) {
  const other = i => { const x = i % w, y = Math.floor(i / w); return across === 'x' ? y * w + w - 1 - x : (h - 1 - y) * w + x; }, low = i => i < other(i);
  const noise = [0, 0];
  cells.forEach((c, i) => { for (const j of [i + 1, i + w]) if (j < w * h && cells[j] !== c) noise[low(i) ? 0 : 1]++; });
  const keep = noise[0] <= noise[1];
  return [cells.map((c, i) => (low(i) === keep ? c : cells[other(i)])), keep];
}

/** The outline of a patch as a ring of points, without its holes. */
function ring(patch, w, h) {
  const W = w + 2, mark = new Array(W * (h + 2)).fill(0);
  for (const i of patch) mark[(Math.floor(i / w) + 1) * W + i % w + 1] = 1;
  return borders(mark, W, h + 2).filter(l => l.of.includes(1)).map(l => l.points.map(([x, y]) => [x - 1, y - 1])).filter(p => p[0].join() === p.at(-1).join())
    .sort((a, b) => area(b) - area(a))[0] ?? [];
}

/** `hit` is the picture, `k` of its places to a texel, with { cls, path } in each or null where nothing of the hull is. */
export function drawView(skin, name, hit, w, h, k, boxy) {
  const region = REGION[name], across = { front: 'x', back: 'x', top: 'y' }[name], small = p => p.map(([x, y]) => [x / k, y / k]);
  const blunt = boxy ? 1 : k;
  let cells = hit.map(t => (t ? labelOf(t) : null)), keep = true;
  if (across) [cells, keep] = evened(cells, w, h, across);
  // What nobody sees continues what is beside it, or an outline would turn at the end of what is seen.
  const all = spread(cells, w, h), reach = 4 * k;
  const beside = (i, ox, oy) => { for (let d = 1; d <= reach; d++) { const x = i % w + ox * d, y = Math.floor(i / w) + oy * d; if (x < 0 || y < 0 || x >= w || y >= h) return false; if (all[y * w + x] === 'glass') return true; } return false; };
  // A pane, and the black seal round it, which becomes glass too: each of its places goes to the pane that is nearest. A post between two
  // panes has one on its left and one on its right, and stays.
  const post = i => beside(i, 1, 0) && beside(i, -1, 0), under = all.map(c => (MARK.includes(c) ? null : c)), panes = [], marks = [];
  const glazed = all.map((c, i) => c === 'glass' || (c === 'trim' && !post(i) && ROUND.some(([ox, oy]) => beside(i, ox, oy)))), own = new Array(w * h).fill(null);
  let count = 0;
  patches(w, h, i => all[i] === 'glass', patch => { if (patch.length >= 10 * k * k) { for (const i of patch) own[i] = count; count++; } });
  const pane = spread(own, w, h, Infinity, i => glazed[i]);
  glazed.forEach((is, i) => { if (is) under[i] = null; });
  for (let n = 0; n < count; n++) {
    const round = ring(rounded([...pane.keys()].filter(i => pane[i] === n), w, h, blunt), w, h);
    if (round.length) panes.push(small(straight(round, 1.1 * k)));
  }
  const near = spread(cells, w, h, k), around = p => p.reduce((sum, a, i) => { const b = p[(i + 1) % p.length]; return sum + Math.hypot(b[0] - a[0], b[1] - a[1]); }, 0);
  for (const cls of MARK) patches(w, h, i => near[i] === cls, patch => {
    if (patch.length < 2.5 * k * k) return;
    const own = small(ring(patch, w, h)), round = hull(own);
    if (area(own) < 0.4 * around(own)) return; // a thread
    let shape = area(round) < 1.4 * area(own) ? round : own;
    if (cls === 'plate') { const [xs, ys] = [0, 1].map(a => own.map(p => p[a])); shape = [[Math.min(...xs), Math.min(...ys)], [Math.max(...xs), Math.min(...ys)], [Math.max(...xs), Math.max(...ys)], [Math.min(...xs), Math.max(...ys)]]; }
    else shape = straight([...shape, shape[0]], 0.45).slice(0, -1);
    marks.push({ cls, shape });
  });
  // The rest are tiles without gaps: the parts of the body, and what is black or bright on it.
  const seen = cells.map(c => c !== null), crumbs = spread(under, w, h);
  patches(w, h, i => crumbs[i], patch => { if (!(crumbs[patch[0]] === 'trim' && patch.some(post)) && patch.filter(i => seen[i]).length < (classOf(crumbs[patch[0]]) === 'paint' ? 20 : 8) * k * k) for (const i of patch) under[i] = null; });
  const tiles = settled(spread(under, w, h), w, h, boxy ? 1 : 2), lines = borders(tiles, w, h).map(l => ({ of: l.of, points: small(straight(l.points, (l.of.every(c => classOf(c) === 'paint') ? 1.2 : 0.7) * k)) }));
  skin.polygon(region, [[0, 0], [region[2], 0], [region[2], region[3]], [0, region[3]]], CLASS.paint);
  for (const cls of new Set(tiles.map(classOf))) if (cls && cls !== 'paint') {
    skin.fill(region, lines.filter(l => (classOf(l.of[0]) === cls) !== (classOf(l.of[1]) === cls)).flatMap(l => l.points.slice(1).map((p, i) => [l.points[i], p])), CLASS[cls]);
  }
  const long = p => p.slice(1).reduce((sum, q, i) => sum + Math.hypot(q[0] - p[i][0], q[1] - p[i][1]), 0);
  for (const l of lines) if (l.of.every(c => classOf(c) === 'paint') && long(l.points) > 4) skin.line(region, l.points, 1.35, CLASS.line, [CLASS.paint]);
  for (const p of panes) skin.line(region, p, 5, CLASS.paint, [CLASS.line]);
  // No shut line shows above the lower edge of the windows: there it is the frame of a door or of the hatch.
  if (panes.length && (name === 'side' || name === 'back')) { const low = Math.max(...panes.flat().map(q => q[1])); skin.where(region, (x, y) => y < low, CLASS.paint, [CLASS.line]); }
  skin.weed(region, CLASS.line, 5, CLASS.paint);
  // A post keeps a width that can be drawn: the smaller pane gives way to the larger one.
  const before = skin.cells.slice();
  for (const p of panes.sort((a, b) => area(a) - area(b))) { skin.line(region, p, 3.4, before, [CLASS.glass]); skin.polygon(region, p.slice(0, -1), CLASS.glass); }
  // And it ends where the two panes do.
  panes.forEach((a, i) => panes.slice(i + 1).forEach(b => {
    const both = hull([...a, ...b]), near = (p, x, y) => p.slice(1).some((q, j) => away([x, y], p[j], q) < 4);
    skin.where(region, (x, y) => near(a, x, y) && near(b, x, y) && !within(both, x, y), CLASS.paint, [CLASS.trim]);
  }));
  for (const m of marks) skin.polygon(region, m.shape, CLASS[m.cls]);
  if (across) skin.mirror(region, across, keep);
}

/** What the rays cannot tell, drawn by hand in texels of a view: parts of an original that are thinner than a texel or in tatters. */
const FINISH = {
  // The middle engine breathes through an intake ahead of each rear wheel: a clean opening with a rim and two slats.
  skarv_gt: d => {
    d.fill('side', [[33, 18], [50, 18], [50, 32], [35, 32]], CLASS.paint);
    d.fill('side', [[36.6, 19], [50, 19], [46.4, 31], [37.4, 31]], CLASS.line);
    d.fill('side', [[37.6, 20], [48.6, 20], [45.6, 30], [38.2, 30]], CLASS.trim);
    for (const y of [23, 26]) d.fill('side', [[37.8, y], [48.6 - (y - 20) * 0.3, y], [48.3 - (y - 20) * 0.3, y + 1], [37.9, y + 1]], SLAT);
    d.fill('side', [[0, 7], [9, 7], [9, 15], [0, 15]], CLASS.paint, [CLASS.tail]);
    d.fill('side', [[2, 10], [6.8, 9.4], [7.8, 12.8], [3.4, 12.4]], CLASS.tail);
    d.fill('back', [[14, 8], [50, 8], [50, 13], [14, 13]], CLASS.paint, [CLASS.tail]);
    d.fill('back', [[15.5, 10], [48.5, 10], [47.5, 12], [16.5, 12]], CLASS.tail);
    d.fill('front', [[0, 0], [64, 0], [64, 26], [0, 26]], CLASS.paint, [CLASS.trim]);
    d.fill('front', [[0, 26], [64, 26], [64, 44], [0, 44]], CLASS.paint);
    d.fill('front', [[18.5, 35], [45.5, 35], [48, 44], [16, 44]], CLASS.trim);
    d.pair('front', [[10.2, 33], [13, 33], [14.6, 35], [14.6, 39.5], [10.6, 39.5]], CLASS.trim);
    d.fill('front', [[24, 37], [40, 37], [40, 41], [24, 41]], CLASS.plate);
  },
  // Its lamps are strips too thin for a ray to meet.
  linden_saloon: d => {
    d.fill('back', [[0, 0], [64, 0], [64, 17], [0, 17]], CLASS.paint, [CLASS.line]);
    d.pair('back', [[17, 17], [17, 20], [5, 22.6], [9, 17]], CLASS.tail);
    d.fill('side', [[0, 17.4], [8.8, 17.8], [7.6, 20.6], [0, 21.2]], CLASS.tail);
    d.pair('front', [[0, 16], [20, 16], [20, 24], [0, 24]], CLASS.paint, [CLASS.line]);
    d.fill('side', [[114, 16], [128, 16], [128, 23], [114, 23]], CLASS.paint, [CLASS.line]);
    d.pair('front', [[4, 22.4], [11.6, 21.6], [18.6, 24.4], [17, 26], [4, 26]], CLASS.head);
    d.fill('side', [[116.8, 22.4], [119, 21.2], [128, 21.4], [128, 24.8], [119, 24.6]], CLASS.head);
  },
  // The black round the wheels of these is seen in part only, and what is left of it is in points.
  mote_hatch: d => {
    d.fill('side', [[0, 24], [36, 24], [36, 42], [0, 42]], CLASS.paint, [CLASS.trim]);
    d.fill('side', [[90, 24], [128, 24], [128, 42], [90, 42]], CLASS.paint, [CLASS.trim]);
    // The strip under the bumper, in one line from the corner to the wheel.
    d.fill('side', [[106, 37], [128, 37], [128, 42], [106, 42]], CLASS.trim);
    d.fill('side', [[0, 35], [9, 35], [9, 42], [0, 42]], CLASS.trim);
    d.pair('front', [[0, 30], [8, 30], [8, 39], [0, 39]], CLASS.paint, [CLASS.trim]);
    d.fill('front', [[0, 0], [64, 0], [64, 27], [0, 27]], CLASS.paint, [CLASS.line]);
    d.fill('front', [[22, 23], [42, 23], [41, 25], [23, 25]], CLASS.trim);
    d.pair('front', [[5, 24], [18, 23.4], [21, 24], [21, 25.4], [14, 26.6], [5, 26.6]], CLASS.head);
    d.fill('side', [[119, 23], [124, 22.6], [124, 26], [119, 25.6]], CLASS.head);
  },
  halden_suv: d => {
    d.pair('front', [[0, 20], [10, 20], [10, 36], [0, 36]], CLASS.paint, [CLASS.trim]);
    d.fill('front', [[0, 0], [64, 0], [64, 26], [0, 26]], CLASS.paint, [CLASS.line]);
    d.fill('front', [[14, 23], [50, 23], [50, 36], [14, 36]], CLASS.paint, [CLASS.trim]);
    d.fill('front', [[21, 25.6], [43, 25.6], [47, 33.6], [17, 33.6]], CLASS.trim);
    // From far off a pane that ends at the fold to the bonnet would show beyond it.
    d.fill('top', [[89, 0], [92, 0], [92, 42], [89, 42]], CLASS.paint, [CLASS.glass]);
  },
  vireo_coupe: d => {
    d.fill('side', [[116, 18], [128, 18], [128, 30], [116, 30]], CLASS.paint, [CLASS.head]);
    d.fill('back', [[18, 31], [46, 31], [46, 34], [18, 34]], CLASS.paint, [CLASS.trim]);
    d.fill('top', [[17, 0], [20, 0], [20, 42], [17, 42]], CLASS.paint, [CLASS.glass]);
  },
  tolvan_box: d => {
    for (const y of [23, 25, 27, 29]) d.fill('front', [[16, y], [48, y], [48, y + 1], [16, y + 1]], CLASS.trim);
    d.pair('back', [[0, 6], [4, 6], [4, 33], [0, 33]], CLASS.metal);
    for (const [y, c] of [[7, 'tail'], [14, 'skin'], [21, 'tail'], [28, 'skin']]) d.pair('back', [[1, y], [4, y], [4, y + 4], [1, y + 4]], CLASS[c]);
  },
};
const SLAT = [58, 60, 64, 255];

export function finish(skin, id) {
  const fill = (view, points, colour, on) => skin.polygon(REGION[view], points, colour, on);
  const pair = (view, points, colour, on) => [points, points.map(([x, y]) => (view === 'top' ? [x, REGION[view][3] - y] : [REGION[view][2] - x, y]))].forEach(p => fill(view, p, colour, on));
  FINISH[id]?.({ fill, pair });
}
