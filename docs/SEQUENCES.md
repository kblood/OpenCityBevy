# Sequences

Short films in the live 3D city: the intro, the acts, the endings. No video files. Each one is a data file with shots; the player
for them is the crate `oc-scenes`, joined in `src/join/scenes.rs`.

## The one rule

**The game stands still while a sequence plays.** Nothing in the world moves, nobody earns or loses anything, the clock, the weather,
the goals and the saves wait. What is seen is a cast of its own that is put up for the picture and taken away afterwards, and the
city's own traffic, passers-by, helicopters, animals and smoke are hidden for as long. So a sequence that was watched, one that was skipped and one that is
switched off leave exactly the same world behind, and nobody can drive through the picture.

Whatever has a `Body` is left out of the picture by itself. Something that moves and has none, such as a torch in somebody's hand,
gets the marker `join::scenes::Moves` when it is spawned. A system in `Phase::Show` that counts with `Clock` or looks from `View`
sees the sequence's own while `Filming.on`: if it remembers anything by them, it has to wait for as long.

**It can begin at any moment**: at the wheel, on a horse, in the water, hunted. All of that stands still and goes on afterwards, and
whoever holds the way ahead at the end walks or drives on. Only while the player falls, lies, gets in or out of a car or has their
hands up does it wait, six seconds at most; and as long as a menu is open or the player is dead. Whoever goes to the title page or
loads a game in the middle of one has left it, and those that waited too.

What a sequence must therefore never be needed for: a rule, a reward, a goal, a place to be moved to. Those belong to the mission.

## How to use it

From a **mission file**, one line (`assets/missions/*.json`):

```json
"films": { "start": "act-two", "2": "the-napkin", "end": "the-receipt" },
```

`start` plays when the mission starts, a number when that goal starts (1 is the first), `end` when the mission is won, and `end/burn`
instead of it when the player picked the choice with the tag `burn`. The name is the file in `assets/scenes` without `.json`. A
mission's sequence is seen once in a life: a second try at the mission does not show it again.

From **code**, in any system, with the messages of `oc_scenes::wants`:

| | |
|---|---|
| `Roll("the-napkin".into())` | Plays a sequence as soon as no menu is open and the player is alive. Several wait in a line. |
| `Rolled { id, skipped }` | Said once when it is over, also when the setting left it out. Do not hang a rule on `skipped`. |
| `Showing` (resource) | `on` while one plays. It also is in `oc_contract::Filming`, for whoever draws. |

`Pressed::focus` is `Paused` for as long, as in the pause menu, so no system needs to know about sequences.

In a **play script**: `films on` (they are off in every automatic run), `film the-napkin` plays one, `film the-napkin 12` begins
it at its twelfth second (the cast, camera, light and music are as they are then; the first shot is not played), `hold space 0.7`
skips it, `until film 10` waits until one has begun and `until nofilm 90` until it is over, `new-game` begins as from the title
page. `film-stills the-napkin` writes one picture from the middle of every shot as `the-napkin-<shot>.png` (shots counted from 0 in
the file), silent and without the rest of the film, so a whole film can be looked through in about a minute. See
`scripts/play/intro.txt`.

## Skipping, and the setting

Hold Space, Enter, E or the pad's lower button for half a second; a ring fills. A tap does nothing but show the hint, and a key that
was already down when it began counts only after it was let go. It works from the first frame to the last. Escape or Start opens the
pause menu, and the sequence waits; so it does when the gamepad's battery is empty.

Settings, page Reading and comfort, "Sequences": **full**, **short** (only the shots marked `"short": true`; a sequence without any is left out) or
**off**. Lines are shown when "Subtitles" is on, which it is unless the player switched it off. Tests, bots and play scripts have
them off.

## The format

```jsonc
{
  "id": "the-napkin",              // as the file
  "hour": 17.5, "weather": "rain", // clear, cloudy, overcast, rain, storm, fog, snow; without them the game's own
  "music": "score_low",            // score_dawn (bright), score_work (busy), score_low (dark), score_end (the last pages)
  "cover": true,                   // the picture stays black until all is ready; only for the intro, others fade out of the game
  "cast": {
    "remy":   "you",                                  // looks as the player does now
    "stroud": { "seed": 4920, "coat": "#30303a" },    // a person: the seed is the face; top, legs, hair, hat as in `Wears`
    "mote":   { "car": "mote_hatch", "paint": "#8fae9b" },
    "boat":   { "boat": "cormorant_trawler" },
    "plane":  { "plane": "pelican_seaplane" }
  },
  "shots": [
    {
      "seconds": 6,
      "camera": { "from": [90, 3, 120], "to": [96, 2.2, 124], "watch": "remy" },
      "act": [
        { "who": "remy", "path": [[60, 134], [98, 134]], "speed": 1.4 },
        { "who": "stroud", "at": [100, 135], "face": "remy", "does": "talk" }
      ],
      "lines": [[0.8, "Stroud: Eleven years."], [3.4, "Remy: None?"]]
    }
  ]
}
```

**Places.** `[x, z]` stands on the ground there, `[x, y, z]` is exactly that; an anchor's name (`"shop-diner-1-door"`) or `"me"`, the
player's own place, works too. Metres, y up, north is -z.

**Camera.** One of these ways to move:

| Fields | |
|---|---|
| `from` | Stands still. |
| `from`, `to` | Slides, or a crane when the heights differ. |
| `path` | Flies through these places on a smooth line. |
| `orbit`, `radius`, `height`, `degrees: [a, b]` | Round a place. 0 is south of it, 90 east. |
| `follow`, `behind`, `up`, `side` | Rides along with somebody of the cast. A negative `behind` is ahead of them. |

and one of these to look: `look` (and `look_to`), or `watch` somebody of the cast at a height of `rise` (1.4 m). `lens` (and
`lens_to`) is the angle from top to bottom in degrees, 45 without it. `ease` is `both` (gently in and out), `in`, `out` or `none`.
`"home": 2.5` flies to the game's own camera in the last 2.5 seconds of the shot: the sequence then ends in the game without a cut.
Only the last shot can have it. In that shot the game's own people and cars are there again, the player too, each where they stand,
so nobody of them belongs in its `act`; and it needs the game's own light, so give it no `hour` and no `weather`. A sequence that
plays at another hour ends with a fade instead.

**Framing by intent** (the way to write a talk). Say whom the picture is of instead of where the camera stands: `"camera": { "frame": "wide", "of": "pax" }`.
`frame` is `wide` (about six metres of picture), `full` (a whole person), `medium` (waist up) or `close` (head and shoulders); `of` is
the one the picture is of, and `over` (optional) is the one whose shoulder the camera looks past; `hand: "left"` or `"right"` puts the
camera on that side of `of` as they face the other talker; `push: "in"` or `"out"` is a slow move. Give no `from`, `path`, `orbit`,
`follow`, `look` or `watch` with it. The camera is placed once, when the film begins, and keeps to one side of the line between two
talkers across their shots. Somebody who walks is kept in the eye by the camera, but it is placed by where they START: for a talk whose speaker first comes walking from afar, set `from` and `look` by hand (as in act one). If no place works, the sequence says which frame of
whom failed and why. Recipe: write the talk as shots with `frame` and `of`, then run the sequence test (`cargo test -p opencity-bevy
--test scenes`); it reports any picture that loses its speaker, cuts a head or jumps.

**Who does what** (`act`). Only who is named here is in the shot. `at` or `path`; `speed` in m/s along the path, or without it the
whole shot long; `from` seconds when they set off, negative when they are already on their way; `stops` and `starts`: a car brakes at
the end or pulls away at the beginning; `face`: degrees (0 south, 90 east) or somebody; `does`: `talk`, `phone`, `sit`, `hands_up`,
`cower`, `film`, `umbrella`, `guitar`, `meal`, `jog`; `in`: the car they sit in, with `seat` (0 drives). `lights`, `siren`, `blinker`
for cars.

**A shot also has** `seconds`, `lines` (`[second, "Name: text"]`; how long it stands follows from its length), `card`
(`{ "text", "under", "at", "seconds" }`, `"title": true` for the game's name), `fade: [in, out]` in seconds, `sounds`
(`[second, "gull"]` or `[second, "gull", place]`), `hour`, `weather`, `crowd: [cars, people]` (passers-by and traffic of the
sequence's own, on lanes and pavements near the picture; they keep clear of the cast, of the camera and of each other), and `short`.

**Rules the tests keep.** A line has at most 84 letters and a shot's lines fit into it; a sequence has at most 10 of them. The
camera is never inside anything solid, a tree or somebody. Everybody watched can be seen most of the time. Every name exists. A
short one lasts 10 to 25 seconds, an act or an ending up to 45, the intro 60 to 90. Each has at least one shot marked `short`. A cast has at most 24, a crowd at most 20 cars and 28 people.

## Run-time framing (`oc-scenes::live`)

For living people no film placed. Plain rules, no world types: the solid test is a closure, so the rules run on made-up scenes.

**Input**
- `people: &[Option<Person>]`: `Person { at: Vec3 (feet), height: f32, yaw: f32 (radians, facing) }`; `None` = not here (walked off, through a door).
- `talk: Option<Talk>`: `Talk { speaker: usize, to: Option<usize>, mid_line: bool, pause: bool }`. `mid_line`: a line is playing (no cut mid-word); `pause`: the speaker is between sentences, where a cut may come even in a line.
- `solid: &dyn Fn(Vec3) -> bool` (`true` = blocked).
- `dt: f32` seconds since the last step.

**Output**
- `Director::step(...) -> Result<bool, String>`: `Ok(true)` when the shot was replaced, `Ok(false)` when held or followed, `Err` with the first rule that stopped every candidate. The shot is `Director.shot: Option<Shot>` (`pick`, `eye`, `look`, `fov` in degrees, `offset`, `side`); `Director.cuts` counts placements.
- `place(people, &Pick, solid, prefer_side) -> Result<Shot, String>`, `track(&Shot, people, solid, dt) -> Option<Shot>`, `check(people, &Shot, solid) -> Result<(), String>`, `options(people, talk) -> Vec<Pick>`.

**Picks**. `options(people, talk)` lists the fallbacks: one person → `Medium`, then `Wide`; two present with a talk → `Two` (if ≤ 6 m apart), `Over`, `Medium` of the speaker; three or more → `Wide` of all. The director chooses what to show at events only (a change of people, a change of speaker, a timer):
- **Opening** (new talk, or someone came or went): an establishing `Two` (pair ≤ 6 m) or `Wide`; one person → `Medium`.
- **On each line** (a new speaker, then every 3 s): one of `Over` (the speaker over the listener's shoulder), `Close` on the speaker, `Medium` of the speaker, never the shot already on screen.
- **Long line** (4 s into it, once per line): `Close` on the listener, for 2 s, then back to the speaker.
- **Three or more**: `Wide` of all.

Choices come from a seeded generator (`Director::with_seed`): one scene and one seed give one film (tested).

**Rules** (`check`): the lens needs 0.25 m clear on every side (a wall right behind fails); no solid on the sight line; each subject inside the frame (|x|, |y| ≤ 0.8); nobody who is not a subject within 0.9 m of the lens or 0.45 m of the sight line.

**Cut timing**: a voluntary cut waits for `CUT_AFTER` = 2.5 s since the last cut, and never lands mid-word (`mid_line` without `pause`). A shot that no longer fits (a subject gone, a stranger in the way) is replaced at once, even mid-line. The same place is never shown twice in a row. A ten-line talk test checks at least three kinds of shot, both faces, the opening two-shot and no rule broken at any step.

**Following**: the same pick with subjects moved → `track` eases the eye toward subject + the stored offset (`FOLLOW_RATE` 2.0 per second), refusing any move through a solid or into a broken rule; if it refuses, the director places again (a forced cut).

**In the game**: `live-film <seconds>` (play step) runs the director for that long on the nearest pair who talk (`Street.pair`, chat's overheard pair), else the nearest walker, with the city's real solids (`Town.solids`). It writes the scenes' picture from the shot. A debug look for judging pictures, not a film. Cast: `oc_contract::Person` within 20 m of the player.

**Glances** (chat and errands, `src/join/chat.rs` `glances`): whoever listens to the player (the chat stranger, or the errand's person from `oc_errands::wants::Talking`) looks at the player; two who talk look at each other, the second with lag 0.3 s. Only the glances this makes are taken off again. Films keep their own.

**The mouth: not built.** It is a static plate in the figure's shape (`oc-figures/src/body.rs`, the `mouth` plate). Figures are drawn each frame from shared shapes (`Figure::draw`), so an open mouth needs a jaw part in those shapes, and for a near speaker one quad per frame at the head bone scaled by the openness. That is a few hours with the batch format and a picture check, so it waits.

## The list

| Sequence | When | What it shows | s |
|---|---|---|---|
| `intro` | a new game, and "Watch the intro" on the title page | Port Wren from the air and the water, the plaza, a car that is taken away, one last question, the inspector, Fairweather on his roof, the bus, Remy, the title | 76 |
| `act-one` | end of 1 *Final Notice* | The same morning: Pax with the red envelopes, from door to door. "I never open them!" | 31 |
| `act-two` | start of 11 *High Water* | The harbour at sunrise, and good business on the High Street | 32 |
| `act-three` | start of 22 *Penmanship* | The diner with one place too many, and Fairweather across the street, who sees a fountain | 24 |
| `act-four` | start of 29 *Reserve Duty* | The army comes up the avenue to guard a signature | 24 |
| `end-burn` | end of 32 *Fine Print*, burned | Two bays, the bank's lunch, lit windows in Midrise, everybody at the counter | 34 |
| `end-sign` | end of 32 *Fine Print*, signed | The young collector drives off, nobody at the diner looks up, Remy alone on the roof | 28 |
| `nineteen-minutes` | start of 20 *The Quay Credit Job* | The bank from across the street, and the bus | 14 |
| `full-house` | start of 21 *Paid in Full* | The diner with all friends in it | 14 |
| `forty-dollars` | end of 21 *Paid in Full* | Tess walks away; the phone. Without a word | 15 |
| `nine-o-clock` | goal 5 of 23 *Low Season* | White cars and the Stewards at the gate of the net shed | 12 |
| `applause` | start of 27 *The Regatta* | The yacht in the bay, and a microphone | 15 |
| `lamps` | goal 8 of 28 *Dead Air* | Four hundred and twelve people with lamps on the High Street | 16 |
| `nearly-six` | start of 31 *The Ledger* | Sawgrass Tower with everybody who guards it, and a speech that is practised | 14 |

Both endings leave Tess out of the picture, because the player may have sent her home in 28: her last scene is the mission's own.
To see them all in turn: `scripts/play/intro.txt`, `intro-skip.txt`, `acts.txt`, `films-ends.txt` and
`films-short.txt`. `films-hunted.txt` plays them into a chase and at a wheel.
