# Friends in one city

Two to four players in one city: one opens their game, the others join it. Everybody goes wherever they like, also to different towns.

## The rules it is built on

1. **Every machine runs the streets around its own player**, with the systems it has alone: traffic, people, police, animals. They are
   made around the player already. So two players in different districts cost nobody anything more, and there is no limit to how far
   apart they are.
2. **Whoever made it keeps it** (`Kept`). Its machine moves it, thinks for it and takes its health off. To the others who are near it is
   a puppet: made with the usual `MakePerson` and `MakeCar`, `Owner("net")`, `Motion::Guided`, following about 100 ms late and evenly.
   Figures, sound and drawing need no change.
3. **Players who are together have one master.** Two players are together when they are nearer than 220 m, and stay so up to
   280 m; three and four join through one another (`oc_net::groups`, worked out by the host and sent as `Friend::group`). The
   master is the host if it is in the group, else the lowest number. Only the master makes new passers-by, traffic and parked cars
   for the group (`oc_contract::PlayGroup`), counts them over all that the group sees (whoever keeps them), and fills where there are
   fewest. Only the master takes one away for being one too many; nobody goes near a mate, or where a mate's camera may see it.
   What exists keeps its keeper, so nothing blinks; only a passer-by or a car of the traffic that is getting far from its keeper (180 m, 250 m) and is 30 m nearer a player who sees it becomes that player's, so that walking apart takes nobody away. What a player uses stays on
   their own machine. Apart, each is master for themselves. A guest who comes clears the traffic, patrols, buses and passers-by it made while
   alone (they are the same cars in the same places as the host's, and would stand in them), and a follower gives the master
   what it still keeps of the traffic and passers-by, two a frame (`src/net/newcomer.rs`, `mirrors/hands.rs`). A follower makes no new patrol or bus either. All else that is made out of nothing (animals, farms, cyclists of
   `oc-cycling`, encounters) is still made by whoever is nearest (`oc_contract::Turf::mine`).
4. **A thing changes hands only when it must** (`Want`, `Yours`): a car when somebody else sits down at its wheel; what a player leaves
   behind while a friend still looks at it.
5. **The host keeps what there is only one of:** time, weather, the rules, missions, businesses, and the saved game. It also keeps
   everybody's purse: each player has their own, and the host saves the guests' by their names. A guest's purse begins with what the guest brings
   (`Word::Brings`), so joining gives nothing; one who comes back finds it again. With the rule `shared_purse` all use the host's. The guest's own saved game is never touched; a game being played is autosaved before it joins.
   If the host closes the game, it is over for all.
6. **Everybody is believed.** Friends play together, so nobody guards against cheating, nothing is predicted and nothing is rolled back.
   Everybody has their own stars, and their own machine runs the police that hunt them.
7. **The game does not know the network library.** Lightyear is named only in `oc-net/src/wire/`. All else uses `oc_net::protocol` (the
   words) and `oc_net::seam` (the messages), and is tested by passing `SendWord` of one app to `HeardWord` of another.
8. **Alone nothing changes.** With `Side::Alone` no system of this runs and no frame costs more.
9. **Nothing hops in sight.** A puppet off its place walks or slides there; only what nobody sees may jump. Getting in and out is shown
   with the usual motions. Two copies of one parked car are settled before either player can see it.

## How far people and cars exist

Alone and together. Nobody is made or taken away nearer than 200 m unless it is out of the picture or behind something.

| | Made | Taken away | How many |
| --- | --- | --- | --- |
| People, near | 30 to 95 m | | the usual number, counted to 110 m |
| People, far | 110 to 200 m | beyond 215 m | 0.6 of the usual number |
| Traffic, near | 28 to 130 m | | the usual number, counted to 160 m |
| Traffic, far | 160 to 250 m | beyond 280 m | 0.7 of the usual number |
| Parked cars | as their places come within 220 m | beyond 228 m | the places there are, up to the quality's cap |

### What it costs

Measured on the owner's PC (RTX 5090), before against after the change of distances:

| | Before | After |
| --- | --- | --- |
| Frame time alone, Low | 5.5 ms | 5.5 ms |
| Frame time alone, Middle | 5.55 ms | 6.19 ms |
| Frame time alone, High | 5.9 ms | 6.7 ms |
| Two players, host sends | 23 to 27 kB/s | 27 to 28 kB/s |
| Four players, host sends | 170 kB/s | 197 to 215 kB/s (some 70 a guest) |

Four players cost some 1.7 Mbit/s of the host's upload, which an ordinary home connection has. Most of it is places. Left for
later: a smaller encoding of a place.

On a guest, the largest step in one frame beyond 40 m was 0.05 m for a person and 0.31 m for a car, at 60, 120 and 200 m.

A far passer-by is one of the crowd like any other, so nothing changes when somebody comes nearer; they are only posed less often
(every 12th frame beyond 130 m). The other players are told of people to 230 m (kept to 250 m) and of vehicles to 350 m.

## What goes over the wire

| What | How often | Lost ones |
| --- | --- | --- |
| `Place` of what a player keeps, to those near it | by the distance of the nearest who sees it, see below | do not matter |
| `ShownPerson`, `ShownVehicle`, `Kept` | when they change | sent again |
| `ShownThing`: a stretcher, a nozzle, a piece of hose or water | when it changes, at most 10 a second (hose and water 5) | sent again |
| `Word` | when it happens | sent again, in order |
| `SharedState` from the host (day, weather, and the host's season lock and Snow choice) | once a second and at a change | sent again |
| `Friend`: where everybody is | twice a second, at any distance | do not matter |

How often a place is sent: 20 a second within 30 m (the other players and what they drive, within 60 m), 10 within 60 m (150 m
for players), 7 within 100 m, 5 within 150 m and 3 beyond. What is sudden does not wait for its turn: a change in what somebody
is doing (a fall, death, getting in or out) or a change of speed of more than 1.5 m/s. What stands still is said again every
half second, every second when nobody who sees it is within 40 m. A hit is decided on the shooter's machine against what it
draws, so a slower rate does not spoil an aim. The puppet waits as long as its latest places were apart (at most 0.35 s), and
carries a moving thing over a place that got lost.

A mirror is an entity of its own beside the game's entity, with `NetId`, `Kept`, `Place`, `ShownPerson` or `ShownVehicle`, and `SeenBy`.
The player's own person is a mirror like any other, with `player: Some(number)`. The wire copies a mirror to the players in its
`SeenBy`, whoever keeps it, through the host when it is between two guests; there it arrives as an entity with the same components, but
without `SeenBy`. When it is no longer seen or no longer there, the copy is despawned.

`ShownVehicle` carries `Marks`: health and engine, dents, glass, lamps, tyres, and which doors, bonnet and boot are broken, torn off, held open or not caught. The game writes them on its own cars (`src/net/marks.rs`) and puts the keeper's on the puppets. A puppet's car never burns to a blast or becomes a wreck here, so a friend's burnt-out car has its dents and broken glass but not its soot.

### Things, and who lies on or carries them

What is neither a person nor a vehicle, and is to be seen by the others, has a mirror with `ShownThing`: what it is, and optionally
a tie to somebody who lies on it or carries it (`Bond::Lies`, `Bond::Carries`), how far they are onto it, and their looks. The game
writes `oc_net::mirrors::Thing` on its own entity and reads it from the puppet (`src/net/things.rs`). Somebody who lies on a thing
altogether is drawn as part of it: their puppet goes in the same frame as the thing says so, and not before. A bag on a courier's
back is `ThingKind::Loose("bag")` with `Bond::Carries`; the wire carries it, and `src/net/things.rs` does not write or draw it yet (plan below).

At a change of keeper the stretcher goes with the nearest medic and is pushed to the ambulance, water and nozzle stop, and a hose
goes with a firefighter.
Whoever walks home goes round walls and cars as passers-by do (`src/net/homing.rs`).

### Things that lie about

A dropped weapon, notes or a vest (`oc_combat::wants::Pickup`) is seen by all (`src/net/loose.rs`): its mirror is
`ThingKind::Loose` with the name of what it is and no tie, and it is drawn on the other side without `Pickup`, so that nobody
there can take it by walking over it. Who does walk over it says `Word::Want`; the keeper gives it away as it gives a car, with
what is in it and how long it has left, and there it is a `Pickup` again. Two who reach for it get one answer each: the first
gets it, the second is refused. The boxes of rounds that every game lays out by the start are each machine's own.

The couriers' duffel bag is seen and cannot be had by another (it carries `Cast`): the errand runs on its own player's machine.

Not yet: the notes that passers-by throw down are `oc_people`'s own list, and lie only where they fell.

## Purses, stashes and hacking (plan)

**Money.** The host holds every purse: cash, account and dirty money (`deeds/purse.rs`), keyed by the guest's installation. A
guest's own wallet is a copy, and what its game does to it goes to the host as `Pay`, `Banked` and `Dirty`. With `shared_purse`
there is one purse. A new rule that pays or takes money (a laundry front, a bag, a search by an officer) therefore only changes
`Wallet` where that player is, and needs nothing of its own. What is about one player and is not the wallet (the dirty money in a
bag, a front's books, a stash in a hideout) is the host's, in its saved game: a guest asks with a word of its own, the host
answers, and the guest never keeps a second copy. Fronts and hideouts are the host's; a guest uses them for the group and what
they earn goes to the host's purse, as a mission's pay does. Stashes of their own for guests are not planned.

**Hacking.** The puzzle and the trace run on the hacker's own machine, which alone knows the keys. The effect is decided by
whoever keeps the target: a car, by its keeper (a word with its `NetId` and the deed, answered by what its mirror then shows); a
camera, alarm, door or city switch, by the host, which tells all, so that one door is open on every screen. Police heat goes to
the hacker, whose own machine hunts them. The others see what the target does, not the hacker's screen.

## Tests stay on this machine

Windows asks the person at the PC about every new program, by name and folder, that listens to the network. So a game started with
`--play` opens to this machine only, `oc-net/tests/udp.rs` and `coop-probe` use 127.0.0.1, and a guest whose host is on 127.0.0.1
binds there too. A play between two machines asks for the network with `--lan`. A player's own game listens to the network.

## Who writes what

| Part | Files | Does |
| --- | --- | --- |
| Wire | `crates/oc-net/src/wire/`, `crates/oc-net/src/bin/` | Lightyear, open and join, versions, leaving, ping, copying mirrors both ways; carries `SendWord` to `HeardWord` |
| Mirrors | `crates/oc-net/src/mirrors/` | a mirror for everything this machine keeps, `SeenBy`, rates, changing hands |
| Puppets | `crates/oc-net/src/puppets/` | the others' mirrors as people and vehicles, even motion, friends as people |
| Deeds | `crates/oc-net/src/deeds/` | `Word`: seats in a shared car, shots, harm, crashes, sounds and voices, stars; the host's `SharedState` |
| Joining it to the game | `src/net/`, `src/systems.rs`, `src/start.rs`, `Turf` where people and cars are made, the title and pause page in `oc-hud` | `--host`, `--join`, "Play together", what only the host runs, saves |

`protocol.rs`, `seam.rs`, `Turf`, `PlayGroup` and this page belong to everybody: change them only by adding, in a commit of its own, and say so.

## Handing over

Nothing that somebody can see goes away because of who was keeping it. When a player is moved far at once (more than 80 m in a frame:
the hospital, a taxi ride) or leaves, the people and vehicles their game keeps go to the nearest other player who sees them, as they
are. When a friend's connection is lost, each game keeps the mirrors it is the nearest to. What nobody sees goes. What was given
away and is not heard of again within a few seconds goes too. Not handed over: the cast of a mission, a story's cars, and a car with
the leaving player in it. Open: in one pair play a city bus with its riders went at 95 m from the host (the bus service has no
hand-over), and it has not been reproduced since.

## What changes hands goes on, or goes home

Whoever takes over a person or a car goes on with what it was doing, or, where that cannot be carried over, sends it home in a way
that can be believed. Nobody is left standing for good.

- Passers-by and traffic go on: the crowd and the traffic of the new keeper take them up.
- A police car with its officers goes to the new keeper's police (`oc_contract::TakeOver`), who drive it off.
- Officers, medics and firefighters on foot walk back to a car of their own service that came with them, get in and leave: the
  police as above, an ambulance or fire engine as a car of the traffic. With no such car within 60 m, or no way to it (5 s without
  getting nearer, 40 s altogether), they walk off among the passers-by. What they were doing is not carried over: a fire burns out
  by itself.
- Somebody living who was lying in the road gets up after a few seconds.
- A mission's cast and a story's cars stay with the host, also when the host goes far away: a guest who is near goes on being told of
  them, and sees them move. When the mission then lets go of them (failed, won, given up) with another player within 200 m of a person
  or 250 m of a car, nothing is removed: people join the passers-by, a driven car joins the traffic, an empty one is left parked.
  The same holds for a second try, which clears the street at once behind the host's black screen: the guest's is not black.

### A raid that changes hands (not built)

A raid (`oc-laundry`) is to move to the player who is master where it is. Until it is on this line, its people and cars change hands
by the rules above. To move the raid itself, the laundry part must provide:

1. Its state as a string for `Baggage` or a word of its own: the front, the stage and the time in it, each car's part, line and leg,
   and each officer's place in it, with people and cars named by `NetId`.
2. A way to start a raid from that state on the new keeper's machine, with the entities already there and now its own.
3. A way to drop a raid on the old keeper's machine that removes nothing.

## The first version: what is left out on purpose

- One mission list and one saved game: the host's. A guest brings nothing, and what they keep (their purse) is in the host's save. A
  guest near the host takes part in a mission; the host has to be there for its steps.
- Playing against each other: the rules (`Rules`: purse, friendly fire, mode), money from one player to another and a score line are
  there; the only mode yet is `Free`.
- Films are shown to the host only; a guest sees a line about it.
- Rooms, boats, aircraft and horses come after streets, cars and weapons.
- Seasons: the host's season lock and Snow choice travel in `SharedState` (`Choices`). A guest playing together uses them, and its
  own Season and Snow settings are not changed and not used until it leaves (`played_by`, `protocol.rs`). The help line on the
  settings page says so. Snow lies on the ground both walk on, which is why the host's Snow counts too.
- Over the internet the host opens one UDP port in the router, or all use a network like Tailscale. No server of ours.
