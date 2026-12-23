# Where the sounds come from

Nothing here is taken from another game. Sounds that are not listed are made by `crates/oc-sound/src/synth.rs` when the game starts and
have the licence of the code. So are the three pieces of the street musicians, which are our own: `crates/oc-sound/src/guitar.rs`.

| Files | Source | Licence |
| --- | --- | --- |
| `ambience/insects_night` | BigSoundBank 1020 "Field cricket", Joseph Sardin | CC0-1.0 |
| `ambience/traffic_hum` | BigSoundBank 1080 "Ring road #1", Joseph Sardin | CC0-1.0 |
| `ambience/rain_loop` | BigSoundBank 1289 "Rain on concrete", Joseph Sardin | CC0-1.0 |
| `ambience/birds_day` | BigSoundBank 3575 "Birds in the City #1", Joseph Sardin | CC0-1.0 |
| `thunder/*` | BigSoundBank 2718 (Joseph Sardin), 3114, 3115, 3116, 3179 (Joseph Sardin and Axeline T.) | CC0-1.0 |
| `horns/*` | BigSoundBank 0258 (DenisChardonnet), 0850, 0969 (Joseph Sardin) | CC0-1.0 |
| `cars/*` | BigSoundBank 0187, 0189, 0674, 0966 (Joseph Sardin), 0290, 0291 (DenisChardonnet) | CC0-1.0 |
| `bikes/mc_engine_*` | BigSoundBank 0603, 0884 (Joseph Sardin) | CC0-1.0 |
| `bikes/*.wav` | our own seeded synthesis, OpenCityUnity `tools/vehicles/two-wheel-audio.mjs` | CC0-1.0 |
| `guns/*` | our own seeded synthesis, GameSystems `audio/gunshots` at `3c22a41f` | CC0-1.0 |
| `steps/*`, `hits/*` | our own procedural sounds, GameSystems `audio/ogg` at `6cfaff1b` | CC0-1.0 |
| `voices/*` | our own recordings made by a speech model for the web version of OpenCity, see below | CC0-1.0 |
| `radio/tracks/*`, the ten that `radio/provenance.json` lists | our own output of the music model ACE-Step v1 (code and weights Apache-2.0), see below | Apache-2.0 |
| `radio/tracks/*`, the ten others, and `radio/beds/*` | our own songs, written as notes and played by our own instruments, `tools/songs`, see below | CC0-1.0 |
| `radio/hosts/*`, `radio/hosts.json` | our own words, read by a speech model, `tools/hosts`, see below | CC0-1.0 |
| `radio/stations.json` | our own station names and song titles | as the code |

**Things made by `synth/things.rs`.** Own seeded synthesis from tones and filtered noise, written for this game on 2026-12-22; no recording
and no other game was used. Weapons: `silenced`, `stun`, `flare_shot`, `flare`, `fuse`. Rescue: `siren_hospital`, `siren_fire`, `beeper`,
`hose`, `clang`, `winch`, `medkit`. In the hand: `camera_shutter`, `rustle`, `meal`. Games: `cast`, `plop`, `reel`, `ball`, `rim`, `net`,
`putt`, `cup`, `air_rifle`, `plate`, `arcade_good`, `arcade_bad`, `arcade_level`, `arcade_crash`. Beach: `volley`, `rocket`, `firework`,
`big_wheel`. Transport: `bus_door`, `bus_bell`, `tram`, `tram_door`, `ferry_horn`. Wetland: `frogs`.

The BigSoundBank (LaSonotheque) recordings were fetched on 2026-12-16 and 2026-12-18 for OpenCityUnity and cut into loops there; its
`asset-ledger.json` has the address and checksum of each original.

**Voices.** No person was recorded and nobody's voice was copied. The lines are our own; the model Kokoro-82M (weights and its stock voices
Apache-2.0, run with kokoro-onnx, MIT) read them on our own machine for the web version of OpenCity, whose `public/audio/voices/LICENSE.txt`
puts all its audio files under CC0-1.0. `tools/pack-voices.py` picks the lines this game can use, gives each a meaning and writes them one
after the other into two files for each of the eleven voices, one loud and one calm; `voices/lines.json` says where each stands. To take in
new lines, make them there and run the script again.

**Hosts of the radio.** No person was recorded and nobody's voice was copied: each host is a blend of stock voices of Kokoro-82M (weights and
stock voices Apache-2.0, run with kokoro-onnx, MIT), the same model as above, on our own machine. The words are ours and stand in
`tools/hosts/lines.json`; `tools/hosts/make.py` reads them again. Stations, shops and people they speak of are made up.

**Our own songs.** Carbon Skyline, Static Hearts, Paper Lanterns, Second Cup, Burnt Toast, Fence Season, Plaza Siete, Ventana Abierta, Low
Clouds and Night Ferry, and the music under the hosts' words. Every note is written in `tools/songs/songs.py`, and `tools/songs/band.py` makes the
instruments from tones, plucked strings and noise; there is no recording, sample or model in them, and no tune is taken from another song.
The same notes give the same songs: `tools/songs/make.py`.

**Radio tracks of the music model.** The lyrics are our own, and the prompts name only genres and moods, never an artist or a song. `radio/provenance.json`
has the prompt, seed and settings of each track. The makers of the model do not list its training data one by one.
