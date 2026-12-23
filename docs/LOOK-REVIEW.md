# What hurts the picture most

138 play pictures were looked at one by one: day, dusk, night, rain and storm; shops, suburbs, bay, lake, wetland, farm, zoo, airfield,
rooms, cars, boats, people and animals close up. Below are the fifteen faults that cost the most, the worst first. Matters of taste
are left out. A picture is named by its folder in the farm's results, `<run>/<script>/<picture>`.

Size of a repair: small is under 60 lines, middle under 400, large more. "Cause" says what the code does; where that was only reasoned
and not seen for certain it says *likely*. The last column of the list at the end says what became of each.

| Run | Folder |
|---|---|
| t5e | `69872a0f9e-mint-t5e/smoke` |
| t5c | `0097361b8c-mint-t5c/smoke` |
| t5a | `b0f4fc5eb2-mint-t5a/smoke` |
| r7 | `d944435e49-mint-r7/smoke` |
| r5 | `817ff1924b-mint-r5/smoke` |
| r4 | `5914fa803f-mint-r4/smoke` |
| r3 | `d38a1c840b-mint-r3/smoke` |
| a, a-2, a-3 | `5c5eaabb53-mint-a/smoke`, `...-a-2/smoke`, `...-a-3/smoke` |
| b, b-2 | `5c5eaabb53-mint-b/smoke`, `...-b-2/smoke` |

## The fifteen

**1. Nothing that moves has a shadow.** Houses, trees and lamps throw one; people, cars, horses and dogs only stand on a disc of black
dots, also at noon. They look pasted on the ground.
Pictures: t5e/09-downtown-360, t5c/wildlife-city-day/02-squirrel-near, r4/car-body/02-boot-open.
Cause: `citymesh::bake` knows only what stands still; everything else draws one `BLOB` quad, which `retro.wesl` cuts out with the
dither in one near-black colour. Size: middle.

**2. On some grounds even the disc is missing.** People and hens float over the farm yard, the lodge's path and the sand.
Pictures: r4/farm/04-yard, r4/farm/28-hen, a/farm-night/07-night-yard, r5/hunting-lodge/08-lodge-by-night.
Cause (*likely*): the disc lies 28 mm over the floor the rules know; where the drawn ground is a little higher it is under it.
Size: small once 1 is done, for then the ground itself is darkened and no quad has to lie on it.

**3. Street lamps are grids of yellow dots.** Cones and halos are seen as a raster, not as light; the eye goes to them first.
Pictures: t5e/19-night-downtown-270, t5e/20-night-drive-180, a-3/films-ends/10-tess, t5a/transit-bus/5-bus-at-night.
Cause: `CONE` and `HALO` in `retro.wesl` draw the full colour of a lamp on 5 to 30 % of the pixels. Size: small.

**4. The mirror of a wet street is dotted rectangles.** Signs and lamps lie on the road as bright squares of dots.
Pictures: b-2/look-rain/1-shops, b-2/look-rain/5-shops-high, b/new-cars/07-sirel-night.
Cause: the same in `MIRROR` of `sky.wesl`: one bright colour, thinned by the dither. Size: small.

**5. Trees are cut stones.** Every crown shows its six flat sides and a straight outline against the sky.
Pictures: t5e/08-downtown-270, t5e/22-car-0-360, r4/gators/gators-04-nest.
Cause: `citymesh::add_tree` builds clumps from `Builder::cone`, whose faces have flat normals, and nothing frays the edge. Size: small.

**6. Meadows are an empty carpet with brown blotches.** No blade, no flower, no bare spot; from 30 m on large blurred stains.
Pictures: t5c/wildlife-city-day/04b-squirrel-in-the-open, r5/wildlife-fields/23-rabbits, t5e/16-lake-180, b-2/plane/03-up.
Cause: `GRASS` in `retro.wesl` has one texture of 8 m, and far away the same one eight times as large. Size: small in the shader,
middle with plants.

**7. Pavements are the same two-metre slabs everywhere**, with wide black joints and a dark band every eight metres, from the plaza to
the zoo and the airfield. They make people look like dolls.
Pictures: t5e/10-plaza-360, r4/citylife-work/19-building-site, a-2/people-mina/mina-scene.
Cause: `Layer::Pavement` in `look::texel` (32 texels a slab, joint 13 % of full white darker) and the bands in `retro.wesl`. Size: small.

**8. Glass mirrors nothing by day.** Shop fronts and windows are slate rectangles.
Pictures: t5e/32-police-station-360, b-2/wilds-islands/22-house, a-3/films-short/01-the-bank, b/workshop/05-lagoon.
Cause: `retro.wesl` mixes at most 45 % of a made-up skyline into the pane, times 0.75, times 0.25 when looked at squarely; the skyline is
a straight edge without a house or a cloud. Size: small.

**9. Small animals cannot be made out.** Squirrel, rabbits, fox, hens, pigeons and the cat have the brightness of the ground they are on.
Pictures: t5c/wildlife-city-day/04b-squirrel-in-the-open, r5/wildlife-fields/21-fox, r5/wildlife-fields/23-rabbits, r7/animals/05-cat.
Cause: true sizes, true coats, no shadow, no light from behind, a picture of 360 lines: a rabbit at 15 m is five pixels of brown on
brown. Size: small, with 1.

**10. Shallow water is a raster.** The wetland is one even checkerboard of water pixels and bed pixels.
Pictures: r4/gators/gators-10-crocodile, b-2/wilds-islands/16-hummock, r4/birds-lake/05-duckling.
Cause: `water()` in `water.wesl` lets the bed through by leaving pixels out, and the marsh is 0.9 m deep everywhere, so that half of them
are left out all over. Size: small; what swims must stay to be seen.

**11. Cracks are loose black chips.** On pavements close to the player they look like rubbish or holes.
Pictures: r4/citylife-work/14-promenade, t5e/32-police-station-360, a-3/people-emeric/emeric-found.
Cause: `cell::CRACK` in `look::decal` draws one dot a row; where the line steps aside by more than its width it falls apart, and it is
nearly black on light stone. Size: small.

**12. Car bodies are folded paper.** Every bonnet and roof shows the triangles it is made of, each in another grey.
Pictures: b/water/01-quay-day, t5e/rescue/medics-kneel, t5a/city-taxi/taxi-1-night.
Cause: `stage::car_mesh` gives every triangle its own normal; and the skins are laid on from the side, the front and the top, which leaves
jagged patches where a face is seen edge-on. Size: small for the normals, large for the skins.

**13. The edge of the lake shines at night**, blue-white and in large pieces.
Picture: r3/gators-night/gators-36-park-lake.
Cause (*likely*): foam in `water.wesl` is lit with at least a part of the day's white. Size: small.

**14. Bus shelters and kiosks are blank dark boxes** right beside the player.
Pictures: t5a/transit-bus/2-bus-at-the-stop, a-2/people-osric/osric-found, t5e/02-walk-street-180.
Cause: they are props of three to eight plain boxes (`citymesh::prop`). Size: middle.

**15. Rain and night away from lamps are nearly black.** Beach, quay and marsh in rain show only silhouettes.
Pictures: b-2/look-rain/8-beach, b-2/look-rain/11-quay-day, r5/wildlife-night/57-frog-in-the-rain.
Cause: the ambient rows of the hour and of the weather are multiplied, and the wet ground takes another 40 % (`retro.wesl`). Size: small,
but it changes how well guards see and how the night plays, so it needs the owner's word.

## Seen as well, but less harmful

Faces have two black squares for eyes and a grey bar for a mouth, hair is a cap (r4/camera/04-oneself); clothes are one flat colour;
shelves in shops look like bookcases (r4/people-hattie/hattie-scene); strips of grass end like cut with a knife; country roads stop at a
straight edge (b-2/wilds-road/05-village-yard).

## What became of them

"View" is the picture of `scripts/play/look-twelve.txt` that shows it, or of `scripts/play/look-street.txt` where the name says so.

| Fault | View | What was done |
|---|---|---|
| 1 Shadows of what moves | 01, 05, 08 | Repaired in Middle and High: the nearest 8 or 16 throw their own shape (`src/shade.rs`). Low keeps the round one. Not yet: shadows on people and cars themselves, of boats and aircraft, and by the light of lamps |
| 2 Missing round shadow | 01, 05 | Repaired where 1 is, as the ground itself is darkened; the sand, the jetties and the decks, which the water draws, too. At night under a street lamp hardly any of it was left (10, 11); since `play/first-picture.txt` (07, 08, 10) it stays. In Low it is as it was |
| 3 Street lamps as grids | 10 | Repaired (`melted()`), the same amount of light |
| 4 Wet streets as dotted rectangles | 11, 12 | Repaired the same way |
| 5 Trees like cut stones | 07 | Repaired; round in every quality, leafy and frayed in Middle and High |
| 6 Empty meadows | 02 | Repaired in Middle and High; still no plants with a shape of their own |
| 7 Two-metre slabs | 03, 04 | Repaired: slabs of one metre, soft joints, narrow bands |
| 8 Glass that mirrors nothing | 03, 04 | Repaired in Middle and High (`glazing()`). The glass of boats is as it was |
| 9 Small animals | 02 | Better: a shadow, light on the fur, up to four tenths larger from 24 m on. Their coats are as true as before |
| 10 Shallow water as a raster | 05, 06 | Better in Middle and High: the dots are still there, but close to the colour beside them |
| 11 Cracks like black chips | 04 | Repaired: one connected, lighter line |
| 12 Car bodies like folded paper | 09, look-street/5 to 10 | Repaired: soft normals, and new skins for the six cars that had jagged patches. Every spot of the skin now has the colour of what is under it in the original, so lamps, windows and the lines round doors go on over the corners |
| 13 Shining edge of the lake | - | Was repaired in the water's own code before this round; the picture above is from an older version |
| 14 Blank shelters and kiosks | look-street/1 to 4 | Repaired: one sees through the panes of a shelter, a map and the times hang in it, and the times on the pole. The dark booths on the plaza have a lamp, a board, an awning, posters and a machine for drinks, which sells nothing; the middle of the back wall is free for the cash machines of `oc-cash`. Lock-ups have bills and dirt on their blank walls |
| 15 Dark rain and nights | - | Open; it changes how the night plays |
