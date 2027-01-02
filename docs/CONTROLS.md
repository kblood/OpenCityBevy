# Controls

Everything the player can do, with its first key and its button on a gamepad. The table in the program is `DOINGS` in
[`crates/oc-hud/src/bindings.rs`](../crates/oc-hud/src/bindings.rs); a test (`the_list_of_controls_is_whole`) fails when a line here is
missing or has another key.

- All of it can be changed: pause menu, Settings, Mouse and gamepad, Controls. What is fixed is marked with \*.
- `X+Pad left` means: hold X and press the other one. X alone does its own thing when it is let go.
- **Pad before** says whether a gamepad could do it before version 0.9.
- The buttons are called by their places: A below, B right, X left, Y above. On a pad whose buttons have other names the game shows
  those, as plain words.

## The rules

1. Every other system reads only `Pressed` (the contract), never a key or a button. So whatever is new has to be put into the table,
   and then it has a key, a button, a line on the Controls page and its name in every hint.
2. The table knows six places: on foot, in the water, on a bicycle or horse, in a car or boat, in the air, and the menus. Exactly one of
   them holds at a time (`Ways::place`). Two things may share a button only if no place has both; a test looks after it.
3. Texts name an action, not a key: `{interact}`, `{enter}`, `{crouch}`. The hint shows the key or button of the device that was
   used last, for the place the player is in: `{crouch}` is C on the keys, and in the water RB on a pad.
4. The sticks rest in a dead zone (a setting) and count from nothing at its edge. The triggers give gas and brake as far as they are
   pulled.
5. A button that is held while the player gets in or out never aims or fires by that: it must be let go first.

## Moving

| What | Key | Gamepad | Pad before | |
| --- | --- | --- | --- | --- |
| Forward | W, Up | left stick \* | yes | on foot, a bicycle, a horse; a plane's nose down |
| Backward | S, Down | left stick \* | yes | brakes a bicycle and a horse |
| Left | A, Left | left stick \* | yes | steers whatever one sits in |
| Right | D, Right | left stick \* | yes | |
| Look | mouse \* | right stick \* | yes | speeds and dead zone are settings |

## On foot

| What | Key | Gamepad | Pad before | |
| --- | --- | --- | --- | --- |
| Run | Shift | LB | yes | aiming through a glass: holds the breath |
| Jump, climb, rise | Space | A | yes | also opens the parachute, and swims up |
| Crouch | C | L3 | yes | |
| Take cover | Q | Pad down | yes | |
| Get in or out | F | Y | yes | cars, boats, aircraft, bicycles, horses; held at a driven car it pulls the driver out |
| Use, talk | E | B | yes | shops, people, doors, dogs, jobs, boards, giving up; fast to break free |
| Eat, use from the pocket | G | X+L3 | yes | what was taken from a shelf or bought at a counter |
| Look behind | X | X+Pad down | yes | |
| Camera, shoulder | Z | X+Pad up | yes | |
| Phone | T | Pad up | yes | |

## Weapons, on foot, in the water and on a bicycle or horse

| What | Key | Gamepad | Pad before | |
| --- | --- | --- | --- | --- |
| Aim | Right mouse | LT | yes | on a bicycle or horse it was LB |
| Fire, hit | Left mouse | RT | yes | on a bicycle or horse it was RB |
| Reload | R | X | yes | |
| Punch, swing | V | R3 | yes | on foot and in the water |
| Block | B | RB | yes | on foot; calls game with a hunting weapon in hand |
| Next weapon | Wheel down | Pad right | yes | |
| Last weapon | Wheel up | Pad left | yes | |
| The ring: what you can do now | Tab | hold the button for the next weapon; a short press is the next weapon | yes | point with the mouse or the right stick, click to take; Back: right mouse, Esc or middle; arrows, WASD and the pad stick work too |
| Lamp on the gun | L | X+Pad left | yes | |
| Bare hands | 1 | in the ring | yes | |
| Melee weapon | 2 | in the ring | yes | |
| Handgun | 3 | in the ring | yes | |
| Automatic | 4 | in the ring | yes | |
| Shotgun | 5 | in the ring | yes | |
| Rifle | 6 | in the ring | yes | |
| Heavy weapon | 7 | in the ring | yes | |
| Thrown weapon | 8 | in the ring | yes | |
| The weapon before | 9 | in the ring | yes | |

## In the water

| What | Key | Gamepad | Pad before | |
| --- | --- | --- | --- | --- |
| Dive | C | RB | no | it was L3, which the thumb that swims cannot hold down |
| Run | Shift | LB | yes | swims faster |
| Jump, climb, rise | Space | A | yes | up, and out at ladders and jetties |

## On a bicycle or horse

| What | Key | Gamepad | Pad before | |
| --- | --- | --- | --- | --- |
| Bicycle: sprint | Shift | LB | hardly | it was X and A together. The pace was under the triggers and is now on the stick, as on foot |
| Handbrake, hop | Space | A | yes | a horse jumps |
| Horn | H | L3 | yes | the bell; a horse rears |
| Headlights | L | Pad down | yes | |

## In a car or boat

| What | Key | Gamepad | Pad before | |
| --- | --- | --- | --- | --- |
| The ring: what you can do in this vehicle | Tab | hold the button for the next weapon in a vehicle | yes | point with the mouse or the right stick; click or press the pad button to act |
| Throttle | the key for Forward | RT | yes | a boat's too; under sail Forward raises the sail and hauls it in, Back lets it out and takes it down |
| Brake, reverse | the key for Backward | LT | yes | |
| Handbrake, hop | Space | A | yes | |
| Boost, once fitted | Shift | X+A | no | from the workshop; it burns while Forward is held and fills itself again |
| Horn | H | L3 | yes | |
| Headlights | L | Pad down | yes | |
| Indicate left | Q | X+Pad left | yes | |
| Indicate right | C | X+Pad right | yes | |
| Hazard lights | V | X+Pad down | yes | |
| Next station | Period | Pad right | yes | |
| Last station | Comma | X+L3 | yes | |
| Aim from car | Right mouse | LB | yes | |
| Fire from car | Left mouse | RB | yes | |
| Next weapon in car | Wheel down | Pad left | yes | held, it opens the ring |
| Last weapon in car | Wheel up | in the ring | yes | |
| Look behind in car | X | R3 | yes | |
| See it again | J | X+Back | yes | after a hard crash |

## At a car on foot

| What | Key | Gamepad | |
| --- | --- | --- | --- |
| Open the boot, the bonnet | E | B | behind the car, or in front of it |
| Clothes and weapons | R | X | behind a car of your own: one box, the same in all your cars. What lies there is kept when you are arrested |

At Slant Motor Works "Register the car" makes a stolen car your own. In a weapon shop the first row says whether what you buy goes to
you or into the boot of your car, when that stands near.

## In the air

| What | Key | Gamepad | Pad before | |
| --- | --- | --- | --- | --- |
| Fly: up, throttle | Space | RT | yes | |
| Fly: down, brake | Shift | LT | yes | |
| Fly: turn left | Q | LB | yes | |
| Fly: turn right | E | RB | yes | |
| Aim in the air | Right mouse | X | yes | |
| Fire in the air | Left mouse | A | yes | |
| Use in the air | R | B | yes | |
| Down to the street | U | Pad down | no | held for half a second, the key only pressed; not X+Start, for X aims there and Start must pause |

Under a parachute the left stick or W, A, S and D steer.

## Everywhere

| What | Key | Gamepad | Pad before | |
| --- | --- | --- | --- | --- |
| Map | M | Back | yes | |
| Pause | P, Esc | Start \* | yes | |
| Noon, dusk, night | N | X+R3 | no | was a fixed key outside the table |
| Back to the street | U | X+Start | no | was a fixed key outside the table |
| Quick save | F5 | by the pause menu | yes | |
| Quick load | F9 | by the pause menu | yes | |
| Full screen | F11 | by the settings | yes | |
| Hide a tip | Bksp | X+B | no | it goes by itself |
| Show the car's keys | K | X+Y | no | they come by themselves the first three times; at the wheel of a boat those of the boat |

## Menus, the phone and the map

These are the same for everybody and cannot be changed. The left stick does what the four buttons of the cross do.

| What | Key | Gamepad | Pad before | |
| --- | --- | --- | --- | --- |
| Up | Up, W | Pad up | yes | |
| Down | Down, S | Pad down | yes | |
| Left | Left, A | Pad left | yes | less, or moves the map |
| Right | Right, D | Pad right | yes | more, or moves the map |
| Choose | Enter, Space | A | yes | on the map: a mark of your own |
| Back | Esc, Bksp | B | yes | |
| A page up | PgUp | LB | yes | long lists |
| A page down | PgDn | RB | yes | |
| Zoom in | E, PgUp, Wheel up | RT | yes | |
| Zoom out | Q, PgDn, Wheel down | LT | yes | |
| Nearer mark | Comma | LB | yes | |
| Further mark | Period | RB | yes | |
| Clear | Del | X | yes | takes the mark or the key away |
| List of marks | Tab | Y | yes | |
| Click | Left mouse | A | yes | |

## The same buttons elsewhere

| Where | Keys | Gamepad | Pad before |
| --- | --- | --- | --- |
| Sequences: skip | hold Space, Enter or E | hold A | yes |
| A talk or a ride: skip | E | B | yes |
| Phone camera: picture, zoom, turn round, away | Left mouse, wheel, R, T | RT, Pad left and right, X, Pad up | yes |
| Photo mode \* | W, A, S, D, Q, E, mouse, arrows, Space, H, R, Esc | sticks, LT, RT, cross, A, X, Y, B | yes |
| Whistle: a dog, a horse, a guard | hold C, tap R, with bare hands | hold L3, tap X | yes |
| Throw a stone | hold C, tap B | hold L3, tap RB | yes |
| Shake a police dog off, or give up | E fast, or R | B fast, or X | yes |
| Stroke a dog or a cat | E | B | yes |
| Golf, basketball, arcade, air guns, fishing | Left mouse or Space, Right mouse, R, E to leave | RT or A, LT, X, B to leave | yes |
| Weapons to throw: aim, throw | Right mouse, Left mouse | LT, RT | yes |

## To test it without a gamepad

A play script can hold one: after `pad on` every step (`walk`, `steal`, `drive`, `tap`) goes through the messages of a made-up gamepad,
by the buttons the player's settings have. `button`, `stick` and `bound` are for the pad alone. See
[`scripts/play/gamepad.txt`](../scripts/play/gamepad.txt) and the list at the top of [`src/play.rs`](../src/play.rs).
