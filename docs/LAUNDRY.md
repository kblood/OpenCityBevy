# Laundry: dirty money, fronts, couriers and heat

`crates/oc-laundry` is the rules of the plan in `OPENCITY-EJENDOMME.md` section 3 (packages E2, E5, E6, E8–E11). The rules are plain
Rust (`cargo test -p oc-laundry`, no engine). The feature `game` adds `LaundryPlugin`, which keeps the state, sends the notices,
pays clean money into the account, and shows "The Books" on the phone with buttons for every action.

The lane changed: `crates/oc-laundry`; `crates/oc-contract` (`Wallet.dirty`); `crates/oc-hud` (the dirty amount in its own colour, and
`"laundry"` as a phone owner); the root wiring (`Cargo.toml`, `Cargo.lock`, `src/systems.rs`); `src/join/laundry.rs` (the join that
reads the hideouts, the police and the theft crate); `src/join/laundry_runs.rs` and `src/join/laundry_bag.rs`; `crates/oc-figures`
(the duffel, `Load::Bag`, the `Duffel` marker); `crates/oc-hideouts` (`ClearHideout`); `crates/oc-police` (`arrest_wish`); and the play
scripts `scripts/play/laundry-*.txt`. Nothing in oc-economy or oc-cash was edited.

## What the crate does

- **Purse.** The dirty purse is `Wallet.dirty` (oc-contract, `#[serde(default)]`, shown beside the money in the HUD when over 0). The
  plugin copies it into `Laundry.dirty` (not saved there). `purse::USES` is the one table of what it may buy. `spend_dirty` refuses the rest.
- **Places.** Five criminal places, the hideouts of `assets/hideouts/hideouts.json` (`lock-ups`, `car-barn`, `net-shed`, `top-deck`,
  `show-home`). `take_over(id, cleared, clean)`: key money from the purse, fit-out from clean. Each owned place makes its `daily` into
  a pool each morning, up to two days (`ceiling`). A full pool stops; nothing is lost.
- **Return of the group.** A place taken over comes back to its old group 4–8 days later (`back_on`, a fixed formula, no dice), and
  the place and its pool are lost, unless a guard is posted (`guard(id, on)`, $150 a day from clean money).
- **Fronts.** `set_fronts(&[Business])` gives every legal business the player owns: `id`, `name`, `place`, `takings`. A front washes at
  most 50 % of its takings a day; 30 % of the washed money is lost. Two ways in:
  - **Put through the books** (the player, at the counter of a business they own, E; or The Books > Put through the books > the
    front, $100, $500 or all that fits). `wash_from_purse` takes from the purse, the clean money goes into the front's `till`, and
    `Event::Put` says so. The next morning `pay_tills` pays every till into the account (`Event::Paid`, "from the till is on the
    account"). The till and the room left today are shown per front on The Books.
  - **Routes** (couriers and the player's own routes from a criminal place). The clean money goes to the account at once (`Event::Washed`).
  Nothing moves money from the purse by itself: until the player puts it through, it stays in the purse.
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
  counted. The courier carries a duffel bag in the arms (`Carries` with the `Duffel` marker, `Load::Bag`; the same model lies on the
  ground). Robbing the courier does not hand over the money yet.
- **Raids.** At `Event::Raid { stage: Arrive }` near the player, two `police_saloon` cars come from about 200 m away with sirens, and each
  crew of two officers gets out, goes in, comes out and leaves when the rules reach `Leave`. Made only while unseen. Not through
  oc-police's dispatch, and the officers carry no visible bags.
- **The bag on the ground** (`src/join/laundry_bag.rs`): the courier's bag falls where the courier is knocked down or killed
  (`Dead` or `Lies` on the person, `BagWhat::Ground`). It is a `Loose("bag")` prop (`oc-figures` `props.rs`, id `bag`). E picks it up
  (`PickedUp`). A stranger comes for it only after 25 s and only out of sight and far from the player: walks up, stops for 1.5 s,
  carries it at hip height and walks off (`Lost` once nobody sees them). E on the stranger takes it back (`Ground`). The
  stranger bends down for it with the figure's crouch (`Stance { crouch: true }`), then rises to hip height and walks off. The bag is the
  same duffel as the courier's.
- **Bribes:** a patrol officer within 3 m, with one or two stars and no gun held on anybody, offers `E  PAY THE OFFICER $200`
  (`bribe_here` in `oc-laundry` `plugin.rs`). It calls `Laundry::bribe`, so the officer may refuse.
- **ArrestWish:** after a raid's officers are in and the player has dirty money, `laundry_runs` sends `ArrestWish` once to the crew of
  the first car made (the other car's crew goes in and searches; it gets no wish). `oc-police` `arrest_wish` makes each wished officer a
  `Cop` and makes an unwanted player wanted for one star only. Officers act through `Cop` (`officers.rs` `act`, `grab`, `cuff`).
- **One owner at a time:** a wished officer is `Duty::Arresting` in the raid, and the raid writes neither his walk, `GetIn` nor `GetOut`
  while he is. The car waits for him and does not give up. The arrest is over when the player has gone from the door, or once the
  wish has landed (1 s) and the player is no longer wanted: `laundry_runs` sends `ArrestEnd`, `oc-police` `arrest_end` removes his `Cop`,
  and he is `Duty::ToCar` again. A wished officer who dies is no one the car waits for.
- **Getting in:** an officer on foot goes to the side of the car within `GET_IN` (2.5 m) and asks to get in; the car's doors take him the
  last bit. No way to the car is tried again from where he stands for `CAR_PATIENCE` (60 s) before he is given up.
- **Stops:** a car already standing by the front (a town car too) takes its stop; the next free stop is chosen (`spot_fits`).

## Play script

- `dirty n` and `heat n` are the play commands (`Dirty` and `Heat` messages, answered by oc-laundry).
- `hideout clear <id>` is a play step: it writes `ClearHideout` into the world, so the group is taken out of sight by the hideout's own
  rules and the news follows from it (`news::clears`). The player is placed at the hideout only after that.
- The scripts are short, each under 200 s, one thing per script. Each buys the front from inside, sets the player down on the pavement
  at (88.97, 97) facing the door, and closes the phone before its pictures. Run one at a time, muted:
  `OPENCITY_MUTE=1 node scripts/smoke.mjs --play scripts/play/<name>.txt --limit N --out test-results/<name>`
  - `laundry-1-front.txt` (90 s): the front bought, The Books opened.
  - `laundry-2-takeover.txt` (120 s): the Lock-ups taken over.
  - `laundry-bag-1-route.txt` (150 s): a courier hired and a route planned.
  - `laundry-bag-2-courier.txt` (170 s): at 10:00 the courier walks to the front with the bag.
  - `laundry-bag-3-robbery.txt` (170 s): the courier is knocked down at the front, the bag falls, E picks it up.
  - `laundry-bag-4-bribe.txt` (120 s): one star with dirty money; an officer comes, the bribe prompt, E pays.
  - `laundry-bag-5-raid-quiet.txt` (300 s): heat 100 at 11:00, no dirty money, no guard; the raid searches and leaves; 0 stars at the end.
  - `laundry-bag-5-raid-caught.txt` (300 s): dirty money on the player at the door, who gives up (E); the dirty money is gone at the end.
- Results are in the lane's report, not claimed here until the pictures were looked at.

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
`cargo test -p opencity-bevy laundry`. The play scripts are listed under "Play script" above.

## Co-op: a guest who puts money through

Nothing of the laundry crosses the network. Each machine runs its own `Laundering` (fronts, till, books, couriers) and its own `Wallet` (purse and account), and `saves` writes both into that machine's own save (`SaveParts`). A guest who puts $X through the books therefore takes $X out of their own purse and into their own till, on their own machine, in one step and one save: the put itself neither loses nor doubles money. The next morning's payout (less 30%) goes into that machine's account. Nothing in `src/net` or `src/join/saves.rs` writes a guest's purse to the host by name, so COOP.md point 5 (the host keeps guests' purses) is not implemented for the laundry. Before co-op is switched on this must be closed: if the host starts to keep a guest's purse while the guest's till and books stay on the guest's machine, the same money can be counted on both sides or lost when one of the two saves is restored. Until the laundry state is keyed by player name in the host's save, a guest's laundering stays local and the host must not keep that guest's purse.

## Before it is switched on

Still open. Nothing here is a rules bug: these are picture, wording and discovery faults seen on the eleven plays (`scripts/play/list.txt`,
release build of origin/try/090, `OPENCITY_EARLY=1`).

- **Raid, in.** Moved. The raid is at Cask & Crown Liquor (the barber had no outdoor spot that sees the door). The camera is on
  the pavement opposite, 12 m out at (78.97, 126.5), found by `find_the_raid_camera` in `src/join/laundry_road.rs`. Pictures
  `laundry-bag-5-raid-caught` show the police on their way, police cars arriving at the door, the "E PAY THE OFFICER $200" prompt
  and the books carried out. Leave comes at once when the officers are back in their cars with the books (`Sight::crew_back`,
  reported by the join as `CrewBack`; `Laundry::raid_back` runs each frame), and one game hour after the carry-out at most when they
  are not (`LEAVE_HOLD_HOURS`). The cars are handed to the police in the same moment as the drive-off. A car can still stop for
  about 15 s near 60 m after hand-over; the cause is not yet identified (no log of what blocks it). The 10-seed headless test for
  "crew seated -> both cars out of the block in 30 s" is NOT written.
- **Bribe, paid.** Done in code: the paid officer's car gets `Duty::Leave` and the officer walks back to it through the existing
  board path, then the car drives off. A paid officer is not chased again for the same crime; a new star clears the mark. Gaps:
  a blocked car is not handled specifically (the officer walks away on foot through the lost path); bribable officers not yet paid
  are not in the steal guard (the bribe prompt at priority 40 covers them while the player has 1-2 stars). The payment is in
  pictures: the "E PAY THE OFFICER $200" prompt, then the "-$200" notice in the frame after E, dirty money $5,000 -> $4,800
  (`laundry-bag-4-bribe-yes`, run `final-bribe`). After the payment the leave pictures show no police car in view; the drive-off
  itself is not measured in a picture frame.
- **Books empty.** Shown in pictures: the purse is $200 before and $0 after the bribe (`laundry-bag-6-books-empty`).
  Closed: the purse goes through the books at the front's counter (E, "Put $X through the books", room per day). The till
  is paid out the next morning less 30 %. Play `laundry-bag-7-put-through`: dirty $1,200 -> $1,050 at the counter, The Books
  show Barber till $105 and room $0, and "$105 from the till is on the account" on the next day.
- **Steal prompt.** Hidden while a paid officer is within 3 m of the player or sits in the car being stolen (`guarded_by_paid` in
  `src/doors.rs`).
- **Nobody to pay.** Re-run in `laundry-bag-4-nobody` (run `final-nobody`): dirty money stays at $5,000 and the stars stay at 1
  over three seconds. The frame shows the barber "Closed while you're wanted", which is the nobody-to-pay case.
- **$ mark centred on the front: fix in code, not yet played.** The map's `period` key moved to the next mark nearest first, and the
  cycle only visited marks inside the city's reach box (`places` clamped to `hud.city.reach`). The clamp is removed
  (`crates/oc-hud/src/plugin.rs`), so marks beyond the reach box are in the cycle. No release play has shown the centring yet.
- **Where to buy a front.** Partly done: once the player carries $500 of dirty money, a phone message from Bertrand Loom says the
  small business to buy is for sale, a $ mark goes on the map at the nearest one, and The Books say "No business yet." with a
  pointer to the $ marks while no front is owned. The message names the district, not a street: the data has no street names.
- **Clearing a hideout.** Done: the refusal now says "Somebody still holds it. Drive them out first: it is marked on the map."
- **Removals after a hand-over.** The 260 m, 110 m and stars rules are pinned by three App tests in oc-police
  (`plugin::tests::a_patrol_car_*`, `a_leaving_car_*`). The first-front message is pinned by three tests in oc-laundry
  (`plugin::first_dirty_tests`). The eleven plays passed on the release build before the last clippy-only edits; they have not
  been re-run since those edits.

Would I switch it on? **Not yet.** Open: the $ mark centring is not played yet, the 15 s stop near 60 m after hand-over has no
cause yet, the raid collapse (Leave at once when the crew is back) is played once (`laundry-bag-5-raid-proof.txt`, checker PASS: crew back to
first police car moving 0.1 s; car 14 at 60 m 4.1 s later), the 15 s stop near 60 m is not reproduced (cause not found; Follower does not
expose the obstacle), the bribe drive-off is not measured in a frame, the 10-seed raid test is not written, and the $ mark centring on a
business for sale is not played yet (the cycle reaches cash marks beyond the old chart; the for-sale $ is not reached in the play).
Put-through is played and passes.
