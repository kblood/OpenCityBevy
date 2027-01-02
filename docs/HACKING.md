# Hacking

A fictional game mechanic: abstract puzzles, a trace meter, places and gear. No real exploits, tools, protocols or instructions. The
player hacks **places** (cameras, alarms, doors, lights), **cars** and **the city** (traffic lights, street lamps, cash machines,
information screens if there are any). Lane `hacking`, crate `oc-hacking`.

## What exists, and is reused

| Thing | Where |
|---|---|
| Car scanner on the phone: price, lock, alarm (app `scanner`, `PhoneApp`) | `src/inspect.rs`, `oc-missions::wants` (`PhoneApps`, `AppOpened`) |
| Car locks, alarms, tracker, hot-wiring, `Done`/`What` | `crates/oc-theft` (`locks.rs`, `wants.rs`), `oc-vehicles` |
| Shops with counter, back room, safe, recorder, camera, alarm box | `crates/oc-economy/src/backroom.rs` (`BACKS`: market, bank-1, jeweller) |
| Alarm under the counter cut off on the spot (`hushed`) | `crates/oc-economy/src/robbery.rs` (`Sees`) |
| Alarm and crime messages, stars | `oc-contract` (`Alarm`, `AlarmKind`, `Crime`, `CrimeKind`, `Wanted`) |
| Camera pictures become police knowledge (`Pictured`, `Clothes`) | `oc-police/src/wants.rs`, `oc-police/src/likeness.rs` |
| Hideouts with guards | `crates/oc-hideouts` |
| Laundering businesses and raids | `crates/oc-laundry` |
| Doors (shop front, lift, rooms) | `crates/oc-interiors/src/doors.rs` |
| Traffic lights (`Controller`, `Stage`, `Demand`) | `crates/oc-traffic/src/signals.rs` |
| Street lamps | `src/join/lamplight.rs`, `oc-sky` |
| Cash machines on walls | `crates/oc-cash` (`places.rs`, `account.rs`) |
| Information screens | **none in the game.** Billboards and shop signs exist (`oc-sky/src/signs.rs`), with no screen that changes text. The city screen is left out. |
| Contract messages | `crates/oc-contract` |
| Input | `Action::{Up, Down, Left, Right, Accept, Back, Phone, Interact}` (`oc-contract`), keyboard and pad alike |
| Seeded randomness | `oc_contract::Dice` |

## Design

**Crate `oc-hacking`.** Pure rules first (no Bevy) behind the default build; the feature `game` adds the plugin (phone app, the
connection, the picture, the world effects). The rules are deterministic from a `u64` seed.

**The connection.** A hack is a *session* on one **target**:
1. Connect: the phone must be within the **reach** of the gear (or of a planted box, for places). Takes 1.5 s. Nothing pauses.
2. Puzzle: a short run of arrows, `Up/Down/Left/Right`, read off the screen. Length and time by level (see below). The world runs on.
   Right key: the next step lights. Wrong key: the **trace jumps**, the step stays. Time out: the session ends as **out**.
3. Trace: a meter 0 to 100 rises while connected (per second, by level) and drops slowly while not connected. At 100: **traced**.
4. Outcome: **in** (the effect happens), **out** (the player steps off, or ran out of time: nothing happens, trace stays),
   **traced** (the response happens, see below).
5. Cooldown: the target re-secures itself after a time (by level) and can be hacked again. An effect that is still running (lights
   off, alarm diverted) ends by itself.

**Puzzle by level:** L1 3 steps in 10 s; L2 4 in 8 s; L3 5 in 6 s; L4 6 in 4 s. Each mistake jumps the trace by 15 + 5 per level.
Every key is one of the four directions: the controller's stick or D-pad works without a second scheme.

**When traced.** Places answer by the systems that exist: the keeper and the guard of the place go to look (a `Witnessed`-style
call to the economy, `oc-economy::wants::Witnessed`), and if the hack was against the law (alarm off, door opened, lights out) an
`Alarm` of `Siren` goes out at the place, so police travel there and see the player. Stars only come from a crime seen, never
from the hack itself: looking at a camera gives nothing. Cars: the tracker tells the police (`oc_theft::Traced`).

**Honest use costs nothing.** Looking through a camera, reading a light and turning a traffic light on a quiet crossing are not
crimes; nobody gets stars for merely opening the app.

**Cost.** Nothing is updated unless a session or a view is open. The camera picture is one low-resolution `Camera3d` that is active
only while the player watches it (`Camera::is_active`), rendering to a small image. The loop state is a per-camera value read by
the police system only when a witness looks.

## Targets

Level is security: a level-N target needs gear of at least level N. Time is the effect's duration; reach is for the handset of that level.
"Noticed" is what the trace does at 100.

| Target | Where | Lvl | Effect | Lasts | Reach (handset / planted box) | Traced means |
|---|---|--:|---|--:|---|---|
| Camera, corner or street | Corners, hideouts | 1 | Watch, turn, next, loop, wipe | while watched; loop until changed | 8 m / 300 m | a guard of the place goes to look |
| Camera, shop back room | Market, bank, jeweller | 2 | As above, and its recording of the player is not kept | as above | 25 m / 300 m | keeper + guard |
| Camera, bank front or police station | Bank, police station | 3 / 4 | As above | as above | 60 m / 300 m | police told where the player stands |
| Door, shop front | Shops | 1 | Unlock, lock | 60 s open | 8 m / 300 m | a guard goes to look |
| Door, back room | Shops, bank | 2 | Unlock | 120 s | 25 m / 300 m | keeper + guard |
| Alarm box, shop | Back rooms | 2 | Off; or "diversion" (on, to draw a guard away) | 90 s | 25 m / 300 m | police heard |
| Alarm box, bank or jeweller | Back rooms | 3 | Off; or diversion | 90 s | 60 m / 300 m | police heard |
| Lights, building | Any | 1 | Out (people inside react) | 60 s | 8 m / 300 m | keeper, then police |
| Street lamps, a block | Streets | 1 | Out | 3 min | 25 m / n/a | nothing (no one is told) |
| Traffic lights, a crossing | Crossings | 2 | All green one way, or all red, for a short time | 12 s | 25 m / n/a | nothing |
| Cash machine | Walls of bank, shops | 2 | Pays out a little | once per 20 min | 8 m / 300 m | police heard |
| Car, parked, other's | Streets | 1 | Unlock, alarm and tracker off | 3 min | 8 m / n/a | the owner is told; police if the tracker is on |
| Car, engine | Streets | 2 | Start from the pavement | while in the car | 8 m | the owner, then a patrol |
| Car, horn and lights | Streets | 1 | Owner comes out of the house or shop | 20 s | 25 m | none |
| Car, boot | Streets | 1 | Boot opens | — | 8 m | none |
| Car, moving: stop | Roads | 3 | It brakes to a stand in about 3 s; driver gets out and looks at the engine | — | 25 m | a patrol |
| Police or army car | Roads | 4 | As the car above | as above | 60 m | the force |

**Costs of noticing:** a car is cheaper to hack than to steal with force, but a trace on a car tells the police where it is.

## Gear and prices

| Item | Price | Gives | Where to buy |
|---|--:|---|---|
| Hacking app (on the phone) | free | Level 1, reach 8 m: cameras, lights, lamps, parked cars, lures | Start |
| Field handset | $450 | Level 2, reach 25 m | Quayle's Radio & Repairs, Port Wren |
| Ruggedised rig | $2,400 | Level 3 and 4, reach 60 m | Quayle's, Larkhaven (after the first job) |
| Network plant (small box) | $900 each | Planted at a place's network cabinet (6 s, inside): reach 300 m for that place | Quayle's |
| Software: Doors and alarms | $600 | Doors, alarm boxes | Quayle's |
| Software: Cars | $700 | Car locks, engine, horn, boot, stopping a moving car | Quayle's |
| Software: City | $500 | Traffic lights, lamps, cash machines | Quayle's |

Gear is bought once and kept. Only the gear owned is saved; the state of places and cameras is not (the game forgets that
a camera was looped: saves stay minimal). A plant is saved as "planted at place X, until the next restart".

## Messages between crates

- `oc-hacking` (rules) writes nothing; the plugin (feature `game`) reads `Pressed` and `AppOpened`.
- Writes: `oc_contract::Alarm` (Siren, at the place: a traced hack on a door or alarm, or a diverted alarm), `oc_contract::Crime`
  (only for a crime that is really done: a car's act, or a traced hack at a place; a clean hack at a place writes none, since nobody
  sees what a phone does), `oc_economy::wants::Witnessed` (a keeper's call), `oc_theft::wants::Traced` (a car's tracker).
- A loop is read by `oc-police` through the `Looped` resource: a camera on loop writes no `Pictured`.
- Traffic: `oc-hacking` writes a `Override` request, which `oc-traffic` reads each frame (no change is made by `oc-hacking` itself).
- Co-op (later): the state lives in messages and resources that can be sent: `Session`, `Looped`, `Planted`, `Owned`.

## Order of work

1. Rules and tests: targets, gear, puzzle, trace, outcome, cooldown, response (`oc-hacking`, no Bevy).
2. Cameras: the phone page with the cameras in reach; turn, next, loop, wipe; the picture from one camera, only while watched.
3. Buildings: alarm off or diversion, doors, lights.
4. Cars: from the pavement, as in the table.
5. City: traffic lights, street lamps, cash machines.
6. Story: Ivor Quayle sells the gear and teaches it, in three small jobs (`assets/missions`).
7. Proof: play scripts `scripts/play/hack-*.txt`, one at a time, after the release build.

## Status (what is built, and what is not)

Built and tested (behind `OPENCITY_EARLY=1` in a release build, or any debug build):
- Rules in `oc-hacking` (targets, levels, gear and prices, arrow puzzle, trace, outcomes, cooldown, world timers, camera loop
  logic, car stop logic, city payout): 51 unit tests with `--all-features`, no Bevy.
- The `Hacking` phone app (feature `game`): gear purchase, the connection with the arrow puzzle, the camera watch mode (turn, next
  in reach, loop, wipe, stop), the saved gear kit (key `hacking`). Cooldowns keep running while the phone is away. After a
  connection the phone is put away, so its effect can be seen. The menu is pages: the things in reach (nearest ten, fixed while the
  page is open, a thing out of reach greyed under its name), one thing's acts on its own page, and the shop on its own page. A
  cooldown that runs out while the list is open redraws it.
- Camera picture: a render-to-texture view (`crates/oc-hacking/src/view.rs`), full size at 1080 lines or more and half size below,
  at the right edge so it does not cover the menu. Lens near plane 0.6 m, so the camera's own mount and status lamp are not drawn.
  Checked in pictures at 960x540 and 1920x1080 (`test-results/hack-cameras` and `hack-cameras-960`).
- Back-room cameras, alarm boxes and lights are installed by name (`src/hacking.rs`, `oc-economy::backroom::BACKS`).
- Traced hacks send a `Summon` to police (`summon` in `src/hacking.rs`, writes `Alarm`).
- Stopped car: a car you stop for its driver flashes its hazard lights (`Vehicle.blinker = 2`) until the driver is back.
- Street lamps: lights out on a `Lamps` target begins `What::DarkBlock` for 3 minutes (`world::effect`, `world::land`). The block's
  centre and start time go to the shader as four uniform slots (`blocks` in `assets/sky/retro.wesl`). The pool of light and the
  bulb go out with it, the bulb's glow floor too; windows, shop signs and neon stay lit. Nothing hacked gives the old look.
- Traffic lights: a green for one axis, or all red, holds the crossing for 12 s (`SignalHold`). A crossing's all-red needs no cooldown
  on a fresh play.
- The three jobs of Ivor Quayle (`assets/missions/hacking/`): a hack goal waits for its act and latches it until the goal is done.
  They are read only while the hacking is on, so no giver offers a job that cannot be finished. 6 mission tests pass.
- Play scripts `scripts/play/hack-*.txt`: each starts with `early`, which fails at once with its reason when `OPENCITY_EARLY` is not
  set. With `OPENCITY_EARLY=1` on the release build: cameras, building, jobs 1, 2 and 3 all 0 failed steps.

Frame time (release, `fast 15` at the bank counter, `hack-fps-on` and `hack-fps-off`): with the picture 9.57 ms average (p95
13.4 ms); without it 8.70 ms (p95 10.8 ms). About 0.9 ms a frame for the picture.

Not verified or not done:
- Door and lights effects on `oc-interiors` and `oc-economy`: not checked in this round.
- Cars: rules only; no link to `oc-theft` or `oc-vehicles`.
- City: the lamp block goes dark in the shader, and the crossing holds on `oc-traffic`'s controller. Cash machine payout is wired in
  the play (`hack-city-cash`) but its money is not checked against `oc-cash` books.

- Controller names: the menu shows keyboard keys only; gamepad button names are not shown, since `oc-hacking` does not depend on
  `oc-hud` bindings.
- Decoy at the same alarm box: job 2 to job 3 needs a 240 s cooldown at the bank alarm box (level 3). The play waits 245 s. Cooldowns
  are not shortened.
- Test of "early off" at the phone: the three jobs are tested as not read; no test yet checks that the Hacking app itself is absent.

## My choices (change them)

- The puzzle is four arrows, not a grid: it reads on a small phone screen and needs one key only.
- A mistake costs trace but does not restart the puzzle: a short puzzle should not be lost to one slip.
- The plant is the way to reach far: it is tied to a place, so one trip makes a place reachable.
- No information screens: the game has none, so the city screen is left out (see above).
- No new police crime kind: a hack that breaks the law uses the existing burglary or car theft, so the police system stays as it is.

## Before it is switched on

What a player would meet, and what is missing, checked in the plays with `OPENCITY_EARLY=1` (one picture per hack: `C:/Devstuff/GameDev/temp/hacking-sheet.png`).

Is it switched on? **No.** Without `OPENCITY_EARLY=1` in a release build the hacking is off (`src/systems.rs`, the gate there). Debug builds have it on.

How does a player learn that it exists? Only through the phone:

- **Yes:** the phone (key T, `Phone` in `docs/CONTROLS.md`) has an app named `Hacking` with the note "Cameras, alarms and doors of the places near by" (`src/hacking.rs`, `row`). It appears at once; nothing points to it.
- **No:** nothing in the game's Help or controls screens mentions hacking or its key. The plays find the app by opening the phone and choosing it; a player who does not open the phone never sees it.
- **No:** no prompt on the street says that a car, a light or a camera can be hacked. The only on-screen words are the prompts of each act once the connection is open (for example `STEAL THE MOTE HATCH`, `CASH MACHINE`).
- **No:** the gear (software, field handset, ruggedised rig) is bought in the phone's shop, and the shop does not say which gear a given hack needs before the player has bought it. A player meets "Level 3 needs the rig" only after a failed try.

Done since (a783cb9b, f8c97244):

1. Help lines: every kind of hack has one (`guide` in `src/hacking.rs`, checked by a test). Each is sent when a hack of that kind lands and is kept under Help. The Hacking app's first opening sends a `Hacking` line that says where the gear is bought (Quayle's Radio & Repairs, Port Wren).
2. A prompt, once per save: holding the cars software and standing within 8 m of a car of somebody else sends the parked-car line.
3. A remote stop is no crime: `Breach::CarJacking` is gone, so no Carjacking report and no witness call come from a stop. The patrol is still told.
4. The bonnet is opened while the driver looks at the engine (`OpenPanel`, held for the look and the walk back).

5. The gear shop says what each software does: doors and alarms (doors, alarm boxes); cars (parked cars, engines, horns, boots, road stops); the city (street lamps, traffic lights, cash machines).
6. A car stopped on the road brakes to a stand on its own. Nothing drove it once its driver was out, so it only coasted (4 m/s was 34 s to a stop). It now stands about 3 s after the stop lands (`StopBrake`, `BRAKE_RATE`, in `src/hacking.rs`). The driver walks to the front, looks for about 6 s, and gets back in at about 37 s on the clock, with the car at a stand from about 27 s.
7. The phone lost its camera rows (Camera, Pictures, Windowsill) whenever The Books was on the phone: the laundry wrote the whole app list each frame. Every app writer now puts in its own rows in place (`PhoneApps::put`). `every_app_on_the_first_page_is_reached_with_9_12_and_15_apps` checks the first page.

8. The driver looks at the car the way the model allows. A model with a bonnet panel has its bonnet opened for the look (`OpenPanel`, held for the look only) and the driver waits at it until it is shut before getting in (`Leave::Shut`, at most 3 s). A model without one has no bonnet opened at all: the driver walks to the front corner by the near wheel and looks at the front tyre. Checked by `a_car_with_no_bonnet_is_looked_at_from_the_corner_and_no_panel_opens` and `a_car_with_a_bonnet_has_it_opened_for_the_look_and_the_driver_waits_for_it_to_shut`.
9. The phone's mouse reaches every row of the first page, and each app by its name, with 9, 12 and 15 apps (`point_row` in the same test as the arrow keys).
10. The brake in `src/hacking.rs` touches only a `Free` car, as the code now says. A car in its lane is slowed by its lane, and a car its owner steers is the owner's.

## Bonnets

Which car models have a bonnet panel the code can open. Read from the shapes (`cut.rs` gives none where the driver sits over the engine), and checked by the test `which_models_have_a_bonnet_panel`:

| Model | Bonnet | Model | Bonnet |
|---|---|---|---|
| ambulance_van | yes | marlow_cabrio | no |
| army_scout | no | merrow_sedan | yes |
| army_tracked | no | mote_hatch | yes |
| army_truck | no | police_saloon | yes |
| bobbin_city | no | sirel_sport | no |
| brannock_muscle | yes | skarv_gt | yes |
| burdock_tractor | no | tarn_offroad | yes |
| carter_van | no | tolvan_box | no |
| city_bus | no | tow_truck | no |
| city_taxi | yes | vireo_coupe | yes |
| dray_box | no | | |
| fire_engine | no | | |
| halden_suv | yes | | |
| harrow_pickup | yes | | |
| linden_saloon | yes | | |

Still open:

- The bonnet pictures are not done. The stop play for bobbin_city (no bonnet) passes with the camera 6 m in front and 4 m to the side. For a model with a bonnet, the plays `near mote_hatch` and `near linden_saloon` (driven) find no car the phone offers "on the road" for: the nearest car is not moving with its driver, so the stop is not offered. The cause is not found yet (traffic's state for that car, `oc-traffic` line ~766 sets `Guided` only when the car is not stopped). The hacking sheet is not rebuilt.

5. Fixed in these plays: the city lamps play now passes all six gauges. The first run measured a lit office window, not the lamp, so the gauge never moved; the lamp head (1020 160 1090 200) and the sidewalk under it (930 690 1040 750) drop to about 19 and 42 after the hack and come back at the end. The car stop's driver no longer leaves the car about 5 s after being seated: traffic cleared the driver when a release arrived before the stop was in force.

Co-op, read from the code (not played on two machines): a guest's hack changes only the guest's own copy of the city, and the host
does not see it. No hack has a word on the wire: `crates/oc-net/src/protocol.rs` has none, and `SharedState` carries the clock,
weather, money and map marks, not lights, locks, alarms or a car's stop. The signals (`Signals`), the locks and the alarms, and the
hacks themselves (`Hacks`, `Installed`) are resources of each machine, and `src/net/` does not mirror them. A car stop reaches only a
car in the guest's own traffic (`waits` in `oc-traffic` looks up `Traffic.autos`); a puppet car, which the host keeps, is not there,
so on the guest's side nothing stops either. Nobody decides for the other player: the host's city is unchanged by a guest's car stop,
lights or doors, and the other player sees nothing. This is not switched on for players: a hack in a shared city must be sent as a
word, applied on the host (who keeps the city's traffic, signals and locks) and mirrored back to the guests.
