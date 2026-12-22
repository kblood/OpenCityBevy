# Figures

- `poses.json`: key poses of guard, punches, kick, takedown, dodge, swings, block and getting up. Reworked for the low-poly
  figures from our own `com.gamesystems.melee` (GameSystems, MIT), with more poses of our own (phone, cuffs, cower, reload and
  others). Climbing out of the water (`climb-out`), carrying (`bear`), dragging (`haul`), putting (`putt`), filming
  (`film`, `film-one`), `umbrella` and `guitar` are our own. No motion capture and nothing from outside.
- Swimming, climbing a ladder, rowing, steering, shooting out of a car, eating, playing the strings and jogging have no keys: they
  are computed.
- Bodies, clothes, hair, hats, hand-held things and contact shadows have no files: `crates/oc-figures` makes them in code. The
  uniforms are invented and carry no real marks; weapon shapes are generic and carry no names.

Licence: `poses.json` is MIT; the code is under the licences of this repository (MIT or Apache-2.0).
