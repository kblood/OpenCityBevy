# Lives: the street's people have a day

Every street person now has a home, a job or school, habits and a day. Their day is worked out from their number and the
city seed, never written by hand. In the street, people who are on their way somewhere come into view, walk to the door
they are going to, and go in. Nobody appears in sight.

The rules live in the `oc-lives` crate, which has no engine code. The game joins them in `oc-people` (the visitor feed and
the arrival rule) and in `src/lives.rs` (loading the cities and the F10 debug line).

## What a resident is

- `resident(number)` gives name, age group, sort, household, home, job, habits and friends. The same number always gives the
  same person.
- Households are four numbers each (`4 * household` to `+3`), of which one to four are here. Homes come from the city's
  real buildings: houses hold one unit, apartments six, and two households share a unit.
- Jobs come from the real places: offices, shops, garages, the hospital and the motel. Commuters mostly work days; students
  work evenings; some work nights where a place is open at night. Seniors and shoppers have no job.
- Habits (jogging, the paper, coffee, parks, shops) are chosen per resident from the same hash.

## How a day is worked out

- `plan(lives, resident, day)` builds the day as legs: stay somewhere until an hour, or walk to a place. Hours carry a small
  jitter of about six minutes per day. Day 0 is a Monday; days 5 and 6 are the weekend, and the weekend job is kept by week.
- A night shift carries over: the day after a night shift starts with the walk home.
- `where_is(lives, resident, day, hour)` finds where the resident is at that hour by looking at the plan directly. Nothing
  steps through the hours. The answer is `Inside`, `Outdoors` or `Walking`, and it is continuous: a person walking moves at
  most `WALK` (1.3 m/s) per second.
- Walks follow the town's pavement: each town has its own walking network with shortest paths computed once at load, in whole
  millimetres so ties break the same way on every machine.

## Near

- `Near::near_point(lives, point, radius, day, hour)` (and `near(place, ...)`) lists the residents out of doors within a
  radius, by number. Plans for the day are cached, and a grid is rebuilt at most once per game minute.
- Measured in the oc-lives tests (debug build, 4749 residents): a question within the same minute takes about 0.2 ms; a
  rebuild takes about 6 ms.

## The street

- `Residents` (in `oc-lives::visit`) is the feed. Each time the street looks (about twice a second, around the player, 95 m),
  it asks for the residents who are walking near the player.
- A walking resident becomes a visitor. Their route is the link of Port Wren's streets nearest them, then the pavement to the
  node by their destination's door. Their number is their identity, so the same person is met again later the same day, further
  along their walk.
- In `oc-people::population`, visitors come first. Strangers only fill what the usual crowd is still missing. A visitor
  appears only where the eye cannot see, as strangers already do.
- A visitor walks its route. When it reaches the end of the last link and nobody sees it, it is removed. If it arrives
  while in sight, its route is cleared and it stays in the street until it is out of sight. Holding it still in view is not yet
  checked in the game: the mind may still wander off, so the door is not yet reliable.
- The dead stay dead: a visitor who dies adds its number to a set. The set is saved under the key `lives.dead` in the save
  parts, and visitors in that set never come back.
- F10 logs the nearest resident out of doors within 60 m: their name, age, home, job, and where they are now.

## Limits in this version

- Only Port Wren's walk is used in the street. Larkhaven's walks are not the game's streets, so its residents do not come in.
- The door is the last pavement node by the destination. A visitor walks up to that node and then goes; the last few
  metres over open ground are not walked.
- A visitor who is frightened behaves as strangers do today. They are not yet sent back to their day.
- The `Lives` load in the game reads the city twice (once for the people's streets, once for the lives). It runs once, when the
  people come into the game.
- Larkhaven is read from `towns/larkhaven` beside the assets. Play folders do not have it, so in a play folder the feed is
  not attached and the log says so.

## Data gaps

- No schools in the city data at all. Students have no school; they work evening part-time jobs instead.
- Larkhaven has 84 houses without positions in the export (their sites have no lot), so they are not places. Larkhaven
  also has no parks, bus stops or cafés in its data.
- Port Wren has two cafés (diner and burger). The pizza café is dropped because it is off the walking network.
- Parking garages on car parks, the beach, the lake and some bus stops are dropped because they are off the walking network or
  in a separate piece of it.

## Next steps

- Bus and car journeys: residents who take the bus or drive, using the stops and roads already in the city.
- Friends meeting: residents who share a friend list meet on their way, at a shop or a park.
- People who remember the player: a resident who has been robbed, helped or shouted at remembers it the next day.
- "Reality TV" mode: follow chosen residents through their day, with the camera on them and a card that names their home and job.
