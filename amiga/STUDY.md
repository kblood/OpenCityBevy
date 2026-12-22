# Can our Bevy game be compiled for the Amiga?

*2026-12-22. Everything called **measured** was run on a Windows PC (Ryzen 7 5700G). Nothing here has run on an Amiga
or been compiled for a 68k. Figures of other projects are their authors' own claims.*

## The answer: partly

- **Yes for the game itself.** All 17 game crates and the main program compile with **no line changed** against Bevy
  0.20.1 without its renderer, window and sound. That build plays: 60 game seconds with people, traffic, police and the
  bot, on one thread, and the game's own headless check says `pass: true` with no problems.
- **No for the drawing.** Bevy's renderer needs shaders and a modern graphics card. Our own plugin must replace it, and the
  city's meshes must be built anew: today's scene is about 100 times too heavy for BigMig.
- **Not yet fast enough.** The rules cost about 16 million PC instructions a frame. That is too much for either machine
  as it stands. Nearly half of it is one search in the traffic code, which can be fixed for all versions at once.
- **Unproven: the compiler.** No Rust program of this size is known to run on AmigaOS. That is the first step that can fail.

So it need not be a separate game. It would be the same rules, with a second, much simpler way to draw. The recommended target
is **PiStorm with a Pi 4 or CM4**; BigMig is the low tier and sets the limits for the art.

## What was tried

| Test | Result |
|---|---|
| Bevy's core in a program without std ([`bevy/core-check`](bevy/core-check/src/main.rs)): app, ECS, messages, observers, states, input, time, transforms, JSON | compiles. Control: with std switched on it fails, as it must |
| Our crates against that core only | 10 of 17 compile unchanged |
| The same plus Bevy's own meshes, images, cameras, windows (plain data, needs std) | 11 of 17; the other 6 miss about eight names |
| The same plus our [`bevy/stand-in`](bevy/stand-in/src/lib.rs), a crate **named `bevy`** that adds those names | 17 of 17, and the main program |
| Run without drawing, 60 game seconds, seed 2 | `pass: true`, 0 problems, 69 to 73 MB of memory |
| Run with the scene built but not drawn (`--play`) | 0 failed steps, 0 errors; gives the counts below |
| 32-bit, big-endian or 68k | **not tried**: no such target is installed here |

Check everything: `cargo check --workspace --exclude bevy-core-check`, then `cargo check -p bevy-core-check` by itself (together,
cargo would switch std on for it). Repeat the run: `cargo run --release -p opencity-bevy --features measure --bin opencity-without-renderer -- --headless --bot
--seconds 60`, in a folder with the game's `assets`. `STEP_FRAMES=750` also counts frame 751 instruction by instruction
(Windows only, about a minute).

### Bevy's crates

- Without std today: `bevy_app`, `ecs`, `input`, `math`, `platform`, `ptr`, `reflect`, `state`, `tasks`, `time`, `transform`,
  `utils`, `color`, `diagnostic`. `bevy_asset` always asks for std, so meshes, images and handles do too.
- 32 bit: only 16-bit targets are refused. `Entity` and the entity allocator have their own big-endian code, and targets
  without 64-bit atomics their own path.
- Big-endian: the open Bevy issue [#15701](https://github.com/bevyengine/bevy/issues/15701) is about data for the graphics
  card. That part of Bevy is left out here. Files we write ourselves must be baked big-endian.
- One thread: the feature `multi_threaded` is simply off. The runs above were made that way.
- The pattern has been used before: [bevy_mod_gba](https://docs.rs/crate/bevy_mod_gba) puts its own drawing, input and clock
  under Bevy 0.18 on a Game Boy Advance, in 2D. No 3D Bevy game with a replaced renderer on an old console was found.

### What in our crates stands in the way

| What | How much | What to do |
|---|---|---|
| std (files, `HashMap`, `Instant`) | about 160 `HashMap`/`HashSet`, few file calls | easiest with a std on the target; without one, imports change in many files (not counted) |
| Threads | 6 places: city loading and meshes, one hideout task, the sound bank | run in turn; the headless guard thread in `src/headless.rs` goes away |
| `serde_json` | about 70 uses, at loading | works without std; slow on 5 MB of city, so bake it |
| `f64` | about 900 uses | only 0.1 of 100 instructions; harmless with an FPU |
| `usize` as 64 bit | about 400 casts looked through by grep | none found that keeps 64 bits in it |
| Byte order | city export read with `from_le_bytes` | already right. No raw memory tricks found in our crates |
| `bevy_pbr`, `bevy_render` names | 6 crates and `src/` | covered by the stand-in |
| Sound | the crate mixes everything itself into one stream | hand that stream to AHI; decode ogg on the PC beforehand |

## The split, for Amiga and DOS alike

```
game crates + src/          unchanged, know only "bevy"
        |
crate named bevy            real Bevy core + stand-in names
        |
one drawing plugin          reads the world: camera, cars, people, hour
        |
front half                  which part of the city is seen, in what order (render/src/front.rs)
        |
   Soft | MiniGL | Glide    software (soft.rs), or the small trait Gl (gl.rs, 11 calls in c/oc_gl.h)
```

- The front half is written without floating point, std or any Amiga call. The PC pictures come from the same code.
- **One change to the first plan:** the 3D back end sends standing vertex lists and matrices, not finished screen corners.
  MiniGL on both machines transforms in native ARM code, which is much faster than doing it in translated 68k code.
- Glide only takes finished corners. The DOS side needs a small transform step under the same trait. That step does not
  exist yet, nor does the drawing plugin that joins this renderer to the running game.
- [`c/oc_gl_minigl.c`](c/oc_gl_minigl.c) was written against MiniGL's documented calls. It is neither compiled nor run.

## Our game against the limits

BigMig: 264 MB fast RAM, 24 MB texture memory, textures up to 256x256, 16-bit colour, no shaders. **Measured** in the
running game, 640x480, two places downtown:

| | Our game today | BigMig | Verdict | The study's own scene |
|---|---|---|---|---|
| Textures | 38.8 MB; 32 MB of it one 4096x4096 picture of baked ground light | 24 MB, 256x256 | too much | 1.2 MB, 28 textures up to 256 |
| Wall, tree and car textures | 39 layers of 128x128, 2.4 MB, or 1.2 MB in 16 bit | fits | good | included |
| Triangles before the camera, per frame | **292,000 to 403,000** in 409 to 515 objects | a few thousand | **about 100 times too many** | 2,400 to 5,700 |
| Triangles in the whole scene | 3.6 million, 191 MB | - | too much | 56,500 corners, 1.3 MB (one district) |
| RAM with the scene | 451 MB on a 64-bit PC | 264 MB | too much | - |
| RAM, rules only | 69 to 76 MB on a 64-bit PC, less with 32-bit pointers | 264 MB | good | - |
| Sound files | about 20 MB packed, 15 MB of it radio | 264 MB | stream the radio | - |

The baked light has to become light in the corners of the ground, as the study's converter does. Cars and people would need
their own coarse models. Today's come out far too fine.

A person takes **1,343 bytes** in Bevy (average of 133, up to 23 parts), a vehicle **762 bytes** (average of 210). Lists
outside Bevy, such as minds and routes, come on top. All of them together are far below 1 MB. The city takes the memory.

The PC program has 29 MB of code. Bevy's core alone with 64 systems has 1.9 MB. Expect tens of MB on a 68k; there is room.

## What the rules cost

**Measured**, two single frames of the running game counted instruction by instruction:

| | Frame 751 | Frame 1202 |
|---|---|---|
| Instructions | 15.9 million | 15.6 million |
| Plain float operations | 1.31 million | 1.42 million |
| Packed float operations (up to 4 at once) | 0.68 million | 0.75 million |
| Traffic crate | 8.0 million | 8.6 million |
| of it: finding the nearest lane | **7.2 million** | **7.2 million** |
| **Bevy's ECS itself** | **0.18 million** | **0.21 million** |
| Code touched | 1.1 MB, nine tenths of the work in 42 KB | 1.2 MB, 36 KB |
| Memory requests per frame | 340 to 570 (average) | same |

What this says:

1. **Bevy is not the problem.** Its ECS takes about 1 of 100 instructions. In a separate test one idle system costs about
   50 ns, one entity in a query 1.4 to 1.8 ns, and a frame without changes asks for no memory.
2. **One search is nearly half the game.** `Graph::nearest` in `crates/oc-traffic/src/graph.rs` walks along every lane of the city
   on every call. A grid, or a box test per lane, would remove most of it, on the PC as well.
3. **Floats: about 3 to 4 million single operations a frame.** With FPU instructions that is fine. With calls to small FPU
   helpers it adds some 20 to 35 million instructions. With software floats it adds about 150 million: half a second a frame on
   a CM4, one to three seconds on BigMig. **So the route must give FPU code.** No LLVM does today. Turning LLVM's output into C
   and compiling that with GCC would, and that is the route now being built.

The PC times are weaker evidence, because the PC was busy: 3.4 to 8.4 ms for a middle frame on one thread. The often quoted
1.7 ms comes from a normal build, which uses several threads.

### From PC instructions to Amiga time

This is reasoning, not measurement:

- 1 PC instruction is taken as 1.3 instructions on a 68k (1.0 to 1.6), plus 2 million to take packed floats apart.
- **CM4 at 1.5 GHz: about 300 million real 68k instructions a second; Pi 3A+ about 215, Zero 2 W about 200.** From the CoreMark
  charts (1020, 723, 670), at about 0.3 million instructions a round.
- **BigMig at its default 800 MHz: 60 to 130 million.** No CoreMark is published. SysInfo shows about 520 to 560 "MIPS" there
  (837 to 842 at 1.2 GHz). On a CM4 real code reaches about a fifth of such figures. Jumps and cache misses hurt the
  Cortex-A9 more, so the range is wide.

| Rules, ms per frame | 68k instructions | CM4 | Pi 3 / Zero 2 | BigMig 800 MHz |
|---|---|---|---|---|
| As today | 23 M (18 to 30) | 75 (60 to 100) | 110 (85 to 150) | 175 to 380 |
| Nearest lane fixed | 13 M (10 to 17) | 43 (33 to 57) | 60 (47 to 85) | 100 to 220 |
| Low tier: half the cars and people, thinking 10 times a second | 5 M, **a goal, not a measurement** | 17 | 25 | 40 to 85 |

## The renderer

Five views of a district made from our own city data (9 tiles, 390 cars, 282 people), drawn by the software back end:

| | 320x240 | 640x480 |
|---|---|---|
| Street with trees and taxis | [picture](shots/1-street-320.png) | [picture](shots/1-street-640.png) |
| Crossing | [picture](shots/2-crossing-320.png) | [picture](shots/2-crossing-640.png) |
| Towers from below | [picture](shots/3-towers-320.png) | [picture](shots/3-towers-640.png) |
| From above | [picture](shots/4-roofs-320.png) | [picture](shots/4-roofs-640.png) |
| Night | [picture](shots/5-night-320.png) | [picture](shots/5-night-640.png) |

**Measured** per frame:

| View | Software, 320x240 | Software, 640x480 | 3D library: our side | Calls, corners sent | Fill, in screens |
|---|---|---|---|---|---|
| Street | 5.3 M instructions | 10.4 M | 0.29 M | 628, 18,204 | 1.97 |
| Crossing | 2.8 M | 6.5 M | 0.20 M | 441, 13,760 | 1.46 |
| Towers | 4.8 M | 11.2 M | 0.25 M | 558, 18,076 | 2.04 |
| From above | 8.4 M | 14.5 M | 0.35 M | 734, 20,624 | 1.38 |
| Night | 4.8 M | 10.9 M | 0.27 M | 541, 16,696 | 1.89 |

### Frame estimates, renderer alone, default clock

Sums for software: middle view times 1.3, divided by the speeds above. 4.8 M gives 6.3 M at 320x240; 10.9 M gives 14 M at
640x480. In brackets: easiest and hardest view.

| | CM4 1.5 GHz | Pi 3 / Zero 2 | BigMig 800 MHz |
|---|---|---|---|
| Software 320x240 | 21 ms, **47 fps** (27 to 80) | 30 ms, **33 fps** (18 to 58) | 48 to 105 ms, **10 to 20 fps** (5 to 35) |
| Software 640x480 | 47 ms, **21 fps** (16 to 35) | 67 ms, **15 fps** (10 to 25) | 110 to 235 ms, **4 to 9 fps** (3 to 15) |
| MiniGL 320x240 | 5 to 15 ms, **over 60 fps** | no 3D in PiStorm3D | 8 to 27 ms, **35 to 120 fps** |
| MiniGL 640x480 | 5 to 15 ms, **over 60 fps** | no 3D in PiStorm3D | 14 to 46 ms, **20 to 45 fps** (see below) |

Sums for MiniGL on BigMig, in ms:

| Part | 320x240 | 640x480 |
|---|---|---|
| Our side, 0.26 to 0.46 M instructions | 2 to 8 | 2 to 8 |
| Corners: 14,000 to 21,000 at 100 to 200 ARM cycles | 2 to 5 | 2 to 5 |
| Triangles: 2,400 to 5,700 at 300 to 600 cycles | 1 to 4 | 1 to 4 |
| Calls: 441 to 734 at 2 to 5 microseconds | 1 to 4 | 1 to 4 |
| Fill at 25 to 55 million pixels a second (160 is the hardware's peak) | 2 to 6 | 8 to 25 |

The added sum is the safe side, since part of the fill runs beside the processor. The costs per corner, triangle and call are our
guesses. The author's GLQuake figure, 43 fps at 640x480 with 1.2 GHz, fits the slow end of our sum, so the upper end of the
640x480 estimate is cut to 45 fps. With BigMig
overclocked to 1.2 GHz, software gains at most 1.5 times; memory does not get faster with it.

### A whole game frame: rules and renderer

| | Nearest lane fixed | Low tier (goal) |
|---|---|---|
| CM4, MiniGL | about 19 fps | **about 30 to 45 fps** |
| CM4, software 320x240 | about 16 fps | about 26 fps |
| Pi 3 / Zero 2, software 320x240 | about 11 fps | about 18 fps |
| BigMig, MiniGL 320x240 | 4 to 9 fps | **8 to 20 fps** |
| BigMig, software 320x240 | 3 to 7 fps | 5 to 11 fps |

Any of these can be wrong by a factor of two. One hour with a real machine is worth more than all of them.

### How the renderer meets the weak spots of BigMig

- Little memory traffic: no depth buffer and no overdraw in software. Each pixel is written once and read twice when textured.
- Drawing goes to fast RAM and is then copied to the graphics card's screen. Chip RAM (7.6 MB/s) is never used: one 320x240
  picture through it would take 10 ms.
- The inner loop has no jump per pixel. The rest does jump a lot, and one frame uses **50 KB of code**. The A9's fast cache holds
  32 KB, and translated code is larger. This is the software renderer's main risk there; the 3D route needs only 10 to 14 KB.

## The two machines

### BigMig

| | |
|---|---|
| What it is | [BigMig-Emu68A9](https://github.com/raparici/BigMig-Emu68A9) by Ruben Aparicio: an Amiga core for MiSTer in which the DE10-Nano's second Cortex-A9 runs 68k code through a JIT. First public on 2026-08-12, release seen 20261201, GPL-3.0 |
| **Not** the ordinary Minimig | that core uses the TG68K processor in the FPGA, about 12 MIPS. None of the figures here hold for it |
| Processor | 68EC020, 68040 (recommended) or 68060 mode; FPU with double precision; 800 MHz, optionally 1000 or 1200 |
| Memory | 2 MB chip, 264 MB fast; chip RAM 7.6 MB/s, fast RAM above 120 MB/s |
| Screen | ZZ9000-like graphics card, up to 1920x1080 |
| 3D | "3Dx2": Warp3D and MiniGL, two units at 80 MHz, 16-bit colour and depth, 24 MB textures up to 256x256, no stencil or shaders |
| Author's figures, 1.2 GHz, 640x480 | BlitzQuake 42 to 46, GLQuake 43, Heretic II 21.9 fps |
| Advice | loops under 512 bytes of ARM code; good use of the second cache gave 18 of 100 |

### PiStorm with Emu68

| | |
|---|---|
| What it is | an adapter with a Raspberry Pi in the processor socket; [Emu68](https://github.com/michalsc/Emu68/releases) translates 68k code. 1.0.7 is of 2025-12-08, 1.1.0-beta.1 of 2026-09-01 |
| CoreMark ([charts](https://pistorm.github.io/docs/benchmarks/)) | Pi 4B at 2.2 GHz 1572, CM4 at 1.5 GHz 1020, Pi 3A+ 723, Zero 2 W 670; 68060 at 50 MHz 141, plain A1200 5.8 |
| FPU | yes; registers are 64-bit doubles |
| Atomics | `CAS` holds only on addresses divisible by 4 |
| 3D on Pi 4 and CM4 | MiniGL through [PiStormV3D](https://github.com/DvdBoon/PiStormV3D): Quake 53 fps at 640x480 (article, 2026-08-12), later claims up to 188. [ogles3.library](https://github.com/AmigaPorts/ogles3.library): OpenGL ES 3.1 with shaders, a later high tier |
| 3D on Pi 3 and Zero 2 | none in PiStorm3D; a separate [ES 2.0 library](https://github.com/ladislawv/ogles2pi3) exists, not looked into |
| Software reference | Quake 640x480 on a Pi 4B: 37 to 40 fps ([thread](https://amigaworld.net/modules/newbb/viewtopic.php?topic_id=45118&forum=2&start=180)) |

### Other Amigas

- **A500, 68000:** no. No atomics, too little memory, several hundred times slower than a CM4.
- **A1200 with 68020 or 68030:** no. CoreMark 6 to 26; one frame of rules would take seconds.
- **68060:** no for this game. CoreMark 141, a seventh of a CM4. The software renderer alone would give about 5 to 7 fps at 320x240.
- **Vampire:** not looked into; not a target.
- **WinUAE, Amiberry:** good for testing. MiniGL reaches the PC's graphics card through
  [QuarkTex NG](https://github.com/Sdursun/QuarkTexNG) or the [Amiberry GL SDK](https://github.com/BlitterStudio/amiberry-gl-sdk). Speeds say
  nothing about real machines.

## The road, in steps

| # | Step | Done when | Can fail because |
|---|---|---|---|
| 1 | **Toolchain runs the test ladder below, up to `bevy_ecs` with one system** | same output as on the PC | **The first step that can fail.** Wrong code for 64-bit math, atomics or closures; program too big for the linker or GCC |
| 2 | Floats measured on a real CM4 and BigMig: 1 million of each operation | FPU code within 3 times of plain C | the route falls back to software floats; then stop here |
| 3 | A std (or a small replacement: files, clock, print) | `core-check`, then the game with `--headless`, says `pass: true` | the size of the program; stack |
| 4 | Time of one rules frame on the real machine | known, not guessed | the estimates above are wrong |
| 5 | In the game crates, good for every version: nearest lane by grid, quality tier with fewer people and cars, thinking spread over frames | 5 M instructions a frame, counted with the tool here | fewer people may feel empty |
| 6 | The drawing plugin and the MiniGL back end, first in an emulator | the five views, then the moving game | MiniGL differs between machines |
| 7 | Converter for the whole city in big-endian, streamed; coarse cars and people | under 24 MB textures, under 200 MB RAM | seams, time |
| 8 | Sound through AHI, keys and mouse, saves | playable | - |
| 9 | Later: ogles3 for Pi 4 and CM4 | - | - |

Steps 5 and 6 (with the software back end) can begin now on the PC, without any toolchain. If step 1 or 2 fails, the renderer in
[`render`](render/src) still works for a small separate program. It uses no floats and only `core` and `alloc`.

**Recommended target:** PiStorm with CM4 or Pi 4, 68040 code, MiniGL at 640x480. **BigMig** as low tier at 320x240, with the
same program and smaller settings.

## What the game needs from the toolchain

Target machines: BigMig (MiSTer FPGA, Emu68-A9) and PiStorm (Emu68), both a 68040 with FPU to the program, with a lot of
fast RAM. In order of need:

| # | Need | Why, from our code and Bevy 0.20.1 |
|---|---|---|
| 1 | `core` and `alloc`, 32-bit pointers, big-endian, 68020+ instructions | `bevy_ecs` refuses only 16-bit targets |
| 2 | 8-, 16- and 32-bit atomics (`cas.b/.w/.l`), `target_has_atomic = "ptr"` set | with it `alloc::sync::Arc` and `Weak` exist. Without it Bevy falls back to `portable-atomic-util`, whose `Arc` cannot hold `dyn` types the same way, and our own `std::sync::Arc` is gone |
| 3 | `max_atomic_width = 32`, **not** 64 | Bevy and `portable-atomic` then bring their own lock for 64 bits. Saying 64 without real 64-bit atomics gives calls to functions that do not exist |
| 4 | Alignment of `AtomicU32` at least 4, `align(8)` types respected by the allocator | Rust's `u32` is only 2-byte aligned on m68k. `Entity` is `align(8)`; `async-task` and `concurrent-queue` keep flags in low pointer bits. `AllocMem` gives 8 bytes; larger alignments must be made by hand |
| 5 | Correct 64-bit integer multiply, shift, divide | hashing (`foldhash`, `FixedHasher`), `Entity` bits, `Duration`, random numbers. A wrong `divu.l` or `memcpy` is found here first |
| 6 | Indirect calls with return by hidden pointer, `dyn` tables, closures, functions with 16 and more arguments | every Bevy system is a boxed closure; our larger systems take up to 16 parameters |
| 7 | `panic = "abort"` with file and line written to the shell | nothing in the game catches a panic |
| 8 | A stack of at least 1 MB, set by the program itself (`StackSwap` or `NewStackSwap`) | AmigaOS gives 4 KB by default; Bevy's schedule build and `serde_json` go deep |
| 9 | `f32` **and `f64`** in FPU registers, or at least the FPU's own add, multiply, divide, square root | about 950 uses of `f64` in our crates, mostly the game clock. Soft floats work but are the largest single cost, see the estimate |
| 10 | `memcpy`, `memmove`, `memset`, `memcmp` in assembly | Bevy moves whole components when an entity changes its set of components |
| 11 | From AmigaOS: read a whole file, write and rename a file, list a folder, a monotonic clock better than 1 ms (`ReadEClock`), print | saves, city export, time |
| 12 | Constructor tables are **not** needed | `reflect_auto_register` stays off |
| 13 | Threads are **not** needed | six places in the game start threads; all can run in turn |

A good test ladder, easiest first: (a) `alloc` with `Vec`, `BTreeMap`, `Arc`; (b) `hashbrown` with `foldhash`;
(c) `serde_json` reading one of our files; (d) `bevy_ecs` alone with one system over 1000 entities; (e) the program
[`bevy/core-check`](bevy/core-check/src/main.rs), which uses everything of Bevy the rules need and nothing of std.

### Tools a real build needs

None of them was installed for this study.

| Tool | Why |
|---|---|
| Rust nightly with `rust-src` | builds `core` and `alloc` for a new target |
| Either the LLVM fork [clang-retro/llvm](https://github.com/clang-retro/llvm) with [amiga-sdk](https://github.com/clang-retro/amiga-sdk), or a translator from LLVM's intermediate code to C | stock LLVM has open bugs for the 68k and no AmigaOS target |
| [AmigaPorts/m68k-amigaos-gcc](https://github.com/AmigaPorts/m68k-amigaos-gcc) | FPU code, and the C part for MiniGL |
| MiniGL and AHI headers with a clear licence | the Amiberry GL SDK is the cleanest found |
| [volamos](https://github.com/sidick/volamos) | runs command-line tests without a Kickstart |
| An emulator with a licensed Kickstart 3.x, then a real CM4 and BigMig | 3D tests and true speeds. ROMs never go into the repository |

Left out for licence reasons: vasm, vlink and vbcc (not open source).

## What is taken from elsewhere

No code. The renderer, the converter and the stand-in are our own work. The city is our own data. Projects under the GPL and reVC
were not copied from. Their published figures and ideas are only cited.

## Not proven

- Anything on a 68k, on 32 bits or big-endian; any frame rate on an Amiga; the MiniGL C file.
- The renderer inside the running game. The pictures come from a separate program with standing cars and people.
- That std can be had on AmigaOS. A model exists: [mac-toolbox-rs](https://github.com/mac-toolbox-rs/toolchain) claims it for 68k Macs.
- The renderer has unit tests only for its number format, and they were not run here (`cargo test` was not allowed).

## Sources

All seen on 2026-12-22. Other projects' speeds and abilities are their authors' claims, not verified by us.

- Rust on 68k: [none-elf](https://doc.rust-lang.org/nightly/rustc/platform-support/m68k-unknown-none-elf.html),
  [Linux](https://doc.rust-lang.org/rustc/platform-support/m68k-unknown-linux-gnu.html), [std on m68k Linux, 2026-06-07](https://mail-index.netbsd.org/port-m68k/2026/06/07/msg001209.html)
- LLVM: missing FPU [#61744](https://github.com/llvm/llvm-project/issues/61744); wrong code
  [#236799](https://github.com/llvm/llvm-project/issues/236799), [#207150](https://github.com/llvm/llvm-project/issues/207150),
  [#253834](https://github.com/llvm/llvm-project/issues/253834)
- BigMig: [core](https://github.com/raparici/BigMig-Emu68A9), [JIT](https://github.com/raparici/Emu68-A964). The fast RAM figure comes from a
  search extract of the [MiSTer forum](https://misterfpga.org/viewtopic.php?t=10661), which we could not open
- PiStorm: [Emu68](https://github.com/michalsc/Emu68), [charts](https://pistorm.github.io/docs/benchmarks/),
  [Quake claims, 2026-10](https://www.amiga-news.de/en/news/AN-2026-10-00035-EN.html)
- An open city on a 68k Amiga exists as a [port of another game](https://github.com/mariuszk911/reVC) (2026-12-08). It has no usable licence, so
  nothing was taken from it. It publishes no frame rates
