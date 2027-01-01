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
  // The laundry hand-over: "car N handed to the police with its officers (seated S, dead D)".
  const handed = [...text.matchAll(/car (?:\d+ )?handed to the police with its officers \(seated (\d+), dead (\d+)\)/g)];
  const seated = handed.reduce((n, m) => n + Number(m[1]), 0);
  const dead = handed.reduce((n, m) => n + Number(m[2]), 0);
  // oc-police's unit for each hand-over: "police take over the car U at x,y with 2 officers".
  const units = [...text.matchAll(/police take over the car (\d+) at ([-\d.]+),([-\d.]+) with/g)].map(m => ({ n: m[1], at: `${m[2]},${m[3]}` }));
  // What became of each unit: gone ("taken back"), or 60 m from its hand-over with its crew seated.
  const cars_ = units.map(u => {
    const gone = [...text.matchAll(new RegExp(`police car ${u.n} is taken back at [^\\n]*`, 'g'))].map(m => m[0]);
    const moved = [...text.matchAll(new RegExp(`police car ${u.n} has come 60 m from its hand-over at [^\\n]*`, 'g'))].map(m => m[0]);
    const patrol = [...text.matchAll(new RegExp(`police car ${u.n} goes back on patrol[^\\n]*`, 'g'))].map(m => m[0]);
    let what = 'stays';
    if (gone.length) what = `gone (${gone[0].replace(/^police car \d+ is taken back at /, 'taken back at ')})`;
    else if (moved.length) what = `moved 60 m (${moved[0].replace(/^.*now at /, 'now at ')})`;
    // How far it drove in its first 20 s after the hand-over (oc-police logs it once, see units.rs).
    const first = [...text.matchAll(new RegExp(`police car ${u.n} has gone (\\d+) m in its first 20 s`, 'g'))].map(m => Number(m[1]));
    return { n: u.n, away: gone.length > 0 || moved.length > 0, what, patrol: patrol.length > 0, first: first[0] ?? null };
  });
  // A car the raid gave up (its crew never got back in) is removed by the raid itself, out of sight: it is gone, and named so.
  const given = [...text.matchAll(/raid \S+: car (\d+) with its crew gone, out of sight/g)].length;
  const away = cars_.filter(c => c.away).length + given;
  const checks = [
    { name: 'cars sent', ok: cars.size >= 2, detail: `${cars.size} car${cars.size === 1 ? '' : 's'} came from the street` },
    { name: 'officers seated', ok: handed.length > 0 && seated > 0, detail: `${seated} officers seated at hand-over` },
    { name: 'officers dead', ok: true, detail: `${dead} officers dead at hand-over (not judged)` },
    { name: 'left behind', ok: handed.length + given === cars.size, detail: `${cars.size - handed.length - given} of ${cars.size} cars neither handed to the police nor given up` },
    { name: 'given up', ok: true, detail: `${given} car${given === 1 ? '' : 's'} given up by the raid (crew never in), removed out of sight` },
    ...cars_.map(c => ({ name: `police car ${c.n}`, ok: c.away, detail: `${c.what}${c.patrol ? ', back on patrol first' : ''}; first 20 s: ${c.first === null ? 'not logged' : c.first + ' m'}` })),
    { name: 'away', ok: away >= cars.size && cars.size > 0, detail: `${away} of ${cars.size} cars away (${cars_.filter(c => c.away).length} police, ${given} raid)` },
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
