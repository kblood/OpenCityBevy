# Laundry: dirty money, fronts, couriers and heat

`crates/oc-laundry` is the rules of the plan in `OPENCITY-EJENDOMME.md` section 3 (packages E2, E5, E6, E8–E11). The rules are plain
Rust (`cargo test -p oc-laundry`, no engine). The feature `game` adds `LaundryPlugin`, which keeps the state, sends the notices,
pays clean money into the account, and shows "The Books" on the phone with buttons for every action.

The lane changed: `crates/oc-laundry`; `crates/oc-contract` (`Wallet.dirty`); `crates/oc-hud` (the dirty amount in its own colour, and
`"laundry"` as a phone owner); the root wiring (`Cargo.toml`, `Cargo.lock`, `src/systems.rs`); `src/join/laundry.rs` (the join that
reads the hideouts, the police and the theft crate); and `scripts/play/laundry.txt`. Nothing in oc-economy, oc-cash, oc-police,
oc-hideouts or oc-theft was edited.

## What the crate does

- **Purse.** The dirty purse is `Wallet.dirty` (oc-contract, `#[serde(default)]`, shown beside the money in the HUD when over 0). The
  plugin copies it into `Laundry.dirty` (not saved there). `purse::USES` is the one table of what it may buy. `spend_dirty` refuses the rest.
- **Places.** Five criminal places, the hideouts of `assets/hideouts/hideouts.json` (`lock-ups`, `car-barn`, `net-shed`, `top-deck`,
  `show-home`). `take_over(id, cleared, clean)`: key money from the purse, fit-out from clean. Each owned place makes its `daily` into
  a pool each morning, up to two days (`ceiling`). A full pool stops; nothing is lost.
- **Return of the group.** A place taken over comes back to its old group 4–8 days later (`back_on`, a fixed formula, no dice), and
  the place and its pool are lost, unless a guard is posted (`guard(id, on)`, $150 a day from clean money).
- **Fronts.** `set_fronts(&[Business])` gives every legal business the player owns: `id`, `name`, `place`, `takings`. A front washes at
  most 50 % of its takings a day; 30 % of the washed money is lost; the rest is clean and goes to the account at once.
- **Couriers and routes.** `hire_courier()` ($60 a day, drives from the next day). `plan(from, to, hours, courier)` refuses with a reason
  (not yours, no front, closed, duplicate, courier busy with two routes, hours not 10 or 18, courier not ready). A courier drives at 10
  and at 18 by itself; the player may `run(index, true, sight)` any time.
- **Heat.** Per front: each morning `30 × load − 10` (load = washed ÷ takings, at most 1), `+2` per route from a criminal place, `+10`
  for a tip. Warnings at 40 (letter), 60 (car outside, detective at the door), 80 (warrant, two game hours), 100 (police now).
- **Raids.** Five stages, one game hour apart: `Arrive`, `GoIn`, `Search`, `CarryOut`, `Leave`. The player in the place at `GoIn` gets
  +2 stars. Away at `CarryOut`: the pools of the routes into the front (dirty) and one day's takings are lost. `Leave` closes the front
  for two days, sets heat to 30, and removes its routes. No warrant counts down, and no raid starts, while the player has stars.
- **Burning the books.** `burn(front)`: needs a warrant and $500 clean; heat goes to 60 and the warrant is cleared.
- **Pocket search.** `search()`: when an officer sees the player with more than $1,000 dirty, all of it is taken and one star is added.
- **Car barn.** `car_taken()`: $120 into the pool for each stolen car, at most four a day.
- **Bribes.** `bribe(officer, front, officer_id, stars, clean)`: patrol $200 (refused 10 % + 5 % a star), detective $2,500 (needs heat
  60; refused 20 % + 5 % a star, and then +20 heat and a star), chief $15,000 (needs two warrants or `finish_mission()`; never refused;
  heat 0 everywhere, no raid for five days, and a 15 % leak three days later). A patrol officer paid twice in one day reports you.
- **Save.** `Laundry` is serde with `#[serde(default)]`: an empty `{}` or an old save loads with the defaults (`old_saves_load_*` test).
  The purse is not saved in `Laundry`; it is in the wallet.
- **Books.** `Books` counts made, spent, taken, washed, loss and clean. Every dirty dollar is in the purse, a pool, or one of these.

## What the plugin and the join do

- `clock_steps` (React): runs each game hour since the last frame (`Clock.day`, `Clock.hour`), `day()` at hour 0 and `hour()` each hour,
  then `settle`:
  - `Washed` → `Wallet.account += clean`.
  - `Wages` → `Wallet::take(amount)` (cash first, then account).
  - `Stars` → `Wanted.stars` (capped at 5). Still written here, not by oc-police, because no `AddStars` message exists yet.
  - `Seized` → takes the lost till out of `Holdings.tills` (oc-economy's estate).
  - Every event that has words becomes a `Notice`.
- `phone_row` (Think): one `PhoneApp { id: "books", name: "The Books" }` in `PhoneApps` while the player has a place or a front.
  **Single writer.** `PhoneApps` is "core writes them, from whoever has an app": when another app writes too, merge them.
- The Books (Think): on `AppOpened { id: "books" }` opens a menu owned by `"laundry"` with screens Home, Places, Officers, Routes and
  the hour pickers. Home: the dirty purse, hire a courier, plan a route, routes, take a place over, pay an officer, let go of a courier,
  empty a pool, guard toggle, burn the books per front. `Back` returns to Home, then closes and sends `BackToPhone { id: "books" }`.
  Keys and gamepad use the menu's own `Action::{Up, Down, Accept, Back}`.
- `saves` (React): `Saving` writes `SaveParts["laundry"]`; `Restored` reads it, or starts from the defaults.
- The fronts are read from `Holdings.0.tills` (every key is a business the player owns), with takings from
  `oc_economy::estate::business` and names from `shops::SHOPS`. A shop east of x 1950 is in Larkhaven, the rest in Port Wren.
- `src/join/laundry.rs` (`LaundryJoin`, React, only while laundering and in town):
  - `HideoutNews { what: Cleared }` from oc-hideouts → the place is cleared (needed before taking it over).
  - `Presence`: the player's `Body` inside a `LAYOUTS` rectangle of oc-hideouts → the hideout the player stands in (needed to take over
    and for the car barn). The rectangle test is not checked in the game yet.
  - `Spotted` from oc-police → the pocket search and its notice.
  - `Done { what: Started }` from oc-theft while the player is in `car-barn` → the car barn's pool.

## The world: couriers and raids (`src/join/laundry_runs.rs`, `src/join/laundry_road.rs`)

- **Couriers.** When the rules send a route (`Event::Sent`, through `Outbound`) and the player is within 250 m of either end, a civilian
  "laundry" walks out of the place, gets into a `linden_saloon` on the road, drives the shortest road over the traffic lanes to the
  front, parks, and walks in. Made only while nobody sees the place (`unseen`), and removed when done or after 240 s. Far away it is only
  counted. The bag is not a physical object: robbing the courier does not hand over the money yet.
- **Raids.** At `Event::Raid { stage: Arrive }` near the player, two `police_saloon` cars come from about 200 m away with sirens, and each
  crew of two officers gets out, goes in, comes out and leaves when the rules reach `Leave`. Made only while unseen. Not through
  oc-police's dispatch, and the officers carry no visible bags.
- **The bag on the ground** (`src/join/laundry_bag.rs`): the courier's bag falls where the courier is knocked down or killed
  (`Dead` or `Lies` on the person, `BagWhat::Ground`). It is a `Loose("bag")` prop (`oc-figures` `props.rs`, id `bag`). E picks it up
  (`PickedUp`). A stranger comes for it only after 25 s and only out of sight and far from the player: walks up, stops for 1.5 s,
  carries it at hip height and walks off (`Lost` once nobody sees them). E on the stranger takes it back (`Ground`). Deviations: the
  courier still carries the figures' dark box in the arms (no bag-in-arms load exists in `oc-figures`), and the stranger does not bend
  down or lift it in an animation; the bag only stops and then rises to hip height.
- **Bribes:** a patrol officer within 3 m, with one or two stars and no gun held on anybody, offers `E  PAY THE OFFICER $200`
  (`bribe_here` in `oc-laundry` `plugin.rs`). It calls `Laundry::bribe`, so the officer may refuse.
- **ArrestWish:** after a raid's officers are in and the player has dirty money, `laundry_runs` sends `ArrestWish` once. `oc-police`
  answers by making a player with no stars wanted for one star, so the officers arrest on sight (`officer::stance`). Not verified
  that the raid's own officers, which are not oc-police's, arrest anyone: see the play shots.

## Play script

- `dirty n` and `heat n` are the play commands (`Dirty` and `Heat` messages, answered by oc-laundry).
- `scripts/play/laundry.txt` (290 s) covers the purse, a front, a route, the run watched from the front, and a forced raid. It has not
  been run in the game; the "Plan a route" labels are untested.
- `hideout clear <id>` marks a hideout cleared, so its place can be taken over in the script.
- `scripts/play/laundry-bag.txt` (420 s) takes the Lock-ups over, plans a route to the barber's front, follows the courier with the bag,
  strikes the courier down, takes the bag up, and shows a raid with the bribe prompt. Not run yet when this was written.

## What the other crates must send or join

### oc-police (`deals.rs`, `stops.rs`)

- Act out raids: `RaidStage { front, stage }` (see the list below); the front is the shop id, so the door is `Shop.counter` /
  `Shop.keeper`. Act out an unmarked car and a detective at the door at heat 60.
- Take `AddStars` (the stars are written by the laundry until then).
- Bribes: the laundry decides (`Laundry::bribe`). The police plugin should call it with the officer's id, the front and the stars.

### oc-contract (proposed messages, not yet added)

1. `#[derive(Message)] pub struct RaidStage { pub front: String, pub stage: Stage }` (`Stage` as in `oc_laundry`).
2. `#[derive(Message)] pub struct AddStars { pub n: u32 }`.
3. `#[derive(Message)] pub struct Warrant { pub front: String, pub hours: u8 }` (0 = now).

### oc-economy (`estate.rs`, `robbery.rs`, `dealer.rs`, `shops.rs`)

- Crimes that pay **dirty** money (send `Dirty`, and do not put it in the cash): robbery of a till, bank or jewels (`robbery.rs`);
  a stolen car sold to the dealer (`dealer.rs`); goods from the boot sold to a buyer; a van with money bags. Pickpocketing of $50 or more
  is dirty; less stays in the pocket as it is now (plan 3.2).
- **Clean** (stay as they are): work, taxi, bus, eggs, milk, the own car sold, business takings and the rent of Sawgrass Tower.
- Shops: dirty money is spent only where `oc_laundry::purse::may(Use)` says so. Ask `Laundry::spend_dirty(use, amount)` for the purchase.
- `Estate.tills` stays the takings of each business. The raid's loss is taken out of it (see the plugin above). Once E1 pays the
  takings in each morning, the loss must be taken out of that morning's payment instead: tell the coordinator which one.

## Numbers and plan notes to check

1. **The 3.6 table's `1 → +20` cannot happen.** A front may wash only 50 % of its takings a day, so the load is at most 0.5 and the
   heat from the wash is at most +5. The full +20 is tested as a formula only. Either allow more washing (not the plan's 50 %), or
   change the table.
2. **"A third never raises heat" holds only without routes.** A route from a criminal place adds +2 a day (as in the plan's own
   example in 3.10, which gives +7). Suggested wording for the rule of thumb: *wash at most a third, and have no route into the front*.
3. **The raid's loss of one day's takings** is taken out of `Estate.tills` (the plan says "dagens kasse, den del der ikke er hævet
   endnu"). Confirm with E1 which of the two it is once E1 pays the takings each morning.
4. **The car barn's $120 per stolen car, at most four a day**, is a design choice of this lane; it counts `Done { Started }` while the
   player stands in the car barn. It does not check that the car was delivered.
5. **The group's return after 4–8 days and the $150 guard wage** are a design choice of this lane (the plan gives the days, not the wage).
6. **The 3.10 table's "Beskidt i pung" is the pool**, not the purse: the Net Shed's $300 is left in its pool, and the test follows that.
7. **Timing of production:** the pool fills at the morning (`day()`), not during the day. The same totals at 18:00.
8. **The pocket search** fires only on `Spotted`, which oc-police sends while it sees the player; by the doc it comes with stars.

## Tests

`cargo test -p oc-laundry` (no features, seconds): 32 tests. The worked example of 3.10 to the dollar; the heat table of 3.6; the third
rule; 200 random days (conservation of dirty money and clean money against the 30 %); the places against `hideouts.json`; old saves;
raids, warrants, bribes, planning refusals, return and guard, burning, search, car barn, and cleared places.
`cargo test -p oc-laundry --all-features` runs the same set with the `game` feature. The root test filter is
`cargo test -p opencity-bevy laundry`. The play script `scripts/play/laundry.txt` buys a front, opens The Books, hires a courier and
tries to burn the books (refused without a warrant). It cannot give dirty money, so it cannot take a place over. It has not been run
in the game.
