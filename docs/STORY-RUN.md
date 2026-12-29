# All 32 main missions in one game

The first point of 0.7 in [ROADMAP.md](ROADMAP.md). The side stories are in [SIDE-RUN.md](SIDE-RUN.md).

**Now:** one script plays all 32 missions in one game that is never reset, about four hours of it. The fourth long run got through to the
end, but three chapters did not count as won:

- 25 chapters were won at the first try. Standing Guard and Office Supplies took two, Quiet Exit three; at a third try the
  script lets the player's wounds close, which the game does not. Penmanship was lost once after
  half an hour of waiting and won the second time.
- Getaway Arithmetic was lost three times, by a fault of the script and by its clock. It is won when it is played alone.
- High Water and The Ledger were not counted as won. Both were faults of the script: The Ledger, for one, runs straight on into The Fine
  Print, and that was taken for a loss. It counts right now.

Quiet Exit is won alone too, at the first try. **The next long run has to show all of it at once, on one version, without a chapter
given up.**

The chain still helps itself: after each mission the player is set down in the ring of the next one. The way between the missions, the
phone call, buying weapons and losing stars by the rules are not proven by it. The table says what that takes.

| Carried over | What stands in the way | What to do |
|---|---|---|
| **The way** | 23 km of road between the missions, up to 1.5 km at a time | Drive it, in a car from the street |
| **The call** | Rings for 10 s, and only when the player is free | A verb `next <id>`: take the job by phone, go to the ring, start |
| **Weapons** | A new game has none; scripts start with pistol and bat. Lent: bat (4, 5), pistol (7, 10, 23), shotgun (15, 20 loud, 28), rifle (29). What is lent stays with the player. An arrest takes all | Begin with `new-game`, buy as a player would |
| **Money** | $350, then 60 for the first mission, 38,000 in all. Hospital 75, bail 150, weapons, fuel | Log the cash after every mission; it must always pay for the next weapon |
| **Wanted level** | No work for a wanted player. 8, 10, 20, 23, 24, 25, 27, 29, 31, 32 give 1 to 5 stars and end them; the player's own crimes may leave some | A verb `lose-stars` that hides or drives by the rules, never clears |
| **Time of day** | A day takes 48 minutes: four to six days, with nights and rain. No mission asks for an hour; shops close | No `hour` or `weather`. What cannot be won in the dark or wet is a fault |
| **Losing** | One lost goal ends a script | "Try again" up to three times, each in the log |
| **Length** | 3 to 5 hours; a farm step holds 14 minutes | Up to 20 parts, each saved and loaded by the next |

**In this order**

1. The long run again, on one version, with every chapter won.
2. The way from one mission to the next by car, the call by phone, and losing stars by hiding or driving, without being set down.
3. A new game with nothing in the hands: buy weapons as a player would, and log the cash after every mission.
4. The proof for 0.7, with a table: mission, tries, minutes, cash, weapons, stars. The run takes one end, sign or burn; the other is
   played from the last save.

## What each mission needs from the one before

From the mission files. "From" is where the mission before leaves the player, with the way by road to the start; every ring takes only
a player without stars. Money is never asked for: the most that a mission costs is a weapon, fuel or the hospital.

| Mission | From, and the way | Needs |
|---|---|---|
| 1 Final Notice | A new game | Nothing |
| 2 Loose Pages | The diner, 0.7 km | 1 |
| 3 Light Fingers | The front of the bank, 0.7 km | 2 |
| 4 Standing Guard | The pawnshop, 0.4 km | 3. Lends a bat |
| 5 Glass Invoice | Downtown, 0.6 km | 3. Lends a bat |
| 6 Office Hours | The drop-off in the south, 0.6 km | 5 |
| 7 Courtesy Call | The High Street, 1.2 km | 4. Lends a pistol. Its choice stays within the mission |
| 8 Last Address | The Corridor in the north, 1.4 km | 6. Its stars are lost within it |
| 9 Night Manifest | Neri's meeting place in the east, 0.6 km | 7 and 8 |
| 10 Quiet Exit | The drop-off in the south, 1.3 km | 9. Lends a pistol |
| 11 High Water | The paint shop, 0.8 km | 10. A boat, which is there |
| 12 Breathing Room | The quay, 0.3 km | 11 |
| 13 Open House | The beach, 0.6 km | 10. Nobody may have seen the player in the show home for the bonus |
| 14 Ground School | The show home, 1.1 km | 13. A car with two seats |
| 15 Customer Survey | **The runway in the west, 1 km**, no car | 10. Lends a shotgun. The motel is filled up again |
| 16 Shallow End | The pawnshop, 0.9 km | 12 and 15 |
| 17 Office Supplies | The reeds, 0.8 km | 13 and 15. **Its choice decides 18 and changes 20** |
| 18 Cleaning Rota or Heavy Goods | The front of the bank, 0.7 or 0.6 km | 17, quiet or loud |
| 19 Getaway Arithmetic | The bank or the ledger garage, 0.5 km at most | 18. The Car Barn is filled up again |
| 20 The Quay Credit Job | The quay, 1 km | 19, and the choice of 17. Lends a shotgun when loud. **Four stars; the most money** |
| 21 Paid in Full | The south, 0.8 km | 14, 16 and 20. The 21,400 for Mara is told, not taken |
| 22 Penmanship | Midrise, 1 km | 21. Weapons stay put away while it runs |
| 23 Low Season | **The beach, off the water, 1.8 km** | 22. Lends a pistol. Three stars on the bay, called off at its end |
| 24 Interview Room | **The beach, out of a boat, 0.9 km** | 23. Weapons stay put away while it runs |
| 25 Stewardship | Behind the station, 0.1 km | 24. **One star at the start for whoever was seen leaving the station.** The depot is filled up again |
| 26 Guest List | The airstrip in the west, 1.1 km | 25. **Its choice changes 27** |
| 27 The Regatta | The quay, or **on the bay in the seaplane** and to the quay by water | 26, and its choice, above or below |
| 28 Dead Air | **The beach, off a jet ski or out of the seaplane, 1.1 km** | 27. Lends a shotgun |
| 29 Reserve Duty | The High Street, 0.6 km | 28. Lends a rifle. Five stars, which are lost within it |
| 30 Completion Day | The yard in the south, 0.8 km | 29, and whether Tess comes along (28) |
| 31 The Ledger | Before the tower | 30, and its choice, lobby or roof; Tess (28) |
| 32 The Fine Print | In the tower | 31; Tess (28). Three to five stars, which the end takes away |

What that means for the chain:

- **Choices** are kept by the save: `office-supplies`, `guest-list`, `dead-air`, `completion-day`, `fine-print`, and `interview-room/seen`.
  One long run plays one side of each; the scripts that stand alone play the other.
- **Four ends lie on or by the water** (22, 23, 26, 27) and one on the runway (14). There the next step is out of the boat or plane, ashore
  and to a car from the street, and that is where `next` has the most to do.
- **Guns** are lent before each fight that cannot be walked round. 19 and 25 lend none: whoever was arrested before goes in unseen or buys
  one, and there is money for it.
- **Hideouts** (lock-ups 7, show home 13, motel 15 and 28, Car Barn 19, net shed 23, depot 25, tower 31 and 32) are filled up again for the
  mission, whatever the player did there before; but not while the player still stands inside.
- **Stars** that a mission gives are lost or called off within it, in all of them. What may be left at an end are stars that the player
  earned by the way, for a car taken or somebody run over: `lose-stars` is for those.
