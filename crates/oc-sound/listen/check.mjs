// node check.mjs <page folder>/ : links and logic of the play-8 page, without a browser and without sound.
import { readFileSync, readdirSync, statSync } from 'node:fs';
import vm from 'node:vm';
const dir = process.argv[2];
const html = readFileSync(dir + 'index.html', 'utf8');
const bad = []; const want = (ok, what) => { console.log(ok ? 'ok  ' : 'FAIL', what); if (!ok) bad.push(what); };
const code = html.split('<script>')[1].split('</script>')[0];
class El {
  constructor(tag) { this.tag = tag; this.children = []; this.dataset = {}; this.attrs = {}; this.on = new Set(); this.classList = { add: c => this.on.add(c), remove: c => this.on.delete(c) }; this.parts = {}; }
  append(...x) { this.children.push(...x); }
  setAttribute(k, v) { this.attrs[k] = String(v); }
  walk() { return this.children.filter(c => c instanceof El).flatMap(c => [c, ...c.walk()]); }
  querySelector(s) { return this.walk().find(e => e.className === s.slice(1)); }
  select() {} scrollIntoView() {}
}
const ids = {}; for (const m of html.split('<script>')[0].matchAll(/id="(\w+)"/g)) ids[m[1]] = new El('#' + m[1]);
const store = { 'opencity-lyde': '{"pistol":"god"}' }; const plays = []; let made = 0;
class Audio { constructor() { made++; this.h = {}; } pause() { this.paused = true; } play() { plays.push(this.src); return Promise.resolve(); } addEventListener(k, f) { this.h[k] = f; } }
const doc = { getElementById: i => ids[i], createElement: t => new El(t), querySelectorAll: s => s === 'h2 small' ? ids.list.walk().filter(e => e.tag === 'small') : [], execCommand: () => true };
let copied = '';
const ctx = vm.createContext({ document: doc, Audio, localStorage: { getItem: k => store[k] ?? null, setItem: (k, v) => { store[k] = v; } }, navigator: { clipboard: { writeText: async t => { copied = t; } } }, setTimeout: () => 0, console });
vm.runInContext(code + ';globalThis.S = SOUNDS; globalThis.P = player;', ctx);
const S = ctx.S, rows = ids.list.walk().filter(e => e.tag === 'li');
const files = readdirSync(dir).filter(f => f !== 'index.html');
want(S.length > 150 && rows.length === S.length, `${S.length} sounds and ${rows.length} rows`);
want(new Set(S.map(s => s.id)).size === S.length && new Set(S.map(s => s.title + s.note + s.group)).size === S.length, 'no sound twice');
want(S.every(s => s.title && s.group && /^[a-z0-9-]+\.mp3$/.test(s.file)), 'every sound has a title, a group and a plain file name');
const gone = S.filter(s => !files.includes(s.file) || statSync(dir + s.file).size < 5000).map(s => s.file), loose = files.filter(f => !S.some(s => s.file === f));
want(!gone.length && !loose.length, `every link has its file and every file its link ${[...gone, ...loose]}`);
want(files.every(f => { const b = readFileSync(dir + f); return b.toString('latin1', 0, 3) === 'ID3' || b[0] === 0xff && (b[1] & 0xe6) === 0xe2; }), 'every file is an MP3');
const nav = ids.jump.children, heads = ids.list.walk().filter(e => e.tag === 'h2').map(e => '#' + e.id);
want(nav.length === heads.length && nav.every((n, i) => n.href === heads[i]), `the ${nav.length} group links: ${nav.map(n => n.textContent).join(', ')}`);
want(made === 1 && !plays.length && !ctx.P.src && ctx.P.preload === 'none' && ctx.P.volume === 0.5 && !/<audio|autoplay/i.test(html), 'nothing plays by itself, half volume');
for (const li of rows) li.querySelector('.play').onclick();
want(plays.every((p, i) => p === S[i].file) && plays.length === S.length && rows.filter(r => r.on.has('playing')).length === 1, 'each play button asks for its own file; one at a time');
ids.stop.onclick(); want(!rows.some(r => r.on.has('playing')), 'the stop button');
rows[0].querySelector('.vote').children[1].onclick();
await ids.copy.onclick();
want(copied.startsWith(`OpenCity-lyde, play-8: 1 af ${S.length} har fået svar\n\nSkift den (1):\n- ${S[0].group}: ${S[0].title} [${S[0].id}]`), 'the answers as text');
want(store['opencity-lyde'] === '{"pistol":"god"}' && store['opencity-lyde-play-8'] === `{"${S[0].id}":"skift"}`, 'the answers to the old page are left alone');
want(!/https?:|src="|C:\\|E:\\/.test(html), 'no links to anything outside the folder');
console.log(bad.length ? `FAILED ${bad.length}` : 'PASS'); process.exitCode = bad.length ? 1 : 0;
