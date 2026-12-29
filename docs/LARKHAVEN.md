# Larkhaven: places that only know Port Wren

Work that starts in Larkhaven stays in Larkhaven: ambulance, fire and taxi jobs, races and
their stands. The town is chosen by where the player stands when the work starts
(`map::settlement_at`, which uses `oc_city::outland::larkhaven`). Port Wren work is unchanged.

The table below lists the other place tables that were checked. Counts are per town, found by
reading each table (coordinates with x >= 1950 count as Larkhaven). Nothing here is a bug; it is
the list of what Larkhaven still lacks.

| What | File | Port Wren | Larkhaven | Notes |
| --- | --- | --- | --- | --- |
| Errands (quests) | `crates/oc-errands/src/people/*.rs` | 31 quests (12 people) | 0 | Quests name Port Wren places; a Larkhaven quest needs new people or places. |
| Encounter quays | `crates/oc-encounters/src/place.rs` `QUAYS` | 2 | 0 | Ferry stages, joined game checks them. |
| Encounter shores | `crates/oc-encounters/src/place.rs` `SHORES` | 3 | 0 | Boat encounters at the Port Wren harbour; need Larkhaven water. |
| Collectable trials | `crates/oc-finds/src/trials.rs` `COURSES` | 9 | 0 | Course layouts; no Larkhaven course. |
| Tin crickets | `crates/oc-finds/src/crickets.rs` `CRICKETS` | 40 (not split by town yet) | not split | Save keeps them by number; add at end only. |
| Leisure piers | `crates/oc-leisure/src/places.rs` `PIERS` | 5 | 0 | Each pier is built as geometry in `build.rs`; needs a new deck and water. |
| Leisure arcade, pool, darts, tables, courts, golf | `crates/oc-leisure/src/places.rs` | all | 0 | Fixed desks in Port Wren. |
| Food stands | `crates/oc-citylife/src/places.rs` `STALLS` | 8 | 0 | Each stall needs a matching economy shop and shapes (`shapes.rs`). Not cheap. |
| Cash machines | `crates/oc-cash/src/places.rs` `MACHINES` | 12 | 4 | Already covered for both towns. |
| Encounter cash machines | `crates/oc-encounters/src/place.rs` `MACHINES` | 12 | 4 | Already covered for both towns. |
| Parked cars | `towns/*/graph.json` parking strips, `assets/economy/parking-larkhaven.txt` | yes | yes | Already covered for both towns. |
| Wilds spots | `assets/wilds/spots.json` | 0 | 0 | Wilderness, not a town table; excluded. |

## Larkhaven additions

None added in this pass. Each candidate table needs new geometry, not just a point:
a Larkhaven shore needs water and a boat stand, a pier needs a deck build, a food stand needs
an economy shop, and a trial course needs a layout. A point guessed without the geometry would
put a play spot inside a building or in the sea, so they are left for a later pass.
