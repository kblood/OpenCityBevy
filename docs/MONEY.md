# Every sum in the game

All that brings or costs money, in one table: for whoever changes a price or adds a job. [ECONOMY.md](ECONOMY.md) has the rules behind it.

How to read it:

* Dollars. A plus is what the player gets, a minus what the player pays.
* Amounts are copied from the code. **Times and dollars a minute are reckoned**, from the rules, the length of the way on the real streets
  at about 12 m/s, and the 4 to 8 minutes a mission shall take. Nobody has played them with a watch.
* Files of crates are in `crates/`. "The same" means the place of the line above. The game's clock runs a day in 48 minutes.
* The yardstick is the story: about 190 dollars a minute. Work that can be done again at once without a risk should stay below it.
* Marks: **repaired** was clearly wrong and is changed; **high** is out of line and left for the owner to decide; settled is decided already.

| What | Where in the code | Dollars | Minutes | Dollars a minute | How often | Mark |
|---|---|---|---|---|---|---|
| **The start** | | | | | | |
| Money in the pocket at the start | `oc-economy/src/money.rs` STARTING_CASH | 350 |  |  | once |  |
| **Earned: main story (files in `assets/missions`)** | | | | | | |
| Final Notice | `final-notice.json` | 60 | 4–8 | 8–15 | once |  |
| Loose Pages | `loose-pages.json` | 420 | 4–8 | 52–105 | once |  |
| Light Fingers | `light-fingers.json` | 560 | 4–8 | 70–140 | once |  |
| Standing Guard | `standing-guard.json` | 900 | 4–8 | 112–225 | once |  |
| Glass Invoice | `glass-invoice.json` | 680 | 4–8 | 85–170 | once |  |
| Office Hours | `office-hours.json` | 520 | 4–8 | 65–130 | once |  |
| Courtesy Call | `courtesy-call.json` | 900; unseen +150; one choice −400 | 4–8 | 112–225 | once |  |
| Last Known Address | `last-address.json` | 840 | 4–8 | 105–210 | once |  |
| Night Manifest | `night-manifest.json` | 1,050 | 4–8 | 131–262 | once |  |
| Quiet Exit | `quiet-exit.json` | 1,300 | 4–8 | 162–325 | once |  |
| High Water | `high-water.json` | 1,250 | 4–8 | 156–312 | once |  |
| Breathing Room | `breathing-room.json` | 900 | 4–8 | 112–225 | once |  |
| Open House | `open-house.json` | 980; unseen +250 | 4–8 | 122–245 | once |  |
| Ground School | `ground-school.json` | 1,200 | 4–8 | 150–300 | once |  |
| Customer Survey | `customer-survey.json` | 1,150; unseen +300 | 4–8 | 144–288 | once |  |
| Shallow End | `shallow-end.json` | 1,050 | 4–8 | 131–262 | once |  |
| Office Supplies | `office-supplies.json` | 600 | 4–8 | 75–150 | once |  |
| Cleaning Rota | `cleaning-rota.json` | 780; unseen +150 | 4–8 | 98–195 | once |  |
| Heavy Goods | `heavy-goods.json` | 900; unseen +100 | 4–8 | 112–225 | once |  |
| Getaway Arithmetic | `getaway-arithmetic.json` | 1,150; unseen +150 | 4–8 | 144–288 | once |  |
| The Quay Credit Job | `quay-credit-job.json` | 5,200; unseen +800 | 4–8 | 650–1300 | once | heist, with two missions of preparation |
| Paid in Full | `paid-in-full.json` | 40 | 4–8 | 5–10 | once | the hero pays the debt in it |
| Penmanship | `penmanship.json` | 610 | 4–8 | 76–152 | once |  |
| Low Season | `low-season.json` | 900 | 4–8 | 112–225 | once |  |
| Interview Room | `interview-room.json` | 60; unseen +120 | 4–8 | 8–15 | once |  |
| Stewardship | `stewardship.json` | 1,500; unseen +400 | 4–8 | 188–375 | once |  |
| Guest List | `guest-list.json` | 950; one choice −150 | 4–8 | 119–238 | once |  |
| The Regatta | `the-regatta.json` | 3,800 | 4–8 | 475–950 | once | heist |
| Dead Air | `dead-air.json` | 2,200 | 4–8 | 275–550 | once |  |
| Reserve Duty | `reserve-duty.json` | 1,800; unseen +600 | 4–8 | 225–450 | once |  |
| Completion Day | `completion-day.json` | 900 | 4–8 | 112–225 | once |  |
| The Ledger | `the-ledger.json` | 4,120 | 4–8 | 515–1030 | once | heist |
| Fine Print | `fine-print.json` | 2; one choice +41,198 | 4–8 | 0 | once | signing the book is one of the two ends |
| **Earned: strangers and robberies (`assets/missions`)** | | | | | | |
| Nothing to Keep | `nothing-to-keep.json` | 480 | 4–8 | 60–120 | once |  |
| Second-Hand Brass | `second-hand-brass.json` | 440; one choice −120 | 4–8 | 55–110 | once |  |
| A Light and Somebody | `a-light-and-somebody.json` | 680 | 4–8 | 85–170 | once |  |
| The Night Boat | `the-night-boat.json` | 880; one choice +220 | 4–8 | 110–220 | once |  |
| Contempt of Kerb | `contempt-of-kerb.json` | 340 | 4–8 | 42–85 | once |  |
| Exhibit B | `exhibit-b.json` | 470; unseen +60 | 4–8 | 59–118 | once |  |
| Time Served | `time-served.json` | 640; one choice +120 | 4–8 | 80–160 | once |  |
| Dead Centre | `dead-centre.json` | 520; unseen +120 | 4–8 | 65–130 | once |  |
| A Speaking Part | `a-speaking-part.json` | 620 | 4–8 | 78–155 | once |  |
| Curtain | `curtain.json` | 720; one choice +300 | 4–8 | 90–180 | once |  |
| Light Winds | `light-winds.json` | 420 | 4–8 | 52–105 | once |  |
| A Pinch of Salt | `a-pinch-of-salt.json` | 740 | 4–8 | 92–185 | once |  |
| Partly True | `partly-true.json` | 820; one choice +300 | 4–8 | 102–205 | once |  |
| Proof | `proof.json` | 360; unseen +80 | 4–8 | 45–90 | once |  |
| Bread and Water | `bread-and-water.json` | 460; unseen +160 | 4–8 | 58–115 | once |  |
| Three Tiers | `three-tiers.json` | 580 | 4–8 | 72–145 | once |  |
| Opening Day | `opening-day.json` | 760; one choice +600 | 4–8 | 95–190 | once |  |
| Contents Insured | `contents-insured.json` | 240; one choice −500 | 4–8 | 30–60 | once |  |
| Hired Hands | `hired-hands.json` | 260; one choice −350 | 4–8 | 32–65 | once |  |
| The Way Home | `the-way-home.json` | 280 | 4–8 | 35–70 | once |  |
| House Contents | `house-contents.json` | 3,300; unseen +500; one choice +900 | 4–8 | 412–825 | once | the robbery, after three missions of preparation |
| Flight Plan | `flight-plan.json` | 280; one choice −500 | 4–8 | 35–70 | once |  |
| Second Chair | `second-chair.json` | 260; one choice −400 | 4–8 | 32–65 | once |  |
| Soft Landing | `soft-landing.json` | 320 | 4–8 | 40–80 | once |  |
| Dead Weight | `dead-weight.json` | 3,900; unseen +500; one choice −700 | 4–8 | 488–975 | once | the robbery, after three missions of preparation |
| Dressed for the part, in five missions | `oc-wardrobe/src/codes.rs` BONUS | 75 |  |  | once in each |  |
| **Earned: people of the city (`assets/missions`)** | | | | | | |
| Lesson One | `lesson-one.json` | 70 | 3–6 | 12–23 | once |  |
| Deepest Sympathies | `deepest-sympathies.json` | 80; one choice +40 | 3–6 | 13–27 | once |  |
| Frogs, Approximately | `frogs-approximately.json` | 80 | 3–6 | 13–27 | once |  |
| Short Measure | `short-measure.json` | 80 | 3–6 | 13–27 | once |  |
| The Ghost of Number Four | `the-ghost-of-number-four.json` | 80 | 3–6 | 13–27 | once |  |
| The Hedge Treaty | `the-hedge-treaty.json` | 80 | 3–6 | 13–27 | once |  |
| Deep End | `deep-end.json` | 90 | 3–6 | 15–30 | once |  |
| Return to Sender | `return-to-sender.json` | 90 | 3–6 | 15–30 | once |  |
| The Last Loaf | `the-last-loaf.json` | 90; one choice +50 | 3–6 | 15–30 | once |  |
| The Ninth | `the-ninth-species.json` | 90 | 3–6 | 15–30 | once |  |
| Umbrella No. 114 | `umbrella-114.json` | 90 | 3–6 | 15–30 | once |  |
| A Good Likeness | `a-good-likeness.json` | 100 | 3–6 | 17–33 | once |  |
| Boots in the Reeds | `boots-in-the-reeds.json` | 100 | 3–6 | 17–33 | once |  |
| Check-out | `check-out.json` | 100 | 3–6 | 17–33 | once |  |
| Loose Ends | `loose-ends.json` | 100 | 3–6 | 17–33 | once |  |
| The Man Who Loses Things | `the-man-who-loses-things.json` | 100 | 3–6 | 17–33 | once |  |
| The Last Metres | `last-metres.json` | 100 | 3–6 | 17–33 | once |  |
| Whose Bay | `whose-bay.json` | 100; one choice +90 | 3–6 | 17–33 | once |  |
| Buoy, Oh Buoy | `buoy-oh-buoy.json` | 110 | 3–6 | 18–37 | once |  |
| If It Rattles | `if-it-rattles.json` | 110 | 3–6 | 18–37 | once |  |
| One Look at the Sea | `one-look-at-the-sea.json` | 110 | 3–6 | 18–37 | once |  |
| The Milk Round Record | `the-milk-round-record.json` | 110 | 3–6 | 18–37 | once |  |
| Keys | `keys.json` | 120; one choice +50 | 3–6 | 20–40 | once |  |
| Night Round | `night-round.json` | 120 | 3–6 | 20–40 | once |  |
| Stop Press | `stop-press.json` | 120 | 3–6 | 20–40 | once |  |
| A Hundred and Nine Steps | `a-hundred-and-nine-steps.json` | 130 | 3–6 | 22–43 | once |  |
| Both Feet | `both-feet.json` | 130 | 3–6 | 22–43 | once |  |
| Left Luggage | `left-luggage.json` | 140 | 3–6 | 23–47 | once |  |
| The Bell | `the-bell.json` | 140 | 3–6 | 23–47 | once |  |
| What the Nephew Owes | `what-the-nephew-owes.json` | 150; one choice +60 | 3–6 | 25–50 | once |  |
| Fog Duty | `fog-duty.json` | 170 | 3–6 | 28–57 | once |  |
| **Earned: work** | | | | | | |
| Taxi | `oc-missions/src/taxi.rs` price | 10 + 0.025 a metre + 0.05 a second; 30 % more for a quick and gentle ride; up to 10 for several in a row | 1–1.5 | about 21 | always | low, a tenth of the story |
| Corner Courier | `corner-courier.json`, `oc-missions/src/mission.rs` AGAIN_BONUS | 115, each time 5 more, up to 215 | 2–2.5 | 50, in the end 90 | always | **repaired**: was 35 more each time, up to 815, about 330 a minute |
| Fire engine | `oc-missions/src/emergency.rs` FIRE_PAYS | 115, each call 8 more, up to 179 | about 1 | about 150, later 175 | always | **repaired**: was 32 more, up to 371, about 335 a minute |
| Ambulance | `oc-missions/src/emergency.rs` MEDIC_PAYS | 135, each call 32 more, up to 391 | 1–3.5 | about 150, later 175 | always | near the story; some late calls can hardly be driven in time |
| Street race Survey Mile | `work/jobs.json` races | prize 185, fee −35 | about 1 with the way back | up to 150 | always | **high** for work without a limit, see suggestion 1 |
| Street race Foundry Dash | `work/jobs.json` races | prize 260, fee −55 | about 1 with the way back | up to 205 | always | **high**: as much as the story, without a limit, see suggestion 1 |
| Bus shift | `oc-transit/src/shift.rs`, `lines.rs` FARE | a stop 6, on time +5, soft +4; 3 for each who gets on; perfect shift +40 | about 0.7 a stop | about 30 | always |  |
| Work for a group at its corner | `oc-hideouts/src/turf.rs` job | parcel 40, painting over 110; +10 for every 50 m | 2–3 with the minute of rest | 20–60 | a minute after the last |  |
| Sheep | `oc-farm/src/jobs.rs` pays, quick | 55, +15 under 80 s | 1.5 | about 45 | after 12 minutes |  |
| Stray cow | the same | 40 | 2 | 20 | after 12 minutes |  |
| Eggs | the same | 36 | 2.5 | 15 | after 40 minutes |  |
| Milk round | the same, CHURN | 95, −6 for each hard knock, seven at most | 5 | about 20 | after 12 minutes |  |
| Harrowing the field | the same | 60, +15 under 130 s | 2.5 | about 28 | after 12 minutes |  |
| Horse race | `oc-horses/src/course.rs` PURSE, RACE_ENTRY | 220, 100, 50; fee −50; again the same day 50, 30, 15 | 2–3 | about 70, then nothing | full pay once a day | settled, not touched |
| Jumping course | `course.rs` PRIZES, COURSE_ENTRY | 140, 70, 30; fee −20; again the same day 20, 20, 10 | 1.5–2 | about 65, then nothing | full pay once a day | settled, not touched |
| Feeding round at the zoo | `oc-zoo/src/tasks.rs` TIP, BONUS, PARTS | 45 a pen, +60 in time: 240, 177, 118, 59 | 4–5 | 50, then 38, 25, 13 | four a day | settled. The count of the day is not saved: loading a game starts it again |
| Zoo animals led home | `tasks.rs` EACH, ALL_HOME | 60 each, all eight +120 | 10–14 | about 45 | every third day |  |
| Zoo photo card | `tasks.rs` PICTURE, FULL_CARD | 5 a picture, full card +100 | 6 | about 24 | once |  |
| Alligator brought back | `oc-gators/src/tasks.rs` | 160–220 | 4–5 | about 42 | once a day |  |
| Counting eyes | `tasks.rs` COUNT_PAY | 190 for all, else 15 each | 4–5 | about 42 | once a night |  |
| Picture of the giant | `tasks.rs` PHOTO_PAY | 150 | 5 | 30 | once |  |
| Reef survey | `oc-sealife/src/tasks.rs` EACH, BONUS | 20 a kind, sixteen kinds; at ten +250, all +400 | 25–30 in all | about 35 | once |  |
| Turtle or whale freed | `tasks.rs` FREED | 60; 200 | 3–6 | 20–35 | two days of three |  |
| A watch brought back, a snake moved | `oc-wildlife/src/jobs.rs` WATCH_PAY, SNAKE_PAY | 90; 75 | 2–3 | about 35 | once a night; once a day |  |
| Wildlife pictures | `oc-wildlife/src/rounds.rs` SUBJECTS, BONUS | 40 to 200 for eleven animals, 500 the panther; full album +1,500 | 50–70 in all | about 50 | once |  |
| Bird book | `oc-birds/src/book.rs` | 15 a page, 15 a picture; ten +100, all +600 | 40 in all | about 30 | once |  |
| Parrot, envelope under the flowers | `oc-birds/src/story.rs` PARROT_PAY, ENVELOPE | 200; 120 | 4–6 | about 35 | once |  |
| Hunting: meat and skins | `oc-hunting/src/kinds.rs` | one clean shot: deer about 132, boar 119, rabbit 15, alligator 180; about half with many shots | 5–10 each | about 15 | a day: two, two, four, one |  |
| Hunting jobs | `oc-hunting/src/tasks.rs` | first hunt 100, boar in the fields 220, poacher 240, old stag 400 | 6–10 | 25–50 | boar and poacher every third day, the others once |  |
| Fishing | `oc-leisure/src/fish.rs` SPECIES | 1–84 a fish, a tuna up to 350 | 1–2 a fish | 8 by day, 23 at night, 30–35 at sea | always; the box holds twelve |  |
| Basketball, golf, arcade, air guns | `oc-leisure/src/hoops.rs`, `golf.rs`, `arcade.rs`, `range.rs` | 10; 15; 5; 10 or 25; a go −0, −5, −1, −5 | 1–3 | about 10 | a prize a day each |  |
| **Earned: found** | | | | | | |
| Jumps | `oc-finds/src/ramps.rs`, `book.rs` | fourteen of 200–400 (3,600 in all), +50 for each half turn; all +2,500; a longer jump 30 | 1–2 each | 150–250 | once; the 30 only for each metre more |  |
| Time trials | `oc-finds/src/trials.rs` pays | medals 200, 300, 600 on each of seven courses | 2–4 a try | 150–400 with gold at once | once each | much in a short time, but once: 7,700 in all |
| Crickets | `oc-finds/src/crickets.rs` | ten 1,500, twenty-five 4,500, all forty 12,000 and a car | 2–3 each | about 180 | once |  |
| On the sea bed | `oc-water/src/deep.rs` FINDS | 25, 40, 45, 55, 60, 70, 90, 110, 140, 190, 250, 480 | 2–6 each | 10–90 | back after 2–7 days |  |
| Boot of a parked car | `oc-bodywork/src/boot.rs` | one in eight 20–150, one in four goods of 60, 120, 180, 240; on average about 46 | 0.3–1 | 50–140 | each place once a day | much while nobody sees it; goods must be driven to a buyer, four to a car, and not with two stars |
| What people drop | `oc-combat/src/pickups.rs` purse, `oc-people/src/temper.rs` purse | 22–61 by kind of person, × 0.6–1.4, × 0.7–1.25 by district; criminal 60 (street mugger 20–80), officer 30 | 0.3 | not reckoned | each person once | a crime, and the police come when it is seen |
| **Earned: against the law** | | | | | | |
| Hideout, all of it | `assets/hideouts/hideouts.json`, `oc-hideouts/src/stash.rs` | 2,790; 3,700; 4,050; 4,240; 4,380; 5,110; 6,330; the tower 7,160. Safe ±15 %, +25 % for each extra guard, unseen +40 % | 10–14 | 300–400 | each full again after three days (144 minutes) | **high**: twice the story, but eight places and a fight; see suggestion 2 |
| Till: food | `oc-economy/src/shops.rs` till | 90–320 | 1.5–2 | with the police about 50, at most 135 for all tills together | 25 minutes |  |
| Till: guns | the same | 220–600 | the same | the same | 40 minutes |  |
| Till: bank | the same | 180–700 | the same | the same | 50 minutes |  |
| Till: stalls | the same | 15–70 | the same | the same | 25 minutes |  |
| Till: all other shops | the same | 55–240 | the same | the same | 25 minutes |  |
| Fare box of a bus | `oc-transit/src/lines.rs` takings | 30–90 | 1 | 30–90 | four minutes for the same bus | brings the police |
| Stolen car sold | `oc-economy/src/dealer.rs` SELL_SHARE, STOLEN_SHARE, GLUT | 30 % of the price as new, less when damaged: 50–345, army 570–1,800; then 75, 50, 25 % of that | 3–5 | about 25; army once about 300 | four a day |  |
| Own car sold | `dealer.rs` SELL_SHARE | 60 % of the price, less when damaged, at least 10 |  |  | each car | never more than it cost |
| Van with the cash bags | `oc-encounters/src/plays/van.rs` BAG, SAFE | 380 and 780 | 3–4 | about 330 | when the van comes | much, but rare and with the police |
| **Earned: meetings in the street (`oc-encounters`: one after 150–320 s, about twelve an hour)** | | | | | | |
| Purse brought back, or kept | `plays/street.rs` | 30–50; 60–100 | 1 | 30–100 | by chance |  |
| Help with a car, a lift, somebody late, a drunk brought home | `plays/road.rs`, `plays/rides.rs` | push 30, lift 40, hitchhiker 24, late +10, home 25–40 | 1–3 | 15–30 | by chance |  |
| Car thief stopped | `plays/road.rs`; other cars: `oc-traffic/src/getaway.rs` thanks | 45 or 90; 40–150 by the state of the car | 1–2 | about 50 | by chance |  |
| Shop thief, quarrel, stall, wallet, witness, looking away | `plays/street.rs`, `road.rs`, `trade.rs` | 25; 25; 45; 30 or 45; 20; 60 | 1 | 20–60 | by chance |  |
| Parcel for a stranger | `plays/trade.rs` | 40, or 5, 45, 80 | 2–3 | 15–30 | by chance |  |
| Race from the lights | `plays/road.rs` | stake ±100, each win 50 more, up to ±300 | 0.7 | up to 300 for a minute | by chance | luck and skill, rare |
| Boat adrift | `plays/road.rs` | 90 | 3 | 30 | by chance |  |
| Pea under the cup, cash box | `plays/trade.rs` | stake 20, 40, 60, twice that back; box 80 | 0.5 |  | by chance | five games at most |
| Street musician; card up the sleeve | `plays/trade.rs` | −5, or the hat 18–35; 60 | 0.3 |  | by chance |  |
| Old friends say thanks, or want something back | `plays/old.rs` | 45–120, curtain money 40–80; lying on the ground 25–60 | 0.5 |  | by chance |  |
| Mugging stopped, car watched | `oc-people/src/crowd.rs` | half the purse, at least 10; 25 | 0.5 | 30–50 | by chance |  |
| **Earned: property** | | | | | | |
| Barber | `oc-economy/src/estate.rs` BUSINESSES | −900; then 300 a day, a quarter more after the fire | a day is 48 minutes | 6 | once; the takings go in each morning | back in 3.0 days |
| Kettle Corner Shop | `oc-economy/src/estate.rs` BUSINESSES | −1,500; then 460 a day, a quarter more after the fire | a day is 48 minutes | 10 | once; the takings go in each morning | back in 3.3 days |
| Saltmarsh Market | `oc-economy/src/estate.rs` BUSINESSES | −1,700; then 500 a day, a quarter more after the fire | a day is 48 minutes | 10 | once; the takings go in each morning | back in 3.4 days |
| Slice Cellar | `oc-economy/src/estate.rs` BUSINESSES | −2,400; then 680 a day, a quarter more after the fire | a day is 48 minutes | 14 | once; the takings go in each morning | back in 3.5 days |
| Tin Oven Pizza | `oc-economy/src/estate.rs` BUSINESSES | −2,600; then 700 a day, a quarter more after the fire | a day is 48 minutes | 15 | once; the takings go in each morning | back in 3.7 days |
| Cask & Crown Liquor | `oc-economy/src/estate.rs` BUSINESSES | −3,500; then 900 a day, a quarter more after the fire | a day is 48 minutes | 19 | once; the takings go in each morning | back in 3.9 days |
| Dry Dock Liquor | `oc-economy/src/estate.rs` BUSINESSES | −3,800; then 950 a day, a quarter more after the fire | a day is 48 minutes | 20 | once; the takings go in each morning | back in 4.0 days |
| Volt & Wire | `oc-economy/src/estate.rs` BUSINESSES | −5,000; then 1,200 a day, a quarter more after the fire | a day is 48 minutes | 25 | once; the takings go in each morning | back in 4.2 days |
| Thread & Tack | `oc-economy/src/estate.rs` BUSINESSES | −7,500; then 1,600 a day, a quarter more after the fire | a day is 48 minutes | 33 | once; the takings go in each morning | back in 4.7 days |
| Gullet Burger | `oc-economy/src/estate.rs` BUSINESSES | −11,000; then 2,100 a day, a quarter more after the fire | a day is 48 minutes | 44 | once; the takings go in each morning | back in 5.2 days |
| Latch & Lead | `oc-economy/src/estate.rs` BUSINESSES | −17,000; then 2,900 a day, a quarter more after the fire | a day is 48 minutes | 60 | once; the takings go in each morning | back in 5.9 days |
| Brindle Fuel | `oc-economy/src/estate.rs` BUSINESSES | −25,000; then 3,800 a day, a quarter more after the fire | a day is 48 minutes | 79 | once; the takings go in each morning | back in 6.6 days |
| Rent, after signing | `estate.rs` RENT | 4,120 a day | the same | 86 | every morning, into the account, the day before | the end of the story |
| **Paid: mishaps and the law** | | | | | | |
| Hospital | `oc-combat/src/downed.rs` HOSPITAL_FEE | −75, at most what is in the pocket |  |  | each time |  |
| Bail | `downed.rs` BAIL | −150, half for giving up, at most what is in the pocket |  |  | each time | money in the bank is safe, see suggestion 3 |
| Traffic fines | `oc-police/src/stops.rs` fine | red light −80, wrong way −100, pavement −120, speeding −150 |  |  | at most every 180–300 s | the officer names the same sum |
| A quiet word with an officer | `oc-police/src/deals.rs` price | −150, −200, −250 or −300 |  |  | at one star | dearer than giving up (75), see suggestion 6 |
| Hunting fines | `oc-hunting/src/law.rs` FINE, OVER | protected animal −250 and the licence, one too many −60 |  |  | when somebody reports it | settled, not touched. The screen says "a fine" without a sum |
| Medic in the street | `oc-rescue/src/care.rs` price | −20 and −1 for each point of health, so −21 to about −120 |  |  | each time | can cost more than the hospital |
| Mugged | `oc-people/src/crowd.rs` | what the mugger gets |  |  | by chance |  |
| Peace with somebody who has a grudge; toll; dues | `oc-encounters/src/plays/old.rs` PEACE, `rides.rs` TOLL, `street.rs` DUES | −60; −60, or +60 for winning the fight; −50 |  |  | by chance |  |
| Dent, photo | `plays/road.rs` DENT, `street.rs` PRICE | −30; −80 |  |  | by chance |  |
| Monkey at the zoo | `oc-zoo/src/zoo.rs` | −10, sometimes +9 again |  |  | by chance |  |
| Tow lot | `oc-economy/src/garage.rs` FEE | −150 |  |  | each car |  |
| **Paid: cars** | | | | | | |
| Cab to ride in | `oc-missions/src/taxi.rs` cab_price | −8 and −0.05 a metre |  |  | always |  |
| A car of one's own brought to the kerb | `oc-missions/src/phone.rs` VALET_FEE | −60 |  |  | always |  |
| Repair; respray | `oc-economy/src/respray.rs` | −90; −120 |  |  | always |  |
| Used cars on the stands | `dealer.rs` STANDS | −240, −560, −640, −720, −980, −1,150 |  |  | always |  |
| Bikes to order | `dealer.rs` BIKES | −180, −310, −820, −940 |  |  | always |  |
| Cars to order | `dealer.rs` CATALOGUE | −190, −610, −690, −760, −790, −840, −880, −1,090 |  |  | always |  |
| Parts at the workshop | `oc-workshop/src/tune.rs` | −30 to −480 a part; the best of all −2,230; paint −120, second colour −80, plates −50 |  |  | always | also on stolen cars: settled, not touched |
| Fuel | `oc-fuel/src/stations.rs`, `serve.rs` CAN_COSTS | −0.54 to −0.64 a litre; can −12 |  | about 0.5 while driving | a tank lasts over an hour |  |
| **Paid: weapons (`oc-economy/src/goods.rs`; a friend takes up to half off)** | | | | | | |
| Guns | GUNS | pistol −95, flare gun −110, stunner −120, revolver −140, cutdown −190, shotgun −260, SMG −320, rifle −420, long rifle −1,150, launcher −4,800 |  |  | always |  |
| To throw | GUNS | two flares −24, smoke −40, grenade −75, fire bottle −20 |  |  | always |  |
| Rounds | GUNS | 15 pistol −15, 6 shells −18, 30 SMG −22, 30 rifle −30, 12 revolver −20, 4 darts −16, 3 flares −24, 10 long −60, launcher shell −350 |  |  | always |  |
| Parts and protection | GUNS | silencer −240, magazine −160, sight −130, lamp −40, vest −60, plates −220 |  |  | always |  |
| At the pawn shop | PAWN | hammer −15, crowbar −20, bat −25, golf club −35, knife −60 |  |  | always |  |
| **Paid: food, clothes, fun** | | | | | | |
| Food and first aid | `goods.rs`, `oc-wilds/src/people.rs` | −1 to −14, first aid −24 or −25, stew −9 |  |  | always | cheap: half of all health for 25 |
| Clothes | `oc-wardrobe/src/pieces.rs` | −8 to −160 a piece |  |  | once a piece |  |
| Hair, colour, shave, tattoo, bare arm | `oc-wardrobe/src/page.rs` | −15, −20, −8, −45, −30 |  |  | always |  |
| Bus, tram, ferry | `oc-transit/src/lines.rs`, `tram.rs`, `ferry.rs` FARE | −3, −2, −4 |  |  | always |  |
| Big wheel; whale trip; airboat | `oc-citylife/src/wheel.rs` FARE; `oc-sealife/src/tasks.rs` FARE; `oc-wilds/src/people.rs` | −5; −30, back when there was no whale; −60 |  |  | always |  |
| Zoo ticket, snack | `oc-zoo/src/tasks.rs` PRICE, SNACK | −14, −6 |  |  | a ticket is for the day, a full photo card is one for ever |  |
| Rod, bait | `oc-leisure/src/plugin.rs` | −25, −2 |  |  | once, always |  |
| Hunting: licence, loans | `oc-hunting/src/law.rs` FEE, `hunt.rs` LOANS | licence −120 for seven days; crossbow −20 a day, rifle −60 a day; lost −340, −1,150 |  |  | always |  |
| Hunting: bolts, rounds, call, maize | `oc-hunting/src/shop.rs` | five −15, ten −60, −35, −6 |  |  | always |  |
| Horse for a day; to keep | `oc-horses/src/breed.rs` | −25, −35, −40; −1,800, −2,900, −3,400, half of it back in exchange |  |  | always |  |
| Gift to the shelter | `oc-animals/src/shelter.rs` GIFT | −40, or what there is |  |  | for each dog | nobody is turned away for having nothing |
| **Paid: large things** | | | | | | |
| Homes | `estate.rs` HOMES | −600, −4,500, −12,000, −38,000; in Larkhaven −8,500, −10,500, −13,000 |  |  | once |  |
| Boats | `oc-economy/src/craft.rs` | −900, −1,900, −2,600, −4,200, −7,500, −9,500, −24,000 |  |  | always |  |
| Aircraft | `craft.rs` AIRCRAFT | −4,800, −14,000, −26,000, −45,000, −60,000 |  |  | once each | the last costs as much as all missions together bring, without the signing |
| Cash machines | `oc-cash/src/account.rs` AMOUNTS | ±100, ±500, all; no fee, no interest |  |  | always | moves money, makes none |

## What was out of line

| What | Then | Now |
|---|---|---|
| Corner Courier | 35 more every time, 815 from the twenty-first on: about 330 a minute, no risk, no end | 5 more every time, 215 at most: about 90 a minute |
| Fire engine | 32 more every call, 371 from the ninth on: about 335 a minute, no end | 8 more every call, 179 at most: about 175 a minute, like the ambulance |
| Street races | up to 205 a minute, no end | unchanged, suggestion 1 |
| Hideouts | 300–400 a minute while one is full | unchanged, suggestion 2 |

Looked for in the code and not found: a thing that can be bought and sold again for more, a till that fills while the player sleeps, a finished
mission that pays again (Corner Courier is the only one that does, and is meant to), a car without papers that turns into an own one, a sum on the
screen that differs from the one that is taken.

Small gaps that bring too little to be worth a repair: the feeding rounds paid today are forgotten when a game is loaded, and the oldest of
64 opened boots is full again on the same day.

## Suggestions for the owner

Matters of taste. Nothing of this is built.

1. **Street races pay fully once a day.** Now the same race can be won every minute, and brings as much as the story. Like the horse race it
   could pay the whole prize for the first win of a day, and after that only the entry fee back.
2. **Hideouts stay empty longer.** They bring twice what the story does. Five days until one is full again, not three, would make a robbery
   more of an event.
3. **The hospital and bail also take money from the bank.** Now it is enough to pay everything in at a machine: then dying and being arrested
   cost nothing.
4. **Taxi rides pay double.** Driving a taxi brings about 21 dollars a minute; a bus shift brings 30 and an ambulance 150.
5. **The medic is cheaper than the hospital.** Being patched up in the street costs up to 120 dollars, waking up in the hospital 75. The
   medic could take 60 at most.
6. **Bribing costs less than being arrested.** A tired officer wants 150 to 300 dollars and may still refuse; giving up costs 75. This
   belongs to the police, so it can wait until the five stars are gone through.
