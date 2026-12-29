# Provenance: economy

| File | What | Source | Licence |
| --- | --- | --- | --- |
| `parking.txt` | 5926 parking places: one a line, x and z in centimetres, yaw in thousandths of a radian, kind (0 kerb, 1 driveway, 2 car park), district (0 downtown, 1 midrise, 2 corridor, 3 suburb) | [OpenCityUnity](https://github.com/kblood/OpenCityUnity), `Assets/OpenCity/Session/Resources/OpenCityParking/parking-slots.json` (`opencity-unity.parking-slots.v1`), written there by `tools/parking-slots.mjs` from the city export with sha256 `347183d5fa80988d99114989328681c1762424209e7b65408e8e50cee7acb2de`, the one in this repository's `assets.lock.json`. Numbers rounded, nothing else changed in those 5469. The last 457 are bays of the car parks that `crates/oc-city/src/fill.rs` lays inside the blocks (45 of each hundred, always the same ones). | our own work, MIT |
| `parking-larkhaven.txt` | 1432 parking places at the kerbs of Larkhaven, in the same form | `tools/town-parking.mjs`, from the parking strips in `towns/larkhaven/graph.json` | our own work, MIT |

Shop counters in `crates/oc-economy/src/shops.rs` come from the `anchors.json` of the same export. The lock-ups, the dealer's booth, the
tow hut and the painted bays are drawn by code in `crates/oc-economy/src/buildings.rs`. Names of shops, cars and garages are invented.
