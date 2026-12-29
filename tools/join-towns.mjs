#!/usr/bin/env node
// Puts the first city and the towns of towns/ together into one export, which every system then reads as one city.
// The first city's own numbers come first and stay as they are; a town adds its tiles, streets, lanes and pavements.
//
//   node tools/join-towns.mjs                      assets/imported/city-export and towns/* into assets/city
//   node tools/join-towns.mjs --city <dir> --out <dir>
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(fileURLToPath(new URL('../', import.meta.url)));
const option = name => { const i = process.argv.indexOf(name); return i >= 0 ? resolve(process.argv[i + 1]) : undefined; };
const city = option('--city') ?? join(ROOT, 'assets/imported/city-export'), out = option('--out') ?? join(ROOT, 'assets/city');
if (!existsSync(join(city, 'layout.json'))) { console.error('join-towns: the city is missing: node tools/fetch-assets.mjs'); process.exit(1); }
const towns = readdirSync(join(ROOT, 'towns')).map(t => join(ROOT, 'towns', t)).filter(t => existsSync(join(t, 'layout.json')));
const read = (dir, f) => JSON.parse(readFileSync(join(dir, f), 'utf8'));

/** Adds lists to lists of the same name, also one level down; what only the first has stays. No name may come twice. */
function add(to, from, lists, where) {
  for (const name of lists) {
    const seen = new Set(to[name].map(o => o.id ?? o.key).filter(Boolean));
    for (const o of from[name]) if (name !== 'districts' && seen.has(o.id ?? o.key)) throw new Error(`${where}: ${name} has ${o.id ?? o.key} twice`);
    to[name].push(...from[name]);
  }
}

const graph = read(city, 'graph.json'), layout = read(city, 'layout.json');
rmSync(out, { recursive: true, force: true });
mkdirSync(join(out, 'tiles'), { recursive: true });
for (const dir of [city, ...towns]) {
  for (const f of readdirSync(join(dir, 'tiles'))) {
    if (existsSync(join(out, 'tiles', f))) throw new Error(`${dir}: tile ${f} is already taken`);
    copyFileSync(join(dir, 'tiles', f), join(out, 'tiles', f));
  }
  if (dir === city) continue;
  const [g, l] = [read(dir, 'graph.json'), read(dir, 'layout.json')];
  for (const o of [g, l]) if (o.schema !== graph.schema) throw new Error(`${dir}: ${o.schema}, expected ${graph.schema}`);
  add(graph, g, ['lanes', 'nodes', 'intersections', 'links', 'sidewalks', 'parking'], dir);
  add(graph.walk, g.walk, ['nodes', 'edges'], dir);
  add(layout, l, ['districts', 'streets', 'roadSurfaces', 'alleys', 'tiles'], dir);
}
writeFileSync(join(out, 'graph.json'), `${JSON.stringify(graph)}\n`);
writeFileSync(join(out, 'layout.json'), `${JSON.stringify(layout)}\n`);
for (const f of ['anchors.json', 'city.lock.json', 'PROVENANCE.md']) if (existsSync(join(city, f))) copyFileSync(join(city, f), join(out, f));
console.log(`join-towns: ${towns.length + 1} towns, ${layout.tiles.length} tiles, ${graph.lanes.length} lanes in ${out}`);
