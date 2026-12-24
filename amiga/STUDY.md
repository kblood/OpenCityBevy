# Can our Bevy game be compiled for the Amiga?

*2026-12-22. **Measured** means on a Windows PC (Ryzen 7 5700G) unless a machine is named. On BigMig the
whole game has run too; its picture rates there are measured, those on other Amigas are estimates.
Figures of other projects are their authors' own claims.*

## The answer: partly

- **Yes for the game itself.** All 17 game crates and the main program compile with **no line changed** against Bevy
  0.20.1 without its renderer, window and sound. (Three settable limits were added later, for the low setting.) That build plays: 60 game seconds with people, traffic, police and the
  bot, on one thread, and the game's own headless check says `pass: true` with no problems.
- **Yes for the drawing, on the PC so far.** Bevy's renderer needs shaders and a modern graphics card. Our own renderer now takes its
  place in the running game: the game's own chase camera, traffic, people and the player, in the whole city, on one thread.
- **The low setting is real and measured:** in most counted frames 5.9 to 9.9 million PC instructions, rules and picture, against 22.7 to 24.9
  million on the full setting; about 690 triangles in software; 2.8 MB of textures. Memory on BigMig is measured from outside, see [the seventh round](#the-seventh-round-speed-and-memory).
- **3D runs on BigMig, and fast enough:** the MiSTer bench drew the city through MiniGL on a screen our program opens.
  **At 640x480: 15.9 ms a picture on low, 32.6 on full** (mean of eight views). 320x240 saves only 1 ms. Software takes 54 and 115 ms at 320x240. MiniGL is
  therefore the standard there, at 640x480, and software the fallback.
- **The software renderer runs there too:** 23 pictures a second on low, 15.7 on full, with the first version. All this is drawing alone, without
  the game's rules.
- **The whole game plays on BigMig**, drawn by its 3D card at 640x480: one program (30.5 MB then, see the seventh round for now), through rust-amiga (LLVM's code turned into C, then GCC). All of
  Bevy it needs, our 17 crates and the main program compile for the 68k with no line changed for it. The bot walks to a car, gets in and drives; the headless check says
  `pass: true` and no problems; 85 MB of memory at most. Pictures: [on foot](shots/bigmig/02.png), [driving](shots/bigmig/06.png).
- **It reaches the goal of 10 pictures a second there:** 9.8 to 11.6 from the 33rd picture on, 640x480, on low; 81 ms a picture (middle), of it 54 the rules, which go five
  times a second. It loads for 66 s, and the first two pictures take 3 s together. All of it is [below](#the-game-on-bigmig-measured).

So it need not be a separate game. It is the same rules, with a second, much simpler way to draw.

**The target is BigMig** (decision of 2026-12-22): MiSTer's Amiga core that runs 68k code on an ARM processor, at 800 MHz, 320x200 to 320x240 in 256
colours or 16 bit, at least 10 pictures a second with the rules, more detail if there is room. Since 3D has been proven: MiniGL, at 640x480
if the game keeps its speed there. The plain Minimig core is dropped: over 3 s a
picture. PiStorm should run the same program, but is neither aimed at nor measured. The same renderer serves the DOS version.

## What was tried

| Test | Result |
|---|---|
| Bevy's core in a program without std ([`bevy/core-check`](bevy/core-check/src/main.rs)): app, ECS, messages, observers, states, input, time, transforms, JSON | compiles. Control: with std switched on it fails, as it must |
| Our crates against that core only | 10 of 17 compile unchanged |
| The same plus Bevy's own meshes, images, cameras, windows (plain data, needs std) | 11 of 17; the other 6 miss about eight names |
| The same plus our [`bevy/stand-in`](bevy/stand-in/src/lib.rs), a crate **named `bevy`** that adds those names | 17 of 17, and the main program |
| Run without drawing, 60 game seconds, seed 2 | `pass: true`, 0 problems, 69 to 73 MB of memory |
| Run with Bevy's scene built but not drawn (`--play`) | 0 failed steps, 0 errors; gives the counts of today's scene below |
| Run **drawn by our renderer** ([`bevy/play`](bevy/play/src/main.rs)), full and low setting, 60 s each | `pass: true`, 0 problems, 1,799 pictures each. Of the last two runs, with texts and new pieces, low passed again; full was stopped by the program's own clock after 40 of its 60 seconds, because the PC was overloaded, with no other problem |
| The whole game for the 68k (32 bits, big-endian), with rust-amiga's std | compiles and links: 31,993,508 bytes, 28.4 million of them code; the last step takes 50 minutes or more on a busy PC. **Runs on BigMig.** An earlier build of 9.5 MB held no game: the compiler knew that `std::process::id` always failed there and left out all that follows it. One crate had to be replaced: [`async-io`](bevy/no-async-io/Cargo.toml), which Bevy names but does not use without threads |

Check everything: `cargo check --workspace --exclude bevy-core-check`, then `cargo check -p bevy-core-check` by itself (together,
cargo would switch std on for it). Repeat the run: `cargo run --release -p opencity-bevy --features measure --bin opencity-without-renderer -- --headless --bot
--seconds 60`, in a folder with the game's `assets`. `STEP_FRAMES=750` also counts frame 751 instruction by instruction
(Windows only, about a minute). The game with its pictures: `cargo run --release -p oc-amiga-play -- --city data/city.oca
[--low] --out <folder>`, also in a folder with the game's `assets`.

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

### Building the game for BigMig

With rust-amiga's `cargo amiga` on the PATH, version of 2026-12-22 afternoon or later (the crate `getrandom` needs it):

    cargo amiga build --release --no-check -p oc-amiga-play --features spans

`--no-check` because its check takes an optional crate of Bevy's for a used one. The program wants `assets/` and `data/city.oca` beside it, says how far it is in
`steps.txt`, and with `--spans` tells at the end which systems took the time. Its options stand in [`main.rs`](bevy/play/src/main.rs).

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
   Soft | MiniGL | Glide    software (soft.rs), or the small trait Gl (gl.rs, 11 calls)
```

- The front half is written without floating point, std or any Amiga call. The PC pictures come from the same code.
- **One change to the first plan:** the 3D back end sends standing vertex lists and matrices, not finished screen corners.
  MiniGL on both machines transforms in native ARM code, which is much faster than doing it in translated 68k code.
- Glide only takes finished corners. The DOS side needs a small transform step under the same trait. That step does not
  exist yet.
- The drawing plugin is `bevy/play/src/gather.rs` and `draw.rs`. It is the only place that knows both Bevy and the renderer.
- How DOS and Amiga use the renderer is written down in [`render/INTERFACE.md`](render/INTERFACE.md).
- [`minigl`](minigl/README.md) is the MiniGL back end and a program that checks it. Next to it stands `plain`, which works out the same
  calls dot by dot on any machine: what a card's picture should look like.

## The running game, drawn by our renderer

The bot plays 60 seconds with seed 2. The picture is 320x240 in 256 colours, at most 30 a second, on one thread. A picture was kept
every 2 seconds: [full setting](shots/run/full-with-texts), [low setting](shots/run/low-with-texts).

| | Full setting | Low setting |
|---|---|---|
| Cars in traffic, at most | 26 | 10 |
| Parked cars and their like, at most | 160 | 30 |
| People on the street, setting | 110 | 32 |
| End of the view | 640 m | 320 m, haze from half as far |
| Trees, posts, markings, cars and people vanish | at their own distances | at half of them |
| Light on the ground | in its colours, no picture | the same |

**Measured** time on the PC, in ms per frame. The PC was busy with other work, so the middle is worth more than the average.

| | Full: middle | average | 95 of 100 under | Low: middle | average | 95 of 100 under |
|---|---|---|---|---|---|---|
| Rules | 7.63 | 16.22 | 34.21 | 3.99 | 10.39 | 16.88 |
| Gather (from the world to the renderer's list) | 0.013 | 0.025 | 0.020 | 0.008 | 0.013 | 0.014 |
| Transform (what is seen, where on the screen) | 0.50 | 1.03 | 2.28 | 0.24 | 0.64 | 0.94 |
| Raster (filling the pixels) | 0.37 | 0.94 | 1.59 | 0.30 | 0.52 | 1.09 |
| **Whole frame** | **8.91** | 18.21 | 38.72 | **4.72** | 11.56 | 19.30 |

Without the cap of 30, in one short run of the low setting: 3.95 in the middle, 4.67 on average.

**The very slow frames are the busy PC, not our code.** For each frame both the time on the wall and the processor time were taken, over
40 seconds on low. The slowest: 824 ms on the wall with 4.8 ms of work, 644 with 3.7, 420 with 4.6, 321 with 4.8. The earlier frames
of 1.4 and 1.6 s were taken before this and are explained by it, not measured again. There is one exception: 250 ms with
**167 ms of work, of it 163 ms in `oc_hideouts::plugin::tend`** (`crates/oc-hideouts/src/plugin.rs`). It builds the walking map around a
near hideout in one go. In the normal game that runs beside the frame on another thread; with one thread it runs inside it, and
on BigMig the picture would stand still for some seconds (estimate). `Nav::grow` already takes a number of steps, so it can be spread over
many frames, or the converter can bake these maps.

**Measured** with every instruction counted, two frames for each setting. These do not depend on how busy the PC is:

| Thousand instructions (float operations in brackets) | Full, frame 750 | Full, frame 1200 | Low, frame 750 | Low, frame 1200 |
|---|---|---|---|---|
| Rules | about 18,600 | 18,397 (2,457) | 6,721 (872) | 7,245 (883) |
| Gather | about 25 | 25 (6) | 10 (2) | 11 (2) |
| Transform | in the next line | 1,928 (0) | 1,019 (0) | 555 (0) |
| Raster | 4,760 with transform | 2,295 (0) | 2,102 (0) | 1,537 (0) |
| **Whole frame** | **23,380** | **22,650** | **9,850** | **9,350** |

**Measured** scene and work per frame, average and most of 1,799 frames:

| | Full | Low |
|---|---|---|
| Moving and parked things in the world | 314, 338 | 117, 125 |
| of these in view | 69, 99 | 14, 34 |
| Houses, trees, posts in view | 167, 269 | 72, 106 |
| **Triangles drawn by software** | 1,473, 2,202 | **635, 1,034** |
| **Triangles sent to a 3D library** | 7,797, 10,396 | **3,252, 4,224** |
| Calls to a 3D library | 430, 684 | 185, 304 |
| Whole-number multiplies in the renderer | 155,000 | 87,000 |

Since then both leave out what is hidden behind houses. For a 3D library that happens house by house and car by car, with one number for each of 256
directions ([`horizon.rs`](render/src/horizon.rs)); only sides that face the eye are sent, all of one texture in one call.

**Counted again** with texts, gates, signs and effects in, 1,798 frames on low: 693 triangles drawn in software on average (645 in the middle, 1,365 at most);
the renderer with the whole city holds 3.85 MB. The rules took 5.3 ms in the middle and the whole frame 6.6, on a PC busier than before.

| Thousand instructions (float operations) | Rules | Gather | Transform | Raster | Paint | Lay over |
|---|---|---|---|---|---|---|
| Low, frame 600 | **18,222 (5,023)** | 28 | 1,154 | 1,958 | 445 | 429 |
| Low, frame 1200 | 5,032 (551) | 27 | 386 | 373 | 0 | 61 |

So the rules are very uneven: one frame of low cost as much as one of full, nine tenths of it in 23 KB of code. Which system that was is not known;
the search for the nearest lane is the likely one. On BigMig such a frame would take some 300 ms (estimate).

**Not in the pictures yet:** water that moves, and lines of light such as tracer shots. People are three blocks with two poses.

### Texts and map

- The game's canvas notes what it would paint (`HudNotes`), and the core's `Overlay` paints it in tiles of 64x64 pixels with 4 bits each of red, green, blue and
  cover. Both back ends use the same tiles: software lays them over the picture dot by dot, a 3D library gets each as a texture.
- **Only what changed is painted again.** Of 9 tiles in use on average (15 at most) 1.7 were sent anew in a picture.
- **Measured** on low, PC: painting 0.028 ms on average (0.016 in the middle), laying over 0.158 ms (0.055). About 9,000 dots a picture are
  text or map, 3,000 of them see-through.
- Memory: 8 KB a tile, so about 120 KB at most, against 900 KB for one picture of 640x360.

### Gates, piers, signs, hideouts, rooms, effects

Baked by the converter from the same data the game uses:

| | Downtown file | Whole city |
|---|---|---|
| Shop signs and street names | 281 | 1,054 |
| Textures for their letters | 9 | 32 |
| Loose boxes in all: gates, piers, hideouts, army depot, street things | 904 | 5,279 |
| Blocks and boxes in all | 8,164 | 30,956 |
| File | 1,151 KB | 2,484 KB |

- Doors that move, muzzle flash, smoke, fire, sparks and dust are boxes and flat octagons that come and go each frame. In software
  smoke and dust cover every other row, so one sees through them; a 3D card draws them solid.
- Signs lie flat on their walls. A sign plate that hangs free across a block's edge can be cut by the renderer's sorting tree and may then show
  its letters wrongly on one side; none was seen in the pictures.

## Our game against the limits

BigMig: 264 MB fast RAM, 24 MB texture memory, textures up to 256x256, 16-bit colour, no shaders. All **measured**; today's scene at
640x480 in two places downtown, the low setting over the 60 seconds above:

| | Today's PC scene | Low setting | BigMig | Verdict |
|---|---|---|---|---|
| Textures | 38.8 MB; 32 MB of it one 4096x4096 picture of baked ground light | **2.79 MB**: 67 of at most 128x128, no light picture | 24 MB, 256x256 | fits |
| Triangles sent per frame | 292,000 to 403,000 in 409 to 515 objects | **about 1,900** in 83 calls, mean of eight views | about 5,000 in 30 ms, measured | fits |
| The city | 3.6 million triangles, 191 MB | file 2.5 MB, 3.9 MB in memory for software, 11.9 MB of corners for a 3D library | - | fits |
| Memory the game asked for | 451 MB | **70.4 MB, at most 71.7** | - | - |
| The program itself | - | 39 MB, of it 29 MB code; **30.5 MB for BigMig, 27 MB code** | - | - |
| **Memory in total, without sounds** | - | **140 MB** at most with the old main, up to 178 MB with train 12, from outside on BigMig | goal 135 MB | see the seventh round |
| Sound files | about 20 MB packed, 15 MB of it radio | not loaded in these runs | - | stream the radio |

- The full setting asks for 78 MB, at most 79. Nearly all of either is the rules' own data and not the picture.
- These are figures of a 64-bit PC. With 32-bit pointers the data should shrink; the size of 68k code is unknown.
- The game paints its texts and map into one picture of 640x360, which no card with a limit of 256 texels takes. Here they are tiles of
  64x64; see "Texts and map".

A person takes **1,343 bytes** in Bevy (average of 133, up to 23 parts), a vehicle **762 bytes** (average of 210). Lists
outside Bevy, such as minds and routes, come on top. All of them together are far below 1 MB.

## What the rules cost

**Measured**, single frames of the running game, counted instruction by instruction, renderer included:

| | Full, 750 | Full, 1200 | Low, 750 | Low, 1200 |
|---|---|---|---|---|
| Instructions | 23.4 million | 22.7 million | 9.9 million | 9.4 million |
| Plain float operations | 1.73 million | 1.58 million | **0.58 million** | **0.66 million** |
| Packed float operations (up to 4 at once) | 0.98 million | 0.88 million | **0.30 million** | **0.23 million** |
| Traffic crate | 9.1 million | 10.3 million | 2.6 million | 2.1 million |
| of it: finding the nearest lane | **7.5 million** | **8.5 million** | **2.2 million** | **2.0 million** |
| Painting the map and texts, not shown yet | 0.2 million | 0.1 million | 0.2 million | 1.0 million |
| **Bevy's ECS itself** | 0.17 million | 0.23 million | 0.16 million | 0.21 million |
| Code touched | 1.2 MB, nine tenths of the work in 57 KB | 1.3 MB, 56 KB | 1.1 MB, 73 KB | 1.3 MB, 76 KB |
| Memory requests per frame | 390 to 580 (average) | same | 260 to 280 (average) | same |

The renderer uses no float operation at all; the few thousand in its share come from handing over positions. An earlier count of the
rules alone, in other places, gave 15.6 and 15.9 million on the full setting.

What this says:

1. **Bevy is not the problem.** Its ECS takes 1 to 2 of 100 instructions. In a separate test one idle system costs about
   50 ns, one entity in a query 1.4 to 1.8 ns, and a frame without changes asks for no memory.
2. **One search is over four tenths of the full rules and nearly a third of the low ones.** `Graph::nearest` in
   `crates/oc-traffic/src/graph.rs` walked along every lane of the city on every call. **Now in this branch:** the traffic lane's search by cells, taken over
   from main (`39f643a8`, `1830caba`). It compiles here; the counts above were made before it, and what it saves is not counted yet.
3. **Floats: at most 1.6 to 1.8 million single operations a frame on low**, 5 to 6 million on full. With FPU instructions that is fine. By our
   estimate, calls to small FPU helpers add some 10 to 15 million instructions on low, and software floats about 70 million: a quarter of a
   second a frame on a CM4, half a second to over one on BigMig. **So the route must give FPU code.** No LLVM does today. Turning LLVM's
   output into C and compiling that with GCC would, and that is the route now being built.

### The five most expensive systems on low, and a cheaper version of each

**Measured** as processor time on the PC, average over 1,199 frames; the rules take about 4 ms of it a frame, the drawing 1.4. Before the
new lane search. The last column is our judgement, not tried.

| | System | ms a frame | Why it costs | A cheaper version |
|---|---|---|---|---|
| 1 | Bevy's own `Update` schedule | 0.60 | some hundred small systems are asked every frame whether they have work | merge the small ones of a crate; run what changes slowly (weather, shops, menus) every 4th to 10th frame. Many small edits, no visible change |
| 2 | `oc_traffic::plugin::think` | 0.46 | each step plans every car; `grants` compares every car with every other | cars beyond some 60 m plan every third step and glide on between; cars kept sorted by lane, so only neighbours are compared. The largest gain, but it touches how traffic behaves |
| 3 | `oc_figures::plugin::show` | 0.31 | bends the full skin of each person every frame; **this renderer never shows it** | **done:** the switch `NoFigures` leaves the skin out |
| 4 | `opencity_bevy::core::move_all` | 0.17 | copies every car into the collision world and back each frame | only cars that drive freely or are near the player; those on rails are only looked at |
| 5 | `oc_missions::plugin::think` | 0.16 | builds all map marks, rings and texts anew each frame, with text keys | five times a second, or when something changed. Small and safe |

Next come `oc_hideouts::tend` 0.15 (nearly all of it that one peak), `oc_people::think` 0.12, `oc_sound::cars` 0.09, `oc_hud::show` 0.06.
Numbers 3 and 5 would save about 0.45 ms of 4, a tenth, in small changes without risk; with 1, 2 and 4 perhaps a third in all.

### From PC instructions to Amiga time

BigMig's speeds below are **measured** on the machine (800 MHz, 68040 mode, 2026-12-22, by the MiSTer bench). Everything made from them is
an **estimate**.

| BigMig | Measured |
|---|---|
| Whole numbers: registers only / with loads and stores | 530 / 390 million a second |
| Multiply / divide | 142 / 13.5 million a second |
| **Call and return** | **270 ns the pair**, as long as a hundred other instructions |
| Float add / multiply / divide with multiply / root | 263 / 225 / 45 / 25 million a second |
| Memory, small area / 8 MB: read | 1,478 / 226 MB a second |
| One scattered access, 16 KB / 8 MB | 14 / 145 ns |
| 320x240 to the graphics card, 8 bit / 16 bit | 0.46 / 0.93 ms |
| 640x480 to the graphics card, 8 bit / 16 bit | 1.78 / 3.88 ms |

What this changes against our first guess of 60 to 130 million instructions a second:

- Plain work is three to six times faster than we thought, and copying the picture costs next to nothing.
- **Real programs do not reach those speeds.** See the next table.
- **Calls are part of the reason.** 70,000 a frame on low cost as much as 7 million other instructions. Fewer, larger functions (more inlining when compiling)
  help more there than fewer instructions. rust-amiga hands LLVM the whole program at once, so many of the calls counted on the PC may already
  vanish there; not counted.
- Memory outside the fast cache is the unknown: ten thousand scattered reads are 1.5 ms.

**Our own programs, measured there** by the bench (one run each, 800 MHz, first version of the renderer, 12 places along a flight):

| BigMig, 320x240 | Full | Low |
|---|---|---|
| A picture, average of 12 places | 115 ms; 89 without the first place | 54 ms |
| of it turning and sorting / filling / rest | 66.5 / 42.0 / 7.2 ms | 23.6 / 28.8 / 2.1 ms |
| Slowest and fastest place | 406 (the very first picture, code not yet translated), 181, 41 ms | 84, 30 ms |
| Whole screen program, 100 pictures, 32 bits a pixel | **15.7 pictures a second** | **23.0 pictures a second** |
| The small traffic example, 24 cars | 5.3 ms a step on average, 107 ms at worst | |

From this our estimates are set anew. The same version of the renderer took 2.9 to 8.6 million PC instructions in our five views. Taken by the number of
triangles, the 12 places come to about 5 million on average, and took 89 ms. So BigMig does the work of **about 55 to 60 million
PC instructions a second**, not the 150 million or more we had worked out from the bare speeds. What eats the rest (calls, jumps, the size of the
code, scattered memory) is not known in detail; it only shows that short loops say little about a program.

**The 3D library, measured there** (minigl.library 29.134 over Warp3D 4.110, 3Dx2, 16 bits a pixel, full setting, the first way of handing over;
[the pictures the card drew](shots/3d/bigmig-320.png), [what they should look like](shots/3d/expected-320.png)):

| View | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | Mean |
|---|---|---|---|---|---|---|---|---|---|
| Triangles | 15,956 | 8,424 | 12,966 | 14,074 | 4,598 | 11,800 | 15,956 | 14,074 | 12,231 |
| ms at 320x240 | 58.5 | 31.4 | 50.5 | 61.3 | 19.8 | 48.9 | 58.2 | 61.2 | **48.7** |
| ms at 640x480 | 59.5 | 32.7 | 51.3 | 62.4 | 20.5 | 49.2 | 59.8 | 62.3 | **49.7** |

Four times the pixels cost 2 of 100 more. **Triangles are what costs, not pixels.** Handing the whole city over took 2.3 s by day and 1.4 s by night, and
8.6 MB of memory.

**Then much less was sent, and it was measured again** (same views, 800 MHz, 20 pictures of each):

| View | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | Mean |
|---|---|---|---|---|---|---|---|---|---|
| Full: triangles | 5,098 | 2,896 | 2,546 | 8,410 | 2,600 | 3,224 | 5,098 | 8,410 | 4,790 |
| calls | 165 | 115 | 87 | 259 | 113 | 123 | 165 | 259 | 161 |
| ms at 320x240 | 35.9 | 18.7 | 20.4 | 50.7 | 16.2 | 24.3 | 35.5 | 50.7 | **31.6** |
| ms at 640x480 | 36.5 | 19.5 | 21.5 | 52.9 | 17.0 | 25.0 | 36.4 | 51.8 | **32.6** |
| Low: triangles | 1,774 | 1,366 | 1,422 | 2,510 | 1,598 | 1,850 | 1,774 | 2,510 | 1,850 |
| calls | 87 | 71 | 67 | 111 | 79 | 79 | 87 | 111 | 87 |
| **ms at 640x480** | 15.5 | 11.6 | 15.0 | 20.3 | 11.6 | 16.9 | 15.3 | 20.6 | **15.9** |

[The card's pictures](shots/3d/bigmig-lists-320.png): the upper half is the card, the lower half our software renderer, both made on BigMig. Views 3 and 7 leave out
trees some 300 m away, as the software renderer does.

**Since then a third less is sent** (`93482b97`): faces that look away and things too small to see stay out before the library hears of them. Counted on the
PC, **not yet timed on BigMig**: 3,095 triangles on average on full instead of 4,791, 1,140 on low instead of 1,855. Against the pictures from before, at most
0.11 of 100 pixels differ clearly.

**640x480 for nearly nothing is confirmed** in a freshly started session, 20 pictures of each view: 32.5 ms on full and 15.9 on low, the program before that also
32.5. One run in between had taken over twice as long. It came after a first try of the game that had ended in an error and left its screen open; without
that the slowdown is gone. That the open screen itself was the cause is likely, not proven. The program now closes it however it ends (`c11311ba`).

What each kind of call costs there, best of three:

| Call | Time |
|---|---|
| 1 / 16 / 256 quads in a row | 14 / 138 / 2,161 µs: **about 8.4 µs a quad, some 6 µs a call** |
| 256 quads that face away / lie behind the eye | 1,030 / 967 µs: what is not seen still costs half |
| 256 quads picked by a list of numbers | 2,510 µs, 16 of 100 more; in order or not, 16 or 32 bits is the same |
| 256 quads picked, one draw command for each | 3,495 µs |
| Another texture | 3 µs |
| Matrix pushed, multiplied, popped / simply loaded | 11.5 / 3.6 µs |
| Copying the corners of 256 quads ourselves | 342 µs, no better than the list |
| Ways of locking the card | at most 5 of 100 apart |

So **fewer quads help, fewer calls hardly do**: our first guess of 40 µs a call was wrong. On low the library accounts for some 8 of the 16 ms by these
figures; the rest is our own choosing and sorting (estimate, to be timed apart in the game).

One frame on low, rules and picture, on BigMig, **as reckoned before the game ran there**. The rules came out as reckoned (129 ms), the drawing did not (60 instead of 16):

| Part | PC instructions | ms with MiniGL, 640x480 | ms in software, 320x240 |
|---|---|---|---|
| Rules | 5.0 to 7.2 M, single frames far more | 85 to 130 | 85 to 130 |
| Drawing | 0.8 to 3.1 M | **16, measured** without the texts of the game | 35 to 55 |
| To the card | | in the line above | 0.5 |
| **Whole frame** | | **about 100 to 145: 7 to 10 pictures a second** | about 120 to 185: 5 to 8 |

**What 10 pictures a second takes:** 100 ms, so some 80 for the rules, about 4.5 million PC instructions. The new nearest-lane search gives back up to 2.1 million, the
five systems above perhaps a third of what is left. That reaches it with a little to spare. The game's rules take one step of a tenth of a second for each picture
at that rate, so they already run only 10 times a second without a change in the game.

The full setting has 2.3 times the instructions: 2 to 3 a second.

### The game on BigMig, measured

Two builds, runs of 10 and 20 game seconds on low through the 3D card at 640x480, one step of a tenth of a second a picture. All ended by themselves with
`pass: true`. Middle values, ms a picture:

| Part | First build | With the cuts below | First build, software, 320x240 |
|---|---|---|---|
| Rules | 129 | 97 | 123 |
| Turning and sorting; in software also filling | 6 | 6 | 80 |
| Painting texts and map | 6 | 0, on average 2 | 1 |
| 3D scene, texts and map onto the picture | 60 | 18, on average 31 | 7 |
| **Whole picture** | **194** | **133** | **216** |
| Pictures a second over the run | 5 to 5.6 | 6.1 to 7.1 | 4.6, from the middle value |
| Memory at most | 85 MB | 95 MB | 58 MB |

Of the 31 ms, 13 are pieces of texts and map sent to the card (44 in one picture of twenty), 0.5 laying them, 1 the change of pictures, and about 16 the 3D scene itself.
The two stops of 20 and 39 s in the first build are gone.

System by system over 200 pictures, in ms a picture. The time keeping itself adds 60 ms to the rules, most of it to the scheduler and the small systems:

| System | First build | With the cuts | What was cut |
|---|---|---|---|
| `oc_hideouts::tend` | twice, 20 and 39 s | nearly nothing | the walking maps come from the file `data/walks.bin`, made on the PC with `--walks` |
| drawing | 91 | 66 | texts and map change four times a second on low, and their pieces are turned to the card's form word by word |
| Bevy's scheduler, `Update` | not noted | 30 | |
| `core::move_all` | 39 | 23 | on low everybody but the player moves in longer steps, and touching is looked for in every second tick |
| `oc_people::think` | 17, single ones 90 to 160 | 17, the same peaks | the lamps of crossings are only read within 250 m of the player; the peaks are newcomers looking for a place out of sight |
| `oc_water::move_boats` | 18 | 9 | on low, beyond 40 m moored boats lie still, not beyond 150, and the others move in steps twice as long |
| `oc_traffic::think` | 7 | 7 | |
| `oc_missions::think` | 7 | 7 | |
| `oc_air::fly` | 500 in the first ten, then nearly nothing | 6, of it 5 from the first two pictures | on low standing aircraft sleep at once |
| `oc_hud::show` | 8 | 4 | four times a second on low |

The first three pictures still take 4.3, 1.6 and 0.5 s: everybody gets a place at once.

**The third round, 9.8 to 11.6 pictures a second.** The run of 20 game seconds took 24.0 s, with `pass: true` and 95 MB at most. In ms a picture:

| Part | Average | Middle | 95 of 100 below | Most |
|---|---|---|---|---|
| Rules, one step shared by two pictures | 83 | 54 | 156 | 2446 |
| Painting texts and map | 2 | 0 | 7 | 16 |
| 3D scene, texts and map onto the picture | 27 | 18 | 68 | 125 |
| **Whole picture** | **117** | **81** | **190** | **2470** |

With a picture for each step (`--whole`) the same build shows 7.6 to 8.1. Loading takes 66 s. The first two pictures took 1.5 s each and the next thirty 167 ms; from
the 33rd on it is 86 to 102 ms. What was changed for it:


- On low the rules go five times a second in steps of 0.2 s. In the middle of each step, after everybody has thought and before anybody moves, a second picture
  is drawn, with everything half a step farther on its way ([one pair](shots/between/)). So each step's work is shared by two pictures. `--whole` draws one a step, for comparison.
- The boxes that are added to the city's solids later (shutters, parked aircraft, loose parts) are gone through only by those within 16 m of one. About ninety
  stand around the place where the player begins. Counted: the height of the ground under wheels and feet took 373,000 instructions a step, now 225,000.
- The rim of the round map is drawn without testing every dot inside it.
- Sight lines pass over what is above or below them, cars too far apart are not compared, waves without height are not worked out. On low cars are sorted every fourth
  tick of the movement and touching is looked for in every fourth; newcomers come one by one.
- From the costs lane: loose boxes, depots, the sort of a car's sound and bodies far from a lane.

On the PC, 60 game seconds, all with `pass: true`; ms of rules a picture, average and middle:

| Build | Rules | Pictures |
|---|---|---|
| Longer steps, a picture between | 0.63, 0.58 | |
| Sight lines, waves, newcomers, coarser touching | 0.42, 0.37 | |
| With the costs lane's repairs and the finer squares | 0.35, 0.30 | all 61 the same, dot for dot, as those of the row above |

A step now takes 2.0 to 2.6 million PC instructions, a picture half of that. Tried and taken back: a small outline of every box beside the lists of the cells. It saved
nothing, because a cell of the city holds only 1.7 boxes on average.

**A fault of the compiler to know about:** GCC 15.1 for the 68k sometimes loses the lower half of a 64-bit product in large functions, without a word. Our renderer is
full of such products. The test program was right all the same, before and after; in the first build of the game the player's legs were too short, and are as on the PC
since the toolchain avoids the fault (rust-amiga `5ba3376`).

**CM4 and other PiStorms are not measured.** From the CoreMark charts we take 300 million real instructions a second for a CM4 at 1.5 GHz, 215 for a
Pi 3A+ and 200 for a Zero 2 W. That gives 33 ms for the low rules on a CM4. The same way of reckoning, from bare speeds, was more than twice
too good for BigMig, so the CM4 lines may be too good as well.

### Measured on other old machines

| Machine | Program | Result |
|---|---|---|
| Minimig core on MiSTer (68EC020, 2 to 5 MIPS, no FPU) | this renderer, city of the first version, 320x240 | checksums right; 3,372 ms a picture: 745 to 2,927 for turning and sorting, 1,099 to 3,109 for filling |
| 486 core on MiSTer, DOS | this renderer, 320x200, four views | 7.0, 12.6, 8.0 and 4.7 pictures a second, 80 to 90 of 100 parts of it drawing |

So on a 486 the drawing is what counts, on BigMig the rules and the calls.

## The renderer

Beside the running game above, five hard views of a district made from our own city data, with far more on the street (9 tiles, 390 cars,
282 people), on the full setting and drawn by the software back end:

| | 320x240 | 640x480 |
|---|---|---|
| Street with trees and taxis | [picture](shots/1-street-320.png) | [picture](shots/1-street-640.png) |
| Crossing | [picture](shots/2-crossing-320.png) | [picture](shots/2-crossing-640.png) |
| Towers from below | [picture](shots/3-towers-320.png) | [picture](shots/3-towers-640.png) |
| From above | [picture](shots/4-roofs-320.png) | [picture](shots/4-roofs-640.png) |
| Night | [picture](shots/5-night-320.png) | [picture](shots/5-night-640.png) |

**Measured** per frame. The software columns were counted again with signs, gates and boxes in; the columns of the 3D library show the first way of
handing over, before the hidden was left out:

| View | Software, 320x240 | Software, 640x480 | 3D library: our side | Calls, corners sent | Fill, in screens |
|---|---|---|---|---|---|
| Street | 7.7 M instructions | 13.2 M | 0.34 M | 648, 18,324 | 1.97 |
| Crossing | 2.9 M | 6.2 M | 0.23 M | 453, 14,016 | 1.46 |
| Towers | 5.7 M | 11.2 M | 0.29 M | 568, 18,632 | 2.04 |
| From above | 10.3 M | 16.5 M | 0.42 M | 762, 21,280 | 1.38 |
| Night | 5.6 M | 11.1 M | 0.31 M | 550, 16,744 | 1.89 |

### Frame estimates

| Pictures a second | Full | Low | Low, nearest lane fixed |
|---|---|---|---|
| **BigMig, MiniGL 640x480** | 3 | **7 to 10** | 9 to 12 |
| BigMig, software 320x240 | 2 to 3 | 5 to 8 | 7 to 9 |
| CM4, MiniGL 640x480 | 10 | 26 | 34 |
| CM4, software 320x240 | 9 | 23 | 29 |
| Pi 3 / Zero 2, software 320x240 | 6 | 16 | 20 |

- BigMig's lines come from the tables above: drawing measured, rules estimated. "Nearest lane fixed" takes away the whole cost of that search; the new
  search will cost something.
- The CM4's and the Pi's lines are older guesses from bare speeds and may be too good.
- 640x480 costs 1 ms more than 320x240 through MiniGL; in software it is not worth trying.
- Any of these can be wrong by a factor of two. Sound is not in them.

### How the renderer meets the weak spots of BigMig

- Little memory traffic: no depth buffer and no overdraw in software. Each pixel is written once and read twice when textured.
- Drawing goes to fast RAM and is then copied to the graphics card's screen, which takes 0.46 ms in 8 bit. Chip RAM (4.2 MB/s) is never
  used: one 320x240 picture through it would take 18 ms.
- The inner loop has no jump per pixel. The rest does jump a lot, and one frame uses **50 KB of code**. The A9's fast cache holds
  32 KB, and translated code is larger. This is the software renderer's main risk there; the 3D route needs only 10 to 14 KB.

## The two machines

### BigMig

| | |
|---|---|
| What it is | [BigMig-Emu68A9](https://github.com/raparici/BigMig-Emu68A9) by Ruben Aparicio: an Amiga core for MiSTer in which the DE10-Nano's second Cortex-A9 runs 68k code through a JIT. First public on 2026-08-12, release seen 20261201, GPL-3.0 |
| **Not** the ordinary Minimig | that core uses the TG68K processor in the FPGA, measured 2 to 5 MIPS. It runs our renderer, but at 3.4 s a picture |
| Processor | 68EC020, 68040 (recommended) or 68060 mode; FPU with double precision; 800 MHz, optionally 1000 or 1200 |
| Memory | 2 MB chip, 264 MB fast; measured speeds above |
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
| 2 | **Done on BigMig:** floats run in its FPU at 225 to 263 million a second. Trap: it does not round 32-bit floats held in registers, so results differ in the last digits from the PC. A CM4 is not measured | - | - |
| 3 | **Done:** a std is there (rust-amiga: files, clock, print, threads), and the game says `pass: true` on BigMig | - | - |
| 4 | **Done:** time of one rules frame on the real machine, 129 ms on low | - | - |
| 5 | In the game crates, good for every version: nearest lane by cells is **in**, not counted again. The low setting is **done**: 7 M a frame | 5 M instructions a frame, counted with the tool here | fewer people may feel empty |
| 6 | The drawing plugin is **done** for software, with texts, map, signs, gates, piers, hideouts and effects. MiniGL draws right pictures on BigMig, and the game runs with it there | `minigl` shows the same as its [`plain` picture](shots/3d/expected-320.png) | MiniGL differs between machines |
| 7 | **Done on the PC:** the whole city as one big-endian file of 2.5 MB, no streaming needed; coarse cars and people | 2.8 MB textures; memory: see the seventh round | sounds come on top |
| 8 | Keys, mouse, joystick and saves are **done**, to be tried on BigMig. Sound through AHI | playable | - |
| 9 | Later: ogles3 for Pi 4 and CM4 | - | - |

The rest of step 6 can go on now on the PC, without any toolchain. If step 1 or 2 fails, the renderer in
[`render`](render/src) still works for a small separate program. It uses no floats and only `core` and `alloc`.

**What to do next for BigMig, in this order:** the police's `officers::act` with its rare steps of 200 to 800 ms; the first two pictures; the pictures between the third and the 32nd, the pieces of texts and map sent to the card
(45 ms in one picture of twenty) and Bevy's scheduler. If there is room above 10 pictures
a second, give it back in this order: end of the view from 320 to 480 m, small things at 6 instead of 4 eighths of their distance, more people. Each
is one or two numbers of the setting `Detail` or of the limits, and none needs new art.

## What the game needs from the toolchain

Target machine: BigMig (MiSTer FPGA, Emu68-A9), a 68040 with FPU to the program, with a lot of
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
| [AmigaPorts/m68k-amigaos-gcc](https://github.com/AmigaPorts/m68k-amigaos-gcc) | FPU code |
| AHI headers with a clear licence | sound. MiniGL needs none: the library hands out a table of its calls |
| [volamos](https://github.com/sidick/volamos) | runs command-line tests without a Kickstart |
| BigMig on MiSTer | 3D tests and true speeds. ROMs never go into the repository |

Left out for licence reasons: vasm, vlink and vbcc (not open source).

## What is taken from elsewhere

No code. The renderer, the converter and the stand-in are our own work. The city is our own data. Projects under the GPL and reVC
were not copied from. Their published figures and ideas are only cited.

### The fourth round: long and hard runs, and playing by hand

Measured on BigMig at 640x480, low, with a package whose repairs below were not in it yet: 97 ms a picture on average and 80 in the middle, before 117 and 81. Loading takes
64 s. The three hard minutes ran through without an error. With the repairs, in the same three minutes:

| BigMig, `--trial` | before | with the repairs |
|---|---|---|
| memory at most | 133.9 MB | 86.3 MB |
| a picture, average and middle | 90.7, 60.4 ms | 82.3, 61.8 ms |
| drawing while the picture darkens after an arrest | 106 to 182 ms | 37 to 56 ms |
| a picture in the five seconds around nightfall | 387 ms | 106 ms |

All nine starts of that package came through, and by hand a picture takes about 77 ms. `--spans` itself makes the rules slower and takes 15 MB in three minutes. With it the
slowest picture was 1195 ms, of which `oc_police`'s `officers::act` 794 and `oc_people`'s `think` 236: the next things to look at. The first two pictures after loading
still take 3 s each.

- **Texts.** On BigMig the first and last strokes of some texts were missing. The card takes a texture's colour from the lower left edge of a dot and rounds down; the PC's
  picture takes it from the middle. The 3D side now lays a test pattern when it starts, reads it back and shifts the texts by what it finds. On BigMig that is half a dot to the right and a quarter up, and all strokes are there.
- **Half see-through tiles.** MiniGL looks at a texture's picture to choose how to keep it. After a picture that is solid all over, or has only solid and empty dots, the
  texture's dots are only there or not, whatever comes later, and it takes no other format. So such a picture gets one dot with a cover of 238 of 255, which nobody sees. The
  start tries this and two other remedies, reads them back and takes the quickest. On BigMig all three are right.
- **A darkening picture.** After an arrest all 80 tiles went to the card again at each of 12 steps, 3.8 ms each, and a picture took 200 ms for some seconds. A tile of one
  colour is now a square without a texture, and nothing is sent.
- **Nightfall.** It built a second city beside the first: 36 MB more, 133.9 MB at most, and a stop of 3.4 s. Now each quad notes its material and light in two bytes, and
  colours and skins change where they are, over about 130 pictures. The pictures are the same to the byte as those of a new city, on the PC and on BigMig.
- **The first pictures.** The first five steps of the rules, in which everybody gets a place, run behind the loading picture, which is there from the start with a bar.
- **`--trial`** leads the bot through three hard minutes: the place with the most buildings by day, there with three stars, there at night. The slowest step was
  3.2 ms. The police's search for a way was the cause: when the goal lay in a car or a wall it went over all 6561 squares. It now stops at the nearest free square, and so
  does the army's. Of 157 ways compared side by side all came out the same, in 0.08 instead of 0.34 ms on average. The slowest step is now 1.6 ms. Five of the searches still take
  about 1 ms, because their goal cannot be reached at all; that may be 200 ms on BigMig.
- **Memory.** 15 game minutes of the trial: 77 MB held at the start, 80 after three minutes, 82 to 83 at the end, 84 at most. It levels off.
- **By hand.** `--play` has no bot: keyboard, mouse and a joystick or pad, with saves beside the program ([how to start](bevy/play/START.txt)). `--type` presses keys for a
  test. Walking, turning, driving, shooting, the map, the phone, the menu, saving and quitting were tried that way and looked at in pictures.
- **A package.** [`pack.py`](bevy/play/pack.py) puts together what an Amiga needs: 75 MB, without the sounds and the desktop's car models. The PC draws the same 13 pairs of pictures with
  and without them.

### The fifth round: the police's searches, the first pictures, driving

Measured on BigMig at 640x480, low:

| BigMig | before | now |
|---|---|---|
| slowest step of `oc_police`'s `officers::act`, `--trial --spans` | 794 ms | 145 ms, once; 0.7 ms on average |
| slowest picture, `--trial --spans` | 1195 ms | 482 ms |
| from "loaded" to the first picture | about 6.5 s | 5.5 s in the trial, 4.0 to 4.2 s by hand |
| memory at most, without `--spans` | 86.3 MB | 86.2 to 86.5 MB |

- **Ways on foot.** The police and the army now share one search, `oc_city::ways`. It finds out what stands in blocks of nine by nine squares at once and leaves out squares
  that are reached already. 96 ways of the trial compared side by side: all the same, in 57 % of the time on the PC. On low a search looks at 1000 squares a step and
  goes on in the next one (`World::patience`); until it is done, the old way is followed. Who has no old way stands still for up to about a second.
- **The first pictures.** The "first two pictures, 3 s each" were mostly a wrong count: it took in the steps that place everybody while the loading picture still stands.
  Now three such steps run instead of five, and the count starts at the first real picture. Boxes that join the city later (`World::add`) no longer sort all 128,000 anew.
- **By hand.** With a pad on BigMig: 155 s of driving in one go, steering and backing out, up to 69 km/h. The red button strikes on foot and brakes in the car, for
  example 56, 40, 23 km/h a second apart. Two pictures of it on BigMig: [driving](shots/bigmig/by-hand-1.png), [a junction](shots/bigmig/by-hand-2.png). 17 of 20 presses on foot struck.
  The lost ones have two causes. After the machine is switched on, `lowlevel.library` calls a joystick "unknown" until the stick is first moved, and the game ignored
  the port until then: 0 of 12 presses, on every fresh start. The library's button bits are right all along, so the game now takes the two buttons at once. And a tap
  shorter than a slow picture could fall between two readings; the port is now read seven times a turn instead of once.
- **Saving on BigMig.** Save by the pause menu, walk on, load: he stands where he saved, also after a new start of the program. The press that chose "Save" also struck a blow
  in the street; a button that is down when a menu opens or closes now says nothing until it is let go.
- **Keys that stayed down.** Keys tapped on BigMig were often held for ever: he walked on by himself, the menu took a key once only. The Amiga had reported every release. The
  fault was in the way from LLVM's code to C (`ir2c`): a 24-bit value LLVM leaves undefined became a 32-bit C variable nobody sets, and its upper eight bits, which LLVM counts on
  being 0, went into the mark "down". So an "up" could turn into a "down", never the other way. The game has about 885 values of 24, 48 or 56 bits like that; `ir2c` now sets them.
- **`--tell`** writes into `steps.txt` what the player does, and `--type` also moves a joystick: `142:jul*4` is up and to the left for four turns from turn 142.
- **Seen, not repaired.** With the player's car on a crossing the cross traffic can jam for a minute or more. This branch is older than the traffic's repairs for that in train 11.
  The slowest step is now `oc_people`'s `think`, 250 to 270 ms when many people take fright at once.

### The sixth round: train 12

The branch jumped from an old main to train 12: 47 crates of the game instead of 17, about twice as many systems, and among them things this renderer cannot show. As it
came, the trial needed 220 MB on the PC, against 80 before. Now 83 to 88 MB, by these steps, each measured in the same 180 seconds:

| Step | at most, PC |
|---|---|
| train 12 as it is | 220.5 MB |
| Bevy's order of systems kept in tables of bits ([own copy of `bevy_ecs`](bevy/ecs/CHANGED.md)) | 129.5 MB |
| eleven crates left out by name ([`plain.rs`](bevy/play/src/plain.rs)) | 107.3 MB |
| the hideouts' walking maps in flat lists, and the meshes of street signs not kept without a renderer | 88.1 MB |
| the shapes of boats and aircraft dropped, which are boxes here | 83.4 MB |

- **Left out on the Amiga:** animals, birds, the farm, alligators, horses, hunting, the replay, film scenes, life in the sea, wild animals, the zoo. None of them is drawn here.
  Snow, too, is not drawn, and the crowd's size stays 32 in any weather.
- **What the rules cost**, mean of four counted steps on low: 1.84 million PC instructions before the merge, 2.27 now. Asking for a road was 279 thousand of it: each search went through
  all 1232 pieces of road in full. A box round each piece now says beforehand that it cannot be the one. On 240,000 searches old and new give the same piece; twice another place on it, as
  near as the first to the last digit. Bevy's executor also asks less for each system.
- **New places.** The converter knew only the old city, so the market, the wheel's place, the beach and the villages outside were invisible walls. It now builds in what always stands there,
  boxes at an angle as steps. What stands only at some hours, such as the market's stalls and the stage, is drawn by the play program while it is there. Pictures:
  [the fairground](shots/train12/fair.png), [the building site](shots/train12/building-site.png), [market and concert](shots/train12/market-concert.png),
  [other places](shots/train12/places.png). The crane and the scaffolding at the building site stand only here, for their outline; nothing about them is solid.
- **Solid and not seen.** `--unseen` compares every box that stops a person or a car with what is drawn there. Of 126,584 boxes 3,468 were not drawn. Now 919 are left: 771 of them high
  up on fronts, and 148 that nobody meets as a wall: furniture behind the closed front of the first home, parked aircraft and boats, which are drawn as models, and things under water.
  To do again after every change of the city: run the converter, then `oc-amiga-play --city <file> --low --unseen --seconds 30`, built with the feature `spans`.
- **Past the edge.** The city file ends 1013 m from the middle; east of that lay a brown plain. The sea now goes on there, with the two islands in it and what is built on them.
- **`--from x,z,x,z:day,hour`** puts the player down at the first place, looking at the second, on that day (0 is Monday) at that hour. The pictures above were made with it.
- **Memory of a long drive.** `--trial-long` drives through the whole city for 20 minutes. It grew from 81 to 87 MB on the PC and would have ended near 99 on BigMig after an hour. `HOLDERS=300,6000`
  in the environment (feature `spans`, Windows) lists who asked for what is held at the second count and was not yet at the first. It was Bevy: each of the 880 kinds of entity had a list
  with room for every bundle there is, 45 to 90 KB each and nearly empty. [Our copy](bevy/ecs/CHANGED.md) keeps only the few that are used, and two bytes instead of a whole word for the
  place of each component. Now 73 MB at the start and 75 after 20 minutes, 80 at most while loading, and nothing had to be left out.
- **The table of times** behind `--trial` took 112 bytes for every picture for ever. It keeps the last 8000 pictures now.
- **The little map.** Lines of buses, trams and ferries were noted dot by dot, each dot up to nine times: up to 13,700 orders for one map, four times a second. Each dot is noted once now, in runs.
- **Pictures a second.** Escape, Settings, Picture, "Frame limit": "10, steady" is the start value. With "None" pictures come as fast as they are ready, and a step of the rules is as long as
  the last ones took, between a sixtieth and a fifth of a second.

### The seventh round: speed and memory

Train 12 made the game slower and larger on BigMig than the package before it. The bench's trial of 180 seconds, ms a picture (package 14 began at another place, so its row is
only a rough comparison):

| Package | Average | Middle | 95 of 100 below | Most | Memory from outside, 10^6 bytes |
|---|---|---|---|---|---|
| 14, the old main | 79.1 | 63.0 | 153 | 427 | 140 at most (about 120 was noted earlier) |
| 15, train 12 | 133.7 | 103.0 | 261 | 1225 | 174 to 178 |
| 15 with pieces of 128 instructions | 121.5 | 96.5 | 235 | 694 | |
| 15 with pieces of 64, another way driven | 136.4 | 107.9 | 280 | 596 | |
| 17, cheaper rules, translated for speed | 121.5 | 94.4 | 236 | 1980 | 158 |
| 17, tuned, mean of two runs | 118.5 | 93.6 | 243 | 1492 | 143.4 |
| 17, tuned, pieces of 128, mean of two runs | **108.4** | 89.1 | 211 | 976 while playing | 143.4 |
| 15 with pieces of 32, another way driven | 153.7 | 122.9 | 306 | 713 | |

Memory has two numbers from here on. "Held" is what the game asked for, as it counts itself. "From outside" is what is missing from the machine's free memory, with the program itself.

- **Why it is slower.** BigMig's processor, Emu68, translates 68k code piece by piece and keeps the result in a store of 64 MB. Both packages overflow it. While playing, 14 has 6 to 7 pieces
  a picture translated again, 15 about 47, at about 0.34 ms each. So the size of the code that runs counts, beside the work it does.
- **It is the amount of different code, not the work.** For the same four pictures a PC does 8.4 million instructions in 14 and 8.8 in train 12, but they lie in about 620 KB of code in 14 and
  1,120 KB in train 12. Some 400 KB of that was the engine's own wrapping around each of 370 systems: the same few steps, compiled anew for every one.
- **Shared wrapping.** In our copy of `bevy_ecs` those steps (checks, clock, finding a resource, looking for new kinds of things) are now functions that stand in the program once, and each
  system's own part stands there once and no longer twice.
- **Emptying the store does not help.** Doing it every 2 or 10 s left the translations the same and cost 0.17 s each time.
- **The length of a piece can be set** in a register (JITCTRL, 0x0eb). The game now asks for 128 instructions instead of 256, but only where Emu68 is known for certain. On
  BigMig that is the board Emu68 itself puts into the machine for the hard disk, maker 25197, product 1, serial number "BIGH"; elsewhere exec's `devicetree.resource` with the key
  `/emu68`. BigMig has no such resource, so package 17, which asked for that alone, changed nothing. Only that field is changed, and the old value goes back at every end the program controls. `--keep-pieces` leaves it alone.
- **The smaller program.** The feature `slim` leaves out eleven crates that do not run on the Amiga anyway: 63.6 to 52.2 MB. Translated for size it is 36.6 MB.
  [`tools/tune.py`](tools/tune.py) translates what runs often ([`hot.txt`](tools/hot.txt)) for speed and the rest for size.
- **Cheaper rules with the same picture**, thousand PC instructions a picture, standing at home:

| What | Before | After |
|---|---|---|
| the little map, in a picture that paints it: each tile of the ground added up once and kept | 940 | 313 |
| water and boats: people far from every boat and deck are not asked about | 434 | 287 |
| walls: looked up in a table of squares; this had been lost in a merge | 412 | 215 |
| **whole picture** | **13,810** | **13,390** |
| **whole picture that paints the map** | **16,990** | **15,050** |

  Twenty pictures of the trial are the same dot for dot before and after. The time on BigMig is not measured yet.
- **Long pictures.** Two of them were `steps.txt` being written while the game ran, one was the closing report. The lines are now kept in memory and written at the end, and on a panic.
  Every round of the rules over 0.5 s is noted with the system that was running.
- **Where the memory went.** Most of the growth is the program itself, 32.4 to 63.6 MB. About 20 MB more was neither the program nor "held": pieces that were freed after loading but stay in the
  allocator's lists, and boxes. Boxes are now dropped when they are done with (12.3 MB), loading peaks 7 to 8 MB lower, and models are made when they are first seen (3 MB).
- **Reading the city.** Six threads read the city's 28 MB of files at once, all of them in the first turn. There are now as many readers as processors, at most six, so one on the Amiga.
  `--memory` notes twice a second what is held and what is free, and writes it down at the end.
- **The corners of the city.** The largest single piece was the list of corners for the 3D library: 16.3 MB for all 169,000 faces of the city, of which a picture shows at most some 1,800. A face
  is now made when it is first seen, and there is room for 8,192 of them (0.8 MB). The pictures are the same dot by dot.
- **The building site.** Facing it cost 1,332 triangles more at 30 m. The converter cuts whatever overlaps in plan into columns, and the crane's arm lay over its mast and the scaffolding.
  With the arm beside the mast and fewer poles it is 542 more, 236 at 100 m, and looks the same.

### The eighth round: less work

BigMig keeps translated code in a small fast store, so much different code in one picture costs more than its instructions. That was part of what made the city of train 12 slower than the one before; the
rest is simply more work, spread over many small rules. `--times` measures each of them on the machine itself. In one round (two pictures) the rules took 109 ms before and 146 ms after. About 18 of the 37 ms
are rules that did not exist before (buses, rescue, errands, city life and more), 6 the ring where the police search on the little map, 5 the officers. The rest is spread thin.

What this round leaves out changes nothing in the game, and with equal loading the three minutes of the trial give the same pictures:

- The engine's own even steps ran 13 times in each round, and no rule of the game uses them.
- The search ring on the little map is drawn in runs instead of dot by dot.
- Boats too far apart to meet are sorted out once in a round instead of in every step, and boats beyond 200 m take steps twice as long (`--every-round` turns that off).
- Free ground beside a walk line is looked at only where somebody asks, from the nearest place outwards.
- A branch of the city's tree that lies wholly inside the picture is not asked about its edges again.
- The clock is read after 64 rules instead of 16; one look costs 16 µs there.
- Without sound nothing works out short sounds any more. Each shot used to send six rays through the city for its echo.

On BigMig that is 85.5 ms a picture in the trial, after 97.3 before it, with 122 MB at most from outside.

**Pictures over half a second.** They came at the same places in every run, about 45 s and 112 s into the trial, spread over many rules. When something turns up with a set of components that nothing
had before, every query of the game looks whether that is for it, and in Bevy each has a copy of its own of the code for that. On the PC the picture at 45 s used 172 such copies, 110 of the 155 KB
of code that other pictures do not use, and BigMig translates each of them first. Our copy of `bevy_ecs` now has one for all queries. For two whole trials it was compared with the old copies: always the same answer.

**Texts and map.** A tile of 64 by 64 dots takes about 4 ms to reach the card, and 2.1 a picture were sent, mostly for a few digits or a turning map. The overlay now tells which part of a tile
differs from what the card already has, and only that goes over: on the PC 8.0 of 14.3 million dots in one trial. MiniGL is tried at the start with a pattern whose every dot is read back; if one lands wrong, whole tiles are
sent as before. `steps.txt` says which it is.

**Largest piece of memory.** Of 53 requests for 1 MB and more, during the start and 10 s of the trial, the largest is 28.4 MB and the next 12.3 MB. Ordinary play and saving were not looked at.

**Package 22, measured** in the same trial, two runs, beside package 14 on the same day:

| | 22 | 21 | 14 |
|---|---|---|---|
| Whole picture, average | 80.7 and 81.1 ms | 85.5 and 85.6 | 79.1 |
| Rules | 53.8 and 54.2 | 55.1 and 55.2 | 49.5 |
| Transform | 7.4 and 7.5 | 7.7 and 7.6 | 6.2 |
| Laid over, all of it | 17.2 | 20.3 | 19.6 |
| of it, tiles sent | 4.2 | 8.5 | 10.3 |
| Triangles | 840 | 840 | 642 |
| Most memory, from outside | 121.9 MB | 122.4 | 140.4 |

The pause in the middle is gone in one run and 504 ms in the other, after about 600. What remains at the very end, 1.5 and 2.2 s, is the trial writing its report. A dot at the corner of each part
that is sent may be 8 to 12 steps of 255 darker than the ground beside it: MiniGL needs one dot of half cover to keep a texture's cover at all.

**Not built: what could bring the missing 2 ms.** Package 22 went to the owner as it is, and work on the Amiga rests until more is asked for. The gains are estimates from the table that `--times`
wrote for package 21, not measured:

| Change | Gain a picture | What one notices |
|---|---|---|
| Groups of background rules only every second round, spread over the two, with a start option to turn it off. Never for the player, the driven car, police in a chase, shots, collisions or timers on the screen | about 2 ms | should be nothing |
| People beyond 60 m move every second round | about 2 ms | far walkers may move less smoothly |
| Rules one step for three pictures instead of two | 20 ms or more | controls answer later; not advised |

The first alone may just reach package 14, both together probably do. Neither is aimed at the single picture of 504 ms. The dearest single rules left are the officers' (`officers::act`, about 3.6 ms a picture), `move_all` and the screen texts.

## Changed in the game's own crates

The branch stands on train 12 of main (`1d4789d1`). Without these resources the game does what it does in main:

| Resource | Where | Default | Low |
|---|---|---|---|
| `MostDriving` | `crates/oc-traffic/src/plugin.rs` | not there: the game's own setting `Plenty` decides | 10 |
| `MostParked` | `crates/oc-economy/src/plugin/mod.rs`, `parked.rs` | not there, as above | 30 |
| `MostPeople` | `crates/oc-people/src/plugin.rs`, `population.rs` | not there, as above | 32 |
| `HudNotes` | `crates/oc-hud/src/plugin.rs`, `canvas.rs`, `city_map.rs` | not there: the game paints its picture | there: the canvas only notes what to draw, on both settings |
| `NoFigures` | `crates/oc-figures/src/plugin.rs`, `wants.rs` | not there: every person's skin is bent | there: it is not |
| `Unheard` | `crates/oc-sound/src/plugin.rs`, `wants.rs` | not there: sounds are worked out | there: only what the radio says, which is on the screen |
| `HudNotes::pause` | `crates/oc-hud/src/plugin.rs` | 0: the screen's texts change in every frame | 0.25 s |
| `Walks` | `crates/oc-hideouts/src/plugin.rs`, `nav.rs` | not there: walking maps are worked out when a hideout comes near | there on both settings: they are read |
| `Sim::coarse` | `src/sim.rs` | false | true |
| `Asleep` | `crates/oc-water/src/plugin.rs`, `boat.rs` | moored boats lie still beyond 150 m, no longer steps | both beyond 40 m |
| `Settles` | `crates/oc-air/src/plugin.rs` | 1 s | 0.15 s |
| `Longest` | `src/core.rs` | a step of the rules is at most 0.1 s | 0.2 s |
| `Asleep::calm`, `decks` | `crates/oc-water/src/plugin.rs` | waves and decks everywhere | waves within 200 m, decks to stand on within 120 m |
| `Asleep::slow` | `crates/oc-water/src/plugin.rs` | no longer steps | boats beyond 200 m move in steps of two ticks |
| `HeadlessPlugin::brief` | `src/headless.rs` | the headless check counts every kind of message | it does not |
| `Never` | `src/timetable.rs`, `src/start.rs` | not there: the game times its systems | there on both settings: it does not |

Fewer people than usual (`MostPeople`) now also means that they come one by one, with fewer tries for a place each.

These changes hold for the desktop game too:

- `crates/oc-police/src/roads.rs`, `turn.rs`, `crates/oc-rescue/src/roads.rs`: a box round each piece of road, see the sixth round.
- `crates/oc-hideouts/src/nav.rs`: the walking maps in flat lists, 5.5 MB instead of 17. The files of `--walks` are the same to the byte.
- `crates/oc-economy/src/parking.rs`: places to park sorted from west to east, so that only the near ones are looked at.
- `crates/oc-sky/src/plugin.rs`: the signs' meshes are dropped when there is no renderer to take them.
- `crates/oc-city/src/export.rs`: as many threads read the city's tiles as there are processors, at most six as before.
- `src/car.rs`: cars too far apart to touch are not compared corner by corner. The same.
- `crates/oc-hud/src/view.rs`: the search ring in runs, the same dots.
- `crates/oc-water/src/plugin.rs`: which boats can meet is sorted out once in a frame.
- `crates/oc-people/src/streets.rs`: free ground is looked at slot by slot, when asked. The same places come out.
- `crates/oc-city/src/collide.rs`: the map of loose boxes in words of 32 bits. The same.
- After a frame longer than 0.1 s the crowd follows the clock for up to a quarter of a second instead of a tenth.

What earlier rounds changed besides (the police's searches, the lamps of crossings, sight lines, "Save game" in the pause menu, the four repairs of the costs lane) is in main since
train 12 and needs no list here.

## Not proven

- The seventh round's repairs on BigMig: time, memory from outside and the largest single piece. START.txt gives provisional numbers until then.
- Why one start of seventeen on BigMig ended in a restart of the machine during the first turn. A tool of the test bench that changed `lowlevel.library` ran beside it; the 19 starts since then without that tool all went well.
- Whether a person at the machine can play it. On BigMig walking, the car, the menu and leaving the game work by keys and mouse and by a pad with two buttons, all pressed by a program through the MiSTer's input. The other buttons of a CD32 pad were never tried. Effects of the MiniGL
  picture have not been seen there.
- The renderer's 16-bit order of bytes on a real graphics card. BigMig's 16-bit modes have the bytes swapped; 8 and 32 bits are proven there.
- Memory with sounds loaded.
- The three limits and the screen's notes in the normal game. They compile here; the main workspace was not built or tested on this PC.
- That two runs with the same seed are always equal: the bot took other streets in some early ones. Of the last seven on the PC all pictures were the same, but for the
  title of the song on the car's radio, which follows the real time of day. The counted frames are single samples.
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
- MiniGL 29: calls and numbers read from the public headers in [WarpMiniGL](https://github.com/arczi84/WarpMiniGL) (`sdk/v29_1`); no file was copied
- PiStorm: [Emu68](https://github.com/michalsc/Emu68), [charts](https://pistorm.github.io/docs/benchmarks/),
  [Quake claims, 2026-10](https://www.amiga-news.de/en/news/AN-2026-10-00035-EN.html)
- An open city on a 68k Amiga exists as a [port of another game](https://github.com/mariuszk911/reVC) (2026-12-08). It has no usable licence, so
  nothing was taken from it. It publishes no frame rates
