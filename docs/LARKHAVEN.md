# Larkhaven: places that only know Port Wren

Work that starts in Larkhaven stays in Larkhaven: ambulance, fire and taxi jobs, races and
their stands. The town is chosen by where the player stands when the work starts
(`map::settlement_at`, which uses `oc_city::outland::larkhaven`). Port Wren work is unchanged.

The table below lists the other place tables that were checked. Counts are per town, found by
reading each table (coordinates with x >= 1950 count as Larkhaven). Nothing here is a bug; it is
the list of what Larkhaven still lacks.

| What | File | Port Wren | Larkhaven | Notes |
| --- | --- | --- | --- | --- |
| Errands (quests) | `crates/oc-errands/src/people/*.rs` | 31 quests (12 people) | 4 quests (2 people) | Ambrose and Agatha. Quests name Larkhaven places; more Larkhaven people are still needed. |
| Encounter quays | `crates/oc-encounters/src/place.rs` `QUAYS` | 2 | 0 | Ferry stages, joined game checks them. |
| Encounter shores | `crates/oc-encounters/src/place.rs` `SHORES` | 3 | 0 | Boat encounters at the Port Wren harbour; need Larkhaven water. |
| Collectable trials | `crates/oc-finds/src/trials.rs` `COURSES` | 9 | 0 | Course layouts; no Larkhaven course. |
| Tin crickets | `crates/oc-finds/src/crickets.rs` `CRICKETS` | 40 | 15 | Save keeps them by number; Larkhaven ones are 41 to 55, on foot. Rewards: 40 pays the Port Wren ones, 55 the whole table. |
| Leisure piers | `crates/oc-leisure/src/places.rs` `PIERS` | 5 | 0 | Each pier is built as geometry in `build.rs`; needs a new deck and water. |
| Leisure arcade, pool, darts, tables, courts, golf | `crates/oc-leisure/src/places.rs` | all | 0 | Fixed desks in Port Wren. |
| Food stands | `crates/oc-citylife/src/places.rs` `STALLS` | 8 | 0 | Each stall needs a matching economy shop and shapes (`shapes.rs`). Not cheap. |
| Cash machines | `crates/oc-cash/src/places.rs` `MACHINES` | 12 | 4 | Already covered for both towns. |
| Encounter cash machines | `crates/oc-encounters/src/place.rs` `MACHINES` | 12 | 4 | Already covered for both towns. |
| Parked cars | `towns/*/graph.json` parking strips, `assets/economy/parking-larkhaven.txt` | yes | yes | Already covered for both towns. |
| Wilds spots | `assets/wilds/spots.json` | 0 | 0 | Wilderness, not a town table; excluded. |

## Larkhaven additions

- **Tin crickets 41 to 55** (15, on foot): in back yards and beside the shops, flats, garages and the hospital. Each was found by a
  grid search over Larkhaven land in the real city, then checked as the tests check them (no building inside, on the ground, a walk
  from the street). No cricket is on a roof with a lift or in the harbour: those need a stairs entry (`oc_air::places::STAIRS`) or
  dive spots that do not exist yet.
- **Pavement encounters** already start in the town the player is in: they use the live street graph and its districts. A real-city
  test (`a_pavement_scene_starts_in_the_town_the_player_is_in`, oc-encounters) holds that to account. Encounters at the ferry
  quays, the harbour shores and the cash machines still use Port Wren tables and are unchanged.

Errands: two Larkhaven people, Ambrose Tulley and Agatha Crewe, each with a day of spots in Larkhaven and two quests (see
[PEOPLE.md](PEOPLE.md)). A Larkhaven errand is a new person in `crates/oc-errands/src/people/` with the same tests as the rest.

- **The seaplane lands on free water.** Over the Bay puts the plane down at [1885, -34], 33 m off the Larkhaven pier, and a walk from there
  up the pier and over the beach to Dorrit is a test (`crates/oc-missions/src/tests/larkhaven.rs`).
- **The dry beach across the bay.** `on_foot` walks the coast across the bay where it lies above the sea (-2 m), taking the ground from the
  game's own bed. Port Wren keeps its knee-high floor (-0.5 m), and a test holds both rules.
