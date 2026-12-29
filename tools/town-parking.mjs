#!/usr/bin/env node
// Writes assets/economy/parking-<town>.txt, the places at the kerbs of a town of towns/, from the parking strips of its street graph.
// The lines are those of assets/economy/parking.txt. Only needed again after tools/make-town.mjs.
//
//   node tools/town-parking.mjs [larkhaven]
import { readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(fileURLToPath(new URL('../', import.meta.url)));
const town = process.argv[2] ?? 'larkhaven';
const read = f => JSON.parse(readFileSync(join(ROOT, 'towns', town, f), 'utf8'));
// Metres from car to car, and from the ends of a strip, as in the first city.
const APART = 5.9, END = 5;
// The quarters lie round the middle, where the main streets cross: downtown, midrise, corridor, suburb.
const MIDDLE = [2304, 0];
const quarter = ([x, z]) => (z >= MIDDLE[1] ? (x >= MIDDLE[0] ? 0 : 1) : x < MIDDLE[0] ? 2 : 3);

const lines = [];
for (const { from, to, length } of read('graph.json').parking) {
  const way = [(to[0] - from[0]) / length, (to[1] - from[1]) / length];
  const gaps = Math.floor((length - 2 * END) / APART);
  if (gaps < 0) continue;
  const first = (length - gaps * APART) / 2;
  const yaw = Math.round(Math.atan2(way[0], way[1]) * 1000);
  for (let n = 0; n <= gaps; n++) {
    const at = way.map((w, k) => from[k] + w * (first + n * APART));
    lines.push([...at.map(v => Math.round(v * 100)), yaw, 0, quarter(at)].join(' '));
  }
}
writeFileSync(join(ROOT, 'assets/economy', `parking-${town}.txt`), lines.join('\n') + '\n');
console.log(`town-parking: ${lines.length} places in ${town}`);
