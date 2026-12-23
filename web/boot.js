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
  document.exitPointerLock?.();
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
