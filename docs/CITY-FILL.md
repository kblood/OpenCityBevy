# What stands on the empty blocks

The city export has a slab for every block and too little on it. `crates/oc-city/src/fill.rs` puts 199 pieces of ground there when the city
is read, as boxes, flats, trees, lamps and benches like those of the export. So whatever reads the city knows them without a word about
them: walls, sight, shots, ways, cover, birds, the map, the chunks and their level of detail. There are no new roads.

`crates/oc-city/src/lots.txt` says what lies where: kind, middle, width along the front, depth, which way it looks, and how far it is to the
pavement when a car can go straight in. What stands on a piece follows from its line alone: the same line always gives the same things, a
different place gives different ones. Nothing is saved.

| Kind | Pieces | What is there |
|---|---|---|
| `cars`, `cars2` | 37 | Car parks with marked bays (2.5 by 5.0 m, with room for the 5.6 m of the longest cars) along one lane or two. 457 of the 1,020 bays are in `assets/economy/parking.txt`, so cars stand in them |
| `yard`, `lorries` | 33 | Storage yards behind fences, with containers, pallets and pipes; trailers |
| `park`, `grove`, `play`, `garden`, `plots` | 68 | Paths, trees, benches and lamps; groves; playgrounds; gardens; allotments with sheds |
| `tennis`, `five`, `court2`, `hoops` | 24 | Courts with lines, nets, goals and fences of the real sizes |
| `lockups`, `works` | 28 | Rows of lock-ups and workshops |
| `shop`, `site` | 9 | Corner shops without fuel; building sites |

Two pieces of a kind are never next to each other: at least 29 m apart, and usually much more. A test holds that.

## Who asks for free ground

The pieces were laid clear of all these. The tests that hold it are in `src/join/fill.rs`, the crates' own tests read the same filled city.

**Fixed places**: the goals of missions and quests and everything else with a place in `assets/missions` and `assets/scenes`; the export's
named places; shops, garages, homes, the dealer, the tow lot and the paint shop (`oc-economy`); hideouts, the ways into them, the drives of
their cars, corners and buyers (`oc-hideouts`); crickets, courses and ramps with their run and their landing (`oc-finds`); stops and their
queues, tram, ferry and depot (`oc-transit`); games (`oc-leisure`); the city life's places (`oc-citylife`); the people with errands
(`oc-errands`); owners at the shore and cash machines (`oc-encounters`, `oc-cash`); bicycle stands (`oc-cycling`); filling stations
(`oc-fuel`); the shelter (`oc-animals`); the airfield and pads (`oc-air`); farm, stables, zoo, rangers, country and depot; all parking places.

**Searches at run time**, which want open ground somewhere near:

| System | What it looks for |
|---|---|
| `oc-animals`, `oc-birds`, `oc-wildlife`, `oc-hunting`, `oc-gators` | Lawns, trees, roofs and dry spots where animals live |
| `oc-army` | Open ground for a landing, cover, the ways of a squad, road blocks |
| `oc-police` | Ways on foot and by car, parking, landing, perches, cover, strips and road blocks |
| `oc-rescue` | Ways, parking, strips |
| `oc-combat` | Where a grenade can be thrown |
| `oc-economy` | Which parking places are free; where a car is put down |
| `oc-missions` | A free step beside a goal, on foot and by car; fares, emergencies, the valet |
| `oc-errands`, `oc-encounters` | A free pavement or kerb |
| `oc-people`, `oc-traffic`, `oc-cycling` | Pavements, crossings, lanes |
| `src/watch.rs`, `src/core.rs`, `src/play/story.rs` | A place near somebody, cars at the kerb |
| `oc-camera` | Room behind the player |

The tests ask four things: nothing on a block stands in what another system builds; every fixed place is free; whoever got there from
the streets before still does, on foot (0.34 m round) and by car (1.05 m round), on a map of half metres; and every new bay has its way out.

The planner that laid the pieces is not in this repository. To move one, change its line and run the tests.

## Leaving it out

`City::read_bare` reads the export and nothing else, for a machine with little memory: the pieces take less than 3 MB as rows and solids
together, which a test in `fill.rs` holds. The new lines in `parking.txt` are its last 457 and would then be cars on bare ground, which is
harmless.

# Walls away from the street

A wall that the export left blank gets doors, windows, pipes, vents, ladders, stains and now and then a painted picture, by its place:
`src/dress.rs`. The pictures are shapes of our own. The reason that whole sides had nothing: a wall whose house had only a roof high above it was
taken for one with the street on both sides. That was so for 576 walls, 208 of them at the height of the street.

# Pictures and costs

`scripts/play/city-fill.txt` takes the pictures, `scripts/play/fill-police.txt` has the police among the pieces, `scripts/play/fill-cost.txt`
measures. The branch `port/city-fill-base` has the first and the last of them on the commit from before.
