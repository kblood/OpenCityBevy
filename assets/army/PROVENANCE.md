# Army models and depot

Everything here is made from numbers by `crates/oc-army/tools/make-army.mjs` in this repository, under the repository's licence (MIT).
Nothing was copied, traced or scanned from another model.

| File | What |
|---|---|
| `army_truck` | Bastion Hauler, a truck with a canvas roof |
| `army_scout` | Bastion Outrider, an armoured car with a gun turret |
| `army_tracked` | Bastion Crawler, a tracked vehicle with a cannon |
| `army_heli` | Bastion Hornet, a two-seat armed helicopter |
| `depot.json` | the depot in the south: walls, houses, gate, bays, posts |

The army and its makers are made up. Its mark is a level dash and a square dot in sand; there is no real badge, flag, number or maker's name.

`.json` and `.png` of the vehicles have the format of `assets/cars`, with `parts` for what turns; the helicopter has the format of
`assets/aircraft`. Run the tool with `--preview <dir>` for pictures.
