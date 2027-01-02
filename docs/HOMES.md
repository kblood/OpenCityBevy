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

## Joined check and play (release build, 2026-12-31)

The joined test (`tests/joined.rs`, `residents_come_out`) stands nine metres from the nearest door of Key Lime at 07:30 and runs three
minutes: 22 residents were born just inside a door, 17 of them within 60 m of the player; the worst first sight was 0.00 m from a door
line (the rule is at most 1 m). Residents are born 0.8 m inside their door, out of sight, so the first sight is at the door.

Per-minute counts from the same-seed runs (out of a door within 60 m, minutes 1-4) are in the lane's report: Key Lime 07:30 went from
0,0,0,0 to 1,6,0,0; Gulfstar 07:30 from 14,0,0,0 to 7,6,7,9. Two limits, not tuned further:
- Supply: residents leave a door only when the pick finds one with its walk near the player (about 16,000 candidates a minute, almost
  none near a door), so there are few to come out.
- Gulfstar 17:30 falls: taken within 60 m over minutes 1-4 went from 26 to 13.

Play (`scripts/play/home-doors.txt`, release exe, `OPENCITY_EARLY=1`, muted): 3 steps failed in both runs, 0 errors, 0 faults.
- `resident out` at Key Lime 07:30 picked #0 (Farid Marsh) at the door; he then went in at Volt, 11 s later. The follow does not
  yet stay on one resident out of their door and back in. Not fixed here beyond the shift-hour correction (see the commit).
- `resident home` (nobody within the ring in two minutes) and `resident out` at Coral Gate (time up, 0.0 m) also failed.
- The knock: two knocks at Key Lime 17:30, no answer in either run (one knock in four is quiet), so the answer line is not seen.

Pictures looked at (full size): pw-0730-leaves-1, pw-0730-leaves-2, pw-0730-leaves-3 (a resident inside the lobby walks toward the
closed glass doors; they are not seen opening the door in these frames), pw-knock-answer (door standing open, no line in the picture),
pw-0730-keylime-close (empty glass entrance), pw-1730-goes-in (a passer-by on the pavement, not a resident at a door).

Frame time, `q.py --alone`, same script, alternating (p50 of the 5 s `fast` sample per run; other lanes were building on this PC):
- street doors on: 3.89, 4.04, 3.14 ms; median 3.89 ms (averages 3.95, 4.11, 3.27)
- `OPENCITY_NO_STREET_DOORS=1`: 4.28, 4.23, 3.11 ms; median 4.23 ms (averages 4.84, 4.32, 3.23)
No cost from the doors shows here, but the spread between runs is as large as the difference.

## Drawn residents, jump check and series (release build, 2026-12-31)

Play: `scripts/play/home-doors.txt` on `lane-doors-play8` (pictures and log in `C:/Devstuff/GameDev/temp/lane-doors-play8/`). Binary: release build with the sit-to-stand change of the working tree at the time (see "not done" below for the change that was reverted afterwards).

Fault 2, the search. `resident out|home` now takes only residents with a drawn figure: the figure's `Person.seed` equals `visit::look_seed` (the visitor's look seed). `out` also needs the home door within 25 m of the player and in front of the camera; the search is from the player's own position, not the last question asked. The watch (`resident watch out|in NAME`) uses the same filter and waits up to five minutes; each door had three tries.

Result: no drawn resident came out of the Key Lime door (7:30) or left Gulfstar (17:30) in 30 minutes of watching. Drawn residents were seen only at a bench (x -263.9, z 101.5). So the picture series out and in is NOT captured. The check runs; the residents at these doors are simply not drawn in the window.

Fault 3, drawn or abstract. The jump check logs each drawn resident who moves more than a walk allows between two frames (`3·dt + 0.3` m) while within 40 m of the player. It fires, and the play fails on it ("drawn resident jumps", allowed 0). Every jump found is on the same bench, all drawn residents of the bench in `Sit` or `Move`:
- sit-down: 0.64 m, then the figure is in `Sit`
- stand-up: 0.56-0.60 m, the figure is in `Move`

Cause (`crates/oc-people/src/mind/life.rs` `sit`, and `crates/oc-people/src/plugin.rs` `sit`): the mind walks to `b.at + front·0.68` and the seat is set to `b.at + front·0.08`. `sit` moves `Body.at` to the seat when the figure sits, and back to the mind's walking spot when it stands; the difference is the 0.6 m snap. The jump is real, drawn and in sight, so it is a game bug. Not fixed: walking to the seat point makes two co-op tests fail (nobody reaches the bench spot), and removing only the stand-up snap leaves the second jump. Proper fix: glide `Body.at` to the seat over about 0.6 m at walking pace on sit and stand (Guided motion), with the mind's position kept in step.

Knock: four knocks at Key Lime 17:30 (`pw-knock-answer-1..4`). No answer line in the log in any of them. The door is open in `pw-knock-answer-4` with nobody in the doorway. Not answered in this run.

Co-op cap test: this section's 155 (cap 122, limit 152) is out of date. The first-fill exceptions in `musician` and `place` are back (`filling`, first 1.5 s after a start or a camera jump), and the cap test passes unchanged: 110 alone, 147 with two players, 140 beside the friend, cap 122.

Not done: the picture series out and in (no drawn resident at these doors); the answered knock; the glide fix for the bench jump (the bench glide is now in place, see the next section).

## Birth rules, leavers and the fill (2027-01-01)

Sight rules for a birth (`crates/oc-people/src/population.rs`, `Population::step`):
- Ordinary residents and strangers are born only where `Eye::misses` says the sweep from the camera is blocked (a wall in the way). Walls and solids are the same as before; nothing else changed for them.
- Leavers at a glass door (a lobby's or a flat's, `Visitor.glass`, from `Residents::is_glass`: archetype contains "apartment" or "flat") are also not born in the view: `Eye::faces` (in front of the camera, under 45 m, within about 66° of the view axis) blocks the birth. Glass is not a flag in `oc-city::collide::World`, so the sweep counts glass as a wall; `faces` is the fix for glass only.
- Known limit: a lobby gives nobody while the player looks at it from near by. No hidden spots are used to get round this.
- House doors (wood, non-glass) keep `misses` alone. `a_shut_house_door_hides_its_inside_from_the_view` checks that a shut house door hides its inside from the view.
- The first 1.5 s after a start or a camera jump (`filling`): `musician` and `place` may birth in sight, as on `port/again`. Residents on their way keep the strict rule. `no_resident_appears_or_vanishes_in_sight` starts its watch at 1.5 s for this reason; from frame 1 it reported a resident appearing in sight during the fill.

Checks (`crates/oc-people`, `tests.rs`):
- `glass_check_sees_the_view_and_misses_stay_for_walls`: faces ahead is true, to the side false, beyond 45 m false; `misses` still true behind a solid wall in view, false with no wall.
- `no_resident_appears_or_vanishes_in_sight` (from 1.5 s): 933 visitors came in, 939 appeared, 938 vanished, all out of sight.
- Bench: `sit_tests` covers the short way round for yaw, a knocked-off resident sitting again, and a new seat during the rise. The body side ends within a decimetre of the standing spot. The mind's own position during the rise is not tested and not changed.

Leavers and the follow (Key Lime lobby, `scripts/play/lobby-follow.txt`, release exe, muted):
- 07:30, `resident follow out`: three leavers followed from their door to 6 m outside, PASS 3 of 3, 13–14 pictures each (`C:/Devstuff/GameDev/temp/lane-doors-lobby`). Figure inside the glass, then coming out of the doors, then on the pavement.
- 17:30, `resident follow in`, current code, one run (400 s, `C:/Devstuff/GameDev/temp/lane-doors-1730`): count 0. Nobody drawn at the Key Lime door in five minutes, so no one walked to it, reached it, or was left over. Both `follow in` steps failed.
- Known limit (accepted by the coordinator): at 17:30 nobody walks back into the Key Lime lobby where the player can see it. The count of drawn residents at the door in five minutes is 0.
- Side of the door (`street -160.2 33.1 6`, `C:/Devstuff/GameDev/temp/lane-doors-side`): the run still stood 6 m out in front of the glass ("standing 6 m out"), and nobody was drawn at the door in five minutes. No picture series from the side was made.
- Knock at a house (`scripts/play/knock-probe.txt`, suburb b0_4.11): the prompt at 6.0 s, the answer "We're not buying anything." at 8.5 s on the first knock; the door stays shut (`C:/Devstuff/GameDev/temp/lane-doors-knock`).

Numbers for the current code: 81 tests in oc-people, 37 in oc-lives, 269 in oc-police. `tests/joined.rs` passes on the lane HEAD when the sources are touched before the build (see the report for the shared-target cause).
