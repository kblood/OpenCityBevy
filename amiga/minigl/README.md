# The city through a 3D library

`oc-minigl` draws eight views of the city through the `Gl` trait of [`render`](../render/INTERFACE.md) and checks them.

| Option | |
|---|---|
| `card` (an Amiga's default) | through `minigl.library` 29, dispatch ABI 5: PiStorm with a Pi 4 or CM4, and MiSTer's BigMig with 3Dx2 |
| `plain` (a PC's default) | works out the same calls dot by dot: what a card should show |
| `sums` | only the checksums; needs no 3D |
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

One start of the machine for each line, because the library may be left in disorder after a failure:

    oc-minigl report
    oc-minigl card wait=2 save
    oc-minigl card wait=2 save 640x480
    oc-minigl card wait=2 save depth=32
    oc-minigl card wait=2 save way=2

Stop at the first `card` line that draws, then `oc-minigl card times=20` gives the speed.

## What must come out

With `data/downtown.oca`. The last line of a run is the sum of all; it is enough to compare that one.

| | 320x240 | 640x480 | 320x240 `low` | 640x480 `low` |
|---|---|---|---|---|
| **All** | `0d43d85d` | `7362c544` | `1783eece` | `22aaf29d` |
| City by day, by night | `8ab39d80`, `e3ed683d` | the same | the same | the same |
| View 0 | `56858ff8` | `3cde86a7` | `d13aeda1` | `3597dfd1` |
| View 1 | `333fa8bc` | `6ff8dc2c` | `04c17280` | `91b4e490` |
| View 2 | `31bc3712` | `292d5213` | `db5478f4` | `a188708b` |
| View 3 | `9f5aff7a` | `73af57aa` | `27b9925f` | `ece5126f` |
| View 4 | `dc587de5` | `e02633d5` | `27c10a3e` | `86605eae` |
| View 5, night | `7678c2b7` | `e04da5c7` | `c963fc51` | `ce387541` |
| View 6, night | `62ea9f57` | `e4f74adc` | `4afe0758` | `04755ae8` |
| View 7, night | `32abff19` | `5ddf7ac9` | `dbc86520` | `bfe7ce30` |

`sums` with `data/city.oca` at 320x240 gives `86de61af`.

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

## Building

    cargo run --release -- plain ../data/downtown.oca                     # on a PC

For the Amiga with rust-amiga, its tools on the PATH:

    AMIGA_LD_FLAGS="--cpu=68040 --f32=stored" cargo +nightly amiga build --release

Copy the program and `downtown.oca` into one folder and start it from a Shell. No file of MiniGL is needed to build it; its
interface was read from the public headers in [WarpMiniGL's `sdk/v29_1`](https://github.com/arczi84/WarpMiniGL), and nothing was
copied.
