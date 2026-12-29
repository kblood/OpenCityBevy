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

- Reading the city: Port Wren's streets take about 630 ms (debug), and the places of both towns about 460 ms once the streets are
  read; the places now include the 84 Larkhaven houses from the export's boxes. The game reads Port Wren's city and streets once, for its people, and `Lives` takes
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
  asked yet` otherwise. The scripts are `scripts/play/lives.txt` (Port Wren) and `scripts/play/lives-larkhaven.txt`.

## Larkhaven

- Both towns are cut from the game's own streets (`Lives::load_with`): a pavement node belongs to Larkhaven when
  `oc_city::outland::larkhaven` says so, and every walk keeps the game's link id. So a resident's walk is the crowd's walk, and
  the same route code serves both towns. Larkhaven has its own town index on the streets (`Town::local`).
- Its places: 114 with doors, 84 homes and 9 work or shops. The 84 homes are the export's houses with no lot: 54 `house-real`
  houses (one unit each) and 30 `apartment-real` blocks (six units each). Their positions come from the tile boxes
  (`oc_city::export::Tile::houses`, see below). The 30 named apartments in `towns/larkhaven/lots.json` are not used for homes;
  their boxes are. Larkhaven's other named lots (towers, stores, the police and rescue stations) come from `lots.json`.
- Larkhaven's residents come in where the player is: the feed takes the town from the player's position (`visit::town_at`).
  The game's crowd (`oc-people`) asks the same feed, so there is no second crowd and no extra people per frame.
- The root test `residents_come_in_to_both_towns_from_the_real_city` asks the feed from a home in each town over five days.
- Larkhaven's export has no `spawns` in its layout and no `anchors.json`. The city reader takes both as optional.

## Houses with no lot

- The export draws a house with no lot as a group of boxes: 48 boxes per `house-real`, 610 per `apartment-real`, with the same
  `facade` index. Each tile names its lot-less sites in JSON order; the groups are in facade order. `oc_city::export` pairs them
  (`houses_without_lot`) and gives each a centre and size from its boxes. This pairing is by order, not by name, and is checked
  only by counts: in every tile, the number of lot-less sites equals the number of groups.
- Port Wren's lot-less houses are left out on purpose. Adding them would add homes, households and people to the city, and the
  city's people are fixed for now. They are drawn in the game and can be added when the population is raised.
- The exporter is not changed.

## Costs of the day

- The lives systems read the player's position once a game minute and the feed answers from a grid (`near`); the cost run is
  `costs begin` / `costs end` in the release game (see `docs/COSTS.md`). Results are in the next section once run.

## Limits in this version

- The door is the last pavement node by the destination. A visitor walks up to that node and then goes; the last few
  metres over open ground are not walked.
- Dropped places: 23 in all (18 in Port Wren, 5 in Larkhaven), off the walking network or with no pavement within 40 m of
  the lot's edge. Their names are in `Lives::dropped`.

## Data gaps

- No schools in the city data at all. Students have no school; they work evening part-time jobs instead.
- Larkhaven has no parks, bus stops or cafés in its data.
- Port Wren has two cafés (diner and burger). The pizza café is dropped because it is off the walking network.
- Port Wren's lot-less houses are not places yet (see above).

## Next steps

- Bus and car journeys: residents who take the bus or drive, using the stops and roads already in the city.
- Friends meeting: residents who share a friend list meet on their way, at a shop or a park.
- People who remember the player: a resident who has been robbed, helped or shouted at remembers it the next day.
- "Reality TV" mode: follow chosen residents through their day, with the camera on them and a card that names their home and job.
