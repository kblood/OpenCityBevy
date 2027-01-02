#!/usr/bin/env node
// Runs the game's smoke test: no window, a fixed route played through real key messages, pictures and smoke.json.
//
//   node scripts/smoke.mjs [--exe <OpenCityBevy.exe>] [--out <dir>] [--size 1920x1080] [--limit <seconds>] [--play <script>]
//
// Then it plays every script of scripts/play/list.txt, up to eight at once: pictures in <dir>/<name>, what happened in <name>.log,
// one line each at the end and in <dir>/scripts.json. One that fails stops none of the others. As many run as the memory
// allows, and the youngest makes room when other programs need it. Last and alone come the scripts that measure the frame time: over
// the bay, among an army at five stars and high over the city.
// The farm stops a step after 15 minutes. With OPENCITY_SMOKE_PARTS=<n> in a farm job of n steps that each run this file, every
// step plays what fits and the next one goes on from there; only the last one's exit code tells how all of it went.
// OPENCITY_SMOKE_SKIP=<name>,<name> leaves out scripts that another job has played, and "route" the route.
// OPENCITY_SMOKE_ONLY=<name>,<name> plays only these, and the route only when it is among them. In both, `zoo*` is all whose name begins so.
// A name that no script has ends it at once, and so does a script in scripts/play that no list has.
// `costs` (what every system takes, docs/COSTS.md), `look-twelve`, `look-cost`, `country-cost`, `lamp-cost`, `heli-cost`, `cockpit-cost` and `snow-cost` (docs/LOOK.md) are played only when named there, alone;
// `slow-cpu-many`, `-one` and `-all`, what a slow processor has to do, `heavy-cpu-` the same in the heaviest places, `hideout-drive-` in a drive past a hideout and `both-ways-` in short, too; `snow-cost-2` and `-3` are the same again, for one run is not certain. `memory-long` too: twenty minutes of the game, and its memory.
// OPENCITY_SMOKE_CARD_KEEP=<MB> keeps that much memory of the graphics card free for other programs (a model that loads when it is asked):
// a game begins only when it fits beside that, and when others take it the youngest game makes room and is played again later, no
// failure of its own. AMD cards on Linux are read from sysfs, NVIDIA ones by nvidia-smi.
// OPENCITY_SMOKE_BARE=1 plays the scripts without a picture, without a graphics card and as fast as the processor makes them: no route, no
// pictures, and none of the scripts that are about the drawing (NEEDS_CARD). About 200 MB of memory and three threads each.
// OPENCITY_SMOKE_ROUNDS=<n>, with BARE, plays each script n times, each time with a little more waiting after its beginning, so that the
// traffic is another one: a script that fails once in five had bad luck, one that fails five times shows a fault.
// With --play <script> it plays that script instead (src/play.rs), and play.log beside the pictures holds what happened.
// Without --exe it takes the release build from cargo's target folder. Exit 0 only when every check passed.
import { execFileSync, spawn } from 'node:child_process';
import { createWriteStream, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { cpus, freemem, tmpdir } from 'node:os';
import { basename, dirname, extname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { requireQueue } from './lib/queue-guard.mjs';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
requireQueue({ repo: root });
const args = process.argv.slice(2);
const option = (name, otherwise) => { const i = args.indexOf(name); return i >= 0 ? args[i + 1] : otherwise; };
const program = process.platform === 'win32' ? 'OpenCityBevy.exe' : 'OpenCityBevy';
const exe = resolve(option('--exe', join(process.env.CARGO_TARGET_DIR ?? join(root, 'target'), 'release', program)));
const out = resolve(option('--out', join(root, 'test-results', 'smoke')));
const script = option('--play');
const limit = Number(option('--limit', script ? '900' : '300'));
const [skip, only] = ['SKIP', 'ONLY'].map(which => (process.env[`OPENCITY_SMOKE_${which}`] ?? '').split(',').filter(Boolean));
const among = (list, name) => list.some(l => l.endsWith('*') ? name.startsWith(l.slice(0, -1)) : l === name);
const BARE = process.env.OPENCITY_SMOKE_BARE === '1' && !script;
const ROUNDS = BARE ? Math.max(1, Number(process.env.OPENCITY_SMOKE_ROUNDS) || 1) : 1;
// Commands of a script that measure or wait for what the graphics card does.
const NEEDS_CARD = /^\s*(fast|frames|card|blocks|shaders)\b/m;
const wanted = name => !among(skip, name) && (!only.length || among(only, name));
const one = (file, seconds, name = basename(file, extname(file))) => ({ file, seconds, name });
const listed = readFileSync(join(root, 'scripts/play/list.txt'), 'utf8').split('\n').map(line => line.replace(/#.*/, '').trim()).filter(Boolean)
  .map(line => { const [file, seconds] = line.split(/\s+/); return one(file, Number(seconds)); });
const speed = ['water-speed.play', 'play/army-speed.txt', '../tests/play/flight-speed.txt'].map(file => one(file, 240));
// Played only when named: what they measure they measure alone. A number at the end is the same once more, for one run is not certain.
const measures = Object.entries({
  'costs': 300, 'look-twelve': 240, 'snow-cost': 200, 'snow-cost-2': 200, 'snow-cost-3': 200, 'look-cost': 220, 'country-cost': 200, 'lamp-cost': 220,
  'heli-cost': 180, 'cockpit-cost': 150, 'fill-cost': 220, 'fill-cost-2': 220, 'memory-long': 400, 'crowd-cost': 150, 'crowd-cost-2': 150,
  'glass-cost': 200, 'glass-cost-2': 200,
  'small-map': 200,
}).map(([name, seconds]) => one(`play/${name.replace(/-\d$/, '')}.txt`, seconds, name));
// The same three times without the measuring that Automatic does, with a quality chosen by hand, and with it, in turn (docs/LOOK.md).
measures.push(...['off', 'fixed', 'measure', 'off-2', 'fixed-2', 'measure-2', 'off-3', 'fixed-3', 'measure-3'].map(name => ({
  ...one('play/auto-quality-cost.txt', 150, `quality-${name}`), args: ['--auto-quality', name.replace(/-\d$/, '')],
})));
// Automatic finds the quality itself, from Middle on: meant for a slow graphics card.
measures.push(...['auto-quality', 'auto-quality-2'].map(name => ({ ...one('play/auto-quality.txt', 300, name), args: ['--auto-quality', 'on'] })));
// What each quality takes from the processor and the card, what people and cars do by themselves, and whether Automatic goes down only where that helps. `-two` and `-one` hold
// the game to so many processors, on Linux.
const finds = ['--auto-quality', 'on'];
for (const [name, seconds, args] of [['quality-limits', 200, []], ['quality-limits-army', 200, []], ['quality-choice', 220, finds], ['quality-slower', 420, finds], ['quality-fading', 200, []], ['quality-streets', 220, []], ['quality-thin', 160, finds], ['steady', 200, finds]]) {
  for (const again of ['', '-2']) {
    measures.push(...Object.entries({ '': '', '-two': '0,1', '-one': '0' })
      .map(([few, cores]) => ({ ...one(`play/${name}.txt`, seconds, `${name}${few}${again}`), args, cores })));
  }
}
// Who runs the systems: `many` threads as Bevy has it, one for the game's side only, or as the game has it: one for `all` of each side.
for (const [script, seconds] of [['slow-cpu', 130], ['heavy-cpu', 180], ['hideout-drive', 100], ['both-ways', 90]]) {
  measures.push(...['many', 'one', 'all', 'many-2', 'one-2', 'all-2'].map(name => ({
    ...one(`play/${script}.txt`, seconds, `${script}-${name}`), args: ['--one-by-one', name.replace(/-\d$/, '').replace('many', 'off')],
  })));
}
// What holds up the drawing on Windows: as the game has it, as Bevy and the C runtime have it, and with some of the repairs only: `before`
// is the first two, `copies` those and the copying, `hud` those and the HUD's picture in parts.
const oldLights = ['--light-lists', 'bevy'], oldShapes = ['--moving-shapes', 'bevy'];
const oldHud = ['--hud-picture', 'whole'], oldCopies = ['--copies', 'runtime'], old = [...oldHud, ...oldCopies];
const stops = {
  new: [], before: old, copies: oldHud, hud: oldCopies,
  bevy: [...oldLights, ...oldShapes, ...old], lights: [...oldShapes, ...old], shapes: [...oldLights, ...old], small: ['--card-memory', 'small'],
};
// Blocks larger than the window through which the processor writes to the card: the driver then has to give ordinary memory for it. Only
// to find out whether that window is the cause; no way for the game to run.
stops.ordinary = ['--card-memory', '512-512'];
for (const again of ['', '-2', '-3']) {
  measures.push(...Object.entries(stops).map(([name, args]) => ({ ...one('play/windows-stops.txt', 90, `windows-stops-${name}${again}`), args })));
}
// Only ever played by hand, with --play.
const byHand = ['army', 'army-frames', 'look', 'web-costs', 'zoo-speed', 'distance-frames', 'far-cost', 'far-cost-low'];
// The pictures of each season, which a variable locks, and the frame times of the hacking camera: by hand too. The Christmas plays
// (christmas-*, car-tree, car-tree-60, frames-q0, frames-q2) are started by hand with OPENCITY_EARLY=1 OPENCITY_SEASON=Winter OPENCITY_MUTE=1,
// as each script's first comment line says; frames-q0/q2 also with OPENCITY_CHRISTMAS=0 for the comparison.
const byHandToo = /^((seasons|hack-fps|christmas)-|car-tree(-60)?$|frames-q[02]$|beach-(season-change|walkers)$|citylife-beach-seasons$)/;
// Two games against each other: scripts/pair.mjs plays them.
const pair = /^(coop(-.*)?|distance-pair)-(host|guest)$/;
// Plays of features that are not in 0.5.91 yet (hacking, laundry and building plots are behind early() in src/systems.rs): only ever
// played by hand, with --play, until they are released. Nothing in list.txt plays them.
const byFeature = /^(hack-|laundry-|build-house-short$)/;
if (!script) {
  // Nothing goes missing without a word: a name nobody knows, a script nobody plays, and a line of the list without its script.
  const all = [...listed, ...speed].map(s => s.name).concat('route');
  const unknown = [...skip, ...only].filter(l => !all.some(name => among([l], name)) && !measures.some(m => m.name === l));
  const played = [...listed, ...speed, ...measures];
  // Only .txt files are plays; check-raid.mjs is a tool that reads a play's log, and is not counted.
  const files = readdirSync(join(root, 'scripts/play')).filter(file => file.endsWith('.txt')).map(file => basename(file, '.txt')).filter(name => name !== 'list' && !byHand.includes(name) && !byHandToo.test(name) && !byFeature.test(name) && !pair.test(name));
  const wrong = [
    ...unknown.map(l => `no script is called ${l} (OPENCITY_SMOKE_ONLY or _SKIP)`),
    ...files.filter(name => !played.some(s => s.file === `play/${name}.txt`)).map(name => `scripts/play/${name}.txt is not in scripts/play/list.txt, so nobody plays it`),
    // A step of the farm has 850 seconds: what does not fit into one is never played there.
    ...played.filter(s => !(s.seconds <= 780)).map(s => `${s.file} may take 780 seconds at most, not ${s.seconds}`),
    ...played.filter(s => !existsSync(join(root, 'scripts', s.file))).map(s => `${s.file} is to be played and is not there`),
  ];
  for (const what of wrong) console.error(`smoke: ${what}`);
  if (wrong.length) process.exit(2);
}
if (!existsSync(exe)) { console.error(`smoke: ${exe} is missing; build it first (cargo build --release)`); process.exit(2); }
// The default exe is the release build of this worktree, which a play runs as it is. A build older than the sources would play old code,
// so it is refused. A named exe (a release package) is played as given; `--allow-stale` plays the default one anyway.
function newestSource(dir, skip = new Set(['target', '.git', 'test-results', 'node_modules', 'assets'])) {
  let newest = { mtime: 0, file: '' };
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = join(dir, entry.name);
    if (entry.isDirectory()) {
      if (skip.has(entry.name)) continue;
      const inner = newestSource(path, skip);
      if (inner.mtime > newest.mtime) newest = inner;
    } else if (/\.(rs|wesl)$/.test(entry.name) || entry.name === 'Cargo.toml') {
      const mtime = statSync(path).mtimeMs;
      if (mtime > newest.mtime) newest = { mtime, file: path };
    }
  }
  return newest;
}
if (option('--exe') === undefined && !args.includes('--allow-stale')) {
  const built = statSync(exe).mtimeMs;
  const source = newestSource(root);
  if (built < source.mtime) {
    console.error(`smoke: ${exe} is older than ${source.file}; build it first (cargo build --release), or name a built exe with --exe, or pass --allow-stale`);
    process.exit(2);
  }
}

const report = join(out, 'smoke.json');
rmSync(report, { force: true });
const farm = process.env.OPENCITY_FARM_JOB;
const parts = farm ? Math.max(1, Number(process.env.OPENCITY_SMOKE_PARTS) || 1) : 1;
// What the earlier steps of this farm job did; the job's own temp folder goes away with it.
const memory = join(tmpdir(), `smoke-${farm}.json`);
const past = parts > 1 && existsSync(memory) ? JSON.parse(readFileSync(memory, 'utf8')) : { part: 0, route: null, scripts: {}, faults: [] };
past.part += 1;
const lastPart = past.part >= parts;
const remember = () => { if (parts > 1) writeFileSync(memory, JSON.stringify(past)); };
remember();
// Seconds since the farm's step began, the build before this file included.
const stepAge = () => (farm ? Number(execFileSync('ps', ['-o', 'etimes=', '-p', String(process.ppid)], { encoding: 'utf8' })) : 0);
const FARM_SECONDS = 850;
// A build in the target folder finds its assets in the source tree; a play folder's program finds its own beside it.
const own = option('--exe') !== undefined;
const env = { ...process.env, ...(own ? {} : { CARGO_MANIFEST_DIR: root }) };
if (own) delete env.CARGO_MANIFEST_DIR;
// As on the first start after a shader changed: the driver may not bring anything it kept (Mesa, on Linux). That is what the script
// first-picture is about; OPENCITY_SMOKE_COLD=1 does it for the route and for every script.
// What is not ready for players yet is only there when it is asked for, see `early` in src/systems.rs; its own scripts ask.
const early = name => (/^(laundry|build-|hack-)/.test(name) ? { ...env, OPENCITY_EARLY: '1' } : env);
const cold = name => (name === 'first-picture' || process.env.OPENCITY_SMOKE_COLD === '1' ? { ...early(name), MESA_SHADER_CACHE_DISABLE: 'true' } : early(name));
// How busy the whole PC was, the game included: frame times from a loaded PC say little about the game.
const ticks = () => cpus().reduce((sum, { times: t }) => [sum[0] + t.idle, sum[1] + t.user + t.nice + t.sys + t.irq + t.idle], [0, 0]);
const before = ticks();
const started = Date.now();
// What the engine complained about in the route and in every script. The game goes on after it; the smoke fails.
const { faults } = past;
const stop = (game, seconds) => setTimeout(() => { console.error('smoke: over the hard time limit, stopping the game'); game.kill(); }, seconds * 1000);
// The farm stops the whole job when the PC has less than 3000 MB of memory left. Other programs on it take some too.
const GUARD = 3000;
/** Megabytes one game takes at most: a guess, until one of this job has run for half a minute. */
let game = past.peak ?? (BARE ? 500 : 1500);
/** The memory in megabytes that a game takes now. */
function taken({ pid }, from) {
  try {
    const status = readFileSync(`/proc/${pid}/status`, 'utf8');
    const [now, peak] = ['VmRSS', 'VmHWM'].map(what => Number(new RegExp(`${what}:\\s+(\\d+)`).exec(status)[1]) / 1024);
    if (Date.now() - from > 30_000 || peak * 1.1 > game) game = past.peak = Math.max(past.peak ?? 0, peak * 1.1);
    return now;
  } catch { return 0; /* it has ended, or this is not Linux */ }
}
const KEEP = BARE ? 0 : Number(process.env.OPENCITY_SMOKE_CARD_KEEP) || 0;
/** Megabytes of the card one game takes at most: a guess, until one of this job has shown it. */
let onCard = past.peakCard ?? 2000;
// OPENCITY_SMOKE_SMI: another program to ask, to try this without the card.
const smi = process.env.OPENCITY_SMOKE_SMI ?? (existsSync('/proc/driver/nvidia/version') ? 'nvidia-smi' : null);
const ask = (...what) => execFileSync(smi, what, { encoding: 'utf8', timeout: 5000, windowsHide: true, stdio: ['ignore', 'pipe', 'ignore'] });
/** What these games hold on an NVIDIA card now, in megabytes each. A sum of nothing where nobody can say. */
function held(games) {
  const found = new Map();
  if (smi) try {
    for (const line of ask('pmon', '-c', '1', '-s', 'm').split('\n')) {
      const [, pid, , mb] = line.trim().split(/\s+/).map(Number);
      if (mb && games.some(g => g?.pid === pid)) found.set(pid, (found.get(pid) ?? 0) + mb);
    }
  } catch { /* the next look may tell */ }
  const most = Math.max(0, ...found.values()) * 1.1;
  if (most > (past.peakCard ?? 0)) onCard = past.peakCard = most;
  return games.map(g => found.get(g?.pid) ?? 0);
}
/** Free megabytes of memory, and of the largest graphics card (Infinity where nobody can say). */
function free() {
  let memory = freemem() / 2 ** 20;
  let card = Infinity;
  try {
    memory = Number(/MemAvailable:\s+(\d+)/.exec(readFileSync(process.env.OPENCITY_SMOKE_MEMINFO ?? '/proc/meminfo', 'utf8'))[1]) / 1024;
    const cards = readdirSync('/sys/class/drm').map(name => join('/sys/class/drm', name, 'device')).filter(name => existsSync(join(name, 'mem_info_vram_total')));
    const bytes = (name, what) => Number(readFileSync(join(name, `mem_info_vram_${what}`), 'utf8'));
    if (cards.length) card = Math.max(...cards.map(name => bytes(name, 'total') - bytes(name, 'used'))) / 2 ** 20;
  } catch { /* not Linux, or no such card */ }
  // A card that does not answer has no room.
  if (card === Infinity && smi) try { card = Math.max(...ask('--query-gpu=memory.free', '--format=csv,noheader,nounits').trim().split('\n').map(Number)) || 0; } catch { card = 0; }
  return { memory, card };
}

if (past.route === null && !script && (BARE || !wanted('route'))) { past.route = 0; past.routeLeftOut = true; }
let child;
const watch = setInterval(() => child && taken(child, started), 2000);
if (past.route !== null) await further();
/** For a game that is played alone: waits until it fits on the card beside what is to stay free; false when the farm's time is up. */
async function roomOnCard(seconds) {
  for (let told = false; KEEP && free().card < KEEP + onCard; told = true) {
    if (farm && stepAge() + seconds + 45 >= FARM_SECONDS) return false;
    if (!told) console.log(`smoke: waits for ${Math.round(KEEP + onCard)} MB of the card`);
    await new Promise(done => setTimeout(done, 1000));
  }
  return true;
}
/** Stops a game that is played alone (`mine.game`) when others need the card: `mine.back` says that it is to be played again. */
function yields(mine) {
  return KEEP ? setInterval(() => {
    if (mine.back || !mine.game) return;
    held([mine.game]);
    if (free().card >= KEEP) return;
    mine.back = true;
    console.log('smoke: the game makes room on the card and is played again later');
    mine.game.kill('SIGKILL');
  }, 1000) : null;
}

const route = {};
let told = '', timer;
async function playRoute() {
  if (!await roomOnCard(limit)) {
    // Not its fault: the farm's next step plays it. In the last one nobody has played it, and that is what it says.
    if (!lastPart) { console.log('smoke: no room on the card in this step'); process.exit(0); }
    mkdirSync(out, { recursive: true });
    writeFileSync(report, JSON.stringify({ checks: [{ name: 'route', ok: false, detail: 'NOT PLAYED, no room on the card' }], pass: false, gpu: null, seconds: 0 }));
    console.error('smoke: NOT PLAYED, no room on the card');
    process.exit(1);
  }
  [route.back, told] = [false, ''];
  child = route.game = spawn(exe, [...(script ? ['--play', resolve(script), '--draw'] : ['--smoke']), '--out', out, '--limit', String(limit), '--size', option('--size', '1920x1080')], {
    cwd: own ? dirname(exe) : root, env: cold('route'), windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'],
  });
  const giving = yields(route);
  lines(child.stdout, process.stdout);
  lines(child.stderr, process.stderr);
  child.stdout.on('data', part => { told += part; });
  timer = stop(child, limit + 40);
  child.on('error', e => { console.error(`smoke: ${e.message}`); process.exit(2); });
  child.on('close', code => {
    clearTimeout(timer);
    clearInterval(giving);
    if (route.back) { playRoute(); return; }
    clearInterval(watch);
    if (script) {
      // The same report as the smoke's, with one check: the script's own verdict.
      const [last = `no verdict, exit ${code}`] = told.match(/^play: .*steps failed.*$/m) ?? [];
      const ok = code === 0;
      mkdirSync(out, { recursive: true });
      writeFileSync(join(out, 'play.log'), told);
      writeFileSync(report, JSON.stringify({ checks: [{ name: 'script', ok, detail: last }], pass: ok, gpu: null, seconds: (Date.now() - started) / 1000 }));
    }
    if (!existsSync(report)) {
      console.error(`smoke: the game ended with ${code} and no report`);
      if (own || script) process.exit(code || 1);
      writeFileSync(report, JSON.stringify({ checks: [{ name: 'route', ok: false, detail: `ended with ${code} and no report` }], pass: false, gpu: null, seconds: (Date.now() - started) / 1000 }));
    }
    const r = JSON.parse(readFileSync(report, 'utf8'));
    for (const { times, text } of r.engineFaults ?? []) faults.push(`route: ${times} times: ${text}`);
    const after = ticks();
    r.pcBusyPercent = Math.round(100 * (1 - (after[0] - before[0]) / (after[1] - before[1])));
    writeFileSync(report, `${JSON.stringify(r, null, 1)}\n`);
    for (const c of r.checks) console.log(`${c.ok ? 'ok  ' : 'FAIL'} ${c.name}: ${c.detail}`);
    console.log(`smoke: ${r.pass ? 'PASS' : 'FAIL'} on ${r.gpu?.name} in ${r.seconds.toFixed(0)} s, PC ${r.pcBusyPercent} % busy, exit ${code}`);
    past.route = r.pass && code === 0 ? 0 : code || 1;
    // A play folder's program plays its route and no script, unless some are asked for by name.
    if (script || own && !only.length) process.exit(past.route);
    remember();
    further();
  });
}
await playRoute();

async function further() {
  speed.push(...measures.filter(m => only.includes(m.name)));
  // Without a picture the slowest took a twentieth of its time on N09-Linux. A slower PC may need more.
  const fits = ({ seconds }) => !farm || stepAge() + seconds / (BARE ? 4 : 1) + 45 < FARM_SECONDS;
  // The longest first, or the others would wait for them at the end.
  if (BARE) {
    const drawn = [...listed, ...speed].filter(s => wanted(s.name) && NEEDS_CARD.test(readFileSync(join(root, 'scripts', s.file), 'utf8'))).concat(speed.filter(s => wanted(s.name)));
    const names = [...new Set(drawn.map(s => s.name))];
    if (names.length) console.log(`smoke: without a picture, so ${names.length} scripts are left to a run that draws: ${names.join(', ')}`);
    speed.length = 0;
    listed.splice(0, listed.length, ...listed.filter(s => !names.includes(s.name)));
  }
  for (const list of [listed, speed]) list.splice(0, list.length, ...list.filter(s => wanted(s.name)));
  for (let round = 2, once = [...listed]; round <= ROUNDS; round++) listed.push(...once.map(s => ({ ...s, name: `${s.name}~${round}`, round })));
  const waiting = listed.filter(s => !past.scripts[s.name]).sort((a, b) => (a.round ?? 1) - (b.round ?? 1) || b.seconds - a.seconds);
  const most = Number(process.env.OPENCITY_SMOKE_SIDE) || (BARE ? Math.max(1, Math.floor(cpus().length / 3)) : 8);
  /** What runs now, the youngest last: { one, game, from, back }. */
  const running = [];
  let [side, returned] = [0, 0];
  while (waiting.length || running.length) {
    const { memory, card } = free();
    const holds = KEEP ? held(running.map(r => r.game)) : [];
    const moreCard = holds.reduce((sum, now) => sum + Math.max(0, onCard - now), 0);
    const fitsCard = BARE || (KEEP ? card > KEEP + onCard + moreCard : card > 4000);
    // Those that run may still take more, and the next one needs all of it.
    const more = running.map(r => taken(r.game, r.from)).reduce((sum, now) => sum + Math.max(0, game - now), 0);
    const room = memory > GUARD + 1000 + game + more && fitsCard;
    if (card < KEEP && running.some(r => !r.back)) {
      const last = running.findLast(r => !r.back);
      console.log(`smoke: ${last.one.name} makes room on the card (${Math.round(card)} MB left) and is played again later`);
      [last.back, returned] = [true, returned + 1];
      last.game.kill('SIGKILL');
    } else if (memory < GUARD + 700 && running.filter(r => !r.back).length > 1) {
      const last = running.findLast(r => !r.back);
      console.log(`smoke: ${last.one.name} makes room (${Math.round(memory)} MB left) and is played again later`);
      [last.back, returned] = [true, returned + 1];
      // The graphics driver takes some for each game too, which the games' own numbers do not show.
      game = past.peak = game * 1.25;
      last.game.kill('SIGKILL');
    } else if (running.length < most) {
      const next = waiting.findIndex(fits);
      if (next < 0 && !running.length) break;
      // With nothing else to wait for one game begins with less, but on the farm never so near the limit that all of it ends.
      if (next >= 0 && (room || !running.length && (!KEEP || fitsCard) && (!farm || memory > GUARD + game))) {
        const [one] = waiting.splice(next, 1);
        const mine = { one, from: Date.now(), back: false };
        mine.end = play(one, mine).then(() => {
          running.splice(running.indexOf(mine), 1);
          if (mine.back) waiting.push(one);
        });
        running.push(mine);
        side = Math.max(side, running.length);
        console.log(`smoke: ${one.name} begins, ${running.length} at once, ${Math.round(memory)} MB free, a game takes ${Math.round(game)}`);
      }
    }
    await Promise.race([...running.map(r => r.end), new Promise(done => setTimeout(done, 1000))]);
  }
  console.log(`smoke: up to ${side} scripts at once, ${returned} made room`);
  // Alone, and only when no other script is left.
  if (!waiting.length) for (const one of speed) {
    while (!past.scripts[one.name] && fits(one) && await roomOnCard(one.seconds)) {
      const mine = {};
      const giving = yields(mine);
      await play(one, mine);
      clearInterval(giving);
    }
  }
  if (!lastPart) {
    console.log(`smoke: part ${past.part} of ${parts}: ${Object.keys(past.scripts).length} scripts played, ${waiting.length} go on in the next step`);
    process.exit(0);
  }
  for (const { name } of [...listed, ...speed]) past.scripts[name] ??= { ok: false, exit: null, seconds: 0, verdict: 'NOT PLAYED, no time left' };
  mkdirSync(out, { recursive: true });
  writeFileSync(join(out, 'scripts.json'), `${JSON.stringify({ route: past.routeLeftOut ? 'not played' : past.route, faults, scripts: past.scripts }, null, 1)}\n`);
  for (const fault of faults) console.error(`FAIL engine fault in ${fault}`);
  if (faults.length && existsSync(report)) writeFileSync(report, `${JSON.stringify({ ...JSON.parse(readFileSync(report, 'utf8')), pass: false, faultsOfAll: faults }, null, 1)}\n`);
  console.log(`smoke: ${faults.length} engine faults in the route and the scripts`);
  const all = Object.entries(past.scripts);
  for (const [name, s] of all) console.log(`smoke: = ${s.ok ? 'PASS' : 'FAIL'} ${name}, ${Math.round(s.seconds)} s: ${s.verdict}`);
  if (ROUNDS > 1) for (const { name } of listed.filter(s => !s.round)) {
    const played = all.filter(([n]) => n.split('~')[0] === name);
    const lost = played.filter(([, s]) => !s.ok).map(([n]) => n.split('~')[1] ?? 1);
    console.log(`smoke: rounds ${name} ${played.length - lost.length} of ${played.length}${lost.length ? `, lost ${lost.join(' ')}` : ''}`);
  }
  const bad = all.filter(([, s]) => !s.ok).length;
  console.log(`smoke: route ${past.routeLeftOut ? 'NOT PLAYED' : past.route === 0 ? 'PASS' : 'FAIL'}, ${all.length - bad} of ${all.length} scripts passed`);
  process.exit(past.route || (faults.length || bad ? 1 : 0));
}

/**
 * Writes down what a game tells, whole lines only, for two streams go into one file. A game that writes into the file itself waits
 * for the disk, and a busy disk made frames of 435 ms where a line was told (docs/COSTS.md, "Long frames").
 */
function lines(from, to) {
  let rest = '';
  from.setEncoding('utf8').on('data', part => {
    const whole = part.lastIndexOf('\n') + 1;
    if (whole) to.write(rest + part.slice(0, whole));
    rest = (whole ? '' : rest) + part.slice(whole);
  });
  from.on('end', () => { if (rest) to.write(`${rest}\n`); });
}

function play({ file, seconds: limit, name, round, args: more = [], cores }, mine) {
  const [dir, log] = [join(out, name), join(out, `${name}.log`)];
  mkdirSync(dir, { recursive: true });
  const from = Date.now();
  let path = join(root, 'scripts', file);
  if (round) {
    // The same script, but the city has gone on for a while before the first deed.
    const text = readFileSync(path, 'utf8');
    const wait = `wait ${(round * 1.7).toFixed(1)}\n`;
    path = join(dir, 'script.txt');
    writeFileSync(path, /^\s*new-game\b.*\n/m.test(text) ? text.replace(/^\s*new-game\b.*\n/m, line => line + wait) : wait + text);
  }
  const [first, ...before] = cores ? ['taskset', '-c', cores, exe] : [exe];
  const game = spawn(first, [...before, '--play', path, ...(BARE ? ['--hurry'] : ['--draw', '--size', option('--size', '1920x1080')]), '--out', dir, '--limit', String(limit), ...more], {
    cwd: root, env: cold(name), windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'],
  });
  const told = createWriteStream(log);
  for (const part of [game.stdout, game.stderr]) lines(part, told);
  const timer = stop(game, limit + 40);
  mine.game = game;
  return new Promise(done => {
    const end = code => {
      clearTimeout(timer);
      if (mine.back) return done();
      if (past.scripts[name]) return;
      const text = readFileSync(log, 'utf8');
      for (const line of text.split('\n')) if (/^ERROR|^ENGINE FAULT|FAILED|FRAMES|PIECES|SLOW|CLOCK|CARD|BLOCKS|COSTS of a frame|uality(:| is) |^play:|panicked/.test(line)) console.log(`smoke: ${name} ${line.trim()}`);
      for (const [, fault] of text.matchAll(/^ENGINE FAULT (.*)$/gm)) faults.push(`${name}: ${fault.trim()}`);
      const verdict = text.match(/^play: .*$/gm)?.at(-1) ?? `no verdict, exit ${code}`;
      past.scripts[name] = { ok: code === 0, exit: code, seconds: (Date.now() - from) / 1000, verdict };
      remember();
      console.log(`smoke: ${name} ${code === 0 ? 'PASS' : 'FAIL'}, exit ${code}`);
      done();
    };
    let failed;
    game.on('error', e => { console.error(`smoke: ${name}: ${e.message}`); failed = 2; });
    // After the last line of both streams, and when all of it is in the file.
    game.on('close', code => told.end(() => end(failed ?? code ?? 1)));
  });
}
