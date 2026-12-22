#!/usr/bin/env node
// Makes our own aircraft from numbers: assets/aircraft/<id>.json, <id>.png and PROVENANCE.md.
//
//   node crates/oc-air/tools/make-aircraft.mjs [--preview <dir>] [--only <id>,<id>]
//
// Shapes are drawn with aircraftkit.mjs, the designs are in helis.mjs and planes.mjs, the pictures come from aircraftview.mjs. Every aircraft goes
// through aircraftcheck.mjs first; when one check fails nothing is written. Four threads share the work.
import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Worker, isMainThread, parentPort, workerData } from 'node:worker_threads';
import { encodePng } from '../../oc-water/tools/boatkit.mjs';
import { SIZE, round } from './aircraftkit.mjs';
import { check, measure } from './aircraftcheck.mjs';
import { holes, lineup, preview } from './aircraftview.mjs';
import { kestrel, osprey } from './helis.mjs';
import { courier, drift, pelican, plover, swift } from './planes.mjs';

const OUT = resolve(dirname(fileURLToPath(import.meta.url)), '../../../assets/aircraft'), MAKE = { kestrel_heli: kestrel, osprey_heli: osprey, plover_plane: plover, swift_stunt: swift, pelican_seaplane: pelican, courier_twin: courier, drift_ultralight: drift };
const build = id => { const c = MAKE[id](); measure(c); return c; };

if (!isMainThread) {
  parentPort.on('message', id => {
    const answer = { id, errors: [], facts: {} };
    try {
      const c = build(id); Object.assign(answer, check(c)); const [share, turn, up] = holes(c); answer.facts.holes = `${(share * 100).toFixed(2)} %`;
      if (share > 0.004) answer.errors.push(`the back of a face shows in ${answer.facts.holes} of the picture at turn ${turn}, height ${up}`);
      if (workerData.dir) preview(workerData.dir, c);
    } catch (e) { answer.errors.push(e.stack); }
    parentPort.postMessage(answer);
  });
} else {
  const args = process.argv.slice(2), option = n => { const i = args.indexOf(n); return i < 0 ? null : args[i + 1]; }, dir = option('--preview'), only = option('--only')?.split(','), ids = Object.keys(MAKE).filter(id => !only || only.includes(id));
  if (dir) mkdirSync(dir, { recursive: true });
  const queue = [...ids], answers = [];
  await Promise.all(Array.from({ length: Math.min(4, ids.length) }, () => new Promise((done, stop) => {
    const w = new Worker(new URL(import.meta.url), { workerData: { dir } }), next = () => { const id = queue.shift(); if (id) w.postMessage(id); else w.terminate().then(done); };
    w.on('message', a => { answers.push(a); next(); }); w.on('error', stop); next();
  })));
  let bad = false;
  for (const id of ids) { const { facts, errors } = answers.find(a => a.id === id); console.log(id, facts); for (const e of errors) { console.error(`  BAD ${e}`); bad = true; } }
  if (bad) { console.error('nothing written'); process.exit(1); }
  const list = ids.map(build); if (dir && list.length > 1) lineup(dir, list);
  mkdirSync(OUT, { recursive: true });
  writeFileSync(join(OUT, 'PROVENANCE.md'), `# Provenance: aircraft

| What | Source | Licence |
| --- | --- | --- |
${Object.keys(MAKE).map(id => `| \`${id}.json\`, \`${id}.png\` | made from numbers by \`crates/oc-air/tools/make-aircraft.mjs\` | MIT, our own work |`).join('\n')}

No outside model, picture, font or name was used. The shapes follow the general build of such aircraft, not one real make; names, numbers and
liveries are ours, and the patrol helicopter carries the word POLICE without any real force's badge or colours. Run the script again to get the same
files; it writes nothing when one of its checks fails.
`);
  for (const { out, skin, parts } of list) {
    const file = { ...out, parts: parts.map(({ name, pen, pivot, axis }) => ({ name, pivot: pivot.map(round), axis: axis.map(round), vertices: pen.triangles.flat() })) };
    writeFileSync(join(OUT, `${out.id}.json`), JSON.stringify(file)); writeFileSync(join(OUT, `${out.id}.png`), encodePng(SIZE, SIZE, skin.data));
  }
}
