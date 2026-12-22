# Provenance of `assets/missions`

All of it is our own text and data. No names, places or lines are taken from another game, and no real brand or person is meant.

| File | Source | Licence |
| --- | --- | --- |
| `glass-invoice.json`, `last-address.json`, `night-manifest.json`, `corner-courier.json` | Written for [OpenCity](https://github.com/kblood/OpenCity) and [OpenCityUnity](https://github.com/kblood/OpenCityUnity) (`Assets/OpenCity/Missions/Resources/OpenCityMissions`), turned by hand into this game's format; goals, places, pay and lines are the same | MIT |
| `loose-pages.json`, `light-fingers.json`, `standing-guard.json`, `quiet-exit.json` | New for this game | as this repository |
| `work/jobs.json` | Races, depots, paints and fares from OpenCity's `src/game/activities` and `src/game/emergency`; the cab is new | MIT, as this repository |

Places are anchors or points of the city export (`opencity.city-export.v1`); the tests of `oc-missions` check that each exists and can be
reached. The packaged game needs this folder as `assets/missions`.
