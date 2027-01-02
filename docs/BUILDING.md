# Building on your own plot (`oc-build`)

This is the crate for owning a plot and building on it: the eight plots for sale, the shells and modules, the shapes they are made of,
the stages the work goes through, and the save. It is plain Rust with no engine, except the plugin behind the feature `game`.
Plan: `OPENCITY-EJENDOMME.md` (packages E3, E4, E7a, E15, E17; E7b is the stages).

## What is in the crate

| Module | What it does | Tests |
|---|---|---|
| `plots` | Eight plots for sale: place, size, turn, driveway, price, the lots `fill` must give up | Plots are on the ground and clear of roads, boxes and each other; a bought plot is cleared from the running town once out of sight (`plugin` tests) |
| `shells` | Shells S/M/L (8×10, 12×14, 16×20 m), floors, garages, workshop, pool, jetty, stone walls, roof, fittings; fit and refusal rules with reasons; price and hours; offers; refund | Each rule has a test; refusals say what to change |
| `shape` | The boxes a build is made of, with materials for drawing and collision; door openings; stairs one step at a time; the walk over the boxes | Every allowed build walks from the pavement to every room and fitting (`tests`) |
| `stages` | The job from one build to another, one box at a time, in working hours 07–18; the van, the crane and 2–4 workers | Minutes, hours, the day, the workers, the roof off before a floor goes on, demolition order |
| `save` | Owned plots, builds and the job under way, with serde defaults; sorted, so the same game gives the same text | Round trip, old and small saves, pieces equal to all at once, refusals |

`cargo test -p oc-build` runs in about 20–40 s (debug). The full product of every combination on the roomiest plot is `#[ignore]`d;
run it with `cargo test -p oc-build -- --ignored`.

## The plots

Coordinates are world metres from the Port Wren export (`temp/bevy-bonnet/assets/city`, seed 1704) and the Larkhaven export for
Harrow Point. `drive` is the driveway from the front edge to the kerb.

| Id | Name | Town | x, z | Size (wide × deep) | Turn | Drive | Zone | Price | Clears |
|---|---|---|---|---|---|---|---|---|---|
| `fuel-row` | Fuel Row | Port Wren | -328, -269 | 36 × 30 | 3 | 0.9 | Corridor | $1800 | Site |
| `works-road` | Works Road | Port Wren | -31, -267 | 40 × 30 | 3 | 1.3 | Corridor | $1800 | Site |
| `cellar-street` | Cellar Street | Port Wren | 36, 221 | 40 × 30 | 2 | 6.9 | Downtown | $2500 | Site |
| `tide-gardens` | Tide Gardens | Port Wren | 275, 26 | 34 × 20 | 0 | 0 | Downtown | $2200 | Plots |
| `sawgrass-gap` | Sawgrass Gap | Port Wren | 477, 155 | 22 × 36 | 1 | 0 | Downtown | $2500 | Plots |
| `alder-lane` | Alder Lane | Port Wren | -255, 235 | 34 × 24 | 0 | 0 | Midrise | $1400 | Plots |
| `lantern-end` | Lantern End | Port Wren | 320, -226 | 16 × 24 | 2 | 0 | Suburb | $1000 | Plots |
| `harrow-point` | Harrow Point | Larkhaven | 2340, 148 | 30 × 40 | 1 | 0 | Downtown | $2000 | none |

### What changed from the plan, and why

- **Harrow Point moved** from (2335, 139) to (2340, 148), about 10 m. At the planned spot a road runs 1.6 m from the front, and a car
  park and three boxes stand inside. The new spot has the road 8.5 m away and nothing in the way. The scan that found it is
  `city_tests::scan_larkhaven` (ignored; it prints the candidates).
- **Road distance is measured from the front edge's middle**, not from the lane's centre as the plan did, and it must be within 35 m.
  Alder Lane and Lantern End are 9 m and 6.5 m from the road measured like that, so both still pass.
- **Prices are my choice.** The plan's table I worked from has no prices. They rise with zone and size, and the test
  `a_quiet_plot_costs_less_than_one_in_the_middle_of_town` checks that order. If the plan has a price list, replace these numbers.
- **Clearing**: a plot lists the `fill` lots it gives up (`Site` for the building sites, `Plots` for the garden plots). Harrow Point
  lists none. I did not check whether fill puts anything on it in the Larkhaven export.
- **Water**: no plot is waterside yet, so a jetty is always refused. Its cost stays in the rules so the number is ready.

## Stages and time

- One step adds or removes one box. The hoarding goes up first (1 hour) and comes down last (1 hour). That is my addition; the plan
  did not count it.
- Minutes are the module hours of `shells::cost`, spread over the boxes of each stage. A floor is four hours: three for its walls and
  floor, one for its stairs. The store room is three hours (my proposal, not in the plan's list).
- The day is 07:00 to 18:00. Work minutes are counted only in working time, so nobody works at night.
- Upgrades and demolition use the same steps: what is not wanted comes down top first, then what is new goes up bottom first. A roof
  comes off before a floor goes under it.
- Demolition pays `40 %` of the price of what stands, less a fee of $300 (never below zero). The fee is my number; the plan said
  "40 % back", and I could not confirm the fee from the plan.
- A roof is what makes a build *finished*. Fittings need a roof.
- **Clock jumps count as work.** When the clock jumps by more than half an hour in one step (a bed, a ward, a cell, or the `hour`
  debug step), the working hours it skipped are worked at 60 work-minutes each. A night asleep counts for nothing. A loaded save
  is not a jump: the first step after a load is taken as the start.
- **Stage notices.** When a plot's work reaches a new stage, one short line goes to the notice path: `Crew at <plot>: <stage>.`
  Each stage is told once, and a loaded save does not tell its current stage again.

## The crew and the van

- The crew are the game's own figures (`MakePerson`, with the firefighter look: turnout with yellow trim and a helmet, standing in for
  hi-vis). The van is `tolvan_box` from `assets/cars` (`MakeCar`, guided, painted `0x3e5a5e`). Core draws and walks them, as it does
  the other service people and vehicles.
- They appear only where the player cannot see them: the traffic spawn rule (`unseen`: outside a 70° cone of the view, or behind
  solids). With no view, they count as unseen.
- The van parks at the kerb. The crew get out by its doors (`GetOut`), walk to their spots, and work. At six they walk back and get
  in (`GetIn`), and the van leaves once they are in, or after `LEFT_WAIT` (60 s).
- The crane is built of parts: base, tower, cab, jib, counter-jib, cable and hook. It shows in the storey, stair and roof stages.

## Crew at the walls (plan)

The owner's rule: a piece goes up only when a builder stands within 2 m of it and works on it; nobody is carried by the clock alone.
Four steps, each with one short play and six side frames:

1. Spots and order: for each piece, or a group of neighbours that go up together, a standable point within 2 m, computed from the
   existing collision and navigation (ground outside, floor inside, stair treads, scaffold). Pieces are ordered so that the crew goes
   round the house and does not run back and forth; three builders share the groups. Test: `every_piece_has_a_builder_within_two_metres_as_it_goes_up`
   and its list of the rest.
2. Trigger: a piece appears when a builder has arrived and worked on its spot. The clock sets how many pieces a day may bring. If
   nobody sees the site, the clock alone decides, as now. Arriving in the middle of a day finds the crew at the current spots.
3. Scaffold and ladder: above reach from outside, one scaffold with a ladder on each side, part of the stage, taken down at the end.
   The roof is worked from the scaffold's top deck. Climbing uses the existing ladder action; nobody glides or teleports.
4. Carrying: reuse the existing carry poses (boxes, suitcases, the raid's books, couriers) from the pile to the spot, every few pieces.
   Work poses reuse the hammer, kneel and lay ones. Inside rooms, fittings nobody can see from outside or inside may still go up by
   the clock.

Roof-on picture: in the last step, framed from 1.5 times the roof edge height, aimed at two thirds of it.

## Hooks needed from the other crates

These are not built. Nothing in `oc-economy`, `oc-interiors`, `oc-city` or `oc-contract` was changed.

### `oc-economy`
- **Buying**: the purchase must take `Plot::price` from the wallet first, then call `Save::buy`. Needs `Wallet::spend` (exists in `oc-contract`).
- **Refund**: demolition pays back `stages::Plan::money` (negative). Needs a credit call on `Wallet` (a deposit), which does not exist yet.
- **Shops**: `Offers::shop_takings` (per day, $300–$600 by size) must become a `Till` in `shops.rs`, with its takings added in `Estate::morning`.
- **Clubs**: `Offers::club_takings` ($900 a day) goes into the same daily takings.
- **Garages**: `Offers::garage_places` must add places like `garage.rs`'s `GARAGES`.
- **Beds**: `Offers::bed` must count as a home in `house.rs` (rest and save).
- **Parking for the van**: `parking.rs` should hold the kerb spot the van uses (`stages::van`).

### `oc-interiors`
- **Rooms**: a finished build gives `shape::Shape::places` (names: `front door`, `hall`, `left room N`, `right room N`, `back room N`, the
  fittings, `garage N`, `workshop`, `pool deck`). Each is a stand point; the room logic should use them.
- **Doors**: `Role::Door` leaves and the openings in `Tag::Ground`/`Tag::Storey` walls are the doors. The walk in `shape::walk` is the
  test oc-interiors also needs.
- **Fittings**: `Tag::Fitting(Fit::…)` are the things one uses (bed, till, bar, counter, shelves, …).

### `oc-city`
- **Clearing a bought plot** (done): `fill::fill_except` leaves a lot bare at load time (tested against the real city). In a running
  game `clear::take_out(city, ground)` takes out everything whose middle is in the plot's ground (boxes, trees, props, lamps, signal
  poles, flat paving and kerb runs); pavement and roads stay. `clear::put_back` restores it exactly. `collide::World::lift(ground)`
  and `unlift` do the same for the collision, by the world's own bit mask, so nothing is rebuilt. Tested against the real city.
- **When it happens** (`plugin.rs`, `clear_plots`): a plot is cleared once nobody's feet are on its ground and none of it is in the
  view's cone (the traffic's 70° rule, sampled on a grid). It is looked at every half second, and only while something is pending.
  The plots are kept in `Clearing`, with what each took out (`clear::Gap` and the lifted solids), so that a plot the yard no longer
  owns is put back the same way: a save loaded into a running game does both, in either direction (`plan_clears` runs when the
  yard changes). `Town`'s city and solids are edited in place; if some system still shares the city, it is copied once, at that
  moment. `wants::Changed` says so, and `stream::forget_cleared` releases the tiles' meshes: they are built again from the edited
  city when seen, or at once in a city that is all loaded. Meshes that were being built from the old city are dropped when they arrive.
- **Where nobody parks**: `oc_contract::Cleared` holds the grounds that are taken out. Core's `plan_parking` (at the town's start),
  `oc-police` and `oc-rescue` (their `usable` places) keep off them, and `src/join/solids.rs` copies the town's solids to the game again
  whenever the town changes. A car that is already parked on a plot is a body there, so it holds the clearing back until it drives
  away; nothing moves a parked car away.
- **Still holding the filling until a restart**: systems that kept their own copy of the city or of the solids from when they started.
  That is the `Arc`s taken from `Town` (`oc-animals`, `oc-birds`, `oc-wildlife`, the `stands` of `oc-missions`), the worlds and cities
  read from disk at start (`src/join/cash.rs`, `cycling.rs`, `farm.rs`, `fill.rs`, `fuel.rs`, `hunting.rs`, `signs.rs`, `wildlife.rs`,
  `wilds.rs`, `zoo.rs`, `birds.rs`, `lamplight.rs`, `tactics.rs`), `oc-army`. Animals, birds and wildlife never pick a parking place,
  so they need only the `lift` and `unlift` of the town's solids. `src/game.rs` copies the parking runs at start (`places.parking`)
  but its nearest kerb skips the points that `Game::held` holds, a copy of `Cleared` kept in step by `solids::change`. The economy's
  `cars.rs` reads `City::parking` live and its towing skips held ground (`garage::left_in_lane`). Not guarded: the fixed economy slots
  of `parked.rs` (none lies inside a plot today), and the animals, birds and wildlife, which never pick a kerb.
- **Blocks**: when a build changes, the collision world needs its boxes: a message `BuildChanged { plot, boxes }` (or
  `collide::World::add_boxes`) that replaces the plot's boxes. Until then, the world only has the export.
- **Streaming**: a plot's boxes must stream with its tile, like the export's boxes.
- **Larkhaven**: the Harrow Point plot is only checked against the Larkhaven export; its fill and roads are not in the game yet.

### `oc-contract`
- `Wallet::spend` for the price; a deposit for refunds (see above). Nothing else: the plots have no wanted-level effects.

## Not tested, not done

- The stages are not shown in the game. Workers and the van are placed, but no one has watched them.
- The plugin is tested headless but has not been run in the game. Its wiring is `src/join/build.rs`. How the van, crane and workers look, and how fast they move (van 8 m/s, walking 1.4 m/s, 1 work-minute per game second), are guesses.
- Plots are cleared and put back in the running town, and the view that matters is checked by a cone, not by the game's renderer.
  The clear is not seen in the game yet. The private copies listed under `oc-city` still hold the old filling until a restart.
- Putting a plot back gives its items back at their old places, clamped to the end of their list if another plot has since changed
  that list. The same items come back; their order within a tile may differ. Not checked in the game.
- The crew's looks, the van's paint, the crane's shape, the walking pace and the work pace (1 work-minute per game second) are guesses.
- The stage notice and the clock-jump credit are tested headless only, not seen in the game.
- Jetty is never allowed because no plot has water.
- Upgrades are tested for one case (adding a floor under a roof that comes off first); other upgrade pairs are not walked through.
- Prices and times are unbalanced guesses until someone plays them.
- Larkhaven's Harrow Point is not seen in the game.
