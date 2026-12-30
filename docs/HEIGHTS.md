# Heights audit: where the code assumes height 0 or treats stacked places as one

This lists what the traffic, police, people and core code do with height today, and what goes wrong on a slope or under a bridge. Line numbers are from branch `lane/slopes` at the time of writing.

"Fixed" means the branch changes it. "Open" means it still assumes flat ground or plan-only places. Flat towns are unchanged by design: every check below either compares against a road height that is 0 in a flat town, or is a level filter that never excludes anything when all heights are 0.

## Model in use after this branch

- A graph node may carry `y` in `graph.json` (missing means 0). A lane's height at a point is `Path::height(s)`; `Path::grade(s)` is rise over run, positive uphill.
- A car has `y` (its road height) and `pitch` (`atan(grade)`). Cars are on the same level when their heights differ by at most `LEVEL = 2.5` m (`street.rs`).
- `Graph::road_height(at, y, reach)` returns the height of the lane nearest `at` whose height is closest to `y`, or 0 if no lane is within reach.
- `road_floor(road, ground)` (`plugin.rs`) puts a body on the road when there is one, and on the ground beside it otherwise.

## Traffic (`crates/oc-traffic`)

| Where | What assumes flat ground or one level | On a slope | Under or over a bridge | State |
|---|---|---|---|---|
| `plugin.rs` `see()` ~452 | A body is a vehicle to skip if `body.at.y > OVERHEAD` (3 m) | A car on an uphill road is skipped as "overhead" | A car on a bridge is seen as on the road below | Fixed: compares against `road_height` |
| `plugin.rs` `see()` ~501 | `Thing` gets `y: body.at.y` | Thing had no height | Things on a bridge sat in the road's plan | Fixed: `Thing.y` used by `span`, `comes`, `free_at` |
| `plugin.rs` `junk()` ~401 | Ground beside a dropped object is sampled at 0 | Rubbish on a slope lands at the wrong height | Object on a bridge lands on the road below | Fixed: `road_floor` with `road_height` |
| `plugin.rs` `make()` ~1372 | Spawned car takes ground at 1 m, 0 reach | Spawn at the bottom of a hill | Spawn on a bridge takes the road below | Fixed: `make(..., road)` |
| `plugin.rs` `place()` ~1452–1463 | Lot branch climbs the kerb with `ground` only | A parked car on a slope is placed on the flat ground under the kerb | Parked car on a bridge deck may be placed on the water | Open for lots (see below); road branch fixed |
| `plugin.rs` `honked()` ~274 | Horn position uses the honker's own height | Horn from a car on a hill points at the wrong road | A honker on a bridge honks at the road below | Fixed: uses `road_height` |
| `plugin.rs` ~479 | `dead && person && body.at.y > 0.1` skips bodies above the ground | A dead person on a bridge deck is not removed | Same | Open: needs the road height, not `0.1` |
| `plugin.rs` ~494 | `on_road: !person \|\| body.at.y < 0.1` | A person on a slope or bridge is not "on road" | Same | Open |
| `plugin.rs` ~503 | Standing-person check `body.at.y > 0.1` | Same | Same | Open |
| `plugin.rs` ~567/571 | Sets `a.y = body.at.y` for an actor | Fine on the body's own height | Fine | No change needed |
| `plugin.rs` ~916 | `rect_contact(..., body.at.y + 0.35, body.at.y + 1.4)` | Band is relative to the body, fine on slopes | A body on a bridge checks walls at its own height | No change needed |
| `plugin.rs` ~1253–1261, ~1390–1397 | Sight eye at fixed `1.2` and `1.5` m, eye from `view.eye` | Eye is fixed at world height, so sight on a hill is off by the slope height | Eye under a bridge sees the bridge deck at a fixed height | Open: should be relative to the viewer's road height |
| `plugin.rs` ~1692–1693 | Ground at `body.at.y + 0.5`, flags a body more than 1 m above ground as flying | A car going over a hill crest can be "flying" | A car on a bridge is "flying" | Open |
| `plugin.rs` ~1502 | Thief keeps `body.at.y` | Fine | Fine | No change needed |
| `street.rs` `span()` ~689 | Route edges are skipped when `path.height(s)` differs by more than `LEVEL` | Fixed | Fixed: bridge and road are separate | Fixed |
| `street.rs` `in_way` / `clear_of_things` | Same level rule through `span` | Fixed | Fixed | Fixed |
| `street.rs` `add()` / `free_at()` / `comes()` ~1508–1527 | Cars: same level; things: same level only in `free_at`/`comes` | Fixed | Fixed | Fixed |
| `street.rs` `meets()` ~1693 | Skips bodies with `\|y - c.y\| > LEVEL` | Fixed | Fixed | Fixed |
| `street.rs` `siren_near()` ~1773 | Level check added | Fixed | Fixed | Fixed |
| `street.rs` `before()` ~507 | Takes road height, keeps cars within `LEVEL` | Fixed | Fixed | Fixed |
| `street.rs` `advance()` | Uphill speed loss `CLIMB * grade` | Fixed | Not applicable | Fixed |
| `street.rs` `pose()` / `set_height()` | y and pitch set from the lane each step | Fixed | Fixed | Fixed |
| `street.rs` `go_round()` ~1538 | U-turn keeps the height it started at | A U-turn on a slope may leave the car at the wrong height; `set_height` runs at the end, so the path is followed | Same | Partly fixed: `set_height(i)` at end; the turn itself is planar |
| `street.rs` `stands_past` / `stand_off` ~1072, ~1086 | Gap uses plan distance only | A car on a bridge may brake for a car on the road below | Same | Open: needs the level filter |
| `street.rs` `populate()` ~2550 | Spawns cars in a planar disc around `near` | A car may spawn on the road below a bridge with no bridge car | Same | Open |
| `street.rs` `surplus()` ~2729 / `thin()` ~2739 | Despawn by plan distance | Removes a car on another level at the same plan spot | Same | Open |
| `street.rs` `put()` ~2647 | Re-entry from a plan point | Puts a car on the wrong level at a crossing | Same | Open: `put` takes no height |
| `graph.rs` `nearest()` ~593 | Nearest lane is planar | A point on a bridge snaps to the road below | Same | Open |
| `graph.rs` `before()` ~507 | Level-aware now | Fixed | Fixed | Fixed |
| `graph.rs` `road_height()` ~577 | New | Fixed | Fixed | Fixed |
| `spells.rs` `somebody_there` | Uses `t.y` | Fixed | Fixed | Fixed |
| `lot.rs` car park | Parking lot in the plan; entry at height 0 | A lot on a slope is entered at the lot's height | A lot under a bridge would be drawn at the lot's height | Open |

## Police (`crates/oc-police`)

| Where | What assumes flat ground | On a slope | Under or over a bridge | State |
|---|---|---|---|---|
| `nav.rs:26` | Direction `Vec3::new(way.x, 0.0, way.y)`: horizontal only | Steering is planar; the car follows its road's height through `roll`, so the route still climbs | Ray test at `from + Y*h` uses fixed heights `h` and passes under a bridge | Open for nav; driving is fixed |
| `nav.rs:57` | `search.from.y` used as the height for every corner | Corners on a slope are checked at the start height | Corners on a bridge are checked at the start height | Open |
| `nav.rs:132`–`194` | Test scene at height 0 | No slope test | No bridge test | Open |
| `chase.rs:316` | `suspect.at.y += going * dt`: this is the planar `Vec2` `.y` (z), not height | Not a height bug | Not a height bug | No change needed; the name is misleading |
| `roads.rs` | Road network was planar | A patrol car now follows the lane's height and grade (`Path::raised`, `road_at`) | `road_at` picks the lane on the car's own level (within `LEVEL`), so a bridge and the road beneath stay apart | Fixed |
| `units.rs` `roll` | Patrol speed ignored slopes | Uphill loses acceleration (`climbed`, `CLIMB`); `Pitch` is set to `atan(grade)` | Patrol on a bridge keeps the deck height | Fixed |
| `officers.rs` `reach_distance` | Reach was planar | A deck above the officer is out of reach from below (`planar.hypot(up)` when more than 3 m apart) | Same | Fixed |
| `walks.rs:513` | Officer feet at `world.ground(p, 1.0, 0.0)` | An officer on a slope is placed at the ground beside the walk | An officer on a bridge walk is placed at the ground below | Open: walks are planar and the shared test town has no walk section |
| `plugin.rs:818` | Helicopter `flies` uses ground at `at.y + 0.5`, margin 0 | Fine for flying | Fine | No change needed |
| `plugin.rs:840` | Deep-water test uses `ground` at `at.y + 0.6` | Fine | A bridge over water: the deep test uses ground under the deck | Open for bridges (the test town has a water bridge; police code does not read it yet) |
| `heli.rs` | Altitude already exists | Fine | Fine | No change needed |

## People (`crates/oc-people`)

| Where | What assumes flat ground | On a slope | Under or over a bridge | State |
|---|---|---|---|---|
| `streets.rs:40` `Link`, links built at `:301`–`305` | Pavement links are planar; the reverse link copies the same plan points | A pedestrian on a slope walks the flat pavement | A pedestrian on the bridge deck is linked to the pavement below | Open |
| `streets.rs:316` `on_road` | Plan rectangle test | Same | Same | Open |
| `streets.rs:332` `stage` | Nearest link is chosen in plan (`dist < 16`); takes `y` only for the start | Same | Snaps to the road below | Open |
| `plugin.rs:249` | `off_road && body.at.y < 3.0` filters people near the player | Fine on a slope | A person on a bridge at 6 m is dropped from the crowd | Open: should be relative to the road height |
| `plugin.rs:652` | `ground(at, hero.y + 1.0, 0.0)` | Hero height used for the ground search | Hero on a bridge pulls the ground from the road below | Open |
| `plugin.rs:830` | Impact check `e.to.y < at.y + 6.0` treats height difference as "into the sky" | A hill crest changes what counts as a fall | A drop from a bridge is read as a fall onto the road | Open |
| `population.rs:221`, `227`, `276` | `ground(at, 1.0, 0.0)` for spawn | Spawn at the ground beside the road | Spawns under a bridge get the road's height | Open |
| `thief.rs:253` | `ground(at, 1.0, 0.0)` | Same as above | Same | Open |
| `crowd.rs:595` | Sight eye at `m.y + 1.15` from each person's own height | Fine: each person uses its own height | Fine | Checked; no change needed |

## Core (`src/`)

| Where | What assumes flat ground | On a slope | Under or over a bridge | State |
|---|---|---|---|---|
| `core.rs:133`–`135` | Person's feet from `land.ground(flat(at), at.y + 0.6, 0.1)` | A person on a bridge is placed on the water or road | Same | Open |
| `core.rs:205` | `town.solids.ground(flat(m.at), m.at.y + 0.6, 0.0)` | Uses the body's own height as the reach; fine on a slope | Fine | Checked; no change needed |
| `core.rs:280`–`294` | Car and person checks at plan points (`at.y` used as the height band) | Same as the people and police items | Same | Open |
| `core.rs:366` | Parking slot at `solids.ground(p, 0.5, 0.0)` | Slot on a slope gets the ground at its own spot | Slot under a bridge | Open |
| `car.rs:506` | Player car height `world.ground(p, position.y + CLEARANCE + 0.25, 0.0)` | Car's ground is taken from the body's own height | A car under a bridge may pick the deck above as ground | Open |
| `player.rs:349`, `359` | Player ground search with reach `0.14` and `min(position.y)` | Walking up a slope: a short reach can miss the slope | A player on a bridge may fall to the road below | Open |
| `doors.rs:253` | `land.ground(p, from.y + 0.6, 0.1)` | Door on a slope uses its own height | Door on a bridge uses the deck | Checked; looks fine |
| `citymesh.rs` | Road mesh height not checked in this lane | Unknown: a sloping road may be drawn flat | Unknown | Open: must confirm before any drawing change |
| `oc-contract` `Body` (`lib.rs:492`) | No pitch field | Car is drawn flat | Same | Open: see "Drawing pitch" |

## Drawing pitch

`Pitch` (`crates/oc-contract/src/lib.rs`) is an optional component: nose-up angle in radians, uphill positive. A body without it is drawn level, exactly as before, so flat towns draw the same. `place_transforms` (`src/core.rs`) applies it through `Pitch::rotation(yaw, pitch)`; with no pitch that is the plain yaw rotation. Traffic (`place()`) sets it from the car's `pitch`; police (`units::roll`) sets it to `atan(grade)`. Car spawns insert `Pitch::default()`. No existing body needed a new field, so the 36 call sites are unchanged.

Tests: `Pitch::rotation` gives the plain yaw rotation at zero pitch and tilts the nose up on a slope, with the horizontal heading kept (`oc-contract` `pitch_tests`).

## Citymesh (`src/citymesh.rs`), not changed

Static boxes are placed with `Quat::from_rotation_y(b.yaw) * Quat::from_rotation_x(b.pitch)` (~lines 143 and 589), so boxes can already be tilted. Road meshes are not: a road is drawn at plan height, so on a slope the road surface sits at the height of its plan point, not along the lane's height.

To draw a sloping road, citymesh needs:
1. Road vertices with `y` from the lane (`Path::height(s)`), and the grade for the normal, instead of a flat strip.
2. The same heights for kerbs, lane markings and the pavement, or they float or sink on the slope.
3. Bridge decks drawn at their own height (`bridge` ring y 6 in the shared test town), with the road beneath drawn at 0, and no mesh joining the two.
4. Nothing else in the simulation changes: the heights are already in `graph.json`.

## Pedestrians (`crates/oc-people`), not changed

Left alone: `lane/lives` and `lane/coop-join` are changing `oc-people`. What (c) needs, in order:
1. Heights on walk nodes in `graph.json` (the walk links are currently planar).
2. `Link` (`streets.rs:40`) carries a height per end; `stage` and `nearest` (`streets.rs:332`, `:362`) choose the link by level, not plan distance alone.
3. `mind.y` (`plugin.rs` ~415) is fixed at spawn; it has to follow the link's height.
4. `on_road` (`streets.rs:316`), `plugin.rs:249` (`off_road && body.at.y < 3.0`) and `plugin.rs:830` (`e.to.y < at.y + 6.0`) compare heights against fixed values; they need the road height.
5. Avoidance and crowd checks are planar; they need the same level filter as traffic (`LEVEL`).
6. A test that a pedestrian crosses the water bridge at 6 m, and a flat-town hash proof as for traffic.

## Not done in this lane

- Officers on foot: `walks.rs:513` still places feet at the ground, not the walk's height; no walk section in the shared test town.
- Lots: `plugin.rs` `place()` lot branch (kerb climb uses `ground` only) and `lot.rs` car park entry.
- Police navigation: `nav.rs` steers in plan and its ray test uses fixed heights; no bridge route test.
- Pedestrians: see the section above.
- `plugin.rs` ~479, ~494, ~503 (person and dead-body height thresholds) and ~1253–1397 (sight eye heights).
- `street.rs` `populate`, `surplus`, `thin`, `put`, `stands_past`, `stand_off` and `graph.rs` `nearest`: plan-only.
- Water bridge in the test town: only the `road_floor` unit test and the traffic bridge test cover it.
