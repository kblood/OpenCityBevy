// node check.mjs <page folder> : links and logic of the page, without a browser and without sound.
import { readFileSync, readdirSync, statSync } from 'node:fs';
import vm from 'node:vm';
const dir = process.argv[2].replace(/\/?$/, '/');
const html = readFileSync(dir + 'index.html', 'utf8');
const bad = []; const want = (ok, what) => { console.log(ok ? 'ok  ' : 'FAIL', what); if (!ok) bad.push(what); };
const code = readFileSync(dir + 'loops.js', 'utf8') + html.split('<script>')[1].split('</script>')[0];
class El {
  constructor(tag) { this.tag = tag; this.children = []; this.dataset = {}; this.attrs = {}; this.on = new Set(); this.classList = { add: c => this.on.add(c), remove: (...c) => c.forEach(c => this.on.delete(c)), contains: c => this.on.has(c) }; }
  append(...x) { this.children.push(...x); }
  setAttribute(k, v) { this.attrs[k] = String(v); }
  walk() { return this.children.filter(c => c instanceof El).flatMap(c => [c, ...c.walk()]); }
  querySelector(s) { return this.walk().find(e => e.className === s.slice(1)); }
  select() {} scrollIntoView() {}
}
const ids = {}; for (const m of html.split('<script')[0].matchAll(/id="(\w+)"/g)) ids[m[1]] = new El('#' + m[1]);
const store = {}, plays = [], rounds = []; let made = 0, desks = 0, copied = '';
class Audio { constructor() { made++; this.h = {}; } pause() { this.paused = true; } play() { plays.push(this.src); return Promise.resolve(); } addEventListener(k, f) { this.h[k] = f; } }
class AudioContext {
  constructor() { desks++; } resume() {} createGain() { return { gain: {}, connect() {} }; }
  async decodeAudioData(b) { return { bytes: b.byteLength, head: String.fromCharCode(...new Uint8Array(b, 0, 4)) }; }
  createBufferSource() { const r = { connect() {}, start() { r.on = true; }, stop() { r.on = false; } }; rounds.push(r); return r; }
}
const document = { getElementById: i => ids[i], createElement: t => new El(t), querySelectorAll: s => s === 'h2 small' ? ids.list.walk().filter(e => e.tag === 'small') : [], execCommand: () => true };
const ctx = vm.createContext({ document, Audio, AudioContext, atob, Uint8Array, localStorage: { getItem: k => store[k] ?? null, setItem: (k, v) => { store[k] = v; } }, navigator: { clipboard: { writeText: async t => { copied = t; } } }, setTimeout: () => 0, console });
vm.runInContext(code + ';globalThis.S = SOUNDS; globalThis.P = player; globalThis.L = LOOPS;', ctx);
const S = ctx.S, by = Object.fromEntries(S.map(s => [s.id, s]));
const rows = ids.list.walk().filter(e => e.tag === 'li');
const files = readdirSync(dir).filter(f => f.endsWith('.wav')), all = readdirSync(dir);
const table = readFileSync(new URL('../src/table.rs', import.meta.url), 'utf8');
const list = JSON.parse(readFileSync(new URL('sound-3.json', import.meta.url), 'utf8'));
const made3 = [...table.matchAll(/(once|lasting)\("(\w+)", Made\(things::/g)].map(m => m[2]);
want(made3.length === 39 && [...made3].sort().join() === list.map(s => s.sound).sort().join(), `the ${made3.length} new sounds of the table, each once`);
want(rows.length === S.length && new Set(rows.map(r => r.id)).size === S.length, `${rows.length} rows`);
want(S.every(s => s.title && s.note && s.group), 'every sound has a title, a group and a use');
want(S.every(s => files.includes(s.file) && statSync(dir + s.file).size > 5000) && files.length === S.length && all.length === S.length + 2, 'every link has its file and every file its link');
want(files.every(f => { const b = readFileSync(dir + f); return b.toString('latin1', 0, 4) === 'RIFF' && b.readUInt32LE(40) === b.length - 44; }), 'every file is a whole WAV');
const heads = ids.list.walk().filter(e => e.tag === 'h2');
want(ids.jump.children.every((n, i) => n.href === '#' + heads[i].id) && heads.length === ids.jump.children.length, `groups: ${ids.jump.children.map(n => n.textContent).join(', ')}`);
want(rows.slice(0, 6).every(r => by[r.dataset.id].ask) && S.filter(s => s.ask).length === 6 && rows.filter(r => r.querySelector('.say')).length === 6, `first, with a question: ${rows.slice(0, 6).map(r => r.dataset.title).join(', ')}`);
want(ids.list.walk().filter(e => e.tag === 'a').length === 6 && ids.list.walk().filter(e => e.tag === 'a').every(a => rows.some(r => '#' + r.id === a.href)), 'the groups point to them');
const lasting = [...table.matchAll(/lasting\("(\w+)", Made\(things::/g)].map(m => m[1]).sort();
want(list.filter(s => by[s.id].loop).map(s => s.sound).sort().join() === lasting.join() && rows.every(r => !!r.querySelector('.go-row').querySelector('.loop') === by[r.dataset.id].loop), `a loop button on the ${lasting.length} lasting ones`);
want(made === 1 && !desks && !plays.length && !ctx.P.src && ctx.P.preload === 'none' && ctx.P.volume === 0.5 && !/<audio|autoplay/i.test(html), 'nothing plays by itself, half volume');
for (const r of rows) r.querySelector('.go-row').querySelector('.play').onclick();
want(plays.every((p, i) => p === by[rows[i].dataset.id].file) && plays.length === S.length && rows.filter(r => r.on.has('playing')).length === 1, 'each play button asks for its own file; one at a time');
const tick = () => new Promise(r => setImmediate(r));
const again = rows.filter(r => by[r.dataset.id].loop).map(r => [r, r.querySelector('.go-row').querySelector('.loop')]);
for (const [, b] of again) { b.onclick(); await tick(); }
want(rounds.length === again.length && rounds.filter(r => r.on).length === 1 && rounds.every(r => r.loop && r.buffer.head === 'fLaC') && desks === 1 && rows.filter(r => r.on.has('looping') || r.on.has('playing')).length === 1, 'each loop button repeats its own round; one at a time');
again.at(-1)[1].onclick(); want(!rounds.some(r => r.on) && !rows.some(r => r.on.has('looping')), 'the loop button stops it again');
again[0][1].onclick(); await tick(); ids.stop.onclick(); want(!rounds.some(r => r.on) && !rows.some(r => r.on.has('looping')), 'the stop button');
again[0][1].onclick(); again[0][1].onclick(); await tick(); want(!rounds.some(r => r.on), 'a loop stopped before it began stays silent');
rows[0].querySelector('.vote').children[1].onclick();
const say = rows[1].querySelector('.say'); say.value = 'Mere dybe'; say.oninput();
await ids.copy.onclick();
want(copied.includes(`2 af ${S.length} har fået svar\n\nSkift den (1):\n- ${by[rows[0].dataset.id].group}: ${rows[0].dataset.title}`) && copied.includes(`Svar på spørgsmålene:\n- `) && copied.endsWith('Mere dybe'), 'the answers as text');
want(Object.keys(store).length === 1 && JSON.parse(store['opencity-lyde-sound-3']).votes[rows[0].dataset.id] === 'skift', 'the answers are kept');
want(!/https?:|C:\\|E:\\/.test(html), 'no links to anything outside the folder');
console.log(bad.length ? `FAILED ${bad.length}` : 'PASS'); process.exitCode = bad.length ? 1 : 0;
