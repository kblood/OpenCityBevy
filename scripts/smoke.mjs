#!/usr/bin/env node
// THROW-AWAY: draws the contact sheets of the figures on the CPU, in place of the game's smoke.
import { spawnSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { join, resolve } from 'node:path';

const out = resolve(process.argv[process.argv.indexOf('--out') + 1]);
mkdirSync(out, { recursive: true });
let failed = false;
for (const name of ['pastimes', 'pavement', 'street', 'walk', 'acts', 'rides']) {
  const { status } = spawnSync('cargo', ['run', '--release', '--locked', '-p', 'oc-figures', '--example', 'sheet', '--', name, join(out, `${name}.png`)], { stdio: 'inherit' });
  failed ||= status !== 0;
}
process.exitCode = failed ? 1 : 0;
