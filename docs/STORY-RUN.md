# All 32 main missions in one game

A plan for the first point of 0.7 in [ROADMAP.md](ROADMAP.md), not built yet. Read from the code and the mission files, not played.

**Now:** 32 missions make one game (Cleaning Rota or Heavy Goods, not both). 27 have a play script (1–18, 20, 22, 23, 26, 27, 29–32;
1–10, 12, 13 and 15–18 have not run yet, and 18 has one for each form), 5 have none: 19, 21, 24, 25, 28. Every script begins with
`mission <id>`: the player is put at the start, the stars are cleared, and only the missions needed before count as won. None goes on
into the next mission.

| Carried over | What stands in the way | What to do |
|---|---|---|
| **The way** | 23 km of road between the missions, up to 1.5 km at a time | Drive it, in a car from the street |
| **The call** | Rings for 10 s, and only when the player is free | A verb `next <id>`: take the job by phone, go to the ring, start |
| **Weapons** | A new game has none; scripts start with pistol and bat. Lent: bat (4, 5), pistol (7, 10, 23), shotgun (15, 20 loud, 28), rifle (29). What is lent stays with the player. An arrest takes all | Begin with `new-game`, buy as a player would |
| **Money** | $350, then 60 for the first mission, 38,000 in all. Hospital 75, bail 150, weapons, fuel | Log the cash after every mission; it must always pay for the next weapon |
| **Wanted level** | No work for a wanted player. 8, 10, 20, 23, 24, 25, 27, 29, 31, 32 give 1 to 5 stars, and some may be left | A verb `lose-stars` that hides or drives by the rules, never clears |
| **Time of day** | A day takes 48 minutes: four to six days, with nights and rain. No mission asks for an hour; shops close | No `hour` or `weather`. What cannot be won in the dark or wet is a fault |
| **Losing** | One lost goal ends a script | "Try again" up to three times, each in the log |
| **Length** | 3 to 5 hours; a farm step holds 14 minutes | Up to 20 parts, each saved and loaded by the next |

**In this order**

1. Scripts for the other 5, by the keys and without being put anywhere, as `main-01` to `main-18` are;
   what comes before their `mission` line stands for a save. Then the older ones that still use `place`, `hop` or `bring`.
2. The verbs `next`, `lose-stars` and `load`, and the retry; one job plays missions 1 to 3 from `new-game`.
3. The farm keeps a save from one part to the next. Today it empties the result folder for each version.
4. Act by act, each from the save of the one before.
5. Everything on one version, with a table: mission, tries, minutes, cash, weapons, stars. That is the proof for 0.7. The run takes one
   end, sign or burn; the other is played from the last save.
