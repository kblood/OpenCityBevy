# Home street doors

Status: lane `lane/doors`. Doors are on in the code. Nothing here has been checked by a player yet beyond the release build and play run listed at the end.

## What is built

- Each home building in Port Wren and Larkhaven gets one street door on its front wall. The door is hung once from `residents.lives.doors` (`src/join/doors.rs`, `street`) and uses the existing door system in `crates/oc-interiors/src/doors.rs` (`street()`, `boxes()`, `solid()`).
- A residents' walk goes out through the door: it swings open for a walker in the folk list and shuts after them.
- The player can knock (`knock` system, prompt "E  KNOCK", reach 1.3 m, at most once every 6 s). One answer in four is quiet; otherwise a line is said behind the door (`KNOCK_DAY` / `KNOCK_NIGHT`).
- A shut door is a solid box (`solid()`, 0.08 m thick) for the player, people and shots. `a_shut_street_door_stops_a_person_and_a_shot` checks a person at its middle and a shot through it.
- The leaf has frame, two panels in the building's colour, a kick plate, a handle and a brass number plate. The number plate carries no digits.

## How the door's place is chosen

Code: `crates/oc-lives/src/entrances.rs`, loaded by `crates/oc-lives/src/world.rs` (`city_doors`).

1. Walls of the plot are tried longest first.
2. Along each wall the search goes inward up to 12 m (`WALL_DEPTH`) until it finds a drawn wall: nine rays (three heights 0.3, 1.0, 1.9 m; three across ±0.45 m) from 0.5 m out, toward the wall, must agree within 0.05 m (`WALL_FLAT`).
3. The strip 0.02–0.6 m out (`FRONT_FROM`..`FRONT_DEPTH`), 2.3 m high (`DOOR_HIGH`), ±0.45 m across (`HALF_DOOR`) must be clear of boxes. The wall's own facade box is not counted.
4. The ground in front, 1 m out, must be free, and its level is taken from the collision data.
5. Each home's door must be within 40 m of the pavement route (`WAY_MAX`).
6. Homes are grouped by footprint key, and a group takes its door from the same placement search (`city_doors`).

Style: Glass for apartments and flats, Wood otherwise. Colour: one of four district palette colours by the home's index (`PALETTE`).

## Numbers (release build, 2026-12-30)

- Homes: 365 in the two towns (Port Wren 314, Larkhaven 51, from the load log of the packaged exe: "1650 households loaded").
- Doors placed: 339 of 365 (92.9 %). Test: `home_buildings_get_street_doors_on_their_own_wall` asserts at least 0.9.
- Every placed door passes `every_street_door_stands_on_a_drawn_wall`: 0 failures.

## What is not done

- 26 homes have no door. They are all Apartments, Residences, Flats or Gulfstar, Wren, Coquina, Brindle, Tarpon, Breakwater, Coral Gate and Sandpiper buildings, mainly on the 56 × 40 m plots at x = −105.8 and −302.5. Their residents do not use a drawn entrance in this version. Their residents must not appear or vanish in the street; the rule that handles them (drawn lobby entrance, or out of the player's sight) is not implemented yet.
- Sill under the door: not built.
- House numbers: a plate only, no digits. Real numbers need per-home text.
- District colours: the four palette colours by index, not by real district data.
- Sawgrass: its door result after the frontage check has not been checked in a picture.
- Known limit: flush panes in a wall cannot be told from the wall in the collision data. The frontage check uses boxes, not the shader-painted facade. The wall test's "independent" check uses the same predicate geometry (a brute-force scan of all boxes rather than the cell index).
- Not yet measured: draw calls and frame time with doors on and off; `early()` decision; leaf motion series; knock heard in the game; clippy `-D warnings` across the crates.

## Play run

`scripts/play/home-doors.txt` (listed in `scripts/play/list.txt`) walks a `street` step to a door in each town at 07:30, 17:30 and 02:00, a `resident out` / `resident home` series, and a knock. The `street` step fails when no street door is within 8 m.

Pictures of the run are in `temp/lane-doors-play2/` (before the frontage check) and will be replaced by the final run.
