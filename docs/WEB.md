# The game in a browser

What it takes to run this game in a desktop browser through WebAssembly (`wasm32-unknown-unknown`). Written before the port from the
source of Bevy 0.20.1 and wgpu 30 and from our own code; figures marked "expected" are not measured yet.

## Graphics: WebGL2

Our look needs little. The shaders (`assets/sky/*.wesl`, `assets/water/water.wesl`) use uniform buffers, array textures, `textureLoad`,
`pack4x8unorm` and flat interpolation; no compute, no storage buffers. The largest textures are 4096 x 4096 (two channels). WebGL2 has
all of that, on more machines than WebGPU, so it comes first. WebGPU is another feature of the same build and may be tried for speed.

**One thing does not fit.** A WebGL2 browser need only allow 12 uniform buffers in the fragment stage. Bevy's own view takes 7 and its
mesh 1 or 2; `Retro` takes 5 more. On the web these five become one buffer. The desktop keeps its five, which change at different times.

**What it costs.** Without storage buffers Bevy draws in batches of at most 4 KB of mesh data, and every call goes through JavaScript.
Many different meshes in sight are therefore dearer than on the desktop. This is what decides the frame time.

## One thread

Threads in WebAssembly need shared memory. That needs two headers on the page (COOP and COEP), which plain static hosts often cannot set,
and a standard library built anew with an unstable compiler. All systems together take about 3.6 ms on the desktop
([COSTS.md](COSTS.md)); expected two to three times that on one thread in a browser, still inside a frame of 33 ms. So: one thread.

It follows that loading, which uses six threads and more on the desktop, is done in steps between pictures, and sounds are decoded by
the browser, which does that beside the page.

## What the browser has not got

| The game uses | In the browser |
|---|---|
| files (about 25 places in the game itself) | a store in memory, filled from packs before the game starts |
| saves, settings, photos | the same store, written through to the browser's storage |
| "Game saved" | said when the browser has stored the file (`fs::kept`), which it does while the game goes on |
| large pictures from the camera | handed to the player as downloads |
| `Instant`, `SystemTime` | the browser's clock |
| threads (loading, baking, photos) | the same work in line or in steps |
| sleeping at the end of a frame (the frame limit) | the browser's own pace; a frame is left out instead |
| arguments and variables | the part of the address after `?` |
| the box with the reason after a crash | the same text on the page |

All of it is behind one small crate, `oc-platform`. On the desktop that crate only passes on the standard library's own names.

## Download and memory

| Part | Raw | Brotli |
|---|--:|--:|
| City export | 31.5 MB | 1.3 MB |
| Cars, boats, aircraft, missions, shaders | 8.3 MB | 0.9 MB |
| Sound | 39.6 MB | 39.4 MB |
| Program | expected 35 to 50 MB | expected 8 to 12 MB |

Everything but the sound is expected at 10 to 15 MB, so the game can be played well under the goal of 25 MB. Sound comes after the
start, each file when it is first wanted. Memory: expected 0.6 to 1 GB.

## The start

On Windows a browser hands shaders to Direct3D's compiler, which is slow with large ones. Measured with an RTX 3080 Ti, Chrome held to half
the cores: 21 to 31 of the 32 to 45 seconds to the title were spent on four programs, two of them `retro.wesl`, one after the other, with
the page standing still. Built side by side they take 12 seconds, and a program that the browser has built once comes back in no time.
With all that follows here the title is there after 12.3 to 13.5 seconds in six runs out of seven and after 20.4 in one, in the same
browser that has not seen the game before and with the files on the same machine: a download comes on top.
With play-32 it is 13.7 to 15.2 seconds in three runs, and 14.6 in one with the files coming at 50 Mbit/s: the shaders are built while
they come. A second start in the same browser takes 7 to 8.

So the page has them built while the files are still coming (`buildAhead` in `web/boot.js`), and until then the game lays the city without
drawing. The texts are in `web/programs.json`, just as wgpu hands them to the browser. **When a shader changes, that file is out of date.**
Nothing breaks, the start is only slow again: one changed shader of play-32 cost 13.5 seconds.

`web/programs.from.json` says what the list was made from, and `tools/build-web.mjs` compares. If a shader has changed since, the build
for players stops and names the file; a build with `--names` or `--fast` only warns. No desktop check asks for it. To make the list again:

1. `node tools/build-web.mjs --names --out <folder>`
2. Run that folder in a desktop Chrome and save every text the game gives to `shaderSource`, by program, as `NN.vert` and `NN.frag`.
3. `node tools/web-programs.mjs <the folder with those texts> <folder>`, and commit both files.

It does not see a change of the settings that a material asks Bevy for (`specialize` in `src/look.rs`). There the start tells.

Chrome only takes a program back if the same WebGL extensions are switched on as when it was built. So `EXTENSIONS` in `web/boot.js` is the
list that the crate `glow` switches on; when that crate changes, look there.

On a desktop `retro.wesl` makes three programs: one for walls, one for walls in Low quality and one for what is blended. They differ in a
constant each. In a browser all are one program: whether something is blended is a number in each material's own buffer (`src/look/shader.rs`
and `src/look/joined.rs`), and the quality is asked for as it always was (`Retro::plain` in `src/look.rs`).

While the page builds, the cameras are off (`hold` in `src/web.rs`). **Switch a camera on before Bevy's `CheckVisibility`, never after it**:
otherwise Bevy 0.20 passes over the sprites that it sees and does not come back to them, and the screen stays black.

## The frame

The first builds took 49 to 54 ms for a frame on a notebook (Intel HD 620, Chrome held to half the cores), and two thirds of it lay in two of
Bevy's systems. Without storage buffers Bevy keeps the bounds of every mesh in a buffer of its own and makes four bind groups for each of
them again in every frame, drawn or not. Only packed vertices need those bounds, and we have none: `no_bounds` in `src/web.rs` takes them
away before they reach the graphics card. Packed meshes keep theirs, for Bevy draws its sprites with one; but each costs time in every frame.
All WebGL calls together were under 4 % of the time, so fewer draw calls would not have helped.

Now, at 1920 by 1080 and with Chrome held to half the cores, a frame downtown comes every 17.5 ms with an RTX 3080 Ti, on foot and in a car
(330 to 410 draw calls). On the notebook it is 33 to 39 ms. The module's memory is 596 MB.

Whoever measures with a limit of 30 frames a second sees the quality go to Low by itself: the game takes the machine for a slow one.

The game's own scripts (`--play`) run in a page too: `?--play&<file>&--draw`, where the file is one that the browser keeps for the page.
`scripts/play/web-costs.txt` stands downtown and drives into the city, for measuring from outside.

## Building and serving

`tools/build-web.mjs` makes the folder; the README has the commands. Program and packs are gzip files that the page unpacks itself, so they
are small from any server. No special headers are needed. The page wants `https` or `localhost`: elsewhere browsers hold back gamepads.
`--names` keeps the names of the functions, for a profile in the browser; that program is larger and not meant for players.

Tools: wasm-bindgen (MIT or Apache-2.0), whose small script is part of the folder; binaryen (Apache-2.0), of which nothing is. New crates in
the browser version only: wasm-bindgen, wasm-bindgen-futures, js-sys, web-sys and web-time, all MIT or Apache-2.0. `THIRD-PARTY.txt` in the
folder lists every crate with its licence.
