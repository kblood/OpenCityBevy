# OpenCityBevy

An experiment: the open city from [OpenCity](https://github.com/kblood/OpenCity) in Rust with the [Bevy](https://bevyengine.org) engine (0.20.1), in a pixelated low-resolution 3D style. Walk around the city, take a parked car and drive.

The main desktop game is [OpenCityUnity](https://github.com/kblood/OpenCityUnity). Traffic, police, missions, saves and sound are not part of this prototype.

## Keys

| Key | Action |
| --- | --- |
| WASD or arrows | walk, or drive |
| Mouse | look around |
| Shift | run |
| Space | jump; handbrake in a car |
| F or Enter | get in or out of a car |
| P | picture size: 320x180, 480x270, 640x360 |
| N | day, dusk, night |
| V / B | vertex wobble / dithering on and off |
| R | put the player or the car back on free ground |
| H | hide the text |
| F11 | borderless fullscreen |
| Esc | pause, free the mouse, quit |

A gamepad works too: sticks to move and look, triggers to drive.

## Build and run

You need [Rust](https://rustup.rs) (the version in `rust-toolchain.toml` is picked by itself), the MSVC build tools on Windows (on Linux a C compiler, `pkg-config` and `libudev-dev`), and Node 20 or newer and Git for the assets.

```
node tools/fetch-assets.mjs     # fetches the city and the cars, checks every file
cargo run --release
```

The city is made by OpenCity's own exporter at a pinned commit, which takes a few minutes the first time. If you already have an export, `node tools/fetch-assets.mjs --city-from <folder>` copies and checks it. `node tools/fetch-assets.mjs --check` only checks.

The low-poly cars in `assets/cars` are committed. `node tools/convert-cars.mjs` makes them again from the fetched models.

## Test

```
cargo fmt --check
cargo clippy --release --all-targets -- -D warnings
cargo test --release            # export reader, collisions, car, walking, HUD, shader
cargo build --release
node scripts/smoke.mjs          # plays a fixed route without a window
```

The smoke test opens no window. It sends real key messages, walks a street, takes a car, drives, brakes and gets out, and writes pictures and `smoke.json` (checks, errors, frame times) to `test-results/smoke`. It needs a graphics card.

`node scripts/window-check.mjs` tests the real game window: it opens, F11 goes to fullscreen and back, and it closes by itself. It refuses to run on the desktop you are looking at, so start it from a job that has its own hidden Windows desktop. It never catches the mouse, so try mouse look by hand.

## Package

```
cargo build --release
node tools/package.mjs --out <folder>
```

This makes a folder that runs by double-click, with no Rust and no Visual C++ package installed. On Linux it makes the Linux version, started with `./OpenCityBevy`. Test it with `node scripts/smoke.mjs --exe <folder>/OpenCityBevy.exe`. The exe holds folder names from the PC that built it, so build with `--remap-path-prefix` before you publish one.

## Code

| File | What it does |
| --- | --- |
| `crates/oc-city` | reads the city export, and collision against boxes on foot, in a car and for the camera |
| `crates/oc-contract` | what the systems tell each other: components, resources and messages |
| `crates/oc-*` | one system each: plain rules, and a Bevy plugin behind the feature `game` |
| `src/car.rs`, `src/player.rs` | the car and the walker, without any engine code |
| `src/citymesh.rs` | merges the city into chunk meshes and bakes the ground shadows and lamp light |
| `src/look.rs`, `assets/shaders/retro.wesl` | the look: small textures, light, fog, dithering |
| `src/game.rs`, `src/input.rs`, `src/hud.rs` | the game loop, keys and gamepad, the text |
| `src/smoke.rs` | the test route |
| `src/window_check.rs` | the check of the real window |

## Licence

The code is licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. The sources of the city and the cars are in [PROVENANCE.md](PROVENANCE.md).
