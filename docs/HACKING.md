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
| Car, moving: stop | Roads | 3 | It brakes to a halt in 6 s; driver gets out and looks at the engine | — | 25 m | a patrol |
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
- Writes: `oc_contract::Alarm` (Siren, at the place), `oc_contract::Crime` (only for a crime that was really done: alarm off, door
  opened), `oc_economy::wants::Witnessed` (a keeper's call), `oc_theft::wants::Traced` (a car's tracker).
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

Built and tested:
- Rules in `oc-hacking` (targets, levels, gear and prices, arrow puzzle, trace, outcomes, cooldown per target and per act for cars,
  world timers, camera loop logic, car stop logic, city payout): no Bevy. Tests in the crate: `cargo test -p oc-hacking`.
- The `Hacking` phone app (feature `game`): gear purchase, the connection with the arrow puzzle, the camera watch mode (turn, next
  in reach, loop, wipe, stop), the saved gear kit (key `hacking`), and the install points for back-room cameras, doors, alarms
  and lights (`src/hacking.rs`, from `oc-economy::backroom::BACKS`). The menu starts at its first row each time it is opened.
- Cars (`src/hacking.rs`): a parked car of somebody else, found as it is: unlock, alarm off, start the engine (only a car that is
  `Unstarted`, as `oc-theft` leaves it), horn and lights, open the boot. A car on the road: stop it. Its cooldown is per act.
- City: a signal crossing held green along one street or all red (`oc-traffic` hold, 20 s); a block of street lamps out for three
  minutes (`Blackout`, read by `lamplight`); the bank's cash machine (dirty money).
- People who react, each shown step by step (no jumps):
  - Lamps out: passers-by within 14 m of the lamp look up for four seconds, then walk on.
  - Horn: passers-by within 25 m turn to the car. The nearest passer-by of the crowd within 60 m walks out after two seconds,
    stands beside the car for four seconds, and walks back to where they were.
  - Stopped car: the car stands 25 s. The driver gets out, walks to the bonnet, looks at the engine for six seconds, and gets back
    in; then the car drives on.
  - All red: the cross traffic stands for the hold (20 s); `state` prints the cars within 40 m and how many are still.

Not built, or not as the brief asks:
- The stopped car pulls to the kerb: it stops in its lane. Pulling to the kerb needs a change in `oc-traffic` (the pilot's lane
  offset), which is not made.
- The horn sample plays to its end: the owner cannot stop it, because `oc-sound` has no stop message for a lasting sound.
- The owner summoned by a hack walks out on the horn only. A traced hack's `Summon` still reaches only the siren for police and
  force (no keeper is sent to walk to the place).
- The patrol within 150 m that drives past a hack: not built.
- Camera picture: no render-to-texture view yet, so the picture cost is not measured.
- Buildings: the door, alarm and lights effects are not applied to `oc-interiors` or `oc-economy`.
- Story (step 6 in the order of work): no hack goal exists in `oc-missions`, so no JSON missions were written.

Play scripts (`scripts/play/hack-car.txt`, `scripts/play/hack-city.txt`): the results are in the lane's report, with the pictures.

Cost: while no session and no watch is open, the plugin's systems return early. The people's reactions run only while something is
on (a glance, a walker, a driver); nothing else is updated.

## My choices (change them)

- The puzzle is four arrows, not a grid: it reads on a small phone screen and needs one key only.
- A mistake costs trace but does not restart the puzzle: a short puzzle should not be lost to one slip.
- The plant is the way to reach far: it is tied to a place, so one trip makes a place reachable.
- No information screens: the game has none, so the city screen is left out (see above).
- No new police crime kind: a hack that breaks the law uses the existing burglary or car theft, so the police system stays as it is.
