#!/usr/bin/env node
// ONLY FOR MEASURING, never to be joined: what link-time optimization gives and costs. The farm's step `smoke` runs this.
// OPENCITY_SMOKE_ONLY=keep: builds this variant once more after a touched source, with its time and memory, and keeps the program.
// OPENCITY_SMOKE_ONLY=headless, slow, heavy or heavy-2, or several of them, one a step: plays all kept programs in turn, there and back.
// OPENCITY_SMOKE_ONLY=clear: throws the kept programs away.
import { execFileSync, spawn } from 'node:child_process';
import { chmodSync, copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const out = resolve(process.argv[process.argv.indexOf('--out') + 1]);
const target = process.env.CARGO_TARGET_DIR ?? join(root, 'target');
const kept = join(target, 'lto-kept'), exe = join(target, 'release', 'OpenCityBevy');
const release = /\[profile\.release\]([^[]*)/.exec(readFileSync(join(root, 'Cargo.toml'), 'utf8'))[1];
const variant = [/lto = "(\w+)"/.exec(release)?.[1], /codegen-units = 1/.test(release) && 'one-unit'].filter(Boolean).join('-') || 'today';
mkdirSync(out, { recursive: true });
mkdirSync(kept, { recursive: true });
const env = { ...process.env, CARGO_MANIFEST_DIR: root };
let failed = false;

// All programs below this one, from /proc: their memory together, and the largest of them.
function memory() {
  const all = new Map();
  for (const pid of readdirSync('/proc').filter(name => /^\d+$/.test(name))) {
    try {
      const status = readFileSync(`/proc/${pid}/status`, 'utf8');
      all.set(pid, { name: /Name:\s+(.*)/.exec(status)[1], parent: /PPid:\s+(\d+)/.exec(status)[1], mb: Number(/VmRSS:\s+(\d+)/.exec(status)?.[1] ?? 0) / 1024 });
    } catch { /* it has just ended */ }
  }
  const mine = pid => { for (let p = all.get(pid)?.parent; p && p !== '0'; p = all.get(p)?.parent) if (p === String(process.pid)) return true; return false; };
  const below = [...all].filter(([pid]) => mine(pid)).map(([, p]) => p).sort((a, b) => b.mb - a.mb);
  return { mb: below.reduce((sum, p) => sum + p.mb, 0), largest: below[0] };
}
const run = (argv, { log, seconds, cwd = root, watch = false }) => new Promise(done => {
  const began = Date.now(), peak = { mb: 0, largest: { mb: 0 } };
  let text = '';
  const child = spawn(argv[0], argv.slice(1), { cwd, env, stdio: ['ignore', 'pipe', 'pipe'] });
  const look = watch && setInterval(() => {
    const now = memory();
    peak.mb = Math.max(peak.mb, now.mb);
    if (now.largest?.mb > peak.largest.mb) peak.largest = now.largest;
  }, 250);
  const stop = setTimeout(() => child.kill('SIGKILL'), seconds * 1000);
  for (const stream of [child.stdout, child.stderr]) stream.on('data', data => { text += data; });
  child.on('close', code => {
    clearTimeout(stop);
    if (look) clearInterval(look);
    writeFileSync(join(out, log), text);
    if (code !== 0) { failed = true; console.log(`lto: ${log} ended with ${code}\n${text.slice(-1500)}`); }
    done({ text, seconds: (Date.now() - began) / 1000, peak });
  });
});

async function keep() {
  for (const file of ['src/main.rs', 'src/lib.rs']) if (existsSync(join(root, file))) utimesSync(join(root, file), new Date(), new Date());
  const { seconds, peak } = await run(['cargo', 'build', '--release', '--locked'], { log: `rebuild-${variant}.log`, seconds: 800, watch: true });
  const to = join(kept, variant);
  rmSync(to, { force: true });
  if (failed) return;
  copyFileSync(exe, to);
  chmodSync(to, 0o755);
  console.log(`lto: ${variant}: a build after a change ${seconds.toFixed(1)} s, ${peak.mb.toFixed(0)} MB at most, ${peak.largest.name} ${peak.largest.mb.toFixed(0)} MB; the program ${(statSync(to).size / 1048576).toFixed(1)} MB`);
}

// The report without what tells of time: that has to be the same for every variant.
const TIMES = ['realSeconds', 'timesRealTime', 'coreMs', 'trafficMs', 'peopleMs', 'timeTable'];
const programs = () => ['today', 'thin', 'one-unit', 'fat-one-unit'].filter(name => existsSync(join(kept, name)));
const plans = {
  async headless() {
    for (const [round, seed] of [1, 1, 2, 2, 3, 3].entries()) {
      for (const name of round % 2 ? programs().reverse() : programs()) {
        const file = `headless-${name}-${round}.json`;
        const { text } = await run([join(kept, name), '--headless', '--bot', '--seconds', '120', '--seed', String(seed), '--threads', '1', '--limit', '100', '--out', join(out, file)],
          { log: file.replace('json', 'log'), seconds: 110 });
        if (!existsSync(join(out, file))) { console.log(`lto: no report from ${name}\n${text.slice(-500)}`); continue; }
        const report = JSON.parse(readFileSync(join(out, file), 'utf8'));
        const ms = report.timeTable.frameMs;
        const same = createHash('sha256').update(JSON.stringify({ ...report, ...Object.fromEntries(TIMES.map(key => [key, null])) })).digest('hex').slice(0, 12);
        console.log(`lto: headless seed ${seed} ${name}: ${report.realSeconds} s, frame ${ms.average} ms, p95 ${ms.p95}; result ${same}`);
      }
    }
  },
  slow: () => plays('slow-cpu', 115, [0, 1]),
  heavy: () => plays('heavy-cpu', 170, [0]),
  'heavy-2': () => plays('heavy-cpu', 170, [1]),
};
async function plays(script, seconds, rounds) {
  const began = Date.now();
  for (const round of rounds) {
    for (const name of round ? programs().reverse() : programs()) {
      if (Date.now() - began > (820 - seconds) * 1000) { failed = true; console.log(`lto: ${script} ${name} NOT PLAYED, no time left`); continue; }
      const dir = join(out, `${script}-${name}-${round}`);
      const { text } = await run([join(kept, name), '--play', join(root, 'scripts/play', `${script}.txt`), '--draw', '--out', dir, '--limit', String(seconds), '--size', '1920x1080'],
        { log: `${script}-${name}-${round}.log`, seconds: seconds + 10 });
      for (const line of text.split('\n').filter(l => /FRAMES|PIECES|CLOCK|^play:/.test(l))) console.log(`lto: ${script} ${name} ${round} ${line.trim()}`);
    }
  }
}

const wanted = (process.env.OPENCITY_SMOKE_ONLY ?? '').split(',').filter(Boolean);
if (wanted[0] === 'clear') {
  rmSync(kept, { recursive: true, force: true });
} else if (wanted[0] === 'keep') {
  await keep();
} else {
  // One a step: which one it is stands in the job's own temp folder.
  const file = join(tmpdir(), `lto-${process.env.OPENCITY_FARM_JOB}.json`);
  const step = existsSync(file) ? Number(readFileSync(file, 'utf8')) : 0;
  writeFileSync(file, String(step + 1));
  if (step === 0) console.log(execFileSync('uname', ['-sr'], { encoding: 'utf8' }).trim(), programs().join(', '));
  if (plans[wanted[step]]) await plans[wanted[step]](); else failed = true;
}
process.exitCode = failed ? 1 : 0;
