// A small GLB reader: world-space triangles with their node and material names. No extensions beyond core geometry.
import { readFileSync } from 'node:fs';

const COMPONENTS = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT4: 16 };
const READ = { 5121: ['getUint8', 1], 5123: ['getUint16', 2], 5125: ['getUint32', 4], 5126: ['getFloat32', 4] };

function multiply(a, b) {
  const out = new Array(16).fill(0);
  for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) for (let k = 0; k < 4; k++) out[c * 4 + r] += a[k * 4 + r] * b[c * 4 + k];
  return out;
}

function local(node) {
  if (node.matrix) return node.matrix;
  const [x, y, z, w] = node.rotation ?? [0, 0, 0, 1], [sx, sy, sz] = node.scale ?? [1, 1, 1], [tx, ty, tz] = node.translation ?? [0, 0, 0];
  return [
    (1 - 2 * (y * y + z * z)) * sx, 2 * (x * y + z * w) * sx, 2 * (x * z - y * w) * sx, 0,
    2 * (x * y - z * w) * sy, (1 - 2 * (x * x + z * z)) * sy, 2 * (y * z + x * w) * sy, 0,
    2 * (x * z + y * w) * sz, 2 * (y * z - x * w) * sz, (1 - 2 * (x * x + y * y)) * sz, 0,
    tx, ty, tz, 1];
}

/** { triangles: [{ p: [[x,y,z] x3], material, path }], nodes: Map(name -> world position) } */
export function readGlb(file) {
  const bytes = readFileSync(file);
  if (bytes.readUInt32LE(0) !== 0x46546c67) throw new Error(`${file} is not a GLB`);
  const jsonLength = bytes.readUInt32LE(12);
  const doc = JSON.parse(bytes.subarray(20, 20 + jsonLength).toString('utf8'));
  const bin = bytes.subarray(20 + jsonLength + 8);
  const view = new DataView(bin.buffer, bin.byteOffset, bin.byteLength);
  const accessor = index => {
    const a = doc.accessors[index], v = doc.bufferViews[a.bufferView], n = COMPONENTS[a.type], [method, size] = READ[a.componentType];
    const stride = v.byteStride ?? n * size, start = (v.byteOffset ?? 0) + (a.byteOffset ?? 0);
    return Array.from({ length: a.count }, (_, i) => Array.from({ length: n }, (_, k) => view[method](start + i * stride + k * size, true)));
  };
  const triangles = [], nodes = new Map();
  const visit = (index, parent, path) => {
    const node = doc.nodes[index], m = multiply(parent, local(node)), here = `${path}/${node.name ?? index}`;
    nodes.set(node.name, [m[12], m[13], m[14]]);
    if (node.mesh !== undefined) for (const primitive of doc.meshes[node.mesh].primitives) {
      if ((primitive.mode ?? 4) !== 4) continue;
      const points = accessor(primitive.attributes.POSITION).map(([x, y, z]) => [0, 1, 2].map(r => m[r] * x + m[4 + r] * y + m[8 + r] * z + m[12 + r]));
      const order = primitive.indices === undefined ? points.map((_, i) => i) : accessor(primitive.indices).map(v => v[0]);
      const material = doc.materials?.[primitive.material]?.name ?? '';
      for (let i = 0; i + 2 < order.length; i += 3) triangles.push({ p: [points[order[i]], points[order[i + 1]], points[order[i + 2]]], material, path: here });
    }
    for (const child of node.children ?? []) visit(child, m, here);
  };
  const identity = [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1];
  for (const root of doc.scenes[doc.scene ?? 0].nodes) visit(root, identity, '');
  return { triangles, nodes };
}
