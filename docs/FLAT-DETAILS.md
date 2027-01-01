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

1. Turn the gang murals into one texture each (three quads), including the lettering. Count the triangles saved in the city.
2. Measure the slant flicker of doors and signs with the map method (jump pixels per view), before and after `wobble_face`.
3. Measure a brick relief with and without a normal map on Low and High, including frame time on the HD 620 if possible.
