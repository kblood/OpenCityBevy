#!/usr/bin/env node
// Builds the release program without the folder names of this PC in it.
//
//   node tools/build-release.mjs [more cargo arguments]
//
// Panic messages carry source paths. The names are worked out here at build time, so they are written nowhere in the repository.
import { spawnSync } from 'node:child_process';
import { homedir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const cargoHome = process.env.CARGO_HOME ?? join(homedir(), '.cargo');
const rustupHome = process.env.RUSTUP_HOME ?? join(homedir(), '.rustup');
// The last prefix that fits wins, so the widest comes first.
const names = [[homedir(), 'home'], [rustupHome, 'rust'], [cargoHome, 'cargo'], [ROOT, 'opencity-bevy']];
const flags = names.map(([from, to]) => `--remap-path-prefix=${from}=${to}`);
const triple = /host: (\S+)/.exec(spawnSync('rustc', ['-vV'], { encoding: 'utf8', cwd: ROOT }).stdout ?? '')?.[1];
if (!triple) { console.error('build-release: rustc was not found'); process.exit(2); }
// Cargo joins this list with the one in .cargo/config.toml, which stays in force.
const config = `target.${triple}.rustflags=${JSON.stringify(flags)}`;
const run = spawnSync('cargo', ['build', '--release', '--config', config, ...process.argv.slice(2)], { cwd: ROOT, stdio: 'inherit' });
process.exit(run.status ?? 1);
