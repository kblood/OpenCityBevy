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

Middle and High draw in one render pass more than Low, Bevy's own for what is blended: water, smoke and light. "Draws" are draw calls more
than before.

| Addition | Where | Passes | Draws | Memory |
|---|---|---|---|---|
| Neon signs, tubes and pools of light from signs and shop windows | `signs::city`, `dress::bake_signs`, binding 7 of `Retro` | 0 | 0 | 4 MB texture (1024 x 1024 RGBA) |
| Cone and halo of a street lamp | `citymesh::lamp`, `CONE` and `HALO` in retro.wesl | 0 | 0 | 8 vertices in the one lamp mesh |
| Beam of the police helicopter's searchlight | `citymesh::searchlight`, `SEARCH` in retro.wesl | 0 | 3 while it is lit, else 0 | 32 vertices |
| Wet streets that mirror signs, lamps, cars and signals | `mirror()` in retro.wesl (1, 3 or 5 samples), streaks in sky.wesl | 0 | 0 | none; at most a few hundred quads in the frame's shapes |
| Sky bands, round stars, sea haze, rays of a low sun (High) | `sky()`, `haze()` in the shared shader block | 0 | 0 | none |
| Foam at walls and hulls, streaks of light on water | water.wesl | 0 | 0 | none |
| Posters, paintings, pipes, fans, cables, awnings, roof machines, lids, stains, leaves | `src/dress.rs`, in the meshes of the chunks | 0 | 0 | three texture layers, 262 KB with mips; small things at most 420 faces (34 KB) a chunk |
| Palms by the water and here and there | `citymesh::add_palm` | 0 | 0 | about 130 triangles each, in place of a tree |
| Bullet marks | `Pool::hole`, shares the 320 marks | 0 | 0 | none; at most 4 a frame |
| Exhaust, dust, spray, leaves | `wheels`, `wind`, share the 512 bits | 0 | 0 | a list of the crowns, 26 KB, and a map of the paving, 130 KB |
| Shadows of people, animals and cars | `src/shade.rs`, `moving_shade()` in retro.wesl, binding 9 of `Retro`; the same in water.wesl, binding 3, for sand, jetties and decks | 0 | 0 | twice 2.8 KB sent a frame: 16 shapes of 32 x 32 bits |
| Round, leafy tree crowns | `Builder::leaves`, `CROWN` in retro.wesl | 0 | 0 | 165 vertices a tree less than before |
| Meadows: green and dry stretches, worn spots, flowers, blades that stand up (High) | `meadow()` in retro.wesl | 0 | 0 | none |
| Glass that mirrors a street and the sky | `glazing()` in retro.wesl | 0 | 0 | none |
| The bottom shining through shallow water | `bed_through()` in water.wesl | 0 | 0 | none |
| Light on fur and feathers, small animals drawn larger far away | `look::furred`, `TAG_FUR`; `oc_wildlife::batch::grown` | 0 | 0 | none |
| Panes of the bus shelters, timetables, a map; the two booths on the plaza with a machine for drinks, a board and an awning; bills on lock-ups | `oc_sky::signs::stops`, `art::street`, `join::shapes::bills` | 0 | 0 | none to speak of: the atlas of the signs now ends where it is used, about 1030 rows of 1024 |
| Smoke, fire, light on the road, glow of cars and signals, streaks and marks that are blended, not dotted | `SkyMaterial::soft`, `Shape::sort`, `sheer()` in sky.wesl | 1, with the next | 0 | a second copy of the uniform, half a KB |
| Water one sees through | `WaterMaterial::sheer`, `sheer()` in the water's draw.rs | see above | 0 | none |
| Rooms behind lit windows | `chamber()` in retro.wesl: one ray through a box, for lit panes only | 0 | 0 | none |
| Bare land with dust and weeds | `waste()` in retro.wesl | 0 | 0 | none |
| Far things that fade into the sky behind them | `far_air()` in the shared shader block | 0 | 0 | none |
| Outlines (setting) | assets/sky/lines.wesl on the plate that lays the picture on the window | 0 | 0 | none: it stands in for the plain plate; five texel reads a window pixel |
| Less light of the sky in narrow places | `citymesh::with_air`, the green half of binding 10 of `Retro` (R8 became RG8); `retro.wesl` | 0 | 0 | 4 MB more; a quarter of a second while the city loads. Middle and High |
| Strong light that fades out softly | `film()` in `finish()`, the shared shader block | 0 | 0 | none |
| Snow that falls | the mesh of the rain, `rain_at` in sky.wesl; `Kind::Snow` in `weather.rs` | 0 | 0 | none |
| Snow that lies on ground, roofs, trees, parked cars and piers | `snow_on()` in retro.wesl, `citymesh::bake_roofs`, binding 10 of `Retro`; water.wesl | 0 | 0 | 4 MB texture (2048 x 2048 R8): how high the highest roof over a place is, so that none lies under it |
| Tracks of wheels and feet in it, breath | `crates/oc-sky/src/snow.rs`, `winter` in its plugin, `MIST` in sky.wesl | 0 | 0 | 400 marks at most, in the frame's shapes |
| Winter clothes | `Looks::in_winter_clothes` in `crates/oc-figures/src/looks.rs` | 0 | 0 | none: up to 10 triangles more a person |

Bounds of the work each frame on the CPU: `wheels` runs seven times a second for the six nearest cars (two in Low); `wind` looks at
96 trees ten times a second and only in wind; `holes` casts at most 12 rays a frame, and only when somebody shoots; `shade::cast` lays
at most 16 things within 48 m on the ground, the nearest three every frame and a quarter of the others. `winter` runs ten times a second
and only in the cold, for the seven nearest people and the three nearest cars; the marks they leave are drawn within 30 and 80 m.

A material must stay as it was made. When one changes, Bevy extracts, checks and binds every mesh that wears it again, in that frame.
So the numbers that differ from frame to frame are not in the materials but in a resource `Live`, one each in `src/look.rs`, the sky's
`plugin.rs` and the water's `draw.rs`, and go from there straight into buffers that the materials hold.

A marker on some of the meshes that wear a material belongs beside Bevy's tables (`#[component(storage = "SparseSet")]`, as `Sheer`). In a
table it makes a second one of them, and the systems that look for changed meshes every frame start tasks for each table by itself.

At night light brighter than 1 is toned down, so that lamps and torches on one spot do not burn the paving out. The dark under a thing
that moves comes after that: before it, a street lamp took it away again.

Without snow a pixel pays one comparison for it. Where it lies, a pixel that looks up reads one texel more and at most two noises, none
where it lies thick on roofs, grass and pavements, and does without the meadow, the wear of the paving, the puddles and the mirror of a
wet street, which it covers. The crown of a tree reads nothing for it: it is white by which way its leaves look.
`scripts/play/snow-cost.txt` measures it. On High an RX 7900 XTX works 0.47 ms on a picture of the same street under a clear sky, 0.45 ms
while it snows and 0.48 ms when snow lies (three runs of three readings each).

Snow is nearly as bright as a picture can be, so its light is held back at the end: up to 0.80 (0.50 at night) it is as the sums say, and
above that it comes near 0.97 (0.76) without reaching it. Its grain goes on it after that and is seen in full sun too. Street lamps burn
by day while it snows; on snow they count a tenth then, on anything else a third.

Civilians who come in the cold are dressed for it. Those who are there already change, and back after the thaw, one a frame, only when they
are out of the picture or 80 m away.

Where light lies on the picture as dots (`CONE`, `HALO`, the streaks of a wet street) it goes through one rule, `melted()`: more dots, each
less bright, with the same sum. A few full dots look like a grid.

The card blends what one sees through, on Middle and High and without outlines, whose lines need to know from alpha what every pixel is;
else it is drawn in dots, by `Picture::blends`. In this order:

1. The sea and the lake, which write their depth.
2. The light in the air of the street lamps, the glass and turning blades of aircraft and the glass of boats, the farthest mesh first.
   The lamps of a square of 320 m are one mesh (`src/join/lamplight.rs`), sixteen for the city; by day and beyond the fog a square is
   not drawn, and one is made anew when a lamp in it falls. All but the boats have a `Sheer`, for which `thin` in `src/stage.rs` picks
   the material: a second one whose `soft` asks for the blended program of `retro.wesl` (`@if(SOFT)`), so walls and streets pay nothing
   for it. Where nothing is blended it is the very material of the city, not one like it: that alone cost the card 0.01 ms in Low.
3. The glow round neon signs, their streaks on wet ground and the panes of bus shelters: of each square of signs what is sheer is a mesh
   of its own (`Shape::take_sheer` in `oc-sky`).
4. Smoke, fire, sparks and the light of cars and signals, the frame's own mesh of the sky crate: its quads from the farthest to the
   nearest, marks on the ground before all others.

Blended puffs hide more together than dots do, for those of two puffs are the same pixels; `Pool::veil` reckons with that, and smoke never
hides more of the picture than it did.

### The first picture

A shader is built for the graphics card when something is first drawn with it, on a thread beside the game; until then Bevy leaves out
what wears it. The driver keeps what it built, so this happens once, on the first start of a version that changed one. The game has
four: `retro.wesl` for the city, people and cars, `sky.wesl`, `water.wesl` and `lines.wesl`. The loading screen stays until all are built
(`src/warm.rs`), and at most 30 seconds after the city itself is there. So that they are asked for at once, something of each is drawn
while the city loads: the land beyond the city, a street lamp's light, a quad without a size in the crates of the sky and the water, one
dot behind the HUD. What is blended is a program of its own, and so is the city in Low; both are asked for in the same way, whatever the
quality is, for it may change at any time, and without its program the city would be missing from the picture until it is built.

Rain, snow and the night are numbers for these four, so nothing is built when they come. A new material belongs into `WANTED` in
`src/warm.rs` and needs something that is drawn from the start. What is built later all the same stands in the log ("a shader is built
while the game runs") and in `smoke.json` under `shaders`; for one of the four the smoke run fails. `scripts/play/first-picture.txt`
takes the very first picture; with `MESA_SHADER_CACHE_DISABLE=true` every start on Linux is a first one. After the start this costs a
look at the length of a list for each picture.

### Matt and shiny, and the sun through leaves

In Middle and High; Low has neither. `scripts/play/look-surfaces.txt` takes the pictures.

- What a skin is made of is written in the alpha of its texels when it is loaded (`MADE_OF` and `made_of` in `src/look.rs`): paint, matt
  plastic and rubber, bare metal, chrome, glass. No texture and no binding came to it. `surfaced` in `retro.wesl` gives each its own mirror
  and its own light of the sun: small and sharp on chrome and glass, wide and weak on what is matt, wider the farther off, so that it does
  not jump. The street in paint has much of the paint's colour, and glass keeps besides the light of the sun of the baked shadows, which
  draws its streaks. Bumpers and rails are round and what is tall is flat, `round_off`. A damp street has the mean of the sky and a puddle
  its picture.
- `lit_through` adds the sun from behind to leaves, palms, hedges and cloth (`CLOTH`, awnings and stalls), towards the eye that looks into it.
  Clouds, fog and night take it away with `disc.w`, and four looks at the height of the roofs say whether the sun gets there.
- A program keeps room for its longest part in every dot, also where it skips that part. With all this it needs 60 registers of the card
  and not 48, and an RX 7900 XTX works on 24 groups of dots at once and not on 32; Low would have paid 0.015 ms for what it does not show.
  So Low draws the city with a program of its own (`Retro::low`, `@if(LOW)`), in which `quality()` is a plain 0 and the compiler leaves out
  the rest. `choose_program` in `src/stage.rs` changes it with the quality. In a browser there is one program for all.
- The sky in all that mirrors is made in one place and last (`Seen`), and what a thing is made of is the whole part of `shine`.

### Narrow places and strong light

`scripts/play/look-light.txt` takes the pictures.

- While the city loads, `with_air` looks from the ground in twelve directions over the roofs and writes how much of the sky is seen. The
  light that comes from the whole sky is weaker where little is seen, down to a bit over half; the sun and the lamps are not touched. A
  wall takes what stands 1.3 m before it. It fades out between 3 and 16 m over the ground, and at night most of it.
- `film()` leaves everything up to 0.82 as it is and bends what is stronger towards 1, a little whiter as it comes near. Before, one
  colour after the other was cut off, and a lit pavement at sunset turned into one flat yellow.
- Together they cost nothing that can be measured: on High an RTX 3080 Ti took 1.51 ms a picture with them and 1.54 ms without, less than
  two runs of the same version lie apart.

### Sharp and blurred

`scripts/play/look-focus.txt` takes the pictures.

- Only in photo mode, where one asks for it, and in close pictures of a sequence on Middle and High. Never while somebody plays.
- While something is blurred every shader leaves in alpha how far each pixel is (`far_id`), or with outlines what it always leaves there.
  What the card blends keeps the distance of what lies behind it.
- The plate (`assets/sky/lines.wesl`) spreads each pixel over a disc, 64 looks a pixel. Nothing from behind runs over somebody sharp.
  `draw_plate` does the same on the processor for a picture that is saved.
- A sequence is sharp at whoever stands nearest to its middle. The nearer they are and the longer the lens, the softer the rest.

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
| Things with a shadow of their own shape; the others have the round one | none | the nearest 8 | the nearest 16 |
| Smoke, fire, light of cars, signals, street lamps and neon signs, shallow water, glass and turning blades blended; else dots | no | yes, without outlines | yes, without outlines |
| Rooms behind lit windows, weeds and dust on bare land, far towers in the colour of the sky behind them | no | yes | yes |
| Tufts and frayed edges of tree crowns; a street and the sky in glass; the bottom in the pixels of shallow water; light on fur | no | yes | yes |
| Meadows with dry and worn stretches and flowers | no | yes | yes, and close by the grass stands up |
| Cars that throw dust and spray | 2 | 6 | 6 |
| Flakes of snow | 40 % | 70 % | all |
| Edge of the snow that lies | by the grain of the picture under it | patches | patches |
| Tracks in the snow, breath in the cold | no | yes | yes |
| People in the street downtown at noon | 60 | 110 | 150 |
| Cars that drive | 16 | 26 | 34 |
| Parked cars at most; places in use | 95; about half | 160; all | 220; all |
| Guests of beach, club, market and fair, in all and at one | 18, 12 | 30, 20 | 40, 26 |
| Wild animals: groups, heads | 4, 17 | 6, 26 | 8, 34 |
| Flocks that sit in trees and on wires | 3 | 6 | 8 |
| Flocks of pigeons, gulls and herons in the city | 1 each | 3, 2, 2 | 3, 2, 2 |
| Schools and single fish in open water | 2, 3 | 3, 4 | 4, 5 |

The counts come from `oc_contract::Plenty`, which core copies from the settings. People of missions, side stories, police, rescue and
army are never fewer. When the level falls, people and cars go only behind the camera or behind something solid, a few at a time and
from 40 m on; guests of a place walk away; animals stay until the player is far off. When it rises, newcomers appear unseen too.

**People and cars** is a setting of its own beside the quality: Automatic has as many as the quality says, Full as many as High,
Fewer as many as Low. With Automatic in both rows the game may thin the streets and leave the picture as it is (below); the row then
says "Automatic (Fewer)". A quality chosen by hand has all its people unless the player says otherwise. A script sets it with
`streets automatic|full|fewer`; without that its streets are as full as its quality.

**Automatic** starts at Middle for a new player. Choosing it in Picture settings starts measuring at the current level. The row
shows the active level, and the next session starts there. The game measures CPU work before its frame limiter and GPU work
where the renderer provides timestamps. Time waiting for the frame cap or vertical sync is excluded from work. The budget is
16.7 ms at 60 FPS and 33.3 ms with the 30 FPS cap. On systems without GPU timestamps the game measures CPU work and looks for
steady frame delivery before increasing quality.

Five seconds in which the graphics card needs nearly the whole budget, and at least as long as the processor, lower quality one
step. If that brings less than 5% and the processor is the limit then, the step is taken back. The first increase requires
twelve seconds of headroom, and later increases require forty. The game waits eight seconds at startup and after a change. If it
lowers a level, it stays below that level until the next session or until Automatic is selected again. A single hitch does not
change the setting.

Where the processor is the limit, or nobody can tell because there are no GPU timestamps, fewer people and cars may help. So
after fifteen seconds of frames that are too slow, the streets get as few as at Low, and the picture stays. Fifteen seconds
before it are compared with fifteen of the trial, second by second and by their medians. The trial begins with 25 seconds that
do not count, because people and cars leave only where nobody sees them. It is kept if frames got at least 12% shorter or are
inside the budget now. If it brought less, the picture goes to Low as well, and both together are compared with the frames from
before. If the streets were kept thin and frames are still too slow, Low is tried by itself in the same way. What does not help
is taken back, and the next trial waits until frames take 1.4 times as long as before that one. After a trial was kept, one step
back up opens once in a session: a fast computer had a load that passed. For two minutes the processor has to need at most 70%
of the budget, or at most 60% of what it needed before the trial (never more than 85% of the budget; an idle processor runs at a
lower clock, and the same work takes longer there). Before a better picture the card may need at most 70% too. A busier second
costs ten calm ones, not all of them. Low goes back first and then the streets, which fill at the usual pace of an increase.
What is only tried is not kept for the next session.

On a laptop with an Intel HD 620 the game's side of a frame at High takes 11.1 ms with full streets and 9.5 with fewer people
and cars, and at Low 9.6 and 8.3. The graphics card gains nothing from them (`scripts/play/quality-streets.txt`).

Where the processor has been too slow for five seconds, the small map is drawn 15 to 20 times a second and not in every frame.
It stays as a whole, with arrow, streets and marks, so nothing on it slides. In a bend at 65 km/h it is one or two of its dots
behind at most. While the view turns, the HUD then takes 0.34 ms of a frame on a laptop with an Intel HD 620, and 0.60 before.
It goes by the processor alone, so it does so with a quality chosen by hand too (`scripts/play/small-map.txt`).

Loading, menus, films and an unfocused window pause measurement. In a mission, job or active goal the game may lower quality to
keep the controls responsive. It starts counting headroom for an increase after the objective ends. A manual quality selection
stays fixed, including in settings files that predate Automatic. Scripts, bots and benchmarks keep their requested quality.
See `scripts/play/quality.txt` for a fixed-quality comparison.

### The offer of a steady 30

Where a frame takes 22 to 30 ms for a minute and Automatic can do nothing more about it, 30 pictures a second at even intervals look
calmer. The game offers that once (`src/limit/steady.rs`): on foot, standing still, with no mission, chase, film or page open. The player
decides; "no" is chosen beforehand, and closing the question is a no as well. It never comes again (`asked_steady` in the settings
file). The limit can be changed at any time under Settings, Picture, Frame limit. A script sees the offer only after `offers on`.

### What a step down brings

Intel HD 620 with a processor of 2 cores and 4 threads, the same street, milliseconds a frame (`quality-limits` twice and
`quality-limits-army` once, each quality twice in a play; the means):

| | High | Middle | Low |
|---|---|---|---|
| Frame, quiet | 17.6 | 15.8 | 10.8 |
| of it the game's side of the processor | 10.0 | 9.3 | 7.7 |
| the card | 16.8 | 14.9 | 10.0 |
| Frame, with the army | 15.8 | 14.5 | 11.0 |
| of it the game's side of the processor | 9.6 | 9.5 | 8.4 |
| the card | 15.0 | 13.7 | 10.2 |

The card is the limit here, and a step down helps. The processor gains only from the smaller number of people and cars, and
nearly all of that at Low, so Middle is not worth a trial. The same street twice differs by up to 6%.

In `quality-slower` every frame has three times the game's own work on top, which shrinks with the people and cars. Frames took
23.4 and 23.0 ms at High and 19.5 and 19.7 ms in the trial, so Low has to be kept. `quality-fading` shows how the gain comes:
22.5 ms at High, then 18.9, 19.0, 18.9, 17.7, 17.4 and 17.5 ms in the six times ten seconds after the step (medians).
`quality-choice` adds a load that no quality takes away, and Low has to be taken back. With 17 ms of it Low brought 6 to 9%,
which the noise can carry over a limit of 10%, as it did in one of three plays; so the limit is 12%, and the play adds 30 ms.

### Measuring overhead

The renderer's timers cost each frame in which they run. They run in eight frames of each second, only with Automatic chosen, and
never in a menu or a film. Choosing Automatic during play switches them on at once. The aim is 0.2 ms a frame on average with
Automatic, and nothing that can be measured with a quality chosen by hand.

Run the same build and the same route back to back on the same machine. `off` leaves the sampler and the render diagnostics out.
`fixed` is what a player has who chose a quality by hand: everything is there and nothing measures. `measure` runs the sampler and
the decision at the script's fixed Middle setting. On the farm, `quality-off`, `quality-fixed` and `quality-measure` in
`OPENCITY_SMOKE_ONLY` do the same.

```sh
./OpenCityBevy --play scripts/play/auto-quality-cost.txt --draw --limit 120 --auto-quality off --out test-results/quality-off
./OpenCityBevy --play scripts/play/auto-quality-cost.txt --draw --limit 120 --auto-quality fixed --out test-results/quality-fixed
./OpenCityBevy --play scripts/play/auto-quality-cost.txt --draw --limit 120 --auto-quality measure --out test-results/quality-measure
```

`scripts/play/auto-quality.txt` with `--auto-quality on` lets Automatic choose from Middle on, without a window: whether it steps,
when, and what a frame takes before and after. It is meant for a slow graphics card (`auto-quality` in `OPENCITY_SMOKE_ONLY`).

Compare the mean, p95, p99 and worst values in matching `FRAMES` rows of each `play.log`. The options also work in a windowed
game. Use the same quality on all runs. The script leaves the `card` command off so the baseline has no render diagnostics.

Outlines and dithering are settings of their own. A script sets them with `quality 0|1|2` and `lines on|off`.

Streaks on wet ground end 45 m from the eye and get narrower towards it, so the signs of a row lie side by side; streaks on water go on.
The cone of a street lamp fades nearer than 20 m and is gone at 6 m.

A box with the code `LAMP` glows all over, so it is a lamp and never a sign. A sign is a plain board, and its letters are a row of
`assets/sky/signs-places.json`: at night they shine and their panel a little. `src/join/signs.rs` finds boards that shine and say nothing.
Letters that the night would hide, as dark ones on teal, are dark by day and light while the sign is lit (`oc_sky::art::turns`).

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

`scripts/play/look-twelve.txt` takes twelve views and three of them in Low as well, to lay two versions side by side; what they are to
show is in `docs/LOOK-REVIEW.md`. `scripts/play/look.txt` shows every weather at three hours in the same three places, each quality step and the outlines there with
their frame times, telling places, the colours of photo mode, and what could be in somebody's way.
