# DualSense (PS5 pad): what we know, what we built, what is felt

The game can drive a DualSense (and a DualSense Edge) over HID: its adaptive triggers, its two motors, its light bar and its player
lights. It works while the pad is plugged in over USB or paired over Bluetooth. Without one, nothing is written anywhere.

**Status: built and tested by reading and by unit tests (see the end). Nothing has been felt on a real DualSense yet.** The byte
layouts come from the kernel driver and from SDL, and are checked against each other; the trigger effects come from a community
generator. Anything that a real pad must confirm is marked **unverified**.

## 1. Facts, with sources

### Does gilrs rumble a DualSense?

- **Windows:** gilrs 0.11 uses the Windows Gaming Input backend by default (`default = ["wgi"]` in its `Cargo.toml`). Its
  force feedback calls `GamepadVibration` on the device ([gilrs-core 0.6.8, `windows_wgi/ff.rs`](https://docs.rs/crate/gilrs-core/0.6.8/source/src/platform/windows_wgi/ff.rs)).
  So a DualSense that Windows presents as a gamepad gets the classic two motors through gilrs. **Not tested here.**
- **Linux:** the kernel driver `hid-playstation` creates a memless force-feedback device with `FF_RUMBLE` for the DualSense
  ([`hid-playstation.c`, `input_ff_create_memless`](https://github.com/torvalds/linux/blob/master/drivers/hid/hid-playstation.c)).
  gilrs-core sends `FF_RUMBLE` effects through evdev ([gilrs-core 0.6.8, `linux/ff.rs`](https://docs.rs/crate/gilrs-core/0.6.8/source/src/platform/linux/ff.rs)).
  So gilrs rumbles the DualSense on Linux through the kernel. **Not tested here.**
- **What gilrs cannot do:** the triggers, the light bar, the player lights and the fine haptics. Those are only in the HID output
  report (below), which gilrs does not write.

### The HID output report

Both reports are the same 47-byte "common" block; only its place and the header differ.

| | USB | Bluetooth |
|---|---|---|
| Report id | `0x02` | `0x31` |
| Length we send | 48 (SDL sends 48, the kernel 63) | 78 |
| Header | id | id, sequence (high nibble, counted 0 to 15), tag `0x10` |
| Common block starts at | byte 1 | byte 3 |
| CRC | none | CRC-32 (zlib) over `0xA2` then bytes 0 to 73, stored little-endian in bytes 74 to 77 |

Sources: the kernel's report structs and CRC code ([`hid-playstation.c`, `dualsense_output_report_bt/usb`, `dualsense_send_output_report`](https://github.com/torvalds/linux/blob/master/drivers/hid/hid-playstation.c)), and SDL's effect writer with the same tag and seed ([`SDL_hidapi_ps5.c`, `HIDAPI_DriverPS5_InternalSendJoystickEffect`](https://github.com/libsdl-org/SDL/blob/main/src/joystick/hidapi/SDL_hidapi_ps5.c)). SDL uses `0xA2` as the CRC seed for output and `0xA1` for input, as the kernel's `PS_OUTPUT_CRC32_SEED` does.

Offsets in the common block (offset from its first byte; add 1 for USB, 3 for Bluetooth to get the report byte):

| Common offset | Meaning | Source |
|---|---|---|
| 0 `valid_flag0` | `0x01` compatible vibration, `0x02` select classic haptics (no audio haptics), `0x04` right trigger, `0x08` left trigger (**unverified**) | kernel, SDL |
| 1 `valid_flag1` | `0x04` light bar control, `0x08` release the LEDs back to the pad, `0x10` player lights | kernel |
| 2 | weak motor, right, the high one | kernel `motor_right`, SDL `ucRumbleRight` |
| 3 | strong motor, left, the low one | kernel `motor_left`, SDL `ucRumbleLeft` |
| 10 to 20 | right trigger effect (11 bytes, mode first) | SDL `rgucRightTriggerEffect` |
| 21 to 31 | left trigger effect | SDL `rgucLeftTriggerEffect` |
| 38 `valid_flag2` | `0x04` improved rumble on firmware 2.24 and later (not used) | SDL `ucEnableBits3`, kernel `COMPATIBLE_VIBRATION2` |
| 43 | player lights, five bits, bit 2 the middle one | kernel `player_leds`, SDL `ucPadLights` |
| 44 to 46 | light bar red, green, blue | kernel `lightbar_red/green/blue`, SDL `ucLedRed/Green/Blue` |

The kernel's structs and SDL's struct agree on every offset above, which is the main reason to trust them.

### Which bits make the motors move

The kernel's comment at the rumble code says it selects classic rumble style haptics and enables it
([`hid-playstation.c`, around line 1352](https://github.com/torvalds/linux/blob/master/drivers/hid/hid-playstation.c)); the defines are
`DS_OUTPUT_VALID_FLAG0_COMPATIBLE_VIBRATION` (bit 0) and `DS_OUTPUT_VALID_FLAG0_HAPTICS_SELECT` (bit 1). SDL sets bit 1 ("disable
audio haptics") whenever it uses the motors. So we set `0x03` whenever we write, and the motor bytes say how hard.

### The adaptive triggers

The kernel driver does not use the triggers. Their effects come from Nielk1's trigger-effect generator, a C# source in a gist
([TriggerEffectGenerator, ExtendInput, MIT](https://gist.github.com/Nielk1/6d54cc2c00d2201ccb8c2720ad7538db)), which lists the mode
bytes and writes the parameters; we read its factories:

| Mode byte | Effect | Parameters we write |
|---|---|---|
| `0x05` | Off (the generator's official Off; its factory writes nothing, so a zeroed trigger is mode `0x00`) | none |
| `0x21` | Feedback: resistance from a zone on | zones 0 to 9 as bits 1-2 (active) and 3-6 (three bits per zone, strength minus one) |
| `0x25` | Weapon: a click between two zones | zones as bits 1-2, strength minus one in byte 3 |
| `0x26` | Vibration: buzz from a zone on | active zones (1-2), amplitude per zone (3-6), frequency in hertz in byte 9 |
| `0x22`, `0x23`, `0x27` | Bow, galloping, machine | not used yet |

Which valid-flag bits switch each trigger's effect on is **unverified**: the kernel has no trigger code, and the generator's
gist does not show the report writer. We set bits `0x04` and `0x08` in `valid_flag0` (from memory of community code). If the
triggers do nothing on a real pad, that is the first thing to change; the test program (section 5) is for that.

### Light bar and player lights

The light bar is a plain colour (bytes 44 to 46). Bit `0x04` of `valid_flag1` says we are setting it; `0x08` releases the LEDs,
which hands the light bar and the player lights back to the pad's own state. We release them at exit, in pause and when the
"Controller light" setting is off. The five player lights are one byte, bit 0 the outermost.

### The fine haptics (the "audio" haptics)

- The DualSense's fine haptics are voice-coil actuators, driven from sound rather than from the two motor bytes. There is no
  Sony specification here; what follows comes from the community reports linked below.
- Over USB the pad also shows up as a **USB audio device** with several channels. A Wine developer reports four channels, with the
  rear pair used for the voice coils and the front pair for the speaker and the jack ([WineHQ list, 2022](https://www.winehq.org/pipermail/wine-devel/2022-July/222742.html)).
  A Wccftech report describes the same rear-channel split from testing ([Wccftech](https://wccftech.com/dualsense-controller-shown-playing-dooms-original-soundtrack/)).
  The DS5Dongle project feeds the pad from a 2-channel 48 kHz USB audio device and filters the bass into the actuators
  ([loteran/DS5Dongle](https://github.com/loteran/DS5Dongle)). The channel counts disagree, so **unverified**.
- Over Bluetooth on Windows the audio path is not available for haptics, per the reports above ([PC Gamer](https://www.pcgamer.com/hardware/controllers/dualsense-pc-gamers-have-been-vindicated-at-last-as-haptic-support-is-finally-here-though-no-thanks-to-sony/); [Notebookcheck](https://notebookcheck.net/dualsense-ps5-controller-gains-haptics-over-bluetooth-on-pc-closing-gap-with-xbox.1321356.0.html)).
- **What it would take:** an audio output to the pad's own USB audio device (the one Windows lists for the controller), at 48 kHz,
  with the rear channels carrying the haptic signal; a filter that takes the bass and the impacts out of the game's own sound
  effects (bevy_audio/cpal can open a named device); a mapping from game events to those samples; and a way to switch it off when
  the motors are in use (`0x02` above).
- **Status:** the mixer is built as pure functions in `crates/oc-dualsense/src/haptic.rs` (see "The mixer" below). The sound
  device is **not** built: nothing opens a 4-channel output yet, and the channel numbers for the coils are not verified. Until it is,
  the mixer runs as plain motors (the Bluetooth way), which is what `examples/feel` plays.

### HID crate and licences

- Chosen: **`hidapi` (the Rust crate by ruabmbua), version 2.6.x, MIT** ([docs.rs source](https://docs.rs/crate/hidapi/2.6.5/source/Cargo.toml.orig)).
  It works on Windows and Linux, and is optional in our crate (feature `hid`), which the root manifest adds for native targets
  only, so the web build never sees it.
- It wraps the C library HIDAPI. That library is offered under a choice of licences (BSD-3-Clause, GPL, or its original licence);
  choose the BSD option when the game is sold. **To be confirmed against the library's licence file before release.**

### Linux: the udev permission

The game opens `/dev/hidraw*`, which is root-only by default. Without a rule the open fails and the game simply runs without the
pad's extra effects (the thread reports "not connected" and keeps trying once a second). To let the logged-in user write, add a
udev rule:

```
KERNEL=="hidraw*", ATTRS{idVendor}=="054c", ATTRS{idProduct}=="0ce6", MODE="0660", TAG+="uaccess"
KERNEL=="hidraw*", ATTRS{idVendor}=="054c", ATTRS{idProduct}=="0df2", MODE="0660", TAG+="uaccess"
```

Put it in `/etc/udev/rules.d/70-dualsense.rules`, then `sudo udevadm control --reload-rules && sudo udevadm trigger`. The
`uaccess` tag gives the seat's user access. **Not tested on Linux here.** Gilrs and the rumble through evdev need nothing extra.

### Steam Input

- With Steam Input on, Steam reads the pad itself and writes its own output reports for lights and rumble. Our reports and Steam's
  would then fight: the last one written wins, so triggers or lights may flicker or fall back.
- On Windows, Steam may also hide the physical device; if it does, our search finds nothing and the game behaves as it did before.
- Advice for players: turn Steam Input off for the game if the pad's triggers or light bar should follow the game. The game does
  not change Steam's settings.

## 2. The crate and the game

- **`crates/oc-dualsense`**: `report` (the USB and Bluetooth reports and the CRC), `trigger` (the 11 bytes of an effect), `feel`
  (what the pad should do for a scene), and `device` (feature `hid`: finds the pad, writes from its own thread).
- The writer thread gets the next value through a channel that never waits. It writes a report only when the value differs from the
  last one written, and it looks for a pad once a second when none is there. Writing a pad that has been unplugged fails quietly, and
  the thread goes back to looking. Plugging a pad in during play gets the current state at once.
- Dropping the pad writes the rest state (motors off, triggers loose, lights released) and waits for the thread. The game drops it
  on exit (`AppExit`). Pause and a missing game also send the rest state.
- Nothing is written to any HID device except one whose vendor is Sony (`0x054c`) and whose product is `0x0ce6` (DualSense) or
  `0x0df2` (DualSense Edge), and which has the gamepad usage (`0x01`, `0x05`) or is on Bluetooth.
- In the game: `src/join/dualsense.rs`. Each frame it reads the game's state and the messages `Crash`, `Hurt` and `Fired`, and sends
  one output. When a DualSense is connected, `rumble.rs` stops using gilrs for the motors, so each hit shakes the pad once.
- Settings (`crates/oc-hud/src/settings.rs`, page "Hands"): **Adaptive triggers** `Off / Light / Full` (default Light) and
  **Controller light** on or off (default on), next to **Gamepad shakes**. Light keeps springs at strength 2 or less and clicks at 3 or less. Off gives the triggers nothing. Controller light off releases the light bar and the player lights.
  **Fine vibration** on or off (default **off**, until the owner has felt it): the voice coils play on the pad's own audio device, see "Voice coils" below.

### Button names

The pad's buttons already have their PlayStation names on screen: Cross, Circle, Square and Triangle, L1, R1, L2, R2, Options and
Share ([`crates/oc-hud/src/bindings.rs`, `BRANDS`](../crates/oc-hud/src/bindings.rs)). The brand is taken from the maker's number
`0x054c`, which the DualSense Edge also has. Checked; nothing changed.

## 3. What is felt, and why

Quiet on purpose: small resistance, short buzzes, and nothing when there is nothing to say. "Built" means the value is computed and
tested; "wired" means the game sends it now.

| Thing | What the pad does | Why | Status |
|---|---|---|---|
| Gun on foot, trigger | Click at zones 3 to 7; strength 4 pistol, 5 rifle, 7 shotgun (light: at most 3) | A gun has a point where it fires; the click marks it. | Built and wired |
| Gun, empty magazine | Trigger loose | Nothing pushes back on an empty gun. | Built and wired |
| Shot | Short motor kick at the moment of the shot: pistol 0.45 strong for 0.07 s; shotgun 0.9 for 0.16 s | The kick is the shot, heavier for heavier guns. | Built and wired |
| Automatic fire | A buzz (zone 3, amplitude 4, 20 hertz) instead of a click; a light kick each shot (0.3 strong, 0.05 s) | A machine gun does not click; it buzzes while the trigger is held. | Built and wired to the trigger (buzz); the rate of fire is fixed, not the gun's |
| Bare hands, smoke, flare | Nothing | They are not weapons. | Built and wired |
| Accelerator | Light spring from zone 6, strength 2, up to 3 at the top speed (40 metres a second) | A springy pedal says "this is the throttle", a little heavier when the engine is working. Speed stands in for the revs: the car has no revs on its pedals. | Built and wired |
| Brake | Zone 4, strength 4, up to 7 at the top speed | The brake is the harder pedal, firmer the faster the car goes. | Built and wired |
| Brake when the wheels lock | A light buzz in the weak motor, about ten times a second while it lasts | Hard braking at speed (brake 0.9 or more above 6 metres a second), or the handbrake at speed. The game has no wheel model, so this is an estimate of the lock, not the lock itself. | Built and wired; the owner must check it feels like a lock |
| Engine off (no fuel, or nobody has started it) | Both triggers loose | Nothing pushes back from a dead engine. | Built and wired |
| Car wrecked (shape 0.2 or less) | Both triggers loose | The same as dead. | Built and wired |
| Road under the wheels | Each kind its own rumble, with the speed: tarmac a faint hum; kerb and flags a knock at each joint (about every 1.5 metres); grass a soft sway; wood planks a harder knock (every 2.5 metres) | The ground is the game's footstep lookup (`oc_sound::steps::ground`): road, pavement, grass, wood. Water is a road for a car. The game knows no gravel, sand, rails or cobbles, so those are not felt. The rhythm is from the speed now, so it can jump when the speed changes fast. | Built and wired; the owner must check the rhythm |
| Crash | Motor, as before (same thresholds) | The existing hit feel, now through the pad's own motors. | Built and wired |
| Boat, plane, horse, bicycle | Something simple | Each has its own feel. | Not done |
| Engine, passing lorry or car, road, train, helicopter, thunder, blast, footsteps (fine haptics) | A low tone in the voice coils, levels from the game (see "The mixer") | Hands and ears agree: the engine uses the same revs and load as oc-sound. | Mixer built and wired to the motors; the voice coils play on the pad's audio device when "Fine vibration" is on (default off). Not yet felt on a real pad. |
| Controller feel (setting, 0 to 100 per cent) | Scales every motor, trigger and haptic level; never the light | Some pads are too much; the slider is the way to turn it down. | Built and wired |
| Heartbeat when badly hurt | Two thumps per beat, faster and stronger the lower the health; silent above 30 per cent | A pulse tells the player they are losing. | Built and wired |
| Police light | Red and blue, one flash each per second at most; normal when "Less flashing" is on | Wanted and seen by police. | Built and wired |
| Normal light | Blue (player 1), with the middle light | The colour a pad has by default. | Built and wired |

### The mixer (`haptic.rs`)

The fine haptics are a small mixer, written as pure functions so that each rule has a test:

- **Levels from the game, not from the finished mix.** A `World` holds plain numbers: the player's engine (revs 0 to 1, load,
  damage, low fuel, a gear change), the road speed, the nearest passing vehicle (distance, speed, heavy or not, sideways distance),
  a train, a helicopter, thunder, a blast (distance and size), the player's shot and crash, and a footstep.
- **Engine.** The tone runs from 24 Hz at idle to 64 Hz at the top, the same revs as oc-sound's engine (idle to top, load
  smoothed). The two sides are tuned 4 per cent apart. Damage adds a rough buzz at 2.3 times the tone; a low tank makes it
  stumble 2.5 times a second.
- **Passing vehicles.** A soft swell that moves to the side it passes on, by equal-power pan (sideways distance over 10 metres,
  clamped). Louder when near and fast; a lorry gives about twice a car.
- **Road.** Faint smoothed noise that grows with speed up to 20 metres a second, then stops.
- **Far things.** A train (60 metres scale), a helicopter (120 metres) and thunder: a low beat under everything.
- **Impacts.** Shots, crashes and blasts; a blast falls off with distance over 6 metres. Footsteps are capped at 0.08.
- **Limit.** Impacts are never ducked; they push the engine down by up to 40 per cent and the traffic and far things by 60.
  Ceilings: impact 1.0, engine 0.8, traffic 0.5, steps 0.08. So a shot is above the engine and the engine above the traffic.
- **Controller feel** (0 to 100 per cent) multiplies every gain after the limit, so the order is kept at every setting.
- **Bluetooth.** The same mix as two motors: the weak (light) motor takes the engine (0.6), the road, the traffic and the steps;
  the strong (heavy) motor takes the impacts, the far things and half the engine. That is the honest limit: over Bluetooth the
  voice coils are not reachable from Windows, so the feel is the plain rumble with the same levels.
- **Voice coils.** The mixer renders stereo samples at 48 kHz for the left and right coil. They go to the pad's own audio device
  (`crates/oc-dualsense/src/audio.rs`, feature `audio`, through cpal): the output whose name has "DualSense" and which has at least
  four channels. The samples go to **channels 3 and 4 only** (counted from 1); channels 1 and 2, the pad's speaker, are never written,
  and no other device is ever used. A device with fewer than four channels, or without 48 kHz float output, is not used, and nothing
  happens. The setting **Fine vibration** (default off) opens it; turning it off lets it go. The tests use a fake list of devices and
  a fake buffer; none opens a device. **Not verified on a real pad**: the assumption that the coils are channels 3 and 4, and the
  level, are not checked against hardware; the owner must feel them before the setting is turned on by default.

### What the game sends to the mixer

The game side is `src/join/feelmix.rs`. Each frame it turns what the game knows into the mixer's `World`; the pad (`dualsense`) and a
plain gamepad (`rumble`) both take the result as motors, scaled by "Controller feel". Nothing runs while the game stands still:
in a menu, a pause, a film, when the player is dead, when the window is not in focus, or when no pad of either kind is there.

| What happens in the game | What the mixer gets | Notes |
|---|---|---|
| The player sits in a car, bike, boat or aircraft | The engine: revs, load, damage (1 minus the car's shape), low tank (under 10 per cent), gear change | Revs and load come from oc-sound's engine (one per car; `drive::revs` is the shared scale). A bicycle's revs are its speed. Boats and aircraft use the car's gearbox here: oc-sound does not give them revs, so the ear and the hands agree for cars and bikes only. |
| The engine is stalled, unstarted, or on fire and wrecked | No engine | Same as the ear, which goes silent. |
| Another car or motorcycle passes within 40 m | The nearest one: distance, speed, heavy or not, sideways position | "Heavy" is oc-sound's diesel table (lorries, trucks, tractors). Side is by the player's facing: right is positive, pan goes to that side. |
| The player's own car moves | Road speed | Cars, motorcycles and bicycles only. |
| A rotor (helicopter, police or army) within 400 m | Its distance | Found by the `rotor` hum that oc-sound uses. |
| Thunder (a flash from the sky) | Strength, fading by distance (nothing past 3 km), 1.5 s fade | From the sound's lightning message. |
| An explosion (`Effect` of kind blast) | Size and distance, 0.6 s fade | Near is loud, far is a whisper. |
| The player fires | A shot, 0.12 s fade | Beside the trigger's click and the kick. |
| The player's car hits something hard | A crash, 0.35 s fade | Only the player's car (as the existing crash rumble). |
| The player walks | A footstep every half second, 0.1 s fade | Faint: capped at 0.08 in the mix. |
| Train | Not wired | The game has no trains. |

The light bar: blue at full health, sliding to dim red below half health; the police flashes stay as before.

The play log (`play.log` of a `--play` run) shows when the engine starts and stops, when a car passes (and on which side), and each
shot, crash, blast and thunder: `MIX engine on`, `MIX passing on the right at 3.0 m`, `MIX shot`, and so on. A play can show that
driving, a passing lorry and a shot reached the mixer by these lines.

### What is not done

- **Voice coils over the sound device:** not built. The mapping of the pad's audio channels to the two coils is not documented in a
  source that agrees with itself (the Wine developer's list and the DS5Dongle project give different channel counts), so it is left out
  rather than guessed. The motors carry the same mix, which is what a pad without the coils gets anyway.
- **Accelerator at the limiter and brake lock:** still not in the game's data.
- **Triggers on or off:** the setting "Adaptive triggers" has Off, Light and Full; Off is the switch.

## 4. Tests

- `cargo test -p oc-dualsense --features hid`: 31 tests. The mixer: silence with nothing going on, the engine following revs and load,
  the two sides differing, damage roughness, the low-tank stumble, lorry over car, nearer over farther, the swell on the right side
  for a pass on the right, blast near over far, the limit order, the feel slider scaling and zero, the Bluetooth motors. The CRC against its standard check value, the USB and Bluetooth reports byte by byte
  (including the sequence wrap and the CRC), each trigger effect byte by byte, the feel rules (gun, empty magazine, car states,
  Light, heartbeat rate, police flash limit, pulse timing), and the device filter.
- These prove the bytes match what we wrote down. They do not prove the pad reads them the same way. That needs a DualSense.

## 5. The test program

```
cargo run -p oc-dualsense --example feel --features hid
```

It finds a pad (or says there is none), then goes through the light bar, the triggers and the motors, two seconds each, with
each step's name in the console, and ends at rest. It runs for at most about forty seconds; the engine, a passing lorry or car, and the shotgun's shot go through the mixer as plain motors. It writes to nothing but a DualSense.

## Not felt yet

Nothing here has been felt on a real DualSense. The first run of `feel` should answer: do the motors buzz (rumble steps)? do the
triggers push (weapon, feedback, vibration)? does the light bar change colour? If the triggers do nothing, the valid-flag bits for
the triggers (`0x04`, `0x08`) are the first suspects. If the light does nothing, the flag `0x04` is.
