# Can our Bevy game be compiled for the Amiga?

*State of this file, 2026-12-22: the requirements below are settled first, because the toolchain is built from them
elsewhere. The rest of the study follows in the same file.*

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
