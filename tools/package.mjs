#!/usr/bin/env node
// Makes a folder that runs by double-click on a PC without Rust: the release program, its assets, a short README, the licences.
//
//   node tools/build-release.mjs && node tools/package.mjs --out <dir>
//
// The city export must be fetched (tools/fetch-assets.mjs); it is checked against the lock before it is copied. Files with the
// same names in <dir> are replaced, nothing else in it is touched.
import { execFileSync } from 'node:child_process';
import { copyFileSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { requireQueue } from '../scripts/lib/queue-guard.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
// The packaged program is run once below, which starts a game: it waits its turn like every other game here.
requireQueue({ repo: ROOT });
const at = process.argv.indexOf('--out');
if (at < 0 || !process.argv[at + 1]) { console.error('package: --out <dir> is needed'); process.exit(2); }
const out = resolve(process.argv[at + 1]);
// The program and the crates of the system this runs on: Windows, or Linux on x86_64.
const linux = process.platform === 'linux';
const program = linux ? 'OpenCityBevy' : 'OpenCityBevy.exe';
const exe = join(process.env.CARGO_TARGET_DIR ?? join(ROOT, 'target'), 'release', program);
if (!existsSync(exe)) { console.error('package: build first (node tools/build-release.mjs)'); process.exit(2); }
const bytes = readFileSync(exe);
if ([homedir(), homedir().replaceAll('\\', '/')].some(name => bytes.includes(name))) {
  console.error('package: the program holds folder names of this PC; build it with node tools/build-release.mjs');
  process.exit(2);
}
execFileSync(process.execPath, [join(ROOT, 'tools/fetch-assets.mjs'), '--check', '--only', 'city'], { stdio: 'inherit' });

mkdirSync(join(out, 'assets'), { recursive: true });
copyFileSync(exe, join(out, program));
// Every folder of ours, so that a new one is never forgotten.
for (const f of readdirSync(join(ROOT, 'assets')).filter(f => f !== 'imported' && f !== 'city')) cpSync(join(ROOT, 'assets', f), join(out, 'assets', f), { recursive: true });
// The first city and the towns of towns/, as one.
execFileSync(process.execPath, [join(ROOT, 'tools/join-towns.mjs'), '--out', join(out, 'assets/city')], { stdio: 'inherit' });
// The towns' own files that the game reads beside the city: Larkhaven has no part of the joined city, so it is copied as it is.
// A missing file stops the build here, not in the game.
for (const t of readdirSync(join(ROOT, 'towns'))) {
  for (const f of ['layout.json', 'lots.json']) {
    const from = join(ROOT, 'towns', t, f);
    if (!existsSync(from)) throw new Error(`package: towns/${t}/${f} is missing; the game would load no residents and no doors`);
    mkdirSync(join(out, 'towns', t), { recursive: true });
    copyFileSync(from, join(out, 'towns', t, f));
  }
}
for (const f of ['LICENSE-MIT', 'LICENSE-APACHE', 'PROVENANCE.md']) copyFileSync(join(ROOT, f), join(out, f));
// The icon, for a shortcut; the Windows program has it inside as well.
const [icon, named] = linux ? ['opencity-512.png', 'OpenCity.png'] : ['opencity.ico', 'OpenCity.ico'];
copyFileSync(join(ROOT, 'art/icon', icon), join(out, named));

// The licences of the crates inside the program.
const meta = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', '--locked', '--filter-platform', linux ? 'x86_64-unknown-linux-gnu' : 'x86_64-pc-windows-msvc'],
  { cwd: ROOT, maxBuffer: 1 << 28, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }));
const used = new Set(meta.resolve.nodes.map(n => n.id));
const texts = new Map();
let list = '';
for (const p of meta.packages.filter(p => used.has(p.id) && p.source).sort((a, b) => a.name.localeCompare(b.name))) {
  list += `${p.name} ${p.version}  (${p.license})  ${p.repository ?? ''}\n`;
  const dir = dirname(p.manifest_path);
  for (const f of readdirSync(dir).filter(f => /^(licen[cs]e|copying|notice|unlicense)/i.test(f))) {
    let text; try { text = readFileSync(join(dir, f), 'utf8').replace(/\r/g, '').trim(); } catch { continue; }
    if (!texts.has(text)) texts.set(text, []);
    texts.get(text).push(p.name);
  }
}
writeFileSync(join(out, 'THIRD-PARTY.txt'), `The Rust crates in ${program}\n\n${list}\n${[...texts].map(([t, names]) => `${'='.repeat(80)}\n${names.join(', ')}\n${'='.repeat(80)}\n${t}\n`).join('\n')}`);

// What each version brought, for the player.
writeFileSync(join(out, 'CHANGES.txt'), readFileSync(join(ROOT, 'CHANGELOG.md'), 'utf8').replace(/\r/g, '').replace(/\n/g, linux ? '\n' : '\r\n'));

const commit = execFileSync('git', ['rev-parse', '--short=10', 'HEAD'], { cwd: ROOT, encoding: 'utf8' }).trim();
writeFileSync(join(out, 'README.txt'), `OpenCityBevy, in development (version ${commit})

Start: ${linux ? 'run ./OpenCityBevy in this folder (chmod +x OpenCityBevy if it may not run). It needs a Vulkan driver.' : 'double-click OpenCityBevy.exe.'} Loading the city takes a few seconds.
Keep the assets folder beside the program.

  WASD or arrows   walk, or drive
  Mouse            look around
  Left / right     fire or hit / aim
  Shift, Space     run, jump; handbrake in a car
  C / Q            crouch / take cover
  F                get in or out of a car, on or off a motorbike; hold it to take one from its driver
  E                use, talk
  R, mouse wheel   reload, change weapon
  V / B            punch or swing / block
  C and R          whistle, with bare hands: a guard comes to look
  C and B          throw a stone
  T / M            phone / map
  H / L / .        horn / headlights / next radio station

  On a motorbike   W gas, S brake and back, A and D lean into the turn, Space rear brake
  Swimming         C dives, Space comes up and climbs out, Shift swims faster
  Boats            F aboard and off, steer like a car; under sail W and S work the sheet
  Helicopter       Space up, Shift down, W S A D lean, Q and E turn
  Plane            W speeds up, then S lifts off; in the air W and S nose down and up, A and D bank, Q and E rudder,
                   Space and Shift throttle
  Parachute        F jumps out in the air, Space opens it
  Drive-by         in a car or on a motorbike: right mouse aims, left mouse fires, mouse wheel changes the weapon

  The story begins on the phone: when it rings, take it out with T and answer.
  Shops can be bought at their counters, homes too, and a broker on the quay sells boats and aircraft.
  The airfield is west of the city, past the fields. A helicopter for everybody stands on the pad at the bay.
  Sawgrass Tower stands downtown: a public lobby, lifts to the 30th floor where nobody is welcome, room for a helicopter
  on the roof.

  N                go on to noon, dusk or night
  U                back to the street when stuck
  F11              borderless fullscreen
  Esc or P         pause: settings, controls, save, load, quit

A gamepad works too. The other keys, and how to change them, are under Settings.
Licences: LICENSE-MIT, LICENSE-APACHE, PROVENANCE.md, THIRD-PARTY.txt.
`.replace(/\n/g, linux ? '\n' : '\r\n'));

// Plays ten seconds with no window, picture or sound, far from the repository: whatever is missing in the folder shows here.
const env = { ...process.env };
delete env.CARGO_MANIFEST_DIR;
try {
  execFileSync(join(out, program), ['--headless', '--bot', '--seconds', '10', '--seed', '1', '--limit', '120'], { cwd: tmpdir(), env, encoding: 'utf8', timeout: 180_000, stdio: ['ignore', 'pipe', 'inherit'] });
} catch (e) {
  console.error(`package: the packaged game does not run by itself (${e.status ?? e.code})\n${e.stdout ?? ''}`);
  process.exit(1);
}
console.log(`package: ${out}, plays by itself`);
