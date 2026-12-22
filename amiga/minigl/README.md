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
| **All** | `7366973e` | `c3474ba7` | `39f100b5` | `aacbb78d` |
| City by day, by night | `f2836180`, `b55823fd` | the same | the same | the same |
| View 0 | `a4690f57` | `c59dfd8d` | `5e28eaf6` | `c8e93b66` |
| View 1 | `52e624ae` | `05db7ede` | `c9c40076` | `4cf487e6` |
| View 2 | `e8da95b5` | `5509ad49` | `a3479648` | `ed746cbc` |
| View 3 | `5b8f5bfc` | `5625dd6c` | `a27bf5ed` | `b705481d` |
| View 4 | `a6b7cd3d` | `db7c3b6d` | `39aa58d7` | `e1671ae7` |
| View 5, night | `7d57a970` | `fc7f6934` | `6cec2ac7` | `16161647` |
| View 6, night | `24bf4384` | `2f0945d8` | `b899a573` | `52eb7883` |
| View 7, night | `556b6a59` | `81fbd109` | `99a49092` | `c3fc1682` |

`sums` with `data/city.oca` at 320x240 gives `4d0d485b`.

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
