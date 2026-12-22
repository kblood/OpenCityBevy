# OpenCityBevy

An experiment: the open city from [OpenCity](https://github.com/kblood/OpenCity) in Rust with the [Bevy](https://bevyengine.org) engine (0.20.1), in a pixelated low-resolution 3D style. Walk around the city, take a parked car and drive.

The main desktop game is [OpenCityUnity](https://github.com/kblood/OpenCityUnity). The game's systems (traffic, people, police, weapons, missions, shops, sound) are being moved over, one crate each.

## Keys

| Key | Action |
| --- | --- |
| WASD or arrows | walk, or drive |
| Mouse | look around |
| Shift | run |
| Space | jump; handbrake in a car |
| F or Enter | get in or out of a car, or pull its driver out; hold it to run after a slow car; at speed it dives out |
| P | picture size: 320x180, 480x270, 640x360 |
| N | day, dusk, night |
| V / B | vertex wobble / dithering on and off |
| U | put the player or the car back on the street |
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

### Without a graphics card

```
OpenCityBevy --headless --seconds 300 --seed 7 --bot
```

plays the whole game with no window, picture or sound, as fast as it goes, and prints a JSON summary: people and cars, messages between the systems, crimes, core's time per frame, and `problems` (somebody inside a wall, a seat that holds nobody) and `errors`. The exit code is 0 only when both are empty. `--bot` is a player that walks, steals cars, drives and shoots by itself; the seed repeats its choices. `--fps`, `--threads`, `--limit` and `--out <file>` are optional.

Runs that play by themselves and draw (the smoke, or the bot in a window) make 30 frames a second and sleep in between. Only the last 20 seconds of the smoke run free, at the same five places each time, and only those frames count as speed. The game moves in ticks of 1/60 s, so the frame rate does not change what happens.

## Package

```
node tools/build-release.mjs
node tools/package.mjs --out <folder>
```

This makes a folder that runs by double-click, with no Rust and no Visual C++ package installed. On Linux it makes the Linux version, started with `./OpenCityBevy`. Test it with `node scripts/smoke.mjs --exe <folder>/OpenCityBevy.exe`. A plain `cargo build` leaves folder names of your PC in the program; `build-release.mjs` does not, and `package.mjs` refuses a program that has them.

## Code

| File | What it does |
| --- | --- |
| `crates/oc-city` | reads the city export, and collision against boxes on foot, in a car and for the camera |
| `crates/oc-contract` | what the systems tell each other: components, resources and messages |
| `crates/oc-*` | one system each: plain rules, and a Bevy plugin behind the feature `game` |
| `src/car.rs`, `src/player.rs` | the car and the walker, without any engine code |
| `src/sim.rs` | moves every person and car in fixed ticks, and finds who hit whom |
| `src/core.rs` | the order of a frame, the contract's requests, parked cars, the player's wishes |
| `src/doors.rs` | getting in, pulling a driver out, getting out, diving out |
| `src/citymesh.rs` | merges the city into chunk meshes and bakes the ground shadows and lamp light |
| `src/look.rs`, `assets/shaders/retro.wesl` | the look: small textures, light, fog, dithering |
| `src/game.rs` | loading, the camera, what the program knows of its player |
| `src/stage.rs`, `src/input.rs`, `src/hud.rs` | drawing, keys and gamepad, the text |
| `src/systems.rs` | adds the plugin of every system |
| `src/headless.rs`, `src/bot.rs` | the run without a picture, and the player that plays by itself |
| `src/smoke.rs` | the test route |
| `src/window_check.rs` | the check of the real window |

## Licence

The code is licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. The sources of the city and the cars are in [PROVENANCE.md](PROVENANCE.md).
