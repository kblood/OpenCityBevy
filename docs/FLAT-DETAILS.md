# Flat details on walls

What else in the city is stacked flat geometry, what a texture would save, and where a normal map would pay. This is a
survey only: nothing here is built. Numbers are counted from code or from runs; the rest is marked as judged.

## Done already

- Paintings of shapes (posters): one quad and one texture layer each, 24 pictures, layers 26 to 49. They were a stack of flat
  shapes, 2 mm apart. 86 of them in the test city, now 172 triangles in all (2 each).
- Blank-wall mural (layer Mural): one quad, a texture layer. The gang murals are boxes again, see "Round 4" (tried as a texture and taken out).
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
Round 4 tried the texture again and took it out: it flickered more than the boxes (see "Round 4"). Until the texel edges are
solved, the gang murals stay boxes.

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

1. Done in round 2 and taken back in round 4: the gang murals are boxes again (see "Round 4"). Texture for them is closed.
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

## Round 4: gang murals as texture, measured and taken out

Round 2 made each gang mural one stuck texture quad. Round 3 found it flickered more than the boxes, and round 4 tried to cure that.
Nothing below is a fix. The murals are boxes again (`Give the gang murals back their boxes`).

Method: the quay mural (6 m on the slant, 40 m straight on) and the 45 m painting, 30 frames each, camera 2 cm sideways a frame, High
and hour 12. Counts are jump-and-return pixels per frame in a fixed box: flat is a pixel away from any strong edge in the middle
frame, edge is one within 3 px of one. The plain wall beside each picture, in a box of the same size, is the noise floor.

| Build | Mural 6 m slant, flat / edge | Mural 40 m, flat / edge | Painting 45 m, flat / edge |
|---|---|---|---|
| Boxes, 458ee564 (old geometry) | 25.5 / 66.7 | 18.0 / 81.7 | not in the table |
| Texture, first version | 49.2 / 74.5 | 20.3 / 91.4 | 25.9 / 31.5 |
| Texture, brightness fixed | 86.4 / 39.0 | 31.4 / 75.8 | 19.9 / 29.1 (paint in the merged build) |
| Plain wall beside | 0.7 / 1.3 | fence: 0 / 0 | 23.1 / 4.0 |
| Texture, sampler linear min+mip | 60.9 / 9.6 | 39.4 / 68.2 | 23.5 / 23.3 |
| Texture, push out 5 cm | 96.2 / 41.4 | 31.4 / 75.6 | no change |
| Texture, dither off | 93.4 / 32.2 | 38.9 / 68.4 | 20.8 / 28.2 |
| Texture, linear + 5 cm | 64.1 / 9.9 | 38.4 / 68.9 | same as linear |
| Texture, texel-edge ramp (textureLoad, trilinear) | 58.7 / 10.6 | 40.5 / 67.9 | 22.4 / 23.5 |

What each row settles:

- Brightness: a texel is read doubled by the shader, and a mural stored as raw bytes came out twice as bright (g2 +69% to +99%
  against the old). Halving the texel (as the paintings do through `ink`) brought the boards within 6% of the old, day and night.
- Depth: the board stands 4 cm in front of the wall face (0.16 m against 0.12 m). A push of 5 cm out changed nothing, so it is
  not a depth fight. By calculation the depth step is about 5 micrometres at 40 m and 16 at 150 m (reversed Z, near 0.08 m).
- Faces in the board's plane within 2 cm: only the mural quad. The wall's front is 4 cm behind it; the lamp blocks are above the
  board or 3.5 cm out. One entity per corner is replaced in place, so no old backing board or second copy stays.
- Dither: turning it off changed nothing. It is not the cause.
- Sampler: linear min and mip filtering lowers the 6 m edges from 39 to about 10 and leaves the 40 m board as it was. It is not
  the cure for the flat count.
- Texel-edge ramp (the coordinator's formula, corrected): `clamp((t - seam) / fwidth, ±0.5)` puts the sample at the texel edge
  almost everywhere, so the texture blurs; the correct form measures from the edge, over one pixel. Even corrected, it matches
  plain linear filtering. The mip levels were not changed.
- Noise floor: the plain wall at 6 m counts 0.7 and the board 59 to 96. At 40 m the flat count of the board is 18 to 41 against
  0 on the fence. Texel edges moving by less than a pixel do not explain it: the 40 m board is in the texels-smaller-than-a-pixel
  regime, where the cure reduces to plain linear filtering.
- Painting: the flat count (20 to 23) is level with the plain wall beside it. Its edges (29) are the one part that stands out.
- Walking past at walking speed, painting tracked frame to frame (jump-and-return pixels, median per frame):
  - walk, 0.14 m a frame: 0.5.88 median 32, total 6,058; now 32, total 9,100; cure 30, total 7,696.
  - walk with 0.6 degree turn a frame: 0.5.88 median 324, total 13,740; now 66, total 4,760; cure 40, total 4,060.
  The current build, 0.5.89 and now render identical frames for painting, so that is one line.
- 150 m: the quay mural is a few pixels at 150 m and cannot be read in either build.

Crops of three consecutive frames (change maps): at 40 m the changes are single-pixel columns along the letter strokes, with no
chequer pattern (so not dither) and no band that slides as a whole (so not two sheets in one plane). At 6 m the changes sit on
the letter edges.

Not done: frame times for the sampler (not committed, so none were needed); a 1:1 close-up of the texture cure (reverted). Texel-
level art at 40 m remains unsolved; the next thing to test is the mip chain, not the murals' geometry.

Mips: a hand-made chain, averaged per 2 by 2 in the stored space (not picked), so the mips are in the same space as the texels.

## Round 4 follow-up: what the culling is worth, and what brick relief would save

Measured on the merged code (origin/port/again merged in, hidden-face culling kept), against origin/port/again (75db2f7d).
Same city export (`temp/bevy-bonnet/assets/city`, 71 tiles), release builds.

### Frame time on Low (quality 0), street at 250 256 270

Three alternating pairs, 60-frame windows (`frames 60 street-q0`), `q.py --alone`:

| Run | Build | Mean ms | Median ms | p95 ms | Worst ms | Over 16.7 ms |
|---|---|---|---|---|---|---|
| old-1 | port/again | 5.55 | 5.32 | 7.11 | 20.45 | 4 |
| new-1 | merged | 5.19 | 5.02 | 6.07 | 16.07 | 0 |
| old-2 | port/again | 5.29 | 5.18 | 5.90 | 13.59 | 0 |
| new-2 | merged | 5.16 | 4.99 | 6.09 | 14.04 | 0 |
| old-3 | port/again | 5.36 | 5.15 | 6.63 | 15.86 | 0 |
| new-3 | merged | 5.70 | 5.18 | 8.99 | 58.05 | 35 |

Averages: old mean 5.40 ms, median 5.22 ms; merged mean 5.35 ms, median 5.06 ms. The median gain (0.16 ms) is inside the
spread of the runs (4.99 to 5.32 ms). new-3 had a 58 ms spike and 35 slow frames; the queue had let builds from other lanes run
beside it, so it is counted as disturbed. Result: **no measurable gain on Low** at this spot from the 12 % fewer triangles.
The spot is a street with trees, parked cars and a truck, with few houses; it is not a dense row of houses.

A dense house row, seen from roof height on Middle, was planned as the second timing. It was not run: the look at Lantern End
(320, -226) waited more than an hour behind other lanes' builds and was stopped. It is still open.

### Pictures, High, same place, old against new

- Street, 250 256 270 and 258 256 270: 0.15 % and 0.13 % of pixels differ. The differences are sparse single pixels, with no
  blocks. The densest cluster (the far building, x 300 to 480, y 180 to 260), enlarged side by side, shows the same building,
  windows and trees in both builds.
- Corner across the z = 528 tile border, 586 0.2 540 and 583 0.2 537: 4 pixels differ in the first view and 104 in the second
  (sparse, max 16 levels in 16 of them). Walls and the crate show no holes or missing faces.

### Memory and geometry (`probe_tiles`, all chunks of 71 tiles, both detail levels)

| | Triangles | Vertex + index bytes |
|---|---|---|
| old (75db2f7d) | 5,350,411 (far 1,925,477; near 3,424,934) | 353.4 MB (far 120.7; near 232.7) |
| merged (e56ac2c9) | 4,701,103 (far 1,773,375; near 2,927,728) | 309.2 MB (far 110.3; near 198.9) |
| change | −12.1 % | −12.5 % |

Build time per tile (one run each, busy machine): merged total 1,184 ms, slowest tile 73.8 ms; old slowest tile 49.98 ms. The old
probe prints no total, so the old total is not recorded. The round 2 hidden-face pass was 308 ms over 50 tiles. Not settled:
whether start-up is slower by the culling pass; a clean run of both probes is needed for that.

Decision: **keep the culling.** The memory saving (−44 MB, −12.5 %) is deterministic and clear, the code is tested, and the
frame-time cost (if any) is not visible at the measured spot.

### Brick relief: what is modelled, and what it would save (analysis only, nothing built)

Census of the same 71 tiles (box counts by colour; triangles are the visible faces after hidden-face culling):

- 372,309 boxes in all; 3,818,274 visible triangles from boxes (the probe's 4.70 M also counts ground, roads and chunks).
- Brick-coloured boxes (9a5a3c and its siblings, such as c93d31, b5603f, a8553a, b4896a, c4553f, d9664f, 8a6a4c) number about
  2,200 boxes. Their triangles are at most 12 per box, so under 30 k in all (b4896a alone is 5.5 k), under 1 % of the box triangles. Brick is already a texture (`look.rs`, `Layer::Block`); it is not geometry.
- Pale wall colours (e9e5da, e8e2cf, d9e4de, e8d9c0, efd2c4, e4dcc2, f0e3cf) come to about 1.42 M triangles, about 37 %. Of them,
  e9e5da is 627 k triangles, of which 616 k are in boxes thinner than 0.15 m: thin wall plates, not relief.
- The largest classes are not walls: 3c464b (asphalt, 992 k triangles) and 41575f (646 k, 98 % thin; still unidentified, to
  check before any decision).
- Stone and rim colours (8d8a82, b9ad93) are not in the census list, which shows only colours with 200 or more boxes, so they
  have under 200 boxes each. Lintels and joints are not modelled as boxes in any quantity.

What a normal map could save: at most the thin plates of pale walls, about 616 k triangles, 16 % of the box triangles. That
is the only real candidate; the rest of the brick is already texture.

What it would cost: a normal-map sample and lighting on every wall pixel, in the retro shader, on Low and on HD 620. Not
measured. A normal map keeps the silhouette flat, so joints shade but do not cast depth; any depth at the edge of a wall would
still need geometry.

Lessons from the murals that apply here:
- Brightness: the shader doubles a texel, so a detail texture must be stored at half brightness, as the paintings do (`ink`).
  The same applies to a normal map that is read as colour.
- Distance: detail finer than a pixel shimmers. The mural flicker was this; a normal map at 40 m would shimmer the same way unless
  its mips are averaged in the stored space (as the skin mips are).
- Dither: the 32-level quantisation and Bayer dither will dither the lit normals too. Test it, not assume it.

glTF: `bevy_gltf` 0.20.1 ignores `normalTexture.scale`: `src/loader/mod.rs` line 1300, `// TODO: handle normal_texture.scale`.
It does not matter while the brick is our own shader; it matters if a relief is imported through glTF.

Recommendation: **do not build brick relief yet.** The saving is at most 616 k triangles, and the frame-time pairs on Low showed
that 12 % fewer triangles gave no measurable gain. Measure first: one street of pale-wall houses, before and after, with frame
pairs on Low and HD 620 and the lit-normal shader cost, and only then decide.
