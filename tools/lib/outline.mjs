// From a picture made of labels to clean outlines: what is a crumb or a stair goes, what is a shape gets straight sides.
export const ROUND = [[-1, 0], [1, 0], [0, -1], [0, 1]];

/** Calls `each` with the places of every patch of equal, true `of(place)` in a picture. */
export function patches(w, h, of, each) {
  const seen = new Uint8Array(w * h);
  for (let start = 0; start < w * h; start++) {
    if (seen[start] || !of(start)) continue;
    const patch = [start];
    seen[start] = 1;
    for (let n = 0; n < patch.length; n++) for (const [ox, oy] of ROUND) {
      const x = patch[n] % w + ox, y = Math.floor(patch[n] / w) + oy, j = y * w + x;
      if (x >= 0 && y >= 0 && x < w && y < h && !seen[j] && of(j) === of(start)) { seen[j] = 1; patch.push(j); }
    }
    each(patch);
  }
}

/** Fills the empty places of a picture that `may` be filled with what is nearest, at most `steps` away. */
export function spread(cells, w, h, steps = Infinity, may = () => true) {
  const out = [...cells];
  let edge = [...out.keys()].filter(i => out[i] !== null);
  for (let n = 0; n < steps && edge.length; n++) {
    const next = [];
    for (const i of edge) for (const [ox, oy] of ROUND) {
      const x = i % w + ox, y = Math.floor(i / w) + oy, j = y * w + x;
      if (x >= 0 && y >= 0 && x < w && y < h && out[j] === null && may(j)) { out[j] = out[i]; next.push(j); }
    }
    edge = next;
  }
  return out;
}

/** The share that a mark has round every place, `r` places to each side, taken twice. */
function blurred(mark, w, h, r) {
  let part = mark;
  for (const [ox, oy] of [[1, 0], [0, 1], [1, 0], [0, 1]]) {
    const from = part, sum = new Float32Array(w * h);
    for (let i = 0; i < w * h; i++) {
      const x = i % w, y = Math.floor(i / w);
      for (let d = -r; d <= r; d++) sum[i] += from[Math.max(0, Math.min(h - 1, y + oy * d)) * w + Math.max(0, Math.min(w - 1, x + ox * d))];
      sum[i] /= 2 * r + 1;
    }
    part = sum;
  }
  return part;
}
/** The same patch without bays and noses narrower than about twice `r`. */
export function rounded(patch, w, h, r) {
  const mark = new Float32Array(w * h);
  for (const i of patch) mark[i] = 1;
  const part = blurred(mark, w, h, r);
  return [...part.keys()].filter(i => part[i] > 0.5);
}
/** A picture of labels where each place has the label that has most round it. */
export function settled(cells, w, h, r) {
  const most = new Float32Array(w * h), out = [...cells];
  for (const label of new Set(cells)) {
    if (label === null) continue;
    const part = blurred(Float32Array.from(cells, c => (c === label ? 1 : 0)), w, h, r);
    part.forEach((v, i) => { if (v > most[i] + 1e-6) { most[i] = v; out[i] = label; } });
  }
  return out;
}

/** How far a point is from the straight line between two others. */
export function away(p, a, b) {
  const d = [b[0] - a[0], b[1] - a[1]], t = Math.max(0, Math.min(1, ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] ** 2 + d[1] ** 2 || 1)));
  return Math.hypot(p[0] - a[0] - d[0] * t, p[1] - a[1] - d[1] * t);
}
/** Whether a point is inside a ring of points. */
export const within = (ring, x, y) => ring.reduce((is, a, i) => { const b = ring[(i + 1) % ring.length]; return a[1] > y !== b[1] > y && x < (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]) + a[0] ? !is : is; }, false);
/** Ramer-Douglas-Peucker: as few points as stay within `tolerance` of all of them. */
export function simplify(points, tolerance) {
  if (points.length < 3) return points;
  let worst = 0, at = 0;
  points.forEach((p, i) => { const d = away(p, points[0], points.at(-1)); if (d > worst) { worst = d; at = i; } });
  return worst <= tolerance ? [points[0], points.at(-1)] : [...simplify(points.slice(0, at + 1), tolerance).slice(0, -1), ...simplify(points.slice(at), tolerance)];
}

/** The borders between the labels of a picture as lines from one place where three meet to the next, or round a label: { of: [label,
 *  label], points }. Two labels share a line, and so there is neither a gap nor a double border when it gets simpler. */
export function borders(cells, w, h) {
  const at = (x, y) => (x < 0 || y < 0 || x >= w || y >= h ? undefined : cells[y * w + x]), W = w + 1, ways = new Map(), key = (a, b) => (a < b ? a * W * (h + 1) + b : b * W * (h + 1) + a);
  const edge = (a, b, of) => { for (const [p, q] of [[a, b], [b, a]]) { if (!ways.has(p)) ways.set(p, []); ways.get(p).push({ to: q, of }); } };
  for (let y = 0; y <= h; y++) for (let x = 0; x <= w; x++) {
    if (x < w && at(x, y - 1) !== at(x, y)) edge(y * W + x, y * W + x + 1, [at(x, y - 1), at(x, y)]);
    if (y < h && at(x - 1, y) !== at(x, y)) edge(y * W + x, (y + 1) * W + x, [at(x - 1, y), at(x, y)]);
  }
  const done = new Set(), lines = [], point = i => [i % W, Math.floor(i / W)];
  const follow = (from, way) => {
    const line = [from];
    for (let here = from, next = way; next && !done.has(key(here, next.to));) {
      done.add(key(here, next.to));
      line.push(next.to);
      const on = ways.get(next.to), back = here;
      here = next.to;
      next = on.length === 2 ? on.find(o => o.to !== back) : null;
    }
    return { of: way.of, points: line.map(point) };
  };
  for (const [from, on] of ways) if (on.length !== 2) for (const way of on) if (!done.has(key(from, way.to))) lines.push(follow(from, way));
  for (const [from, on] of ways) if (!done.has(key(from, on[0].to))) lines.push(follow(from, on[0]));
  return lines;
}
/** One of those lines with straight sides. A closed one is cut at the two points that are farthest apart. */
export function straight(points, tolerance) {
  if (points[0].join() !== points.at(-1).join()) return simplify(points, tolerance);
  const ring = points.slice(0, -1), far = p => ring.reduce((best, q, i) => { const d = Math.hypot(q[0] - p[0], q[1] - p[1]); return d > best[0] ? [d, i] : best; }, [-1, 0])[1];
  const a = far(ring[0]), turned = [...ring.slice(a), ...ring.slice(0, a)], b = turned.reduce((best, q, i) => { const d = Math.hypot(q[0] - turned[0][0], q[1] - turned[0][1]); return d > best[0] ? [d, i] : best; }, [-1, 0])[1];
  return [...simplify(turned.slice(0, b + 1), tolerance).slice(0, -1), ...simplify([...turned.slice(b), turned[0]], tolerance)];
}
export const area = ring => Math.abs(ring.reduce((sum, a, i) => { const b = ring[(i + 1) % ring.length]; return sum + a[0] * b[1] - b[0] * a[1]; }, 0)) / 2;
/** The convex outline round points. */
export function hull(points) {
  const p = [...points].sort((a, b) => a[0] - b[0] || a[1] - b[1]), turn = (o, a, b) => (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
  const half = list => { const out = []; for (const q of list) { while (out.length > 1 && turn(out.at(-2), out.at(-1), q) <= 0) out.pop(); out.push(q); } return out.slice(0, -1); };
  return [...half(p), ...half(p.reverse())];
}
