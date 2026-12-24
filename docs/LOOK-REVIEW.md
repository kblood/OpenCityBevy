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

# Second round

782 pictures of the play runs of train 11, looked at as a player sees them: city, beach, harbour, country, rooms, night, people, cars,
animals, first person and menus. Below are the ten faults that hurt most, the worst first. Dark rainy nights (15 above) are left out: they
wait for the owner's word. Sizes and "Cause" are meant as above.

| Run | Folder |
|---|---|
| A | `79b6743e8d-mint-t11a/smoke` |
| A2 | `79b6743e8d-mint-t11a-2/smoke` |
| A3 | `79b6743e8d-mint-t11a-3/smoke` |
| S | `bddce2971b-mint-t11s/smoke`, the route and the first minutes once more |

## The ten

**1. Light and smoke are grids of dots.** Before every car at night lies a carpet of white dots; exhaust, smoke and fire are a raster over
everything behind them. It is in nearly every picture of a street at night, and right before the player.
Pictures: A/arms/wheel-heavy, A2/tactics-night/tactics-night-3-street, A2/street-groups/10-night, A3/snow/snow-14-melts,
A3/crash-replay/07-back-in-the-game.
Cause: `sky.wesl` leaves pixels out, because nothing in the picture was ever blended; and the light on the road had the colour of the lamp
and not that of a lit road. Size: middle.

**2. Paved emptiness from the player to the horizon.** The blocks of the harbour quarter and the south-east are one pavement from street to
street, often with a single car on it.
Pictures: A/10-plaza-360, A/look-street/5-mote, A/first-person/05-behind, A3/quality/quality-7-behind, A2/side-contempt-of-kerb/start.
Cause: the export has a slab for each block and too little on it; `citymesh` drew all of a slab as pavement. Size: small for the ground,
large for what should stand there.

**3. Blank house walls.** Whole sides of houses beside the player without a door, a window, a pipe or a stain.
Pictures: A/encounters-street/06-shakedown, A2/encounters-late/17-van, A2/car-body/01-boot-hint, A2/tactics-box/tactics-box-1-orders,
A3/crash-replay/07-back-in-the-game.
Cause: the export has openings on the street side only, and `src/dress.rs` dresses what it finds room for within its cap of faces a chunk.
Size: middle.

**4. Shallow water is a raster.** The marsh and the lake's edge are half water dots and half bed dots.
Pictures: A2/gators/gators-04-nest, A2/gators/gators-07-it-hisses, A2/gators/gators-10-crocodile.
Cause: number 10 above was only softened: `water()` still left pixels out. Size: small.

**5. Bare land is one khaki plain.** Outside the blocks lies a single colour with a fine grain, for hundreds of metres.
Pictures: A/15-quay-180, A3/crash-replay/11-ended-at-once, A/story-29-loud/start, A2/side-wages/pad.
Cause: `Layer::Ground` has one texture of 8 m, and the shader did nothing with it. Size: small.

**6. Lawns are green felt and yards are roofs.** The lawns of 324 gardens are flat green boards beside a verge with grass on it; 134 yards
have the seams of roofing felt.
Pictures: A3/side-look/look-partly-true-wendeline, A2/side-house-front/bastian, A2/tactics-box/tactics-box-1-orders.
Cause: they are low boxes, and `box_paint` took every wide low box for a roof. Size: small.

**7. Lit windows are slabs of orange and pale blue.** At night the towers look like boards with squares painted on.
Pictures: A/arms/launcher, A/city-taxi/taxi-2-night-later, A2/rescue/ambulance-at-night, A2/street-groups/10-night.
Cause: `CURTAIN` and `LIT_WARM` in `retro.wesl` give a room one flat colour. Size: small.

**8. Far towers are white ghosts.** By day they stand lighter than the sky behind them.
Pictures: A/33-hideout-360, A/look-street/5-mote, A/city-taxi/taxi-3-day, A/story-29-quiet/both-passes.
Cause: things fade into the colour of the horizon at every height, but the sky behind a tower is already blue. Size: small.

**9. Cracks are black scribbles, leaves and litter coloured squares.** They are what one sees first on a pavement.
Pictures: A2/citylife-work/14-promenade, A2/citylife-work/16-painters, A2/street-groups/02-ask, A/32-police-station-360, A/transit-bus/1-stop.
Cause: `look::decal` draws them with too much contrast, and in texels as large as tiles. Size: small.

**10. Pilots and skippers look through a grid.** The glass and the propeller before their eyes are dots over the whole picture.
Pictures: A/first-person/38-plane-flies, A/first-person/33-boat, A2/side-wages/pad, A/estate/04-in-the-air.
Cause: `PANE` and `DISC` in `retro.wesl` and `GLASS` in `water.wesl` leave out half of the pixels at any distance. Size: small from inside;
from outside middle, for `oc-air` and `oc-water` would have to give the glass a mesh of its own that is blended.

## In other lanes' code, not touched

| Where | What | Picture | Size |
|---|---|---|---|
| `oc-wilds`, `plants.rs`, `mangrove()` | The marsh's trees are trunks under a flat, sharp-edged umbrella | A2/gators/gators-04-nest | small |
| `oc-bodywork` and the car skins | **Repaired, see the end.** Jagged black patches where glass meets the bonnet, most on the Skarv GT | A2/street-groups/10-night, A/look-rain/6-street | middle |
| `oc-figures` | **Repaired, see the end.** Close up, eyes are black squares on a flat face | A/first-person/19-in-a-room, A3/snow/snow-17-winter-clothes-1 | middle |
| `oc-air`, `oc-water` | Glass and turning blades seen from outside are dots (repaired since) | A2/side-wages/pad | middle |
| `oc-sound`, `steps.rs`, `ground()` | Steps on lawns and on the grass inside a block sound like pavement; they did on lawns before | - | small |
| `oc-missions`, the side stories' houses | Rooms with bare walls and the paving of the street for a floor | A2/side-house-front/painting | middle |
| city export, `oc-city` | Nothing stood on the empty blocks (2), and walls had openings to the street only (3): done since, `docs/CITY-FILL.md` | see there | large |
| `oc-wilds` | The country ends in a straight line | A/first-person/44-gallop | middle |

## What became of them

All of it is for Middle and High unless it says otherwise; Low draws what it drew, but for the ground of 2 and 6 and the small pictures
of 9, which cost nothing.

| Fault | What was done |
|---|---|
| 1 Light and smoke as dots | Repaired: smoke, fire, light on the road, the glow of cars and signals, streaks and tyre marks are blended by the card, sorted from the back. With outlines on, and in Low, they are dots as before, as the outlines need to know what each pixel is. The shine and the cone of light at street lamps and the glow round neon signs followed in the next round, in meshes of their own |
| 2 Paved emptiness | The ground only: 4 m of pavement round each block, inside it grass in the suburb and worn asphalt in the harbour quarter. The south keeps its paving, and so do the pictures of the plaza above; A/look-street/1-stop shows the change. What stands there since is in `docs/CITY-FILL.md`: 199 car parks, parks, courts, yards, workshops and the like |
| 3 Blank walls | Repaired: doors, windows, pipes, ladders, stains and painted walls on the sides away from the street, see `docs/CITY-FILL.md` |
| 4 Shallow water | Repaired: the sea and the lake are blended |
| 5 Bare land | Repaired: dust, dry and green weeds, earth |
| 6 Lawns and yards | Repaired in every quality |
| 7 Lit windows | Repaired: a lamp, walls, floor, curtains or a blind, a cupboard, now and then somebody at the window |
| 8 White towers | Repaired: they fade into the sky behind them |
| 9 Cracks, leaves, litter | Repaired in every quality |
| 10 Grid before the eye | Repaired from inside, and in the next round from outside: glass and turning blades of every aircraft, the glass of boats and of bus shelters. Still dots: the panes inside houses (`Skin::Pane` in `src/join/rooms.rs`) |

The card's own clock on an RX 7900 XTX, `scripts/play/snow-cost.txt` played twice without this round and twice with it, all on
the same card within an hour, in ms:

| | Without | With |
|---|---|---|
| High, clear | 0.507 | 0.511 |
| High, while it snows | 0.481 | 0.479 |
| High, snow lies | 0.516 | 0.510 |
| Low, clear | 0.411 | 0.407 |
| Low, snow | 0.388 | 0.383 |

The pass that blends takes 0.03 ms more on High. It is paid for by what the city's shader no longer asks: by day the noise by which the
lamps go on one after another, and on Low what kind of ground it is. No pixel of a picture on Low changed by that. The time of the whole
frame scatters more than that and tells nothing. `scripts/play/look-cost.txt` measures the lit rooms, the bare land, the lake and the
streets by themselves; it has no numbers from before this round.

### The skins of all vehicles

- **Dark squares on bonnets and windscreens** were a reflection: the windows of the houses that `glazing` in `retro.wesl` makes up across
  the street, each as hard as on a pane of a building. A vehicle now mirrors the same street as one soft band between road and sky.
  Buildings keep the houses with their windows.
- **Ragged lamps, posts and shut lines.** A texel had the colour of its middle, so a slanting edge was a stair that the shader could only
  round off. All skins are now drawn eight times finer by `tools/lib/skin.mjs`, and the three lowest bits of alpha say how much of a second
  colour a texel has. `voted` lets a texel count by that, and an edge lies within a twentieth of a texel of where it was drawn, where it
  used to be up to a third off. The six converted cars also have their lamps, plates, posts and shut lines drawn from outlines instead of
  from rays (`tools/lib/car-picture.mjs`), with what the rays cannot tell added by hand.
- **The black blob on the Skarv GT** is the air intake ahead of the rear wheel. It has a shape, a rim and two slats now.
- **Specks along the wheel arches and splinters at the rear corners** were in the bodies. The lip over a wheel had the black of the underside,
  and a panel whose diagonal folds it sharply now takes the other one (`tools/convert-cars.mjs`). No body has more triangles than before.
- The same goes for every other car, van, lorry and bus and for the army's. The checks of the police and the taxi are whole texels, and a
  black bar across the lamps of the Sirel S2, which was the inside of its wheel arch, is gone. Motorcycles have no picture with edges in it.
- `scripts/play/car-skins.txt` shows each of them from in front and from behind.
- Old and new back to back on a Radeon RX 7900 XTX, two runs each, ms on the card for the whole picture: a crowd 0.410 and 0.411 on High,
  0.346 and 0.347 on Low; a row of cars 0.406 and 0.407; a street 0.498 and 0.500, all within the spread of one build. The first try read
  nine texels at once and took 0.01 ms more in every scene but the crowd on Low: read four, ask the others only at an edge, one by one.

### The bodies of the cars

- **Folded corners.** A converted car had each corner cut off by one panel, with an edge of up to 100 degrees beside it: the front of the
  Skarv GT, the Linden, the Mote and the Halden, and the rear of the Skarv, the Vireo and the Linden. `tools/convert-cars.mjs` now takes the
  points of a corner from the original's own curve so that no fold is hard, and files off by up to 4 cm what is left. Folds under
  40 degrees the renderer smooths by itself.
- **Notches in lamps that go round a fold** (police, taxi, ambulance, Linden) came from two pictures that met there at different heights.
  Panel and picture of the drawn cars now share their points, and the lamps of the Mote and the Linden are drawn round the corner.
- **Holes beside the tyres.** Arches have six corners instead of four and lie closer to the tyre, and the lockers beside the wheels of the
  fire engine and the tow truck are dark on the side towards the wheel: of the ring round their tyres 29 and 32 % are open, not 53 and 54 %.
- **Two plates on one car.** A plate of the workshop goes where the body is flattest, which was seldom where the skin has one. A converted
  car now says how high the drawn one is (`plates` in its file), and the new one covers it.
- All that is paid for elsewhere on the same car: nineteen of the 21 have as many triangles as before or fewer, the fire engine has 4 more
  and the bus 24 (2 %). There are no simpler bodies for far away, now or before. The army's are untouched.
- `src/car/bodies.rs` checks all of these, `scripts/play/car-bodies.txt` shows them, with the seat, the workshop, a crash and the
  army's vehicles.

### Lorries and vans

A wall took its colours from the view it faces. So the wall behind a cab wore the tail lamps of the rear end, and the front of a load box
the head lamps and the grille.

- The Tolvan box truck has a hull of its own now (`tools/lib/lorry.mjs`): cab, load box, frame, tanks and bumpers are separate shapes from
  the measures of the original. Its lower edge is level, and it has 308 triangles instead of 456.
- On the made vehicles a wall that is more than 90 cm inside of an end gets one plain colour (`innerWall` in `tools/lib/skin.mjs`). That
  changed the Dray, the tow truck, the fire engine, the ambulance, the parcel van, the pickup, the cabrio, the tractor and the army truck.
- The rear lamps and the plate of the Dray were painted below its load box, where nothing is. They are on the sill of the box now.
- The test `no_wall_in_the_middle_of_a_body_wears_lamps` keeps it so, and `scripts/play/steal-trucks.txt` shows it.

### The view from the driver's seat

- **What was there:** two pale discs for dials, one block for a dashboard, a wheel without a clear rim, and mittens that lay beside what they
  held. The handlebar, the sticks and the instruments of the aircraft were bare rods and plates.
- **A kit for all of them**, `crates/oc-cockpit`: dashboards with a hood, vents, a middle stack and a glove box; five kinds of wheel (family,
  sport, classic, work, helm); dials with marks; bars with levers; sticks, yokes and panels. What stands in which vehicle is `style` in
  `src/cab.rs`. A dashboard fits itself between the doors and to the windscreen of any body.
- **Needles** for speed and fuel, and in aircraft speed, height and climb (`src/cab/dials.rs`). A needle is one small mesh that all share,
  and there are none unless somebody looks out from a seat. The speedometer's scale fits the vehicle's top speed.
- **Hands** (`crates/oc-figures/src/figure/grip.rs`): from their own eyes the player has fists with four fingers and a thumb that close round
  the rim, the bar or the stick, and go along with it. Everybody else, and the player seen from outside, has the mittens as before.
- **Nothing hides more of the road than before.** A hood may not rise over the far edge of the dashboard as the driver sees it, nor the
  wheel's rim, which stands up to 4.5 cm higher now, so that one sees more of it. Tests in `src/cab.rs` go through every vehicle.
- `scripts/play/car-cockpit.txt` and `first-person.txt` show them, `cockpit-cost.txt` measures: the same place from the seat and over the bonnet,
  where nothing of all this is drawn, twice in turn on a Radeon RX 7900 XTX. The whole inside of the Linden with the player's arms and hands
  takes 0.027 ms on the card by day and 0.022 by night on High, and 0.023 on Low. Outside first person there is nothing of it.
- **Dials where they are seen.** In an aircraft they fill what the pilot sees of the panel between their hands (`clocks` in
  `src/cab/deck.rs`), so none is behind a hand while the sticks are at rest. In cabins so wide that their middle is out of the picture the mirror hangs nearer to the driver.
- **Words clear of the dials.** While the player looks out of a vehicle, or from a horse, spoken words stand left of the aim and a hint
  such as `F  GET OFF` with a bar such as the one for filling up right of it, all of them over the dials (`Places::words` in
  `crates/oc-hud/src/view.rs`). On foot and in the other views nothing moved. A tip has the place of the words and waits while somebody
  speaks. `no_words_lie_on_the_dials_…` in `src/cab` goes through every car, boat, bike and aircraft, 16:9 and 21:9 screens, each size of
  the letters and each field of view. That holds for whoever looks ahead: with the view turned down the dials come up in the picture.
- **Left over from the bodies:** the drawn cars say too where their plate is (`tools/lib/plate.mjs`), so a bought one covers it on the taxi, the
  police saloon and the fire engine. The Harrow and the Brannock had two plates painted over each other, and the Harrow two tail lamps
  a side. The dark strip under the Mote's bumper is one straight line to the wheel.

### Eyes, and the glass of the cars

- **Eyes** have white, an iris in one of six colours, a pupil and lids that blink every four seconds or so (`crates/oc-figures/src/eyes.rs`,
  `eye_at` in `retro.wesl`). They are shut when somebody is out. Each is one plate as before, without a triangle more: the shader makes the
  rest from how many dots of the picture the plate has. Under 2.6 dots, three metres off on Middle, it is the dark spot it always was, and
  between that and 4.4 dots it goes over into the eye. Animals and masks are as they were.
- **Glass.** The patches had two causes, and neither was in `oc-bodywork`. The skins of the five rounded cars had been taken along rays that
  bend at every edge of the hull, so panes had zigzag outlines and crumbs of their black seal: `tools/convert-cars.mjs` now draws every
  pane and every large dark opening with a smooth outline of its own. And a texel is 3.5 cm large, so on a face seen from the side it was
  a stair: where a texel is wider than a dot, the shader looks at the nine round the place and takes the colour that has most of it. That
  holds for every car, painted, dented or with broken glass.
- `scripts/play/faces-cars.txt` shows both, `scripts/play/crowd-cost.txt` measures them. Old and new back to back on a Radeon RX 7900 XTX,
  two runs each, ms on the card for the whole picture: a crowd 0.409 and 0.409 on High, 0.345 and 0.346 on Low; a row of cars 0.403 and
  0.402; a street 0.493 and 0.496. The first try kept the nine texels in an array and made the opaque pass a seventh dearer in every
  scene, also without a car or a face in it: no array in that shader without measuring.

### The round after it: lamps, neon and the glass of aircraft, boats and bus shelters

`scripts/play/look-lamps.txt` shows them, `scripts/play/lamp-cost.txt` measures them. The version before and this one one after the other on
the same card, the card's own clock in ms:

| | Before | With |
|---|---|---|
| High, a street at night | 0.488 | 0.493 |
| High, from a roof | 0.468 | 0.472 |
| High, smoke | 0.514 | 0.508 |
| Low, a street at night | 0.389 | 0.390 |
| Low, from a roof | 0.451 | 0.447 |

On the processor, with the machine's pace taken out: the game's thread 0.01 ms more on High and 0.02 ms on Low, each give or take 0.03, and
the drawing thread 0.04 ms less on High and 0.05 ms less on Low, give or take 0.02. The plain averages of the game's thread were 0.08 and
0.21 ms more on High in two comparisons, and 0.03 and 0.08 ms less on Low; the machine was slower in some of them. All this was measured
before `Sheer` and `Clear` were laid beside the tables, which should help the game's thread and has not been measured.
