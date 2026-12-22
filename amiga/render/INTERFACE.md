# The renderer's interface

One core for the Amiga, DOS and anything else without a graphics card worth the name. This folder is its home; other
repositories hold unchanged copies and take changes from here.

It is `no_std` with `alloc`, has no dependencies, uses no floating point, no atomics, no threads and no clock, and knows
neither Bevy nor any screen. It needs an allocator, 32-bit whole numbers and a 32 x 32 = 64 bit multiply.

## One picture

```rust
let city = City::read(bytes)?;                       // once: the .oca file, big-endian, read byte by byte
let (sines, r) = (Sines::default(), Reciprocals::default());
let mut front = Front::default();
let mut soft = Soft::new(320, 240);                  // 8 bits; Soft::new_16 for 16

city.movers.clear();                                 // every frame: what moves
city.movers.push(Mover { x, z, y, yaw, kind, material, size: [0; 3] });
let mut view = View::new(Eye { at, yaw, pitch, night }, 320, 240, &sines, &r);
view.detail = Detail::LOW;                           // or leave it at Detail::FULL
let mut work = Work::default();
front.look(&city, &view, &mut work);                 // what is seen, nearest first
soft.work = work;
soft.draw(&city, &view, &front, &r, &sines);         // soft.pixels now holds the picture
overlay.onto(&mut soft.pixels, 320, look, night);    // texts and map, see below; look = &city.looks[night as usize]
```

After the lists have grown in the first frames, a frame allocates nothing.

## What goes in

| Type | Size | Fields |
|---|---|---|
| `Mover` (`repr(C)`) | 24 bytes | `x, z, y`: metres in 16.16, `y` is the height of the feet or wheels, streets are at 0. `yaw`: 65536 to the circle, 0 looks along +z, a quarter turn along +x. `kind`: a `models` constant (car, van, person, stride, lying, bike, ridden, truck, boat, plane, helicopter). `material`: paint or shirt; `city.nearest([r, g, b])` finds one, once for each thing. `size` in 1/256 m: zeros for a model; for `BOX` half its width, its height, half its depth; for `PUFF` its radius three times |
| `Eye` (`repr(C)`) | 12 bytes and three fields | `at`: metres in 16.16; `yaw` as above; `pitch`: positive looks down; `night`. There is no roll |
| `Detail` (`repr(C)`) | 16 bytes | `far`: end of the view, at most 640 m; `small`: eighths of the usual distance for trees, posts, markings and movers; `haze`: one of eight steps is 2^haze metres; `tiny`: with a 3D library, what looks smaller than a square of this slope is left out. `FULL` is 640 m, 8, 6, 1/228; `LOW` is 320 m, 4, 5, 1/114 |

At most 65,535 movers; those outside 1016 m to any side may vanish. Heights are free, but the order of things is decided in
the plan, so a mover inside a house's outline must stand on its roof or higher.

### Effects

`effects::Effects::new(64)` (24 for a slow machine) holds short effects: `burst(kind, at, way, size)` starts one (muzzle flash,
tracer, dust, spark, glass, smoke, flame, splash, skid, blast), `step(dt)` ages them, `show(&r, eye, &mut city.movers)` adds them to
the movers as puffs. Smoke and dust cover every other row in software, so that one sees through them. `eye` is where one looks
from: the bright core of a flame is moved towards it, so that the flame does not hide it.

### Texts, bars and the map

`overlay::Overlay::new(width, height, letter)` is a layer of one byte a dot over the picture. `letter` gives the rows of a
character. `wipe`, `rect`, `text` and `plan` (one row of a turned map) paint into it, only where something changed; what is not
wiped stays from frame to frame. Every row keeps a list of its painted runs, so `onto` (8 bits) and `onto_16` copy those and look
at nothing else. The 3D library gets the layer from `Scene::draw(.., Some(&mut overlay), gl)` as tiles of 64 x 64 dots in 4-4-4-4
with the alpha in the lowest bits: `Gl::tile` only for tiles that changed, `Gl::flat` for every tile that holds something.

## What comes out

| Call | Pixels | Colours |
|---|---|---|
| `Soft::draw` | `soft.pixels: Vec<u8>`, `width` to a row, top row first | `city.looks[night as usize].palette`, 256 times RGB, 8 bits each. It changes only between day and night |
| `Soft::draw_to(out, stride, ..)` | the same into any `&mut [u8]` | the same |
| `Soft<u16>::draw_16(&paint, ..)`, `draw_16_to` | `u16` in the machine's byte order | `Paint::new(&look, Format)`: 5-6-5, 5-5-5 or 5-6-5 with its bytes swapped; one for day, one for night, 4 KB for each material |
| `gl::Scene::new`, `draw` | none; calls the functions of the `Gl` trait, see below | 16-bit textures. `city.movers` must hold every pair of kind and material once when the scene is made |

Every pixel is written exactly once and never read, so `draw_to` may point into video memory if that is linear. Banked or
planar screens take a copy. A screen of 16 bits can also take the 8-bit picture through `colours(&look, Format)`.

`soft.clock` may be set to any upward counter; `soft.spent` then says how many of its ticks went into transforming and into
filling. `soft.work` counts triangles, pixels and multiplies.

### Behind the `Gl` trait

| Call | What a back end does |
|---|---|
| `texture(id, level, size, pixels)` | one size of a skin, 5-6-5, square; level 0 is 128 (8 for skin 0, which is white), the last is 4. A card that wants 2 and 1 makes them itself |
| `vertices(all)` | takes the one list everything is drawn from: metres and texture as floating point bits, colour as four bytes, 24 bytes each |
| `begin(projection, view, fog)` | wipes the picture with the fog's colour, and the depth. Matrices column by column. The fog grows evenly from `start` to `end`, metres ahead of the eye |
| `depth(on)` | sky and ground come first, without depth, the ground bottom to top; the rest with it |
| `skin(id)`, `model(matrix)` | for what follows. `model(None)` ends a placing |
| `quads(first, count)` | four corners each, counter-clockwise seen from outside, whose colour is the same at all four. Colour times skin, then fog. Any length: a library that takes less must cut it |
| `list(quads)` | the same for quads from all over the list: quad `n` is the corners from `4 * n` on. The city comes this way, one list for each skin, with only the sides that face the eye and without houses hidden behind others |
| `tile(id, pixels)`, `flat(id, x, y)` | see above; ids of tiles and of skins are apart |
| `end()` | shows the picture |

A card that turns no corners itself (Glide 2.x) needs matrix, near plane and division in its back end. `minigl/src/plain.rs`
does all of that in the plainest way and can be read as the reference. `oc-minigl plain` prints checksums of the calls that every
machine must give, and compares the picture with the software renderer's.

## Building it

| Machine | How | Pixels |
|---|---|---|
| DOS, `rust-dos` | A path dependency in its `bevy` workspace; `cargo xtask build` for `i586-dos`, `i486sx-dos` or `i386-dos`. The 486SX and 386 lack an FPU, which the core does not miss | `soft.pixels` to mode 13h (320x200) or, through its VESA code, larger; `draw_to` for a linear frame buffer |
| Amiga, `rust-amiga` | A path dependency; target `m68k-amigaos`, whose linker makes C of LLVM's code and gives it to GCC. `--cpu=68040` or higher. `muls.l` with a 64-bit result is missing on a real 68060 and slow there; Emu68 has it | 8 bits: `WriteChunkyPixels` or `WritePixelArray` with a CLUT; 16 bits: a locked RTG bitmap and `draw_16_to`, with `Rgb565Swapped` where the card says "PC" |
| PC | `cargo run --profile pictures -p oc-amiga-render --example shots -- data/city.oca <folder>` | PNG |

Coming from `4d8d2f93`: the `Gl` trait has one more call, `list`; `Soft` is as it was.

Coming from `6926f61b`: the files are `OCA2` now and must be taken together with the code; `Mover` has a new field `size`;
`Scene::draw` takes an overlay (or `None`); in the `Gl` trait `tile` and `flat` replace the one picture on top, `begin` gets a
`Fog` and `vertices` owns its list, which was freed too early before. From `ea4b34a` also: `Mover::y`, a type
parameter of `Soft` with `u8` as its default, `View::detail`.

## Files

`data/downtown.oca` (1,151 KB) is nine tiles around the start; `data/city.oca` (2,484 KB) is the whole city. Both come from
`oc-amiga-convert <export folder> <file> [downtown]`. The format is described at the top of `src/city.rs`.
