// Fetches the game, keeps the player's files, and shows what the game says about itself. The game knows only `globalThis.opencity`:
// crates/oc-platform/src/web.rs has the other side of it.

const $ = (id) => document.getElementById(id);

// ---- what is shown ------------------------------------------------------------------------------------------------------

function bar(part, words) {
  $('bar').firstElementChild.style.width = `${Math.round(part * 100)}%`;
  $('bar').ariaValueNow = Math.round(part * 100);
  if (words) $('words').textContent = words;
}
let over = false;
/** The game is not going on. The first reason stays: later ones only follow from it. */
function stop(words) {
  if (over) return;
  over = true;
  document.exitPointerLock();
  ears?.close().catch(() => {});
  $('page').hidden = false;
  document.body.classList.add('stopped');
  $('words').textContent = words;
  $('again').hidden = false;
  $('again').focus();
}
$('again').onclick = () => location.reload();

// ---- the player's files -------------------------------------------------------------------------------------------------
// In the browser's IndexedDB. The game has them all in memory and writes through.

const asked = (request) => new Promise((yes, no) => { request.onsuccess = () => yes(request.result); request.onerror = () => no(request.error); });
let shelf = null;
async function openShelf() {
  const open = indexedDB.open('OpenCityBevy', 1);
  open.onupgradeneeded = () => open.result.createObjectStore('files');
  shelf = await asked(open);
  const files = () => shelf.transaction('files').objectStore('files');
  const [names, bodies] = await Promise.all([asked(files().getAllKeys()), asked(files().getAll())]);
  return names.map((name, i) => [name, bodies[i]]);
}
function keep(name, bytes) {
  if (!shelf) return;
  const to = shelf.transaction('files', 'readwrite').objectStore('files');
  // The bytes lie in the game's own memory, which goes on without waiting.
  const done = bytes ? to.put(bytes.slice(), name) : to.delete(name);
  done.onerror = () => console.warn(`${name} is not kept: ${done.error}`);
}

// ---- fetching -----------------------------------------------------------------------------------------------------------

let came = 0;
let whole = 1;
/** A file that is packed with gzip here, so that it is small from any server. */
async function fetched({ file, size }) {
  const answer = await fetch(file);
  if (!answer.ok) throw new Error(`${file}: the server says ${answer.status}`);
  const count = new TransformStream({
    transform(part, on) {
      came += part.byteLength;
      bar(Math.min(came / whole, 1) * 0.5);
      on.enqueue(part);
    },
  });
  return answer.body.pipeThrough(count).pipeThrough(new DecompressionStream('gzip'));
}
const bytes = async (stream) => new Uint8Array(await new Response(stream).arrayBuffer());

// ---- sound --------------------------------------------------------------------------------------------------------------
// The game mixes everything itself and hands over what is wanted after each picture. No page may make a sound before the first click or key.

const RATE = 48000;
let ears = null;
/** Up to which frame of the sound's own clock there is sound. */
let filled = 0;
let [lastAsked, longest] = [0, 0.03];

function listen() {
  ears ??= new AudioContext({ sampleRate: RATE });
  if (ears.state === 'suspended' && !document.hidden) ears.resume().catch(() => {});
}
/** So much ahead that the next picture may be late: as the slowest of the last ones, and half as much again. */
function soundWanted() {
  if (ears?.state !== 'running') return undefined;
  const now = ears.currentTime;
  longest = Math.max(Math.min(now - lastAsked, 0.15), longest * 0.98);
  lastAsked = now;
  if (filled < (now + 0.005) * RATE) filled = Math.ceil((now + 0.02) * RATE);
  return Math.max(0, Math.ceil((now + 0.05 + longest * 1.5) * RATE) - filled);
}
function sound(wave) {
  const frames = wave.length / 2;
  const piece = ears.createBuffer(2, frames, RATE);
  for (const side of [0, 1]) {
    const to = piece.getChannelData(side);
    for (let i = 0; i < frames; i++) to[i] = wave[i * 2 + side];
  }
  const source = ears.createBufferSource();
  source.buffer = piece;
  source.connect(ears.destination);
  source.start(filled / RATE);
  filled += frames;
}

/** The rate a file was made with, so that nothing is made longer than it is: from the head of a WAV or of Ogg Vorbis. */
function rateOf(bytes) {
  const head = new DataView(bytes.buffer, bytes.byteOffset, Math.min(bytes.length, 200));
  if (head.getUint32(0) === 0x52494646) return head.getUint32(24, true);
  for (let i = 0; i + 16 < head.byteLength; i++) if (head.getUint32(i) === 0x01766f72 && head.getUint32(i + 3) === 0x72626973) return head.getUint32(i + 12, true);
  return RATE;
}
async function decode(bytes) {
  try {
    const rate = rateOf(bytes);
    const heard = await new OfflineAudioContext(1, 1, rate).decodeAudioData(bytes.slice().buffer);
    const channels = Math.min(heard.numberOfChannels, 2);
    if (channels === 1) return [heard.getChannelData(0), 1, rate];
    const [left, right, both] = [heard.getChannelData(0), heard.getChannelData(1), new Float32Array(heard.length * 2)];
    for (let i = 0; i < left.length; i++) [both[i * 2], both[i * 2 + 1]] = [left[i], right[i]];
    return [both, 2, rate];
  } catch {
    return undefined;
  }
}
let turn = Promise.resolve();
const rest = () => (turn = turn.then(() => new Promise((on) => setTimeout(on, 0))));

// ---- the mouse, the whole screen, and a tab nobody sees ------------------------------------------------------------------
// The game asks for the mouse and for the whole screen when it wants them. A browser only grants it right after a click or a key, and takes
// both back with Escape without telling the game. So the page remembers what was asked for, tries again, and passes the Escape on.

const canvas = $('city');
const wish = { mouse: false, screen: false };
let escaped = 0;
const grasp = canvas.requestPointerLock.bind(canvas);
const fill = canvas.requestFullscreen?.bind(canvas);
// Older browsers return nothing here, newer ones a promise that may say no.
const tryMouse = () => Promise.resolve(grasp()).catch(() => {});
const letGo = document.exitPointerLock.bind(document);
canvas.requestPointerLock = () => ((wish.mouse = true), tryMouse());
document.exitPointerLock = () => ((wish.mouse = false), letGo());
if (fill) canvas.requestFullscreen = (how) => ((wish.screen = true), fill(how).catch(() => {}));
const shrink = document.exitFullscreen?.bind(document);
if (shrink) document.exitFullscreen = () => ((wish.screen = false), document.fullscreenElement ? shrink().catch(() => {}) : Promise.resolve());

function touched(e) {
  if (over || e.code === 'Escape') return;
  if (globalThis.opencity) listen();
  if (wish.mouse && !document.pointerLockElement) tryMouse();
  if (wish.screen && !document.fullscreenElement) fill?.().catch(() => {});
}
for (const kind of ['pointerdown', 'pointerup', 'keydown']) addEventListener(kind, touched, true);
addEventListener('keydown', (e) => { if (e.code === 'Escape' && e.isTrusted) escaped = performance.now(); }, true);

function press(code) {
  for (const kind of ['keydown', 'keyup']) canvas.dispatchEvent(new KeyboardEvent(kind, { code, key: code, bubbles: true, cancelable: true }));
}
document.addEventListener('pointerlockchange', () => {
  if (document.pointerLockElement || !wish.mouse || over) return;
  // Taken back by the browser. The game has only heard of it if the key came through as well, or if the whole window lost the keyboard.
  setTimeout(() => { if (wish.mouse && !document.pointerLockElement && document.hasFocus() && performance.now() - escaped > 300) press('Escape'); }, 100);
});
document.addEventListener('fullscreenchange', () => { if (!document.fullscreenElement) wish.screen = false; });
document.addEventListener('visibilitychange', () => { if (document.hidden) ears?.suspend().catch(() => {}); else if (ears) listen(); });

function missing() {
  const lacks = [];
  if (typeof WebAssembly !== 'object') lacks.push('WebAssembly');
  if (typeof DecompressionStream !== 'function') lacks.push('DecompressionStream');
  // Asked on another canvas: the first request decides what the game's own can do.
  const gl = document.createElement('canvas').getContext('webgl2');
  if (!gl) lacks.push('WebGL 2 (is hardware acceleration switched off?)');
  gl?.getExtension('WEBGL_lose_context')?.loseContext();
  return lacks;
}

/** `?--bot&--seed&5&OPENCITY_MUTE=1`: arguments and variables, as on a command line. */
const given = location.search.slice(1).split('&').filter(Boolean).map(decodeURIComponent);
const variables = new Map(given.filter((g) => /^[A-Z_]+=/.test(g)).map((g) => [g.slice(0, g.indexOf('=')), g.slice(g.indexOf('=') + 1)]));

async function start() {
  const lacks = missing();
  if (lacks.length) return stop(`This browser cannot run the game. It lacks: ${lacks.join(', ')}.\n\nA current Chrome, Edge or Firefox on a PC can.`);
  const list = await (await fetch('files.json', { cache: 'no-cache' })).json();
  whole = [list.module, ...list.packs].reduce((sum, f) => sum + f.size, 0);
  const saves = openShelf().catch((e) => (console.warn(`Nothing will be kept: ${e}`), []));
  const packs = Promise.all(list.packs.map(async (p) => [p.under, await bytes(await fetched(p))]));
  // Compiled while it still comes.
  const module = fetched(list.module).then((s) => WebAssembly.compileStreaming(new Response(s, { headers: { 'content-type': 'application/wasm' } })));
  const [{ default: init }, compiled, loaded, kept] = await Promise.all([import(`./${list.script}`), module, packs, saves]);

  let ready = [...loaded, ['', packed(kept)]];
  globalThis.opencity = {
    takePacks: () => { const all = ready; ready = []; return all; },
    keep,
    soundWanted,
    sound,
    decode,
    rest,
    arguments: () => given.filter((g) => !/^[A-Z_]+=/.test(g)),
    variable: (name) => variables.get(name),
    stopped: stop,
    left: () => stop('Thank you for playing.'),
    loading: (part) => bar(0.5 + part * 0.5, 'Building the city'),
    drawing: () => { $('page').hidden = true; $('city').focus(); },
  };
  bar(0.5, 'Building the city');
  // The bar is drawn before the game takes the browser's time.
  await new Promise((on) => setTimeout(on, 50));
  await init({ module_or_path: compiled });
}

/** The kept files in the form of the packs: crates/oc-platform/src/store.rs. */
function packed(files) {
  const words = new TextEncoder();
  const names = files.map(([name]) => words.encode(name));
  const head = 8 + names.reduce((sum, n) => sum + 8 + n.length, 0);
  const out = new Uint8Array(head + files.reduce((sum, [, b]) => sum + b.length, 0));
  const view = new DataView(out.buffer);
  out.set(words.encode('OCP1'));
  view.setUint32(4, files.length, true);
  let [at, body] = [8, head];
  files.forEach(([, b], i) => {
    view.setUint32(at, names[i].length, true);
    out.set(names[i], at + 4);
    view.setUint32(at + 4 + names[i].length, b.length, true);
    at += 8 + names[i].length;
    out.set(b, body);
    body += b.length;
  });
  return out;
}

addEventListener('error', (e) => stop(`The game had to stop.\n\n${e.message}`));
addEventListener('unhandledrejection', (e) => stop(`The game had to stop.\n\n${e.reason?.message ?? e.reason}`));
start().catch((e) => stop(`The game could not be started.\n\n${e?.message ?? e}`));
