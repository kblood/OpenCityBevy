#!/usr/bin/env node
// Runs the game's smoke test: no window, a fixed route played through real key messages, pictures and smoke.json.
//
//   node scripts/smoke.mjs [--exe <OpenCityBevy.exe>] [--out <dir>] [--size 1920x1080] [--limit <seconds>]
//
// Then it plays scripts/water.play: a bathe, a dive and four boats, with pictures in <dir>/water and what happened in water.log,
// looks at everybody's seat in the boats (scripts/water-seats.play) and measures the frame time over the bay (scripts/water-speed.play).
// Without --exe it takes the release build from cargo's target folder. Exit 0 only when every check passed.
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, openSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { cpus } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
const option = (name, otherwise) => { const i = args.indexOf(name); return i >= 0 ? args[i + 1] : otherwise; };
const program = process.platform === 'win32' ? 'OpenCityBevy.exe' : 'OpenCityBevy';
const exe = resolve(option('--exe', join(process.env.CARGO_TARGET_DIR ?? join(root, 'target'), 'release', program)));
const out = resolve(option('--out', join(root, 'test-results', 'smoke')));
const limit = Number(option('--limit', '300'));
if (!existsSync(exe)) { console.error(`smoke: ${exe} is missing; build it first (cargo build --release)`); process.exit(2); }

const report = join(out, 'smoke.json');
rmSync(report, { force: true });
// A build in the target folder finds its assets in the source tree; a play folder's program finds its own beside it.
const own = option('--exe') !== undefined;
const env = { ...process.env, ...(own ? {} : { CARGO_MANIFEST_DIR: root }) };
if (own) delete env.CARGO_MANIFEST_DIR;
// How busy the whole PC was, the game included: frame times from a loaded PC say little about the game.
const ticks = () => cpus().reduce((sum, { times: t }) => [sum[0] + t.idle, sum[1] + t.user + t.nice + t.sys + t.irq + t.idle], [0, 0]);
const before = ticks();
const child = spawn(exe, ['--smoke', '--out', out, '--limit', String(limit), '--size', option('--size', '1920x1080')], {
  cwd: own ? dirname(exe) : root, env, windowsHide: true, stdio: ['ignore', 'inherit', 'inherit'],
});
const stop = (game, seconds) => setTimeout(() => { console.error('smoke: over the hard time limit, stopping the game'); game.kill(); }, seconds * 1000);
const timer = stop(child, limit + 40);
child.on('error', e => { console.error(`smoke: ${e.message}`); process.exit(2); });
child.on('exit', code => {
  clearTimeout(timer);
  if (!existsSync(report)) { console.error(`smoke: the game ended with ${code} and no report`); process.exit(code || 1); }
  const r = JSON.parse(readFileSync(report, 'utf8'));
  const after = ticks();
  r.pcBusyPercent = Math.round(100 * (1 - (after[0] - before[0]) / (after[1] - before[1])));
  writeFileSync(report, `${JSON.stringify(r, null, 1)}\n`);
  for (const c of r.checks) console.log(`${c.ok ? 'ok  ' : 'FAIL'} ${c.name}: ${c.detail}`);
  console.log(`smoke: ${r.pass ? 'PASS' : 'FAIL'} on ${r.gpu?.name} in ${r.seconds.toFixed(0)} s, PC ${r.pcBusyPercent} % busy, exit ${code}`);
  bathe(r.pass && code === 0 ? 0 : code || 1);
});

function bathe(result, names = ['water', 'water-seats', 'water-speed', 'water-speed-2', 'water-speed-3']) {
  const [name, ...rest] = names;
  if (own || !name) process.exit(result);
  const [dir, log] = [join(out, 'water'), join(out, `${name}.log`)];
  mkdirSync(dir, { recursive: true });
  const file = openSync(log, 'w');
  const game = spawn(exe, ['--play', join(root, 'scripts', `${name.replace(/-\d$/, '')}.play`), '--draw', '--out', dir, '--limit', '240', '--size', option('--size', '1920x1080')], {
    cwd: root, env, windowsHide: true, stdio: ['ignore', file, file],
  });
  const timer = stop(game, 280);
  game.on('error', e => { console.error(`smoke: ${e.message}`); process.exit(2); });
  game.on('exit', code => {
    clearTimeout(timer);
    for (const line of readFileSync(log, 'utf8').split('\n')) if (/^ERROR|FAILED|FRAMES|SLOW|^play:|panicked/.test(line)) console.log(`smoke: ${name} ${line.trim()}`);
    console.log(`smoke: ${name} ${code === 0 ? 'PASS' : 'FAIL'}, exit ${code}`);
    bathe(result || (code ?? 1), rest);
  });
}
