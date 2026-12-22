#!/usr/bin/env node
// Runs the game's smoke test: no window, a fixed route played through real key messages, pictures and smoke.json.
//
//   node scripts/smoke.mjs [--exe <OpenCityBevy.exe>] [--out <dir>] [--size 1920x1080] [--limit <seconds>] [--play <script>]
//
// Then it plays scripts/water.play (a bathe, a dive and four boats), scripts/water-seats.play (who sits where in each boat),
// scripts/play/tower.txt (Sawgrass Tower, its roof and the big map), scripts/play/bay.txt (the police boats),
// scripts/play/block.txt (the army's roadblock) and scripts/play/plane.txt (up from the airfield and out with the parachute) side by side, and measures the
// frame time over the bay (scripts/water-speed.play), among an army at five stars (scripts/play/army-speed.txt) and high over the
// city (tests/play/flight-speed.txt), one after another: pictures in <dir>/<name>, what happened in <name>.log.
// With --play <script> it plays that script instead (src/play.rs), and play.log beside the pictures holds what happened.
// Without --exe it takes the release build from cargo's target folder. Exit 0 only when every check passed.
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, openSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { cpus } from 'node:os';
import { basename, dirname, extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
const option = (name, otherwise) => { const i = args.indexOf(name); return i >= 0 ? args[i + 1] : otherwise; };
const program = process.platform === 'win32' ? 'OpenCityBevy.exe' : 'OpenCityBevy';
const exe = resolve(option('--exe', join(process.env.CARGO_TARGET_DIR ?? join(root, 'target'), 'release', program)));
const out = resolve(option('--out', join(root, 'test-results', 'smoke')));
const script = option('--play');
const limit = Number(option('--limit', script ? '900' : '300'));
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
const started = Date.now();
const child = spawn(exe, [...(script ? ['--play', resolve(script), '--draw'] : ['--smoke']), '--out', out, '--limit', String(limit), '--size', option('--size', '1920x1080')], {
  cwd: own ? dirname(exe) : root, env, windowsHide: true, stdio: ['ignore', script ? 'pipe' : 'inherit', 'inherit'],
});
let told = '';
// What the engine complained about in the route and in every script. The game goes on after it; the smoke fails.
const faults = [];
child.stdout?.on('data', data => { told += data; process.stdout.write(data); });
const stop = (game, seconds) => setTimeout(() => { console.error('smoke: over the hard time limit, stopping the game'); game.kill(); }, seconds * 1000);
const timer = stop(child, limit + 40);
// Throwaway: the wilds' script beside all the rest.
const wilds = script ? null : play('play/wilds.txt', 760);
child.on('error', e => { console.error(`smoke: ${e.message}`); process.exit(2); });
child.on('close', code => {
  clearTimeout(timer);
  if (script) {
    // The same report as the smoke's, with one check: the script's own verdict.
    const [last = `no verdict, exit ${code}`] = told.match(/^play: .*steps failed.*$/m) ?? [];
    const ok = code === 0;
    mkdirSync(out, { recursive: true });
    writeFileSync(join(out, 'play.log'), told);
    writeFileSync(report, JSON.stringify({ checks: [{ name: 'script', ok, detail: last }], pass: ok, gpu: null, seconds: (Date.now() - started) / 1000 }));
  }
  if (!existsSync(report)) { console.error(`smoke: the game ended with ${code} and no report`); process.exit(code || 1); }
  const r = JSON.parse(readFileSync(report, 'utf8'));
  for (const { times, text } of r.engineFaults ?? []) faults.push(`route: ${times} times: ${text}`);
  const after = ticks();
  r.pcBusyPercent = Math.round(100 * (1 - (after[0] - before[0]) / (after[1] - before[1])));
  writeFileSync(report, `${JSON.stringify(r, null, 1)}\n`);
  for (const c of r.checks) console.log(`${c.ok ? 'ok  ' : 'FAIL'} ${c.name}: ${c.detail}`);
  console.log(`smoke: ${r.pass ? 'PASS' : 'FAIL'} on ${r.gpu?.name} in ${r.seconds.toFixed(0)} s, PC ${r.pcBusyPercent} % busy, exit ${code}`);
  further(r.pass && code === 0 ? 0 : code || 1);
});

// The scripts that only look at things run side by side; those that measure the frame time run one at a time, after them.
async function further(result) {
  if (own || script) process.exit(result);
  const looked = await Promise.all(['water.play', 'water-seats.play', 'play/tower.txt', 'play/bay.txt', 'play/block.txt', 'play/plane.txt', 'play/estate.txt', 'play/dive.txt'].map(file => play(file, 420)));
  for (const file of ['water-speed.play', 'play/army-speed.txt', '../tests/play/flight-speed.txt']) looked.push(await play(file, 240));
  looked.push(await wilds);
  for (const fault of faults) console.error(`FAIL engine fault in ${fault}`);
  if (faults.length) writeFileSync(report, `${JSON.stringify({ ...JSON.parse(readFileSync(report, 'utf8')), pass: false, faultsOfAll: faults }, null, 1)}\n`);
  console.log(`smoke: ${faults.length} engine faults in the route and the scripts`);
  process.exit(result || (faults.length ? 1 : 0) || looked.find(code => code !== 0) || 0);
}

function play(file, limit) {
  const name = basename(file, extname(file));
  const [dir, log] = [join(out, name), join(out, `${name}.log`)];
  mkdirSync(dir, { recursive: true });
  const told = openSync(log, 'w');
  const game = spawn(exe, ['--play', join(root, 'scripts', file), '--draw', '--out', dir, '--limit', String(limit), '--size', option('--size', '1920x1080')], {
    cwd: root, env, windowsHide: true, stdio: ['ignore', told, told],
  });
  const timer = stop(game, limit + 40);
  return new Promise(done => {
    game.on('error', e => { console.error(`smoke: ${e.message}`); process.exit(2); });
    game.on('exit', code => {
      clearTimeout(timer);
      for (const line of readFileSync(log, 'utf8').split('\n')) if (/^ERROR|^ENGINE FAULT|FAILED|FRAMES|SLOW|^play:|panicked/.test(line)) console.log(`smoke: ${name} ${line.trim()}`);
      for (const [, fault] of readFileSync(log, 'utf8').matchAll(/^ENGINE FAULT (.*)$/gm)) faults.push(`${name}: ${fault.trim()}`);
      console.log(`smoke: ${name} ${code === 0 ? 'PASS' : 'FAIL'}, exit ${code}`);
      done(code ?? 1);
    });
  });
}
