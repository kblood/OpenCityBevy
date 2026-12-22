# Provenance of `assets/missions`

All of it is our own text and data. No names, places or lines are taken from another game, and no real brand or person is meant.

| File | Source | Licence |
| --- | --- | --- |
| `glass-invoice.json`, `last-address.json`, `night-manifest.json`, `corner-courier.json` | Written for [OpenCity](https://github.com/kblood/OpenCity) and [OpenCityUnity](https://github.com/kblood/OpenCityUnity) (`Assets/OpenCity/Missions/Resources/OpenCityMissions`), turned by hand into this game's format; goals, places, pay and some of the lines are the same, the scenes and calls are new and follow `docs/STORY.md` | MIT |
| `final-notice.json`, `loose-pages.json`, `light-fingers.json`, `standing-guard.json`, `office-hours.json`, `courtesy-call.json`, `quiet-exit.json`; Act 2: `high-water.json`, `breathing-room.json`, `open-house.json`, `ground-school.json`, `customer-survey.json`, `shallow-end.json`, `office-supplies.json`, `cleaning-rota.json`, `heavy-goods.json`, `getaway-arithmetic.json`, `quay-credit-job.json`, `paid-in-full.json`; Act 3: `penmanship.json`, `low-season.json`, `interview-room.json`, `stewardship.json`, `guest-list.json`, `the-regatta.json`, `dead-air.json`; Act 4: `reserve-duty.json`, `completion-day.json`, `the-ledger.json`, `fine-print.json` | New for this game | as this repository |
| `work/jobs.json` | Races, depots, paints and fares from OpenCity's `src/game/activities` and `src/game/emergency`; the cab is new | MIT, as this repository |

Places are anchors or points of the city export (`opencity.city-export.v1`); the tests of `oc-missions` check that each exists and can be
reached. The packaged game needs this folder as `assets/missions`.
