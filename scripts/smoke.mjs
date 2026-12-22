#!/usr/bin/env node
// THROW-AWAY, only on the story's own play branch: plays the story's scripts, four games at once, each with its own folder and log.
import { spawn } from 'node:child_process';
import { mkdirSync, openSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const args = process.argv.slice(2);
const option = (name, otherwise) => { const i = args.indexOf(name); return i >= 0 ? args[i + 1] : otherwise; };
const program = process.platform === 'win32' ? 'OpenCityBevy.exe' : 'OpenCityBevy';
const exe = resolve(option('--exe', join(process.env.CARGO_TARGET_DIR ?? join(root, 'target'), 'release', program)));
const out = resolve(option('--out', join(root, 'test-results', 'smoke')));
const list = 'story-11 story-20 story-22 story-27 story-29-loud story-32-sign story-again'.split(' ');
const [begun, most] = [Date.now(), 830];
const results = [];
async function lane() {
  for (let name = list.shift(); name; name = list.shift()) {
    const left = most - (Date.now() - begun) / 1000;
    if (left < 90) { results.push({ name, ok: false, detail: 'no time left' }); continue; }
    const limit = Math.min(540, left - 30);
    const [dir, log] = [join(out, name), join(out, `${name}.log`)];
    mkdirSync(dir, { recursive: true });
    const told = openSync(log, 'w');
    const start = Date.now();
    const code = await new Promise(done => {
      const game = spawn(exe, ['--play', join(root, 'scripts/play', `${name}.txt`), '--draw', '--out', dir, '--limit', String(Math.round(limit)), '--size', '1280x720'], {
        cwd: root, env: { ...process.env, CARGO_MANIFEST_DIR: root }, windowsHide: true, stdio: ['ignore', told, told],
      });
      const timer = setTimeout(() => game.kill(), (limit + 25) * 1000);
      game.on('error', e => { clearTimeout(timer); done(e.message); });
      game.on('exit', c => { clearTimeout(timer); done(c); });
    });
    const lines = readFileSync(log, 'utf8').split('\n');
    for (const line of lines) if (/FAILED|^play:|panicked/.test(line)) console.log(`smoke: ${name} ${line.trim()}`);
    const seconds = Math.round((Date.now() - start) / 1000);
    console.log(`smoke: ${name} ${code === 0 ? 'PASS' : 'FAIL'}, exit ${code}, ${seconds} s`);
    results.push({ name, ok: code === 0, detail: `exit ${code} after ${seconds} s` });
  }
}
await Promise.all([lane(), lane(), lane(), lane()]);
const pass = results.every(r => r.ok);
writeFileSync(join(out, 'smoke.json'), JSON.stringify({ checks: results, pass, gpu: null, seconds: (Date.now() - begun) / 1000 }, null, 1));
process.exit(pass ? 0 : 1);
