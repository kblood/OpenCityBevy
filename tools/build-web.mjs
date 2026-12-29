#!/usr/bin/env node
// Makes a folder of static files that runs the game in a browser. docs/WEB.md says how to serve it.
//
//   node tools/build-web.mjs --out <dir> [--fast] [--program <file.wasm>] [--compile] [--names] [--stale-shaders]
//
//   --fast      without wasm-opt: made sooner, larger to fetch
//   --program   takes this program instead of building one
//   --compile   only compiles, for a machine that does it in several goes
//   --names     keeps the names of the functions, for a browser's profiler
//   --stale-shaders   makes the folder although web/programs.json is older than the shaders: the game then starts some 15 s later
//
// It needs the Rust target (`rustup target add wasm32-unknown-unknown`), wasm-bindgen of the version in Cargo.lock
// (`cargo install wasm-bindgen-cli --version <that> --locked`), wasm-opt from binaryen, and the city export (tools/fetch-assets.mjs).
import { execFileSync, spawnSync } from 'node:child_process';
import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { brotliCompressSync, constants, gzipSync } from 'node:zlib';
import { licences } from './lib/licences.mjs';
import { pack } from './lib/pack.mjs';
import { outOfDate, shaderSources } from './lib/shader-sources.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const argv = process.argv.slice(2);
const value = name => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : undefined; };
const fail = message => { console.error(`build-web: ${message}`); process.exit(2); };
if (!value('--out')) fail('--out <dir> is needed');
const out = resolve(value('--out')), fast = argv.includes('--fast');
const run = (command, args) => {
  const r = spawnSync(command, args, { cwd: ROOT, stdio: 'inherit', windowsHide: true });
  if (r.status !== 0) fail(`${command} failed (${r.error?.message ?? `exit ${r.status}`})`);
};
const files = (dir, from = dir) => readdirSync(dir, { withFileTypes: true }).flatMap(e => (e.isDirectory() ? files(join(dir, e.name), from) : [relative(from, join(dir, e.name)).split(sep).join('/')])).sort();
const mb = bytes => `${(bytes / 1e6).toFixed(2)} MB`;

// A build with names or a fast one may be older in this, since a new list is made from a look into such a build.
const stale = outOfDate(ROOT);
const old = `web/programs.json is OUT OF DATE, the game would start some 15 seconds later.\n  Changed since it was made: ${stale.join(', ')}\n  Make web/programs.json again, see "The start" in docs/WEB.md.`;
const warn = () => { if (stale.length) console.warn(`\nbuild-web: WARNING: ${old}\n`); };
if (stale.length && !fast && !['--names', '--compile', '--stale-shaders'].some(o => argv.includes(o))) fail(old);
warn();

const wanted = /name = "wasm-bindgen"\r?\nversion = "([^"]+)"/.exec(readFileSync(join(ROOT, 'Cargo.lock'), 'utf8'))[1];
const has = spawnSync('wasm-bindgen', ['--version'], { encoding: 'utf8', windowsHide: true }).stdout?.trim().split(' ')[1];
if (has !== wanted) fail(`wasm-bindgen ${wanted} is needed, here is ${has ?? 'none'}: cargo install wasm-bindgen-cli --version ${wanted} --locked`);
if (!fast && spawnSync('wasm-opt', ['--version'], { windowsHide: true }).status !== 0) fail('wasm-opt is needed (binaryen); or --fast');
if (!existsSync(join(ROOT, 'assets/imported/city-export/layout.json'))) fail('the city is missing: node tools/fetch-assets.mjs');
run(process.execPath, [join(ROOT, 'tools/join-towns.mjs')]);
const city = join(ROOT, 'assets/city');

// ---- the program --------------------------------------------------------------------------------------------------------
const target = process.env.CARGO_TARGET_DIR ?? join(ROOT, 'target');
let program = value('--program');
if (!program) {
  // Panic messages carry source paths; the names of this machine's folders do not go into them. As in build-release.mjs.
  const names = [[homedir(), 'home'], [process.env.RUSTUP_HOME ?? join(homedir(), '.rustup'), 'rust'], [process.env.CARGO_HOME ?? join(homedir(), '.cargo'), 'cargo'], [ROOT, 'opencity-bevy']];
  const config = `target.wasm32-unknown-unknown.rustflags=${JSON.stringify(names.map(([from, to]) => `--remap-path-prefix=${from}=${to}`))}`;
  run('cargo', ['build', '--locked', '--profile', 'web', '--target', 'wasm32-unknown-unknown', '--bin', 'OpenCityBevy', '--config', config]);
  if (argv.includes('--compile')) process.exit(0);
  program = join(target, 'wasm32-unknown-unknown/web/OpenCityBevy.wasm');
}
// Only what this made before is taken away.
for (const f of ['game', 'packs', 'assets']) rmSync(join(out, f), { recursive: true, force: true });
mkdirSync(join(out, 'game'), { recursive: true });
mkdirSync(join(out, 'packs'), { recursive: true });
run('wasm-bindgen', ['--target', 'web', '--no-typescript', '--out-dir', join(out, 'game'), '--out-name', 'game', program]);
const raw = join(out, 'game/game_bg.wasm');
// What rustc itself takes for granted, and no more: wasm-opt would otherwise write forms that browsers do not read yet.
const FEATURES = ['bulk-memory', 'bulk-memory-opt', 'call-indirect-overlong', 'multivalue', 'mutable-globals', 'nontrapping-float-to-int', 'reference-types', 'sign-ext'];
if (!fast) run('wasm-opt', ['-O3', '--mvp-features', ...FEATURES.map(f => `--enable-${f}`), argv.includes('--names') ? '-g' : '--strip-debug', '--strip-producers', raw, '-o', raw]);

// ---- its files ----------------------------------------------------------------------------------------------------------
const sizes = [];
/** Packed with gzip here, and unpacked by the page: small from any server, whatever that does by itself. */
function squeeze(name, bytes) {
  const small = gzipSync(bytes, { level: 9 });
  writeFileSync(join(out, name), small);
  const brotli = brotliCompressSync(bytes, { params: { [constants.BROTLI_PARAM_QUALITY]: 9, [constants.BROTLI_PARAM_SIZE_HINT]: bytes.length } }).length;
  sizes.push({ name, raw: bytes.length, gzip: small.length, brotli });
  return { file: name, size: small.length };
}
const module = squeeze('game/game.wasm.gz', readFileSync(raw));
rmSync(raw);

const own = join(ROOT, 'assets');
const all = files(own).filter(f => !f.startsWith('imported/') && !f.startsWith('city/') && !f.endsWith('.md'));
const heard = f => /\.(ogg|wav)$/.test(f);
const read = (dir, names) => pack(names.map(f => [f, readFileSync(join(dir, f))]));
const packs = [
  { under: 'assets', ...squeeze('packs/game.pack.gz', read(own, all.filter(f => !heard(f)))) },
  { under: 'assets/city', ...squeeze('packs/city.pack.gz', read(city, files(city))) },
];
// What the page has built ahead. The game runs without it too.
const ahead = join(ROOT, 'web/programs.json');
const programs = existsSync(ahead) ? squeeze('game/programs.json.gz', readFileSync(ahead)) : undefined;
// Sounds are fetched one by one while the game runs.
let sound = 0;
for (const f of all.filter(heard)) { cpSync(join(own, f), join(out, 'assets', f)); sound += statSync(join(own, f)).size; }

for (const f of ['index.html', 'page.css', 'boot.js']) cpSync(join(ROOT, 'web', f), join(out, f));
for (const f of ['LICENSE-MIT', 'LICENSE-APACHE', 'PROVENANCE.md']) cpSync(join(ROOT, f), join(out, f));
writeFileSync(join(out, 'THIRD-PARTY.txt'), licences(ROOT, 'wasm32-unknown-unknown', 'The Rust crates in game/game.wasm.gz'));
writeFileSync(join(out, 'files.json'), `${JSON.stringify({ script: 'game/game.js', module, packs, programs }, null, 1)}\n`);

let commit = 'unknown';
try { commit = execFileSync('git', ['rev-parse', 'HEAD'], { cwd: ROOT, encoding: 'utf8', windowsHide: true }).trim(); } catch { /* no checkout */ }
const start = sizes.reduce((sum, s) => sum + s.gzip, 0) + statSync(join(out, 'game/game.js')).size;
writeFileSync(join(out, 'sizes.json'), `${JSON.stringify({ commit, fast, start, sound, parts: sizes, shaders: shaderSources(ROOT) }, null, 1)}\n`);
for (const s of sizes) console.log(`build-web: ${s.name}: ${mb(s.raw)}, gzip ${mb(s.gzip)}, brotli ${mb(s.brotli)}`);
console.log(`build-web: ${out}: ${mb(start)} before the game begins, ${mb(sound)} of sound while it runs`);
warn();
