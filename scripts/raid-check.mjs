// What a laundry raid play must show in its log, checked after the play ends (smoke.mjs runs it on every laundry-bag-5-raid play).
//
//   node scripts/raid-check.mjs <play.log>
//
// Every car the raid sends must leave: each car that comes from the street ("car N comes from") must have a "Parked -> Leaving" line
// with both officers seated, and a "car N and its officers are away" line. Nothing else is judged here: a car that the police take
// back on their own (no laundry line) shows up as a missing departure.

import { readFileSync } from 'node:fs';

export function raidVerdict(raw) {
  // The game's console colours are not part of what it says.
  const text = raw.replace(/\x1b\[[0-9;]*m/g, '');
  const cars = new Set([...text.matchAll(/raid \S+: car (\d+) comes from/g)].map(m => m[1]));
  const leaving = [...text.matchAll(/car (?:\d+ )?Parked -> Leaving \(officers at [^\n]*/g)].map(m => m[0]);
  const away = [...text.matchAll(/car (?:\d+ )?and its officers are away/g)].length;
  const seated = leaving.filter(line => /seated true and true/.test(line)).length;
  const checks = [
    { name: 'cars sent', ok: cars.size >= 2, detail: `${cars.size} car${cars.size === 1 ? '' : 's'} came from the street` },
    { name: 'every car left', ok: leaving.length === cars.size, detail: `${leaving.length} of ${cars.size} cars went Parked -> Leaving` },
    { name: 'officers seated when they left', ok: seated === leaving.length && leaving.length > 0, detail: `${seated} of ${leaving.length} departures with both officers seated` },
    { name: 'every car and its officers away', ok: away === cars.size, detail: `${away} of ${cars.size} cars and their officers are away` },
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
