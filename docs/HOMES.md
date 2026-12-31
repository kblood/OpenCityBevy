# Home doors

Status: lane `lane/doors`. Doors are on in debug builds and with `OPENCITY_EARLY=1`. In other builds the street doors are off, so
no home has a door in the street and its residents follow the unseen rule (below). Nothing here has been checked by a player beyond
the play run listed at the end.

## What the residents do at a home

- Port Wren: every home with an entrance in the export walks out through it. The entrance is the drawn wall point of the home (the
  export's `known` entry, matched to the home's footprint by its lot centre within 0.5 m). Its way is the pavement, then the walk on
  the ground to the entrance. The loader does not hang a street door on those homes.
- Larkhaven: no home has a hung door (51 homes). Their residents come out and go in through the older facade door only while nobody
  sees it. This is the unseen rule (`visit::unseen_doors`, `Residents.watched`): a home with no known entrance, no street door and no
  drawn door, and a facade.
- Other homes (flats, towers, drawn-entrance homes): the drawn entrance is used, and a home with a drawn or known entrance gets no
  extra street door.

## Loader

Code: `crates/oc-lives/src/world.rs` (`known_doors`, `way_to`, `Town::segments`, `walk_clear`), `crates/oc-lives/src/entrances.rs`
(`city_doors`, the older search for a door on a plot's wall, used for homes without a known entrance), `crates/oc-city/src/export.rs`
(`Known` now carries `name` and `tile`).

- Known entrance: door = (`at + out`, `at − out`), the 1 m convention of `Door.out`.
- Way to the door: from the pavement segments within `WAY_MAX` (40 m), the first segment from which the walk to the door is clear
  (`walk_clear`, the same sweep as the game's `rob::clear`). The node is the segment's start; the yard is the point on the segment
  where the walk leaves it.
- Watching: a home's walk out or back waits while a player sees the door (`lives::watch`, `seen` in `src/join/rob.rs`, within 110 m, in
  view and with a clear line). Any one of the players watching is enough (`watched_doors`).

## Numbers (tests, 2026-12-30)

- Port Wren: 314 homes, 314 served by a known entrance (100 %). Test: `home_buildings_get_street_doors_on_their_own_wall`.
- Larkhaven: 51 homes, 0 with a hung door. The same test asserts exactly `(51, 0)`, so the number must change when they get doors.
- Known entrances in the export: 324. 314 matched to a Port Wren home, 10 not matched (see below).
- `doors_are_on_a_pavement`: every known door walks to a pavement segment with a clear last leg; the nine doors that lie 40–43 m
  from a node walk along the segment (no limit raised).
- Unseen rule over five play days: 0 exits and 0 walks home while watched, 20 exits and 152 walks home while unwatched.

## Known entrances without a home (10)

These are real homes that the loader drops: their centre is not on the walkable network (drop reason "not on the walkable network").
The export has no site id; name, archetype, tile, lot, and where the loader dropped them:

| name | archetype | tile | lot (x, z) | dropped at |
|---|---|---|---|---|
| Seagrape House | house-real | 1_-3 | 207.7, -526.1 | 192, -552 |
| house suburb b1_0.11 | house-real | 1_-3 | 316.9, -526.1 | 334, -552 |
| house suburb b0_3.4 | house-real | 0_-2 | 130.0, -276.0 | 131, -253 |
| house suburb b0_2.18 | house-real | 1_-2 | 206.5, -328.3 | 212, -352 |
| house suburb b0_2.19 | house-real | 1_-2 | 228.6, -328.3 | 212, -352 |
| house suburb b1_2.14 | house-real | 2_-2 | 400.1, -328.3 | 425, -348 |
| house suburb b1_2.15 | house-real | 2_-2 | 421.2, -328.3 | 425, -348 |
| house suburb b0_3.11 | house-real | 0_-1 | 48.9, -231.1 | 70, -254 |
| house suburb b0_3.12 | house-real | 0_-1 | 69.3, -231.1 | 70, -254 |
| house suburb b1_5.13 | house-real | 2_0 | 357.3, -33.9 | 359, -57 |

They are left for later: the residents' list lacks them because the walkable network does not reach them.

## Not done (open work)

- Larkhaven detector (dropped in this lane, by the coordinator's instruction): a way to tell a Larkhaven home's door from its wall in the
  data. Until it exists the 51 homes stay on the unseen rule and get no street door.
- The 10 homes above: connect them to the pavement network, or the loader must match them another way.
- Sill under the door: not built.
- House numbers: a plate only, no digits.
- District colours: the four palette colours by index, not by real district data.
- Known limit: flush panes in a wall cannot be told from the wall in the collision data.
- Not measured here: draw calls (left out by the coordinator).

## Play run (release build, 2026-12-31)

`scripts/play/home-doors.txt`, from the release exe, muted, one launch at a time. Port Wren only: the steps stand at known entrances
of Key Lime Apartments, Egret Flats, house suburb b0_4.11 and Gulfstar Apartments. Result: 0 steps failed, 0 errors
(`lane-doors-play2/play.log`, 408 s). A first run with the old hung-door coordinates failed 8 `street` steps, because those
points are 24 m from any known entrance; the coordinates were corrected from the export.

Pictures looked at (this run): `pw-0730-leaves-1` (Residents Lobby, player at the door), `pw-0730-keylime-close` (glass entrance,
close), `pw-knock-answer` (the door stands open; the line behind it is not in the picture). NOT seen in these pictures: a resident
coming out through the door, walking over the yard to the pavement, and going home again. The 17:30 frame shows a resident far off
on the sidewalk, not at a door. So the leaving sequence is not confirmed by pictures yet.

Frame time (5 s `fast`, one run each, same script; other lanes were running on this PC):
- street doors on: average 12.02 ms, p50 11.22, p95 18.39, p99 23.26, max 33.08 (408 frames)
- `OPENCITY_NO_STREET_DOORS=1`: average 14.22 ms, p50 12.97, p95 21.07, p99 28.10, max 41.28 (335 frames)
The doors-off run was slower, so these numbers do not show a cost from the doors; they are not a clean comparison.

Not checked: the 07:30 residents-missing question (the play log has no count of residents), Larkhaven pictures (no doors there), the
knock line (the answer's words are not in the log).
