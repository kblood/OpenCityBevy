# Laundry: dirty money, fronts, couriers and heat

`crates/oc-laundry` is the rules of the plan in `OPENCITY-EJENDOMME.md` section 3 (packages E2, E5, E6, E8–E11). The rules are plain
Rust (`cargo test -p oc-laundry`, no engine). The feature `game` adds `LaundryPlugin`, which keeps the state, sends the notices,
pays clean money into the account, and shows "The Books" on the phone.

This lane changes only `crates/oc-laundry` and one word in `crates/oc-hud/src/handset.rs` (`"laundry"` is a phone owner, so the page
draws as a phone page). Everything else below is what the coordinator must join: the other crates are not changed here.

## What the crate does

- **Purse.** `Laundry.dirty` is the dirty purse. `purse::USES` is the one table of what it may buy. `spend_dirty` refuses the rest.
- **Places.** Five criminal places, the hideouts of `assets/hideouts/hideouts.json` (`lock-ups`, `car-barn`, `net-shed`, `top-deck`,
  `show-home`). `take_over(id, cleared, clean)`: key money from the purse, fit-out from clean. Each owned place makes its `daily` into
  a pool each morning, up to two days (`ceiling`). A full pool stops; nothing is lost.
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
- **Bribes.** `bribe(officer, front, officer_id, stars, clean)`: patrol $200 (refused 10 % + 5 % a star), detective $2,500 (needs heat
  60; refused 20 % + 5 % a star, and then +20 heat and a star), chief $15,000 (needs two warrants or `finish_mission()`; never refused;
  heat 0 everywhere, no raid for five days, and a 15 % leak three days later). A patrol officer paid twice in one day reports you.
- **Save.** `Laundry` is serde with `#[serde(default)]`: an empty `{}` or an old save loads with the defaults (`old_saves_load_*` test).
- **Books.** `Books` counts made, spent, taken, washed, loss and clean. Every dirty dollar is in the purse, a pool, or one of these.

## What the plugin does now

- `clock_steps` (React): runs each game hour since the last frame (`Clock.day`, `Clock.hour`), `day()` at hour 0 and `hour()` each hour.
  - `Washed` → `Wallet.account += clean`.
  - `Wages` → `Wallet::take(amount)` (cash first, then account).
  - `Stars` → `Wanted.stars` (capped at 5). **Temporary**: the police should take an `AddStars` message (see below).
  - `Seized` → takes the lost till out of `Holdings.tills` (oc-economy's estate).
  - Every event that has words becomes a `Notice`.
- `phone_row` (Think): one `PhoneApp { id: "books", name: "The Books" }` in `PhoneApps` while the player has a place or a front.
  **Single writer.** `PhoneApps` is "core writes them, from whoever has an app": when another app writes too, merge them.
- `the_books` (Think): on `AppOpened { id: "books" }` opens the menu owned by `"laundry"`: the purse, each place's pool, each front's
  heat and wash today, the routes and the couriers. Back or Accept closes it and sends `BackToPhone { id: "books" }`.
- `saves` (React): `Saving` writes `SaveParts["laundry"]`; `Restored` reads it, or starts from the defaults.
- The fronts are read from `Holdings.0.tills` (every key is a business the player owns), with takings from
  `oc_economy::estate::business` and names from `shops::SHOPS`. A shop east of x 1950 is in Larkhaven, the rest in Port Wren.

**Not done in the plugin** (the page only shows; the rules are there): no buttons to hire a courier, plan a route, take a place over,
or pay an officer; no patrol or player position (so `Sight.player_at`, `near` and `patrols` are empty); no raid actors in the world.

## What the other crates must send or join

### oc-contract (for the coordinator)

1. `Wallet { pub dirty: i64 }`, `#[serde(default)]`, in the save. Moves the dirty purse from `Laundry.dirty` into the wallet, so that
   robbery, the dealer and the rest write one place. `Wallet::funds()` stays clean money only.
2. `#[derive(Message)] pub struct Dirty { pub amount: i64, pub why: String }`: a crime pays dirty money. Answered by `oc-laundry`
   (adds to the purse and to `Books.made`).
3. `#[derive(Message)] pub struct AddStars { pub n: u32 }`: the laundry's raids and bribes ask the police for stars. Answered by oc-police.
4. `#[derive(Message)] pub struct RaidStage { pub front: String, pub stage: Stage }` where `Stage` is `Arrive | GoIn | Search | CarryOut |
   Leave` (`oc_laundry::Stage`, or a copy in oc-contract). The police act each stage out in the world: cars, officers, the door.
   `front` is the shop id (`SHOPS[..].id`), so the door is `Shop.counter` / `Shop.keeper`.
5. `#[derive(Message)] pub struct Unmarked { pub front: String }`: a plain car outside at heat 60, and a detective at the door.
6. `#[derive(Message)] pub struct Warrant { pub front: String, pub hours: u8 }` (0 = now): the police's own countdown view.

### oc-economy (`estate.rs`, `robbery.rs`, `dealer.rs`, `shops.rs`)

- Crimes that pay **dirty** money (send `Dirty`, and do not put it in the cash): robbery of a till, bank or jewels (`robbery.rs`);
  a stolen car sold to the dealer (`dealer.rs`); goods from the boot sold to a buyer; a van with money bags. Pickpocketing of $50 or more
  is dirty; less stays in the pocket as it is now (plan 3.2).
- **Clean** (stay as they are): work, taxi, bus, eggs, milk, the own car sold, business takings and the rent of Sawgrass Tower.
- Shops: dirty money is spent only where `oc_laundry::purse::may(Use)` says so (food, weapons, clothes, taxi and bus, bribes, hospital
  and bail from the pocket, repairs, key money). Not the house, a business for sale, a dealer's car, or a boat or plane. Ask
  `Laundry::spend_dirty(use, amount)` for the purchase.
- `Estate.tills` stays the takings of each business. The raid's loss is taken out of it (see the plugin above). Once E1 pays the
  takings in each morning, the loss must be taken out of that morning's payment instead: tell the coordinator which one.

### oc-cash (`plugin.rs`, `account.rs`)

- Nothing to change for the rules: dirty money is not in cash or the account, so the machine never moves it. For the message "Ikke med
  den" (plan 3.2), the machine needs to know about `Wallet.dirty` only when a deposit is asked for that is dirty; it is not in this lane.

### oc-police (`deals.rs`, `stops.rs`)

- Act out `RaidStage` and `Unmarked`. Take `AddStars` (the stars are written by the laundry until then).
- Bribes: the laundry decides (`Laundry::bribe`). The police plugin should call it with the officer's id, the front and the stars.

### oc-hideouts (`plugin`, `turf.rs`, `groups.rs`)

- After the group is out of a hideout (cleared), send `#[derive(Message)] pub struct HideoutCleared { pub id: String }` (the hideout's
  id in `hideouts.json`). Answered by `oc-laundry`: `take_over(id, true, clean)`. The key money comes from the purse. The contact's
  menu (pay key money and fit-out) is not in this lane yet.
- The group returns after 4–8 days if no guards are there (plan 3.3). Not in the laundry; it is the hideouts' `groups.rs`.

### oc-missions (`wants.rs`)

- `PhoneApps` has one writer now (the laundry). Merge with any other app before a second writer is added.

## Numbers and plan notes to check

1. **The 3.6 table's `1 → +20` cannot happen.** A front may wash only 50 % of its takings a day, so the load is at most 0.5 and the
   heat from the wash is at most +5. The full +20 is tested as a formula only. Either allow more washing (not the plan's 50 %), or
   change the table.
2. **"A third never raises heat" holds only without routes.** A route from a criminal place adds +2 a day (as in the plan's own
   example in 3.10, which gives +7). Suggested wording for the rule of thumb: *wash at most a third, and have no route into the front*.
3. **The raid's loss of one day's takings** is taken out of `Estate.tills` (the plan says "dagens kasse, den del der ikke er hævet
   endnu"). Confirm with E1 which of the two it is once E1 pays the takings each morning.
4. **The car barn's $120 per stolen car, at most four a day**, is not in the rules: it needs car-theft messages (oc-theft, dealer).
5. **The group's return after 4–8 days** is not in the rules (oc-hideouts).
6. **The 3.10 table's "Beskidt i pung" is the pool**, not the purse: the Net Shed's $300 is left in its pool, and the test follows that.
7. **Timing of production:** the pool fills at the morning (`day()`), not during the day. The same totals at 18:00.
8. **Pocket search** ("over $1.000 beskidt"), the warning at 40 with a tip for Lock-ups, and the pickpocket rule are not in the rules
   yet (oc-police / oc-economy).

## Tests

`cargo test -p oc-laundry` (no features, seconds): 27 tests. The worked example of 3.10 to the dollar; the heat table of 3.6; the third
rule; 200 random days (conservation of dirty money and clean money against the 30 %); the places against `hideouts.json`; old saves;
raids, warrants, bribes and planning refusals.
