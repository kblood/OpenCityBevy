# Provenance

Everything this game shows is our own work or generated from it. Nothing is taken from another game, and no real brand is used.

| What | Source | Pinned at | Licence | In this repository |
| --- | --- | --- | --- | --- |
| City (`opencity.city-export.v1`, seed 1704) | [OpenCity](https://github.com/kblood/OpenCity), `tools/city-export.mjs` | `6a3255b9be069a52565b476b44c54199cdb33b6c` | MIT | no, fetched into `assets/imported/city-export` |
| Larkhaven, the town across the bay, `towns/larkhaven/*` | made by `tools/make-town.mjs` with the generator of the OpenCity commit above and a seed of its own; our own work. `tools/join-towns.mjs` puts it and the city into `assets/city` | the same commit | MIT | yes, 9 MB |
| Six car models (LOD2 GLB) | [GameSystems](https://github.com/kblood/GameSystems), `export/vehicles` | `d2b2c2fe6df7afd6a530dad3a64584ced2212f59` | MIT | no, fetched into `assets/imported/vehicles` |
| Car tuning (`CarData`) | [OpenCityUnity](https://github.com/kblood/OpenCityUnity), `Assets/OpenCity/Vehicles/Resources/CarData` | `ca2399701175367d5e64b7b0c20e65f87b20c417` | MIT | no, fetched into `assets/imported/vehicles` |
| Low-poly cars, `assets/cars/*` | made from the two rows above by `tools/convert-cars.mjs` | the same commits | MIT | yes, under 80 KB each |
| Surface textures, clouds, water, the walking figure, lamps, trees | drawn by code in `src/look.rs`, `src/citymesh.rs`, `assets/sky/retro.wesl` | - | as the code | yes |
| The icon, `art/icon/*` | drawn by code in `art/icon/draw.py`; our own work | - | CC0-1.0 | yes, and inside the program |
| HUD letters | our own bitmap font in `crates/oc-hud` | - | as the code | yes |
| People and their movements, `assets/figures/*` | see `assets/figures/PROVENANCE.md` | there | there | yes |
| Sky and weather data, `assets/sky/*` | see `assets/sky/PROVENANCE.md` | there | there | yes |
| More vehicles and their data, `assets/vehicles/*` | see `assets/vehicles/PROVENANCE.md` | there | there | yes |
| Signs of the public transport, `assets/transit/*` | see `assets/transit/PROVENANCE.md` | there | there | yes |
| Sounds and voices, `assets/sound/*` | see `assets/sound/PROVENANCE.md` | there | there | yes |
| Shops, garages and prices, `assets/economy/*` | see `assets/economy/PROVENANCE.md` | there | there | yes |
| Missions, `assets/missions/*` | see `assets/missions/PROVENANCE.md` | there | there | yes |

`assets.lock.json` holds the sha256 of every fetched file. `tools/fetch-assets.mjs` refuses a file that differs.

When the city is exported from source, OpenCity's own setup step also downloads a character snapshot that OpenCity uses. It stays in that
tool's cache folder. This game does not read, convert or ship any of it.

## Crates

The game uses [Bevy](https://bevyengine.org) 0.20.1 (MIT or Apache-2.0). `cargo metadata` for Windows was read on 2026-12-21: every crate
can be used under MIT, MIT-0, Apache-2.0, Zlib, BSD, ISC, CC0 or the Unlicense, and `unicode-ident` also carries Unicode-3.0. There is no
GPL, LGPL or MPL crate. `Cargo.lock` pins the exact versions.
