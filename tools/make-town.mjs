#!/usr/bin/env node
// Builds the town on the far side of the bay with OpenCity's own generator, on a smaller frame and another seed, and
// writes it to towns/<name>/ in the city's format (opencity.city-export.v1), already standing where it belongs.
// tools/join-towns.mjs puts it and the first city together. Only needed again when the numbers below change.
//
//   node tools/make-town.mjs <folder with the pinned OpenCity, installed>     (tools/fetch-assets.mjs makes one in .cache/)
import { mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const ROOT = resolve(fileURLToPath(new URL('../', import.meta.url)));
const from = process.argv[2] && resolve(process.argv[2]);
if (!from) { console.error('make-town: which folder has OpenCity?'); process.exit(2); }

// Whole tiles of 192 m, so that the grids of both towns are one.
const NAME = 'larkhaven', MARK = 'lh.', TILE = 192, RIGHT = 12, DOWN = 0, SEED = 2611, REACH = 384;
// Metres along x and z of each quarter; the arterials cross in the middle. A whole number of blocks fits each side, or
// else the streets would not meet the arterials.
const SIZES = { downtown: [312, 360], midrise: [365, 330], corridor: [296, 318], suburb: [262, 372] };
// The quarters as people call them. The kind of quarter stays its id.
const NAMES = { downtown: 'Harrow Point', midrise: 'Saltmarket', corridor: 'Gannet Road', suburb: 'Larkfield' };
// Of the generator's stations; the first city has the others.
const STATIONS = ['police-central', 'rescue-corridor'];

// The exporter knows only the one city. Copies of it and of the generator, beside theirs for as long as this runs, ask
// for our frame, on dry land, with our stations and without the shops that the first city's economy is built around.
const copies = [];
function copy(file, to, changes) {
  let text = readFileSync(join(from, file), 'utf8');
  for (const [was, is] of changes) {
    if (text.split(was).length !== 2) throw new Error(`${file} has changed: it does not have "${was}" once`);
    text = text.replace(was, is);
  }
  writeFileSync(join(from, to), text);
  copies.push(join(from, to));
  return pathToFileURL(join(from, to)).href;
}
const { REAL_FRAME } = await import(pathToFileURL(join(from, 'src/game/city/real-city.js')).href);
globalThis.TOWN_FRAME = { arterialReach: REACH, districts: REAL_FRAME.districts.map(d => {
  const [w, h] = SIZES[d.id], i = d.inset;
  const [x0, x1] = d.sx > 0 ? [i, i + w] : [-i - w, -i], [z0, z1] = d.sz > 0 ? [i, i + h] : [-i - h, -i];
  return { ...d, size: [w, h], polygon: [[x0, z0], [x1, z0], [x1, z1], [x0, z1]], near: { x: d.sx > 0 ? x0 : x1, z: d.sz > 0 ? z0 : z1 } };
}) };
copy('src/game/city/real-city.js', 'src/game/city/town-city.js', [
  ['for (const entry of STATION_PLAN)', `for (const entry of STATION_PLAN.filter(s => ${JSON.stringify(STATIONS)}.includes(s.id)))`],
  ["[`downtown.${ordered[0].id}`, 'plaza'], [`downtown.${ordered[1].id}`, 'high-street'], [`downtown.${ordered[2].id}`, 'service']", "[`downtown.${ordered[0].id}`, 'high-street']"],
  ['if (buildings) city.anchors = buildAnchors(city);', 'city.anchors = {};'],
]);
const ours = copy('tools/city-export.mjs', 'tools/town-export.mjs', [
  ["load('src/game/city/real-city.js')", "load('src/game/city/town-city.js')"],
  ['generateRealCity({ seed })', 'generateRealCity({ seed, frame: globalThis.TOWN_FRAME, water: false })'],
]);
let files, lock, SECTIONS;
try {
  const exporter = await import(ours);
  SECTIONS = exporter.SECTIONS;
  ({ files, lock } = await exporter.buildExport({ seed: SEED }));
} finally {
  copies.forEach(f => rmSync(f));
}

const dx = RIGHT * TILE, dz = DOWN * TILE;
const round = v => Math.round(v * 1000) / 1000;
const id = s => (typeof s === 'string' ? MARK + s : s);
const tile = k => { const [i, j] = k.split('_').map(Number); return `${i + RIGHT}_${j + DOWN}`; };
const point = p => (Array.isArray(p) ? (p.length === 3 ? [round(p[0] + dx), p[1], round(p[2] + dz)] : [round(p[0] + dx), round(p[1] + dz)]) : { ...p, x: round(p.x + dx), z: round(p.z + dz) });
const bounds = b => ({ minX: b.minX + dx, minZ: b.minZ + dz, maxX: b.maxX + dx, maxZ: b.maxZ + dz });
const read = f => JSON.parse(files.get(f));
const out = new Map(), save = (f, v) => out.set(f, `${JSON.stringify(v)}\n`);
/** Moves the named fields of a record; the rest stays. */
const move = (o, { ids = [], lists = [], points = [], paths = [] }) => {
  const n = { ...o };
  for (const k of ids) if (k in n) n[k] = id(n[k]);
  for (const k of lists) if (n[k]) n[k] = n[k].map(id);
  for (const k of points) if (n[k]) n[k] = point(n[k]);
  for (const k of paths) if (n[k]) n[k] = n[k].map(point);
  if ('x' in n && 'z' in n) Object.assign(n, point({ x: n.x, z: n.z }));
  if (n.tile) n.tile = tile(n.tile);
  return n;
};

const g = read('graph.json');
save('graph.json', {
  schema: g.schema,
  lanes: g.lanes.map(l => move(l, { ids: ['id', 'from', 'to', 'link', 'street', 'junction', 'intersection'], points: ['control'], paths: ['path'] })),
  nodes: g.nodes.map(n => move(n, { ids: ['id', 'intersection'] })),
  intersections: g.intersections.map(n => move(n, { ids: ['id'], lists: ['incoming', 'outgoing'] })),
  links: g.links.map(l => move(l, { ids: ['id', 'street', 'from', 'to'], lists: ['lanes'], paths: ['line'] })),
  walk: { nodes: g.walk.nodes.map(n => move(n, { ids: ['id', 'junction', 'intersection'] })),
    edges: g.walk.edges.map(e => move(e, { ids: ['id', 'link', 'a', 'b', 'junction', 'intersection'], paths: ['points'] })) },
  sidewalks: g.sidewalks.map(w => move(w, { ids: ['id', 'link'], paths: ['points'] })),
  parking: g.parking.map(p => move(p, { ids: ['id', 'link', 'street', 'lane'], points: ['from', 'to'], paths: ['points'] })),
});

const l = read('layout.json');
const rect = r => [r[0] + dx, r[1] + dz, r[2] + dx, r[3] + dz].map(round);
save('layout.json', {
  schema: l.schema, seed: SEED, bounds: bounds(l.bounds),
  districts: l.districts.map(d => ({ ...d, name: NAMES[d.id], polygon: d.polygon.map(point) })),
  streets: l.streets.map(s => move(s, { ids: ['id'], paths: ['line'] })),
  roadSurfaces: l.roadSurfaces.map(rect), alleys: l.alleys.map(a => ({ id: id(a.id), rect: rect(a.rect) })),
  tiles: l.tiles.map(t => ({ ...t, key: tile(t.key), i: t.i + RIGHT, j: t.j + DOWN, cell: undefined, bounds: bounds(t.bounds) })),
});

for (const { key } of l.tiles) {
  const t = read(`tiles/${key}.json`), data = Buffer.from(files.get(`tiles/${key}.bin`)), to = tile(key);
  const [mx, mz] = [['x', 'x0', 'x1'], ['z', 'z0', 'z1']];
  for (const [name, fields] of Object.entries(SECTIONS)) {
    const { offset, count, stride } = t.binary.sections[name];
    for (let r = 0; r < count; r++) fields.forEach((f, i) => {
      const by = mx.includes(f) ? dx : mz.includes(f) ? dz : 0, at = offset + r * stride + i * 8;
      if (by) data.writeDoubleLE(round(data.readDoubleLE(at) + by), at);
    });
  }
  out.set(`tiles/${to}.bin`, data);
  save(`tiles/${to}.json`, { schema: t.schema, key: to, bounds: bounds(t.bounds), binary: { ...t.binary, file: `${to}.bin`, sha256: undefined },
    strings: t.strings, sites: t.sites.map(s => ({ id: id(s.id), archetype: s.archetype, name: s.name })),
    props: t.props.map(p => move(p, { ids: ['id'] })),
    lamps: t.lamps.map(p => move(p, { ids: ['id'], points: ['bulb'] })),
    signalPoles: t.signalPoles.map(p => move(p, { ids: ['id', 'intersection'] })) });
}

const dir = join(ROOT, 'towns', NAME);
rmSync(dir, { recursive: true, force: true });
for (const [f, data] of out) { mkdirSync(dirname(join(dir, f)), { recursive: true }); writeFileSync(join(dir, f), data); }
const bytes = [...out.values()].reduce((n, d) => n + Buffer.byteLength(d), 0);
console.log(`make-town: ${NAME}: ${out.size} files, ${(bytes / 1e6).toFixed(1)} MB; ${JSON.stringify(lock.counts)}`);
