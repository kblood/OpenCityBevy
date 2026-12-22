# The look

One small picture (180, 270 or 360 lines), 5 bits a colour, a 4 x 4 dither, corners that snap a little. All of that stays. This page
says what was weak in it, what was added, and what each addition costs.

## The ten weakest points before this round

1. Night was one flat navy; the street lamps gave no pools and their bulbs no shine.
2. No coloured light at night: twelve neon signs in the whole city, all on tower tops, and nothing glowed onto the street.
3. Huge blank walls right beside the player.
4. The ground was the same everywhere: empty squares, pavements and car parks without a lid, a drain or a stain.
5. Rain only turned everything grey; no street looked wet or mirrored anything.
6. Dusk was one pink wash without warm against cool.
7. The day sky was flat, far towers were pale slabs, and there was hardly any haze over the sea.
8. Water had scraps of foam strewn evenly, none at the quay, the piles or along hulls; at night it was black.
9. Trees were the same still lumps; there was not one palm, and no wind.
10. Roofs seen from the air were empty beige plates.

## What there is now, and what it costs

No render pass was added. "Draws" are draw calls more than before.

| Addition | Where | Passes | Draws | Memory |
|---|---|---|---|---|
| Neon signs, tubes and pools of light from signs and shop windows | `signs::city`, `dress::bake_signs`, binding 7 of `Retro` | 0 | 0 | 4 MB texture (1024 x 1024 RGBA) |
| Cone and halo of a street lamp | `citymesh::lamp`, `CONE` and `HALO` in retro.wesl | 0 | 0 | 8 vertices in the one lamp mesh |
| Wet streets that mirror signs, lamps, cars and signals | `mirror()` in retro.wesl (1, 3 or 5 samples), streaks in sky.wesl | 0 | 0 | none; at most a few hundred quads in the frame's shapes |
| Sky bands, round stars, sea haze, rays of a low sun (High) | `sky()`, `haze()` in the shared shader block | 0 | 0 | none |
| Foam at walls and hulls, streaks of light on water | water.wesl | 0 | 0 | none |
| Posters, paintings, pipes, fans, cables, awnings, roof machines, lids, stains, leaves | `src/dress.rs`, in the meshes of the chunks | 0 | 0 | three texture layers, 262 KB with mips; small things at most 420 faces (34 KB) a chunk |
| Palms by the water and here and there | `citymesh::add_palm` | 0 | 0 | about 130 triangles each, in place of a tree |
| Bullet marks | `Pool::hole`, shares the 320 marks | 0 | 0 | none; at most 4 a frame |
| Exhaust, dust, spray, leaves | `wheels`, `wind`, share the 512 bits | 0 | 0 | a list of the crowns, 26 KB, and a map of the paving, 130 KB |
| Outlines (setting) | assets/sky/lines.wesl on the plate that lays the picture on the window | 0 | 0 | none: it stands in for the plain plate; five texel reads a window pixel |

Bounds of the work each frame on the CPU: `wheels` runs seven times a second for the six nearest cars (two in Low); `wind` looks at
96 trees ten times a second and only in wind; `holes` casts at most 12 rays a frame, and only when somebody shoots.

## The three quality steps

| | Low | Middle | High |
|---|---|---|---|
| Fog and with it the city drawn | 70 % as far | normal | normal |
| Small things seen to | 80 m | 125 m | 160 m |
| Samples of a wet street's mirror | 1 | 3 | 5 |
| Streaks of car lamps, signals, signs and quay lamps on wet ground and water | none | yes | yes |
| Light in the air under street lamps and round their bulbs, glow of signs in the mirror | no | yes | yes |
| Shadows of the clouds on land and water, uneven walls and pavements | no | yes | yes |
| Leaves and crowns in the wind, finer waves | no | yes | yes |
| Rays of a low sun | no | no | yes |
| Cars that throw dust and spray | 2 | 6 | 6 |

Outlines and dithering are settings of their own. A script sets them with `quality 0|1|2` and `lines on|off`.

Streaks on wet ground end 45 m from the eye and get narrower towards it, so the signs of a row lie side by side; streaks on water go on.
The cone of a street lamp fades nearer than 20 m and is gone at 6 m.

Low pays for the one thing it has more than before, the light of signs on the ground, by looking up only grass twice.

### Measured

RX 7900 XTX, picture 640 x 360, the mean of five places (rain and night at the shops and in the street, day at the bay), in ms:

| | Low | Middle | High | Middle with outlines | main before this round |
|---|---|---|---|---|---|
| Whole frame | 3.99 | 4.18 | 3.92 | 3.87 | 4.73 |
| The card's part | 0.98 | 1.02 | 1.06 | 1.03 | 1.06 |

The steps lie closer together than two runs of the same step do, so on this card their cost cannot be told apart: the processor sets the
pace. main had other content and another load on the machine; the numbers say that this round is not slower, not that it is faster. What
the steps save on a small card is still to be measured there.

## The order in which the picture is made

Everything reads one block of 29 rows (`oc_sky::wants::BLOCK`; the water the first 28); the last numbers of some rows are switches: `beam_dir.w` quality,
`wet.w` outlines, `fall.w` the colour of photo mode. Whoever writes a row leaves the switch in it alone.

1. The hour and the weather fill the rows, then the head lamps, the search light and the settings (`stage::show_world`).
2. The murk under water goes over them last (`Veil::over` for the city and the sky, `Murk::dim` for the water).
3. Each shader works out the light and the fog, then `finish()`: the colour of photo mode, then five bits with the dither.
4. The outlines are drawn on the finished picture, on the window by `lines.wesl` and in a photo by `look::draw_lines`.

With a switch at 0 its step returns the picture as it got it.

`scripts/play/look.txt` shows every weather at three hours in the same three places, each quality step and the outlines there with
their frame times, telling places, the colours of photo mode, and what could be in somebody's way.
