// Fetches the game, keeps the player's files, and shows what the game says about itself. The game knows only `globalThis.opencity`:
// crates/oc-platform/src/web.rs has the other side of it.

const $ = (id) => document.getElementById(id);

// ---- what is shown ------------------------------------------------------------------------------------------------------

/** The three things that go on beside each other at the start, each 0 to 1, and how much of the bar each is. */
const SHARES = { files: 0.3, shaders: 0.3, city: 0.4 };
const parts = { files: 0, shaders: 0, city: 0 };
function bar(which, part) {
  parts[which] = Math.max(parts[which], Math.min(part, 1));
  const all = Object.entries(SHARES).reduce((sum, [name, share]) => sum + share * parts[name], 0);
  $('bar').style.setProperty('--part', all);
  $('bar').ariaValueNow = Math.round(all * 100);
  $('words').textContent = parts.files < 1 ? 'Fetching the game' : parts.city < 1 ? 'Building the city' : 'Preparing the graphics';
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
  shelf.onclose = () => { shelf = null; };
  const files = () => shelf.transaction('files').objectStore('files');
  const [names, bodies] = await Promise.all([asked(files().getAllKeys()), asked(files().getAll())]);
  return names.map((name, i) => [name, bodies[i]]);
}
/** By name what became of the last thing done with a file: null while it goes on, no text if it is stored, otherwise why it is not. */
const fates = new Map();
let turns = 0;
function keep(name, bytes) {
  const mine = ++turns;
  const end = (why) => {
    if (why) console.warn(`${name} is not kept: ${why}`);
    // A later one under the same name speaks for itself.
    if (fates.get(name)?.turn === mine) fates.set(name, { turn: mine, end: why });
  };
  fates.set(name, { turn: mine, end: null });
  if (!shelf) return end('this browser stores nothing for this page');
  try {
    // Stored is what lies on the disk, not what the browser only means to write.
    const all = shelf.transaction('files', 'readwrite', { durability: 'strict' });
    all.oncomplete = () => end('');
    all.onabort = () => end(String(all.error ?? 'the browser gave up'));
    // The bytes lie in the game's own memory, which goes on without waiting.
    if (bytes) all.objectStore('files').put(bytes.slice(), name);
    else all.objectStore('files').delete(name);
  } catch (e) {
    end(String(e));
  }
}
const kept = (name) => (fates.has(name) ? fates.get(name).end ?? undefined : '');
/** A picture that the player has taken for their own use. */
function give(name, bytes) {
  const link = document.createElement('a');
  link.href = URL.createObjectURL(new Blob([bytes.slice()]));
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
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
      bar('files', (came / whole) * 0.95);
      on.enqueue(part);
    },
  });
  return answer.body.pipeThrough(count).pipeThrough(new DecompressionStream('gzip'));
}
const bytes = async (stream) => new Uint8Array(await new Response(stream).arrayBuffer());

// ---- the shaders ---------------------------------------------------------------------------------------------------------
// On Windows a browser needs many seconds for our larger shaders. The game asks for one after the other and everything stands still
// meanwhile. But the browser remembers what it has built, whoever asked for it. So the page asks for all of them at once while the files
// are still coming, and the game draws nothing before they are there. web/programs.json is made by tools/web-programs.mjs.

let building = false;
/** Longer than this the game does not wait: it then builds what is missing itself. */
const PATIENCE = 90_000;
/** What the game's graphics library (glow) switches on. A browser only takes a shader again that was built with the same things switched on. */
const EXTENSIONS = ['EXT_color_buffer_float', 'EXT_color_buffer_half_float', 'EXT_disjoint_timer_query_webgl2', 'EXT_float_blend', 'EXT_texture_compression_bptc',
  'EXT_texture_compression_rgtc', 'EXT_texture_filter_anisotropic', 'OES_texture_float_linear', 'OES_texture_half_float_linear', 'OVR_multiview2',
  'WEBGL_compressed_texture_astc', 'WEBGL_compressed_texture_etc', 'WEBGL_compressed_texture_etc1', 'WEBGL_compressed_texture_pvrtc',
  'WEBGL_compressed_texture_s3tc', 'WEBGL_compressed_texture_s3tc_srgb', 'WEBGL_debug_renderer_info', 'WEBGL_debug_shaders', 'WEBGL_lose_context'];
async function buildAhead(gl, programs) {
  for (const name of EXTENSIONS) gl.getExtension(name);
  const side = gl.getExtension('KHR_parallel_shader_compile');
  // Without it the browser would stand still here instead of there.
  if (!side) return;
  const since = performance.now();
  const going = programs.map(({ vert, frag }) => {
    const program = gl.createProgram();
    for (const [kind, text] of [[gl.VERTEX_SHADER, vert], [gl.FRAGMENT_SHADER, frag]]) {
      const shader = gl.createShader(kind);
      gl.shaderSource(shader, text);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    return program;
  });
  for (;;) {
    const done = going.filter((program) => gl.getProgramParameter(program, side.COMPLETION_STATUS_KHR)).length;
    const took = performance.now() - since;
    if (done === going.length || gl.isContextLost() || took > PATIENCE) return;
    // Nobody says how far one is, so the bar goes by the time, ever slower, and by those that are finished.
    bar('shaders', Math.max(done / going.length, 0.95 * (1 - Math.exp(-took / 8000))));
    await new Promise((on) => setTimeout(on, 100));
  }
}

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
// The game's own way out has taken the wish back before this comes.
let shrunk = false;
document.addEventListener('fullscreenchange', () => { if (!document.fullscreenElement && wish.screen) { wish.screen = false; shrunk = true; } });
document.addEventListener('visibilitychange', () => { if (document.hidden) ears?.suspend().catch(() => {}); else if (ears) listen(); });

/** For the shaders, and to see whether there is any. On a canvas of its own: the first request decides what the game's own can do. */
const gl = document.createElement('canvas').getContext('webgl2', { antialias: false });
function missing() {
  const lacks = [];
  if (typeof WebAssembly !== 'object') lacks.push('WebAssembly');
  if (typeof DecompressionStream !== 'function') lacks.push('DecompressionStream');
  if (!gl) lacks.push('WebGL 2 (is hardware acceleration switched off?)');
  return lacks;
}

/** `?--bot&--seed&5&OPENCITY_MUTE=1`: arguments and variables, as on a command line. */
const given = location.search.slice(1).split('&').filter(Boolean).map(decodeURIComponent);
const variables = new Map(given.filter((g) => /^[A-Z_]+=/.test(g)).map((g) => [g.slice(0, g.indexOf('=')), g.slice(g.indexOf('=') + 1)]));

async function start() {
  const lacks = missing();
  if (lacks.length) return stop(`This browser cannot run the game. It lacks: ${lacks.join(', ')}.\n\nA current Chrome, Edge or Firefox on a PC can.`);
  const list = await (await fetch('files.json', { cache: 'no-cache' })).json();
  whole = [list.module, ...list.packs, ...(list.programs ? [list.programs] : [])].reduce((sum, f) => sum + f.size, 0);
  if (list.programs) {
    building = true;
    fetched(list.programs).then((s) => new Response(s).json()).then((programs) => buildAhead(gl, programs))
      .catch((e) => console.warn(`No shaders ahead: ${e}`)).finally(() => { building = false; bar('shaders', 1); });
  } else bar('shaders', 1);
  const saves = openShelf().catch((e) => (console.warn(`Nothing will be kept: ${e}`), []));
  const packs = Promise.all(list.packs.map(async (p) => [p.under, await bytes(await fetched(p))]));
  // Compiled while it still comes.
  const module = fetched(list.module).then((s) => WebAssembly.compileStreaming(new Response(s, { headers: { 'content-type': 'application/wasm' } })));
  const [{ default: init }, compiled, loaded, files] = await Promise.all([import(`./${list.script}`), module, packs, saves]);

  let ready = [...loaded, ['', packed(files)]];
  globalThis.opencity = {
    takePacks: () => { const all = ready; ready = []; return all; },
    keep,
    kept,
    give,
    soundWanted,
    sound,
    decode,
    rest,
    arguments: () => given.filter((g) => !/^[A-Z_]+=/.test(g)),
    variable: (name) => variables.get(name),
    stopped: stop,
    left: () => stop('Thank you for playing.'),
    building: () => building,
    shrunk: () => { const was = shrunk; shrunk = false; return was; },
    loading: (part) => bar('city', part),
    drawing: () => { $('page').hidden = true; $('city').focus(); gl.getExtension('WEBGL_lose_context')?.loseContext(); },
  };
  bar('files', 1);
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
