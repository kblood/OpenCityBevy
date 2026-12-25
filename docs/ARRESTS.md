# What the police do with somebody else than the player

One course for muggers, car thieves, robbers, fights, drivers and passers-by. The player's own arrest and traffic stops are not part of it.
The rules are in `crates/oc-police/src/course.rs`, what is played out in `crates/oc-police/src/plugin/course.rs`.

## The course

1. **They arrive.** Of the crew one officer, the contact, talks; the second stands 2 to 3 m off. Nobody else joins, and the two keep the case
   until it is over, so nobody is sent back and forth.
2. **Orders** fit the deed: a word for small things, hands up for crimes, on the knees and an aimed weapon only for robbery and shooting.
3. **They answer**: comply, argue, run (one chase on foot) or fight.
4. **It ends** with a warning, a fine, an apology, or an arrest: handcuffs, a hand on the arm to the car, the back seat, and away to the
   station. The car and everybody in it are gone once the player neither sees them nor is within 110 m.

| Deed | Complies | Argues | Runs | Fights |
|---|---|---|---|---|
| Small: crossed at red, rubbish, looks like somebody | 75 | 22 | 3 | 0 |
| Drove badly | 70 | 30 | 0 | 0 |
| Broke something | 65 | 25 | 10 | 0 |
| Hit somebody | 60 | 30 | 10 | 0 |
| Theft, a stolen car, burglary | 60 | 15 | 25 | 0 |
| Robbery | 50 | 10 | 25 | 15 |
| Shot, or killed somebody | 55 | 5 | 10 | 30 |

| Deed | Warning | Fine | Let go | Arrest |
|---|---|---|---|---|
| Small | 45 | 30 | 25 | 0 |
| Drove badly | 40 | 55 | 0 | 5 |
| Broke something | 20 | 60 | 0 | 20 |
| Hit somebody | 40 | 40 | 0 | 20 |
| Theft, robbery, shooting, only reported | 0 | 0 | 10 | 90 |
| The same, seen by an officer | 0 | 0 | 0 | 100 |

All in percent. Of those who run 75 are caught and 25 get away. Whoever ran or fought is arrested; for a small thing it is a fine. A patrol
near the player speaks to a passer-by or a driver of its own accord every 4 to 7 minutes, for the first time after 2.5 to 5, also while a criminal is at large elsewhere.

## When something comes between

| What | Then |
|---|---|
| No free back seat, or the car is a wreck or more than 90 m away | another car comes, once; an officer waits beside them. After 90 s without one they walk, up to 250 m: to the officers' own car or to the station, whichever is nearer, and then to the other. The car that was sent for may still pick them up on the way. At the station they go in at its door, also while the player looks. Only when neither can be reached they are sent home |
| They are hurt: less than half their health | they sit down in handcuffs, and an ambulance is called. The medics patch them up on the spot, and they are led to the police car. The officers wait at most 90 s for the medics and 60 s more for them to finish; then an officer looks after them for 5 s instead |
| They are badly hurt: less than a quarter | the medics take them along on the stretcher, and the case ends there. If the ambulance had to stop more than 90 m away, they are patched up on the spot too |
| The contact falls | the second officer goes on; without either they run |
| The player gets stars | a small case ends, and a suspect who is not in handcuffs yet runs; whoever is in handcuffs stays with the contact |
| The player stands in the way | an order to step back, every 6 s at most, and no star |
| The player takes the police car | whoever sits in it gets out and runs |
| More than 150 m from the player and out of the picture | only the outcome is decided |

What a mugger took from the player comes back with the handcuffs. A stolen car stays where it is.
A police car does not wait in a junction for them either: its own crew drives it out first, and nobody is led to another car before that stands at
the side of a street. Every stage has a time limit
(`Stage::limit`), and on the way it counts from when they last came nearer; without a second car and a long walk a case is over within 90 s of the
first word. At most three at once.

## Looking at it

`scripts/play/police-warning.txt`, `police-fine.txt`, `police-traffic-stop.txt`, `police-mugger.txt`, `police-car-thief.txt`,
`police-hurt.txt`, `police-badly-hurt.txt` and `police-station-walk.txt` play it with pictures. Their step
`case` sets the outcome through `oc_police::wants::Rehearsal`; the game itself never does.
