# Flat details on walls

What else in the city is stacked flat geometry, what a texture would save, and where a normal map would pay. This is a
survey only: nothing here is built. Numbers are counted from code or from runs; the rest is marked as judged.

## Done already

- Paintings of shapes (posters): one quad and one texture layer each, 24 pictures, layers 26 to 49. They were a stack of flat
  shapes, 2 mm apart. 86 of them in the test city, now 172 triangles in all (2 each).
- Murals (layer Mural): one quad each, a texture layer.
- Car skins: their own layers, after the pictures (50 onward).

## Gang murals (crates/oc-hideouts/src/turf.rs, `paint`)

Each gang mural is built from a grid of 32 by 20 dots, 0.108 m a dot. Every run of same-ink dots becomes one box
(`plates`), and each box is a face 0.04 m deep on a 0.02 m backing. Counted from the three pictures, without the lettering:

| Mural | Plates (boxes) |
|---|---|
| COURTESY | 22 |
| THE TIDE | 17 |
| STEWARDS | 6 |

The lettering adds more plates; it is not counted here because it needs the font. A box is 12 triangles, so a mural with 22
plates is about 264 triangles, and the three murals 45 boxes, about 540 triangles, before the lettering. One texture quad is 2 triangles per
mural. The cost is per turf that holds a mural, so it is highest where the city has most turfs. Texture would save nearly
all of these triangles and would keep the lettering crisp. Normal map: not needed here; the mural is flat.

## Other flat things (judged, not counted)

- Doors, window frames, shutters, vents, shop fronts, pipes, stains, garage bills, ground marks, shop signs, brick relief,
  dashboards, leisure boards (the dart board). Most are a few boxes each and are drawn as solid shapes. A texture saves
  their boxes; the cost is a texture layer each, and the layer count is limited to 127 (see `look.rs`).
- Brick relief is the one most likely to pay for a normal map, because its depth is what the eye reads at a slant.
  A normal map on a weak GPU (Intel HD 620, web) costs a texture fetch and the lighting per pixel; not measured.

## Where a normal map pays and where it does not

- Pays: relief that is shallow but seen at a slant (brick, plaster, panel edges) where geometry would be too many boxes.
- Does not pay: paintings, gang murals and signs, which are flat and read from the front. A normal map there only adds cost.
- Retro look: the game uses nearest filtering and no normal maps today. Adding them changes the look and needs a check of
  the pictures by day and by night on Low and High.

## The next three steps

1. Done in round 2: the gang murals are one texture quad each (see "Round 2" below). Pictures of the murals are still to do.
2. Measure the slant flicker of doors and signs with the map method (jump pixels per view), before and after `wobble_face`.
3. Measure a brick relief with and without a normal map on Low and High, including frame time on the HD 620 if possible.

## Round 2: measured (one machine, 50 tiles of the city export, release build)

Triangles of the city's tiles, `tile_chunks` over all 50 tiles (`probe_tiles`), measured:

| | before (0.5.89 base) | after | change |
|---|---|---|---|
| far triangles | 1,275,295 | 1,159,509 | -115,786 (-9.1%) |
| near triangles | 2,609,694 | 2,233,488 | -376,206 (-14.4%) |
| total | 3,884,989 | 3,392,997 | -491,992 (-12.7%) |

Hidden faces (a face of a box that a drawn neighbour's face covers completely): 281,430 drawn boxes. The pass that finds them
took 308 ms in total over the 50 tiles after the last change (measured). The first version took 1,120 ms; the last change is a
grid of 16 m cells and one linked list, with a small hash.

Tile build time, per tile on one thread: before 0.026 to 52.7 ms; after 0.030 to 70.7 ms (single runs, noisy). Sum over the tiles
after: 909 ms (measured). The sum before was not measured: the probe printed only the range then.

Gang murals: not in the city count (they are made from the hideouts, not the tiles). Per mural the boxes were about 540 triangles
before the lettering (see above); now 2 triangles each. Not measured in a run.

Walls without holes: the night play `night-q2` on both builds, three views of house walls: 0, 8 and 32 pixels differ out of
921,600. These views are of the city's procedural paintings and walls, not of the gang murals.

Not done in round 2: pictures of the gang murals (day and night, straight on and at a slant); a straight-on view of a gang mural
was not found (the play coordinates are not in the frame of `CORNERS`); the brick relief measurement (task 3). No brick normal map
has been built into the game or measured.
