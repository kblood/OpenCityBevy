// The licences of the crates inside a program, as one text.
import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

/** Every crate of the workspace at `root` for `platform` that is not ours: its name, version, licence and home, and then each text once. */
export function licences(root, platform, title) {
  const meta = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', '--locked', '--filter-platform', platform],
    { cwd: root, maxBuffer: 1 << 28, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'], windowsHide: true }));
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
  const line = '='.repeat(80);
  return `${title}\n\n${list}\n${[...texts].map(([text, names]) => `${line}\n${names.join(', ')}\n${line}\n${text}\n`).join('\n')}`;
}
