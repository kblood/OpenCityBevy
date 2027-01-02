# Controller: the audit of wish 22, and the whole game on a pad

Two questions, answered from the code and its tests, not by feel: which parts of wish 22 (the PS5 pad) exist and are wired in, and
whether every key of the game can be reached with a pad. "Felt" means a real pad has been used; nothing here has been felt yet.

Sources: `crates/oc-dualsense` (the HID reports, the trigger effects, `feel`, `haptic`), `src/join/dualsense.rs` and `src/join/feelmix.rs`
(what the game sends), `src/join/rumble.rs` (gilrs for any other pad), `crates/oc-hud/src/bindings.rs` (the table of every action),
[`CONTROLS.md`](CONTROLS.md) and [`DUALSENSE.md`](DUALSENSE.md).

## 1. Wish 22, part by part

The wish: "triggers with resistance and kick when shooting, braking and accelerating; engine and the traffic's bass felt in the
hands; shaking by the surface; light in the controller when the police chase you."

| Part of the wish | What exists | Where it is wired | Tested | Missing |
|---|---|---|---|---|
| Trigger resistance when shooting | `feel::Weapon::click` gives a click per gun kind (automatic buzzes) on the right trigger | `dualsense.rs`: the hand (`Hand.weapon`, `loaded`) | unit tests in `feel.rs` (`an_automatic_buzzes...`) | felt on a real pad |
| Kick when shooting | `Weapon::kick()` per kind: shotgun > rifle > pistol > automatic, a thump in the grip | `dualsense.rs` reads `Fired` messages; pulses go to the motors | `feel.rs`, and the motor test in `dualsense.rs` | felt |
| Trigger resistance when accelerating | the right trigger: a lightly springy feedback while the pedal is pressed, up to strength 3 at the top speed (speed stands in for the revs) | `dualsense.rs` `Drive` (throttle, brake, speed, locked, surface, engine off, wrecked) | `feel.rs` (`the_brake_is_firmer...`) | felt on a real pad |
| Trigger resistance when braking | the left trigger: firmer with the speed (4 to 7), and a light buzz when the wheels lock (estimated: hard braking or the handbrake at speed, the game has no wheel model) | same as above | `feel.rs` (`the_brake_is_firmer...`, `locked_wheels_buzz...`) | felt; whether the estimate feels like a lock |
| Engine felt in the hands | engine revs and load go into the mix (`feelmix::wire_engine`, `haptic::Engine`) and out as motor levels, and now into the voice coils too | `feelmix::mix` each frame; `dualsense.rs` sends the motors and, with "Fine vibration" on, the coils | `haptic.rs` tests; `audio.rs` (`the_coils_take_channels_three_and_four...`) | **off by default**, and **not felt on a real pad**; the channel mapping (3 and 4) is assumed, see `DUALSENSE.md` |
| Traffic's bass in the hands | passing vehicles (distance, speed, heavy, lateral) become a level, reach 40 m | `feelmix::passing`, then the same motor path and the coils | `haptic.rs` | same as the engine |
| Shaking by the surface | the road under the wheels: a level from the car's speed (`road_speed`) in the mixer, and now the ground's own rumble on the motors: tarmac a faint hum, kerb and flags a knock each joint, grass a soft sway, wood planks a harder knock; rhythm from the speed | `dualsense.rs` reads the ground with `oc_sound::steps::ground` (the footsteps' lookup, not a new one) into `feel::Surface` | `feel.rs` (`each_kind_of_road_shakes...`) | felt on a real pad; the game has no gravel, sand, rails or cobbles, so those are not felt |
| Light when the police chase you | `feel::light`: red and blue flashes, at most twice a second, when the police want the player (`Scene.wanted`) | `dualsense.rs` writes the light bar; the setting "Controller light" turns it off | `feel.rs` (`police_flash_at_most_twice_a_second...`) | felt; the flashing setting is on by default only if the setting allows it |

In short: the triggers (now with speed), the kick, the police light, the road by surface kind and the rumble of the traffic are wired
and unit-tested. The fine haptics go to the pad's own audio device when "Fine vibration" is on (default off), with the coils on
channels 3 and 4 only. None of it has been felt on a pad. The game has no gravel, sand, rails or cobbles, so those are not felt.

## 2. Devices

| Case | What happens |
|---|---|
| DualSense over USB, Windows | `hidapi` finds it (vendor 054C, product 0CE6 or 0DF2, gamepad usage); reports `0x02`, 48 bytes. Triggers, light and motors. **Not tested on a pad.** |
| DualSense over Bluetooth, Windows | same device, report `0x31`, 78 bytes with CRC-32. Motors and light; the fine haptics are not available over Bluetooth on Windows. **Not tested.** |
| DualSense over USB or Bluetooth, Linux | the same reports through `/dev/hidraw*`. Needs the udev rule in `DUALSENSE.md`; without it the game runs with gilrs only. **Not tested.** |
| Steam Input on | Steam writes its own output reports; the last one wins, so triggers and lights may flicker. Advice in `DUALSENSE.md`. |
| No PS5 pad | nothing is written to any HID device. |
| Xbox or other gamepad | gilrs: the two motors (`rumble.rs`, on Windows through WGI, on Linux through evdev). No triggers, no light. |
| Keyboard and mouse only | unchanged; the pad's prompts stay on keys. |

## 3. The whole game on a pad

Each row is an action in `DOINGS` (`crates/oc-hud/src/bindings.rs`), its pad button, and how it is reached. A test fails when the docs
table and the code disagree, so the docs describe what the code does.

### Reachable with a pad

- **On foot**: walk, run, jump, crouch, cover, get in or out, use and talk, eat (X+L3), punch, block, aim, fire, reload, look behind,
  camera, phone (Pad up), pocket items, lamp on the gun (X+left).
- **Weapons**: next and last weapon (Pad right and left), weapon wheel (hold the next-weapon button), the nine weapons through the wheel.
- **In the water**: dive, swim, run, climb out.
- **Bicycle and horse**: sprint, brake, horn, headlights, handbrake and hop, aim and fire.
- **Car and boat**: throttle and brake (RT and LT), handbrake, horn, headlights, indicators (X+left and X+right), hazards (X+down),
  radio (next and last station), aim and fire, next and last weapon, look behind, the ring (hold the next-weapon button, point with the
  stick), boost (X+A), "see it again" (X+Select), back to the street (X+Start), noon/dusk/night (X+R3).
- **Aircraft**: up, down, turn, aim, fire, use, down to the street (Pad down held).
- **Everywhere**: map (Back), pause (Start), quick save and load and full screen (in the pause menu and settings, with the pad).
- **Menus, shops, phone and its apps, the map, the list of marks, settings, the controls list**: the shared menu actions (the cross,
  A to choose, B to go back, LB and RB for pages, RT and LT to zoom). The phone, shops and dialogs point by rows, which the cross moves.
- **Text fields** (names of players in co-op, a player's name on a save): Pad up and down turn the letter, and the pad types one letter at a
  time (`party.rs` "as typed by somebody with a pad"). No on-screen keyboard.
- **Minigames** (golf, basketball, tennis, pool, darts, the card table, mugs, arcade, air guns, fishing): the stick or the right stick
  points, A or RT act, B leaves. The docs table row "Golf, basketball, arcade, air guns, fishing" lists them. Pool, darts, tennis and the
  card table use the same shared actions, but have **no test that plays them with a pad**.
- **Co-op pages**: the same menu actions as the rest; the text fields above.

### Not reachable with one press on a pad

| Action | Key | Why | Fix |
|---|---|---|---|
| Last weapon in a car | Wheel up | no pad button of its own; reached by the car's weapon wheel | left as it is; the wheel shows all weapons |

Hide a tip (Backspace) is now X+B, and show the car's keys (K) is now X+Y, both added in step 3 and tested in `crates/oc-hud/tests/hud.rs`.

Nothing else in the table has no pad button. The nine weapons, the car's last weapon and the "Eat" chord are reached through the wheel or
a chord, which is the pad's way.

## 4. Fake pad tests

- Existing: the play script `scripts/play/gamepad.txt` drives the game through a made-up gamepad (`pad on`), and the controls test
  `the_list_of_controls_is_whole` checks the table against the docs.
- Fake pad, through the same button path as a real pad (`crates/oc-hud/src/plugin/tests.rs`): `a_pad_alone_plays_darts_pool_tables_and_fishing`
  (throw with RT, steady with LT, X lets a fish go or reloads, B leaves), `a_pad_alone_opens_the_phone_pauses_and_moves_the_menus`
  (the phone on the cross, Start pauses, the page takes the cross, B goes back), `a_pad_alone_drives_a_boat_and_flies_an_aircraft`
  (throttle RT, brake LT, handbrake A, horn L3; in the air the triggers climb and dive, the shoulders turn, A fires, B uses), and
  `the_pad_and_the_keys_take_turns_for_the_prompts`. `a_pad_hides_a_tip_and_shows_the_car_keys_with_x` covers X+B and X+Y.
- X is a chord key (X+B hides a tip, X+Y car keys, X+A boost, X+D-pad and X+L3 more), so a solo X is a button a chord also uses.
  Its `down` is on the press, as a hold; its `now` (the one-off press) is said on the release or after 100 ms of holding with no chord
  (`SHARED_WAIT` in `crates/oc-hud/src/bindings.rs`). Read in frames, with 50 ms frames in the tests:
  - before: a held X for reload was said on frame 7, the frame after a 6-frame hold (the release), i.e. as late as the hold;
  - now: said on frame 3 while still held (100 ms), or on the release if it is a quick tap.
  Affected in the default bindings: reload (on foot, in a car, on a bike, swimming), the one-off of "Aim in the air" (X), and anything
  else bound to X solo where a chord uses X in the same place. Not affected: the holds (aim, brake, handbrake, fire, run, block), which
  were and are down on frame 1. LB, RB and LT are not chord keys in the defaults, so they were said on frame 1 (measured) and still are.
  A user who binds a chord on LB, RB or LT gets the same 100 ms wait for a one-off on that button, and nothing for its holds.
  Tests: `a_held_x_for_reload_is_said_within_a_tenth_of_a_second_not_only_on_release`, `a_quick_x_tap_for_reload_is_said_on_the_release`,
  `x_with_a_chord_does_not_say_reload`, `a_held_x_for_a_hold_action_starts_on_the_press`, `the_shoulders_and_lt_are_said_on_the_press`.
- Not covered by a fake pad yet: the shops' own lists, the card table's pairs, and a whole game played from start to end. The co-op
  text fields can be written with a pad (up and down turn the letters, Right adds one, as the hint says), but no test presses that yet.
- Stopping at once (`src/join/dualsense.rs`, pure decision `plan` checked against `Pad::fake()`, which writes to a channel and no HID
  device): paused, lost window focus, death, unplugged, leaving the car, and closing the game each send the rest state and drop the queued
  shakes (`paused_the_pad_goes_to_rest_and_the_shakes_stop` and the five tests after it). The coils go silent on the same frames
  (`Plan.coils`). What is not tested: the Bevy system `drive` itself reads these flags from the world; that wiring is checked only by the
  owner-only check 1 below, not by a test.
- The games' and lists' buttons (`the_games_and_lists_have_a_pad_button_for_everything_they_read`): A jumps (pairs, darts line), B
  uses and leaves, Y gets in or out, RT throws and fires, LT aims (held), X is the other key (pool, fishing let go). Audit by reading
  the code: tennis, pairs, darts, pool, fishing and the shop and phone lists read only these actions; none had no pad button, so no stuck
  spot was found in that audit.
- Not covered end to end yet: a whole darts game and a whole pairs game started and finished with pad buttons through the full app.
  The whole-game tests in `oc-leisure` (`darts_go_by_turns...`, `every_table_plays_its_game_to_the_end`, `tennis_goes_on...`) drive the
  game's own action names, not the pad; the pad side of each action is the test above. The co-op text fields are typed with a pad in
  the menus' own code (see section 4), but no test types a name with a pad.
- Prompts and footers (`every_footer_and_prompt_names_the_pad_while_it_is_in_use` in `crates/oc-hud/tests/hud.rs`): menu footers are
  written with placeholders and said for the side in use (`A: choose  B: back` on the pad, `Enter: choose  Esc: back` after a key press).
  Prompts that other systems write with the first keys (`E  TALK`, `Space  CLIMB`, `HOLD F  JACK`) go through `Bindings::rekey` on the
  way to the screen (`plugin.rs` prompt and notice lines), so the pad gets its names there.
- Still naming keys, on purpose, and only on the keys side: the photo mode footer (`oc-camera/src/plugin/hand.rs`, the keys variant
  next to the pad variant), the "Press a key ... Esc stops" note when a keys player rebinds (`pages.rs`, pad side says the pad's pause
  button), the map footer for the keys side (`plugin.rs`, `(Side::Keys, _)`). Fixtures in tests only: `"Space  CLIMB"` in
  `oc-chat/src/plugin.rs`, `"Hold Space to skip"` in `oc-hud/src/film.rs`.
- Not checked: a text that a system shows without going through `rekey` or `say` and that names a key in a pad-only session. A grep
  over the non-test code found none beyond the keys-side ones above.
- The byte reports (triggers, rumble, light) are tested in `crates/oc-dualsense` against the layout in `DUALSENSE.md`.
- The fine haptics' device (`crates/oc-dualsense/src/audio.rs`) is tested with a fake list of devices and a fake buffer; no test opens a
  device.

## 5. Owner-only checks, with a real DualSense

1. The triggers: the gun clicks, the throttle and brake push back more the faster the car goes, and the brake buzzes when the wheels lock (the lock is an estimate from hard braking or the handbrake at speed).
2. The road: tarmac, kerb, grass and planks each feel as described, and the rhythm follows the speed; the kick of a shot is right. Over USB and over Bluetooth.
3. "Fine vibration" (off by default): turn it on and check the engine and the traffic are felt in the grips, and that nothing sounds from the pad's speaker. Then say whether it should be on by default.
4. The light bar flashes when the police chase, and goes back when "Controller light" is off.
5. Linux with the udev rule: the pad gets its triggers and light.
6. Steam Input off or on: no flicker of the triggers or light.
