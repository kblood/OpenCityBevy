// What the texts in web/programs.json come from, each with a hash, so that a list that is out of date is seen: docs/WEB.md, "The start".
// Not seen is a change to which shader settings a material asks Bevy for (`specialize` in src/look.rs).
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

/** What makes the shader for a browser out of `retro.wesl`. */
const JOINERS = ['src/look/shader.rs', 'src/look/joined.rs'];
/** Whose shaders are in ours, and who writes them anew for the browser. */
const CRATES = ['bevy_pbr', 'bevy_core_pipeline', 'bevy_render', 'wesl', 'naga', 'wgpu-hal'];

/** Without comments, tests, blank lines and the ends of lines, which are not in the programs. */
const bare = text => text.split('#[cfg(test)]')[0].split(/\r?\n/).map(l => l.replace(/\/\/.*$/, '').trimEnd()).filter(Boolean).join('\n');

export function shaderSources(root) {
  const shaders = readdirSync(join(root, 'assets'), { recursive: true }).map(f => `assets/${f.replaceAll('\\', '/')}`)
    .filter(f => /\.(wesl|wgsl)$/.test(f) && !f.startsWith('assets/imported/')).sort();
  const from = {};
  for (const f of [...shaders, ...JOINERS]) from[f] = createHash('sha256').update(bare(readFileSync(join(root, f), 'utf8'))).digest('hex').slice(0, 16);
  const lock = readFileSync(join(root, 'Cargo.lock'), 'utf8');
  for (const name of CRATES) from[`crate ${name}`] = new RegExp(`name = "${name}"\\r?\\nversion = "([^"]+)"`).exec(lock)?.[1] ?? 'none';
  return from;
}

/** The names of what differs. */
export const differing = (a, b) => [...new Set([...Object.keys(a), ...Object.keys(b)])].filter(k => a[k] !== b[k]);

export const madeFrom = root => join(root, 'web/programs.from.json');

/** What has changed since web/programs.json was made. */
export function outOfDate(root) {
  const file = madeFrom(root);
  return existsSync(file) ? differing(JSON.parse(readFileSync(file, 'utf8')), shaderSources(root)) : ['web/programs.from.json is missing'];
}
