#!/usr/bin/env node
// Builds the town on the far side of the bay with OpenCity's own generator, on a smaller frame and another seed, and
// writes it to towns/<name>/ in the city's format (opencity.city-export.v1), already standing where it belongs.
// tools/join-towns.mjs puts it and the first city together. Only needed again when the numbers below change.
// Beside it go towns/<name>/lots.json, the buildings one can enter and the stations with their places, for whoever writes them
// into the crates, and assets/sky/signs-<name>.json, the letters on its houses.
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
// The seven shops of its high street, in the order of those of the first city's, whose signs they take after.
const STREET = {
  'SLICE CELLAR': 'TIN OVEN PIZZA', 'VOLT & WIRE': 'BREECH & BOLT', 'THREE RINGS PAWN': 'SECOND TIDE PAWN',
  'CASK & CROWN LIQUOR': 'DRY DOCK LIQUOR', 'QUAY CREDIT BANK': 'HARROW SAVINGS BANK', 'MARROW DINER': 'GANNET DINER',
  'GULLET BURGER': 'LOW ROAD BURGER', 'LEDGER HIGH STREET': 'HARROW ROW',
};
// Buildings of a kind are alike, so a sign of one hangs at the same place on the others.
const LETTERED = ['storefront-row', 'gas-station-real', 'supermarket-real', 'apartment-real', 'tower-real', 'parking-garage-real', 'lockup-row-real', 'garage-warehouse'];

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
let files, lock, SECTIONS, town, first;
try {
  const exporter = await import(ours);
  SECTIONS = exporter.SECTIONS;
  ({ files, lock } = await exporter.buildExport({ seed: SEED }));
  const generate = async f => (await import(pathToFileURL(join(from, 'src/game/city', f)).href)).generateRealCity;
  town = (await generate('town-city.js'))({ seed: SEED, frame: globalThis.TOWN_FRAME, water: false });
  first = (await generate('real-city.js'))({});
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

const lotOf = s => ({ archetype: s.archetype, name: s.name, x: s.lot.x, z: s.lot.z, yaw: s.lot.yaw });
const [mine, theirs] = [town.sites, first.sites].map(all => all.map(lotOf));
const placed = mine.filter(l => l.archetype !== 'house-real').map(l => ({ ...l, x: round(l.x + dx), z: round(l.z + dz) }));
const stations = town.policeStations.map(s => ({ archetype: `station-${s.kind}`, name: s.name, x: round(s.door[0] + dx), z: round(s.door[1] + dz), yaw: s.side === 'N' ? Math.PI : 0 }));
writeFileSync(join(dir, 'lots.json'), `[\n${[...placed, ...stations].map(l => `  ${JSON.stringify(l)}`).join(',\n')}\n]\n`);

const near = (all, x, z) => all.reduce((a, b) => (Math.hypot(b.x - x, b.z - z) < Math.hypot(a.x - x, a.z - z) ? b : a));
const signs = JSON.parse(readFileSync(join(ROOT, 'assets/sky/signs.json'), 'utf8'));
const hung = new Map(theirs.map(l => [l, []]));
for (const s of signs.signs) hung.get(near(theirs, s[1], s[3])).push(s);
const letters = [];
for (const lot of mine.filter(l => LETTERED.includes(l.archetype))) {
  const alike = theirs.filter(l => l.archetype === lot.archetype && Math.abs(l.yaw - lot.yaw) < 0.01 && hung.get(l).length);
  // Some have another name over the door than in the layout.
  const named = alike.filter(l => hung.get(l).some(s => s[0].toLowerCase() === l.name.toLowerCase()));
  const like = named.length ? named : alike;
  if (!like.length) { console.warn(`make-town: no signs to go by for ${lot.name}`); continue; }
  // What only one of them has is somebody else's, who stands beside it.
  const at = (l, s) => [s[1] - l.x, s[2], s[3] - l.z];
  const common = (l, s) => like.length === 1 || like.some(o => o !== l && hung.get(o).some(q => at(o, q).every((v, i) => Math.abs(v - at(l, s)[i]) < 0.05)));
  const from = like.reduce((a, b) => (hung.get(b).length > hung.get(a).length ? b : a));
  for (const [text, x, y, z, ...rest] of hung.get(from).filter(s => common(from, s))) {
    const own = STREET[text] ?? (text.toLowerCase() === from.name.toLowerCase() ? lot.name : text);
    letters.push([own, round(x - from.x + lot.x + dx), y, round(z - from.z + lot.z + dz), ...rest]);
  }
}
writeFileSync(join(ROOT, `assets/sky/signs-${NAME}.json`), `{"schema":${JSON.stringify(signs.schema)},"signs":[\n${letters.map(l => JSON.stringify(l)).join(',\n')}\n]}\n`);
const bytes = [...out.values()].reduce((n, d) => n + Buffer.byteLength(d), 0);
console.log(`make-town: ${NAME}: ${out.size} files, ${(bytes / 1e6).toFixed(1)} MB; ${JSON.stringify(lock.counts)}`);
