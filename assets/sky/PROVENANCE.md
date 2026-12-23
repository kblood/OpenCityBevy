# Provenance of the sky, weather, effects and signs

Everything here is our own work. No picture, sound or font from outside is used, and every name on a sign is made up.

| What | Source | Licence |
| --- | --- | --- |
| `signs.json`: texts, places, colours and opening hours of the city's own signs | written by [OpenCity](https://github.com/kblood/OpenCity)'s city generator `src/game/city/real-city.js`, seed 1704, the same city as `assets.lock.json` pins. The export has the boards but not their texts | MIT |
| `signs-places.json`: the lettering of the wetland's bar and bait shop, the beach kiosk and the cash machines | written by hand for this game | as the code |
| `sky.wesl`, `retro.wesl` | our own; `retro.wesl` grew out of `assets/shaders/retro.wesl` of this repository | as the code |
| Letters | the game's own 5 x 7 bitmap font from `src/hud.rs`, with a few characters more, in `crates/oc-sky/src/art.rs` | as the code |
| Traffic signs, billboards, flames, smoke, glows, clouds, stars, moon, birds, skyline | drawn by code in `crates/oc-sky/src` and `sky.wesl` | as the code |
| Behaviour and numbers of day, weather and effects | our own Unity version, [OpenCityUnity](https://github.com/kblood/OpenCityUnity), and [GameSystems](https://github.com/kblood/GameSystems) | MIT |
