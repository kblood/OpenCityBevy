# What the web and Unity versions have that this one lacks

Compared on 2026-12-22 in the code of all three versions, at commit 2c9b5089 of this one. Sorted by what a player would miss
most. **Size**: S under half a day of work, M about a day, L several days. **State** says what branch `port/parity` did about it.

| # | What the player cannot do here | Web | Unity | Size | Where it belongs | State |
|---|---|---|---|---|---|---|
| 1 | Talk to people in the street: greet, ask the way, news, small talk, compliment, insult | yes | planned | M | `oc-chat` (new), `oc-people` | see below |
| 2 | Ride along in somebody's car; move over to the wheel | yes | yes | M | `src/doors.rs`, `oc-traffic` | see below |
| 3 | Look back while driving; choose how near the camera is | yes | look back | S | `src/game.rs`, `oc-hud` | see below |
| 4 | Open doors, bonnet and boot; keep things in the boot | yes | yes | L | `tools/convert-cars.mjs`, `oc-vehicles`, `src/stage.rs` | open |
| 5 | Tip a car over in a crash, and push it upright | yes | yes | L | `src/sim.rs`, `src/car.rs` | open |
| 6 | Hear people talk with each other; people who notice being followed | yes | no | S | `oc-chat` | see below |
| 7 | See where a car is going to turn: no car of the traffic uses its indicators, and the player has none | yes | yes | S | `oc-traffic`, `src/core.rs` | see below |
| 8 | A page with statistics | yes | planned | S | `oc-tally` (new), `oc-hud` | see below |
| 9 | Bank account and cash machines | yes | planned | M | `oc-economy` | open |
| 10 | Previous radio station; each car keeps its own | yes | yes | S | `oc-sound` | see below |
| 11 | Set the field of view | yes | yes | S | `oc-hud`, `src/game.rs` | see below |
| 12 | Pick a weapon with a number key | yes | yes | S | `oc-combat` | left to the weapons lane |
| 13 | Swap the shoulder the camera looks over while aiming | no | yes | S | `src/game.rs` | open |
| 14 | Fuel: a gauge, and filling up at Brindle Fuel | yes | planned | M | `oc-economy`, `oc-vehicles` | open |
| 15 | Watch a crash again | yes | planned | L | a new crate | open |
| 16 | People who speak with real voices; here lines are only text | yes | no | L | `oc-sound` and a voice pack | open |
| 17 | City people who steal cars from each other | yes | planned | L | `oc-people`, `oc-police` | open |
| 18 | Larger HUD, map colours for the colour-blind, picture chosen by the frame time | yes | partly | M | `oc-hud` | open |
| 19 | Snow, and seasons | snow | planned | L | `oc-sky` | open |

Neither of the others has these, but a player expects them of such a game:

| # | What | Size | Where it belongs | State |
|---|---|---|---|---|
| A | Climb over a low wall, a fence or a hedge; a jump reaches 0.9 m and nothing higher | S | `src/player.rs` | see below |
| B | A pad that shakes in a crash, when hit and when shooting | S | `src/join`, `oc-hud` | see below |
| C | Stand on a car's roof | M | `src/sim.rs` | open |

## Looked for, and not missing

These are in the code already: kicks, dodges, blocking and the hold from behind on somebody unaware (`oc-combat`), breakable lamps,
bins and hydrants (`oc-vehicles/src/smash.rs`), taking a moving car and rolling out of one (`src/doors.rs`), parked cars with locks
and alarms, tills and street robbery, cover, shooting from cars, homes, garages, the towing yard, races and taxi shifts.

Better here than in both: boats, diving, aircraft, the army, hideouts with guards, cover, and a story of more than thirty missions.

## Left out on purpose

Others were writing these on the same day, so they are not judged here: animals, buses, tram, ferry and taxi rides, small games,
hidden things and stunt jumps, street encounters, ambulance, fire and towing, the phone camera and photo mode, the wetland and the
islands, side missions, more weapons, clothes, new cars and tuning, beach life, police tactics, light and picture, shop interiors.
