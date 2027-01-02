// Two games on this computer against each other: one opens its city, the other joins it, and each plays its own script.
//   node scripts/pair.mjs [--exe <OpenCityBevy.exe>] [--out <dir>] [--limit <seconds>] [--lan] [coop] [coop-walk]
// A name stands for scripts/play/<name>-host.txt and <name>-guest.txt; without a name both pairs are played, one after the other.
// They use a port of their own, so that they do not meet another open game on this computer.
// Exit code 0 when no step failed on either side. The games make no sound.
import { spawn } from 'node:child_process';
import { createWriteStream, mkdirSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { requireQueue } from './lib/queue-guard.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
requireQueue({ repo: root });
const args = process.argv.slice(2);
const option = (name, or) => { const i = args.indexOf(name); return i < 0 ? or : args.splice(i, 2)[1]; };
const exe = resolve(option('--exe', join(process.env.CARGO_TARGET_DIR ?? join(root, 'target'), 'release', process.platform === 'win32' ? 'OpenCityBevy.exe' : 'OpenCityBevy')));
const out = resolve(option('--out', join(root, 'test-results/pair')));
// The host opens its game to the network, as a player's does, and shows the machine's own addresses instead of 127.0.0.1. Only for an
// exe that the firewall knows.
const lan = args.includes('--lan') ? [args.splice(args.indexOf('--lan'), 1)[0]] : [];
const limit = Number(option('--limit', '600'));
const port = String(48000 + process.pid % 1000);
const env = { ...process.env, OPENCITY_MUTE: '1' };
delete env.CARGO_MANIFEST_DIR;

function play(name, side, extra) {
  const folder = join(out, `${name}-${side}`);
  mkdirSync(folder, { recursive: true });
  const log = createWriteStream(`${folder}.log`);
  let said = '';
  const game = spawn(exe, ['--play', join(root, `scripts/play/${name}-${side}.txt`), '--draw', '--size', '960x540', '--limit', String(limit), '--out', folder, ...extra], { cwd: dirname(exe), env, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
  const timer = setTimeout(() => game.kill(), (limit + 60) * 1000);
  for (const stream of [game.stdout, game.stderr]) stream.on('data', part => { log.write(part); said = (said + part).slice(-20000); });
  return new Promise(done => {
    game.on('error', e => { clearTimeout(timer); done({ side, code: 2, verdict: e.message }); });
    game.on('close', code => {
      clearTimeout(timer);
      log.end();
      done({ side, code: code ?? 1, verdict: said.split('\n').filter(l => /^play: \d/.test(l)).at(-1)?.trim() ?? 'no verdict' });
    });
  });
}

let bad = 0;
for (const name of args.length ? args : ['coop', 'coop-walk']) {
  const host = play(name, 'host', ['--host', port, '--name', 'Ann', ...lan]);
  await new Promise(go => setTimeout(go, 3000));
  const guest = play(name, 'guest', ['--join', `127.0.0.1:${port}`, '--name', 'Ben']);
  for (const { side, code, verdict } of await Promise.all([host, guest])) {
    bad += code !== 0;
    console.log(`pair: ${code === 0 ? 'PASS' : 'FAIL'} ${name} ${side}: ${verdict.slice(0, 300)}`);
  }
}
process.exit(bad ? 1 : 0);
