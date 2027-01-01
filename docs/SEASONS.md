# Seasons

Owner's wish 21. Four seasons, seven game days each, so a year is 28 game days. A game day is 2880 real seconds (`oc-sky` `DAY_SECONDS`),
so a season lasts 5.6 real hours. Hidden behind `early()` until the owner has seen the pictures.

## What we have now (read before any change)

- **Clock.** `oc_contract::Clock { seconds, dt, day, hour }`. `oc-sky/src/look.rs` `tick` moves `hour` and counts `day`. A new game starts
  at hour 10 (`FIRST_HOUR`).
- **Sun.** `look::sun(hour)` is a fixed circle: up at 6, high at 12, down at 18, whatever the day. So daylight is always 12 hours. The
  dusk key is at 18 (`DUSK` in `look.rs`), and `baked_light()` is one fixed direction.
- **Weather.** `oc-sky/src/weather.rs`: a `Kind` (Clear, Cloudy, Overcast, Rain, Storm, Fog, Snow) with a `Rule` (level, how long it
  stays, what may follow with which weight). Seeded, so the same seed gives the same days at any frame rate.
- **Snow.** Settings `SNOWS = ["Off", "Rare", "Winter"]` (`oc-hud/src/settings.rs`, default index 1 = Rare). `oc-sky` `wants::Season` is
  `Mild` / `Rare` / `Winter`, the snow setting mapped onto the weather plan. A save with `snow` 0 has no snow.
- **Hunting.** `oc-hunting/src/kinds.rs` `GAME`: deer, boar, rabbit and others with `limit` (bag per day). `Hunt` in
  `oc-hunting/src/plugin.rs` holds the season state. Animals belong to others (`oc-animals`, `oc-beasts`, `oc-birds`), told via `Season`.
- **Sea.** `oc-water` holds the swell; the numbers are read in step 2, not yet measured here. No oc-missions test reads the sea, so the swell is not checked in a mission test. The autumn swell has not been tried in a boat mission beyond the play run of `boat-anchor.txt` with `OPENCITY_SEASON=Autumn` (it passed, no failed steps).
- **Beaches and crowds.** The street crowd is not changed by the seasons: `oc-people` `wanted()` is as before. The beach people are
  in `oc-citylife` (`places.rs` `beach()`: towels under the parasols, the volleyball game, the lifeguard, bathers, the walkers). The
  root writes `oc_citylife::plugin::BeachSeason` each frame from `oc_sky::season` (`beach_share`, `walkers_share`, `plain_walkers`);
  absent or summer is the usual beach. `places::slots` picks the spots that may be used:
  - towels and parasols: spring (half, a stable choice per spot and day) and summer; folded in autumn and winter;
  - the game and the lifeguard: spring and summer, the four players all or none;
  - bathers: summer only;
  - walkers: a stable share per spot and day, 0.6 in spring and autumn, 0.35 in winter, all in summer; in autumn and winter they
    wear their own clothes.
  Those who leave walk off by the way they already take; the parasols come down only when nobody is on them, out of sight.
- **Foliage.** The trees are `oc-city` `export::Tree` with colours from the city export; the tint shader is not found yet. Step 3 starts
  by finding where a tree's colour is set, and it must be a tint on what is there (no new textures or meshes per tree).
- **Early.** `src/systems.rs` `early()`: true in debug builds and when `OPENCITY_EARLY=1`. New plugins are added behind it.
- **Co-op.** `docs/COOP.md`: each client runs its own district; the host's clock is the one that counts.

## What each season changes

| | Spring (days 1–7) | Summer (8–14) | Autumn (15–21) | Winter (22–28) |
|---|---|---|---|---|
| Daylight (hours, sunrise–sunset) | 6.0–18.5 (12.5 h) | 4.5–19.5 (15 h) | 6.5–17.5 (11 h) | 7.5–16.5 (9 h) |
| Weather odds | showers: Rain 35%, Clear 30%, Cloudy 25%, Storm 5%, Fog 5% | Clear 55%, Cloudy 15%, Storm 15% (thunder), Rain 10%, Fog 5% | Overcast 30%, Storm 25%, Rain 20%, Cloudy 15%, Clear 10% | Overcast 30%, Clear 20%, Snow 20% (when snow is on), Fog 15%, Rain 15% |
| Trees (not palms) | light green, flowers | full green | yellow, orange, brown | bare, grey-brown |
| Palms | green all year (no change) | | | |
| Sea height (swell, scale of the existing value) | 1.0 | 0.8 (calm) | 1.4 (high) | 1.2 |
| Beaches: towels, game, bathers | towels half; game; no bathers | all | none | none |
| Beaches: walkers (share) | 0.6, light clothes | 1.0, light clothes | 0.6, own clothes | 0.35, own clothes |
| Animals | young deer, boar and birds (step 6) | | hunting season | |
| Lights | | | | Christmas strings on the shopping streets and squares: up on the last three winter days, bulbs lit from sunset to sunrise |

Numbers marked as "odds" are weights in the weather plan (`Rule.next`), not new weather.

## Rules that must hold

1. **One function.** `season(day, lock) -> Season` in one place (oc-contract or oc-sky). Everything else reads that. The lock is
   `Automatic`, `Spring`, `Summer`, `Autumn`, `Winter` in Settings.
2. **Co-op.** The season follows the host's clock. Nothing new over the wire but the lock, and only if it is needed.
3. **Gradual.** The season's values blend across the last day and the first day of the next season: a change over about one game day,
   never a jump. The blend is a smooth function of the hour and day.
4. **No new textures or meshes per tree.** A tint in a shader that is already there.
5. **Low must not get slower.** Frame time measured with the feature on and off, on Low and High.
6. **Old saves open as before.** A save with no season field is at Automatic. A player with `snow` on keeps snow.
7. **Snow stays a setting.** `SNOWS` keeps its three values. Snow only ever falls in winter, and `Off` means no snow in any season.
8. **English text** in code, docs and the Settings labels.
9. **Commercially safe assets only.** No new third-party assets.

## My choices

- The year is 28 game days; a season is 7 game days (the owner's numbers).
- Daylight is a stretched sun: sunrise and sunset move with the season, and the dusk key moves with sunset.
- The lock's default is Automatic; a save with no season is Automatic.
- Autumn has the high sea; summer is calm. The swell factors are multipliers on the value that exists now.
- Christmas strings are up on the last three winter days (game days 25, 26 and 27 of each 28-day year, counted from 0), and their bulbs are lit only from sunset to sunrise. Only the calendar sets this: a locked winter has them just on those days.
- Where the strings are: only the tiles of the `downtown` district (the shopping streets, from `graph.json`). The lamps of the other tiles stay plain, and the two squares are not strung (each is a whole town, not a plaza). A tile is the unit, so a downtown tile also strings the lamps of any midrise street inside it. Across the street, each lamp joins the opposite lamp that faces it, 5 to 30 m away; the lamps without one join their nearest lamp on the same side, within 28 m. The strings are cut into chunks of about 32 m, by the midpoint of each pair. A bulb about every 1.25 m, five colours in turn (warm white, red, green, blue, amber); the wire is near-black so it reads against the day sky, and the unlit bulbs are about 55% of their colour so they still show by day.
- The strings hang all day on those days (dull bulbs). Each string has its own box. A chunk's wire goes up or down only while no string box in it touches the camera's real frustum (checked at the box corners and centre when the player stands inside a box), so a string in the picture never changes. The bulb of the nearest string is lit at dusk and at night, slightly larger than the dull bulbs so a lit string never looks dull beside a lit one. Its lit bulbs show only while their own chunk is hung, and only from sunset to sunrise, as the street lamps do.
- Everything goes straight to the calendar when nobody can see the town: on the first frame, when the camera jumps more than 40 m (a teleport, a bed, a load), and when the strings were just made. A black screen that comes with no jump is not caught.
- Strings cast no shadows and are not drawn past 150 m.
- Two meshes per chunk: the strung wire with dull bulbs, and the lit bulbs in the glow paint. The downtown tiles add 204 chunks, 408 meshes and 6,130 bulbs (log line `christmas strings:`). Before the change to downtown tiles only, the whole city added 852 meshes and 13,008 bulbs. Plays: `strings near` in `christmas-shops` and `christmas-square` asserts that the string nearest the player is hung (by day); `strings near lit` also asserts it is lit (at night). The day is set before the player is placed. The debug variable `OPENCITY_CHRISTMAS=0` leaves them out, for the comparison pictures and frame times.
- Two Christmas trees stand on open places where people walk (`src/christmas_tree.rs`, `PLACES`): the Wren plaza of the main town at (72.97, 90.79), the `plaza-centre` walk anchor, and a corner of Harrow Point at (2606, 348) beside the pavement at its south-east end. Harrow Point has no park or plaza in the city data, so that corner is a choice: the only open ground it has that is within reach of the pavement. Each tree is nine metres, with 12 bulbs on each tier and a star; the star is full gold by day (it was a dull brown before) and lit at night. A place is accepted only by `refusal`: 3 m clear of every lane and parking bay, off the pavement and crossing lines, 10 m from any junction, 4 m from buildings and anything standing, and within 10 m of the pavement or on a walk anchor. Tests check both places, and that the two old square centres (0, 0) and (2304, 0) are refused as road junctions.
- A tree does not go up while a person or a car (a `Body`) stands within 3 m of its footprint: it waits and is tried again each frame (`systems::christmas_lights`, `christmas_tree::crowded`). Its solids go into the town only while it is up.
- Checked in plays (`OPENCITY_EARLY=1 OPENCITY_SEASON=Winter`, release build, all started by hand, see each script's first lines):
  - `christmas-wait.txt` (day 24 not hung, day 25 and 28 while looking at the tree, then turned away and back): no tree while the player looks on day 24, the tree stays on day 25 and 28 while the player looks, and is gone after the season ends.
  - `christmas-trunk-walk.txt`: the `bump` step walks straight at the trunk from 10 m; it passes when the walker has stopped within 2.5 m of the trunk centre and never came within half a metre. Result: stopped at 1.74 m, held.
  - `car-tree.txt` (30 km/h) and `car-tree-60.txt` (60 km/h): a car set down on the paving 25 m north of the trunk (`bring 72.97 65.79 0`), driven straight at it by the `hit` step. The step fails if the car's middle passes the trunk centre or it never gets within 6 m, and passes when it has stopped there. Result at both speeds: the car stopped against the lower tier at 3.43 m from the centre, at rest, never passed the trunk. At 30 km/h it was at 8.4 m/s when it reached 5.6 m; at 60 km/h it was at only about 11.7 m/s at 13 m out, so the car never reached the target speed. The driver (the player) stayed at 100 health in both runs. The car was stolen (`steal parked`) and the police were kept away with `unseen` and `stars 0`; this is not an own car, so the "no police" part is a workaround, not a fix.
  - `christmas-harrow.txt`: from the open side (west), 15 m off, looking east: the tree stands on open paving, the building edge is to its side, and nothing of the tree is inside the wall. Day and night pictures checked; the player is the camera, so the player stands 15 m away, not beside the tree.
  - `christmas-tree.txt`: day 40 m and 10 m, dusk at hour 16 (a real dusk), night, and the gold star by day.
- Frame time (`frames-q0.txt`, `frames-q2.txt`, `q.py --alone`, same spot, night, A/B/A/B): Low median 4.87 / 4.92 / 5.40 / 4.89 ms (strings on, off, on, off, the two on runs 4.87 and 5.40); High median 5.18 / 5.19 / 5.23 / 5.26 ms. Low's on/off difference is within run-to-run noise (about 0.2 ms on average, limit 0.3 ms); High shows no difference.
- Not yet: lit garlands over shop fronts (dropped).
- Snow odds apply only when Settings `Snow` is on (`Rare` or `Winter`); with `Off` winter has no snow at all.
- Hunting season is autumn only, days 15–21; the existing `GAME` list stays as it is.
- Young animals are spring only, days 1–7.

## Order of work

1. The `season()` function, the lock in Settings (`Automatic` plus four), daylight (the stretched sun). Tests for the day-to-season map, the
   blend, the lock, and that a save with no season is Automatic.
2. Weather and sea: the weather odds per season and the sea factors. Tests for the odds and the sea.
3. Leaves, grass and flowers: the tint on trees (not palms) and grass, flowers in spring. Frame time measured.
4. Beaches and clothes: crowd size per season and summer clothes on people.
5. Christmas lights and snow.
6. Young animals and the hunting season.

Each step is one commit. Each has tests for its rules and muted plays with pictures of the same street, park and beach in all four
seasons, looked at before the report.

## What costs frame time

- The season function and the daylight are a few floats a frame: nothing.
- Weather odds change only when a new weather kind is picked: nothing per frame.
- Leaves and grass: a shader tint per frame, with a measured cost on Low.
- Beaches: crowd size changes people counts, which costs the same as the existing crowd setting.
- Snow and lights: the existing snow system and lamps; the lights add lamp count only in winter.
