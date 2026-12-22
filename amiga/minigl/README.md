# The city through a 3D library

`oc-minigl` draws eight views of the city through the `Gl` trait of [`render`](../render/INTERFACE.md) and checks them.

| Option | |
|---|---|
| `card` (an Amiga's default) | through `minigl.library` 29, dispatch ABI 5: PiStorm with a Pi 4 or CM4, and MiSTer's BigMig with 3Dx2 |
| `plain` (a PC's default) | works out the same calls dot by dot: what a card should show |
| `sums` | only the checksums; needs no 3D |
| `costs` | how long each kind of call to the library takes: large and small batches, near and far, texture changes, matrices |
| `report` | only says which modes the graphics card has, and which driver, chip and picture formats Warp3D names. Opens nothing |
| `320x240`, `low`, `window`, `save`, `hold=2`, `times=20`, `FILE.oca` | size, setting, a window instead of a screen, pictures as PPM files, seconds between them, how often to draw each when measuring, the city's file |
| `way=1` (without the option) | our program finds a mode, opens the screen and a window on it, and the library draws in that window |
| `way=2` | the library lists its modes, and opens a screen in the one that fits best |
| `way=3` | the library chooses for itself. On BigMig it finds nothing: it seems to ask `BestCModeIDTagList`, which answers "none" there |
| `depth=32` | bits a pixel, 16 otherwise |
| `wait=2` | seconds to wait before each step that might stop the machine |

`card` says each step before it is taken, in the Shell and in `steps.txt` beside the program. That file is closed after every line, so with `wait=2`
it should still tell the last step if the machine stops. New runs are added at its end.

`window` needs a Workbench on the graphics card with 15 bits a pixel or more; on any other the program says so and stops before it asks the library.

The checksums are of whole numbers and must be the same everywhere. `apart` is the mean difference to the software renderer's
picture, 0 to 255, over squares of 20 x 20 dots; `squares apart` counts those more than 24 away. A card need not reach `plain`'s
values exactly, but should come close.

## What to try first

`oc-minigl` alone draws on BigMig at 320x240 and 640x480: eight right pictures, 31.6 and 32.6 ms each, 15.9 with
`low 640x480` (48.7 and 49.7 with the first way of handing over). What its calls cost there stands in [STUDY.md](../STUDY.md). For the speed:

    oc-minigl card times=20
    oc-minigl card times=20 640x480
    oc-minigl costs

On another machine begin with these, one start of the machine for each, because the library may be left in disorder after a failure:

    oc-minigl report
    oc-minigl card wait=2 save
    oc-minigl card wait=2 save way=2

## What must come out

With `data/downtown.oca`. The last line of a run is the sum of all; it is enough to compare that one.

| | 320x240 | 640x480 | 320x240 `low` | 640x480 `low` |
|---|---|---|---|---|
| **All** | `d9c0729b` | `2307ab28` | `beb5560d` | `112e1236` |
| City by day, by night | `f2836180`, `b55823fd` | the same | the same | the same |
| View 0 | `4f2af4e9` | `601f88b3` | `b2925260` | `7ed26930` |
| View 1 | `4453089d` | `557fb40d` | `5c4dcc8d` | `51e2653d` |
| View 2 | `de951e15` | `f8d19d3d` | `84ecf9d3` | `6f1605af` |
| View 3 | `9c48050a` | `0da4f33a` | `6e0dc04a` | `7acf7d7a` |
| View 4 | `947d931b` | `8ea18a2b` | `99a799e6` | `4a980496` |
| View 5, night | `3e9d800f` | `89c95bf2` | `b913008c` | `83c068a9` |
| View 6, night | `0f80b060` | `5a527704` | `a76cd065` | `932df855` |
| View 7, night | `f85bbe1f` | `d6370baf` | `6c692f25` | `82c37d15` |

`sums` with `data/city.oca` at 320x240 gives `ae348fcc`.

How far `plain` lies from the software picture, view by view; a card should come out about there:

| | `apart` | `squares apart` |
|---|---|---|
| 320x240 | 6.2, 3.8, 11.5, 7.4, 4.8, 4.6, 3.6, 2.7 | 8, 0, 33, 0, 0, 1, 1, 0 of 192 |
| 640x480 | 6.2, 4.3, 12.2, 8.0, 5.2, 9.5, 5.4, 2.6 | 39, 1, 154, 0, 2, 89, 32, 0 of 768 |

| What one sees | What it would mean |
|---|---|
| `the library gives no context` | the lines above it say which mode, which driver and which formats were there |
| Checksums right, everything black or white | textures or colours of the corners do not arrive |
| Houses inside out, only far walls | the side that is left out is the wrong one |
| All in one pale colour | the haze is reckoned by the depth buffer's value and not by metres |
| No blue sky | the bands of the sky, two metres before the eye, are cut away or lie in the haze |
| `VIEW 0` missing or upside down | the tiles: 4-4-4-4 turned into 32 bits, laid with a flat matrix |

## Memory

The program is about 460 KB and gives itself 1 MB of stack. With `downtown.oca` it holds about 3 MB of corners and 2 MB of city, and hands
over 37 textures of 128x128 with their smaller sizes: 3.1 MB as the 32-bit pixels it passes, 1.6 MB if the card keeps 16. The whole
city has 12.5 MB of corners and 67 textures. What the library takes besides is printed as `memory taken`.

## In the game

The same back end, screen, keys and mouse are a library for [`oc-amiga-play`](../bevy/play/src/card.rs).

## Building

    cargo run --release -- plain ../data/downtown.oca                     # on a PC

For the Amiga with rust-amiga, its tools on the PATH:

    AMIGA_LD_FLAGS="--cpu=68040 --f32=stored" cargo +nightly amiga build --release

Copy the program and `downtown.oca` into one folder and start it from a Shell. No file of MiniGL is needed to build it; its
interface was read from the public headers in [WarpMiniGL's `sdk/v29_1`](https://github.com/arczi84/WarpMiniGL), and nothing was
copied.
