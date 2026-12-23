# Side stories of Port Wren

Beside the main story of [STORY.md](STORY.md): five strangers with 17 missions, and two robberies with 8. Nobody has to play them, the
main story never waits for one, and none of them changes it. Tone, line length and the rules for dialogue are those of STORY.md.
Everything is our own invention.

## How they are found

- **On the street.** The first mission of a stranger does not ring. It is a mark on the map, and the stranger stands there and calls out
  when Remy comes near. A radio station mentions them once while they wait.
- **By phone.** Whoever knows Remy rings, always after the givers of the main story.
- Each opens after a main mission that has taught what it needs (boats after *High Water*, flying after *Ground School*).

## The five strangers

| Who | Wants | Changes from … to | Remy decides |
|---|---|---|---|
| **Halvard Quill**, 71, on the quay. Rings the radio every night as "the lighthouse keeper". He has no lighthouse: the one in the bay is Sunniva's | To be needed by a ship, once | a lonely caller with a story → somebody a crew steers by | Whether the harbour office learns of him: a post with a cap, or a light that nobody signs for |
| **Honoria Thwaite**, 78, retired judge. Fines cars by hand | Justice, in a size she can lift | a comic terror of the kerb → somebody who names her own verdict | Whether she goes to the station with her confession, or serves her sentence on her own street |
| **Ottoline Vesper**, 58, actress. Forty-one roles, all of them dead | To say one line and be heard | lying still for a living → standing up | The well-paid forty-second corpse, or eleven people and a line of her own |
| **Wendeline Moor**, 49, weather on the radio. Wrong for nineteen years | To be right, once | blames the sky → learns who bet on it | Tell the truth on the air, or stay wrong on purpose, because the whole city plans by it |
| **Tove Brannock**, 44, baker. Her bakery burned | To smell bread at five in the morning again | carries everything in one jar → has a door to open | Her own name over the door, or the Courtesy's money and a quiet life |

### Missions

| # | Mission | After | What one does |
|---|---|---|---|
| K1 | Nothing to Keep | High Water | Boat out, dive for a lamp that fell off a barge |
| K2 | Second-Hand Brass | K1 | Tail a dealer on foot; buy the housing back or lift it |
| K3 | A Light and Somebody | K2 | A van's headlamps are the light; hold the quay against people who like it dark |
| K4 | The Night Boat | K3 | Lay lamps on the water and stay beside a trawler until she is in. *Choice* |
| J1 | Contempt of Kerb | Light Fingers | Tow a coupe off the pavement by driving it, with its owner behind |
| J2 | Exhibit B | J1 | Tail a car across town and look at who takes the envelope |
| J3 | Time Served | J2 | She fines a patrol car. Lose the police without a weapon, with a judge on the back seat. *Choice* |
| A1 | Dead Centre | Courtesy Call | Sneak a costume trunk out of the Car Barn |
| A2 | A Speaking Part | A1 | In disguise into the Sunray Motel; she talks, you take a lease; then she bows |
| A3 | Curtain | A2 | Put up bills, fetch an audience, keep the Courtesy off the stage. *Choice* |
| W1 | Light Winds | Ground School | Instruments drift out to sea; collect them before the current does |
| W2 | A Pinch of Salt | W1 | Fly salt into three clouds, land, find out who bets on the weather |
| W3 | Partly True | W2 | Catch the bookmaker's car, bring Wendeline to the microphone in time. *Choice* |
| B1 | Proof | Standing Guard | A jar of forty-year-old dough sits in a van that is about to be cleared out |
| B2 | Bread and Water | B1 | Flour from the Tide's net shed, seen or unseen |
| B3 | Three Tiers | B2 | A wedding cake across town without a dent; then the groom runs |
| B4 | Opening Day | B3 | Keep the Courtesy out of the shop. *Choice* |

## Two robberies

**Philippa Crane** adjusts losses for an insurer. She knows what in this town is insured for more than it is worth, and by whom. She never
steals: she has things stolen that were going to be claimed for anyway. Three short missions prepare each robbery; one choice in each.
The robbery itself has other goals for each choice.

### House Contents: the show home in Alderbank

| Preparation | Choice | What it means on the day |
|---|---|---|
| **Contents Insured** (look at the house) | *Front door*, as movers, $500 | The guards hold the door open, until the picture is off the wall. Then the alarm goes in any case |
| | *Garden* | Nobody helps, but unseen means no alarm, no police, and the quiet pay |
| **Hired Hands** | *Bastian Fold*, upholsterer, no advance | Carries a sideboard as well: more money, and longer in the house |
| | *Ines Quick*, locksmith, $350 in advance | In and out at once, but she tells people about it: two stars that the other one would not have brought |
| **The Way Home** | *Road* | A fast car round the corner, and the guards' car behind it |
| | *Water* | A speedboat at the beach. Nobody follows by car, but first one has to get there, and it has to be brought in |

### Dead Weight: the Stewards' wages, flown in once a week

| Preparation | Choice | What it means on the day |
|---|---|---|
| **Flight Plan** (look at the airstrip) | *Road*: take the wages car on the airport road, $500 for the clerk | Fast and loud: a chase through the city until the driver gives up |
| | *Apron*: take the bags before they are loaded | On foot between people with torches; unseen pays more |
| **Second Chair** | *Gus Pell*, rally driver, retired by a tree | Drives ahead with the same car: only two stars, but he wants to be fetched afterwards |
| | *Dot Marlin*, radio amateur, $400 for valves | Talks over the police radio: no stars at all. But she drops a bag: go back for it, or lose $700 |
| **Soft Landing** | *Air* | A helicopter from the same apron: over everything, if one can fly |
| | *Road* | A van that looks like every other van: slow, but no one can fall off it |

## Money

The strangers pay $340–880 a mission, rising with each of them, and all 17 together about $9,900: less for the same time than the story's
$1,900 for ten minutes. *House Contents* brings $4,080 with its preparation, $500 more unseen and $900 more for the sideboard; *Dead Weight*
$4,760, and $500 more unseen. Each takes about twenty-five minutes. The better endings of the strangers pay *less*; what one gets is a
different last scene and what the radio says. What makes a robbery easier costs something in its preparation: the movers' overalls and the
clerk $500 each, Ines $350, Dot $400. (Times are estimates until somebody has played them.)

## In the files

Missions are `assets/missions/<id>.json` as all others, with a `side` entry: `who` stands on the street and calls (`hails`), `radio` is
said while they wait. Without `who` the giver rings. The street part is `crates/oc-missions/src/plugin/strangers.rs`. At most
one stranger stands in the city at a time. The tests in `crates/oc-missions/src/tests/side.rs` play every combination of the robberies, and
`scripts/play/side-*.txt` play the strangers' first missions, Time Served, Flight Plan, Second Chair and three
ways through the robberies in the game; `side-look.txt` only looks at four of the others.
`side-kerbs.txt` goes to the kerbs where Gus is fetched and set down in Dead Weight, and to Neri's in Last Known Address.
