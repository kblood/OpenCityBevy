# Versions and plan

A version number has three parts: `0.<milestone>.<build>`. The build is the number of the owner build, so `0.5.28` is play-28, the 28th build, made while milestone 0.5 is open. It is the first build with a number; those before it call themselves 0.1.0. The build number goes on counting when a new milestone starts.

The web version used 0.2, and 0.3 and 0.4 were planned for it. This version starts at 0.5, so no number means two things.

A milestone closes when every line under "Done when" is true. New ideas go into the milestone they fit, not into the open one by default. The owner decides the order and when a milestone is done.

| Milestone | About |
|---|---|
| 0.5 | The whole city: everything that was ported or added is in and joined |
| 0.6 | Fair play: police, difficulty and traffic |
| 0.7 | The story from start to end |
| 0.8 | Look and sound |
| 0.9 | Everywhere: browser, gamepad, slow and fast machines |
| 1.0 | Finished |

## 0.5 The whole city (open)

Done when:
- the filled blocks work: car parks can be reached, people use parks and courts, no wall is left bare
- the view from the driver's seat has a real wheel, hands and instruments
- mission 23's helicopter really follows the boat
- no known fault stops the player, a car or an ambulance for good
- traffic gets past a standing ambulance, fire engine or tow truck
- every play script passes, or its failure is explained

## 0.6 Fair play

Done when:
- the owner has played one to five stars and the difficulty is set after that
- police cars do not cut in without warning, and a patrol reacts to what it sees
- traffic has no car that stands for more than 30 s without a visible reason
- wanted level, fines, prices and pay have been gone through together

## 0.7 The story from start to end

Done when:
- all 32 main missions have been won in a play, one after the other, in one game (what stands in the way: [STORY-RUN.md](STORY-RUN.md))
- every side job and errand has been played to its end (which have a script for it: [SIDE-RUN.md](SIDE-RUN.md))
- every mission can be saved before, lost, and tried again
- the texts have been read through as a whole

## 0.8 Look and sound

Done when:
- somebody has listened to all voices, steps, engines and radio stations
- dark rainy nights can be played
- people, vehicles, houses and countryside hold together in one look
- the menus, the map and the phone have been gone through as a whole

## 0.9 Everywhere

Done when:
- the game runs in a desktop browser, or it is written down why it does not
- all of it can be played with a gamepad, and keys can be changed
- [Automatic picture quality](LOOK.md#the-three-quality-steps) chooses a level from measured frame work
- it runs for two hours without growing in memory
- saves from 0.9 are kept working from here on

## 1.0 Finished

Done when the owner has played it and says so, with no known fault that spoils a game.

## Beside the plan

The Amiga version has its own packages and follows when its speed allows.
