# What the game costs

What every system of every crate takes on the processor, in milliseconds of one frame, in five usual moments of 20 seconds each:
a busy street at noon on foot, driving fast, the same road with three stars, the beach at noon, and the club street at night.

    OPENCITY_SMOKE_ONLY=costs node scripts/smoke.mjs --out test-results/costs

plays `scripts/play/costs.txt` and writes `costs/street.json` and four more. `systems` in them has a row for each system: crate, number,
average, worst, and the second of the game in which the worst was. The numbers count the systems of a crate in the order in which they are
added; a release build does not know their names, so the names below were found by counting in the code.

All figures here are from one machine of the farm (Radeon RX 7900 XTX, release build, 30 frames a second), one run each.

## In short

- The systems that were repaired take **0.52 ms before and 0.44 ms after** (0.42 ms in a run in between): about a sixth less.
- **The whole frame is not measurably cheaper.** All systems together took 3.58 ms before, 3.48 ms in the run in between and 3.62 ms after.
  What was saved, 0.08 ms, is less than the difference between two runs: in the last run
  the systems nobody touched took 30 % more at night than in the first.
- There is no single dear system left. Of 904 systems about 400 take less than a thousandth of a millisecond, and the dearest takes 4 % of the whole.

## Before you add meshes

A mesh costs the processor a little in every frame and in every quality, also when nobody sees it.

1. **Leave a material as it was made.** Whoever writes to it through `Assets::get_mut`, even the value it has already, makes Bevy look
   through, check and bind again every mesh that wears it, in that frame. A number that differs from frame to frame (the hour, the weather,
   the wind) goes into the resource `Live` of the crate and from there into a buffer that the material holds: see `src/look.rs`, the sky's
   `plugin.rs` and the water's `draw.rs`. The drawing thread got 0.04 to 0.05 ms cheaper by this, in Low too.
2. **A marker on some of the meshes of a material lies beside Bevy's tables:** `#[component(storage = "SparseSet")]`, as `Sheer` in
   `src/stage.rs`. The same holds for any component that only some of them have. Else these get a table of their own, and the systems that
   look for changed meshes in every frame start tasks for each table by itself: with two of about the same size they took 1.3 to 1.8 times
   as long, 0.08 ms together, in Low too.
3. **Wear a material that is there.** Each new one brings its own checks (see "The dearest of Bevy") and its own program, which has to be
   named in `WANTED` in `src/warm.rs`.
4. **What stands still and is seen together is one mesh,** a square of the city each, as the lamps in `src/join/lamplight.rs`.
5. **Measure both threads and each system,** the version before and yours in one job, one after the other. `frames` in a play script writes
   `PIECES`, the average of each thread. A machine's pace changes by more than what you look for, so compare the same system in both
   versions, and not only the sum.

## All systems together

| | street | driving | three stars | beach | night | mean |
|---|--:|--:|--:|--:|--:|--:|
| Everything, before | 3.64 | 3.49 | 3.59 | 3.56 | 3.65 | 3.58 |
| Everything, between | 3.58 | 3.32 | 3.47 | 3.49 | 3.56 | 3.48 |
| Everything, after | 3.75 | 3.16 | 3.78 | 3.34 | 4.06 | 3.62 |
| Repaired systems, before | 0.65 | 0.47 | 0.52 | 0.45 | 0.52 | 0.52 |
| Repaired systems, between | 0.51 | 0.36 | 0.40 | 0.38 | 0.44 | 0.42 |
| Repaired systems, after | 0.53 | 0.34 | 0.44 | 0.38 | 0.49 | 0.44 |
| Other systems of the game, before | 1.81 | 1.64 | 1.82 | 1.86 | 1.80 | 1.79 |
| Other systems of the game, between | 1.77 | 1.83 | 1.86 | 1.77 | 2.01 | 1.85 |
| Other systems of the game, after | 1.91 | 1.71 | 2.12 | 1.72 | 2.34 | 1.96 |
| Bevy, with its checks for our materials, before | 1.17 | 1.38 | 1.25 | 1.26 | 1.32 | 1.28 |
| Bevy, with its checks for our materials, between | 1.31 | 1.13 | 1.21 | 1.34 | 1.11 | 1.22 |
| Bevy, with its checks for our materials, after | 1.31 | 1.10 | 1.23 | 1.23 | 1.23 | 1.22 |

Before is commit `7d95be5e`, between is `f22c02e6`, after is `0f326e38`.

## The twenty dearest of the game

Average of the five moments, and the worst frame of all of them. The place is that among all systems, Bevy's included. The worst
frame depends on luck; the section on spikes says which came back.

| place | system | average before | after | worst before | after | why |
|--:|---|--:|--:|--:|--:|---|
| 1 | `game::move_all` | 0.149 | 0.134 | 0.47 | 0.43 | **Repaired.** Every car, bicycle and walker is moved twice a frame, and each step asks the solids and everybody near. Boxes that belong to no chunk were compared with every question. |
| 2 | `figures::show` | 0.143 | 0.146 | 0.46 | 0.49 | Two meshes with everybody in sight are built anew and sent to the card in every frame. |
| 3 | `traffic::think` | 0.124 | 0.116 | 0.37 | 0.34 | **Repaired in part.** Every car looks at all cars and all bodies, and measured each against every stretch of its way ahead. |
| 8 | `people::think` | 0.080 | 0.076 | 1.11 | 0.46 | **Repaired in part.** The list of everybody near is made anew; every crossing of the city looked up its lights by name. |
| 11 | `sound::cars` | 0.069 | 0.051 | 0.19 | 0.11 | **Repaired.** What a car sounds like was read out of the name of its model, for every car in every frame. |
| 13 | `hud::show` | 0.060 | 0.060 | 0.27 | 0.28 | The texts are put together in every frame, and the small map is drawn again whenever the player moves or turns. |
| 19 | `missions::think` | 0.044 | 0.028 | 0.13 | 0.26 | **Repaired.** Where the two depots stand was looked for along every kerb and every lane of the city, in every frame. |
| 21 | `animals::think` | 0.042 | 0.042 | 1.05 | 0.17 | Flocks, pets and those who walk them look at everybody and every car near them. |
| 24 | `figures::dress` | 0.030 | 0.030 | 0.94 | 1.04 | Asks everybody whether their clothes changed. A new person gets a whole figure in the frame in which they come, which is probably what the spikes are. |
| 27 | `loot::show_hands` | 0.029 | 0.029 | 0.09 | 0.09 | Compares what everybody holds with what is shown. It cannot ask who changed, because `orders::steer` touches every fighter in every frame. |
| 29 | `water::move_boats` | 0.027 | 0.029 | 0.11 | 0.09 | Boats that are awake step four times a frame, and each pair is compared. |
| 30 | `water::foam` | 0.024 | 0.024 | 0.26 | 0.06 | The mesh of all wakes and rings is built anew in every frame. |
| 32 | `birds::think` | 0.023 | 0.023 | 0.07 | 0.07 | Lists everybody, every car and every aircraft near, and the birds look at them. |
| 33 | `stage::show_cars` | 0.023 | 0.026 | 0.26 | 0.07 | Four wheels, a body and a shadow for every car within sight. |
| 34 | `sky::draw` | 0.023 | 0.025 | 0.06 | 1.09 | The mesh of all lamps, halos, rain and smoke is built anew in every frame. |
| 35 | `animals::show` | 0.022 | 0.023 | 0.11 | 0.09 | One mesh of all animals near is built anew in every frame. |
| 36 | `stage::show_world` | 0.022 | 0.022 | 0.17 | 0.05 | Measures how far every piece of the city is. |
| 37 | `hunting::think` | 0.021 | 0.013 | 0.07 | 0.06 | **Repaired.** For every car near it looked through the name of the model for what fits into its boot, also with nothing to load. |
| 39 | `hunting::tell_animals` | 0.020 | 0.011 | 0.14 | 0.05 | **Repaired.** The same look round. |
| 40 | `traffic::see` | 0.019 | 0.021 | 0.13 | 2.04 | Lists all bodies within 220 m, and looks for each among all cars of the traffic. |

`hunting::show` was repaired along with the other two of that crate: 0.014 before, 0.007 after.

## The dearest of Bevy

| place | system | average before | after | worst before | after |
|--:|---|--:|--:|--:|--:|
| 4 | number 57, name not found out | 0.111 | 0.100 | 0.34 | 0.39 |
| 5 | number 28, name not found out | 0.106 | 0.104 | 0.60 | 1.00 |
| 6 | check of the `Retro` material (stage 28) | 0.101 | 0.088 | 0.46 | 0.36 |
| 7 | number 38, name not found out | 0.091 | 0.084 | 0.51 | 0.46 |
| 9 | check of the `WaterMaterial` (water 39) | 0.071 | 0.064 | 0.36 | 0.33 |
| 10 | check of the `SkyMaterial` (sky 18) | 0.069 | 0.061 | 1.15 | 0.34 |
| 12 | number 53, name not found out | 0.064 | 0.056 | 0.36 | 0.34 |
| 14 | number 51, name not found out | 0.054 | 0.049 | 3.47 | 0.16 |
| 15 | number 56, name not found out | 0.048 | 0.044 | 0.28 | 0.34 |
| 16 | number 59, name not found out | 0.048 | 0.041 | 0.31 | 0.34 |
| 17 | number 83, name not found out | 0.046 | 0.040 | 0.41 | 0.37 |
| 18 | number 77, name not found out | 0.045 | 0.042 | 3.45 | 0.41 |
| 20 | mark for `Retro` (stage 27) | 0.043 | 0.039 | 0.31 | 0.56 |
| 22 | number 40, name not found out | 0.030 | 0.027 | 0.25 | 0.09 |

The checks are `check_entities_needing_specialization` and `mark_meshes_as_changed_if_their_materials_changed`, which every material brings
along. As soon as one mesh changes in a frame, and those of the figures always do, they look up every mesh of their material. They work on
several threads, and while such a system waits its thread may do the work of others, which is then counted here. That is why the check
for the sky seems dear though it has hardly anything to look at. Taking such checks away would gain less than the table says.

## What was repaired

| what | before | after |
|---|--:|--:|
| The depots of a city are looked for once (`missions` 2) | 0.044 | 0.028 |
| A car's sort of sound is kept, until its model changes (`sound` 3) | 0.069 | 0.051 |
| What fits into a car is asked only with something to load (`hunting` 5) | 0.021 | 0.013 |
| The same (`hunting` 3) | 0.020 | 0.011 |
| Loose boxes are looked through only where there are some (`core` 18) | 0.149 | 0.134 |
| Bodies far from a lane are passed over before it is measured (`traffic` 3) | 0.124 | 0.116 |
| Lamps of crossings are looked up when the lights change (`people` 2) | 0.080 | 0.076 |

The first four are far beyond the difference between two runs. `move_all` was cheaper in both later runs. For traffic and people the gain is
so small that it may be chance.

Tried and taken back: finding the facts of a vehicle by a hash instead of comparing the names one after another. It was no faster.

## Spikes

The game is the same in every run, so a spike of its own comes back at about the same second. These did, in all three runs:

| system | when | worst, run by run |
|---|---|---|
| `figures::dress` | driving, 116.6 s | 0.94, 0.88, 1.04 |
| `figures::dress` | three stars, 143.4 s | 0.81, 0.82, 0.81 |
| `hideouts::squads` | night, 69.6 s | 1.05, 0.99, 0.83 |
| `police::act` | three stars, 138.4 to 139.5 s | 1.40, 0.88, 0.91 |

`people::think` had one at 107.5 s in the first two runs (1.11 and 1.03) and none above 0.8 in the last. All others above 0.8 ms, the 3.5 ms
of two of Bevy's systems among them, came in one run only: that is the machine, not the game. None was spread over several frames, because
the longest is a twelfth of a frame at 60 pictures a second.

## Long frames

Now and then one frame took 50 to 550 ms where its neighbours took 5, and the next run had none at that second. The logs of 110 played
scripts were gone through for them:

- Of the 60 frames over 50 ms, 41 belong to one run in which every part of every frame was slow: a busy machine.
- In quick logs, lone frames over 30 ms in which only the script's own part or the time after the last part was slow came 14 times.
  All 14 fell on a line that the script told, though only 6 frames in 10,000 have one. In 13 of them the slow part was the very one
  that told the line.

| script | ms | line in it |
|---|--:|---|
| `water-speed` | 435 | a crash |
| `army-speed` | 366, 236, 50 | news of the army |
| `crowd-cost` | 255, 38 | a missed call; who stands about |
| `lamp-cost` | 200, 62, 35 | who stands about; a hint; a wound |
| `look-twelve`, `fill-cost-2`, `heli-cost` | 174, 170, 154 | who stands about |
| `flight-speed` | 174 | a hint |
| `wilds-night` | 88 | a missed call |

So the game waited for its log. `smoke.mjs` had it write straight into a file, and a write into a file waits when the disk is busy; the same
missed call was told some 70 times and was slow twice. Now the game writes into a pipe, and `smoke.mjs` into the file. That the disk was
what it waited for is concluded from this, not measured: if the lone frames stay away from now on, it was so.

Whatever is left tells its own story. Every run that draws, the player's too, writes one line for each frame over 50 ms, 30 at most
(`src/long.rs`). It looks like this, with numbers made up:

    LONG FRAME 153 ms at 51.8: first 140.1, think 3.2; the processor worked 4 ms; 1 line told; 2 meshes new, 0 changed

It names the dearest parts of the frame, the processor's time in it, and what was told, saved, loaded or made; in a script with `costs` the
dearest systems by their numbers too. Little work in a long frame means that the game waited. An ordinary frame pays for a dozen looks at
the clock. `grep "LONG FRAME"` finds them.

## Memory

`scripts/play/memory-long.txt` plays five times the same round of four minutes and writes the memory and the numbers of entities,
meshes, images and sounds once a minute and after each round. The lines `round-2` to `round-5` should be alike.

It was played twice. The first time (69599ad5) the game's own memory rose by 1.1 MB a minute from round 2 to 5. The second time (0d00aae2) the
line `MEMORY` also told what is held, what is only kept, and the archetypes (`src/play/stock.rs`). MB of a million bytes, at the end of
each round:

| round | own memory | heap in use | free in the heap | archetypes | of them empty | they take at least |
|--:|--:|--:|--:|--:|--:|--:|
| 1 | 707.2 | 295.9 | 507.4 | 1264 | 420 | 34.2 |
| 2 | 715.8 | 298.1 | 513.4 | 1287 | 445 | 35.4 |
| 3 | 722.8 | 300.8 | 517.5 | 1305 | 462 | 36.3 |
| 4 | 705.7 | 301.2 | 495.3 | 1318 | 474 | 36.9 |
| 5 | 710.9 | 303.7 | 499.0 | 1332 | 490 | 37.6 |

- The own memory goes up and down with what the C library keeps, not with what the game holds: it fell by 17 MB between rounds 3 and 4.
- The heap in use rose by 7.8 MB in 16.5 minutes. That would be 28 MB in an hour if it went on, but within a round it moves by up
  to 12 MB, so five rounds do not prove that it does.
- 3.4 MB of it are archetypes, the tables that Bevy makes for each combination of components that anything ever had and never forgets: 68 new
  ones of some 50 kB each, fewer in the later rounds than in the earlier. What the other 4.4 MB are is not known.
- The free half gigabyte is there five seconds after the start already, so it is left from loading, and it does not grow. Not all of it is
  real memory: used and free together are more than the own memory, so at most 400 to 420 MB of it are.

Nothing here needs a repair now. If a much longer game should show more, `doubled by` in the line names the components that make the most
archetypes; those could stay on their people and cars with an empty value.

## A slow processor

A laptop with an Intel HD Graphics 620 and four threads (Low, a busy street) took 20 to 23 ms a frame by the old way of measuring. 6 ms
of that were the measuring: every frame waited for its own picture. In a window a frame only waits for the one before, and so it does
after the step `ahead` of a play script. Always use it when the time of a frame is to be compared with a screen's.

Most of the rest was not the game's systems either. 1,024 of them ran in 7.8 ms, but waking the threads that ran them cost as much
again. So one thread runs all systems of the game's side now, one after the other, and another all of the drawing side (`src/threads.rs`).
What a system spreads over the threads itself, loading and work in the background are as before. `--one-by-one off` is Bevy's own way, to
compare. Both in turn, twice (66b9e6b8), `scripts/play/slow-cpu.txt` at 1920 x 1080:

| laptop, Low | many threads | one for each side |
|---|--:|--:|
| free, average | 13.4, 13.6 ms | 11.0, 10.9 ms |
| free, all threads' work for a frame | 31.8, 32.4 ms | 18.4, 18.3 ms |
| sixty a second, frames too late | 17 %, 21 % | 8 %, 5 % |
| sixty a second, 99 of 100 within | 31.6, 32.0 ms | 24.4, 21.8 ms |

Sixty a second is the harder test there: the processor waits a little in every frame, takes that for leisure and goes down from 2 GHz to
0.8 or 0.9. Then the same work takes twice as long. `CLOCK` tells of it, and of the work of all threads together, which is what counts.

A large computer (32 threads) gains as well, everywhere. Average and 99 of 100 in ms (a47ae656), High, `scripts/play/heavy-cpu.txt`:

| place | many threads | one for each side |
|---|--:|--:|
| market on Saturday | 3.7 / 5.3, 3.5 / 5.0 | 2.8 / 4.5, 2.4 / 3.3 |
| busy street | 3.6 / 5.1, 3.7 / 5.4 | 2.8 / 4.8, 2.5 / 3.3 |
| fast through downtown | 4.1 / 6.4, 4.6 / 6.9 | 2.5 / 5.1, 2.3 / 3.1 |
| five stars, the army | 3.9 / 5.3, 3.7 / 5.5 | 2.4 / 3.1, 2.8 / 4.5 |

The laptop at five stars with the army, on High (e800d553, `scripts/play/both-ways.txt`): 18.8 / 33.7 and 19.3 / 34.5 with many threads,
17.3 / 23.1 and 16.5 / 21.3 with one for each side. In a quiet place 17.3 / 33.6 and 16.9 / 29.3, now 17.1 / 20.8 and 14.4 / 20.9.

`heavy-cpu.txt` runs faster than a player's clock, and work on other threads has less time there: near a hideout one frame of 22 to 38 ms
is the wait for what they find out about its ground. At a player's pace (`scripts/play/hideout-drive.txt`, laptop, both ways) the game
waits 0.14 ms at most.

A new system therefore costs what it does, wherever it stands: a long one is not hidden behind others any more. What takes more than a
millisecond should be spread over frames, or go to `task::begin` or over the threads by `par_iter`.

## Windows

A Windows PC (RTX 3080 Ti, Vulkan) took 7 to 8 ms for the drawing side's part before the picture where Linux takes 2. Two of Bevy's
systems made up most of it, and both write much in small pieces into memory that lies on the card itself:

- `prepare_clusters_for_gpu_clustering` fills a new list of 65,536 numbers for every picture, to sort Bevy's lights. The game has none of
  Bevy's lights. `src/lights.rs` leaves one empty list.
- `allocate_and_free_meshes` writes the shapes that move, people, animals and foam, column by column: 5.3 ms a frame. A megabyte so written took
  3.9 ms, in one go 0.87. `src/moving.rs` lets such a shape keep its place on the card and sends it in one go.

`scripts/play/windows-stops.txt`, a quiet place and the army at five stars, two runs each (67629de5). Average / median / 99 of 100 / worst in ms:

| | quiet | army |
|---|--:|--:|
| Bevy's way | 9.36 / 8.99 / 26.52 / 61, 9.34 / 8.97 / 12.53 / 83 | 9.10 / 7.77 / 59.27 / 187, 8.38 / 7.72 / 25.34 / 188 |
| both repairs | 5.28 / 5.06 / 9.53 / 47, 6.04 / 5.28 / 21.54 / 61 | 5.95 / 5.36 / 15.30 / 183, 5.57 / 5.17 / 16.08 / 60 |

A laptop with Linux gains less: the work of all threads for a frame went from 21.1 to 18.9 ms in the quiet place and from 19.9 to 17.8 with the
army, one run each. Its frames did not get measurably shorter, because there the graphics card is what they wait for.
`--light-lists bevy` and `--moving-shapes bevy` take the repairs back, to compare.

In the browser (Chrome, RTX 3080 Ti, 82835fad) the pictures are the same with both repairs and without, and there are 2 instead of 8 to 10 calls
of `bufferData` a frame, but nothing is gained. Work for a frame in ms, with / without: street 16.8 / 17.4, 16.2 / 16.8, 16.1 / 16.8; driving
15.5 / 15.5, 15.3 / 15.4; the water's edge 9.0 / 8.7, 8.3 / 8.8. Put the step `hurry` before each place that is measured there: without it
`web-costs.txt` runs at 30 frames a second, and the time from one frame to the next says nothing about the cost. Other browsers and cards were not tried.

**The short stops.** With those two repairs a frame still took 50 to 80 ms now and then, or 180, often a few in a row: the time was in
whatever sent more than some kilobytes at once, the moving shapes or the picture of the HUD. In those frames 5 MB a second got through, and
the processor was at work all the while.

The first suspicion was the memory. A program writes for the card through a window of 256 MB, and `--card-memory 512-512` asks for blocks too
large for it, so that the driver has to take ordinary memory (an experiment only: it breaks Vulkan's rules). Three plays each, in turn
(67629de5), average / 99 of 100 / worst in ms, while the PC had other work too:

| | quiet | army | stops with a name |
|---|--:|--:|---|
| the window | 5.58 / 10.73 / 48, 5.23 / 10.76 / 54, 6.91 / 21.60 / 45 | 6.98 / 13.56 / 186, 7.41 / 17.67 / 189, 5.82 / 12.69 / 184 | 5 of shapes, 47 to 72; 7 of the HUD, 178 to 181 |
| ordinary memory | 5.35 / 9.10 / 15, 6.25 / 9.28 / 25, 5.06 / 7.09 / 28 | 5.71 / 10.15 / 30, 5.83 / 11.61 / 87, 5.49 / 9.04 / 86 | 6 of the HUD, 81 to 82 |

So the window makes it worse and is not all of it. The cause is one instruction. Single copies of 8 kB to 1.5 MB, and no others, the C runtime
leaves to the processor's `rep movsb`, which on AMD's Zen 3 and 4 is known to be slow from some places to others. Two repairs, each with a way back:

- `src/copies.rs` has the runtime copy without that instruction, on AMD's family 25 (Zen 3 and 4) only. `--copies runtime` leaves it as it was,
  `--copies loop` does it on any processor.
- Of the HUD's picture only the parts that changed are sent, not all 0.9 MB (`crates/oc-hud/src/plugin/parts.rs`). `--hud-picture whole`.

`windows-stops.txt` on that PC (Ryzen 7 5700G, driver 581.80, 1920 x 1080, d41d0952), three rounds of these three in turn. "Before" is with neither
repair, "copies" with the first, "new" with both. Pictures of more than 16.7 ms / average / worst in ms:

| | quiet | army |
|---|--:|--:|
| before | 16 / 5.93 / 50, 9 / 5.97 / 44, 8 / 6.80 / 48 | 18 / 7.28 / 205, 15 / 6.32 / 205, 4 / 6.95 / 44 |
| copies | (86 / 12.35 / 115), 0 / 5.68 / 9, 0 / 6.53 / 13 | 0 / 6.80 / 13, (155 / 19.12 / 111), 0 / 7.58 / 15 |
| new | 0 / 5.98 / 12, 0 / 5.97 / 13, 0 / 6.34 / 11 | 0 / 6.58 / 13, 0 / 6.86 / 13, 0 / 5.83 / 9 |

The two in brackets do not count: another project was being compiled just then, with the processor at 100 %. Some of that went on beside later plays
too, up to 7 compilers beside "copies", 6 beside "new" and beside the third "before", with the processor at 82 % at most. The first two of "before"
had the PC to themselves, and they have the most stops. So the instruction was the cause, and the first repair alone ends the stops. What the
second adds shows in the bytes: with the army 0.45 MB a picture lie ready for the card, not 0.93, in the quiet place 0.6 either way (the laptop with
Linux, aec4102b, one run each).

Joined with train 39 (7fc54b9b), two rounds of "before" and "new": 12, 13, 19 and 18 pictures of more than 16.7 ms before, the worst 184 ms, and now
0, 5, 0 and 0, the worst 19.4 ms. The five are from one stretch with 3 compilers beside it.

`BLOCKS tried: copies` in the log of that play has the same 64 kB copied from 256 places in a page, towards the card and in ordinary memory, and
1 MB in ordinary memory. In ms, for the three rounds:

| | before | copies and new |
|---|--:|--:|
| 64 kB for the card, median | 0.054 | 0.054 |
| the worst | 12.6, 15.5, 12.7 | 0.06 to 0.25 |
| slow ones | 4 of 768, the target 16 or 48 bytes further in its page | 0 of 1536 |
| the same in pieces of 4 kB, slow ones | 0 of 768 | 0 of 1536 |
| 64 kB in ordinary memory, median | 0.001 | 0.001 |
| 1 MB in ordinary memory, median | 0.066, 0.284, 0.102 | 0.021, 0.021, 0.042, 0.111, 0.021, 0.043 |

So ordinary copies lost nothing there. On all other processors nothing changes, so nothing can get slower; whether they would gain or lose is
**not measured**, `--copies loop` would tell. Zen 4 has the change on the word of the report, it was not measured either. Zen 5 does not have it: the
report does not name it.

Long pictures that are left are those while the game loads and those in which a play takes a picture or tries the copies. One of the seven good
plays has three more of 50 to 62 ms, between the measured parts, in the two seconds in which the other project had the processor at 100 %.

In the browser (headless Chrome, RTX 3080 Ti, 74cd46d6) the HUD in parts looks the same as the whole one in 85 pairs of pictures, and is not dearer.
Driving in a circle, where the small map turns all the time, a frame's work took 16.8 and 16.5 ms with parts, 18.0 and 17.7 with the whole. That
is two pairs on a PC in use, so no proof of a gain. For driving straight on and for standing in the street too few runs were undisturbed.

`src/copies.rs` changes a variable that the runtime keeps for itself, `__favor`. Its head says which versions were read (Visual C++ 14.39.33519 and
14.29.30133) and why it is safe: it is written once, before `main`, and only asked by `memcpy` and `memset`. The runtime is part of our program, so
only a new Visual C++ on the PC that builds can change it:

- Without that variable the game does not link ("unresolved external symbol __favor"). Then look whether `crt/src/x64/memcpy.asm` still has `rep movsb`.
  If not, take `src/copies.rs` out.
- If its bit no longer says what the processor says, the game leaves it alone and says so on its error output.
- If `memcpy` no longer asks it, nothing breaks, and the stops may be back. `BLOCKS tried` shows that.

The other way would be a copy routine of our own. The moving shapes could do that easily, by writing in pieces of 8 kB. The HUD's parts would need
buffers of our own beside wgpu's, and what Bevy itself sends would stay as it is: lists of what is drawn, new pictures and shapes. That is
the way to go if the variable should ever be gone.

## What is left

- `figures::show`, and the meshes of animals, birds, foam and lamps, are built anew in every frame because everything in them moves. To save
  there, the card would have to move them.
- `traffic::think` still compares every car with every other one. A grid of cars, as `move_all` has it, would help with many more cars than today.
- `traffic::see` looks for every body among all cars; a set of those entities would do.
- `figures::dress` could spread new people over several frames, if they may be missing for that long.
- Settings and photos are written while the frame waits for the disk. Saves were too: on a busy disk that was up to 658 ms at every
  autosave (`LONG FRAME … the game was saved`), so they have a thread of their own now, see `Store::write_aside`.
