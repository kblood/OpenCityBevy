// Where the workshop puts a bought plate on a car that has one painted on its skin already.
import { CLASS } from './car-picture.mjs';
import { SIZE } from './skin.mjs';

/** The height at which a plate of the workshop covers the one that is drawn at an end, as near to its middle as the body holds it
 *  (`plate_place` in crates/oc-workshop/src/shape.rs), or null when none is drawn. */
export function plateHeight(mesh, pixels, end) {
  const touch = (x, y) => {
    let best = null;
    for (const [a, b, c] of mesh) {
      const area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
      if (Math.abs(area) < 1e-9) continue;
      const u = ((x - a[0]) * (c[1] - a[1]) - (y - a[1]) * (c[0] - a[0])) / area, v = ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])) / area;
      if (u < 0 || v < 0 || u + v > 1) continue;
      const mix = k => a[k] + u * (b[k] - a[k]) + v * (c[k] - a[k]);
      if (!best || mix(2) * end > best[0]) best = [mix(2) * end, (Math.floor(mix(7) * SIZE) * SIZE + Math.floor(mix(6) * SIZE)) * 4];
    }
    return best;
  };
  const drawn = [];
  for (let y = 0.2; y < 1.3; y += 0.005) if ([-0.15, 0, 0.15].every(x => { const t = touch(x, y); return t && CLASS.plate.every((v, k) => Math.abs(v - pixels[t[1] + k]) < 8); })) drawn.push(y);
  if (!drawn.length) return null;
  const middle = (drawn[0] + drawn.at(-1)) / 2;
  for (let off = 0; off < 0.06; off += 0.005) for (const y of [middle + off, middle - off]) {
    const deep = [[0, 0], [-0.26, -0.075], [0.26, -0.075], [-0.26, 0.075], [0.26, 0.075]].map(p => touch(p[0], y + p[1])?.[0] ?? -Infinity);
    if (Math.max(...deep) - Math.min(...deep) < 0.07) return +y.toFixed(3);
  }
  return null;
}
