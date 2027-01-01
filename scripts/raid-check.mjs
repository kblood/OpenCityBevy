// What a laundry raid play must show in its log, checked after the play ends (smoke.mjs runs it on every laundry-bag-5-raid play).
//
//   node scripts/raid-check.mjs <play.log>
//
// Every car the raid sends must be handed to the police with its officers, and then be gone: "handed to the police" (with the seated and
// dead counts) and "a police car is taken back ... Leave" from oc-police. Seated and dead are reported as separate numbers; dead is not judged.

import { readFileSync } from 'node:fs';

export function raidVerdict(raw) {
  // The game's console colours are not part of what it says.
  const text = raw.replace(/\x1b\[[0-9;]*m/g, '');
  const cars = new Set([...text.matchAll(/raid \S+: car (\d+) comes from/g)].map(m => m[1]));
  // Each hand-over: "car N handed to the police with its officers (seated S, dead D)".
  const handed = [...text.matchAll(/car (?:\d+ )?handed to the police with its officers \(seated (\d+), dead (\d+)\)/g)];
  const seated = handed.reduce((n, m) => n + Number(m[1]), 0);
  const dead = handed.reduce((n, m) => n + Number(m[2]), 0);
  const left = cars.size - handed.length;
  // oc-police takes a handed-over car back once it is gone (see units.rs): "a police car is taken back ... Leave".
  const away = [...text.matchAll(/a police car is taken back at [^\n]*: Leave/g)].length;
  const checks = [
    { name: 'cars sent', ok: cars.size >= 2, detail: `${cars.size} car${cars.size === 1 ? '' : 's'} came from the street` },
    { name: 'officers seated', ok: handed.length > 0 && seated > 0, detail: `${seated} officers seated at hand-over` },
    { name: 'officers dead', ok: true, detail: `${dead} officers dead at hand-over (not judged)` },
    { name: 'left behind', ok: left === 0, detail: `${left} of ${cars.size} cars not handed to the police` },
    { name: 'away', ok: away >= cars.size, detail: `${away} of ${cars.size} handed-over cars taken back (gone)` },
  ];
  return { ok: checks.every(c => c.ok), checks };
}

if (process.argv[1]?.endsWith('raid-check.mjs')) {
  const log = process.argv[2];
  if (!log) { console.error('usage: node scripts/raid-check.mjs <play.log>'); process.exit(2); }
  const verdict = raidVerdict(readFileSync(log, 'utf8'));
  for (const c of verdict.checks) console.log(`${c.ok ? 'ok  ' : 'FAIL'} ${c.name}: ${c.detail}`);
  console.log(`raid-check: ${verdict.ok ? 'PASS' : 'FAIL'}`);
  process.exit(verdict.ok ? 0 : 1);
}
