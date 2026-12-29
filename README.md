# OpenCityBevy

The open-world game [OpenCity](https://github.com/kblood/OpenCity), in Rust with the [Bevy](https://bevyengine.org) engine (0.20.1) and in a pixelated low-resolution 3D style. Walk around the city, take a car, a boat or an aircraft, work, shop, rob, live somewhere, and keep away from the police.

This is the version that is being developed. The web version gets maintenance only, and [OpenCityUnity](https://github.com/kblood/OpenCityUnity) is paused. What changed in each version stands in [CHANGELOG.md](CHANGELOG.md), the plan in [docs/ROADMAP.md](docs/ROADMAP.md), and pictures and descriptions on the [documentation site](https://www.dionysus.dk/webxr/OpenCity/docs/). The game's systems (traffic, people, police, weapons, missions, shops, sound and more) are a crate each.

## Keys

| Keys | Gamepad | Action |
| --- | --- | --- |
| WASD or arrows | left stick | walk; steer, drive and brake |
| Mouse | right stick | look around |
| F | Y | get in or out of a car, or pull its driver out; at speed it dives out |
| E | B | use, talk to people in the street, ride along with a driver who stands still, give up to the police; press it fast to break free of the cuffs |
| X | right stick click; on foot X + down | look behind while held |
| Z | X + up | camera close, normal, wide, in a car over the bonnet, and from the player's own eyes; chosen for walking and for vehicles each; while aiming the other shoulder |
| T | up | phone |
| M | Back | map |
| P or Esc | Start | pause, settings, quit |
| F5 / F9 | | quick save / quick load |
| F11 | | borderless fullscreen |
| Backspace | | hide a tip |
| N | X + right stick click | on to noon, dusk or midnight |
| U | X + Start; in the air down, held | back to the nearest street, when stuck |

On foot:

| Keys | Gamepad | Action |
| --- | --- | --- |
| Shift | LB | run |
| Space | A | jump; at a wall, a fence or a car up to 1.9 m high: climb over or onto it |
| C | left stick click | crouch |
| Q | down | take cover |
| Right mouse | LT | aim |
| Left mouse | RT | fire, hit |
| R | X | reload |
| V | right stick click | punch, swing |
| B | RB | block |
| Mouse wheel | left, right | change weapon |
| Tab, held | right, held | weapon wheel: point with the mouse or the right stick, let go to take it |
| 1 to 8 | | a weapon of that field of the wheel: bare hands, melee, handguns, automatics, shotguns, rifles, heavy, thrown; again for the next one there |
| 9 | | the weapon you held before |
| L | X + left | lamp on the gun, if it has one |
| Right mouse, then left | LT, then RT | with something to throw in hand: show where it lands, throw it |
| Shift, aiming through a glass | LB | hold your breath, so that the sight lies still |
| E, at a live grenade or can | B | throw it back |
| C and R, with bare hands | left stick click and X | whistle: a guard comes to look, your own dog and your horse come to you, stray dogs come or bark, people look round |
| C and B | left stick click and RB | throw a stone |

E opens the boot of a standing car from behind; what is in it can be taken, and a box from a hideout put in. Held beside a car that lies on its side or roof, it pushes the car upright; people nearby lend a hand.

In a car or on a motorbike (A and D lean it into the turn, Space is the rear brake):

| Keys | Gamepad | Action |
| --- | --- | --- |
| W, S | RT, LT | throttle, brake and reverse |
| Space | A | handbrake |
| H | left stick click | horn: people in front step aside, the driver ahead moves on or answers back, animals look up; an officer only gets annoyed |
| L | down | headlights |
| Q, C, V | X + left, right, down | indicate left, right, hazard lights; an indicator goes out after the turn |
| . (period), , (comma) | right, X + left stick click | next, last radio station |
| Right mouse, left mouse | LB, RB | aim and fire out of the car |
| J | X + Select | after a hard crash or a big jump: see the last seconds again, slowly; Space ends it |
| Mouse wheel | left | change weapon |
| Tab, held | left, held | weapon wheel; only what fits out of the window is taken |
| 1 to 9 | | a weapon by its kind, as on foot |

On a bicycle W pedals and S brakes. Shift held sprints for as long as the breath in the bar lasts, Space hops a kerb, and H rings the bell. On a gamepad one rides as one walks: the left stick goes, steers and brakes, LB sprints, A hops, and LT and RT aim and fire; a horse goes the same way. A hard hit throws you off. Six stands with bicycles are in the city, five of them on the map: the green bicycles are for everybody, the others belong to somebody, and taking one is a theft, though fewer people notice. A bicycle stays where you leave it.

In the water: C (RB on a gamepad) dives, Space (A) comes up and climbs out at ladders and jetties, Shift (LB) swims faster. F boards a boat from a pontoon or out of the water, and gets off again. A boat steers like a car; under sail W and S work the sheet.

Animals live here too. Pigeons, gulls and strays keep away from people who run and from noise; go slowly, or crouch, and E strokes a dog or a cat. Alligators lie on the banks of the lake and warn before they snap. Far out in the bay are dolphins, a manta and a shark, which swims rounds about a swimmer before it bites: leave the water, or hit it. Hurting an animal earns nothing; it lies stunned for a while and runs off. Only game is another matter, see below.

West of the city, at the end of its own road, is The Loose Rein: a stable where Dot rents horses by the day and sells one to whoever wants one. F gets into the saddle and off again, W held goes from a walk up to a gallop, which lasts as long as the breath in the corner of the screen, S slows down and stops, A and D turn, Space jumps, H makes it rear, and E beside a horse pats it. Hold S to steady one that is frightened. A whistle (crouch and reload with empty hands) calls the horse that is yours or rented. There are a race against three riders, a course of eight fences and a trail up to a view.

The Tamarind Zoo lies north of the city (it is on the map). It is open from 8 to 20; feedings go by the clock. A photo card, a feeding round, and now and then a morning on which the gates stood open: lead the animals home with a bucket, the horn or a slow car. Those in a pen warn before they charge.

Out on the west road is Sorrel End Farm, a barn on the map. Its people have work by day: sheep to pen with the dog, a cow to bring home, eggs to find, milk to drive to town, a field to harrow with the tractor. Whoever carries feed is followed by everything that eats it, the bull charges those who come too near, and the geese own the pond.

Look up, too. Sparrows sit on wires and in trees, crows open bins and chase off hawks, ducks and swans keep to the lake, ospreys fish in the bay, bats come at dusk, and each kind has its hours and its places. A birdwatcher at the lake, west of the jetty, has a bird book for the phone: look at a bird until you are sure of it, or take its picture. There are oats for the ducks, and a parrot that has heard too much is missing.

Small and wild ones live by the clock and the weather. In the city: squirrels on trunks and garden walls, raccoons at the bins by night, rats in the alleys, geckos under lamps, frogs after rain, and iguanas, which fall out of the trees when it is cold. In the open country: deer, boar, foxes, rabbits, armadillos, ponies, and in the wetland otters and a black bear. They see and hear you, so crouch and go slowly. A boar or a bear that stands up to you means it: back away. At the end of the north avenue a ranger lends a camera and pays for each new animal in the album. Now and then somebody has lost a watch to a raccoon, or has a snake in the shop.

North of the city, in the open country, stands the hunters' lodge, marked on the map and open from five in the morning to nine in the evening. Old Marten sells a licence for a week, lends or sells a crossbow and a scoped rifle, buys game, and keeps a board of records. Deer, boar, rabbits and alligators may be shot, a few of each a day; everything else is protected, and if somebody sees or hears you shoot at it and tells the police, it costs a fine and the licence for three days. One too many of a kind costs a small fine in the same way. Tracks in the grass tell the kind, the age and the way (E). The line at the edge of the screen says where the wind carries your smell and how easily you are noticed; crouch, wait in a high seat or a blind, and go early or late in the day. With a hunting weapon in hand B calls deer, or boar once you have read their tracks, and C with B puts out maize. One clean shot pays best; an animal hit badly runs and leaves a trail to follow. Small game goes on the belt with E, big game is dragged with E held, to the back of a car, and let go there. The first hunt is shown step by step, and bigger work comes later.

In an aircraft (F gets in and out; in the air it jumps, and Space opens the parachute):

| Keys | Gamepad | Helicopter | Plane |
| --- | --- | --- | --- |
| W, S | left stick | lean forwards, back | nose down, up; on the ground W speeds up and S brakes, and lifts off once it is fast enough |
| A, D | left stick | lean left, right | bank left, right |
| Q, E | LB, RB | turn left, right | rudder |
| Space, Shift | RT, LT | up, down | more, less throttle |
| Right mouse, left mouse | X, A | aim, fire | aim, fire |
| R | B | use, skip a talk | use, skip a talk |

The airfield is west of the city, at the end of the road through the fields; an ultralight that anybody may take stands in a field on the way. There is a helicopter for everybody on the pad at the bay, a seaplane at its dock on the quay, and more on the roofs of the hospital and the police station, with stairs from the street. The map shows the airfield, the field, the pad at the bay and the dock.

The story begins on the phone: when it rings, take it out with T and answer. It goes on the same way, and the phone also keeps messages and other jobs. *Play again* lists the missions you have finished, act by act: they pay nothing, change nothing, can be left at any time, and afterwards you are back where you were with what you had.

The phone also has a camera: left mouse takes a picture, the wheel zooms, R turns it round, T puts it away. Twenty-four pictures are kept beside the saved games. On Windowsill, the city's own feed, people post what has just happened, and your pictures get hearts. Whoever films a crime tells the police. Photo mode in the pause menu stops the world for a free camera with the hour, tilt, zoom and colours, and saves full-size pictures to the folder `pictures` there.

Twelve shops can be bought, three of them across the bay in Larkhaven. The money they earn goes into your account each morning by itself, with no visit to the counter. Homes are for sale too, from a motel room to a house with four garages, each with a bed to save the game in; five have a front door to walk through and rooms to use, and three flats in Larkhaven are reached by the lift. A broker on the quay sells boats and aircraft. Thread & Tack sells clothes and the barber does hair, beards and tattoos; what you own hangs in every home of yours and goes with you in the boot of your car. The police look for the clothes that were described, so changing where nobody sees it helps. [docs/ECONOMY.md](docs/ECONOMY.md) has the prices.

Three bus lines, the Hangline (a tram that hangs over Coral Gate Boulevard) and two ferries on the bay take passengers: a small one along the quays, and one from the end of the mole to Larkhaven, the second town, two minutes away over open water. No road leads there. Boards at the stops say what comes and when, E gets on or waits, and E again skips to the next stop. The map shows the lines. Whoever would rather drive takes a bus from the depot by Lake Road, or one that stands ready in the street, and starts a shift with E: stop beside the shelter, open and close the doors, keep to the timetable, and go easy on the brakes, or the passengers get off. The phone lists it among the jobs and shows the way. It also calls a taxi, which also drives to your own mark on the map. Others like it drive in the streets, most of them downtown and by the motels and the road to the airfield; the sign on the roof is lit while one is free. Once you own a car, Ivo Dunnet among the contacts brings it to the kerb near you for $60, or leaves it near by where no road goes; not with the police after you, and not on an island.

From two stars on the police have boats out on the bay, and they warn before they shoot.

They know only what somebody saw or told them. Out of sight, other clothes or another car break the description that goes over the radio. In a chase some cars box you in while others wait at the crossings ahead; from three stars one nudges you, after a warning. On foot they search alleys, bins, parked cars and the ways into hideouts, with torches at night, and ask people who saw you. A dog follows where you walked: a car or water breaks the trail, E shakes it off, R gives up. One car comes in plain paint, and at four stars a tactical team uses smoke. Whoever gives up with E, also out of a standing car, keeps their weapons and pays half the bail. At one star a tired officer who is alone may take money (R).

Three groups each hold a few corners round their hideouts: the Courtesy, the Tide and the Civic Stewards. Some of them stand there before a wall with their picture on it, and both maps show their ground in their colour. E asks them for work: a parcel to another corner, or their picture over somebody else's. Work makes friends; blows, robbed hideouts and pictures painted over do the opposite. Whoever shows a weapon at a corner is warned and has a few seconds to put it away. Then they fight, and two friends come, once. A corner where all of them went down, or whose hideout was emptied, is nobody's until one of the groups takes it on a later day. Now and then two groups quarrel about one. Sirens end that.

The north avenue goes on out of the city to the Heron Flats, a wetland with channels for airboats, a village on stilts, a boardwalk and a shut-down camp. Three small islands lie in the bay: one with a lighthouse, one with a rich man's house, one with a wreck. Only boats and aircraft get there.

Sawgrass Tower stands downtown. Its lobby is open to everybody. Lifts go to the 30th floor, where nobody is welcome, and there is room for a helicopter on the roof.

There is more to find than the story. Odile Tansy, with her cart on the quay, has hidden forty tin crickets: in yards, on roofs, on the sea floor, and where only a helicopter can land. Listen for the chirp and look for the glint. Fifteen ramps stand around the city and pay for a clean landing, and seven time trials on land, on the water and in the air have medals. The map shows where they start, and Statistics in the pause menu counts it all.

X + a button means: hold X and press the other one. All of the game can be played with a gamepad, and the hints name the buttons of whichever was used last. [docs/CONTROLS.md](docs/CONTROLS.md) is the whole list, situation by situation.

On the map:

| Keys | Gamepad | Action |
| --- | --- | --- |
| WASD or arrows, or drag | left stick | move |
| Mouse wheel, E and Q | RT, LT | closer, further away |
| Click, Enter | A | set a mark of your own, with a line along the roads |
| Delete | X | take the mark away |
| Comma, period | LB, RB | jump from mark to mark |
| Tab | Y | the list of marks, where each kind can be hidden |

The pause menu lists all keys and buttons under Settings, Mouse and gamepad, Controls, where nearly all can be changed: choose a line and press what it should be on. Clashes are shown, *All back to normal* sets the first keys again, and the choice is kept between games. The settings also have text size, subtitles, contrast, colours for colour-blind players, a calmer camera, less flashing, and run, aim and crouch at one press. Help in the pause menu keeps the hints of the first hours for reading again.
For fun there is a park on the open ground south of the hospital, with six holes of mini golf, a basketball court and an arcade with a small game of our own. Behind the High Street is an air-gun range. You can fish from the mole, the pontoons and the lake's jetty; the fish buyer on the quay pays for the catch and sells a rod with which you can fish from a boat (`R`). All of them are on the map. `E` begins and ends each, the left mouse button or `Space` does the rest, and your best results are kept.

Goods stand on the shelves of more than forty shops: E takes one, the counter takes the money, and G eats what is in your pocket. Whoever walks out with it unpaid may be seen. Weapons lie on the counter to be looked at.

Parked cars are locked, from a plain lock to a coded one with alarm and tracker. Break the window, or use a flat bar, lock picks or a key reader from Slant Motor Works. The phone scans a car for its price, locks and alarm, and under the bonnet stands what it can do. Wren Corner Market and Quay Credit Bank have a staff room with an alarm, a recorder and a safe: come quietly, or hold the keeper at gunpoint and order it opened.

## Build and run

You need [Rust](https://rustup.rs) (the version in `rust-toolchain.toml` is picked by itself), the MSVC build tools on Windows (on Linux a C compiler, `pkg-config` and `libudev-dev`), and Node 20 or newer and Git for the assets.

```
node tools/fetch-assets.mjs     # fetches the city and the cars, checks every file
node tools/join-towns.mjs       # puts Larkhaven, the town across the bay, beside it: assets/city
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

### A written script

```
OpenCityBevy --play <script> [--draw] [--hurry] [--out <folder>]
```

plays a script through real key and mouse messages, as a person would, and tells what happens on the way: notices, crimes, wounds, stars and payments with their times. Without `--draw` it needs no graphics card; with it, the script can take pictures. With `--hurry` it does not wait for the clock on the wall. `OPENCITY_SMOKE_BARE=1 node scripts/smoke.mjs` plays the scripts like that, several at once, without a graphics card. The commands are listed at the top of `src/play.rs`.

Runs that play by themselves and draw (the smoke, a script, or the bot in a window) make 30 frames a second and sleep in between. Only the last 20 seconds of the smoke run free, at the same five places each time, and only those frames count as speed. The game moves in ticks of 1/60 s, so the frame rate does not change what happens.

## Package

```
node tools/build-release.mjs
node tools/package.mjs --out <folder>
```

This makes a folder that runs by double-click, with no Rust and no Visual C++ package installed. On Linux it makes the Linux version, started with `./OpenCityBevy`. Test it with `node scripts/smoke.mjs --exe <folder>/OpenCityBevy.exe`. A plain `cargo build` leaves folder names of your PC in the program; `build-release.mjs` does not, and `package.mjs` refuses a program that has them.

## In a browser

```
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version <the one in Cargo.lock> --locked
node tools/build-web.mjs --out <folder>
```

This also needs `wasm-opt` from [binaryen](https://github.com/WebAssembly/binaryen). It makes a folder of static files that any web server can hand out, without special headers; opened as a file it does not run. For a try on your own PC: `npx http-server <folder>` and then the address it prints. The build takes about 16 GB of memory. What the browser version does differently is in [docs/WEB.md](docs/WEB.md).

## Code

Before you add meshes or a material, read the five rules in [docs/COSTS.md](docs/COSTS.md#before-you-add-meshes).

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
| `src/look.rs`, `assets/sky/retro.wesl` | the look: small textures, light, fog, dithering |
| `src/game.rs` | loading, the camera, what the program knows of its player |
| `src/stage.rs` | drawing |
| `src/farewell.rs` | what the player is told when the game cannot go on |
| `src/limit.rs` | the frame limit, and fewer frames while nobody looks |
| `src/systems.rs`, `src/join/` | adds the plugin of every system, and passes on what one tells another |
| `src/ride.rs` | motorbikes |
| `src/headless.rs`, `src/bot.rs` | the run without a picture, and the player that plays by itself |
| `src/smoke.rs`, `src/play.rs` | the test route, and the player that follows a written script |
| `src/window_check.rs` | the check of the real window |

## Licence

The code is licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. The sources of the city and the cars are in [PROVENANCE.md](PROVENANCE.md).
