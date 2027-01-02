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
| Trigger resistance when accelerating | the right trigger: a lightly springy feedback while the pedal is pressed | `dualsense.rs` `Drive` (throttle, brake, engine off, wrecked) | `feel.rs` (`triggers` with `car(...)`) | **the resistance does not depend on speed** (the code says so: "no speed is known here yet") |
| Trigger resistance when braking | the left trigger: a firmer feedback | same as above | same | same as above |
| Engine felt in the hands | engine revs and load go into the mix (`feelmix::wire_engine`, `haptic::Engine`) and out as motor levels | `feelmix::mix` each frame; `dualsense.rs` sends the motors | `haptic.rs` tests | **only on the motors**: the fine haptics (voice coils) are rendered as samples, but nothing opens the pad's audio device (`DUALSENSE.md` section "fine haptics") |
| Traffic's bass in the hands | passing vehicles (distance, speed, heavy, lateral) become a level, reach 40 m | `feelmix::passing`, then the same motor path | `haptic.rs` | same: motors only, no coil output |
| Shaking by the surface | the road under the wheels: a level from the car's speed (`road_speed`) | `feelmix::mix` | `haptic.rs` (`road_level`) | **no surface kind**: gravel, grass and pavement feel the same; the level is from speed only |
| Light when the police chase you | `feel::light`: red and blue flashes, at most twice a second, when the police want the player (`Scene.wanted`) | `dualsense.rs` writes the light bar; the setting "Controller light" turns it off | `feel.rs` (`police_flash_at_most_twice_a_second...`) | felt; the flashing setting is on by default only if the setting allows it |

In short: the triggers, the kick, the police light and the rumble of the road and traffic are wired and unit-tested. The two real gaps
are the pedal resistance that does not follow speed, and the fine haptics (the bass) that do not reach the pad's own audio device.
Surface kinds are a third gap (speed only).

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
| Hide a tip | Backspace | the table has no pad button; tips go by themselves | step 3: X+B |
| Show the car's keys | K | no pad button; only "by the list of controls" | step 3: X+Y |
| Last weapon in a car | Wheel up | no pad button of its own; reached by the car's weapon wheel | left as it is; the wheel shows all weapons |

Nothing else in the table has no pad button. The nine weapons, the car's last weapon and the "Eat" chord are reached through the wheel or
a chord, which is the pad's way.

## 4. Fake pad tests

- Existing: the play script `scripts/play/gamepad.txt` drives the game through a made-up gamepad (`pad on`), and the controls test
  `the_list_of_controls_is_whole` checks the table against the docs.
- Step 3 adds one test per new binding through the same input path (a fake pad press of X+B and X+Y), and checks the hint text shows the
  pad's name for it.
- The byte reports (triggers, rumble, light) are tested in `crates/oc-dualsense` against the layout in `DUALSENSE.md`.

## 5. Owner-only checks, with a real DualSense

1. The triggers click and resist as described (and which valid-flag bits switch them on: `DUALSENSE.md` says "unverified").
2. The kick and the road shake feel right in the hands, over USB and over Bluetooth.
3. The light bar flashes when the police chase (and goes back when "Controller light" is off).
4. The pedals get resistance from the car (and whether speed should change it: it does not yet).
5. Linux with the udev rule: the pad gets its triggers and light.
6. Steam Input off or on: no flicker of the triggers or light.
