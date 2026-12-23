#!/usr/bin/env node
// Writes web/programs.json: the larger shader programs as the browser gets them, which the page has built while the game is still
// being fetched (docs/WEB.md, "The start").
//
//   node tools/web-programs.mjs <folder with NN.vert and NN.frag>
//
// The folder is what a look into the running game saves: every text given to `shaderSource`, by program. To be done again when a shader
// has changed. A program that is out of date does no harm, the game only starts as slowly as without it.
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

const from = process.argv[2];
if (!from) { console.error('web-programs: which folder?'); process.exit(2); }
/** Smaller ones take no time worth speaking of. */
const LARGE = 12_000;
const read = f => readFileSync(join(resolve(from), f), 'utf8');
const list = new URL('../web/programs.json', import.meta.url);
const same = (p, q) => p.vert === q.vert && p.frag === q.frag;
const all = readdirSync(resolve(from)).filter(f => f.endsWith('.frag')).sort().map(f => ({ vert: read(f.replace(/frag$/, 'vert')), frag: read(f) }));
// The page builds the present list first. What only the page asked for is out of date, so it is left out here.
const ahead = existsSync(list) ? JSON.parse(readFileSync(list, 'utf8')) : [];
const game = ahead.length && ahead.every((p, i) => all[i] && same(p, all[i])) ? all.slice(ahead.length) : all;
const programs = game.filter(p => p.vert.length + p.frag.length > LARGE).filter((p, i, them) => them.findIndex(q => same(p, q)) === i);
if (!programs.length) { console.error('web-programs: nothing there'); process.exit(1); }
writeFileSync(list, `${JSON.stringify(programs, null, 1)}\n`);
console.log(`web-programs: ${programs.length} programs, ${programs.map(p => p.frag.length).join(', ')} letters; ${programs.filter(p => !ahead.some(q => same(p, q))).length} new`);
