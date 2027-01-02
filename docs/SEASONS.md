# Seasons

Owner's wish 21. Four seasons, seven game days each, so a year is 28 game days. A game day is 2880 real seconds (`oc-sky` `DAY_SECONDS`),
so a season lasts 5.6 real hours. In the released game (0.5.90) the seasons are on in every build; the owner has approved them.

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
    wear their own clothes. This share is for the beach only. The people on ordinary streets are not season-dependent (the
    `oc-people` rules are as before), so the street crowd is the same all year.
  Those who leave walk off by the way they already take; the parasols come down only when nobody is on them, out of sight.
- **Foliage.** The trees are `oc-city` `export::Tree` with colours from the city export; the tint shader is not found yet. Step 3 starts
  by finding where a tree's colour is set, and it must be a tint on what is there (no new textures or meshes per tree).
- **Early.** `src/systems.rs` `early()`: true in debug builds and when `OPENCITY_EARLY=1`. Everything not yet released is added behind it. The seasons are not (see "Released" below).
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
- Hunting season is autumn only (plan below); the existing `GAME` list stays as it is.
- Young animals are spring only (plan below).

## Plan: hunting season and young animals (not built)

Day numbers in the code count from 0 (`season_of_day(0)` is spring). In this plan "day 15" means index 14, so the
autumn days are indices 14 to 20, and spring is indices 0 to 6. The earlier "days 15–21" and "days 1–7" were the player's
1-based numbers; the code will use the index.

Hunting season (calendar):
- Which animals: deer, boar and rabbit, the three kinds of `GAME` (`crates/oc-hunting/src/kinds.rs`) that have a bag limit
  and are not owned. Alligator is left on its own law for now, because the city has little water for it; the owner decides.
- Which days: autumn only, indices 14 to 20. Outside them `Hunt::season` (`crates/oc-hunting/src/hunt.rs:164`) returns nothing,
  so a shot is refused as closed. Licence (`law.licensed`) stays as it is and is checked first.
- Where the law lives: `hunt.rs` reads the day from `See::now()`. The calendar is one more input to `licensed` (the season
  check), so the existing bag counts and the licence fee do not change.
- What the player is told: the line "Open season: deer, boar, rabbit" (or "Closed") on the hunting board (`Hunt::board`,
  `hunt.rs:472`), and one message on the first day of each season. A refused shot says "Closed season" in the same words.
- Checks when built: a test for each day index (13, 14, 20, 21), a play on day 14 and day 21 with the board read out.

Young animals (calendar, spring only):
- Which animals: young deer, piglets (boar) and rabbits. Birds are left out of this plan: `oc-birds` already has birds with
  young (`crates/oc-birds/src/water.rs:72`) and needs its own look.
- Which days: spring only, indices 0 to 6. A young animal is spawned at about 0.5 scale, given a `young` flag, and is not
  a target: `Hunt::season` never lists it, and a shot at one is refused with "Too young to shoot".
- Where it lives: the spawn code in `oc-wildlife` (`plugin.rs`, around the `hunted` function at line 242) gets a
  `young` flag from the calendar; `oc-animals`, `oc-beasts` and `oc-birds` only read the scale. Young animals are
  removed at the start of summer (index 7), so nothing is left behind.
- What the player is told: nothing on screen beyond the small size, plus the hunting board line "Young about: do not shoot"
  in spring.
- Frame time: a few extra small bodies in spring; to be measured on Low when built (the limit is 0.3 ms).
- Checks when built: a test for the spring and summer boundary, and a play at day 0 and day 7 of the year.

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

## Status, 1 January (audit against the order of work and the rules)

Pictures: `seasons-sheet` (four seasons, three places, 13:00, clear weather, all twelve looked at; the sheet is at
`temp/seasons-sheet.png`, the old one at `temp/seasons-sheet-1.png`). The park in it is now `park -74 -78` (a 60 by 32 m lawn with
ordinary trees and benches, `scripts/play/seasons-park.txt`), not the zoo. Street trees from 5 and 20 m, and the far trees along the street, in winter and spring:
`scripts/play/seasons-twigs.txt`; the cold beach for longer: `scripts/play/seasons-beach.txt`. Settings picture: `seasons-settings` (Reading and comfort page, seasons on).

Order of work:

| Step | Done and seen | Done, not seen | Missing (size) |
|---|---|---|---|
| 1 `season()`, lock, daylight | function, lock, stretched sun; tests; a switch-on or lock change fades the sun, leaves, blossom, grass and swell over 8 s (`season::Ease`, tests in `season.rs`) | daylight values (not in the pictures) | the beach crowd (`BeachSeason`) and the Christmas strings still change at once on a lock change (small); the leaf and bare crowns cross-fade by dither over the same 8 s (a dither, no blend) |
| 2 weather and sea | | odds tests; sea swell in systems and water plugin | (snow-in-summer bug fixed, below) |
| 3 leaves, grass | autumn orange; winter crowns are bare trees: limbs (tapered prisms, 5 from the trunk, each with 2 branches) and crossed twig cards at the ends (`citymesh::bare_crown`, `look::Builder::limb`, codes `WINTER`, `TWIG`, `TWIG_FAR`); spring: about one tree in four carries pale pink and white blossom (`CHERRY`), in clusters of single texels and 2x2, about a fifth of the crown; the meadow has small yellow and white flowers in patches; winter grass is greyer (park) | spring and summer tints are close in the street; the winter crowns were looked at from 8, 25 and 60 m (and at the sky) and the whole street and park sheet; the flicker check of the twig cards (two frames 1 cm apart) shows only scattered speckles on the crowns, the walkers and the player move most | the far winter LOD keeps limbs and 2 cards; the player seen through a van's open boot is dithered by the existing see-through fade (it shows in spring too) |
| 4 beaches and clothes | spring and summer: umbrellas, towels, people; autumn and winter: no umbrellas, no towels, no swimmers; the walkers wear a dark jacket and cap (`places::dressed`, `Wear::Work`), runners keep running | summer clothes | autumn and winter beach is thin: in 40 s of play one walker came into view (by design the cold beach has only the walkers; the walker share in autumn is 0.6, so 3 of 4 walking spots are used). Not fixed: a share of 1.0 in autumn would give more people; the owner decides |
| 5 Christmas | strings and trees, reported earlier | | garlands dropped |
| 6 young animals, hunting season | plan written (below, not built) | | missing (large): hunting still uses its own law (`crates/oc-hunting/src/hunt.rs`), not the calendar; no young-animal code |

The nine rules:

1. One function: done (`oc-sky/src/season.rs`).
2. Co-op: missing, see the list below.
3. Gradual: done for the sky, leaves, grass, blossom, sun, swell and the bare crowns (8 s fade on a switch-on or a lock change, `season::Ease`; the crowns cross-fade by dither). Not yet for the beach crowd and the Christmas strings, which still change at once on a lock change.
   The winter halftone (fixed): a settled winter had `bare` 0.8 (left over from when it meant holes in the crown). The shader
   keeps a leaf texel where its dither threshold is at least `bare`, and a wood texel where it is below, so at 0.8 one leaf texel in
   five stayed for ever (the dots on every winter crown) and one wood texel in five was cut (holes in limbs and twigs). Winter is 1.0
   now, and `Dress::lerp` lands on the end value exactly, so a settled crown is 0 or 1. The leaf crowns are hidden at 1 (they were drawn
   all winter before, for nothing). The thresholds are `(v + 0.5) / 16` with `v` from 0 to 15, so the largest is 0.97.
4. No new textures or meshes per tree: done.
5. Low not slower: done. Street, Low, `q.py --alone`, A/B/A/B: on medians 6.47 and 5.94 ms, off 5.97 and 6.36 ms; mean of medians
   6.21 against 6.17 ms, difference within the run spread (about 0.5 ms), limit 0.3 ms.
   After the bare-crown, cherry and flower changes (same script, `scripts/play/seasons-frames-q0.txt`, release build, `q.py --alone`,
   A/B/A/B, street Low): on medians 5.48 and 5.51 ms, off 5.30 and 5.48 ms; mean of medians 5.50 against 5.39 ms. The difference
   (about 0.1 ms) is inside the run spread (the worst frames vary from 0 to 30 ms between runs). Low is not measurably slower; limit 0.3 ms.
   Winter against summer, the same street on Low (`q.py --alone`, A, B; release build): winter medians 5.15 and 5.04 ms, summer 5.14 and 5.08 ms;
   mean of medians 5.29 against 5.25 ms. In winter the leaf crowns are hidden, and the bare ones are drawn, so winter is no slower than summer;
   the difference is inside the run spread, so it is not measurably faster either.
   The twig cards are centred 60% of the way out along their own limb (not on the tip), so they sit on the wood; the cards moved, the triangle counts did not.
   Triangles per tree shape (`citymesh::thin_tree`, `thin_bare`, tests in `citymesh.rs`): the leaf crown has 126 (round, three
   lanterns of 3 bands of 12 plus a cap of 6) and 54 (slim, three steps of one band of 12 plus a cap of 6). The bare crown has 138
   for both shapes (5 limbs of 6, 10 branches of 6, and 6 crossed cards of 8, each card drawn both ways because the material culls
   back faces); the far winter level drops the four far cards and keeps 106. So round near is +12 triangles (+10%), far is under the
   leaf crown, and the slim shape is 2.6 times its leaf crown (138 against 54) for the same 10 branch segments.
6. Old saves open as before: done. `Settings` is `serde(default)`, so `season` is 0 (Automatic) and `snow` is kept. Test:
   `an_old_save_on_day_40_falls_into_summer_without_a_weather_jump_or_snow_change` (`crates/oc-sky/src/tests.rs`).
7. Snow stays a setting: done, and snow is now winter-only with the seasons on (below).
8. English text: done.
9. Commercially safe assets: no new third-party assets.

What the day-40 test shows: an old save on day 40 with the seasons off and the weather running (snow set to Rare) opens in summer.
The running weather is not changed when the seasons come on, the Snow setting keeps its value (Rare), and the summer odds apply
from the next pick. The test runs four seeds.

Bug found by that test and fixed: with the seasons on, rain could turn to snow in summer (the freezing step `frozen` ran for every
season, on luck and on snow that still lay on the ground). Now, with the seasons on, the freezing runs only in winter
(`crates/oc-sky/src/weather.rs`, `tick`). With the seasons off nothing changes.

New game: it starts on day 0, which is spring day 1 (`src/join/saves.rs`, `season_of_day(0) = Spring`).

Settings page: Season and Snow now sit together on Reading and comfort (`crates/oc-hud/src/pages.rs`). Their help lines show
only when the row is highlighted; the picture has Text size highlighted, so the Snow and Season help lines are not in it.

### Co-op: what a guest gets from the host (read only, `oc-net` not changed)

Carried (`crates/oc-net/src/protocol.rs`, `SharedState`, sent once a second and at once on a change; the guest takes it in
`crates/oc-net/src/deeds/shared.rs`, `follow`, lines 125 to 152):
- the clock: `clock` (`protocol.rs:243`), `day` (`:244`), `hour` (`:245`). The day gives the calendar season on the guest, so the
  season follows the host's clock;
- the weather numbers: `weather` (`:247`), nine values: rain, fog, cloud, wet, wind x and z, snow, cover, cold.

Missing:
- the host's season lock (`Settings.season`, `crates/oc-hud/src/settings.rs:126`): a guest on Automatic follows the calendar, but a
  host who locked a season gets different sun, leaves and swell on the guest's screen. Needs one more field in `SharedState`
  (as `docs/COOP.md` line 80 says);
- the weather's kind and its seed (`Skies::new(seed)`, `crates/oc-sky/src/weather.rs`): the guest copies the numbers only and picks its
  own next weather from its own lock and Snow setting. Snow setting is per player (`settings.rs`, `snow`);
- the host's Snow setting, for the same reason.

Not tested between two machines: this is from the code only. The full co-op suite runs on Lenovo.

## Released (0.5.90): how the seasons and the other settings go together

- The seasons are on in every build, with no `OPENCITY_EARLY` needed: the crowns, grass, sea swell, beach crowd, day length, Christmas
  strings and the Season setting. `tests/as_released.rs` checks that they are on and that a new game starts in spring.
- A new game starts on day 0, which is spring. An old save keeps its day, so it lands in whatever season that day is (day 40 is summer).
- **Season** (`Settings.season`, `SEASONS`): Automatic follows the calendar; a locked season only changes the look and the odds of
  the weather. It does not move the day. It is each player's own setting.
- **Snow** (`Settings.snow`, `SNOWS`): Snow falls only in winter, and only when Snow is `Rare` or `Winter`. With Snow `Off`, no season
  has snow. A locked Winter with Snow `Off` has no snow, and a locked Summer with Snow `Winter` has none either, because a summer never
  freezes.
- **Co-op.** The day is the host's, so both players see the same calendar season when Season is Automatic. A locked season is each
  player's own setting, so a guest with a locked season does not see the host's season. Following the host's lock needs a change in
  `oc-net` (not yet made).
- **Checked as released (0.5.90, no `OPENCITY_EARLY`).** Sheets for all four seasons at street, park and beach all passed their plays.
  Frame time on Low, street, release build, medians: winter 5.27 and 5.22 ms, summer 5.16 and 5.47 ms. Winter is not slower than
  summer (limit 0.3 ms).
