#!/usr/bin/env node
// Fetches the assets this game does not commit into assets/imported/ and checks every file against assets.lock.json:
//
//   assets/imported/city-export/   the city (opencity.city-export.v1), exported by OpenCity's own tools/city-export.mjs
//   assets/imported/vehicles/      our car models (GameSystems LOD2 GLBs) and their tuning (OpenCityUnity CarData)
//
//   node tools/fetch-assets.mjs                        fetch what is missing or different (nothing to do when all match)
//   node tools/fetch-assets.mjs --check                only verify; exit 1 on a missing or different file
//   node tools/fetch-assets.mjs --city-from <dir>      copy the city export from a folder that has it (still verified)
//   node tools/fetch-assets.mjs --only city|vehicles   one part
//
// Without --city-from the pinned OpenCity commit is checked out under .cache/ (OPENCITY_CACHE_DIR moves it), its packages are
// installed without scripts and its exporter runs. The export is deterministic, so the lock's hashes decide; a file that does
// not match is refused, never patched over. After the vehicles change, run tools/convert-cars.mjs.
import { execFileSync, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(fileURLToPath(new URL('../', import.meta.url)));
const lock = JSON.parse(readFileSync(join(ROOT, 'assets.lock.json'), 'utf8'));
const CITY = join(ROOT, 'assets/imported/city-export'), VEHICLES = join(ROOT, 'assets/imported/vehicles');
const argv = process.argv.slice(2);
const option = name => { const i = argv.indexOf(name); return i >= 0 ? argv[i + 1] : undefined; };
const say = message => console.log(`fetch-assets: ${message}`);
const sha256 = data => createHash('sha256').update(data).digest('hex');
const differing = (dir, files) => Object.entries(files).filter(([f, h]) => !existsSync(join(dir, f)) || sha256(readFileSync(join(dir, f))) !== h).map(([f]) => f);
const run = (cwd, command, args, shell = false) => {
  const r = spawnSync(command, args, { cwd, shell, windowsHide: true, stdio: ['ignore', 'inherit', 'inherit'], timeout: 30 * 60 * 1000 });
  if (r.status !== 0) throw new Error(`${command} ${args.join(' ')} failed (${r.error?.message ?? `exit ${r.status}`})`);
};

function copyVerified(from, to, files) {
  const bad = differing(from, files);
  if (bad.length) throw new Error(`${from}: ${bad.length} file(s) do not match assets.lock.json: ${bad.slice(0, 4).join(', ')}`);
  for (const file of Object.keys(files)) { mkdirSync(dirname(join(to, file)), { recursive: true }); copyFileSync(join(from, file), join(to, file)); }
}

/** Runs the pinned generator and returns the folder it wrote. */
function exportCity() {
  const dir = join(resolve(process.env.OPENCITY_CACHE_DIR ?? join(ROOT, '.cache')), `opencity-${lock.city.commit.slice(0, 12)}`);
  const git = (...args) => execFileSync('git', ['-C', dir, ...args], { windowsHide: true, stdio: ['ignore', 'inherit', 'inherit'] });
  mkdirSync(dir, { recursive: true });
  if (!existsSync(join(dir, '.git'))) { git('init', '--quiet'); git('remote', 'add', 'origin', lock.city.repo); git('config', 'core.autocrlf', 'false'); }
  if (!existsSync(join(dir, 'tools/city-export.mjs'))) {
    say(`checking out OpenCity ${lock.city.commit.slice(0, 10)}`);
    git('fetch', '--quiet', '--depth', '1', '--no-tags', 'origin', lock.city.commit); git('checkout', '--quiet', '--detach', 'FETCH_HEAD');
  }
  if (!existsSync(join(dir, 'node_modules/.package-lock.json'))) run(dir, 'npm', ['ci', '--ignore-scripts', '--no-audit', '--no-fund', '--loglevel=error'], process.platform === 'win32');
  if (!existsSync(join(dir, 'src/vendor/extensions/world-layout'))) run(dir, process.execPath, ['tools/fetch-vendor.mjs']);
  const out = join(dir, 'test-results/city-export');
  run(dir, process.execPath, ['tools/city-export.mjs', '--out', out]);
  return out;
}

async function download(part, dir) {
  const base = part.repo.replace('https://github.com/', 'https://raw.githubusercontent.com/').replace(/\.git$/, '');
  mkdirSync(dir, { recursive: true });
  await Promise.all(differing(dir, part.files).map(async file => {
    const response = await fetch(`${base}/${part.commit}/${part.path}/${file}`);
    if (!response.ok) throw new Error(`${file}: HTTP ${response.status}`);
    const data = Buffer.from(await response.arrayBuffer());
    if (sha256(data) !== part.files[file]) throw new Error(`${file}: the download does not match assets.lock.json`);
    writeFileSync(join(dir, file), data);
  }));
}

const only = option('--only'), parts = [];
if (only !== 'vehicles') parts.push(['city export', CITY, lock.city, () => copyVerified(option('--city-from') ? resolve(option('--city-from')) : exportCity(), CITY, lock.city.files)]);
if (only !== 'city') for (const part of [lock.vehicles, lock.carData]) parts.push([part.path, VEHICLES, part, () => download(part, VEHICLES)]);
for (const [name, dir, part, fetchIt] of parts) {
  let bad = differing(dir, part.files);
  if (bad.length && !argv.includes('--check')) { say(`${name}: fetching ${bad.length} file(s)`); await fetchIt(); bad = differing(dir, part.files); }
  if (bad.length) { console.error(`fetch-assets: ${name}: ${bad.length} file(s) missing or different: ${bad.slice(0, 5).join(', ')}`); process.exitCode = 1; }
  else say(`${name}: ${Object.keys(part.files).length} files match ${part.commit.slice(0, 10)}`);
}
