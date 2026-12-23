# This version beside the web and Unity versions

Compared on 2026-12-22 by reading the code and the play scripts of all three: this one at 41b2efb9, web at 1f70c884, Unity at b63ab43.
Nothing was built or played for it. "Yes" means that the code is there and joined to the game, not that it was tried again.

Paths of this version start at the root, and `play/` is `scripts/play/`. Web paths start at `src/game/`, Unity paths at `Assets/OpenCity/`;
web paths with `public/` or `docs/` start at its root.
"No" means that a search of the code found nothing.

| Feature | Web | Unity | Bevy |
|---|---|---|---|
| Story in four acts | partly: 4 missions, `missions/data.js` | partly: the same 4, `Missions/Resources/OpenCityMissions/missions.json` | yes: 32 main missions, `docs/STORY.md`, `play/acts.txt`, `play/story-32-sign.txt` |
| Side quests, people with stories | partly: street races, taxi, `activities/` | no | yes: `docs/SIDESTORIES.md`, `docs/PEOPLE.md`, `crates/oc-encounters`, `play/people-pell.txt` |
| Criminal areas to rob or sneak through | no; shops can be held up, `business/stickup.js` | no | yes: `crates/oc-hideouts`, `play/story-20-quiet.txt` |
| Criminal groups that hold streets | no | no | partly: grudges and two hunters, `crates/oc-hideouts/src/plugin/street.rs` |
| Stealth | no | no | yes: `crates/oc-missions/src/stealth.rs`, `crates/oc-hideouts/src/sense.rs`, `play/story-29-quiet.txt` |
| Police by stars, roadblocks | yes: `city/police-response.js` | yes: `Session/PoliceHost.Roadblock.cs` | yes: `crates/oc-police/src/force.rs`, `play/tactics.txt` |
| Helicopter | at 5 stars: `docs/B7_POLICE_NOTES.md`, `city/police-air.js` | at 5 stars: `Session/PoliceHelicopter.cs` | at 3 stars: `crates/oc-police/src/heli.rs` |
| Army at 5 stars | no | no | yes: `crates/oc-army/src/hunt.rs`, `play/army.txt` |
| Crime without the player | yes, muggers and car thieves: `city/crime-world.js` | partly: a mugger of the player, `Session/Mugger.cs` | yes: muggers whom police arrest, `crates/oc-people/src/mind.rs`; car thieves who drive off, `crates/oc-people/src/thief.rs`, `play/car-thieves.txt` |
| Traffic offences | no | no | yes: a patrol that sees it stops the player for a fine, `crates/oc-traffic/src/law.rs`, `crates/oc-police/src/stops.rs`, `play/traffic-stops.txt` |
| Swimming and diving | yes: `water/swim-player.js` | no | yes: `crates/oc-water`, `play/dive.txt` |
| Boats | no | no | yes: `play/bay.txt`, `play/leisure-boat.txt` |
| Flying | no | no | yes: `crates/oc-air/src/flight.rs`, `play/plane.txt` |
| Bicycle | no | yes: `TwoWheel/Ride/BikeCatalog.cs` | no: four motorbikes, `BIKES` in `src/game.rs` |
| Animals | partly, cats, dogs and birds: `animals/index.js` | no | yes: `play/animals.txt`, `play/wildlife-night.txt`, `play/horses.txt`, `play/sealife.txt` |
| First person | only through a gun's sight: `combat/weapon-view.js` | no | partly: a scope, and a view over the bonnet (`VIEWS` in `src/game.rs`) |
| Quality levels | yes, four: `auto-quality.js` | yes, four: `Runtime/Tiers/QualityTiers.cs` | partly, three: they change the picture (`crates/oc-sky/src/wants.rs`), not how many people and cars there are |
| Quality chosen by frame time | yes: `auto-quality.js` | no | no |
| Spoken voices | yes: `social/index.js`, `public/audio/voices/` | no | yes, in the street and on the radio: `crates/oc-sound/src/voices.rs`, `crates/oc-sound/src/hosts.rs`; missions and news are text |
| Pick a weapon with a number key | yes: `combat/index.js` | yes: `Runtime/Weapons/PlayerWeapons.cs` | yes: `crates/oc-hud/src/bindings.rs`, `play/arms-keys.txt` |
| Homes, garages, own cars | yes: `buildings/index.js` | partly, garages: `Session/GarageHost.cs` | yes: `crates/oc-economy`, `play/estate.txt` |
| Rooms to walk into | yes: `buildings/index.js` | no | yes: `crates/oc-interiors/src/rooms.rs`, `play/interiors.txt` |
| Drive a bus as work | yes: `transit/shifts.js` | no | no: only rides, `play/transit-rides.txt` |
| Finished missions again | only the courier job: `missions/data.js` | only the courier job: `Missions/Runtime/MissionDirector.cs` | only the courier job: `open()` in `crates/oc-missions/src/mission.rs` |
| Crash replay | yes: `replay/viewer.js` | no | yes: `crates/oc-rewatch`, `play/crash-replay.txt` |
| Fuel, cash machines | yes: `business/index.js` | no | yes: `crates/oc-fuel`, `crates/oc-cash`, `play/fuel-cash.txt` |
| Snow | yes: `time-weather.js` | no | yes: seldom, all winter or never, as the settings say, `crates/oc-sky/src/weather.rs`, `play/snow.txt` |

## The twelve most worthwhile gaps

In the order in which a player would notice them. Small, medium and large compare the pieces of work with each other.

| # | Gap | Where | Size |
|---|---|---|---|
| 1 | **First person** on foot, in cars, boats and aircraft: a fifth step of the camera key, own arms and weapon in view, own head hidden | `src/game.rs` (`Eye`), `oc-figures`, `oc-combat` | large; on foot alone is medium |
| 2 | **Quality for weak machines**: fewer people and cars in Low, and an Auto setting that steps down when frames stay slow. `FULL` = 110 people and `CARS` = 26 are now fixed | `oc-hud`, `oc-people` (`population.rs`), `oc-traffic` (`plugin.rs`) | medium |
| 3 | **Spoken voices**: greetings, screams, shouts at drivers, police orders. The web version's pack is CC0, about 7 MB, and can be reused; its Opus files may need converting | `oc-sound`, `oc-chat`, `oc-people` | medium |
| 4 | *Done:* **Car thieves in the city**: somebody takes a car, a witness calls, police chase that car, and the player may help, watch or profit | `oc-people`, `oc-traffic`, `oc-police` | large |
| 5 | **Groups that hold their streets**: the three groups of the hideouts stand on their corners, know a player who robbed them, and lose or win back ground | `oc-hideouts`, `oc-people` | large |
| 6 | **Number keys for weapons**, 1 to 9, and in the key settings | `oc-combat`, `oc-hud` (`bindings.rs`) | small |
| 7 | **Radio with more to hear**: done; four songs a station, and hosts who speak of the songs, the hour, the weather and the player's deeds | `oc-sound`, `assets/sound/radio` | medium |
| 8 | **A bicycle** to ride, and cyclists in the streets. The sound for it is already there (`Make::Bicycle` in `oc-sound`) | `src/car.rs`, `oc-vehicles`, `oc-figures`, `oc-traffic` | medium |
| 9 | **Play a finished mission again** from a list by act, without changing the story or paying twice | `oc-missions` (`phone.rs`) | small |
| 10 | **Have the own car brought** by phone for a fee; now the player walks to it or fetches it from the tow lot | `oc-economy` (`garage.rs`), `oc-missions` (`phone.rs`) | small |
| 11 | *Done:* **Traffic offences**: a patrol that sees a red light run or wild speeding stops the player for a fine; driving on gives a star | `oc-police`, `oc-contract`, `oc-traffic` | medium |
| 12 | **Work as a bus driver**: stops, timetable, passengers and pay on the lines that exist | `oc-transit`, `oc-missions` | medium |

Next in line: sights and lamps for guns (medium; now only silencer and larger magazine, `crates/oc-combat/src/parts.rs`).

## Looked for, and not missing

Easy to take for gaps, but in the code: umbrellas and shelter for walkers in the rain (`crates/oc-people/src/mind/life.rs`), muggers in the
street, help with aiming on a pad (`crates/oc-combat/src/aim.rs`), own cars on the map (`crates/oc-economy/src/plugin/cars.rs`), larger letters
and colours for the colour-blind (`crates/oc-hud/src/settings.rs`), a second try in a failed mission (`play/story-again.txt`).
