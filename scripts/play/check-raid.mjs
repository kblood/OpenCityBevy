// Checks a raid play's log (the smoke's .log file, run with RUST_LOG including oc_laundry=info,
// opencity_bevy::join::laundry_runs=info and oc_police=info). Fails unless the raid ran in order.
// Usage: node scripts/play/check-raid.mjs <log> [front]
import { readFileSync } from 'node:fs';

const [, , logPath, front = 'liquor-1'] = process.argv;
if (!logPath) { console.error('usage: check-raid.mjs <log> [front]'); process.exit(2); }
const lines = readFileSync(logPath, 'utf8').replace(/\x1b\[[0-9;]*m/g, '').split(/\r?\n/);
const at = (l) => Date.parse(l.slice(0, 27)); // ISO stamp at the start of each tracing line

const need = [
  ['begins (Arrive)', `laundry: raid at ${front}, stage Arrive`],
  ['officers go in (GoIn)', `laundry: raid at ${front}, stage GoIn`],
  ['search (Search)', `laundry: raid at ${front}, stage Search`],
  ['out with the books (CarryOut)', `laundry: raid at ${front}, stage CarryOut`],
  ['crew back in the cars', `raid ${front}: crew back in the cars`],
  ['cars leave (Leave)', `laundry: raid at ${front}, stage Leave`],
  ['car 0 handed to the police', `raid ${front}: car 0 handed to the police`],
  ['car 1 handed to the police', `raid ${front}: car 1 handed to the police`],
  ['a police car moves off', 'police car \\d+ moves off'],
  ['a police car 60 m away', 'has come 60 m from its hand-over'],
];
const find = (pattern, from = 0) => {
  const re = new RegExp(pattern);
  for (let i = from; i < lines.length; i++) if (re.test(lines[i])) return i;
  return -1;
};
let failed = [];
const found = {};
let cursor = 0;
for (const [label, pattern] of need) {
  const i = find(pattern, cursor);
  if (i < 0) failed.push(label); else { found[label] = i; cursor = i; }
}
const stamp = (label) => (found[label] === undefined ? '-' : new Date(at(lines[found[label]])).toISOString().slice(11, 23));
const secs = (a, b) => (found[a] === undefined || found[b] === undefined ? '-' : ((at(lines[found[b]]) - at(lines[found[a]])) / 1000).toFixed(1) + ' s');
for (const [label] of need) console.log(`${found[label] === undefined ? 'MISSING' : 'ok     '} ${label.padEnd(30)} ${stamp(label)}`);
console.log(`crew back -> first car moving: ${secs('crew back in the cars', 'a police car moves off')}`);
console.log(`crew back -> 60 m away:         ${secs('crew back in the cars', 'a police car 60 m away')}`);
const stands = lines.filter((l) => /stands still/.test(l));
console.log(`"stands still" lines: ${stands.length}`);
for (const l of stands.slice(0, 12)) console.log('  ' + l.slice(0, 260));
if (failed.length) { console.error(`FAIL raid: missing ${failed.join('; ')}`); process.exit(1); }
console.log('PASS raid: every stage happened in order and the police cars moved off');
