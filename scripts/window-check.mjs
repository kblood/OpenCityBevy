#!/usr/bin/env node
// Starts the game with its real window for about ten seconds (F11 on and off) on a desktop that is not on the screen.
//
//   node scripts/window-check.mjs [--exe <OpenCityBevy.exe>] [--out <dir>]
//
// The game refuses to open the window on the desktop the user sees (exit 3). It has a hard limit of 60 s, this script of 75 s.
import { spawn } from 'node:child_process';
import { existsSync, readFileSync, rmSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { requireQueue } from './lib/queue-guard.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
requireQueue({ repo: root });
const args = process.argv.slice(2);
const option = (name, otherwise) => { const i = args.indexOf(name); return i >= 0 ? args[i + 1] : otherwise; };
const own = option('--exe') !== undefined;
const exe = resolve(option('--exe', join(process.env.CARGO_TARGET_DIR ?? join(root, 'target'), 'release', 'OpenCityBevy.exe')));
const out = resolve(option('--out', join(root, 'test-results', 'window')));
if (!existsSync(exe)) { console.error(`window-check: ${exe} is missing`); process.exit(2); }
const report = join(out, 'window.json');
rmSync(report, { force: true });
const env = { ...process.env, ...(own ? {} : { CARGO_MANIFEST_DIR: root }) };
if (own) delete env.CARGO_MANIFEST_DIR;
const child = spawn(exe, ['--window-check', '--out', out], { cwd: own ? dirname(exe) : root, env, stdio: ['ignore', 'inherit', 'inherit'] });
const timer = setTimeout(() => { console.error('window-check: over the hard time limit, stopping the game'); child.kill(); }, 75_000);
child.on('error', e => { console.error(`window-check: ${e.message}`); process.exit(2); });
child.on('exit', code => {
  clearTimeout(timer);
  if (!existsSync(report)) { console.error(`window-check: the game ended with ${code} and no report`); process.exit(code || 1); }
  const r = JSON.parse(readFileSync(report, 'utf8'));
  for (const c of r.checks) console.log(`${c.ok ? 'ok  ' : 'FAIL'} ${c.name}`);
  console.log(`window-check: ${r.pass ? 'PASS' : 'FAIL'} on desktop ${r.desktop}, exit ${code}`);
  process.exit(r.pass && code === 0 ? 0 : code || 1);
});
