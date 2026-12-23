// The arch over a wheel in a side that is made of boxes.

/** Fills the two corners of the square opening from z0 to z1 round the wheel at `axle`, on both sides of the car at `x`, so that what is
 *  left open has the six corners of the other arches: at the foot, at the knee and on top. */
export function between(mesh, radius, axle, x, [z0, z1], low, top, swatch) {
  for (const [edge, end] of [[z0, -1], [z1, 1]]) {
    const at = (o, y) => [axle + end * radius * o, y], round = [[edge, low], [edge, top], at(0.5, top), at(0.98, radius * 1.62), at(1.17, low)];
    for (const side of [1, -1]) for (let i = 1; i + 1 < round.length; i++) {
      const f = [round[0], round[i], round[i + 1]].map(([z, y]) => [x * side, y, z]);
      mesh.face(side * end > 0 ? f.reverse() : f, swatch);
    }
  }
}
