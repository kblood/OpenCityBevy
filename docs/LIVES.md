# Lives: the street's people have a day

Every street person now has a home, a job or school, habits and a day. Their day is worked out from their number and the
city seed, never written by hand. In the street, people who are on their way somewhere come into view, walk to the door
they are going to, and go in. Nobody appears or vanishes where the camera can see it.

The rules live in the `oc-lives` crate, which has no engine code. The game joins them in `oc-people` (the visitor feed and
the arrival rule) and in `src/lives.rs` (loading the cities, and the play verbs `resident follow` and `resident find` in
`src/play.rs`; F10 logs the nearest resident).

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
- Measured in the oc-lives tests (debug build, 4749 residents): a rebuild takes about 7 ms (once a game minute); a question
  within the same minute takes about 0.16 ms.

## Timings and memory

Measured in the oc-lives tests, debug build (`CARGO_PROFILE_DEV_DEBUG=0`), so release numbers will be lower:

- Reading the city: Port Wren's streets take about 335 ms, and the places of both towns about 595 ms once the streets are read
  (this includes Larkhaven's own streets). The game reads Port Wren's city and streets once, for its people, and `Lives` takes
  those streets rather than reading them again (`Lives::load_with`). So the game reads only Larkhaven's city for the lives.
  The game logs the load time as `lives: ... read in N ms`.
- Memory: the peak working set of a test that loads both towns is about 44 MB, against about 3.5 MB for the same test binary
  without the load. That peak includes the city read itself and is not a steady-state figure, and it has not been measured in
  the game.

## The street

- `Residents` (in `oc-lives::visit`) is the feed. Each time the street looks (about twice a second, around the player, 95 m),
  it asks for the residents who are walking near the player. `Residents::town` says whose streets the feed serves: Port Wren
  for the game.
- A walking resident becomes a visitor. Their route is the link of the street nearest them, then the pavement to the node by
  their destination's door. Their number is their identity, so the same person is met again later the same day, further
  along their walk.
- In `oc-people::population`, visitors come first. Strangers only fill what the usual crowd is still missing.
- The sight rule: every birth (visitors, strangers, the initial fill and the musicians) is made only where the eye cannot see
  it, and a removal happens only out of sight. Visitors who reach the end of their last link are given the walk in, through the
  door if there is one; a visitor at a house without a door stands a moment and goes. A test keeps the eye on the street for 15
  simulated minutes and checks every appearance and vanishing: 134 appearances and 22 vanishings, all out of sight. Visitors
  are let in only when the street has room, so only 16 of them came in during those 15 minutes.
- A visitor who is frightened is asked the way on once they are calm: `way_on` looks ahead up to two hours of their day for
  the next walk, and they carry on to it from where they stand.
- The dead stay dead: a visitor who dies adds its number to a set. The set is saved under the key `lives.dead` in the save
  parts, and visitors in that set never come back.
- F10 logs the nearest resident out of doors within 60 m: their number, name, age, home, job, where they are now (x, z), and the
  door they are going to (x, z).

## Play verbs

- `resident follow <seconds>`: the player walks about six metres behind the nearest resident out of doors, on the line from
  them to the door they are walking to. It ends when they go in (the log says which door) or the time is up.
- `resident find <number>`: the player walks to where that resident is now, or to their door if they are inside. The log says
  where they are.
- Both need the street to have asked the residents a question first (about a second into a play), and log `the street has not
  asked yet` otherwise. The script is `scripts/play/lives.txt`; it has not been run in the game yet.

## Larkhaven

- Larkhaven's streets are read the same way as Port Wren's, from its own export. Its pavement has real links, so its walks
  have routes on them: all 96 walks in the oc-lives test have one.
- Its places: 41 with doors (30 homes and 11 work or shops), from its named lots. Its tiles hold 84 `house-real` sites with no
  position, so they are not places.
- The residents' feed serves Larkhaven's streets with `Residents::town` set to 1. The root test
  `residents_come_in_to_both_towns_from_the_real_city` asks the feed for visitors in both towns over five days.
- Larkhaven is not in the game's world: the game walks Port Wren only. So Larkhaven's residents do not come into the game's
  street yet. Doing that needs a second street and crowd for Larkhaven, which the game does not have.
- Larkhaven's export has no `spawns` in its layout and no `anchors.json`. The city reader now takes both as optional: the
  spawn is the origin for Larkhaven (the game's spawn is Port Wren's) and it has no music stages or shop doors.

## Limits in this version

- The door is the last pavement node by the destination. A visitor walks up to that node and then goes; the last few
  metres over open ground are not walked.
- Only Port Wren is in the game. Larkhaven's residents are only in the feed for its streets (see above).
- Larkhaven is read from `towns/larkhaven` beside the assets. Play folders do not have it, so in a play folder the feed is
  not attached and the log says so.

## Data gaps

- For Larkhaven's 84 houses, the exporter would need, for each `house-real` site in `towns/larkhaven/tiles/*.json`, a `lot`
  with `x`, `z` and `yaw`, and a `footprint` with `width` and `depth`, as Port Wren's sites have. With those, the door is worked
  out the same way as for Port Wren's lots. The other Larkhaven sites (30 apartments, 4 towers and the rest) have no lot in the
  tiles either; their positions come from `lots.json`, by name. Adding the same two fields to them would let the tiles be the
  only source.
- No schools in the city data at all. Students have no school; they work evening part-time jobs instead.
- Larkhaven has no parks, bus stops or cafés in its data.
- Port Wren has two cafés (diner and burger). The pizza café is dropped because it is off the walking network.
- Twenty places are dropped in all, across both towns, because they are off the walking network or their door is too far from
  it: parking garages on car parks, the beach, the lake and some bus stops.

## Next steps

- Bus and car journeys: residents who take the bus or drive, using the stops and roads already in the city.
- Friends meeting: residents who share a friend list meet on their way, at a shop or a park.
- People who remember the player: a resident who has been robbed, helped or shouted at remembers it the next day.
- "Reality TV" mode: follow chosen residents through their day, with the camera on them and a card that names their home and job.
