//! `--play <script>`: plays a written script through real key and mouse messages, as a person would, and tells what happens on the
//! way: every notice, line, crime, wound, star and payment with its time. Without `--draw` there is no picture and no graphics
//! card; with it, `shot` writes pictures. At most 30 frames a second, or with `--hurry` as many as the processor makes: the game's clock
//! goes by frames, so that the same happens in it. One command a line; `#` starts a remark.
//!
//! - `wait s`, `tap key [n]`, `hold key[+key] s`, `turn degrees [pitch]`, `shot name [key+key]` (keys still held), `state`, `log text`
//! - `solve`: plays the puzzle of a connection of the Hacking app, pressing the arrow that is up, until the connection is over

//! - `fast s [key+key]`: runs without the frame limit for so long, keys held, and tells the frame times, and of slow ones
//!   where the time went, in ms
//! - `grip key|aim|fire[+..]`: keeps these down through the steps that follow, until `grip off`; `swing right up`: one move of the
//!   mouse, in radians, as for the weapon wheel; `mouse right up [s]`: the same move spread evenly over so many seconds, a small
//!   motion in every frame, as a hand makes it; `wheel n`: so many notches of the mouse wheel, up or (`-n`) down
//! - `pad on|off`: from here on the steps' keys, clicks and turns come from a gamepad, by the buttons that the player's settings have
//!   for them; keys without a button do nothing then. `button south|lb|..[+..] [n]`: these buttons of the pad, together; `stick x y
//!   [s]`: its left stick; `bound id X+A`: fails unless this action is on this button, by the names in the game's texts
//! - `police s`: tells where the patrol cars and the nearest officers on foot are; `hound s metres`: waits until a police dog is this near
//! - `walk x z [seconds]` (240 at most, or so many), `run x z [seconds]`, `sneak x z [seconds]` (crouching)
//! - `chased s x z speed metres [text]`: drives there until a patrol car has stayed this near for three seconds and, with a text,
//!   somebody has said it; tells where the patrol cars are, and fails when none stays near
//! - `hit x z [km/h] [s]`: the car drives straight at a point (a trunk) at that speed; fails if its middle passes the point or it never
//!   gets within 6 m, passes when it has stopped there; tells where it is every second. `bump x z [metres] [s]`: on foot, the same at a
//!   point: passes when the walker has stopped within `metres` of it (2.5 by default) and never came within half a metre, else fails
//! - `steer x z [speed]`: straight at a point over open ground, `drive x z [speed] [through] [s at most]`, `steal parked|driven|model [n]`, `out`, `dive`
//! - `meet [s]`: up to the nearest person in the street, until E would speak to them; `hitch [s]`: asks drivers who stand for a
//!   ride until one takes the player along
//! - `fight role n seconds [marked|kneeling|seated] [here]` (`here`: without a step; only those whom the map marks as enemies, or medics at a patient, or people in
//!   cars; else those on foot), `fire seconds [left|right|ahead]`
//! - `near model metres [parked|driven]`: sets the player down with a look at the nearest of these vehicles (`army_heli`, `roadblock` and `soldier` too,
//!   `police:model` only if it is theirs, and `rescue:model` only if it was sent to help), `gaze model
//!   seconds`: keeps looking at it, `flee metres`: sets the player down that far off or further, under a roof
//! - `boot`: sets the player down behind their nearest car
//! - `door degrees metres|off`: the picture shows the nearest officer behind the open door of their car, from outside it
//! - `animal kind [metres]`: looks at the nearest animal of a kind within 300 m (`own`: the player's dog) for a second, out of a boat from higher
//!   up, and tells where in the picture it is; with metres it sets the player down so far from it, in the water beside it and as
//!   deep as it is, or with `top` as a third word at the surface; `swim kind [near]`: to the nearest of a kind in the water
//! - `bird kind [metres]`: the same with a bird, past the crowns of trees and no steeper up than one can look; where none is near,
//!   with metres, it goes to a place where that kind lives at this hour first; `bird kind sits [metres]`: looks at one that sits in
//!   sight, waits for it for 45 seconds (cars and people scare them up again and again), and with metres goes to another place
//!   every six
//! - `wildlife kind [metres]`: the same with a wild animal; `wildlife put kind [metres]`: one or a group of them so far ahead;
//!   `wildlife soon [s]`: the next errand with an animal, once there is a place for it; `wildlife mark [metres]`: to where it goes on;
//!   `wildlife lies [metres]`: to dead game that nobody has taken along
//! - `blip key [metres]`: sets the player down so far from a mark on the map whose key has these letters, such as `hunting/job`;
//!   `catch s text`: runs after the nearest person until the hint line has this text
//! - `zoo kind [metres]`: looks at the nearest animal of the zoo of that kind for a second; with metres it sets the player down so
//!   far from it, in its pen too, but not from a big one, which is solid and hides its own feet;
//!   `zoo loose`: its gates were left open; `zoo goal`: to the pen where the feeding round goes on
//! - `roam seconds [model|says text]`: runs to and fro about the place, until the model is near or somebody says it, as somebody does who is hunted; with `guard` handcuffs are always shaken off
//! - `scoop seconds`: steps up to the grenade in the red ring until it can be thrown back; `scoop throw`: does so, at the nearest
//!   soldier, and never gives up instead
//! - `outrun seconds words`: waits for the police and runs from whoever comes within seven metres, never far from the place, until
//!   somebody says these words
//! - `frames seconds name`: lets the frames run free and measures them, and tells where the processor's time went, on average and of
//!   slow ones; looks once all round. With `still` behind the name not at all, and with a number behind that they do not run free but
//!   come so many times a second, as on a screen
//! - `card`: from here on `frames` also tells what the graphics card takes for a picture, by its own clock, pass by pass
//! - `ahead [off]`: from here on a frame waits for the picture before it only, as in a window; else it waits for its own, and the card's
//!   time is added to the processor's
//! - `blocks begin` and `blocks end name`: in how many pictures in between the graphics driver gave or took back memory, and how long
//!   those were beside the others; `blocks try`: how long it takes for that (`play/blocks.rs`)
//! - `memory [name]`: tells how much of it the game has, where the system says so, how many entities, meshes and the like there
//!   are, and what of it is held and by whom, as far as that is known (`play/stock.rs`); `memory every s`: tells it by itself from
//!   here on, by the game's clock
//! - `hurry [off]`: the frames follow each other as fast as they come, each still one thirtieth of a second of the game: twenty
//!   minutes are over in two
//! - `costs seconds [crate] [most]`: tells what this crate's systems, or those of the eight dearest, use of a frame, in ms, and is
//!   wrong when that is more than `most` on average; `costs begin` and `costs end name`: what all of them use during the steps in
//!   between, every system of every crate, into `name.json` beside the pictures
//! - `choose text`: moves to that row of the open menu and takes it; also on the HUD's own pages (pause, settings, the map's list)
//! - `click text`: the same with the mouse: puts it on that row, or on the one with just these words, and presses its left button
//! - `page seconds title`: waits until this page of the HUD's own is open, such as `Paused`, `Settings` or `Map`; `none`: no such page
//! - `advice seconds title`: waits until the HUD's tip with this title is shown, such as `Swimming`; `none`: no tip is
//! - `gate open|shut [seconds]`: waits until the front door nearest to the player is wide open or shut
//! - `sits yes|no [seconds]`: waits until the player sits on a seat, or no more
//! - `partner meet`: puts the player before the friend, turned towards them.
//! - `partner near|rides|walks|down|gone [seconds]`: waits until the friend who comes along is beside the player, in the same vehicle, on
//!   foot, on the ground or away; `partner hurt` leaves them hardly any health
//! - `partner drives|after|wheel|fights|ducks [seconds]`: waits until they drive the player, sit at the wheel of another car near the
//!   player, sit at the wheel of a car that stands, have a foe, or are down behind cover; `partner to x z`: the player's mark on the
//!   map; `partner guilty`: whoever stands nearest to the player becomes a criminal,
//!   `partner aims s`: looks at them; `partner covers|lures|sits [seconds]`: waits until they hold a keeper at gunpoint, have their hands at a lock (`picks`), lead the
//!   police away, or sit beside the player; `partner aboard|eats [seconds]`: in the big wheel, or at a plate; `partner cab`: puts the player beside the cab they rang for; `partner watch s`: looks at the friend
//! - `reads seconds text`: waits for these words in the open menu or page (a row as `Text size Large`), the hint line, or a message
//!   or spoken line of the last eight seconds
//! - `angle seconds [fish]`: with the rod in the hands: throws, strikes and reels until a fish hangs on the hook, or this one
//! - `creep x z`: rolls straight to a place as into a garage, and stops there
//! - `theft bar|pick|reader|blow` (that tool is there and opens locks by itself; `theft` anywhere in a script guards every parked car),
//!   `theft lock model [seed] [alarm]`: the nearest car of that model is guarded, wherever it came from, `theft bolt`: everybody at a
//!   wheel has locked themselves in
//! - `rob gear`: the drill and a charge are in the pocket
//! - `follow seconds [skip]`: does what the map asks until the mission or the job is over; with `skip` the car is set down
//!   shortly before each goal
//! - `until what seconds`: `dead alive stars:N nostars menu nomenu goal nogoal setback foot car` ends the run's step early;
//!   `until aboard s`: somebody of the mission sits in the player's car or boat, not at its wheel;
//!   `until rescue s`: stands there until an ambulance, a fire engine or a tow truck is within 80 m, or stands
//!   within 125 m, from where a crew walks
//! - `prowl hideout/mark|x y z [run|hush|loud|armed]`: through a hideout past the eyes of its guards, or running, or past the eyes
//!   and putting those to sleep who stand with their back to it; `loud` runs and `armed` is like `hush`, but once the alarm is on both
//!   shoot at whichever guard comes into sight before they go on; `defend s`: shoots like that until nobody has come for 3 s;
//!   `face x y z s`: looks at a place; `captive s`: at the nearest who has given up, no keeper
//! - `expect alarmed|calm|lift|ride|riders s`: waits for the people of the hideout; `put x y z [degrees]`
//! - `expect passed x z [s]`: waits until one of them has stood there and gone on
//! - `mission id [tag ..]`: straight to the start of a mission, with these choices made before, and starts it with E; `again`: the second
//!   try; `chain name`: the script of that name, from the folder of this one, but from where the last one left the player: without its own start,
//!   and with `next id` for `mission id`: set down in the ring of that mission, which the city has to offer by now, and started
//!   there; one that is not offered within 90 s is a step that failed, and is started like any other; a lost mission is played again, up to three
//!   times in all, the last with `guard`, and what went wrong on the way to one that was won does not count;
//!   `won s`, `lost s`: waits for its end; a lost mission ends every `drive` that comes before `lost`
//! - `encounter id [s]`: one of the small events of the street, such as `purse`, as soon as there is a place for it nearby;
//!   `meet-event s [near] [run]`: up to what it has marked on the map, by foot or by car, with `hop` set down shortly before it in the
//!   car; `over s`: waits for its end; `see-out s WORDS|WORDS`: runs after its mark until then, with E at each hint with such words;
//!   `push s`: pushes the car of `stranded` from behind until it lives
//! - `thief soon [s]`: somebody steals a car, as soon as there is one for it; `thief upto [s]`: runs up to them, from near by, until the
//!   hint line offers to step in; `thief look [s]`: looks at them or their car; `thief drives [s]`, `thief over [s]`: until they are on
//!   the run, and until that is over
//! - `case put small|driving|theft|robbery warning|fine|let-go|arrest [argues|runs|fights] [s]`: a patrol near by, where the player has
//!   to be on foot, stops somebody for that, with this outcome, until its officers speak to them; `case upto [metres]`: set down near
//!   them; `case until stage [s]`: looks at them until it has come so far (`order argue flight fight yield talk write cuffs medics
//!   treated aid led loads waits rides`), or `door`: at the door of the station; `case nocars`: takes every police car away, during the
//!   `case` steps from there on; `case hurt [share]`: leaves them so much of their health; `case look [s]`; `case over [s]`:
//!   until the police are done with them; `case stretcher [metres] [s]`: set down at the side of a stretcher with somebody on it, and
//!   looks at it. With metres after its seconds, `until` and `look` follow them: set down so near again whenever they are twice as far
//! - `patrol [s]`: drives along the pavement before the eyes of a patrol car near by, until it says that one should pull over;
//!   `drive-on [s] [on]`: drives on in spite of it until there is a star, set down on a free piece of lane near by whenever something is in
//!   front; with `on` it is also well when the time is over
//! - `reach s text`: waits until the goal line has this text; `onto s text` does meanwhile what the map asks, and `hop s text` sets the
//!   car down shortly before each goal; `alongside s text` is `onto` in a boat that comes to rest 15 m off
//! - `board model [s]`: up to that car, boat or aircraft and in; `sail x z [near] [stop|speed]`, with a speed for the airboat, which
//!   slides; `air-unit x z [s]`: sails on towards there and looks round at the police's helicopter until it is in the picture;
//!   `copter [s]`: keeps the mouse on the nearest police helicopter for that many seconds, and with `grip aim+fire` fires whenever the
//!   crosshair is on it; `downed [s]`: waits until that helicopter lies shot down, and fails when the seconds are over first;
//!   `swim x y z [near]`, `y` under -4 dives
//! - `taxi x z [near] [speed]` (cars too, where no road goes), `fly x y z [near]` (takes off by itself), `land x z degrees`: a plane or a helicopter with the keys
//! - `tail metres text`: that far behind the one of the present goal, until the goal says the text, on foot in their steps; in a car it
//!   is set down behind theirs when it falls back
//! - `trail s metres text`: the same in a car with nothing but its keys, never set down, however far it falls back
//! - `behind x z [s]`: waits until no one of the mission looks that way, and runs there
//! - `hush x z [s]`: waits low until a guard of a hideout stands there with their back to the player, and puts them to sleep
//! - `laps s speed x z x z ... | text`: by car round and round through these places until the goal says the text
//! - `set person x z degrees [weapon]`, `set car|driver x z degrees model [colour]`: somebody who stands there, a car, or a car with somebody at the
//!   wheel, to be shot at; `sweep` takes them away again, `how` tells how they are; `fell`: the last of them dies, by nobody's hand, and is the city's;
//!   `helped up|out s`: waits until medics have them on their feet or away, or out of the car, and fails if they vanish with nobody at work; `lay thing x y z [fuse]`: a grenade, a smoke can
//!   or another thrown thing lies there lit; `arm weapon`: through the weapons with the mouse until it is in the hand; `stun set|driver s`:
//!   aims at the nearest of them, or of the drivers whose car stands, until one is down; `upto [metres]`, `regard s`: to them, looks at them
//! - `bring x z [degrees]`: sets down what the player drives; `die`: the player dies
//! - in a script that is one of two playing together: `say words`, `told word [s]` (waits until the other has said it) and `friend ..` (`play/coop.rs`)
//! - helps that a player does not have: `place x z [degrees]`, `hour h`, `weather w [s]` (at once, or within so long), `give weapon n`,
//!   `cash n` (so much more), `dirty n` (so much dirty money, as a crime pays it), `heat n` (so much heat on the hottest criminal place; the rules bring the rest), `hideout clear <id>` (its group is taken out of sight, so the hideout is cleared; its place can be taken over), `purse n [s]` (fails when the player does not have exactly so much within s seconds), `heal`, `stars n`
//!   (at least so many; 0 ends the hunt),
//!   `air-visitor model air|ground|parked` (sets up an aircraft for a side picture), `air-visitor off` (clears it),
//!   `air model x y z degrees speed` (flying one), `air off` (back on foot, then `place`), `boat model x z [degrees]` (with
//!   somebody in every seat; the one before is gone), `side degrees [metres]` (looks at its people from so far round from the bow
//!   to the left; `side off`), `blast [n]` (against what the player sits in), `guard [off]` (wounds close at once),
//!   `nocuffs [off]` (officers do all they always do, but nobody puts handcuffs on the player or pulls them out of a car; `guard`
//!   only breaks free of them, and each time is one more star), `unseen [off]` (no officer sees the player, whoever comes past; a
//!   police dog finds them all the same),
//!   `strike role n [metres]` (the nearest die), `tip [m/s] [model]` (hits the nearest car so hard in the side, away from a car
//!   beside it), `beside back|front|left|right [model]` (sets the player down at that side of the nearest car; for a model, there
//!   and in `near` and `gaze`, also `driven`, one of
//!   the traffic, and `tipped`, the one that `tip` hit last; `until lies s` and `until stands s` wait for that one),
//!   `park x z [degrees]` (sets down the car he sits in), `fuel share` (so much is in its tank, 0 to 1),
//!   `speaks seconds text` (a spoken line for the HUD, nobody says it aloud),
//!   `alight` (it burns from now on, as after a hard crash; one that burns already goes on as it was), `alight near` (the nearest
//!   car within 30 m), `alight look` (turns to that car), `census label` (a line in the log: how many people live and how many cars there are), `strings near [lit]` (fails unless the Christmas string nearest the eye is hung, and lit too with `lit`),
//!   `films on|off` (sequences, off until then), `film id` (plays one), `new-game` (as from the title page), `until film s` and
//!   `until nofilm s` (one has begun, or is over),
//!   `until replay s` and `until noreplay s` (the same for a crash replay),
//!   `until seen:n s` (the police have had the player in sight for `n` seconds on end; two are enough to know them),
//!   `ending signed|burnt` (the story is over, as after loading such a save), `size 0|1|2` (the picture's, 0 the smallest),
//!   `quality 0|1|2` (the light's, the weather's and how full the city is, 0 the cheapest; with `auto` behind it
//!   the game finds it from there, in a run with `--auto-quality on`), `lines on|off` (outlines),
//!   `offers on` (in a run with `--auto-quality on` the game may offer a steady 30 pictures a second, as it does to a player),
//!   `streets automatic|full|fewer` (people and cars as the quality has them, as at High or as at Low),
//!   `small-map seldom|always` (as on a slow processor, 20 times a second at most, or in every frame),
//!   `busy ms` (so much more work for the processor in every frame, as on a slow one; `busy x3`: three times what the game's side
//!   has done in that frame, so that it shrinks with it; `busy off`),
//!   `shaders` (fails if one of the game's own was built only after the first picture)

/// Here and in the files below it every line is counted, for a frame may have to wait for one ([`crate::long`]).
#[cfg(not(target_arch = "wasm32"))]
macro_rules! println {
    ($($all:tt)*) => {{
        crate::long::told();
        std::println!($($all)*)
    }};
}
/// A browser throws away what a program prints, but shows what it logs.
#[cfg(target_arch = "wasm32")]
macro_rules! println {
    ($($all:tt)*) => {{
        crate::long::told();
        bevy::log::info!($($all)*)
    }};
}

mod blocks;
mod card;
mod clock;
mod coop;
mod custody;
mod hops;
mod keys;
mod lean;
mod pad;
mod pilot;
mod prowl;
mod range;
mod stock;
mod story;
mod wheel;
mod wire;

use crate::{
    core::Between,
    faults,
    game::{Game, Loader},
    join::scenes::FilmsOff,
    smoke::{self, FRAME, Pace, PacePlugin},
    stage::Output,
    timetable::{self, Timetable},
    watch::{self, Meter, WatchPlugin},
};
use bevy::{
    ecs::system::SystemParam,
    input::{
        ButtonState,
        keyboard::KeyboardInput,
        mouse::{MouseButtonInput, MouseMotion, MouseScrollUnit, MouseWheel},
        touch::TouchPhase,
    },
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        renderer::RenderDevice,
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
    time::TimeUpdateStrategy,
};
use oc_air::{
    flight::Craft as AirCraft,
    places::RUNWAY_X,
    plugin::{Aircraft, Hangar, Visitor},
    spec::IDS as AIRCRAFT,
    traffic::{Flight as Visit, Point},
};
use oc_contract::*;
use oc_hud::wants::{AtTitle, NewGame, PointAt};
use oc_lives::{Lives, Residents, Where, visit, where_is};
use oc_missions::{
    drive::{Driver, Feet as Pedals, Held as HeldBy, Pose},
    map::Map,
};
use oc_platform::{fs, time::Instant};
use oc_police::{Plan, nav::Walker as Feet};
use oc_scenes::wants::{LiveFilmOrder, Roll, Seek, Showing, Stills};
use oc_sky::wants::SkyOrder;
use oc_traffic::wants::{Approach, Junction, Lamp, Signals};
use oc_vehicles::bike::Bike;
use oc_water::{wants::Rider, water::SEA};
use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, AtomicUsize, Ordering},
    },
    time::Duration,
};

/// Somebody or a car, as this frame has them.
#[derive(Clone)]
struct Man {
    id: Entity,
    at: Vec3,
    role: Role,
    yaw: f32,
    act: Act,
    seated: Option<Seated>,
    dead: bool,
    health: f32,
    /// The seed the figure is drawn with: a resident in the street has their own look seed.
    seed: u32,
}
#[derive(Clone)]
struct Wagon {
    id: Entity,
    at: Vec3,
    yaw: f32,
    half: Vec3,
    velocity: Vec3,
    vehicle: Vehicle,
    motion: Motion,
    /// Nobody minds when the player takes it.
    ours: bool,
    /// One that a mission put there.
    told: bool,
    /// One of the medics', the fire crews' or the tow drivers'.
    sent: bool,
    /// Another player's machine keeps it.
    afar: bool,
    /// On its side or roof.
    lies: bool,
    /// Of a two-wheeler.
    leans: Option<lean::Leans>,
}
impl Wagon {
    /// `police:linden_saloon` is one of the police, and not anybody's of that model; `rescue:fire_engine` one that was sent.
    fn is(&self, name: &str) -> bool {
        match name.split_once(':') {
            Some(("police", model)) => self.vehicle.keeper == Keeper::Police && self.vehicle.model == model,
            Some(("rescue", model)) => self.sent && self.vehicle.model == model,
            // One of the traffic, whatever it is.
            _ if name == "driven" => {
                let someone = self.vehicle.seats[0].is_some() || self.motion == Motion::Guided;
                someone && self.vehicle.keeper == Keeper::Civilian && self.half.x > 0.6 && !self.lies
            }
            _ => self.vehicle.model == name,
        }
    }
    /// Whether a place on the ground is in it, or closer to it than `more`.
    fn covers(&self, p: Vec2, more: f32) -> bool {
        let d = Quat::from_rotation_y(-self.yaw) * (Vec3::new(p.x, self.at.y, p.y) - self.at);
        d.x.abs() < self.half.x + more && d.z.abs() < self.half.z + more
    }
}

/// What the player at the keys can see and know.
/// Metres between two cars when one goes round the other.
const ROOM: f32 = 0.9;
/// Seconds within the same six metres before a driver who wants to get on puts themselves back on the street.
const HELD_UP: f32 = 30.0;

/// On which side a car gets round one that stands before it: 1 left, -1 right, the left first; none when both are taken. `others` are
/// the cars and people near, with half their width; `open` tells whether no wall or tree is on the way to a place.
fn free_side(at: Vec2, ahead: Vec2, half: f32, block: (Vec2, f32), others: &[(Vec2, f32)], open: impl Fn(Vec2) -> bool) -> Option<f32> {
    let left = Vec2::new(ahead.y, -ahead.x);
    let far = (block.0 - at).dot(ahead);
    [1.0, -1.0].into_iter().find(|side| {
        let aim = block.0 + left * *side * (block.1 + half + ROOM);
        let taken = others.iter().any(|(p, wide)| {
            let along = (*p - at).dot(ahead);
            along > -3.0 && along < far + 6.0 && (*p - aim).dot(left).abs() < half + wide + 0.2
        });
        !taken && open(aim)
    })
}

/// How far a car reaches to the side and along the way of whoever drives `ahead`. For anything as long as a car its half width does
/// for both, and the distances the driver keeps go by that; a bus or a truck is as long as it is, and it may stand across the road.
fn reach(half: Vec3, yaw: f32, ahead: Vec2) -> (f32, f32) {
    /// By so much the back of an ordinary car is nearer than the driver takes it to be.
    const NEARER: f32 = 1.4;
    let wide = half.x.max(0.9);
    if half.z < 3.0 {
        return (wide, wide);
    }
    let nose = Vec2::new(yaw.sin(), yaw.cos());
    let (along, across) = (nose.dot(ahead).abs(), nose.perp_dot(ahead).abs());
    // On a bend its corners stand out a little; that is no reason to stop for one that comes the other way.
    let side = if across > 0.5 { half.z * across + wide * along } else { wide };
    (side, (half.z * along + wide * across - NEARER).max(wide))
}

/// What a driver makes of a parked car they would only just touch: nothing to wait for, but this much to keep to the other side, + is to
/// the right. `None` when it is well clear, or so much in the way that one has to go round it. `aside` is how far to the right it stands,
/// `sum` half of both cars' widths.
fn squeeze(aside: f32, sum: f32) -> Option<f32> {
    let over = sum + 0.35 - aside.abs();
    (over > 0.0 && over < 0.7).then_some(-over * aside.signum())
}

/// Whether the way goes straight on for so many metres.
fn straight(line: &[Vec2], at: Vec2, ahead: Vec2, metres: f32) -> bool {
    line.windows(2).all(|p| {
        let steps = (p[0].distance(p[1]) / 4.0).ceil().clamp(1.0, 200.0) as usize;
        (0..=steps).all(|i| {
            let d = p[0].lerp(p[1], i as f32 / steps as f32) - at;
            !(0.0..metres).contains(&d.dot(ahead)) || d.length() > metres || d.perp_dot(ahead).abs() < 2.5
        })
    })
}
/// Whether there is an end to going round a car: it drives on by itself, or one has come far off the way behind it. Who still aims
/// beside a car that leaves follows it over kerbs and into lamps. In a car park both are off the way, and there one does go round it.
fn leaves_it(speed: f32, line: &[Vec2], at: Vec2, car: Vec2) -> bool {
    let off = |at: Vec2| wheel::to_way(line, at).length();
    speed > 2.0 || off(at) > off(car) + 7.0
}
/// Seconds after which it gives up to go back on its own tracks: somebody may stand behind it for good.
const GOES_BACK: f32 = 20.0;
/// So far to the left of the lane's middle a car passes a bicycle.
const OVERTAKES: f32 = 2.4;
/// And past a slow car or a queue, which only somebody in a hurry does: at this pace, metres a second, or more.
const HURRIES: f32 = 30.0;

/// How a car gets past what stands there for good: where it stood, which way it faced, 1 for past it on the left, and whether it
/// still backs out.
#[derive(Clone, Copy)]
struct Past {
    from: Vec2,
    way: Vec2,
    side: f32,
    back: bool,
    /// So far it backs out, metres.
    room: f32,
    since: f32,
}
/// The first time so many metres.
const PAST_BACK: f32 = 3.5;

/// How far before a crossing with lights somebody still waits in the queue for it.
const QUEUE: f32 = 60.0;
fn red_ahead(crossings: &[Junction], at: Vec2, ahead: Vec2) -> bool {
    let right = Vec2::new(-ahead.y, ahead.x);
    let before =
        crossings.iter().map(|j| (j, j.at - at)).filter(|(_, d)| (0.0..QUEUE).contains(&d.dot(ahead)) && d.dot(right).abs() < 14.0);
    let next = before.min_by(|a, b| a.1.dot(ahead).total_cmp(&b.1.dot(ahead)));
    next.is_some_and(|(j, _)| j.lamps[Approach::of(ahead).index()] == Lamp::Red)
}

struct World<'a> {
    game: &'a Game,
    clock: Clock,
    view: View,
    held: &'a Held,
    menu: &'a Menu,
    goal: &'a Goal,
    prompt: &'a Prompt,
    blips: &'a Blips,
    lights: &'a Signals,
    wanted: Wanted,
    me: Man,
    velocity: Vec3,
    people: Vec<Man>,
    cars: Vec<Wagon>,
    dt: f32,
}
impl World<'_> {
    fn at(&self) -> Vec2 {
        flat(self.me.at)
    }
    fn car(&self) -> Option<&Wagon> {
        let seat = self.me.seated?;
        self.cars.iter().find(|c| c.id == seat.car)
    }
    fn clear(&self, to: Vec3) -> bool {
        self.sees(self.me.at + Vec3::Y * 1.5, to)
    }
    fn sees(&self, from: Vec3, to: Vec3) -> bool {
        let far = from.distance(to);
        far < 0.5 || self.game.solids.sweep(from, (to - from) / far, far, 0.1) > far - 0.4
    }
    /// Is the next light before somebody who drives this way a red one?
    fn red_ahead(&self, at: Vec2, ahead: Vec2) -> bool {
        red_ahead(&self.lights.junctions, at, ahead)
    }
    /// A car or somebody on foot: where, and half how wide.
    fn body(&self, id: Entity) -> Option<(Vec3, f32)> {
        let car = self.cars.iter().find(|c| c.id == id).map(|c| (c.at, c.half.x));
        car.or_else(|| self.people.iter().find(|m| m.id == id).map(|m| (m.at, 0.3)))
    }
    /// A car as the log names it: which one, whose, how far before the player's and to its right, and how fast.
    fn car_there(&self, id: Entity) -> String {
        let Some(c) = self.cars.iter().find(|c| c.id == id) else { return "a car that is gone".into() };
        let yaw = self.car().map_or(self.me.yaw, |c| c.yaw);
        let (d, ahead) = (flat(c.at) - self.at(), Vec2::new(yaw.sin(), yaw.cos()));
        let driver = self.people.iter().find(|m| !m.dead && m.seated.is_some_and(|s| s.car == id && s.seat == 0));
        format!(
            "{} of {:?} at {:.1}, {:.1} m ahead and {:.1} to the right, {:.1} m/s {:?}, driver {:?}",
            c.vehicle.model,
            c.vehicle.keeper,
            flat(c.at),
            d.dot(ahead),
            d.dot(Vec2::new(-ahead.y, ahead.x)),
            c.velocity.length(),
            c.motion,
            driver.map(|m| m.role)
        )
    }
    /// What the player's car ran into, for the log: the other car, or the solid things at that place.
    fn hit(&self, other: Option<Entity>, at: Vec3) -> String {
        if let Some(id) = other {
            return format!("HIT at {at:.1}: {}", self.car_there(id));
        }
        let mut things = Vec::new();
        let near = Vec2::splat(1.5);
        self.game.solids.solids_between(flat(at) - near, flat(at) + near, at.y - 1.0, at.y + 2.0, |b| {
            things.push(format!("{:.1} at {:.1}", b.half * 2.0, b.centre));
        });
        format!(
            "HIT at {at:.1}: no car; solid there, size and middle: {}",
            if things.is_empty() { "nothing".into() } else { things.join(", ") }
        )
    }
    /// Where something is in the picture, for the log.
    fn where_is(&self, name: &str, at: Vec3) -> String {
        let (eye, to) = (self.view.eye, at - self.view.eye);
        let left = turn(self.game.eye.yaw, to.x.atan2(to.z)).to_degrees();
        let up = (to.y.atan2(flat(to).length()) + self.game.eye.pitch).to_degrees();
        let sight = if self.sees(eye, at) { "in free sight" } else { "behind something solid" };
        let (far, me) = (to.length(), at.distance(self.me.at));
        format!(
            "WHERE {name}: {far:.1} m from the camera, {me:.1} m from the player, {left:.0} degrees left of the middle and {up:.0} above, \
             at {:.1} {:.1} and {:.1} up, {sight}",
            at.x, at.z, at.y
        )
    }
}

/// The ground position of a body, x and z.
fn flat3(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// Whether the home's door is within 25 m of the player and in front of the camera.
fn near_door(lives: &Lives, place: u32, w: &World) -> bool {
    let door = lives.place(place).door;
    let to = door - w.at();
    let facing = Vec2::new(w.view.forward.x, w.view.forward.z).normalize_or_zero();
    to.length() <= 25.0 && to.normalize_or_zero().dot(facing) > 0.0
}

#[derive(Default)]
struct Hands {
    keys: Vec<KeyCode>,
    buttons: Vec<MouseButton>,
    /// Yaw to the left and pitch down, in radians.
    turn: Vec2,
    /// Buttons of a pad by their names in the settings file, and its left stick, y up.
    pad: Vec<&'static str>,
    stick: Vec2,
}

/// What the residents in the street do, as the game draws them: the drawn figure of each resident is found by their look seed.
#[derive(Default)]
struct Visitors {
    /// The look seed of every resident who lives in the city, and their number.
    numbers: Option<HashMap<u32, u32>>,
    /// Where each drawn figure of a resident was last seen, and when.
    last: HashMap<Entity, (Vec3, f64)>,
    /// Drawn residents who moved farther in one frame than a walk allows, while in sight. Must stay 0.
    jumps: u32,
    /// `resident watch`: the door and the body, every frame, from the start of the watch.
    watch: Vec<Sample>,
    watch_at: f64,
    inside_at: Option<f64>,
    pictures: u32,
    /// `resident follow`: the drawn figure followed from its birth at the door.
    follow: Option<Follow>,
}

/// A drawn figure followed by `resident follow`: its look seed, the door, its distance from the door every frame, and when it was
/// last seen and when it was gone.
#[derive(Clone, Default)]
struct Follow {
    seed: u32,
    door: Vec2,
    since: f64,
    dists: Vec<f32>,
    gone_at: Option<f64>,
    pictures: u32,
}

/// One frame of `resident watch`: the door's gate (0 shut, 1 open), the body's distance from the door, and
/// whether the resident is inside.
#[derive(Clone, Copy)]
struct Sample {
    gate: f32,
    dist: f32,
    inside: bool,
}

/// Whether a door went as it should. `out`: the gate shut, then open with the body at the threshold (within 1.2 m), and shut
/// again once they are out on the pavement. `in`: the resident out on the pavement first, then the gate open at the threshold,
/// and shut again behind them once they are inside.
fn door_went(which: &str, samples: &[Sample]) -> (bool, String) {
    let Some(p) = samples.iter().position(|s| s.gate > 0.3 && s.dist <= 1.2) else {
        return (false, "the gate never opened with them at the threshold".into());
    };
    let shut_before = samples[..p].iter().any(|s| s.gate < 0.05);
    let (fine, what) = match which {
        "out" => (samples[p..].iter().any(|s| s.dist >= 2.0), samples[p..].iter().any(|s| s.gate < 0.05 && s.dist >= 1.2)),
        _ => (samples[..p].iter().any(|s| s.dist >= 2.0 && !s.inside), samples[p..].iter().any(|s| s.inside && s.gate < 0.05)),
    };
    let ok = shut_before && fine && what;
    let note =
        format!("shut before {shut_before}, at the pavement {fine}, shut again {what}, body {:.2} m at the open gate", samples[p].dist);
    (ok, note)
}

/// One `knock`: whether the prompt has been seen at this door, how often it was knocked on, and when last.
#[derive(Clone, Copy, Default)]
struct KnockRun {
    start: f64,
    seen: bool,
    tries: u32,
    last: Option<f64>,
    tap_until: f64,
}

/// How often `knock` knocks before it gives up on a door: one knock in four stays quiet, and the door waits six seconds.
const KNOCKS: u32 = 6;

#[derive(Resource)]
pub(crate) struct Play {
    steps: VecDeque<String>,
    /// What `mark` recorded: cash, account, dirty money and stars; `expect cash|account|dirty|stars up|down|same N` compares with it.
    mark: Option<[i64; 4]>,
    t: f32,
    first: bool,
    /// The arrow key that a `sign` step presses, chosen on its first frame and held to its end.
    sign_key: Option<KeyCode>,
    /// How high the feet have to be beside an animal in the water.
    depth: Option<f32>,
    keys: Vec<KeyCode>,
    buttons: Vec<MouseButton>,
    /// Those of them that are down on the keyboard and the mouse: none while a pad does it all.
    typed: (Vec<KeyCode>, Vec<MouseButton>),
    pad: pad::Pad,
    /// Kept down until `grip off`.
    grip: Vec<String>,
    map: Option<Map>,
    feet: Feet,
    line: Vec<Vec2>,
    line_to: Vec2,
    /// The resident `resident follow` or `resident find` is with, until they go in.
    resident: Option<u32>,
    driver: Driver,
    road_to: Vec2,
    road_at: f64,
    /// Where the car it drives has been held up, for how many seconds, and how many of them before a red light.
    held_up: (Vec2, f32, f32),
    steer: f32,
    /// For `hit` and `bump`: the least distance to the point so far, for how many seconds it has stood still, and where it was last.
    hit_min: f32,
    still: f32,
    last: Vec2,
    /// What the front wheels had too little of.
    owed: f32,
    gas: f32,
    /// Seconds behind something that stands, and the way round it: what, on which side, since when, and where that stood then.
    behind: f32,
    round: Option<(Entity, f32, f32, Vec2)>,
    /// So many seconds more it backs out to stand straight in its lane again.
    askew: f32,
    /// Where it did that last: it is no good a second time.
    backed: Vec2,
    /// Seconds beyond the end of its line.
    past_end: f32,
    /// Where it came by, every metre; the way back on that and for how many seconds; and where it began that last.
    came: Vec<Pose>,
    backs: Option<(Driver, f32)>,
    went_back: Vec2,
    /// Where it is on its way to from the end of that way back.
    out_to: Vec2,
    /// For how many seconds it has been slower than it should, and when the log told why.
    slow: (f32, f64),
    /// How far to the right of its line it keeps for what is parked there.
    keep: f32,
    /// Which car it tried to get round last, how many times on end, and on which side.
    tried: Option<(Entity, u8, f32)>,
    /// Seconds against a lamp, a tree or a wall, and the way past it.
    stands: f32,
    past: Option<Past>,
    /// Where it last went past something, and on which side.
    went_past: Option<(Vec2, f32)>,
    /// The bicycle or slow car it is overtaking, for how many seconds, and how far to the left.
    passing: Option<(Entity, f32, f32)>,
    /// The bike of the present step, its speed, and how often one came off it; and whether one is off it now.
    ride: Option<(Entity, f32, u8)>,
    off: bool,
    /// What the player's car has just run into, and where: the log tells more about it a moment later.
    crash: Option<(Option<Entity>, Vec3)>,
    target: Option<Entity>,
    /// Where somebody went whom `tail` follows on foot.
    trace: VecDeque<Vec2>,
    /// What `tip` hit last: `tipped` in `near`, `gaze`, `beside` and `tip`.
    tipped: Option<Entity>,
    /// Set down before a goal instead of driving all the way, and where to.
    skip: bool,
    jump: Option<(Vec2, f32)>,
    /// The same on foot.
    land: Option<(Vec2, f32)>,
    flips: u32,
    /// Wounds close at once.
    guard: bool,
    /// `memory every`: so many seconds between two lines, and when the next one is due.
    stock: Option<(f64, f64)>,
    /// Between `costs begin` and `costs end`.
    counts: bool,
    /// Seconds in the present part of a longer task.
    part: f32,
    quiet: f32,
    shut_out: HashSet<Entity>,
    pending: Arc<AtomicUsize>,
    /// Set once the play has run out of time: one picture of the moment is taken, then the play ends.
    timed_out: bool,
    /// The mean brightness of picture regions, taken by `measure` once each picture is drawn: name and mean (0 dark, 255 light).
    gauges: Arc<std::sync::Mutex<Vec<(String, f32)>>>,
    /// Set once `hazards on` has passed: `hazards off` means nothing until a car has been seen with its hazards on.
    hazards_on: bool,
    /// What `hazards` last saw of the car: its blinker and whether its driver is in it.
    hazards_last: Option<(i8, bool)>,
    dir: PathBuf,
    /// The sequence that runs, and its second.
    film: String,
    film_at: f32,
    /// The picture of `film-stills` last written, by its film's number, and whether those have begun.
    still_number: u32,
    stills_begun: bool,
    started: Instant,
    limit: f32,
    hurry: bool,
    settled: u32,
    step: f32,
    setbacks: u32,
    before: u32,
    officers: HashMap<Entity, bool>,
    units: HashSet<Entity>,
    stars: u8,
    goal: String,
    text: String,
    answers: keys::Answers,
    health: f32,
    /// Where `roam` began, and whether E is down this frame.
    home: Vec2,
    shakes: bool,
    done: bool,
    failed: Vec<String>,
    /// The residents in the street as the picture draws them, and the watch of their doors.
    vis: Visitors,
    /// `knock`: the knock under way, and when the door answered back (every line a door says to the street, `Behind the door`).
    knock: Option<KnockRun>,
    said_back: Vec<f64>,
    /// The chained script being played: its mission, all its steps, how often it was tried, and how many steps had failed before it.
    chapter: (String, Vec<String>, u32, usize),
    /// The messages so far, with their times.
    heard: Vec<(f64, String)>,
    /// The end of the last frame, and how long each took, while they run free.
    fast: Option<(Instant, Vec<f32>)>,
    /// The boat the script made, and then its people.
    made: Vec<Entity>,
    /// Looks at them from this side, in radians, and from how far.
    side: Option<(f32, f32)>,
    /// `cam x y z yaw pitch`: the picture is taken from this point, in this direction, whoever is where (`cam off` ends it).
    cam: Option<(Vec3, Vec3)>,
    /// `cam-at hand`: the camera follows the nearest crew member who is up on the ladder or the deck, from 4 m to the side.
    cam_hand: bool,
    /// Set once the camera has found such a crew member.
    cam_found: bool,
    /// `door 25 4`: the picture shows an officer behind the open door of their car, from so many degrees towards its bonnet
    /// and so many metres out.
    door: Option<(f32, f32, Option<Entity>)>,
    prowl: prowl::Prowl,
    /// For `frames`, and for `costs begin`, for either may go on during the other.
    clock: clock::Clock,
    clock_of_costs: clock::Clock,
    range: range::Range,
    told: story::Told,
    since: f64,
}

/// Where the time of a frame goes, piece by piece.
#[derive(Resource, Clone)]
struct Laps(Arc<Mutex<Pieces>>);
struct Pieces {
    at: Instant,
    now: Vec<(&'static str, f32)>,
    last: Vec<(&'static str, f32)>,
    /// Every frame by itself, only while `frames` measures.
    each: Option<Vec<Vec<(&'static str, f32)>>>,
    /// Of every piece the milliseconds of all frames since [`Laps::mean`], and how many frames those were.
    all: (Vec<(&'static str, f32)>, u32),
}
impl Laps {
    fn new() -> Laps {
        Laps(Arc::new(Mutex::new(Pieces { at: Instant::now(), now: Vec::new(), last: Vec::new(), each: None, all: default() })))
    }
    fn begin(&self) {
        let mut p = self.0.lock().unwrap();
        let p = &mut *p;
        p.last = std::mem::take(&mut p.now);
        for (what, took) in &p.last {
            match p.all.0.iter_mut().find(|a| a.0 == *what) {
                Some(all) => all.1 += took,
                None => p.all.0.push((*what, *took)),
            }
        }
        p.all.1 += 1;
        if let Some(each) = &mut p.each {
            each.push(p.last.clone());
        }
        p.at = Instant::now();
    }
    fn mark(&self, what: &'static str) {
        let mut p = self.0.lock().unwrap();
        let now = Instant::now();
        let took = now.duration_since(p.at).as_secs_f32() * 1000.0;
        p.now.push((what, took));
        p.at = now;
    }
    /// Milliseconds of the present frame up to the last mark.
    fn so_far(&self) -> f32 {
        self.0.lock().unwrap().now.iter().map(|p| p.1).sum()
    }
    /// What each piece takes of a frame, on average since this was asked last.
    fn mean(&self) -> String {
        let (all, frames) = std::mem::take(&mut self.0.lock().unwrap().all);
        all.iter().map(|(what, ms)| format!(" {what} {:.3}", ms / frames.max(1) as f32)).collect()
    }
    /// Begins to note every frame by itself.
    fn note(&self) {
        _ = self.mean();
        self.0.lock().unwrap().each = Some(Vec::new());
    }
    /// What each piece took on average in the slowest hundredth of the frames noted, one at least. Waiting does not make a frame slow.
    fn slowest(&self) -> String {
        let worked = |f: &[(&str, f32)]| f.iter().filter(|x| !WAITS.contains(&x.0)).map(|x| x.1).sum::<f32>();
        let mut each = self.0.lock().unwrap().each.take().unwrap_or_default();
        // The first ones still belong to what was before.
        each.drain(..each.len().min(5));
        each.sort_by(|a, b| worked(b).total_cmp(&worked(a)));
        each.truncate((each.len() / 100).max(1));
        let Some(first) = each.first() else { return String::new() };
        let of = |what: &str| each.iter().flatten().filter(|x| x.0 == what).map(|x| x.1).sum::<f32>() / each.len() as f32;
        first.iter().map(|(what, _)| format!(" {what} {:.3}", of(what))).collect()
    }
    /// The slower one of the last two frames: drawing is one behind.
    fn slower(&self) -> String {
        let p = self.0.lock().unwrap();
        let whole = |f: &[(&str, f32)]| f.iter().map(|x| x.1).sum::<f32>();
        let frame = if whole(&p.now) > whole(&p.last) { &p.now } else { &p.last };
        frame.iter().map(|(what, ms)| format!(" {what} {ms:.1}")).collect()
    }
}
/// The pieces in which a thread only waits, for the other one or for the card.
const WAITS: [&str; 2] = ["wait", "gpu"];
/// Where the time of a slow frame went.
fn tell_slow(clock: f64, ms: f32, game: &Laps, drawing: &Laps) {
    println!("{clock:7.1}  SLOW {ms:.1} ms: game{}; drawing{}", game.slower(), drawing.slower());
}
/// The same of the drawing side.
#[derive(Resource)]
struct Drawing(Laps);
fn begin_laps(laps: Res<Laps>) {
    laps.begin();
}
/// More work in every frame (the step `busy`): microseconds, and hundredths of what the game's side has done in it.
static BUSY: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];

fn busy(laps: Res<Laps>) {
    let from = Instant::now();
    let [fixed, part] = BUSY.each_ref().map(|b| b.load(Ordering::Relaxed) as f32);
    let ms = fixed / 1000.0 + if part > 0.0 { laps.so_far() * part / 100.0 } else { 0.0 };
    while from.elapsed().as_secs_f32() * 1000.0 < ms {
        std::hint::spin_loop();
    }
}

fn lap(what: &'static str) -> impl FnMut(Res<Laps>) {
    move |laps: Res<Laps>| laps.mark(what)
}

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}
fn turn(from: f32, to: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (to - from + PI).rem_euclid(TAU) - PI
}

/// Where the steps are written as well as printed: a release build has no console, so `play.log` in the picture folder is what is read.
static LOG: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Starts `play.log` in this folder, emptied.
pub fn log_to(dir: &std::path::Path) {
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join("play.log");
    let _ = std::fs::write(&path, "");
    *LOG.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(path);
}

/// Appends one line to `play.log`, when it is started.
fn record(line: &str) {
    use std::io::Write;
    if let Some(path) = LOG.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref()
        && let Ok(mut file) = std::fs::OpenOptions::new().append(true).create(true).open(path)
    {
        let _ = writeln!(file, "{line}");
    }
}

impl Play {
    fn say(&self, clock: f64, text: impl AsRef<str>) {
        let line = format!("{clock:7.1}  {}", text.as_ref());
        println!("{line}");
        record(&line);
    }

    /// Every other frame.
    fn shake(&mut self) -> bool {
        self.shakes = !self.shakes;
        self.shakes
    }

    /// Turns the view towards a place; how far off it still is.
    fn look(&self, w: &World, hands: &mut Hands, to: Vec3) -> f32 {
        let d = to - w.view.eye;
        let yaw = turn(w.game.eye.yaw, d.x.atan2(d.z));
        let pitch = -d.y.atan2(flat(d).length().max(0.1)) - w.game.eye.pitch;
        let most = 7.0 * w.dt;
        hands.turn = Vec2::new((yaw * 0.6).clamp(-most, most), (pitch * 0.6).clamp(-most, most));
        yaw.abs().max(pitch.abs())
    }

    /// True when there.
    fn walk(&mut self, w: &World, hands: &mut Hands, to: Vec2, run: bool, near: f32) -> bool {
        let p = w.at();
        if p.distance(to) < near {
            return true;
        }
        if self.line.is_empty() || self.line_to.distance(to) > 3.0 {
            self.line_to = to;
            // Out in the open country the nearest pavement may be farther off than the goal itself.
            let by_pavement = |m: &&Map| p.distance(to) > 25.0 && m.pavement(p).is_some_and(|near| near.0.distance(p) < p.distance(to));
            self.line = self.map.as_ref().filter(by_pavement).and_then(|m| m.walk(p, to)).unwrap_or_else(|| vec![to]);
        }
        while self.line.len() > 1 && p.distance(self.line[0]) < 1.6 {
            self.line.remove(0);
        }
        let next = if self.line.len() == 1 { to } else { self.line[0] };
        let cars: Vec<Plan> = w
            .cars
            .iter()
            .filter(|c| c.at.distance(w.me.at) < 40.0)
            .map(|c| Plan { at: flat(c.at), yaw: c.yaw, half: flat(c.half) })
            .collect();
        let way = self.feet.way(&w.game.solids, &cars, w.me.at, next, w.clock.seconds, w.dt, &mut 1);
        let way = if way == Vec2::ZERO { (next - p).normalize_or_zero() } else { way };
        let off = self.look(w, hands, w.view.eye + Vec3::new(way.x, -0.12, way.y) * 10.0);
        if off < 0.5 {
            hands.keys.push(KeyCode::KeyW);
            if run {
                hands.keys.push(KeyCode::ShiftLeft);
            }
        }
        false
    }

    /// One step of `resident follow` or `resident find`. True when it is over.
    fn resident_step(
        &mut self,
        w: &World,
        hands: &mut Hands,
        shared: &Mutex<Option<Residents>>,
        verb: &str,
        arg: f32,
        t: f32,
    ) -> Option<bool> {
        let mut slot = shared.lock().unwrap_or_else(|e| e.into_inner());
        let r = slot.as_mut()?;
        let Some((centre, day, hour)) = r.last else {
            self.say(w.clock.seconds, "play: the street has not asked yet");
            return Some(false);
        };
        let number = match (self.resident, verb) {
            (Some(n), _) => n,
            (None, "find") => arg as u32,
            (None, _) => match visit::nearest(&mut *r, centre, 60.0, day, hour) {
                Some(n) => n,
                None => {
                    self.say(w.clock.seconds, "play: nobody out of doors within 60 m");
                    return Some(false);
                }
            },
        };
        if self.resident.is_none() {
            self.say(
                w.clock.seconds,
                format!(
                    "play: {verb} #{number}: {}",
                    visit::describe(&r.lives, number, day, oc_lives::near::hour_for(&r.shifts, number, hour))
                ),
            );
        }
        self.resident = Some(number);
        let lives = &r.lives;
        // The same hour as the search used: each resident's own shift.
        let here = where_is(lives, &lives.resident(number), day, oc_lives::near::hour_for(&r.shifts, number, hour));
        let at = here.at();
        if let Where::Inside { place, .. } = here {
            let door = lives.place(place).door;
            self.say(w.clock.seconds, format!("play: #{number} went in at {} x {:.1} z {:.1}", lives.place(place).name, door.x, door.y));
            self.resident = None;
            return Some(true);
        }
        if t >= arg && verb != "find" {
            self.say(w.clock.seconds, format!("play: time is up with #{number} at x {:.1} z {:.1}", at.x, at.y));
            self.resident = None;
            return Some(false);
        }
        let heading = match here {
            Where::Walking { to, .. } => (lives.place(to).door - at).normalize_or_zero(),
            _ => Vec2::ZERO,
        };
        drop(slot);
        if verb == "find" {
            let arrived = self.walk(w, hands, at, false, 6.0);
            if arrived {
                self.say(w.clock.seconds, format!("play: #{number} is at x {:.1} z {:.1}", at.x, at.y));
                self.resident = None;
                return Some(true);
            }
            return None;
        }
        self.walk(w, hands, at - heading * 6.0, true, 2.0);
        None
    }

    /// `knock`: at a door the player stands at, with the prompt up, knocks (E) and waits for "Behind the door" to answer, up to
    /// `KNOCKS` times. Passes only if the prompt was seen and an answer came. True when it is over.
    fn knock_step(&mut self, w: &World, hands: &mut Hands, prompt: &str) -> Option<bool> {
        let now = w.clock.seconds;
        let mut k = self.knock.unwrap_or(KnockRun { start: now, ..KnockRun::default() });
        if prompt.contains("KNOCK") {
            k.seen = true;
        }
        let answered = k.last.is_some_and(|last| self.said_back.iter().any(|&a| a > last));
        let quiet = k.last.is_some_and(|last| now - last >= 7.0);
        let result = if answered {
            self.say(now, format!("play: knock answered at the {}th knock", k.tries));
            Some(true)
        } else if !k.seen && now - k.start > 6.0 {
            self.say(now, "play: no KNOCK prompt at this door within six seconds");
            Some(false)
        } else if k.tries >= KNOCKS && quiet {
            self.say(now, format!("play: no answer in {KNOCKS} knocks"));
            Some(false)
        } else {
            None
        };
        if result.is_none() {
            if k.seen && k.tries < KNOCKS && prompt.contains("KNOCK") && k.last.is_none_or(|last| now - last >= 7.0) {
                k.tries += 1;
                k.last = Some(now);
                k.tap_until = now + 0.15;
                self.say(now, format!("play: knock {}", k.tries));
            }
            if now < k.tap_until {
                hands.keys.extend(key("e"));
            }
            self.knock = Some(k);
        } else {
            self.knock = None;
        }
        result
    }

    /// `resident watch out|in NAME`: follows one drawn resident at their own door, a picture every half second, and judges the door
    /// (see [`door_went`]). True when it is over.
    /// `resident follow out|in NAME`: the drawn figure at a known door, from the moment it is drawn, followed frame by frame.
    /// `out`: a figure drawn at the door (within 2 m) must walk out to the pavement (3 m or more from the door).
    /// `in`: a figure drawn on the pavement (3 m to 8 m out) must reach the door (within 1 m) and then be gone (inside).
    /// Lobbies are glass with no leaf, so the gate is not judged here. A picture every half second.
    fn resident_follow(
        &mut self,
        w: &World,
        shared: &Mutex<Option<Residents>>,
        commands: &mut Commands,
        image: Option<Handle<Image>>,
        which: &str,
        name: &str,
        t: f32,
    ) -> Option<bool> {
        let now = w.clock.seconds;
        let Some(follow) = self.vis.follow.clone() else {
            let (door, out) = {
                let slot = shared.lock().unwrap_or_else(|e| e.into_inner());
                let r = slot.as_ref()?;
                let near = r
                    .lives
                    .known_doors
                    .values()
                    .filter(|(at, _)| at.distance(w.at()) <= 8.0)
                    .min_by(|a, b| a.0.distance_squared(w.at()).total_cmp(&b.0.distance_squared(w.at())));
                let Some(&(at, out)) = near else {
                    self.say(now, "play: no known door within 8 m for `resident follow`");
                    return Some(false);
                };
                (at, out.normalize_or_zero())
            };
            let figure = w.people.iter().filter(|m| !m.dead).find(|m| {
                let d = flat3(m.at).distance(door);
                match which {
                    "out" => d <= 2.0,
                    _ => (3.0..=8.0).contains(&d) && (flat3(m.at) - door).dot(out) > 0.0,
                }
            });
            let Some(figure) = figure else {
                if t >= 300.0 {
                    self.say(now, format!("play: nobody drawn at the door for `resident follow {which}` in five minutes"));
                    return Some(false);
                }
                return None;
            };
            self.vis.follow = Some(Follow { seed: figure.seed, door, since: now, pictures: 0, ..Follow::default() });
            self.vis.pictures = 0;
            self.say(
                now,
                format!("play: follow {which} seed {} drawn {:.2} m from the door", figure.seed, flat3(figure.at).distance(door)),
            );
            return None;
        };
        let mut f = follow;
        let figure = w.people.iter().find(|m| !m.dead && m.seed == f.seed);
        match figure {
            Some(m) => {
                f.dists.push(flat3(m.at).distance(f.door));
                f.gone_at = None;
            }
            None if !f.dists.is_empty() => {
                f.gone_at.get_or_insert(now);
            }
            None => {}
        }
        let since = now - f.since;
        if since >= 0.5 * f64::from(f.pictures) {
            self.picture(commands, image.as_ref(), &format!("{name}-{:02}", f.pictures));
            f.pictures += 1;
        }
        let gone = f.gone_at.is_some_and(|g| now - g >= 1.0);
        let far = which == "out" && f.dists.last().is_some_and(|d| *d >= 6.0);
        if !(gone || far || since >= 25.0) {
            self.vis.follow = Some(f);
            return None;
        }
        let first = f.dists.first().copied().unwrap_or(f32::NAN);
        let min = f.dists.iter().copied().fold(f32::INFINITY, f32::min);
        let max = f.dists.iter().copied().fold(0.0, f32::max);
        let ok = match which {
            "out" => first <= 2.0 && max >= 3.0,
            _ => first >= 3.0 && min <= 1.0 && gone,
        };
        self.say(
            now,
            format!(
                "play: follow {which} seed {}: {} frames, first {first:.2} m, min {min:.2} m, max {max:.2} m, gone {gone}, {} pictures: {}",
                f.seed,
                f.dists.len(),
                f.pictures,
                if ok { "PASS" } else { "FAIL" }
            ),
        );
        self.vis.follow = None;
        Some(ok)
    }

    fn resident_watch(
        &mut self,
        w: &World,
        shared: &Mutex<Option<Residents>>,
        doors: Option<&crate::join::doors::Doors>,
        commands: &mut Commands,
        image: Option<Handle<Image>>,
        which: &str,
        name: &str,
        t: f32,
    ) -> Option<bool> {
        let mut slot = shared.lock().unwrap_or_else(|e| e.into_inner());
        let r = slot.as_mut()?;
        let Some((_, day, hour)) = r.last else {
            self.say(w.clock.seconds, "play: the street has not asked yet");
            return Some(false);
        };
        let now = w.clock.seconds;
        let number = match self.resident {
            Some(n) => n,
            None => {
                let drawn: HashSet<u32> = w.people.iter().filter(|m| !m.dead).map(|m| m.seed).collect();
                let want = |n: u32, here: &Where, lives: &oc_lives::Lives| {
                    drawn.contains(&visit::look_seed(lives, n))
                        && match (which, here) {
                            ("out", Where::Walking { from, along, .. }) => {
                                lives.place(*from).kind == oc_lives::Kind::Home && *along <= 2.5 && near_door(lives, *from, w)
                            }
                            ("in", Where::Walking { to, .. }) => lives.place(*to).kind == oc_lives::Kind::Home && near_door(lives, *to, w),
                            _ => false,
                        }
                };
                match visit::nearest_where_n(&mut *r, w.at(), visit::RING, day, hour, want) {
                    Some(n) => {
                        self.vis.watch.clear();
                        (self.vis.pictures, self.vis.inside_at, self.vis.watch_at) = (0, None, now);
                        self.resident = Some(n);
                        self.say(
                            now,
                            format!(
                                "play: watch {which} #{n}: {}",
                                visit::describe(&r.lives, n, day, oc_lives::near::hour_for(&r.shifts, n, hour))
                            ),
                        );
                        n
                    }
                    None if t >= 300.0 => {
                        self.say(now, format!("play: nobody to watch for `resident watch {which}` within the ring in five minutes"));
                        return Some(false);
                    }
                    None => return None,
                }
            }
        };
        let lives = &r.lives;
        let here = where_is(lives, &lives.resident(number), day, oc_lives::near::hour_for(&r.shifts, number, hour));
        let home = lives.resident(number).home;
        let door = lives.place(home).door;
        let at = here.at();
        let inside = matches!(here, Where::Inside { .. });
        drop(slot);
        let gate = doors.and_then(|d| d.open_at(Vec3::new(door.x, 1.0, door.y))).unwrap_or(0.0);
        let (dist, since) = (at.distance(door), now - self.vis.watch_at);
        if inside && self.vis.inside_at.is_none() {
            self.vis.inside_at = Some(now);
        }
        self.vis.watch.push(Sample { gate, dist, inside });
        if since >= 0.5 * f64::from(self.vis.pictures) {
            self.picture(commands, image.as_ref(), &format!("{name}-{:02}", self.vis.pictures));
            self.vis.pictures += 1;
        }
        let gone = self.vis.inside_at.is_some_and(|i| now - i >= 6.0);
        if !(gone || (which == "out" && dist >= 6.0) || since >= 40.0) {
            return None;
        }
        let (ok, note) = door_went(which, &self.vis.watch);
        self.say(
            now,
            format!(
                "play: watch {which} #{number}: {} samples, {} pictures, {note}: {}",
                self.vis.watch.len(),
                self.vis.pictures,
                if ok { "PASS" } else { "FAIL" }
            ),
        );
        self.resident = None;
        Some(ok)
    }

    /// A picture of the frame now, as `shot` takes it, under `name` in the output folder.
    fn picture(&self, commands: &mut Commands, image: Option<&Handle<Image>>, name: &str) {
        let Some(image) = image else { return };
        self.pending.fetch_add(1, Ordering::SeqCst);
        let (path, pending) = (self.dir.join(format!("{name}.png")), self.pending.clone());
        commands.spawn(Screenshot::image(image.clone())).observe(move |shot: On<ScreenshotCaptured>| {
            smoke::save_apart(&shot.image, path.clone(), pending.clone(), |written| {
                if let Err(e) = written {
                    println!("play: {e}");
                }
            });
        });
    }

    /// Every drawn resident is checked each frame: moved no farther than a walk allows since the last frame, while in sight.
    fn watch_motion(&mut self, people: &[Man], me: Vec2, now: f64, shared: Option<&Mutex<Option<Residents>>>) {
        let Some(shared) = shared else { return };
        if self.vis.numbers.is_none() {
            let slot = shared.lock().unwrap_or_else(|e| e.into_inner());
            let Some(r) = slot.as_ref() else { return };
            self.vis.numbers = Some(r.lives.residents().map(|n| (visit::look_seed(&r.lives, n), n)).collect());
        }
        for m in people.iter().filter(|m| !m.dead && m.seated.is_none()) {
            let Some(number) = self.vis.numbers.as_ref().and_then(|n| n.get(&m.seed).copied()) else { continue };
            let Some((was, then)) = self.vis.last.insert(m.id, (m.at, now)) else { continue };
            let dt = now - then;
            let moved = f64::from(Vec2::new(m.at.x - was.x, m.at.z - was.z).length());
            let allowed = 3.0 * dt + 0.3;
            if dt > 0.0 && dt < 1.0 && moved > allowed && flat(m.at).distance(me) <= 40.0 {
                self.vis.jumps += 1;
                self.say(now, format!("play: JUMP #{number} moved {moved:.2} m in {dt:.2} s, a walk allows {allowed:.2} m, at x {:.1} z {:.1}, doing {:?}, dead {}", m.at.x, m.at.z, m.act, m.dead));
            }
        }
    }

    /// The `resident home`, `out` and `door` steps: see the notes at the `resident` verb. True when it is over.
    fn resident_stand(
        &mut self,
        w: &World,
        hands: &mut Hands,
        shared: &Mutex<Option<Residents>>,
        verb: &str,
        metres: f32,
        t: f32,
    ) -> Option<bool> {
        let mut slot = shared.lock().unwrap_or_else(|e| e.into_inner());
        let r = slot.as_mut()?;
        let Some((_, day, hour)) = r.last else {
            self.say(w.clock.seconds, "play: the street has not asked yet");
            return Some(false);
        };
        let number = match self.resident {
            Some(n) => n,
            None if verb == "door" => {
                self.say(w.clock.seconds, "play: no resident to wait for");
                return Some(false);
            }
            None => {
                // Only somebody drawn in the street, nearest the player; for `out`, a home whose door is in view and within 25 m.
                let drawn: HashSet<u32> = w.people.iter().filter(|m| !m.dead).map(|m| m.seed).collect();
                let want = |n: u32, here: &Where, lives: &oc_lives::Lives| {
                    drawn.contains(&visit::look_seed(lives, n))
                        && match (verb, here) {
                            ("home", Where::Walking { to, .. }) => lives.place(*to).kind == oc_lives::Kind::Home,
                            ("out", Where::Walking { from, along, .. }) => {
                                lives.place(*from).kind == oc_lives::Kind::Home && *along <= 2.5 && near_door(lives, *from, w)
                            }
                            _ => false,
                        }
                };
                match visit::nearest_where_n(&mut *r, w.at(), visit::RING, day, hour, want) {
                    Some(n) => n,
                    None if t >= 120.0 => {
                        self.say(w.clock.seconds, format!("play: nobody for `resident {verb}` within the ring in two minutes"));
                        return Some(false);
                    }
                    None => return None,
                }
            }
        };
        if self.resident != Some(number) {
            self.say(
                w.clock.seconds,
                format!(
                    "play: {verb} #{number}: {}",
                    visit::describe(&r.lives, number, day, oc_lives::near::hour_for(&r.shifts, number, hour))
                ),
            );
        }
        self.resident = Some(number);
        let lives = &r.lives;
        // The same hour as the search used: each resident's own shift.
        let here = where_is(lives, &lives.resident(number), day, oc_lives::near::hour_for(&r.shifts, number, hour));
        let at = here.at();
        if let Where::Inside { place, .. } = here {
            self.say(
                w.clock.seconds,
                format!(
                    "play: #{number} went in at {} x {:.1} z {:.1}",
                    lives.place(place).name,
                    lives.place(place).door.x,
                    lives.place(place).door.y
                ),
            );
            self.resident = None;
            // Going in is what `home` waits for; for `out` and `door` it means the resident was never seen coming out.
            return Some(verb == "home");
        }
        let goes = match here {
            Where::Walking { to, .. } => to,
            Where::Outdoors { place, .. } | Where::Inside { place, .. } => place,
        };
        let door = lives.place(goes).door;
        let dist = at.distance(door);
        drop(slot);
        match verb {
            "door" => {
                if dist < 1.2 || t >= metres {
                    self.say(
                        w.clock.seconds,
                        format!(
                            "play: #{number} at {:.1} m from the door x {:.1} z {:.1}, at x {:.1} z {:.1}",
                            dist, door.x, door.y, at.x, at.y
                        ),
                    );
                    self.resident = None;
                    // On the threshold is the wanted case; time up with the resident still out is a failure.
                    return Some(dist < 1.2);
                }
                None
            }
            "home" => {
                let stand = door + (at - door).normalize_or_zero() * metres;
                let arrived = self.walk(w, hands, stand, false, 1.0);
                if arrived && dist <= metres + 0.5 {
                    self.say(
                        w.clock.seconds,
                        format!(
                            "play: #{number} walking, {dist:.1} m from the door x {:.1} z {:.1}, at x {:.1} z {:.1}",
                            door.x, door.y, at.x, at.y
                        ),
                    );
                    return Some(true);
                }
                if t >= 150.0 {
                    self.say(w.clock.seconds, format!("play: time is up for `resident home` with #{number} at {dist:.1} m"));
                    self.resident = None;
                    return Some(false);
                }
                None
            }
            _ => {
                let to_me = (w.at() - door).normalize_or_zero();
                let stand = door + if to_me == Vec2::ZERO { Vec2::X } else { to_me } * metres;
                let arrived = self.walk(w, hands, stand, false, 1.0);
                if arrived && dist <= 2.0 {
                    self.say(w.clock.seconds, format!("play: #{number} at their door, {dist:.1} m off x {:.1} z {:.1}", door.x, door.y));
                    return Some(true);
                }
                if t >= 60.0 {
                    self.say(w.clock.seconds, format!("play: time is up for `resident out` with #{number} at {dist:.1} m"));
                    self.resident = None;
                    return Some(false);
                }
                None
            }
        }
    }

    /// Along the lanes with the traffic; true when it stands there.
    fn drive(&mut self, w: &World, hands: &mut Hands, to: Vec2, pace: f32, stop: bool) -> bool {
        let Some(car) = w.car() else { return false };
        let ahead = Vec2::new(car.yaw.sin(), car.yaw.cos());
        let pose = Pose { at: flat(car.at), yaw: car.yaw, speed: flat(car.velocity).dot(ahead) };
        let lost = self.driver.line.len() < 2 || self.road_to.distance(to) > 4.0;
        if lost || self.driver.is_stuck() && w.clock.seconds - self.road_at > 15.0 {
            if !lost {
                self.say(w.clock.seconds, format!("(stuck at {:.0}, new way)", pose.at));
            }
            (self.road_to, self.road_at) = (to, w.clock.seconds);
            let mut line = self
                .map
                .as_ref()
                .filter(|_| !w.goal.text.contains("gates"))
                .and_then(|m| {
                    let goal = m.nearest_lane(to, None)?;
                    let on = m.road(m.nearest_lane(pose.at, Some(pose.yaw))?, goal).filter(|l| l.len() > 1);
                    let back = m.nearest_lane(pose.at, Some(pose.yaw + std::f32::consts::PI)).and_then(|from| m.road(from, goal));
                    let back = back.filter(|l| l.len() > 1 && l[l.len() - 1].distance(to) < 9.0);
                    // Nobody goes round the block for a place across the street.
                    let long = |l: &Vec<Vec2>| l.windows(2).map(|p| p[0].distance(p[1])).sum::<f32>();
                    match (on, back) {
                        (Some(on), Some(back)) => Some(if long(&back) + 60.0 < long(&on) { back } else { on }),
                        (on, back) => on.or(back).filter(|l| l.len() > 1),
                    }
                })
                .unwrap_or_else(|| vec![pose.at, to]);
            if line.last().is_some_and(|e| e.distance(to) > 0.8 && e.distance(to) < 9.0) {
                line.push(to);
            }
            (self.driver, self.backs, self.out_to) = (Driver::new(line), None, Vec2::INFINITY);
        }
        if pose.at.distance(to) < 3.4 && pose.speed.abs() < 0.8 || !stop && pose.at.distance(to) < 9.0 {
            if stop {
                hands.keys.push(KeyCode::Space);
            }
            return true;
        }
        // Somebody parked on the very spot: one stops beside them instead of going round the block for it.
        let left = |c: &Wagon| c.velocity.length() < 0.3 && !w.people.iter().any(|m| !m.dead && m.seated.is_some_and(|s| s.car == c.id));
        let taken = |c: &Wagon| c.id != car.id && flat(c.at).distance(to) < 2.5 && left(c);
        if stop && pose.at.distance(to) < 6.0 && w.cars.iter().any(taken) {
            hands.keys.push(KeyCode::Space);
            return pose.speed.abs() < 0.8;
        }
        if self.backs.is_none() {
            wheel::came_by(&mut self.came, pose);
        }
        self.past_end = if stop && self.backs.is_none() && wheel::rolled_past(&self.driver, pose, to) { self.past_end + w.dt } else { 0.0 };
        if self.past_end > 2.0 {
            self.past_end = 0.0;
            let (from, far) = (car.at + Vec3::Y * (car.half.x + 0.3), pose.at.distance(to));
            let way = (to - pose.at) / far;
            let open = far < 25.0 && w.game.solids.sweep(from, Vec3::new(way.x, 0.0, way.y), far, car.half.x * 0.8) > far - 0.4;
            // Straight there when nothing is between, otherwise back to where it gets there from, and by the road when there is no such
            // place or that was no good.
            let free = |from: Vec2, way: Vec2, far: f32, thick: f32| {
                let from = Vec3::new(from.x, car.at.y + thick + 0.3, from.y);
                w.game.solids.sweep(from, Vec3::new(way.x, 0.0, way.y), far, thick)
            };
            let again = open || pose.at.distance(self.went_back) < 6.0;
            let back = if again { None } else { wheel::back_to(&self.came, pose, to, car.half, &free) };
            let by = match &back {
                _ if open => "straight there".into(),
                Some(way) => format!("back to {:.1} and there from that place", way.line[way.line.len() - 2]),
                None => "by the road again".into(),
            };
            if back.is_some() {
                (self.round, self.past, self.askew, self.went_back) = (None, None, 0.0, pose.at);
            } else {
                self.driver = if open { Driver::new(vec![pose.at, to]) } else { Driver::default() };
            }
            self.backs = back.map(|way| (way, 0.0));
            self.say(w.clock.seconds, format!("rolled past the end of its way at {:.1}, {by}", pose.at));
            return false;
        }
        // Wedged in, a player presses the key that puts them back on the street. The log tells, as it may be the traffic's fault.
        if pace < 2.0 || pose.at.distance(self.held_up.0) > 6.0 {
            self.held_up = (pose.at, 0.0, 0.0);
        }
        self.held_up.1 += w.dt;
        if w.red_ahead(pose.at, ahead) {
            self.held_up.2 += w.dt;
        }
        if self.held_up.1 > HELD_UP {
            // The nearest car before it, manned or not: who reads the log sees whether it was a queue, a wreck or its own driving.
            let before = |c: &&Wagon| {
                c.id != car.id && (0.0..12.0).contains(&(flat(c.at) - pose.at).dot(ahead)) && flat(c.at).distance(pose.at) < 12.0
            };
            let far = |c: &Wagon| flat(c.at).distance(pose.at);
            let first = w.cars.iter().filter(before).min_by(|a, b| far(a).total_cmp(&far(b)));
            let first = first.map_or("no car".into(), |c| w.car_there(c.id));
            let red = self.held_up.2;
            let told = format!(
                "HELD UP for {HELD_UP} s at {:.0}, {red:.0} s of it before a red light, back to the street with U; {first}",
                pose.at
            );
            self.say(w.clock.seconds, told);
            hands.keys.push(KeyCode::KeyU);
            self.held_up.2 = 0.0;
            (self.held_up.1, self.behind, self.round, self.past, self.driver) = (0.0, 0.0, None, None, Driver::default());
            (self.askew, self.keep, self.backs) = (0.0, 0.0, None);
            return false;
        }
        // Whatever stands or drives in front.
        let mut gap = 99.0f32;
        let mut block = None;
        // The nearest person in the way; for them one always brakes.
        let mut soul = 99.0f32;
        let manned = |car: Entity| w.people.iter().any(|m| !m.dead && m.seated.is_some_and(|s| s.car == car));
        // How far to keep to the left and to the right of the lane's middle for parked cars that one would scrape along.
        let (mut to_left, mut to_right) = (0.0f32, 0.0f32);
        let body = |at: Vec3, yaw: f32, half: Vec3, walks: bool, stands: bool| wheel::Body { at: flat(at), yaw, half, walks, stands };
        let still = |c: &Wagon| c.velocity.length() < 0.3 && c.motion != Motion::Guided;
        let level = |at: Vec3| (at.y - car.at.y).abs() < 2.0;
        let cars = w.cars.iter().filter(|c| c.id != car.id && level(c.at));
        let people = w.people.iter().filter(|m| m.seated.is_none() && !m.dead && level(m.at));
        let bodies: Vec<_> = cars
            .map(|c| (body(c.at, c.yaw, c.half, false, still(c)), c.id))
            .chain(people.map(|m| (body(m.at, m.yaw, Vec3::splat(0.3), true, false), m.id)))
            .filter(|b| b.0.at.distance(pose.at) < 120.0)
            .collect();
        // On its way round something it goes where the nose points, and otherwise back to its line and along it.
        let track = if self.round.is_some() || self.past.is_some() || self.askew > 0.0 || self.backs.is_some() {
            vec![pose]
        } else {
            let aside = Vec2::new(-ahead.y, ahead.x) * self.keep;
            let mut track = self.driver.track(Pose { at: pose.at - aside, ..pose }, wheel::STEP, wheel::STEPS);
            track.iter_mut().for_each(|p| p.at += aside);
            track
        };
        for &(body, id) in &bodies {
            let (walks, (half, deep)) = (body.walks, body.reach(ahead));
            if self.passing.is_some_and(|p| p.0 == id) {
                continue;
            }
            let d = body.at - pose.at;
            let along = d.dot(ahead);
            if !walks && along > -deep && along < 18.0 + deep {
                let parked = body.stands && !manned(id);
                let half = if parked { half.max(body.takes(&self.driver, ahead)) } else { half };
                let keep = squeeze(d.dot(Vec2::new(-ahead.y, ahead.x)), car.half.x + half).filter(|_| parked);
                if let Some(keep) = keep {
                    (to_left, to_right) = (to_left.min(keep), to_right.max(keep));
                    // Close by and still in the way, it is one to go round like any other.
                    if keep.abs() < 0.4 || along - car.half.z - deep > 2.0 {
                        continue;
                    }
                }
            }
            if let Some(free) = wheel::free_before(&track, car.half, &body) {
                if walks {
                    soul = soul.min(free);
                }
                if free < gap {
                    (gap, block) = (free, Some((id, walks, manned(id))));
                }
            }
        }
        // Nobody stays behind a bicycle for a whole street: past it where the way is straight and there is room beside it.
        let right = Vec2::new(-ahead.y, ahead.x);
        let (asked, mut pace) = (pace, pace);
        if let Some((id, since, aside)) = self.passing.take() {
            let bike = w.cars.iter().find(|c| c.id == id).map(|c| (flat(c.at) - pose.at, flat(c.velocity).dot(ahead), c.half.x));
            if let Some((d, speed, half)) = bike
                && d.dot(ahead) > -car.half.z - 3.0
                && since < 8.0
                && (gap > 12.0 || d.dot(ahead) < 0.0)
            {
                self.passing = Some((id, since + w.dt, aside));
                // Not into its back wheel before the car is out beside it.
                if d.dot(right) < car.half.x + half + 0.3 && (0.0..car.half.z + 4.0).contains(&d.dot(ahead)) {
                    pace = pace.min(speed.max(1.0));
                }
            } else if bike.is_some_and(|b| b.2 >= 0.55 && b.0.dot(ahead) < 0.0) && gap > 12.0 && asked >= HURRIES {
                // There is no room to come in before the next one of the queue: past that one too.
                let next = |c: &&Wagon| {
                    let d = flat(c.at) - pose.at;
                    c.id != id && (0.0..16.0).contains(&d.dot(ahead)) && (d.dot(right) - aside).abs() < 1.5 && c.velocity.length() < 10.0
                };
                self.passing = w.cars.iter().find(next).map(|c| (c.id, 0.0, aside));
            }
        } else if let Some((id, false, true)) = block
            && (3.0..18.0).contains(&gap)
            && soul > 25.0
            && pose.at.distance(to) > 60.0
            && let Some(slow) = w.cars.iter().find(|c| c.id == id)
            && let bike = slow.half.x < 0.55
            && (bike || (pace >= HURRIES && !w.red_ahead(pose.at, ahead)))
            && (if bike { 0.8..pace - 3.0 } else { -0.2..10.0 }).contains(&flat(slow.velocity).dot(ahead))
            && straight(&self.driver.line, pose.at, ahead, 50.0)
        {
            let aside = if bike { OVERTAKES } else { car.half.x + slow.half.x + 0.9 };
            let taken = |at: Vec3, half: f32, far: f32| {
                let d = flat(at) - pose.at;
                let beside = (d.dot(right) + aside).abs() < car.half.x + half + 0.5;
                beside && (-6.0..far).contains(&d.dot(ahead)) && (at.y - car.at.y).abs() < 2.0
            };
            let cars = w.cars.iter().any(|c| c.id != id && c.id != car.id && taken(c.at, c.half.x.max(0.9), 70.0));
            let people = w.people.iter().any(|m| m.seated.is_none() && !m.dead && taken(m.at, 0.3, 40.0));
            let from = pose.at - right * aside;
            let from = Vec3::new(from.x, car.at.y + car.half.x + 0.3, from.y);
            if !cars && !people && w.game.solids.sweep(from, Vec3::new(ahead.x, 0.0, ahead.y), 40.0, car.half.x) > 39.0 {
                self.passing = Some((id, 0.0, aside));
                self.say(w.clock.seconds, format!("overtakes {}", w.car_there(id)));
            }
        }
        // Nobody waits for ever behind a parked car: back a little and round it, on the left if there is room. With the police behind
        // them nobody waits at all: whoever stands there is shot at.
        let near = |at: Vec3| at.distance(car.at) < 60.0;
        let police = || {
            w.people.iter().any(|m| m.role == Role::Officer && !m.dead && near(m.at))
                || w.cars.iter().any(|c| c.vehicle.keeper == Keeper::Police && near(c.at))
        };
        let flees = w.wanted.stars > 0 && police();
        let waits = self.backs.is_none() && gap < 4.5 && pose.speed.abs() < if flees { 1.5 } else { 0.6 };
        self.behind = if waits { self.behind + w.dt } else { (self.behind - w.dt).max(0.0) };
        // Somebody stands in the road: the horn, twice. Who hears it and stays is driven round, and an officer comes nearer at a third.
        if soul < 4.5 && (1.5..7.0).contains(&self.behind) && self.behind % 3.0 < 0.2 {
            hands.keys.push(KeyCode::KeyH);
        }
        // Its nose stands out of its lane before a car in another one: back, until it stands straight, and on.
        let room_behind = |metres: f32| {
            let back = [Pose { yaw: pose.yaw + std::f32::consts::PI, ..pose }];
            bodies.iter().all(|b| wheel::free_before(&back, car.half, &b.0).is_none_or(|free| free > metres))
        };
        if self.askew <= 0.0
            && self.round.is_none()
            && self.past.is_none()
            && waits
            && self.behind > if flees { 0.4 } else { 1.5 }
            && let Some((id, false, _)) = block
            && w.cars.iter().any(|c| c.id == id && c.velocity.length() < 0.5)
            && let Some((body, _)) = bodies.iter().find(|b| b.1 == id)
            && pose.at.distance(self.backed) > 6.0
            && wheel::askew(&self.driver, pose, car.half, body).is_some()
            && room_behind(3.0)
        {
            (self.askew, self.behind, self.backed) = (1.6, 0.0, pose.at);
            self.say(w.clock.seconds, format!("askew at {:.1}, back into its lane; {} is in another", pose.at, w.car_there(id)));
        }
        if self.round.is_none()
            && self.askew <= 0.0
            && waits
            && let Some((id, walks, manned)) = block
            && self.behind
                > if flees {
                    0.6
                } else if walks {
                    8.0
                } else if manned && w.goal.seconds_left.is_none() {
                    14.0
                } else {
                    2.5
                }
        {
            let late = self.behind > 30.0 || manned && self.behind > 20.0;
            let side = w.body(id).and_then(|(there, wide)| {
                let wide = bodies.iter().find(|b| b.1 == id).map_or(wide, |b| b.0.takes(&self.driver, ahead));
                let others = w.cars.iter().filter(|o| o.id != id && o.id != car.id).map(|o| (o.at, o.half.x.max(0.9)));
                let others = others.chain(w.people.iter().filter(|m| m.id != id && m.seated.is_none() && !m.dead).map(|m| (m.at, 0.3)));
                let near: Vec<_> = others.filter(|o| (o.0.y - car.at.y).abs() < 2.0).map(|o| (flat(o.0), o.1)).collect();
                let open = |to: Vec2| {
                    let (from, d) = (car.at + Vec3::Y * 0.9, to - pose.at);
                    let far = d.length();
                    let clear = |from: Vec3, way: Vec2, far: f32| {
                        w.game.solids.sweep(from, Vec3::new(way.x, 0.0, way.y), far, car.half.x * 0.8) > far - 0.4
                    };
                    // And no lamp or tree right after it either.
                    clear(from, d / far.max(0.1), far) && clear(Vec3::new(to.x, from.y, to.y), ahead, 6.0)
                };
                free_side(pose.at, ahead, car.half.x, (flat(there), wide), &near, open)
            });
            // The same car again: further back, and round its other side.
            let again = self.tried.filter(|t| t.0 == id);
            // With something on both sides it waits a little for one of them to come free.
            if side.is_some() || again.is_some() || flees || self.behind > 8.0 {
                let side = again.map_or(side.unwrap_or(if late { -1.0 } else { 1.0 }), |t| -t.2);
                self.tried = Some((id, again.map_or(1, |t| (t.1 + 1).min(3)), side));
                let stood = w.body(id).map_or(pose.at, |(at, _)| flat(at));
                (self.round, self.behind) = (Some((id, side, 0.0, stood)), 0.0);
                let what = if walks { "somebody who stands there".into() } else { w.car_there(id) };
                self.say(w.clock.seconds, format!("round {what}, on the {}", if side > 0.0 { "left" } else { "right" }));
            }
        }
        let mut feet = None;
        let times = self.tried.map_or(1.0, |t| f32::from(t.1));
        if self.askew > 0.0 {
            self.askew -= w.dt;
            let astray = wheel::astray(&self.driver, pose).unwrap_or(0.0);
            if astray.abs() < 0.05 || !room_behind(0.8) {
                self.askew = 0.0;
            } else {
                feet = Some(Pedals { drive: -0.7, steer: -astray.signum(), handbrake: false });
            }
        }
        if let Some((mut way, since)) = self.backs.take() {
            let track = way.track(wheel::rear(pose), wheel::STEP, wheel::STEPS);
            let behind = bodies.iter().filter_map(|b| wheel::free_before(&track, car.half, &b.0)).fold(99.0, f32::min);
            if wheel::is_back(&way, pose) {
                (self.driver, self.out_to) = (Driver::new(vec![pose.at, to]), to);
                self.came.clear();
            } else if since > GOES_BACK {
                self.say(w.clock.seconds, format!("does not get back, {behind:.1} m free behind it, by the road from {:.1}", pose.at));
                self.driver = Driver::default();
            } else {
                feet = Some(wheel::backwards(&mut way, pose, behind, w.dt));
                self.backs = Some((way, since + w.dt));
            }
        }
        if let Some((id, side, since, stood)) = &mut self.round {
            *since += w.dt;
            let other = w.body(*id);
            let along = other.map_or(-9.0, |(at, _)| (flat(at) - pose.at).dot(ahead));
            // Whoever is driven round may be passed at arm's length; for anybody else one still brakes.
            let shy = if w.cars.iter().any(|c| c.id == *id) { 5.0 } else { 1.0 };
            let speed = w.cars.iter().find(|c| c.id == *id).map_or(0.0, |c| flat(c.velocity).dot(ahead));
            let there = other.map_or(pose.at, |(at, _)| flat(at));
            let walks = w.people.iter().any(|m| m.id == *id);
            let over = leaves_it(speed, &self.driver.line, pose.at, there) || walks && wheel::walked_off(*stood, there);
            match other {
                Some((at, wide)) if !over && along > -1.0 && *since < 7.5 + 1.5 * times => {
                    let left = Vec2::new(ahead.y, -ahead.x);
                    let wide = bodies.iter().find(|b| b.1 == *id).map_or(wide, |b| b.0.takes(&self.driver, ahead));
                    let aim = flat(at) + left * *side * (wide + car.half.x + ROOM) + ahead * 1.5;
                    let back = *since < 1.6 * times && gap < 2.0 + 3.0 * times;
                    feet = Some(if soul < shy && !back {
                        Pedals { drive: if pose.speed > 0.2 { -1.0 } else { 0.0 }, steer: 0.0, handbrake: pose.speed < 1.0 }
                    } else if back {
                        Pedals { drive: -0.7, steer: -0.6 * *side, handbrake: false }
                    } else {
                        self.driver.at(pose, aim, 4.0, w.dt)
                    });
                }
                _ => self.round = None,
            }
        }
        // What stands there for good is no car and nobody (a gate may open yet): out of it backwards, and past it on the side that is open.
        let left = Vec2::new(ahead.y, -ahead.x);
        let free = |from: Vec2, way: Vec2| {
            // As wide as the car, and above every kerb.
            let from = Vec3::new(from.x, car.at.y + car.half.x + 0.3, from.y);
            w.game.solids.sweep(from, Vec3::new(way.x, 0.0, way.y), 12.0, car.half.x)
        };
        let against =
            feet.is_none() && !w.goal.text.contains("gates") && self.past.is_none() && pace > 1.5 && gap > 1.0 && pose.speed.abs() < 0.6;
        let against = against && free(pose.at, ahead) < car.half.z - car.half.x + 0.8;
        self.stands = if against { self.stands + w.dt } else { 0.0 };
        if self.stands > 1.5 {
            let room = |side: f32| free(pose.at - ahead * PAST_BACK, (ahead + left * side * 0.6).normalize_or_zero());
            let (l, r) = (room(1.0), room(-1.0));
            // Where both are open, on the side its way is on: between a lamp and the houses it only meets the lamp again.
            let nose = pose.at + ahead * car.half.z;
            let side = if (l - r).abs() < 1.0 { wheel::way_past(&self.driver.line, nose, ahead, to) } else { l - r };
            let side = if side < 0.0 { -1.0 } else { 1.0 };
            // At the same thing again: that side was no good, so the other one, and from further back.
            let again = self.went_past.filter(|p| p.0.distance(pose.at) < 5.0);
            let (side, room) = again.map_or((side, PAST_BACK), |p| (-p.1, PAST_BACK * 2.0));
            (self.stands, self.went_past) = (0.0, Some((pose.at, side)));
            self.past = Some(Past { from: pose.at, way: ahead, side, back: true, room, since: 0.0 });
            let where_to = if side > 0.0 { "left" } else { "right" };
            self.say(w.clock.seconds, format!("against something at {:.1}, back and past it on the {where_to}", pose.at));
        }
        if let Some(mut past) = self.past.take() {
            past.since += w.dt;
            if past.back && (pose.at.distance(past.from) > past.room || past.since > past.room + 0.5) {
                (past.back, past.since) = (false, 0.0);
            }
            if past.back {
                feet = Some(Pedals { drive: -0.7, steer: 0.0, handbrake: false });
                self.past = Some(past);
            } else if past.since < 6.0 && (pose.at - past.from).dot(past.way) < car.half.z {
                let out = Vec2::new(past.way.y, -past.way.x) * past.side;
                let aim = past.from + past.way * (car.half.z + 1.0) + out * (car.half.x * 2.0 + 0.9);
                feet = Some(if gap < 1.5 {
                    Pedals { drive: if pose.speed > 0.2 { -1.0 } else { 0.0 }, steer: 0.0, handbrake: pose.speed < 1.0 }
                } else {
                    self.driver.at(pose, aim, 4.0, w.dt)
                });
                self.past = Some(past);
            }
        }
        // Who takes themselves to be too far to one side steers to the other.
        let keep = self.passing.map_or(to_left + to_right, |p| -p.2);
        self.keep = keep;
        let aside = Pose { at: pose.at - Vec2::new(-ahead.y, ahead.x) * keep, ..pose };
        let pace = if keep.abs() > 0.4 && self.passing.is_none() { pace.min(9.0) } else { pace };
        let pace = if self.out_to.distance(to) < 1.0 { pace.min(wheel::OUT) } else { pace };
        let by_line = feet.is_none();
        let feet = feet.unwrap_or_else(|| self.driver.step(lean::points(car, aside), pace, gap, stop, w.dt));
        // Whoever reads the log of a play that was too slow wants to know what for.
        self.slow.0 = if asked > 2.0 && pose.speed.abs() < asked * 0.7 { self.slow.0 + w.dt } else { 0.0 };
        if self.slow.0 > 1.5 && w.clock.seconds - self.slow.1 > 5.0 {
            self.slow.1 = w.clock.seconds;
            let what = match (self.driver.held(), block) {
                _ if !by_line => "on its way round something or back".into(),
                (HeldBy::Gap, Some((_, true, _))) => format!("somebody on foot {gap:.1} m before it"),
                (HeldBy::Gap, Some((id, ..))) => format!("{gap:.1} m free behind {}", w.car_there(id)),
                (HeldBy::Bend, _) => "a bend".into(),
                (HeldBy::End, _) => "the end of its way".into(),
                _ if keep.abs() > 0.4 => format!("keeps {keep:.1} m to the right for what is parked there"),
                _ => "nothing, it gets up to speed".into(),
            };
            let red = if w.red_ahead(pose.at, ahead) { ", and the light ahead is red" } else { "" };
            self.say(w.clock.seconds, format!("slow at {:.0}, {:.1} of {asked:.0} m/s: {what}{red}", pose.at, pose.speed));
        }
        // Keys are down or up: what the pedals want in between becomes short presses. For the wheel of a car these are no good.
        self.steer = match w.game.vehicles.iter().find(|v| v.entity == car.id && car.leans.is_none()) {
            Some(v) => wheel::key(&mut self.owed, feet.steer, pose.speed, v.car.steer, w.dt),
            None => lean::steers(car, pose.speed, feet.steer).unwrap_or((self.steer + feet.steer).clamp(-1.0, 1.0)),
        };
        self.gas = (self.gas + feet.drive).clamp(-1.0, 1.0);
        // From a stand the key stays down: between short presses whoever rides a bike puts their feet on the ground.
        if feet.drive <= -0.5 && pose.speed.abs() < 0.6 {
            self.gas = -1.0;
        }
        if self.steer.abs() >= 0.5 {
            hands.keys.push(if self.steer > 0.0 { KeyCode::KeyA } else { KeyCode::KeyD });
            self.steer -= self.steer.signum();
        }
        if self.gas.abs() >= 0.5 {
            hands.keys.push(if self.gas > 0.0 { KeyCode::KeyW } else { KeyCode::KeyS });
            self.gas -= self.gas.signum();
        }
        if feet.handbrake {
            hands.keys.push(KeyCode::Space);
        }
        false
    }

    /// Whoever comes off a bike gets up and on it again, as a player does, up to three times in a step. True while they do.
    fn mounts(&mut self, w: &World, hands: &mut Hands) -> bool {
        if let Some(car) = w.car() {
            let (was, times) = self.ride.map_or((0.0, 0), |r| (r.1, r.2));
            // The bike itself may stand still a moment before its rider is off it.
            let speed = car.velocity.length().max(was - 8.0 * w.dt);
            self.ride = (car.half.x < 0.6).then_some((car.id, speed, times));
            self.off = false;
            return false;
        }
        let there = |id: Entity| w.cars.iter().any(|c| c.id == id);
        let Some((bike, speed, times)) = self.ride.filter(|r| w.me.health > 0.0 && self.setbacks == self.before && there(r.0)) else {
            self.off = false;
            return false;
        };
        // Who gets off by themselves has stopped before.
        if !self.off && speed > 2.5 && times < 3 {
            (self.off, self.ride) = (true, Some((bike, 0.0, times + 1)));
            let far = |c: &Wagon| c.at.distance(w.me.at);
            let by = w.cars.iter().filter(|c| c.id != bike && far(c) < 5.0).min_by(|a, b| far(a).total_cmp(&far(b)));
            self.say(w.clock.seconds, format!("came off the bike at {:.0}; {}", w.at(), w.hit(by.map(|c| c.id), w.me.at)));
        }
        if self.off {
            self.enter(w, hands, bike);
        }
        self.off
    }

    /// Walks to a car and gets in; true when inside.
    fn enter(&mut self, w: &World, hands: &mut Hands, car: Entity) -> bool {
        if w.me.seated.is_some_and(|s| s.car == car) {
            return true;
        }
        if w.me.seated.is_some() {
            self.leave(w, hands);
            return false;
        }
        let Some(c) = w.cars.iter().find(|c| c.id == car) else { return false };
        if w.game.reach == Some(car) {
            // A tap for a car that stands, held on for one that rolls.
            if c.velocity.length() > 0.8 || self.t % 0.8 < 0.2 {
                hands.keys.push(KeyCode::KeyF);
            }
            if c.velocity.length() > 0.8 {
                let to = flat(c.at);
                self.walk(w, hands, to, true, 0.5);
            }
        } else {
            let left = Vec2::new(c.yaw.cos(), -c.yaw.sin());
            // To the nearer door at first, then to the driver's own: something may stand before the one towards the pavement.
            let side = if self.t % 16.0 < 8.0 && left.dot(w.at() - flat(c.at)) < 0.0 { -1.0 } else { 1.0 };
            let door = flat(c.at) + left * side * (c.half.x + 0.75);
            let to = if w.at().distance(door) < 1.0 { flat(c.at) } else { door };
            self.walk(w, hands, to, true, 0.3);
        }
        false
    }

    fn leave(&mut self, w: &World, hands: &mut Hands) -> bool {
        let Some(car) = w.car() else { return true };
        if car.velocity.length() > 1.0 {
            hands.keys.push(KeyCode::Space);
            let ahead = Vec3::new(car.yaw.sin(), 0.0, car.yaw.cos());
            hands.keys.push(if car.velocity.dot(ahead) > 0.0 { KeyCode::KeyS } else { KeyCode::KeyW });
        } else if self.t % 1.0 < 0.15 {
            hands.keys.push(KeyCode::KeyF);
        }
        false
    }

    /// How far to the right of the line to a foe somebody stands who has nothing to do with it: Pruitt's people beside the transmitter,
    /// of whom one pellet makes five enemies.
    fn stands_by(w: &World, foe: &Man) -> Option<f32> {
        let way = flat(foe.at) - w.at();
        let (far, ahead) = (way.length(), way.normalize_or(Vec2::Y));
        let place = |p: &Man| {
            let off = flat(p.at) - w.at();
            (off.dot(ahead), off.dot(Vec2::new(-ahead.y, ahead.x)))
        };
        let ours = w.people.iter().filter(|p| p.role == Role::Criminal && !p.dead).map(place);
        let near = ours.filter(|(along, side)| (0.3..far + 8.0).contains(along) && side.abs() < 0.7 + along * 0.08);
        near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|p| p.1)
    }

    /// Aims at somebody and shoots; goes nearer when the line is not free. True when they are down for good.
    fn attack(&mut self, w: &World, hands: &mut Hands, who: Entity) -> bool {
        let Some(foe) = w.people.iter().find(|p| p.id == who).filter(|p| !p.dead) else { return true };
        if w.me.seated.is_some() {
            self.leave(w, hands);
            return false;
        }
        let chest = foe.at
            + Vec3::Y
                * if foe.seated.is_some() {
                    range::LAP
                } else if foe.act == Act::Limp {
                    0.3
                } else {
                    1.2
                };
        let far = w.me.at.distance(foe.at);
        if w.held.weapon == "bat" {
            // Up to them, and a blow whenever they are within reach.
            self.walk(w, hands, flat(foe.at), true, 0.9);
            // Whoever stands closer than an arm's length is hit without a look at their chest: the camera looks past them.
            if far < 1.9 && (self.look(w, hands, chest) < 0.5 || far < 0.8) && self.t % 0.3 < 0.1 {
                hands.buttons.push(MouseButton::Left);
            }
            return false;
        }
        // Whoever may run gets it from near by.
        let from = if foe.role == Role::Story { 9.0 } else { 22.0 };
        if far > from || !w.clear(chest) {
            self.walk(w, hands, flat(foe.at), true, 1.0);
            return false;
        }
        let off = self.look(w, hands, chest);
        if self.t % 5.0 < w.dt {
            let (now, on) = (w.clock.seconds, w.held.aiming);
            self.say(
                now,
                format!(
                    "at {:.0} on {:?} at {:.0}, {far:.0} m, off {off:.2}, aims {on}, rounds {}",
                    w.at(),
                    foe.role,
                    flat(foe.at),
                    w.held.loaded
                ),
            );
        }
        hands.buttons.push(MouseButton::Right);
        if w.goal.text.contains("transmitter")
            && let Some(side) = Play::stands_by(w, foe)
        {
            // A step aside until the line is free, and past them when there is no room for it.
            if self.t % 6.0 < 4.0 {
                hands.keys.push(if side > 0.0 { KeyCode::KeyA } else { KeyCode::KeyD });
            } else {
                self.walk(w, hands, flat(foe.at), true, 1.0);
            }
            return false;
        }
        if off < 0.02 + 0.25 / far.max(1.0) && w.held.aiming && (w.held.weapon == "smg" || self.t % 0.3 < 0.1) {
            hands.buttons.push(MouseButton::Left);
        }
        false
    }

    fn nearest(&self, w: &World, kind: &str) -> Option<Entity> {
        let good = |c: &&Wagon| {
            let free = c.vehicle.seats.iter().all(Option::is_none);
            let normal =
                c.vehicle.shape > 0.3 && !c.lies && !self.shut_out.contains(&c.id) && (c.half.x > 0.6 || kind.starts_with("tallow_"));
            normal
                && match kind {
                    "parked" => {
                        free && !oc_air::spec::IDS.contains(&c.vehicle.model.as_str())
                            && c.velocity.length() < 0.2
                            // What another player's machine keeps is moved from there, standing or not.
                            && (c.motion != Motion::Guided || c.afar)
                            && c.vehicle.keeper != Keeper::Police
                    }
                    "driven" => (!free || c.motion == Motion::Guided) && c.vehicle.keeper == Keeper::Civilian,
                    "police" => c.vehicle.keeper == Keeper::Police,
                    model => c.vehicle.model == model,
                }
        };
        // A slow one is easier to catch, and for one of our own nobody calls the police.
        let cost = |c: &Wagon| c.at.distance(w.me.at) + c.velocity.length() * 6.0 + if c.ours { 0.0 } else { 60.0 };
        w.cars.iter().filter(good).min_by(|a, b| cost(a).total_cmp(&cost(b))).map(|c| c.id)
    }

    /// Does what the goal line and the map ask for.
    fn follow(&mut self, w: &World, hands: &mut Hands) {
        let text = w.goal.text.as_str();
        // Whoever is left behind catches up.
        if text.starts_with("Too far from") {
            if w.me.seated.is_some() {
                hands.keys.push(KeyCode::Space);
            }
            return;
        }
        let of = |icon: BlipIcon| -> Option<Vec2> {
            let ours = w.blips.0.iter().filter(|(k, b)| k.starts_with("missions/goal") && b.icon == icon).map(|(_, b)| flat(b.at));
            ours.min_by(|a, b| a.distance(w.at()).total_cmp(&b.distance(w.at())))
        };
        let (place, car, enemy) = (of(BlipIcon::Goal), of(BlipIcon::Car), of(BlipIcon::Enemy));
        let says = |words: &[&str]| words.iter().any(|x| text.contains(x));
        self.part += w.dt;
        if let Some(car) = car {
            let there = w.cars.iter().min_by(|a, b| flat(a.at).distance(car).total_cmp(&flat(b.at).distance(car))).map(|c| c.id);
            if let Some(c) = there {
                if w.at().distance(car) > 90.0 {
                    self.travel(w, hands, car, 14.0);
                } else {
                    self.enter(w, hands, c);
                }
            }
            return;
        }
        if let Some(foe) = enemy
            && !says(&["distance", "on you", "hake off"])
        {
            if says(&["Catch", "Stay on"]) {
                if w.me.seated.is_some() || says(&["Stay on"]) {
                    self.travel(w, hands, foe, 22.0);
                } else {
                    self.walk(w, hands, foe, true, 0.5);
                }
                return;
            }
            let who = w.people.iter().filter(|p| !p.dead && p.role == Role::Story);
            let who = who.min_by(|a, b| flat(a.at).distance(foe).total_cmp(&flat(b.at).distance(foe))).map(|p| p.id);
            if self.t % 4.0 < w.dt {
                let them = w.people.iter().find(|p| Some(p.id) == who);
                self.say(w.clock.seconds, format!("foe at {foe:.0}: {:?}", them.map(|p| (flat(p.at).round(), p.act, p.health))));
            }
            // Beside whom it keeps from harm there, until somebody comes as near as they shoot from, and then at them: who goes back
            // and forth between the two hits nobody.
            if let Some(mark) = place.filter(|_| says(&["transmitter"])) {
                let them = w.people.iter().find(|p| Some(p.id) == who);
                if them.is_none_or(|p| flat(p.at).distance(mark) > 24.0) {
                    if self.walk(w, hands, mark, true, 2.5)
                        && let Some(them) = them
                    {
                        self.look(w, hands, them.at + Vec3::Y * 1.2);
                    }
                    return;
                }
            }
            match who {
                Some(who) if w.at().distance(foe) < 55.0 => _ = self.attack(w, hands, who),
                _ => self.travel(w, hands, foe, 16.0),
            }
            return;
        }
        if let Some(to) = place {
            if says(&["line up"]) && self.skip && w.me.seated.is_some() {
                // On the mark at once, one way round or the other.
                if self.part > 2.0
                    && let Some(lane) = self.map.as_ref().and_then(|m| m.nearest_lane(to, None))
                {
                    self.flips += 1;
                    self.part = 0.0;
                    let half = if self.flips.is_multiple_of(2) { std::f32::consts::PI } else { 0.0 };
                    self.jump = Some((to, lane.way.x.atan2(lane.way.y) + half));
                }
                hands.keys.push(KeyCode::Space);
                return;
            }
            // Before somebody who talks one stands still, or pushes them down the street.
            let talks = |p: &Man| p.role == Role::Story && !p.dead && flat(p.at).distance(to) < 0.5;
            if w.me.seated.is_none() && !says(&["Follow"]) && w.at().distance(to) < 1.4 && w.people.iter().any(talks) {
                return;
            }
            // Whom to follow walks slowly.
            if says(&["Follow"]) {
                self.walk(w, hands, to, false, 3.0);
            } else {
                self.travel(w, hands, to, if says(&["Survey", "gate", "Gate", "place", "wheels"]) { 24.0 } else { 14.0 });
            }
            return;
        }
        if w.wanted.stars > 0
            && let Some(map) = &self.map
        {
            // Nothing on the map but the police: away from here.
            let n = (w.clock.seconds / 40.0) as usize * 37 % map.lanes.len();
            let to = map.lanes[n].line[0];
            self.travel(w, hands, to, 20.0);
        }
    }

    /// By car when it is far, on foot when it is near.
    fn travel(&mut self, w: &World, hands: &mut Hands, to: Vec2, pace: f32) {
        let far = w.at().distance(to);
        if self.t % 10.0 < w.dt {
            let speed = w.car().map_or(0.0, |c| c.velocity.length());
            self.say(w.clock.seconds, format!("at {:.0} to {:.0}, {speed:.0} m/s, waits {:.0}", w.at(), to, self.behind));
        }
        let gates = w.goal.text.contains("gates");
        if self.skip && gates && far > 16.0 && self.jump.is_none() && w.me.seated.is_some() {
            // Traffic comes through the race: on to the gate, the way the street goes.
            let way = (to - w.at()).normalize_or(Vec2::Y);
            let way = if way.x.abs() > way.y.abs() { Vec2::new(way.x.signum(), 0.0) } else { Vec2::new(0.0, way.y.signum()) };
            self.jump = Some((to - way * 12.0, way.x.atan2(way.y)));
            self.driver = Driver::default();
            return;
        }
        if self.skip
            && !gates
            && far > 60.0
            && self.jump.is_none()
            && w.me.seated.is_some_and(|s| s.seat == 0)
            && let Some(lane) = self.map.as_ref().and_then(|m| m.nearest_lane(to, None))
        {
            // From behind, along the lane, where no other car stands.
            let spots = [30.0, 38.0, 46.0, 22.0].map(|back| lane.at - lane.way * back);
            let stands = |p: Vec2, c: &Wagon| {
                let d = flat(c.at) - p;
                d.dot(lane.way).abs() < 8.0 && d.dot(lane.way.perp()).abs() < 2.4
            };
            let free = spots.into_iter().find(|p| !w.cars.iter().any(|c| stands(*p, c)));
            self.jump = free.map(|p| (p, lane.way.x.atan2(lane.way.y)));
            self.driver = Driver::default();
            if self.jump.is_some() {
                return;
            }
        }
        if w.me.seated.is_some_and(|s| s.seat == 0) {
            // A gate is driven through, not to.
            let to = if gates { to + (to - w.at()).normalize_or_zero() * 25.0 } else { to };
            // The street may end further from the place than a car can stand.
            let ends = far < 110.0 && self.driver.line.last().is_some_and(|end| end.distance(w.at()) < 5.0);
            let ends = ends && !gates && w.car().is_some_and(|c| c.velocity.length() < 0.5);
            if self.drive(w, hands, to, pace, !gates) || ends {
                self.quiet += w.dt;
                if self.quiet > 4.0 {
                    // It stands as near as it can, and nothing happens: the rest on foot.
                    self.leave(w, hands);
                }
            } else {
                self.quiet = 0.0;
            }
            return;
        }
        let parked =
            self.target.filter(|t| w.cars.iter().any(|c| c.id == *t && c.vehicle.shape > 0.3)).or_else(|| self.nearest(w, "parked"));
        if far > 110.0
            && let Some(car) = parked
        {
            if self.target != Some(car) {
                (self.target, self.part) = (Some(car), 0.0);
            }
            if self.part > 40.0 {
                self.shut_out.insert(car);
                self.target = None;
            }
            self.enter(w, hands, car);
            return;
        }
        self.quiet = 0.0;
        self.walk(w, hands, to, true, 0.4);
    }

    fn status(&self, w: &World, cash: i64, dirty: i64) {
        let car = w.car().map_or("on foot".into(), |c| {
            format!(
                "in {} seat {} at {:.0} m/s shape {:.2}",
                c.vehicle.model,
                w.me.seated.map_or(9, |s| s.seat),
                c.velocity.length(),
                c.vehicle.shape
            )
        });
        let count = |role: Role, dead: bool| w.people.iter().filter(|p| p.role == role && p.dead == dead).count();
        // The cars within 40 m of the player, and how many of them stand still: a red light holds the cross traffic so.
        let near = w.cars.iter().filter(|c| c.at.distance(w.me.at) < 40.0);
        let (near_cars, still_cars) = near.fold((0, 0), |(n, s), c| (n + 1, s + usize::from(c.velocity.length() < 0.5)));
        self.say(
            w.clock.seconds,
            format!(
                "STATE day {} {:.1} h at {:.0} {:.0}, {:.1} up, {car}, act {:?}, health {:.0}, ${cash}, dirty ${dirty}, stars {} cooling {:.2}, holds '{}' {}/{}, near cars {near_cars} still {still_cars}, officers {} ({} dead here; {} seen, {} of them died; {} police cars seen), people {}, cars {}, goal '{}', menu '{}' '{}', prompt '{}'",
                w.clock.day,
                w.clock.hour,
                w.me.at.x,
                w.me.at.z,
                w.me.at.y,
                w.me.act,
                w.me.health,
                w.wanted.stars,
                w.wanted.cooling,
                w.held.weapon,
                w.held.loaded,
                w.held.spare,
                count(Role::Officer, false),
                count(Role::Officer, true),
                self.officers.len(),
                self.officers.values().filter(|d| **d).count(),
                self.units.len(),
                w.people.len(),
                w.cars.len(),
                w.goal.text,
                w.menu.owner,
                w.menu.title,
                w.prompt.line()
            ),
        );
        if !w.menu.owner.is_empty() {
            for (i, r) in w.menu.rows.iter().enumerate() {
                println!(
                    "          {} {}{} | {}",
                    if i == w.menu.chosen { '>' } else { ' ' },
                    if r.greyed { "- " } else { "" },
                    r.text,
                    r.right
                );
            }
            println!("          {}", w.menu.note);
        }
    }
}

fn key(name: &str) -> Option<KeyCode> {
    use KeyCode::*;
    let one = [
        (KeyA, "a"),
        (KeyB, "b"),
        (KeyC, "c"),
        (KeyD, "d"),
        (KeyE, "e"),
        (KeyF, "f"),
        (KeyG, "g"),
        (KeyH, "h"),
        (KeyJ, "j"),
        (KeyL, "l"),
        (KeyM, "m"),
        (KeyN, "n"),
        (KeyP, "p"),
        (KeyQ, "q"),
        (KeyR, "r"),
        (KeyS, "s"),
        (KeyT, "t"),
        (KeyU, "u"),
        (KeyV, "v"),
        (KeyW, "w"),
        (KeyX, "x"),
        (KeyZ, "z"),
        (Digit1, "1"),
        (Digit2, "2"),
        (Digit3, "3"),
        (Digit4, "4"),
        (Digit5, "5"),
        (Digit6, "6"),
        (Digit7, "7"),
        (Digit8, "8"),
        (Digit9, "9"),
        (Comma, "comma"),
        (Period, "period"),
        (Escape, "escape"),
        (Enter, "enter"),
        (Space, "space"),
        (ShiftLeft, "shift"),
        (Backspace, "backspace"),
        (Tab, "tab"),
        (Delete, "delete"),
        (ArrowUp, "up"),
        (ArrowDown, "down"),
        (ArrowLeft, "left"),
        (ArrowRight, "right"),
        (F5, "f5"),
        (F9, "f9"),
    ];
    one.iter().find(|k| k.1 == name).map(|k| k.0)
}
/// `south`, `lb`, `up`: a button of a pad.
fn pad_button(name: &str) -> Option<&'static str> {
    oc_hud::devices::PAD.iter().map(|b| b.1).find(|b| b.strip_prefix("Pad.").is_some_and(|b| b.eq_ignore_ascii_case(name)))
}
fn role(name: &str) -> Role {
    match name {
        "officer" => Role::Officer,
        "criminal" => Role::Criminal,
        "story" => Role::Story,
        "shopkeeper" => Role::Shopkeeper,
        "medic" => Role::Medic,
        "firefighter" => Role::Firefighter,
        _ => Role::Civilian,
    }
}

/// The world the way the keys' owner sees it.
type Machine = (
    Entity,
    &'static Body,
    &'static Vehicle,
    Option<&'static Motion>,
    &'static Owner,
    Has<oc_bodywork::wants::Lying>,
    Option<&'static Bike>,
);

#[derive(SystemParam)]
struct Look<'w, 's> {
    game: Option<ResMut<'w, Game>>,
    loader: Option<Res<'w, Loader>>,
    doors: Option<Res<'w, crate::join::doors::Doors>>,
    residents: Option<Res<'w, crate::lives::Shared>>,
    built: Option<ResMut<'w, oc_build::plugin::Yard>>,
    clearing: Option<ResMut<'w, oc_build::plugin::Clearing>>,
    sitting: Option<Res<'w, crate::join::sitting::Sitting>>,
    partner: Option<Res<'w, crate::join::partner::Partner>>,
    shaders: Option<Res<'w, crate::warm::Shaders>>,
    town: Option<Res<'w, Town>>,
    clock: Res<'w, Clock>,
    sounding: Option<Res<'w, oc_sound::wants::Sounding>>,
    view: Res<'w, View>,
    walkers: Option<Res<'w, oc_citylife::plugin::WalkerCount>>,
    christmas: Option<Res<'w, crate::systems::ChristmasCount>>,
    held: Res<'w, Held>,
    menu: Res<'w, Menu>,
    goal: Res<'w, Goal>,
    hacks: Option<Res<'w, oc_hacking::plugin::Hacks>>,
    robs: Option<Res<'w, crate::join::rob::Robberies>>,
    last_stop: Option<Res<'w, crate::hacking::LastStop>>,
    prompt: Res<'w, Prompt>,
    blips: Res<'w, Blips>,
    lights: Res<'w, Signals>,
    wanted: Res<'w, Wanted>,
    wallet: Res<'w, Wallet>,
    crew: Query<'w, 's, (&'static oc_build::plugin::Hand, &'static Transform, Option<&'static ViewVisibility>)>,
    people: Query<
        'w,
        's,
        (
            Entity,
            &'static Body,
            &'static Person,
            &'static Act,
            Option<&'static Seated>,
            Has<Dead>,
            Option<&'static mut Health>,
            Has<Player>,
        ),
    >,
    cars: Query<'w, 's, Machine, Without<Person>>,
    ships: Query<'w, 's, &'static Body, (With<oc_army::wants::Gunship>, Without<Person>)>,
    soldiers: Query<'w, 's, &'static Body, (With<oc_army::wants::Soldier>, Without<Dead>, Without<Seated>)>,
    /// Officers behind the open door of their car.
    covered: Query<'w, 's, &'static Body, (With<oc_police::wants::AtDoor>, Without<Dead>, Without<Seated>)>,
    hounds: Query<'w, 's, &'static Body, With<oc_police::wants::Dog>>,
    /// Couriers of the laundry, with their bags; and the strangers who take bags off the ground (for `watch`).
    carriers: Query<'w, 's, Entity, With<oc_figures::figure::Duffel>>,
    thieves: Query<'w, 's, Entity, With<crate::join::laundry_bag::Snatcher>>,
    /// The laundry's bags on the ground or in hand (for `watch victim`).
    bags: Query<'w, 's, &'static Transform, With<crate::join::laundry_bag::LaundryBag>>,
    /// The officers of a laundry raid.
    raiders: Query<'w, 's, Entity, With<crate::join::laundry_runs::RaidOfficer>>,
    /// The stage of the raid on the road now (for `until raid:<stage>`). The runs are only there where `early()` is.
    raid: Option<Res<'w, crate::join::laundry_runs::Runs>>,
    army: Res<'w, oc_army::wants::ArmyFront>,
    zoo: Res<'w, oc_animals::plugin::Zoo>,
    kennel: Res<'w, oc_animals::kennel::Kennel>,
    gators: Res<'w, oc_gators::plugin::Gators>,
    yard: Res<'w, oc_farm::plugin::Yard>,
    birds: Res<'w, oc_birds::plugin::Birds>,
    sealife: Res<'w, oc_sealife::plugin::Sealife>,
    fun: Res<'w, oc_leisure::wants::Playing>,
    grounds: Res<'w, oc_zoo::plugin::Grounds>,
    folk: prowl::Folk<'w, 's>,
    tale: story::Tale<'w, 's>,
    desk: custody::Desk<'w, 's>,
    phone: Option<ResMut<'w, oc_missions::plugin::Desk>>,
    showing: Res<'w, Showing>,
    /// The other players' figures, and every vehicle with whose it is.
    friends: Query<
        'w,
        's,
        (&'static Body, Option<&'static Seated>, Option<&'static oc_figures::wants::Wears>),
        (With<oc_net::puppets::FriendName>, Without<Player>),
    >,
    owned: Query<'w, 's, (&'static Body, &'static Owner), With<Vehicle>>,
    /// Whose everybody is, for the head count.
    whose: Query<'w, 's, (&'static Owner, Has<Dead>), With<Person>>,
    side: Res<'w, oc_net::seam::Side>,
    party: Res<'w, oc_net::seam::Friends>,
    rewatch: Res<'w, oc_rewatch::wants::Showing>,
    tape: Res<'w, oc_rewatch::wants::Taken>,
    films_off: ResMut<'w, FilmsOff>,
    feral: ResMut<'w, oc_wildlife::plugin::Wildlife>,
    card: Option<ResMut<'w, card::Card>>,
    eyes: pad::Eyes<'w, 's>,
    stock: stock::Stock<'w>,
}

#[derive(SystemParam)]
struct Send<'w> {
    keys: MessageWriter<'w, KeyboardInput>,
    buttons: MessageWriter<'w, MouseButtonInput>,
    mouse: MessageWriter<'w, MouseMotion>,
    wheel: MessageWriter<'w, MouseWheel>,
    exit: MessageWriter<'w, AppExit>,
    sky: MessageWriter<'w, SkyOrder>,
    give: MessageWriter<'w, GiveWeapon>,
    pay: MessageWriter<'w, Pay>,
    dirty: MessageWriter<'w, Dirty>,
    heat: MessageWriter<'w, Heat>,
    stars: MessageWriter<'w, oc_police::wants::SetStars>,
    calm: MessageWriter<'w, oc_police::wants::ClearStars>,
    hurt: MessageWriter<'w, Hurt>,
    alarm: MessageWriter<'w, Alarm>,
    shove: MessageWriter<'w, oc_vehicles::wants::Shove>,
    teleport: MessageWriter<'w, Teleport>,
    person: MessageWriter<'w, MakePerson>,
    car: MessageWriter<'w, MakeCar>,
    get_in: MessageWriter<'w, GetIn>,
    gates: MessageWriter<'w, oc_zoo::wants::OpenGates>,
    roll: MessageWriter<'w, Roll>,
    seek: MessageWriter<'w, Seek>,
    stills: MessageWriter<'w, Stills>,
    live_film: MessageWriter<'w, LiveFilmOrder>,
    new_game: MessageWriter<'w, NewGame>,
    party: MessageWriter<'w, oc_hud::party::PartyOrder>,
    plug: pad::Plug<'w>,
}

/// Whether the house on Cellar Street is committed: the plot has no job left and its build has a shell.
fn cellar_built(yard: &oc_build::plugin::Yard) -> bool {
    let Some(p) = oc_build::plots::PLOTS.iter().find(|p| p.id == "cellar-street") else { return false };
    yard.save.remaining(p).is_none() && yard.save.build(p).shell.is_some()
}

/// Where `plot NAME` puts the player: the named place of the plot that is being built, on the floor of its storey, facing the farthest
/// wall of the room. The names of the places are printed, so that a script that asks for a name the plot does not have says so.
fn plot_place(yard: &oc_build::plugin::Yard, town: &Town, name: &str) -> Result<(Vec3, f32), String> {
    let plot = oc_build::plots::PLOTS.iter().find(|p| yard.save.owned(p)).ok_or_else(|| "plot: nobody owns a plot".to_string())?;
    let shape = oc_build::shape::shape(plot, &yard.save.build(plot));
    let names: Vec<&str> = shape.places.iter().map(|p| p.name.as_str()).collect();
    println!("play: plot {} places: {}", plot.name, names.join(", "));
    let place = shape.place(name).ok_or_else(|| format!("plot: no place '{name}' on {}", plot.name))?;
    let at = plot.at(place.u, place.v);
    let floor = place.storey as f32 * oc_build::shape::STOREY;
    // Looks along the way that is free for the longest run before a wall, and only where a wall is hit within 10 m.
    let eye = Vec3::new(at.x, floor + 1.2, at.y);
    let yaw = (0..4)
        .map(|k| k as f32 * std::f32::consts::FRAC_PI_2)
        .filter_map(|yaw| {
            let dir = Vec3::new(yaw.sin(), 0.0, yaw.cos());
            let free = town.solids.sweep(eye, dir, 10.0, 0.0);
            (free < 9.9).then_some((free, yaw))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(0.0, |(_, yaw)| yaw);
    // A place called `stairs` is set to face along the plot's own +v, which is the way the stairs climb.
    let yaw = if name.starts_with("stairs") {
        let d = plot.at(place.u, place.v + 1.0) - plot.at(place.u, place.v);
        d.x.atan2(d.y)
    } else {
        yaw
    };
    // A table's place is seen from a free point 2 to 3.5 m from the table, with nothing between, looking at its middle.
    if name.starts_with("table") || name.starts_with("dining") {
        use oc_build::shape::{Fit, Tag};
        let tops =
            shape.pieces.iter().filter(|p| matches!(p.tag, Tag::Fitting(Fit::Table))).map(|p| oc_build::frame::placed(plot, &p.part));
        let anchor = tops.filter(|b| b.centre[1] > floor + 0.5 && b.centre[1] < floor + 1.0).min_by(|a, b| {
            let da = Vec2::new(a.centre[0], a.centre[2]).distance_squared(at);
            let db = Vec2::new(b.centre[0], b.centre[2]).distance_squared(at);
            da.total_cmp(&db)
        });
        if let Some(anchor) = anchor {
            let middle = Vec3::new(anchor.centre[0], floor + 0.72, anchor.centre[2]);
            let eye_at = |feet: Vec2| Vec3::new(feet.x, floor + 1.2, feet.y);
            // Rooms are a few metres across, so the nearer points are tried when no point 2 to 3.5 m away lies in the room.
            for radius in [2.5f32, 2.0, 3.0, 3.5, 1.5, 1.2] {
                for step in 0..24 {
                    let angle = step as f32 * std::f32::consts::PI / 12.0;
                    let feet = Vec2::new(middle.x + radius * angle.sin(), middle.z + radius * angle.cos());
                    let eye = eye_at(feet);
                    let to = Vec3::new(middle.x - eye.x, 0.0, middle.z - eye.z);
                    let dist = to.length();
                    let dir = to / dist;
                    let in_room = shape.spaces.iter().any(|sp| {
                        sp.storey == place.storey && feet.x >= sp.low.x && feet.x <= sp.high.x && feet.y >= sp.low.y && feet.y <= sp.high.y
                    });
                    let clear = town.solids.sweep(eye, dir, dist - 0.4, 0.0) >= dist - 0.4 - 0.01;
                    if in_room && clear {
                        let yaw = dir.x.atan2(dir.z);
                        return Ok((Vec3::new(feet.x, floor + 0.5, feet.y), yaw));
                    }
                }
            }
        }
    }
    Ok((Vec3::new(at.x, floor + 0.5, at.y), yaw))
}

fn act(
    mut play: ResMut<Play>,
    mut look: Look,
    (mut send, mut shelf): (Send, range::Shelf),
    mut commands: Commands,
    output: Option<Res<Output>>,
    (mut title, mut hands_off, mut unseen): (ResMut<AtTitle>, ResMut<oc_police::wants::HandsOff>, ResMut<oc_police::wants::Unseen>),
    (mut pace, mut time): (ResMut<Pace>, ResMut<TimeUpdateStrategy>),
    mut laps: (Res<Laps>, Res<Drawing>, Option<ResMut<Timetable>>),
    (mut meter, mut point): (ResMut<Meter>, ResMut<PointAt>),
    (mut mate, mut watched): (Local<coop::Mate>, Local<coop::Watch>),
) {
    let play = &mut *play;
    if play.done {
        return;
    }
    let late = play.started.elapsed().as_secs_f32() > play.limit;
    let (Some(game), Some(loader)) = (look.game.as_deref_mut(), look.loader.as_deref()) else { return };
    if late || loader.error.is_some() {
        if !play.timed_out {
            play.timed_out = true;
            println!("play: stopped at '{}' ({:?})", play.steps.front().map_or("", String::as_str), loader.error);
            play.failed.push("out of time".into());
            // One picture of the moment it ran out, so a failed play still shows where everybody was.
            if let Some(image) = output.as_ref().and_then(|o| o.image.clone()) {
                play.pending.fetch_add(1, Ordering::SeqCst);
                let (path, pending) = (play.dir.join("out-of-time.png"), play.pending.clone());
                commands.spawn(Screenshot::image(image)).observe(move |shot: On<ScreenshotCaptured>| {
                    smoke::save_apart(&shot.image, path.clone(), pending.clone(), |written| {
                        if let Err(e) = written {
                            println!("play: {e}");
                        }
                    });
                });
            }
        }
        // The picture is written before the play ends, so the report is never without it.
        if play.pending.load(Ordering::SeqCst) == 0 {
            finish(play, &mut send);
        }
        return;
    }
    let Some(town) = look.town.as_deref().filter(|_| game.ready) else { return };
    play.settled += 1;
    if play.settled < 45 {
        return;
    }
    if play.map.is_none() {
        play.map = Map::read(&town.folder).map_err(|e| println!("play: {e}")).ok();
    }
    let mut me = None;
    let mut velocity = Vec3::ZERO;
    let mut people = Vec::new();
    for (id, body, person, act, seated, dead, health, player) in &look.people {
        let man = Man {
            id,
            at: body.at,
            role: person.role,
            yaw: body.yaw,
            act: *act,
            seated: seated.copied(),
            dead,
            health: health.map_or(0.0, |h| h.now),
            seed: person.seed,
        };
        if player {
            (me, velocity) = (Some(man), body.velocity);
        } else {
            people.push(man);
        }
    }
    let Some(me) = me else { return };
    let cars: Vec<Wagon> = look
        .cars
        .iter()
        .map(|(id, b, v, m, o, lies, bike)| Wagon {
            id,
            at: b.at,
            yaw: b.yaw,
            half: b.half,
            velocity: b.velocity,
            vehicle: v.clone(),
            // Aircraft have none.
            motion: m.copied().unwrap_or_default(),
            ours: o.0 == crate::core::CORE || v.keeper == Keeper::Player,
            told: o.0 == oc_missions::plugin::MISSIONS,
            sent: o.0 == oc_rescue::plugin::RESCUE,
            afar: o.0 == AFAR,
            lies,
            leans: bike.map(|b| lean::Leans { asked: b.asked(), has: b.lean }),
        })
        .collect();
    let me_id = me.id;
    let ships: Vec<Body> = look.ships.iter().copied().collect();

    // What changed since the last frame.
    let now = look.clock.seconds;
    for p in people.iter().filter(|p| p.role == Role::Officer) {
        *play.officers.entry(p.id).or_default() |= p.dead;
    }
    play.units.extend(cars.iter().filter(|c| c.vehicle.keeper == Keeper::Police).map(|c| c.id));
    if look.wanted.stars != play.stars {
        play.say(now, format!("STARS {} -> {}", play.stars, look.wanted.stars));
        play.stars = look.wanted.stars;
    }
    if look.goal.text != play.goal && !look.goal.text.contains(" on you - ") {
        play.goal.clone_from(&look.goal.text);
        play.say(now, format!("GOAL '{}' {:?}", play.goal, look.goal.seconds_left));
    }
    if look.showing.on != !play.film.is_empty() {
        let film = if look.showing.on { look.showing.id.clone() } else { String::new() };
        let text = if film.is_empty() { format!("FILM {} over at {:.1} s", play.film, play.film_at) } else { format!("FILM {film}") };
        play.say(now, text);
        play.film = film;
    }
    if look.showing.on {
        play.film_at = look.showing.t;
    }
    let line = look.prompt.line();
    let keys = std::mem::take(&mut play.keys);
    let told = play.answers.watch(&keys, &line, now);
    play.keys = keys;
    if let Some(told) = told {
        play.say(now, told);
    }
    if line != play.text {
        play.text = line;
        if !play.text.is_empty() {
            play.say(now, format!("prompt '{}'", play.text));
        }
    }
    if (me.health - play.health).abs() > 4.0 {
        play.say(now, format!("health {:.0}", me.health));
        play.health = me.health;
    }

    if let Some((every, next)) = &mut play.stock
        && now >= *next
    {
        *next += *every;
        play.say(now, look.stock.tell("by the clock"));
    }

    play.prowl.watch(&mut look.folk, me.at, now);
    play.range.watch(&people);
    play.watch_motion(&people, flat(me.at), now, look.residents.as_deref().map(|s| &*s.0));
    play.told.watch(&mut look.tale, &look.goal, now);
    play.told.air(&mut look.tale, me.at, look.wanted.stars, now);

    if play.told.over(&play.chapter.0) == Some(false) {
        play.again(now);
    }
    let Some(line) = play.steps.front().cloned() else {
        play.turn_page(now, "");
        if play.pending.load(Ordering::SeqCst) == 0 {
            finish(play, &mut send);
        }
        return;
    };
    if let Some(table) = laps.2.as_mut().filter(|_| play.counts) {
        table.close(now, true);
        play.clock_of_costs.look();
    }
    let words: Vec<&str> = line.split_whitespace().collect();
    let number = |i: usize, otherwise: f32| words.get(i).and_then(|w| w.parse::<f32>().ok()).unwrap_or(otherwise);
    let word = |i: usize| words.get(i).copied().unwrap_or("");
    let first = std::mem::take(&mut play.first);
    if first {
        play.say(now, format!("> {line}"));
        (play.part, play.quiet, play.target, play.line, play.before) = (0.0, 0.0, None, Vec::new(), play.setbacks);
        play.driver = Driver::default();
        (play.ride, play.off) = (None, false);
        play.since = now;
    }
    let dt = play.step;
    play.t += dt;
    let t = play.t;
    if play.guard
        && let Ok((.., Some(mut health), _)) = look.people.get_mut(me_id)
    {
        health.now = health.full;
    }
    let seated = me.seated;
    let w = World {
        game,
        clock: *look.clock,
        view: *look.view,
        held: &look.held,
        menu: &look.menu,
        goal: &look.goal,
        prompt: &look.prompt,
        blips: &look.blips,
        lights: &look.lights,
        wanted: *look.wanted,
        me,
        velocity,
        people,
        cars,
        dt,
    };
    let mine = match *look.side {
        oc_net::seam::Side::Guest(n) => n,
        _ => 0,
    };
    let players: Vec<Vec3> = std::iter::once(w.me.at).chain(look.party.0.iter().filter(|f| f.number != mine).map(|f| f.at)).collect();
    watched.follow(
        |e| w.people.iter().find(|p| p.id == e).map(|p| p.at).or_else(|| w.cars.iter().find(|c| c.id == e).map(|c| c.at)),
        &players,
    );
    let tailed = watched.tail.car.and_then(|car| w.cars.iter().find(|c| c.id == car));
    watched.tail.frame(tailed.map(|c| (c.at, c.velocity.length())), w.dt);
    play.told.eyes(&w);
    if let Some((other, at)) = play.crash.take() {
        let hit = w.hit(other, at);
        play.say(now, hit);
    }
    let mut hands = Hands::default();
    for name in &play.grip {
        match name.as_str() {
            "aim" => hands.buttons.push(MouseButton::Right),
            "fire" => hands.buttons.push(MouseButton::Left),
            name => hands.keys.extend(key(name)),
        }
    }
    // `Some(false)` is a step that did not work.
    let mut done: Option<bool> = None;
    let mut place = None;
    // A `plot` step looks this way once the world is let go.
    let mut aim: Option<f32> = None;
    let to = Vec2::new(number(1, 0.0), number(2, 0.0));
    let tipped = play.tipped;
    // `stopped` is the car a car stop landed on (the one `hazards` watches), whoever is at its wheel.
    let stopped = look.last_stop.as_ref().and_then(|l| l.0);
    let named = |c: &Wagon, name: &str| match name {
        "tipped" => tipped == Some(c.id),
        "stopped" => stopped == Some(c.id),
        _ => c.is(name),
    };
    let drives = matches!(word(0), "drive" | "taxi" | "tail" | "trail" | "laps" | "onto" | "hop");
    let mounts = drives && play.mounts(&w, &mut hands);
    match word(0) {
        // For as long as a drive may take.
        _ if mounts => done = (t > 300.0).then_some(false),
        "" | "#" => done = Some(true),
        "wait" => done = (t >= number(1, 1.0)).then_some(true),
        "log" => done = Some(true),
        // The steps are through and the mission is still on: something in it went by, so it is played again too.
        "chapter"
            if first
                && play.chapter.2 < TRIES
                && play.told.over(&play.chapter.0).is_none()
                && play.chapter.1.len() > 1
                && !play.expects_loss() =>
        {
            play.again(w.clock.seconds);
            play.steps.push_front("wait 0".into());
            done = Some(true);
        }
        "chapter" => {
            play.turn_page(w.clock.seconds, word(1));
            done = Some(true);
        }
        "police" => {
            // Where the patrol cars are, every four seconds.
            if t % 4.0 < dt {
                let mut all: Vec<_> = w.cars.iter().filter(|c| c.vehicle.keeper == Keeper::Police).collect();
                all.sort_by(|a, b| a.at.distance(w.me.at).total_cmp(&b.at.distance(w.me.at)));
                let crew = |c: &Wagon| c.vehicle.seats.iter().flatten().count();
                let far = |at: Vec3| at.distance(w.me.at);
                let list: Vec<String> = all
                    .iter()
                    .take(6)
                    .map(|c| format!("{:.0} {:.0} m {:.0} m/s crew {} ", flat(c.at), far(c.at), c.velocity.length(), crew(c)))
                    .collect();
                let foot = w.people.iter().filter(|p| p.role == Role::Officer && p.seated.is_none() && !p.dead);
                let mut foot: Vec<(f32, String)> = foot.map(|p| (far(p.at), format!("{:.1}", flat(p.at)))).collect();
                foot.sort_by(|a, b| a.0.total_cmp(&b.0));
                let near = foot.first().map_or(999.0, |f| f.0);
                let foot: Vec<String> = foot.into_iter().take(8).map(|f| f.1).collect();
                play.say(w.clock.seconds, format!("police {list:?}, on foot nearest {near:.0} m, at {foot:?}"));
            }
            done = (t > number(1, 30.0)).then_some(true);
        }
        "state" => {
            play.status(&w, look.wallet.cash, look.wallet.dirty);
            if let Ok((.., Some(health), _)) = look.people.get(me_id) {
                play.say(w.clock.seconds, format!("STATE health {:.0}, armour {:.0}", health.now, health.armour));
            }
            if let Some(each) = look.tape.took.checked_div(look.tape.frames) {
                let (us, size) = (each.as_nanos() as f32 / 1000.0, look.tape.tape.size() / 1024);
                play.say(w.clock.seconds, format!("TAPE {us:.1} us a frame over {} frames, {size} kB", look.tape.frames));
            }
            done = Some(true);
        }
        "tap" => {
            let times = number(2, 1.0);
            let held = match word(1) {
                "fire" => play.buttons.contains(&MouseButton::Left),
                "aim" => play.buttons.contains(&MouseButton::Right),
                name => key(name).is_some_and(|k| play.keys.contains(&k)),
            };
            if first && held {
                // Still down from the step before, as after `choose`: let go first, or the two are one press.
                play.t = 0.0;
            } else if t < 0.4 * times && t % 0.4 < 0.12 {
                match word(1) {
                    "fire" => hands.buttons.push(MouseButton::Left),
                    "aim" => hands.buttons.push(MouseButton::Right),
                    name => hands.keys.extend(key(name)),
                }
            }
            done = (play.t >= 0.4 * times).then_some(true);
        }
        // `resident follow <seconds>`: about six metres behind the nearest resident out of doors, until they go in or the time is up.
        // `resident find <number>`: walks to where that resident is now.
        // `resident home <metres>`: stands that far from the door of the nearest resident going home, until they are as far off.
        // `resident out <metres>`: stands that far from the door of the nearest resident just out of theirs, until they are at it.
        // `resident door <seconds>`: waits by the one it has, until they are at their door or gone in, or the time is up.
        // `lives on|off`: residents come into the street, or not (the costs runs with and without them).
        "resident" => {
            let arg = number(2, if word(1) == "find" { 0.0 } else { 30.0 });
            done = match look.residents.as_deref() {
                None => Some(true),
                Some(shared) if word(1) == "follow" => {
                    let image = output.as_ref().and_then(|o| o.image.clone());
                    play.resident_follow(&w, &shared.0, &mut commands, image, word(2), word(3), t)
                }
                Some(shared) if word(1) == "watch" => {
                    let image = output.as_ref().and_then(|o| o.image.clone());
                    play.resident_watch(&w, &shared.0, look.doors.as_deref(), &mut commands, image, word(2), word(3), t)
                }
                Some(shared) if matches!(word(1), "home" | "out" | "door") => {
                    play.resident_stand(&w, &mut hands, &shared.0, word(1), arg, t)
                }
                Some(shared) => play.resident_step(&w, &mut hands, &shared.0, word(1), arg, t),
            };
        }
        "lives" => {
            if let Some(shared) = look.residents.as_deref() {
                let mut slot = shared.0.lock().unwrap_or_else(|e| e.into_inner());
                let Some(r) = slot.as_mut() else { return };
                r.off = word(1) == "off";
                println!("play: residents {}", if r.off { "off" } else { "on" });
            }
            done = Some(true);
        }
        "solve" => {
            // A connection of the Hacking app: the arrow that is up is pressed, one a fraction of a second, until it is over.
            let session = look.hacks.as_ref().and_then(|h| h.session.as_ref());
            if let Some(oc_hacking::session::Phase::Puzzle(puzzle)) = session.map(|s| &s.phase)
                && let Some(arrow) = puzzle.next()
                && t % 0.35 < 0.12
            {
                use oc_hacking::puzzle::Arrow;
                hands.keys.push(match arrow {
                    Arrow::Up => KeyCode::ArrowUp,
                    Arrow::Down => KeyCode::ArrowDown,
                    Arrow::Left => KeyCode::ArrowLeft,
                    Arrow::Right => KeyCode::ArrowRight,
                });
            }
            let over = session
                .is_none_or(|s| !matches!(s.phase, oc_hacking::session::Phase::Puzzle(_) | oc_hacking::session::Phase::Connecting { .. }));
            done = (t >= 2.0 && over).then_some(true);
        }
        // `sign wasd|arrows|wrong|hold`: presses the arrow that is up in the alarm or the bolts: with W A S D, with the arrow keys, or
        // the opposite arrow (a wrong one: a slip). The key is chosen on the first frame and held for 0.12 s (`hold`: for 0.9 s, the
        // one press that counts, as a player's held key). Fails when no arrow is up.
        "sign" => match look.robs.as_ref().and_then(|r| r.shown_sign()) {
            // The last press of the row leaves no arrow up: the step that made it runs on to its end.
            None if play.sign_key.is_some() => {
                let hold = word(1) == "hold";
                let length = if hold { 0.9 } else { 0.4 };
                done = (t >= length).then_some(true);
                if done.is_some() {
                    let state = look.robs.as_ref().map_or_else(|| "none".to_string(), |r| r.describe());
                    println!("play: sign {} ends | after {state}", word(1));
                }
            }
            None => {
                let state = look.robs.as_ref().map_or_else(|| "none".to_string(), |r| r.describe());
                println!("play: sign {} with no arrow up; robbery {state}", word(1));
                done = Some(false);
            }
            Some(shown) => {
                use oc_theft::games::Sign;
                let how = word(1);
                if first {
                    let sign = match (how == "wrong", shown) {
                        (false, s) => s,
                        (true, Sign::Up) => Sign::Down,
                        (true, Sign::Down) => Sign::Up,
                        (true, Sign::Left) => Sign::Right,
                        (true, Sign::Right) => Sign::Left,
                    };
                    let letters = how == "wasd";
                    play.sign_key = Some(match (letters, sign) {
                        (true, Sign::Up) => KeyCode::KeyW,
                        (true, Sign::Down) => KeyCode::KeyS,
                        (true, Sign::Left) => KeyCode::KeyA,
                        (true, Sign::Right) => KeyCode::KeyD,
                        (false, Sign::Up) => KeyCode::ArrowUp,
                        (false, Sign::Down) => KeyCode::ArrowDown,
                        (false, Sign::Left) => KeyCode::ArrowLeft,
                        (false, Sign::Right) => KeyCode::ArrowRight,
                    });
                    let state = look.robs.as_ref().map_or_else(|| "none".to_string(), |r| r.describe());
                    println!("play: sign {how} shown {shown:?}, presses {:?} | before {state}", play.sign_key);
                }
                let hold = how == "hold";
                let length = if hold { 0.9 } else { 0.4 };
                if let Some(key) = play.sign_key
                    && (hold || (t < 0.4 && t % 0.4 < 0.12))
                {
                    hands.keys.push(key);
                }
                done = (t >= length).then_some(true);
                if done.is_some() {
                    let state = look.robs.as_ref().map_or_else(|| "none".to_string(), |r| r.describe());
                    println!("play: sign {how} ends | after {state}");
                }
            }
        },
        "hold" => {
            hands.keys.extend(word(1).split('+').filter_map(key));
            let aimed = word(1).split('+').any(|k| k == "aim");
            if word(1).split('+').any(|k| k == "fire") {
                // With {aim} held, fire is clicked every 0.4 s, one click a dart, as a player's clicks come.
                if !aimed || t % 0.4 < 0.12 {
                    hands.buttons.push(MouseButton::Left);
                }
            }
            if aimed {
                hands.buttons.push(MouseButton::Right);
            }
            done = (t >= number(2, 1.0)).then_some(true);
        }
        "angle" => {
            let (fun, fish) = (&*look.fun, line.splitn(3, ' ').nth(2).unwrap_or(""));
            let main = match fun.bar {
                Some(("THROW", power, _)) => power < 0.93,
                Some((_, tension, _)) => fun.text.starts_with("Hold") && tension < 0.75,
                None => fun.text.starts_with("Hold") || (fun.text.starts_with("NOW") && t % 0.3 < 0.15),
            };
            if main {
                hands.keys.push(KeyCode::Space);
            }
            done = if fun.text.contains(" kg") && fun.text.contains(fish) { Some(true) } else { (t > number(1, 120.0)).then_some(false) };
            if done.is_some() {
                println!("play: {}", fun.text);
            }
        }
        "grip" => {
            play.grip = word(1).split('+').filter(|k| *k != "off").map(String::from).collect();
            done = Some(true);
        }
        "pad" => {
            // It takes a moment until a pad that was plugged in is there.
            play.pad.on = word(1) != "off";
            done = (t > 0.3).then_some(true);
        }
        "button" => {
            let names: Vec<_> = word(1).split('+').filter_map(pad_button).collect();
            let times = number(2, 1.0);
            if t < 0.4 * times && t % 0.4 < 0.12 {
                hands.pad.clone_from(&names);
            }
            done = if names.is_empty() { Some(false) } else { (t >= 0.4 * times).then_some(true) };
        }
        "stick" => {
            hands.stick = to;
            done = (t >= number(3, 1.0)).then_some(true);
        }
        "bound" => {
            let called = look.eyes.called(word(1));
            play.say(w.clock.seconds, format!("{} is on '{called}'", word(1)));
            done = Some(called.eq_ignore_ascii_case(&words.get(2..).unwrap_or_default().join(" ")));
        }
        "wheel" => {
            // So many notches of the mouse wheel, up or (less than nothing) down: with the phone's camera in hand it zooms.
            let notches = number(1, 1.0);
            if first || (t / 0.2).floor() > ((t - dt) / 0.2).floor() {
                let (unit, phase) = (MouseScrollUnit::Line, TouchPhase::Moved);
                send.wheel.write(MouseWheel { unit, x: 0.0, y: notches.signum(), window: Entity::PLACEHOLDER, phase });
            }
            done = (t + dt >= 0.2 * notches.abs()).then_some(true);
        }
        "swing" => {
            hands.turn = Vec2::new(-number(1, 0.0), -number(2, 0.0));
            done = Some(true);
        }
        "mouse" => {
            // A steady move of the mouse, as a person makes it: so many radians of look to the right and up, spread over so many
            // seconds, one small motion in every frame (the same as `swing` in each of them).
            let secs = number(3, 0.5).max(dt);
            hands.turn = Vec2::new(-number(1, 0.0), -number(2, 0.0)) * (dt / secs);
            done = (t + dt >= secs).then_some(true);
        }
        "fast" => {
            hands.keys.extend(word(2).split('+').filter_map(key));
            let now = Instant::now();
            let (last, all) = play.fast.get_or_insert((now, Vec::new()));
            if first {
                pace.frame = None;
                *time = TimeUpdateStrategy::Automatic;
            } else {
                let ms = now.duration_since(*last).as_secs_f32() * 1000.0;
                all.push(ms);
                *last = now;
                if ms > 16.0 && all.len() > 10 {
                    tell_slow(w.clock.seconds, ms, &laps.0, &laps.1.0);
                }
            }
            if all.iter().sum::<f32>() > number(1, 5.0) * 1000.0 {
                // The first frames still belong to what was before.
                let told = smoke::statistics(&all[all.len().min(10)..]);
                play.say(w.clock.seconds, format!("FRAMES {told}"));
                play.fast = None;
                pace.frame = (!play.hurry).then_some(FRAME);
                *time = TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(play.step));
                done = Some(true);
            }
        }
        "turn" => {
            let yaw = number(1, 0.0).to_radians();
            let pitch = number(2, 0.05);
            let to = w.view.eye + Vec3::new(yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos()) * 10.0;
            let off = play.look(&w, &mut hands, to);
            done = (off < 0.02 || t > 2.0).then_some(true);
        }
        "prowl" => {
            let mut prowl = std::mem::take(&mut play.prowl);
            let how = words.last().copied().unwrap_or("");
            let shoots = matches!(how, "loud" | "armed") && play.fends(&w, &look.folk, &prowl, &mut hands);
            let how = match how {
                "loud" => "run",
                "armed" => "hush",
                how => how,
            };
            let there = match prowl::goal(&words) {
                Some(_) if shoots && !first => Some(false),
                Some(to) => prowl.go(play, &w, &look.folk, &mut hands, to, how),
                None => None,
            };
            play.prowl = prowl;
            // So long without any way.
            play.part = if first || there.is_some() { 0.0 } else { play.part + w.dt };
            done = match there {
                Some(true) => Some(true),
                None if play.part > 4.0 => Some(false),
                _ => (t > if how == "hush" { 180.0 } else { 110.0 }).then_some(false),
            };
        }
        "defend" => {
            let prowl = std::mem::take(&mut play.prowl);
            let shoots = play.fends(&w, &look.folk, &prowl, &mut hands);
            play.prowl = prowl;
            play.part = if first || shoots { 0.0 } else { play.part + w.dt };
            done = (play.part > 3.0 || t > number(1, 30.0)).then_some(true);
        }
        "captive" => {
            let gave = |m: &&Man| !m.dead && m.role != Role::Shopkeeper && matches!(m.act, Act::HandsUp | Act::Cower) && m.id != me_id;
            let near = |m: &&Man| m.at.distance_squared(w.me.at);
            let one = w.people.iter().filter(gave).min_by(|a, b| near(a).total_cmp(&near(b))).filter(|m| m.at.distance(w.me.at) < 14.0);
            if let Some(m) = one {
                play.look(&w, &mut hands, m.at + Vec3::Y * 1.1);
            }
            done = (t > number(1, 1.0)).then_some(one.is_some());
        }
        "face" => {
            if let Some(to) = prowl::goal(&words) {
                play.look(&w, &mut hands, to);
            }
            done = (t > number(4, 1.0)).then_some(true);
        }
        "expect" if matches!(word(1), "cash" | "account" | "dirty" | "stars") => {
            // `expect dirty down 200 [seconds]`: the dirty money is 200 less than at the last `mark`, within the seconds (60 by default).
            // The same for cash, account and stars (up, down, same). Nothing marked, or not so by then: the step fails with the numbers.
            let now = [look.wallet.cash, look.wallet.account, look.wallet.dirty, i64::from(w.wanted.stars)];
            let index = ["cash", "account", "dirty", "stars"].iter().position(|k| *k == word(1)).unwrap_or(0);
            let (rel, by) = (word(2), number(3, 0.0) as i64);
            let was = play.mark.map_or(now[index], |m| m[index]);
            let so = match rel {
                "up" => now[index] >= was + by,
                "down" => now[index] <= was - by,
                _ => now[index] == was,
            };
            done = if so { Some(true) } else { (t > number(4, 60.0)).then_some(false) };
            if done == Some(false) {
                println!("expect {} {rel} {by}: was {was}, now {}", word(1), now[index]);
            }
        }
        "expect" if word(1) == "courier" => {
            // `expect courier gone [seconds]`: a courier with a bag was seen, and then none is left: the bag went in at the front.
            if first {
                play.part = 0.0;
            }
            let carrying = look.carriers.iter().count();
            if carrying > 0 {
                play.part = 1.0;
            }
            done = if play.part > 0.0 && carrying == 0 { Some(true) } else { (t > number(2, 120.0)).then_some(false) };
            if done == Some(false) {
                println!("expect courier gone: {carrying} still carrying a bag");
            }
        }
        "expect" => {
            if first {
                play.part = 0.0;
            }
            let (so, most) = if word(1) == "passed" {
                let near = prowl::stands(&look.folk, Vec2::new(number(2, 0.0), number(3, 0.0)));
                if near {
                    play.part = 1.0;
                }
                (play.part > 0.0 && !near, number(4, 90.0))
            } else {
                (play.prowl.so(word(1), &look.folk, w.me.at, play.since), number(2, 30.0))
            };
            done = if so { Some(true) } else { (t > most).then_some(false) };
        }
        "put" => {
            let at = Vec3::new(number(1, 0.0), number(2, 0.0), number(3, 0.0));
            send.teleport.write(Teleport { who: me_id, at, yaw: number(4, 0.0).to_radians() });
            done = Some(true);
        }
        "street" => {
            // `street x z metres`: the nearest street door to (x, z), the player `metres` out in front of it, facing the wall.
            match look.residents.as_deref() {
                None => done = Some(true),
                Some(shared) => {
                    let slot = shared.0.lock().unwrap_or_else(|e| e.into_inner());
                    let Some(r) = slot.as_ref() else { return };
                    let p = Vec2::new(number(1, 0.0), number(2, 0.0));
                    let metres = number(3, 5.0);
                    // Hung street doors, and the homes with a known entrance (no leaf: the wall point, `out` from the entrance).
                    // Teleport snaps the height to the ground, so the ground of a known entrance is 0.
                    let mut doors: Vec<(Vec2, Vec2, f32)> = r.lives.doors.iter().map(|e| (e.at, e.out, e.ground)).collect();
                    doors.extend(
                        r.lives.known_doors.values().map(|(outside, inside)| ((*outside + *inside) * 0.5, (*outside - *inside) * 0.5, 0.0)),
                    );
                    match doors.iter().min_by(|a, b| a.0.distance(p).total_cmp(&b.0.distance(p))).filter(|e| e.0.distance(p) <= 8.0) {
                        Some(&(at_wall, out, ground)) => {
                            let stand = at_wall + out * metres;
                            let back = at_wall - stand;
                            println!(
                                "play: door at {:.1} {:.1} (out {:.2} {:.2}), standing {metres} m out",
                                at_wall.x, at_wall.y, out.x, out.y
                            );
                            let at = Vec3::new(stand.x, ground, stand.y);
                            send.teleport.write(Teleport { who: me_id, at, yaw: back.x.atan2(back.y) });
                        }
                        None => {
                            // A step that finds no door fails: the picture would show a wall with nothing on it.
                            println!("play: no street door within 8 m of {p}: the step fails");
                            done = Some(false);
                        }
                    }
                    if done.is_none() {
                        done = Some(true);
                    }
                }
            }
        }
        "plot-built" => {
            // Play only: the finished house on the plot, through the same commit as a job that is worked to its end.
            let house = oc_build::shells::Build {
                shell: Some(oc_build::shells::Shell::S),
                floors: 2,
                garages: 1,
                roof: Some(oc_build::shells::Roof::Pitched),
                fitting: Some(oc_build::shells::Use::Home),
                ..Default::default()
            };
            let plot = oc_build::plots::PLOTS.iter().find(|p| p.id == "cellar-street");
            let index = plot.and_then(|p| oc_build::plots::PLOTS.iter().position(|q| q.id == p.id));
            done = Some(match (look.built.as_deref_mut(), plot) {
                (Some(yard), Some(p)) => {
                    if !yard.save.owned(p) {
                        yard.save.buy(p);
                    }
                    match yard.save.finish_at_once(p, house) {
                        Ok(()) => {
                            // The play does not wait for the lot to be out of sight: it is taken out at once.
                            if let (Some(clearing), Some(k)) = (look.clearing.as_deref_mut(), index) {
                                clearing.clear_now(k);
                            }
                            true
                        }
                        Err(e) => {
                            println!("play: plot-built refused: {e:?}");
                            false
                        }
                    }
                }
                _ => false,
            });
        }
        "plot-start" => {
            // Play only: buys the Cellar Street plot if it is not bought, and starts a small shell with a pitched roof through the same
            // call as the menu's Start the work, so that the crew comes and the work is seen going up.
            let house = oc_build::shells::Build {
                shell: Some(oc_build::shells::Shell::S),
                floors: 1,
                roof: Some(oc_build::shells::Roof::Pitched),
                fitting: Some(oc_build::shells::Use::Home),
                ..Default::default()
            };
            let plot = oc_build::plots::PLOTS.iter().find(|p| p.id == "cellar-street");
            done = Some(match (look.built.as_deref_mut(), plot) {
                (Some(yard), Some(p)) => {
                    if !yard.save.owned(p) {
                        yard.save.buy(p);
                    }
                    match yard.save.start(p, house) {
                        Ok(_) => true,
                        Err(e) => {
                            play.say(now, format!("plot-start refused: {e:?}"));
                            false
                        }
                    }
                }
                (None, _) => {
                    play.say(now, "building is off: set OPENCITY_EARLY=1");
                    play.steps.clear();
                    false
                }
                (Some(_), None) => {
                    play.say(now, "building is off: no Cellar Street plot");
                    false
                }
            });
        }
        "plot" => {
            // `plot NAME` puts the player in the named place of the plot being built, and looks at the farthest wall of its room.
            let name = line.strip_prefix("plot ").unwrap_or_default().trim();
            match (look.built.as_deref(), town) {
                (Some(yard), town) => match plot_place(yard, town, name) {
                    Ok((at, yaw)) => {
                        send.teleport.write(Teleport { who: me_id, at, yaw });
                        aim = Some(yaw);
                        play.say(now, format!("(at {name})"));
                        done = Some(true);
                    }
                    Err(e) => {
                        println!("play: {e}");
                        done = Some(false);
                    }
                },
                _ => done = Some(false),
            }
        }
        "crew" => {
            // `crew N`: at least N of the building crew are in the picture now. Prints each worker: where, how it stands, and whether it is in view.
            let need: usize = word(1).parse().unwrap_or(2);
            let (mut total, mut shown) = (0, 0);
            for (hand, at, view) in look.crew.iter() {
                total += 1;
                let inside = view.is_some_and(|v| v.get());
                shown += usize::from(inside);
                println!(
                    "play: crew {} plot {} stance {:?} at {:.2} {:.2} {:.2} in picture {} day {} hour {:.2}",
                    hand.index,
                    hand.plot,
                    hand.stance,
                    at.translation.x,
                    at.translation.y,
                    at.translation.z,
                    inside,
                    look.clock.day,
                    look.clock.hour
                );
            }
            println!("play: crew {total} on the plot, {shown} in the picture (need {need})");
            done = Some(shown >= need);
        }
        "walk" | "run" | "sneak" => {
            if word(0) == "sneak" {
                hands.keys.push(KeyCode::KeyC);
            }
            let there = play.walk(&w, &mut hands, to, word(0) == "run", 0.6);
            done = if there { Some(true) } else { (t > number(3, 240.0)).then_some(false) };
        }
        // A car drives straight at a point (a trunk, a wall) at this speed in km/h. It fails when the car's middle gets past the point,
        // and when it never comes within six metres of it; it passes when it has come that near and stood still there for two seconds.
        "hit" => {
            if t <= dt {
                (play.hit_min, play.still) = (f32::MAX, 0.0);
            }
            done = w.car().map_or(Some(false), |own| {
                let at = flat(own.at);
                let (ahead, way) = (Vec2::new(own.yaw.sin(), own.yaw.cos()), to - at);
                let (speed, pace) = (flat(own.velocity).length(), number(3, 30.0) / 3.6);
                play.hit_min = play.hit_min.min(way.length());
                play.still = if speed < 0.3 && t > 3.0 { play.still + dt } else { 0.0 };
                if (t % 1.0) < dt && t > 0.5 {
                    play.say(
                        w.clock.seconds,
                        format!(
                            "hit car at {:.2}, {:.2}, {speed:.2} m/s, {:.2} m to the point, closest {:.2} m",
                            own.at.x,
                            own.at.z,
                            way.length(),
                            play.hit_min
                        ),
                    );
                }
                if way.dot(ahead) < 0.0 {
                    play.say(w.clock.seconds, format!("hit PASSED the point: car at {:.2}, {:.2}, {speed:.2} m/s", own.at.x, own.at.z));
                    return Some(false);
                }
                let side = way.normalize_or_zero().dot(Vec2::new(-ahead.y, ahead.x));
                if side.abs() > 0.05 {
                    hands.keys.push(if side > 0.0 { KeyCode::KeyD } else { KeyCode::KeyA });
                }
                let forward = flat(own.velocity).dot(ahead);
                if forward < pace {
                    hands.keys.push(KeyCode::KeyW);
                } else if forward > pace + 0.4 {
                    hands.keys.push(KeyCode::Space);
                }
                if play.still > 2.0 && play.hit_min <= 6.0 {
                    play.say(
                        w.clock.seconds,
                        format!("hit STOPPED at {:.2}, {:.2}, {:.2} m from the point", own.at.x, own.at.z, play.hit_min),
                    );
                    Some(true)
                } else if t > number(4, 40.0) {
                    play.say(
                        w.clock.seconds,
                        format!("hit NEVER REACHED it: car at {:.2}, {:.2}, closest {:.2} m", own.at.x, own.at.z, play.hit_min),
                    );
                    Some(false)
                } else {
                    None
                }
            });
        }
        // On foot: walks straight at a point (a trunk). It passes when it has stopped within `metres` of the point (2.5 by default)
        // and never came within half a metre of it; it fails when it gets to within half a metre, or does not stop in time.
        "bump" => {
            if t <= dt {
                (play.hit_min, play.still, play.last) = (f32::MAX, 0.0, w.at());
            }
            let (p, metres) = (w.at(), number(3, 2.5));
            play.hit_min = play.hit_min.min(p.distance(to));
            play.still = if p.distance(play.last) < 0.01 && t > 3.0 { play.still + dt } else { 0.0 };
            play.last = p;
            play.walk(&w, &mut hands, to, false, 0.0);
            done = if play.hit_min < 0.5 {
                play.say(w.clock.seconds, format!("bump went THROUGH: walker at {:.2}, {:.2}", p.x, p.y));
                Some(false)
            } else if play.still > 2.0 {
                let ok = play.hit_min <= metres;
                play.say(
                    w.clock.seconds,
                    format!(
                        "bump stopped at {:.2}, {:.2}, {:.2} m from the point, {}",
                        p.x,
                        p.y,
                        play.hit_min,
                        if ok { "held" } else { "too far" }
                    ),
                );
                Some(ok)
            } else {
                (t > number(4, 20.0)).then_some(false)
            };
        }
        "drive" => {
            if (t % 5.0) < dt && t > 1.0 {
                let speed = w.car().map_or(0.0, |c| c.velocity.length());
                play.say(
                    w.clock.seconds,
                    format!("at {:.0}, {speed:.1} m/s, waits {:.0}, round {:?}, keys {:?}", w.at(), play.behind, play.round, play.keys),
                );
            }
            let there = play.drive(&w, &mut hands, to, number(3, 14.0), word(4) != "through");
            // Somebody who is boxed in gets no further: with a time of its own the step is over then.
            let over = there || t > number(5, f32::MAX);
            let vain = t > 300.0 || w.me.seated.is_none() || play.told.lost();
            done = if over { Some(true) } else { vain.then_some(false) };
        }
        "steer" => {
            // Straight at a point over open ground, past the lanes: among cones a metre is much.
            done = w.car().map_or(Some(false), |own| {
                if (t % 2.0) < dt && t > 0.5 {
                    let speed = flat(own.velocity).length();
                    play.say(
                        w.clock.seconds,
                        format!(
                            "steer car at {:.2}, {:.2}, {speed:.2} m/s, {:.1} m to the point",
                            own.at.x,
                            own.at.z,
                            flat(own.at).distance(to)
                        ),
                    );
                }
                let (ahead, way) = (Vec2::new(own.yaw.sin(), own.yaw.cos()), to - flat(own.at));
                let side = way.normalize_or_zero().dot(Vec2::new(-ahead.y, ahead.x));
                if side.abs() > 0.05 {
                    hands.keys.push(if side > 0.0 { KeyCode::KeyD } else { KeyCode::KeyA });
                }
                let (speed, pace) = (flat(own.velocity).dot(ahead), number(3, 3.0));
                if speed < pace {
                    hands.keys.push(KeyCode::KeyW);
                } else if speed > pace + 0.4 {
                    hands.keys.push(KeyCode::Space);
                }
                if way.dot(ahead) < 0.5 { Some(true) } else { (t > 60.0).then_some(false) }
            });
        }
        "hound" => {
            let dog = look.hounds.iter().map(|b| (b.at.distance(w.me.at), b.at)).min_by(|a, b| a.0.total_cmp(&b.0));
            let far = dog.map(|d| d.0);
            if t % 2.0 < dt {
                // It waits for its handler, so a dog that stands still may have lost them.
                let officers = |at: Vec3| w.people.iter().filter(|m| m.role == Role::Officer && !m.dead).map(move |m| m.at.distance(at));
                let tell = |(far, at): (f32, Vec3)| {
                    let officer = officers(at).fold(f32::INFINITY, f32::min);
                    format!("police dog {far:.0} m off at {at:.0}, nearest officer {officer:.0} m from it")
                };
                play.say(w.clock.seconds, dog.map_or("no police dog".into(), tell));
            }
            let near = far.is_some_and(|d| d < number(2, 5.0));
            done = if near { Some(true) } else { (t > number(1, 10.0)).then_some(false) };
        }
        "chased" => {
            let mut patrols: Vec<(f32, f32, f32)> = vec![];
            if let Some(own) = w.car() {
                let nose = Vec2::new(own.yaw.sin(), own.yaw.cos());
                let manned = w.cars.iter().filter(|c| c.vehicle.keeper == Keeper::Police && c.vehicle.seats[0].is_some());
                patrols.extend(manned.map(|c| (c.at.distance(own.at), (flat(c.at) - flat(own.at)).dot(nose), c.velocity.length())));
                patrols.sort_by(|a, b| a.0.total_cmp(&b.0));
            }
            if t % 3.0 < dt {
                let tell = |(far, ahead, speed): &(f32, f32, f32)| {
                    format!("{far:.0} m off, {:.0} m {}, {speed:.0} m/s", ahead.abs(), if *ahead < 0.0 { "behind" } else { "ahead" })
                };
                let list: Vec<String> = patrols.iter().take(5).map(tell).collect();
                play.say(w.clock.seconds, format!("at {:.0}, patrol cars {list:?}", w.at()));
            }
            let near = patrols.first().is_some_and(|p| p.0 < number(5, 20.0));
            play.part = if near { play.part + dt } else { 0.0 };
            let text = line.splitn(7, ' ').nth(6).unwrap_or("").to_lowercase();
            let said = play.heard.iter().rev().take_while(|h| h.0 > w.clock.seconds - 30.0).any(|h| h.1.contains(&text));
            let there = play.drive(&w, &mut hands, Vec2::new(number(2, 0.0), number(3, 0.0)), number(4, 11.0), false);
            done = if play.part > 3.0 && (said || text.is_empty()) {
                Some(true)
            } else {
                (there || t > number(1, 30.0) || w.me.seated.is_none()).then_some(false)
            };
        }
        "ram" => {
            // Straight at a place without looking.
            if let Some(c) = w.car() {
                let d = to - flat(c.at);
                let off = turn(c.yaw, d.x.atan2(d.y));
                if off.abs() > 0.05 {
                    hands.keys.push(if off > 0.0 { KeyCode::KeyA } else { KeyCode::KeyD });
                }
                hands.keys.push(KeyCode::KeyW);
                // One that comes to no hit has to say what kept it.
                if (t % 1.0) < dt {
                    let far = |o: &&Wagon| flat(o.at).distance_squared(flat(c.at));
                    let other = w.cars.iter().filter(|o| o.id != c.id).min_by(|a, b| far(a).total_cmp(&far(b)));
                    let near = other.map_or("no car".into(), |o| w.car_there(o.id));
                    play.say(
                        w.clock.seconds,
                        format!("ram at {:.1}, {:.1} m/s, {off:.2} off, nearest {near}", flat(c.at), c.velocity.length()),
                    );
                }
            }
            done = (t > number(3, 4.0)).then_some(true);
        }
        "steal" => {
            if (t % 10.0) < dt && t > 1.0 {
                let car = play.target.and_then(|c| w.cars.iter().find(|x| x.id == c));
                play.say(
                    w.clock.seconds,
                    format!("at {:.1}, car {:?}", w.at(), car.map(|c| (c.vehicle.model.clone(), flat(c.at).round()))),
                );
            }
            // One that is gone, as where another player's machine makes the car of that place, is given up.
            let gone = play.target.is_some_and(|c| !w.cars.iter().any(|x| x.id == c));
            if play.target.is_none() || gone || (word(1) == "driven" && play.part > 6.0) {
                (play.target, play.part) = (play.nearest(&w, word(1)), 0.0);
            }
            play.part += dt;
            if let Some(car) = play.target
                && play.enter(&w, &mut hands, car)
            {
                done = Some(true);
            }
            if done.is_none() && t > 60.0 {
                let mut near: Vec<&Wagon> = w.cars.iter().filter(|c| c.at.distance(w.me.at) < 80.0).collect();
                near.sort_by(|a, b| a.at.distance(w.me.at).total_cmp(&b.at.distance(w.me.at)));
                for c in near.into_iter().take(8) {
                    let crew = c.vehicle.seats.iter().flatten().count();
                    let (model, far) = (&c.vehicle.model, c.at.distance(w.me.at));
                    let text = format!("{model} {far:.0} m, {:?}, {:.1} m/s, crew {crew}", c.motion, c.velocity.length());
                    play.say(w.clock.seconds, text);
                }
                done = Some(false);
            }
        }
        "meet" => {
            // Up to whoever is nearest, until E would speak to them: a passer-by, nobody with a name.
            let free = w.people.iter().filter(|p| p.role == Role::Civilian && !p.dead && p.seated.is_none());
            let near = free.min_by(|a, b| a.at.distance(w.me.at).total_cmp(&b.at.distance(w.me.at)));
            if w.prompt.text.contains("TALK") && !w.prompt.text.contains("TALK TO") {
                done = Some(true);
            } else if let Some(p) = near {
                if p.at.distance(w.me.at) > 1.6 {
                    play.walk(&w, &mut hands, flat(p.at), false, 1.0);
                } else {
                    play.look(&w, &mut hands, p.at + Vec3::Y * 1.5);
                }
            }
            done = done.or((t > number(1, 60.0)).then_some(false));
        }
        "hitch" => {
            if first {
                play.target = None;
            }
            if play.target.is_none() || play.part > 8.0 {
                let stands = |c: &&Wagon| c.velocity.length() < 0.5 && c.half.x > 0.6 && !play.shut_out.contains(&c.id);
                let driven = |c: &&Wagon| c.vehicle.keeper == Keeper::Civilian && c.vehicle.seats[0].is_some();
                let far = |c: &Wagon| c.at.distance(w.me.at);
                let near = w.cars.iter().filter(driven).filter(stands).min_by(|a, b| far(a).total_cmp(&far(b)));
                (play.target, play.part) = (near.map(|c| c.id), 0.0);
            }
            play.part += dt;
            if let Some(c) = play.target.and_then(|car| w.cars.iter().find(|c| c.id == car)) {
                // The door on the right.
                let door = flat(c.at) - Vec2::new(c.yaw.cos(), -c.yaw.sin()) * (c.half.x + 0.75);
                if w.prompt.text.contains("RIDE ALONG") {
                    if t % 0.8 < 0.12 {
                        hands.keys.push(KeyCode::KeyE);
                    }
                } else if c.velocity.length() > 1.5 {
                    play.target = None;
                } else if play.walk(&w, &mut hands, door, true, 0.4) && play.part > 3.0 {
                    // That driver has said no.
                    play.shut_out.insert(c.id);
                    play.target = None;
                }
            }
            done = if w.me.seated.is_some() { Some(true) } else { (t > number(1, 90.0)).then_some(false) };
        }
        "boot" => {
            let far = |c: &Wagon| c.at.distance(w.me.at);
            // Not a boat or anything else of the player's at the other end of the city.
            let own = w.cars.iter().filter(|c| c.ours && far(c) < 60.0).min_by(|a, b| far(a).total_cmp(&far(b)));
            place = own.map(|c| (flat(c.at) - Vec2::new(c.yaw.sin(), c.yaw.cos()) * (c.half.z + 0.5), c.yaw));
            done = Some(place.is_some());
        }
        "out" => done = if play.leave(&w, &mut hands) { Some(true) } else { (t > 12.0).then_some(false) },
        "dive" => {
            hands.keys.push(KeyCode::KeyW);
            if t < 0.2 {
                hands.keys.push(KeyCode::KeyF);
            }
            done = if w.me.seated.is_none() { Some(true) } else { (t > 2.0).then_some(false) };
        }
        "fight" => {
            let (wanted, many) = (role(word(1)), number(2, 1.0));
            if first {
                play.part = 0.0;
            }
            let gone = play.target.is_none_or(|t| w.people.iter().find(|p| p.id == t).is_none_or(|p| p.dead));
            // Each mark is that of whoever is nearest to it, and not of a friend beside them: not even once its own one lies there.
            let off = |b: &Blip, p: &Man| flat(b.at).distance(flat(p.at));
            let whose = |b: &Blip| {
                let near = w.people.iter().filter(|p| p.role == wanted);
                near.min_by(|p, q| off(b, p).total_cmp(&off(b, q))).filter(|p| off(b, p) < 1.5 && !p.dead).map(|p| p.id)
            };
            let foes: Vec<Entity> = w.blips.0.values().filter(|b| b.icon == BlipIcon::Enemy).filter_map(whose).collect();
            if gone && let Some(who) = play.target.take() {
                play.range.fell(who);
                play.part += 1.0;
            }
            if gone {
                let marked = |p: &&Man| word(4) != "marked" || foes.contains(&p.id);
                let sits = word(4) == "seated";
                let busy = |p: &&Man| word(4) != "kneeling" || p.act == Act::Talk;
                let right = |p: &&Man| p.role == wanted && !p.dead && p.seated.is_some() == sits;
                let near = w.people.iter().filter(right).filter(marked).filter(busy);
                let far = |p: &Man| p.at.distance(w.me.at);
                play.target = near.min_by(|a, b| far(a).total_cmp(&far(b))).map(|p| p.id);
            }
            if t % 5.0 < dt
                && let Some(them) = w.people.iter().find(|p| Some(p.id) == play.target)
            {
                let (at, far) = (flat(them.at), them.at.distance(w.me.at));
                play.say(w.clock.seconds, format!("fight: after {} at {at:.0}, {far:.0} m off", them.id));
            }
            if let Some(who) = play.target {
                play.attack(&w, &mut hands, who);
                // Not a step from the spot, such as out of a door before a car.
                if word(5) == "here" {
                    let steps = [KeyCode::KeyW, KeyCode::KeyA, KeyCode::KeyS, KeyCode::KeyD, KeyCode::ShiftLeft, KeyCode::Space];
                    hands.keys.retain(|k| !steps.contains(k));
                }
            }
            done = if play.part >= many || w.me.dead { Some(true) } else { (t > number(3, 60.0)).then_some(false) };
        }
        "fire" => {
            let base = w.car().map_or(w.game.eye.yaw, |c| c.yaw);
            let yaw = base
                + match word(2) {
                    "left" => 1.4,
                    "right" => -1.4,
                    _ => 0.0,
                };
            let off = play.look(&w, &mut hands, w.view.eye + Vec3::new(yaw.sin(), -0.06, yaw.cos()) * 20.0);
            hands.buttons.push(MouseButton::Right);
            if off < 0.1 && t % 0.4 < 0.15 {
                hands.buttons.push(MouseButton::Left);
            }
            done = (t > number(1, 2.0)).then_some(true);
        }
        "near" | "gaze" => {
            let far = |b: &Body| b.at.distance(w.me.at);
            let parked = word(3) == "parked";
            let ridden = |c: &Wagon| word(3) != "driven" || c.vehicle.seats[0].is_some();
            let of = |c: &&Wagon| named(c, word(1)) && watch::in_depot(c.at) == parked && ridden(c);
            let body = |c: &Wagon| Body { at: c.at, yaw: c.yaw, velocity: c.velocity, half: c.half };
            let all = w.cars.iter().filter(of).map(body).chain(ships.iter().copied().filter(|_| word(1) == "army_heli"));
            let block = look.army.0.iter().find(|f| f.1 == oc_army::ROADBLOCK && word(1) == "roadblock");
            let block = block.map(|f| Body { at: Vec3::new(f.0.x, 0.0, f.0.y), half: Vec3::new(3.0, 1.3, 3.0), ..default() });
            let men = look.soldiers.iter().copied().filter(|b| word(1) == "soldier" && watch::in_depot(b.at) == parked);
            let low = look.covered.iter().copied().filter(|_| word(1) == "covered");
            let all = all.chain(block).chain(men).chain(low);
            match all.min_by(|a, b| far(a).total_cmp(&far(b))) {
                // One that is driven through the streets may still be on its way here.
                None => done = (t > if word(3) == "driven" { 15.0 } else { 3.0 }).then_some(false),
                Some(b) if word(0) == "near" => {
                    let far = number(2, 15.0);
                    // At one that was tipped, and at one that was sent to help, no other car may stand in the picture, from the camera
                    // behind the player on. At the latter, among parked cars, one at least not where the camera is.
                    let open = |p: Vec2| {
                        let way = (flat(b.at) - p).normalize_or_zero();
                        let mut line = (0..60).map(|i| i as f32 - 4.5).take_while(|d| *d < far - b.half.z).map(|d| p + way * d);
                        let others = w.cars.iter().filter(|c| c.at.distance(b.at) > 0.5 && c.at.distance(b.at) < far + 12.0);
                        !line.any(|p| others.clone().any(|c| c.covers(p, 0.4)))
                    };
                    let ground = if b.at.y > 6.0 { 0.0 } else { b.at.y };
                    let behind = |p: Vec2| {
                        let way = (flat(b.at) - p).normalize_or_zero();
                        !(0..6).any(|i| w.cars.iter().any(|c| c.covers(p - way * i as f32 * 0.9, 0.5)))
                    };
                    let sent = word(1).starts_with("rescue:");
                    // Best of all where no onlooker stands before it either.
                    let folk = || w.people.iter().filter(|m| m.seated.is_none()).map(|m| flat(m.at));
                    let alone = |p: Vec2| open(p) && !watch::hidden_by(folk(), p, flat(b.at));
                    let free = sent.then(|| watch::place_from(&w.game.solids, &b, ground, far, alone)).flatten();
                    let open = || watch::place_from(&w.game.solids, &b, ground, far, open);
                    let free = free.or_else(|| (sent || word(1) == "tipped").then(open).flatten());
                    let free = free.or_else(|| sent.then(|| watch::place_from(&w.game.solids, &b, ground, far, behind)).flatten());
                    place = free.or_else(|| watch::place_near(&w.game.solids, &b, far));
                    done = if place.is_some() { Some(true) } else { (t > 3.0).then_some(false) };
                }
                Some(b) => {
                    play.look(&w, &mut hands, b.at + Vec3::Y * b.half.y);
                    done = (t > number(2, 1.0)).then_some(true);
                }
            }
        }
        "animal" => {
            let body = |at: Vec3, yaw: f32, half: f32| Body { at, yaw, half: Vec3::splat(half), ..default() };
            let all = look.zoo.fauna.iter().flat_map(|f| f.all()).filter(|c| c.kind.name() == word(1)).map(|c| body(c.at, c.yaw, 0.2));
            // Those of the farm are as high as they are, and some of them solid.
            let farm = look.yard.farm.herds.list.iter().map(|b| (&b.f, b.doing)).filter(|b| b.0.kind.name() == word(1));
            let farm = farm.filter(|b| b.1 != oc_farm::herd::Doing::Away).map(|(f, _)| body(f.at, f.yaw, f.kind.facts().half.y * 0.7));
            let far = |b: &Body| b.at.distance(w.me.at);
            // Only those of the neighbourhood: nobody is sent to a farm at the other end of the city for a cat.
            let mut herd: Vec<Body> = all.chain(farm).filter(|b| far(b) < 300.0).collect();
            herd.sort_by(|a, b| far(a).total_cmp(&far(b)));
            let stray = herd.first().copied();
            let own = look.kennel.own.as_ref().filter(|_| word(1) == "own").map(|d| body(d.body.at, d.body.yaw, 0.2));
            let gator = || look.gators.pack.nearest(word(1), w.me.at).map(|at| body(at, 0.0, 0.2));
            let fish = || look.sealife.nearest(word(1), w.me.at).map(|at| body(at, 0.0, 0.2));
            match own.or(stray).or_else(gator).or_else(fish) {
                // One may still come.
                None => done = (t > if word(2).is_empty() { 4.0 } else { 20.0 }).then_some(false),
                // `animal dog 20 near`: set down 5 m from it, looking a little past it so that nobody's own back hides it.
                Some(b) if word(3) == "near" => {
                    let at = flat(b.at) + (w.at() - flat(b.at)).normalize_or(Vec2::NEG_X) * 5.0;
                    let way = flat(b.at) - at;
                    place = Some((at, way.x.atan2(way.y) + 0.45));
                    done = Some(true);
                }
                Some(b) if word(2).is_empty() => {
                    // Whoever sits in a boat has to look over it.
                    let low = if w.me.seated.is_some() { b.at.distance(w.view.eye) * 0.28 } else { -b.half.y };
                    play.look(&w, &mut hands, b.at - Vec3::Y * low);
                    done = (t > 1.0).then_some(true);
                    if done.is_some() {
                        play.say(w.clock.seconds, w.where_is(word(1), b.at));
                    }
                }
                // In the water: a free place beside it, and then down or up until the eyes are as high as they have to be; with `top`
                // the player stays at the surface. Nobody would catch up with a shark by swimming.
                Some(b) if oc_sealife::places::level(flat(b.at)) > b.at.y + 0.3 => {
                    let bed = |p: Vec2| w.game.solids.shore.map_or(0.0, |s| (s.bed)(p));
                    // An alligator is looked at from the surface, too.
                    let dives = word(3) != "top" && oc_sealife::kinds::Kind::all().any(|k| k.name() == word(1));
                    // Who is set down begins at the surface and dives with 1.25 m a second. Whales go on meanwhile: to where they will be.
                    let drift = look.sealife.drift(word(1));
                    let down = (oc_sealife::places::level(flat(b.at)) - 0.5 - b.at.y).max(0.0) / 1.25;
                    let later = if dives { b.at + Vec3::new(drift.x, 0.0, drift.y) * down } else { b.at };
                    let spot = look.sealife.view(later, w.at(), number(2, 5.0), &bed).filter(|_| dives);
                    if first || drift == Vec2::ZERO {
                        play.depth = spot.map(|p| p.y - 1.0);
                    }
                    let off = play.depth.map_or(0.0, |y| y - w.me.at.y);
                    if first {
                        let side = (w.at() - flat(b.at)).normalize_or(Vec2::NEG_X) * number(2, 5.0);
                        let at = spot.map_or(flat(later) + side, flat);
                        let way = flat(later) - at;
                        place = Some((at, way.x.atan2(way.y)));
                    } else if t > 0.3 && off.abs() < 0.4 {
                        done = Some(true);
                    } else if play.depth.is_some() {
                        // Who has just been set down floats up unless they dive at once.
                        hands.keys.push(if t < 0.3 || off < 0.0 { KeyCode::KeyC } else { KeyCode::Space });
                    }
                    done = done.or((t > 14.0).then_some(false));
                }
                Some(b) => {
                    let by = |b: &Body| watch::place_by(&w.game.solids, b, number(2, 5.0));
                    // The nearest may sit in the middle of a roof: after a while another one will do.
                    let others = if t > 2.0 { &herd[..] } else { &[] };
                    place = by(&b).or_else(|| others.iter().find_map(by));
                    done = if place.is_some() { Some(true) } else { (t > 8.0).then_some(false) };
                }
            }
        }
        "zoo" if word(1) == "loose" => {
            send.gates.write(oc_zoo::wants::OpenGates);
            done = Some(true);
        }
        "zoo" if word(1) == "goal" => {
            place = look.grounds.zoo.as_ref().and_then(|z| z.tasks.stop()).map(|at| (at, 0.0));
            done = if place.is_some() { Some(true) } else { (t > 4.0).then_some(false) };
        }
        "zoo" => {
            let all = look.grounds.zoo.iter().flat_map(|z| &z.fauna.list).filter(|b| b.kind().name() == word(1));
            let high = |b: &oc_zoo::beasts::Beast| b.look.at + Vec3::Y * b.kind().build().back * 0.6 * b.look.size;
            match all.map(high).min_by(|a, b| a.distance(w.me.at).total_cmp(&b.distance(w.me.at))) {
                None => done = (t > 4.0).then_some(false),
                Some(at) if word(2).is_empty() => {
                    play.look(&w, &mut hands, at);
                    done = (t > 1.0).then_some(true);
                }
                Some(at) => {
                    let body = Body { at: at.with_y(0.0), half: Vec3::splat(0.2), ..default() };
                    place = watch::place_near(&w.game.solids, &body, number(2, 5.0));
                    done = place.is_some().then_some(true).or((t > 4.0).then_some(false));
                }
            }
        }
        "bird" => {
            let kind = oc_birds::kinds::Kind::named(word(1));
            let sits = word(2) == "sits";
            let metres = if sits { 3 } else { 2 };
            let trees = || town.city.tiles.iter().flat_map(|t| &t.trees);
            let (head, most) = (w.me.at + Vec3::Y * 1.6, w.game.eye.most_up());
            let far = |at: Vec3| at.distance(w.me.at);
            let all: Vec<(Vec3, bool)> =
                look.birds.aviary.all().filter(|b| Some(b.kind) == kind && !b.hidden).map(|b| (b.middle(), b.air)).collect();
            // The nearest, but one that sits before one that flies, for it is still there afterwards.
            let goal = all.iter().filter(|b| far(b.0) < 140.0).min_by(|a, b| a.1.cmp(&b.1).then(far(a.0).total_cmp(&far(b.0))));
            // Where the player sees the bird itself, over the edge it sits on and past the crowns, each time from another side; else
            // beside the place below it.
            let beside = |at: Vec3| {
                let near = |to: Vec3, clear: &dyn Fn(Vec2) -> bool| {
                    let body = Body { at: to, yaw: t, half: Vec3::splat(0.2), ..default() };
                    let far = [1.0, 0.85, 1.15, 1.6, 2.2].map(|f| watch::away_from(most, at.y, number(metres, 8.0) * f));
                    far.into_iter().find_map(|far| watch::place_from(&w.game.solids, &body, 0.0, far, clear))
                };
                let past = |p: Vec2| {
                    let from = Vec3::new(p.x, 1.5, p.y);
                    w.sees(from, at) && !watch::crowned(trees(), from, at)
                };
                near(at, &past).or_else(|| near(at.with_y(0.0), &|_| true))
            };
            // Beside its home, and the birds come with the next look at who is near.
            let home = || {
                let at = oc_birds::aviary::where_lives(look.birds.places.as_ref()?, kind?, w.clock.hour, w.me.at)?;
                let body = Body { at: at.with_y(0.0), half: Vec3::splat(0.2), ..default() };
                watch::place_near(&w.game.solids, &body, number(metres, 8.0).max(18.0))
            };
            if sits {
                let seen =
                    |at: Vec3| far(at) < 45.0 && watch::looks_up(most, head, at) && w.clear(at) && !watch::crowned(trees(), head, at);
                let one = all.iter().filter(|b| !b.1 && seen(b.0)).min_by(|a, b| far(a.0).total_cmp(&far(b.0)));
                let off = one.map_or(1.0, |b| play.look(&w, &mut hands, b.0));
                play.part = if off < 0.03 { play.part + dt } else { 0.0 };
                if !word(metres).is_empty() && (first || one.is_none() && t % 6.0 < dt) {
                    place = goal.map_or_else(home, |b| beside(b.0));
                }
                done = if first { None } else { (play.part > 0.4).then_some(true).or((t > 45.0).then_some(false)) };
            } else if word(metres).is_empty() {
                // Straight over the player nobody can look, not even with the phone.
                let steep = |at: Vec3| !watch::looks_up(most, head, at);
                let one = all.iter().min_by(|a, b| steep(a.0).cmp(&steep(b.0)).then(far(a.0).total_cmp(&far(b.0))));
                match one {
                    Some(b) => {
                        play.look(&w, &mut hands, b.0);
                        done = (t > 1.0).then_some(true);
                    }
                    None => done = (t > 4.0).then_some(false),
                }
            } else {
                match goal {
                    Some(b) => {
                        place = beside(b.0);
                        done = place.is_some().then_some(true).or((t > 4.0).then_some(false));
                    }
                    None if first => place = home(),
                    None => done = (t > 4.0).then_some(false),
                }
            }
        }
        // One of the wild animals: looks at the nearest of a kind, or goes near it; puts some there; and the errands with them.
        "wildlife" => {
            let kind = |i: usize| oc_wildlife::creature::Kind::of(word(i));
            let look_from = |at: Vec3, yaw: f32, far: f32, out: f32, top: f32| {
                // On the ground below it: it may sit on a lid or a wall, or on a trunk or a house wall, and then the ground is beside that.
                let (p, side) = (Vec2::new(at.x, at.z), Vec2::new(yaw.sin(), yaw.cos()) * out);
                let ground = w.game.solids.ground(p + side, at.y - 0.3, 0.0);
                let ground = if at.y - ground < 0.4 { at.y } else { ground };
                // Not in a car that is parked there, and at first also with nobody and no car before the camera, behind the player.
                let clear = |p: Vec2, picky: bool| {
                    let back = (p - Vec2::new(at.x, at.z)).normalize_or_zero();
                    let car = |p: Vec2| w.cars.iter().any(|c| c.covers(p, 0.6));
                    let somebody = |p: Vec2| w.people.iter().any(|m| m.seated.is_none() && Vec2::new(m.at.x, m.at.z).distance(p) < 1.3);
                    let before = [0.0, 1.5, 3.0, 4.5].map(|d| p + back * d);
                    let taken = car(p) || picky && before.into_iter().any(|p| car(p) || somebody(p));
                    !taken
                };
                // Over the back of a big one: it is solid itself.
                let body = Body { at, yaw, half: Vec3::splat(0.2).with_y((top + 0.15) / 1.6), ..default() };
                // On a slope the ground is higher or lower there.
                [(true, 0.0), (false, 0.0), (false, 0.5), (false, 1.0), (false, -0.5)].into_iter().find_map(|(picky, up)| {
                    let there = |f: f32| watch::place_from(&w.game.solids, &body, ground + up, far * f, |p| clear(p, picky));
                    [1.0, 0.85, 1.15].into_iter().find_map(there)
                })
            };
            let near = |at: Vec3, yaw: f32, far: f32| look_from(at, yaw, far, 0.0, 0.17);
            match (look.feral.life.as_mut(), word(1)) {
                (None, _) => done = (t > 4.0).then_some(false),
                (Some(life), "put") => {
                    let to = w.at() + Vec2::new(w.me.yaw.sin(), w.me.yaw.cos()) * number(3, 8.0);
                    let at = Vec3::new(to.x, w.game.solids.ground(to, w.me.at.y + 0.6, 0.0), to.y);
                    kind(2).into_iter().for_each(|k| life.place(k, at));
                    done = Some(kind(2).is_some());
                }
                (Some(life), "soon") => {
                    if first {
                        life.soon();
                    }
                    done = if life.jobs.mark().is_some() { Some(true) } else { (t > number(2, 20.0)).then_some(false) };
                }
                (Some(life), "lies") => {
                    let far = |c: &&oc_wildlife::creature::Creature| c.at.distance(w.me.at);
                    let c = life.wild.fallen().min_by(|a, b| far(a).total_cmp(&far(b)));
                    place = c.and_then(|c| near(c.at, c.yaw, number(2, 1.2)));
                    done = if place.is_some() { Some(true) } else { (t > 4.0).then_some(false) };
                }
                (Some(life), "mark") => {
                    place = life.jobs.mark().and_then(|at| near(at, 0.0, number(2, 3.0)));
                    done = Some(place.is_some());
                }
                (Some(life), _) => {
                    let all = life.all().filter(|c| Some(c.kind) == kind(1));
                    match all.min_by(|a, b| a.at.distance(w.me.at).total_cmp(&b.at.distance(w.me.at))) {
                        Some(c) if word(2).is_empty() => {
                            play.look(&w, &mut hands, c.middle());
                            done = (t > 1.0).then_some(true);
                        }
                        Some(c) => {
                            // Of somebody on a trunk or a house wall one sees the back.
                            let (back, out) = if c.pitch.abs() > 1.0 { (std::f32::consts::PI, 0.5) } else { (0.0, 0.0) };
                            let top = c.kind.bulk().map_or(0.17, |b| 2.0 * b.y * c.size);
                            place = look_from(c.at, c.yaw + back, number(2, 5.0), out, top);
                            done = if place.is_some() { Some(true) } else { (t > 4.0).then_some(false) };
                        }
                        None => done = (t > 4.0).then_some(false),
                    }
                }
            }
        }
        "blip" => {
            let mark = w.blips.0.iter().find(|(key, _)| key.contains(word(1)));
            let there = |at: Vec3| watch::place_near(&w.game.solids, &Body { at, half: Vec3::splat(0.2), ..default() }, number(2, 5.0));
            place = mark.and_then(|(_, b)| there(b.at));
            done = if place.is_some() { Some(true) } else { (t > 4.0).then_some(false) };
        }
        "catch" => {
            let text = line.splitn(3, ' ').nth(2).unwrap_or("").to_lowercase();
            let free = w.people.iter().filter(|p| !p.dead && p.seated.is_none());
            let near = free.min_by(|a, b| a.at.distance(w.me.at).total_cmp(&b.at.distance(w.me.at)));
            if w.prompt.text.to_lowercase().contains(&text) {
                done = Some(true);
            } else if let Some(p) = near {
                play.walk(&w, &mut hands, flat(p.at), true, 0.8);
            }
            done = done.or((t > number(1, 20.0)).then_some(false));
        }
        "flee" => {
            let old = Body { at: w.me.at, half: Vec3::splat(0.9), ..default() };
            let ways = (0..1200).map(|i| (i as f32 * 0.7, number(1, 150.0) + (i / 9) as f32 * 1.5));
            let spots = ways.map(|(yaw, far)| (w.at() + Vec2::new(yaw.sin(), yaw.cos()) * far, yaw));
            let good = |(at, yaw): &(Vec2, f32), walls: usize| {
                let view = View { eye: Vec3::new(at.x, 2.0, at.y), forward: -Vec3::new(yaw.sin(), 0.0, yaw.cos()) };
                !watch::in_depot(Vec3::new(at.x, 0.0, at.y))
                    && w.game.solids.slide(*at, 0.4, 0.4, 1.9).0.distance(*at) < 0.05
                    && !watch::sees(&w.game.solids, &view, &old)
                    && watch::hidden(&w.game.solids, *at, walls)
            };
            place = [8, 7, 6, 5].into_iter().find_map(|walls| spots.clone().find(|s| good(s, walls)));
            if let Some((at, _)) = place {
                play.say(w.clock.seconds, format!("hides at {at:.0}"));
            }
            done = Some(place.is_some());
        }
        "roam" => {
            if first {
                play.home = w.at();
            }
            let turn = (t / 5.0).floor() * 2.4;
            let goal = play.home + Vec2::new(turn.sin(), turn.cos()) * 16.0;
            play.walk(&w, &mut hands, goal, true, 1.0);
            // Until what the script waits for is there.
            // The tracked vehicle stays about 48 m off, the helicopter circles 97 m away.
            let near = |b: &Body| b.at.distance(w.me.at) < 60.0;
            let there = match word(2) {
                "" => false,
                "soldier" => look.soldiers.iter().any(near),
                "says" => {
                    let text = line.splitn(4, ' ').nth(3).unwrap_or("").to_lowercase();
                    play.heard.iter().rev().take_while(|h| h.0 > w.clock.seconds - 0.5).any(|h| h.1.contains(&text))
                }
                "roadblock" => look.army.0.iter().any(|f| f.1 == oc_army::ROADBLOCK),
                "army_heli" => ships.iter().any(|b| b.at.distance(w.me.at) < 120.0),
                model => w.cars.iter().any(|c| c.is(model) && c.at.distance(w.me.at) < 60.0),
            };
            if there || t > number(1, 10.0) {
                done = Some(there || word(2).is_empty());
            }
        }
        "scoop" => {
            let offered = w.prompt.text.contains("THROW IT BACK");
            let far = |at: Vec3| at.distance(w.me.at);
            if word(1) == "throw" {
                let foe = look.soldiers.iter().map(|b| b.at + Vec3::Y * 1.2).min_by(|a, b| far(*a).total_cmp(&far(*b)));
                let off = foe.map_or(0.0, |to| play.look(&w, &mut hands, to));
                if !offered {
                    done = Some(play.part > 0.0);
                } else if play.part > 0.4 {
                    done = Some(false);
                } else if play.part > 0.0 {
                    play.part += dt;
                } else if off < 0.1 || t > 0.5 {
                    hands.keys.push(KeyCode::KeyE);
                    play.part = dt.max(0.001);
                }
            } else if offered {
                done = Some(true);
            } else {
                // While it flies the ring is where the player stood.
                let ring = shelf.rings.0.iter().flatten().copied().min_by(|a, b| far(*a).total_cmp(&far(*b)));
                if let Some(ring) = ring.filter(|r| (1.0..7.0).contains(&far(*r))) {
                    play.walk(&w, &mut hands, flat(ring), true, 0.8);
                }
                if t > number(1, 20.0) {
                    done = Some(false);
                }
            }
        }
        "outrun" => {
            if first {
                play.home = w.at();
            }
            let at = w.at();
            let police = w.people.iter().filter(|p| p.role == Role::Officer && !p.dead && p.act != Act::Limp && p.seated.is_none());
            let from = police.map(|p| at - flat(p.at)).filter(|d| d.length() < 14.0);
            let (away, near) =
                from.fold((Vec2::ZERO, f32::MAX), |(sum, near), d| (sum + d / d.length_squared().max(0.1), near.min(d.length())));
            // Once on the run, a little further than where it began.
            if near < if play.part > 0.0 { 9.0 } else { 7.0 } {
                play.part += dt;
                let (away, back) = (away.normalize_or(Vec2::Y), (play.home - at) / 24.0);
                let way = away + back * back.length();
                let way = if way.length() < 0.4 { away.perp() } else { way.normalize() };
                play.walk(&w, &mut hands, at + way * 8.0, true, 1.0);
            } else {
                play.part = 0.0;
            }
            let text = line.splitn(3, ' ').nth(2).unwrap_or("").to_lowercase();
            let said = play.heard.iter().rev().take_while(|h| h.0 > w.clock.seconds - 0.5).any(|h| h.1.contains(&text));
            if said || t > number(1, 60.0) {
                done = Some(said);
            }
        }
        "frames" => {
            if first {
                meter.name = Some(word(2).into());
                meter.pace = word(4).parse().ok().map(|beats: f32| 1000.0 / beats);
                play.part = 0.0;
                laps.0.note();
                laps.1.0.note();
                play.clock.begin();
                if let Some(card) = &mut look.card {
                    card.begin();
                }
            } else {
                play.clock.look();
                if let Some(ms) = meter.slow() {
                    tell_slow(w.clock.seconds, ms, &laps.0, &laps.1.0);
                }
                // Once round, by the clock: slow frames shall see the same street as fast ones. With `still` as its last word, not at all.
                let round = if word(3) == "still" { 0.0 } else { std::f32::consts::TAU };
                hands.turn = Vec2::new(round * (meter.seconds - play.part) / number(1, 6.0), 0.0);
                play.part = meter.seconds;
            }
            if !first && meter.seconds > number(1, 6.0) {
                play.say(w.clock.seconds, meter.stop());
                // On two threads, side by side: the longer one is what a frame takes. `gpu` is only waiting.
                play.say(w.clock.seconds, format!("PIECES {}: game{}; drawing{}", word(2), laps.0.mean(), laps.1.0.mean()));
                play.say(w.clock.seconds, format!("SLOWEST {}: game{}; drawing{}", word(2), laps.0.slowest(), laps.1.0.slowest()));
                let clock = play.clock.stop(word(2));
                play.say(w.clock.seconds, clock);
                if let Some(card) = &mut look.card {
                    play.say(w.clock.seconds, card.stop(word(2)));
                }
                done = Some(true);
            }
        }
        "card" => {
            done = Some(look.card.is_some());
        }
        "busy" => {
            let part = word(1).strip_prefix('x').and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
            BUSY[0].store((number(1, 0.0) * 1000.0) as u32, Ordering::Relaxed);
            BUSY[1].store((part * 100.0) as u32, Ordering::Relaxed);
            done = Some(true);
        }
        "ahead" => {
            card::AHEAD.store(word(1) != "off", Ordering::Relaxed);
            done = Some(true);
        }
        "blocks" => {
            if let Some(told) = blocks::step(word(1), word(2)) {
                play.say(w.clock.seconds, told);
            }
            done = Some(true);
        }
        "memory" => {
            if word(1) == "every" {
                play.stock = Some((number(2, 60.0).into(), now));
            } else {
                play.say(now, look.stock.tell(if word(1).is_empty() { "now" } else { word(1) }));
            }
            done = Some(true);
        }
        "hurry" => {
            pace.frame = (word(1) == "off" && !play.hurry).then_some(FRAME);
            done = Some(true);
        }
        "costs" => match &mut laps.2 {
            Some(table) if word(1) == "begin" => {
                table.close(w.clock.seconds, false);
                table.report();
                play.counts = true;
                play.clock_of_costs.begin();
                done = Some(true);
            }
            Some(table) if word(1) == "end" => {
                play.counts = false;
                let mut report = table.report();
                report["people"] = w.people.len().into();
                report["cars"] = w.cars.len().into();
                let told = fs::write(play.dir.join(format!("{}.json", word(2))), format!("{report:#}\n"));
                let sum = |drawing: bool| -> f64 {
                    let rows = report["rows"].as_array().into_iter().flatten();
                    let rows = rows.filter(|r| r["crate"].as_str().is_some_and(|c| c.starts_with(timetable::DRAWING)) == drawing);
                    rows.filter_map(|r| r["ms"]["average"].as_f64()).sum()
                };
                let (all, drawing) = (sum(false), sum(true));
                let (people, cars) = (w.people.len(), w.cars.len());
                let text = format!(
                    "COSTS of a frame of {}: {}, {all:.3} in all, {people} people, {cars} cars; drawing {drawing:.3}",
                    report["frameMs"],
                    word(2)
                );
                play.say(w.clock.seconds, text);
                let clock = play.clock_of_costs.stop(word(2));
                play.say(w.clock.seconds, clock);
                done = Some(told.is_ok());
            }
            Some(table) => {
                table.close(w.clock.seconds, !first);
                if first || t > number(1, 6.0) {
                    // At first this only drops what an earlier step has left.
                    let report = table.report();
                    let rows = report["rows"].as_array().into_iter().flatten();
                    let rows = rows.filter(|r| word(2).is_empty() || r["crate"] == word(2)).take(8);
                    let rows: Vec<_> = rows.collect();
                    let average = |r: &serde_json::Value| r["ms"]["average"].as_f64().unwrap_or_default() as f32;
                    let within = rows.iter().all(|r| average(r) <= number(3, f32::INFINITY));
                    let told = |r: &&serde_json::Value| format!("{} {} each {} worst {}", r["crate"], r["ms"], r["each"], r["worst"]);
                    let told: Vec<String> = rows.iter().map(told).collect();
                    if !first {
                        play.say(w.clock.seconds, format!("COSTS of a frame of {}: {}", report["frameMs"], told.join(", ")));
                        done = Some(!told.is_empty() && within);
                    }
                }
            }
            None => done = Some(false),
        },
        "choose" => {
            let text = line.split_once(' ').map_or("", |x| x.1).to_lowercase();
            let page = &look.eyes.page;
            let own = w.menu.owner.is_empty() && !page.title.is_empty();
            let on = |s: &str| s.to_lowercase().contains(&text);
            let (row, chosen) = if own {
                (page.rows.iter().position(|r| on(&r.0)), page.chosen)
            } else {
                (w.menu.rows.iter().position(|r| on(&r.text)), w.menu.chosen)
            };
            if t % 0.3 < 0.1 {
                match row {
                    Some(r) if r == chosen => {
                        if t > 0.3 {
                            hands.keys.push(KeyCode::Enter);
                            done = Some(true);
                        }
                    }
                    // The phone's first page has its icons beside each other.
                    Some(r) if w.menu.owner == "phone" && w.menu.title == "Phone" => {
                        hands.keys.push(if r > chosen { KeyCode::ArrowRight } else { KeyCode::ArrowLeft })
                    }
                    Some(r) => hands.keys.push(if r > chosen { KeyCode::ArrowDown } else { KeyCode::ArrowUp }),
                    // Somebody was just calling, and the phone opened on their page: back to its first one.
                    None if t > 0.6 && w.menu.owner == "phone" && w.menu.title.contains(" - ") => hands.keys.push(KeyCode::Backspace),
                    None => {}
                }
            }
            if t > 9.0 {
                play.status(&w, look.wallet.cash, look.wallet.dirty);
                done = Some(false);
            }
        }
        "click" => {
            let text = line.split_once(' ').map_or("", |x| x.1).to_lowercase();
            let on = |s: &str| s.to_lowercase().contains(&text);
            let own = w.menu.owner.is_empty();
            let there = if own { look.eyes.page.rows.iter().any(|r| on(&r.0)) } else { w.menu.rows.iter().any(|r| on(&r.text)) };
            if first {
                play.part = 0.0;
            }
            if play.part > 0.0 || t > 0.3 && there {
                if play.part == 0.0 {
                    point.0 = Some(text.clone());
                }
                play.part += dt;
            }
            if (0.3..0.42).contains(&play.part) {
                hands.buttons.push(MouseButton::Left);
            }
            if play.part > 0.6 {
                point.0 = None;
                done = Some(true);
            } else if play.part == 0.0 && t > 9.0 {
                play.status(&w, look.wallet.cash, look.wallet.dirty);
                done = Some(false);
            }
        }
        "follow" => {
            if w.goal.text.is_empty() || w.goal.text.contains(" failed - ") {
                play.part += dt;
                if play.part > 3.0 {
                    done = Some(!w.goal.text.contains(" failed - ") && t > 5.0);
                }
            } else {
                if !w.goal.text.contains("line up") {
                    play.part = 0.0;
                }
                play.skip = word(2) == "skip";
                play.follow(&w, &mut hands);
            }
            if t > number(1, 300.0) {
                play.status(&w, look.wallet.cash, look.wallet.dirty);
                done = Some(false);
            }
        }
        "until" => {
            let (what, n) = word(1).split_once(':').unwrap_or((word(1), "0"));
            let raw = n;
            let n: u8 = n.parse().unwrap_or(0);
            let so = match what {
                "dead" => w.me.dead,
                "alive" => !w.me.dead,
                "stars" => w.wanted.stars >= n,
                "nostars" => w.wanted.stars == 0,
                "seen" => {
                    play.part = if w.wanted.seen { play.part + dt } else { 0.0 };
                    play.part > f32::from(n)
                }
                "menu" => !w.menu.owner.is_empty(),
                "nomenu" => w.menu.owner.is_empty(),
                // The phone is shut: no menu of its own is open.
                "nophone" => w.menu.owner != "phone",
                "goal" => !w.goal.text.is_empty(),
                "nogoal" => w.goal.text.is_empty(),
                "setback" => play.setbacks > play.before,
                "foot" => w.me.seated.is_none(),
                "car" => w.me.seated.is_some(),
                "slow" => w.velocity.length() < 0.5,
                // Somebody of the mission sits beside or behind the player.
                "aboard" => {
                    let mine = w.me.seated.map(|s| s.car);
                    let rides = |s: Seated| Some(s.car) == mine && s.seat > 0;
                    w.people.iter().any(|m| m.role == Role::Story && !m.dead && m.seated.is_some_and(rides))
                }
                // Within sight, or as far off as its crew walks when it gets no nearer.
                "rescue" => w.cars.iter().filter(|c| c.sent).any(|c| {
                    let far = c.at.distance(w.me.at);
                    far < 80.0 || far < 125.0 && c.motion == Motion::Still
                }),
                "lies" => w.cars.iter().any(|c| tipped == Some(c.id) && c.lies),
                "stands" => w.cars.iter().any(|c| tipped == Some(c.id) && !c.lies),
                "covered" => !look.covered.is_empty(),
                // A word in something the game has said since the play began, whenever it was said (for a stage of the work).
                "said" => play.heard.iter().any(|h| h.1.contains(raw)),
                // The building crew on the Cellar Street plot: at least `n` of them, or none (after the work has gone home).
                "crew" | "nocrew" => {
                    let plot = oc_build::plots::PLOTS.iter().position(|p| p.id == "cellar-street");
                    let here = look.crew.iter().filter(|(h, _, _)| Some(h.plot) == plot).count();
                    if what == "crew" { here >= usize::from(n) } else { here == 0 }
                }
                // The house on the plot stands, and no job is left on it: the build is committed, not only the crew gone.
                "built" => {
                    let lot = oc_build::plots::PLOTS.iter().position(|p| p.id == "cellar-street");
                    look.built.as_deref().is_some_and(cellar_built)
                        && match (look.clearing.as_deref(), lot) {
                            (Some(c), Some(k)) => c.ready(k),
                            _ => true,
                        }
                }
                // The raid on the road is at this stage now (`until raid:CarryOut`): the frame is taken when the rules get there.
                "raid" => look.raid.as_ref().and_then(|r| r.now).is_some_and(|s| format!("{s:?}") == raw),
                "film" => look.showing.on,
                "nofilm" => !look.showing.on,
                // A crash replay has its picture, or is over.
                "replay" => look.rewatch.picture.is_some(),
                "noreplay" => !look.rewatch.on,
                _ => true,
            };
            done = if so { Some(true) } else { (t > number(2, 30.0)).then_some(false) };
            if done == Some(false) {
                play.status(&w, look.wallet.cash, look.wallet.dirty);
            }
        }
        "sound" => {
            // `sound radio`: done once a sound with that name is being made, as the mix has it, muted or not. After the seconds it fails.
            let name = word(1).to_lowercase();
            let names: Vec<&str> = look.sounding.as_ref().map(|s| s.0.clone()).unwrap_or_default();
            let heard = names.iter().any(|n| n.to_lowercase().contains(&name));
            done = if heard { Some(true) } else { (t > number(2, 5.0)).then_some(false) };
            if done == Some(false) {
                play.say(w.clock.seconds, format!("no sound of {name}; sounding: {names:?}"));
            } else if heard {
                play.say(w.clock.seconds, format!("sound of {name}: {names:?}"));
            }
        }
        "reads" => {
            let text = line.splitn(3, ' ').nth(2).unwrap_or("").to_lowercase();
            let on = |s: &str| s.to_lowercase().contains(&text);
            let menu = !w.menu.owner.is_empty()
                && (on(&w.menu.title) || on(&w.menu.note) || w.menu.rows.iter().any(|r| on(&format!("{} {}", r.text, r.right))));
            let page = &look.eyes.page;
            let page = on(&page.title) || on(&page.note) || page.rows.iter().any(|r| on(&format!("{} {}", r.0, r.1)));
            let heard = play.heard.iter().rev().take_while(|h| h.0 > w.clock.seconds - 8.0).any(|h| h.1.contains(&text));
            // The game writes `{interact}` where the picture shows the player's key.
            let prompt = format!("{} · {} · {}", w.prompt.text, w.prompt.beside, w.prompt.line()).replace("{interact}", "E");
            done = if menu || page || heard || on(&prompt) { Some(true) } else { (t > number(1, 5.0)).then_some(false) };
            if done == Some(false) {
                play.status(&w, look.wallet.cash, look.wallet.dirty);
            }
        }
        "advice" => {
            let title = line.splitn(3, ' ').nth(2).unwrap_or("").trim();
            let tip = &look.eyes.page.tip;
            let shown = if tip.is_empty() { "none" } else { tip.as_str() };
            done = if shown.eq_ignore_ascii_case(title) { Some(true) } else { (t > number(1, 3.0)).then_some(false) };
            if done == Some(false) {
                play.say(w.clock.seconds, format!("the tip that is shown: {shown}"));
                play.status(&w, look.wallet.cash, look.wallet.dirty);
            }
        }
        "page" => {
            let title = line.splitn(3, ' ').nth(2).unwrap_or("").trim();
            let page = &look.eyes.page;
            let open = if page.title.is_empty() { "none" } else { page.title.as_str() };
            done = if open.eq_ignore_ascii_case(title) { Some(true) } else { (t > number(1, 3.0)).then_some(false) };
            if done == Some(false) {
                play.say(w.clock.seconds, format!("the page that is open: {open}"));
                play.status(&w, look.wallet.cash, look.wallet.dirty);
            }
        }
        "creep" => {
            let own = w.car();
            if let Some(c) = own {
                let (ahead, d) = (Vec2::new(c.yaw.sin(), c.yaw.cos()), to - flat(c.at));
                let (speed, far) = (flat(c.velocity).dot(ahead), d.dot(ahead));
                let off = turn(c.yaw, d.x.atan2(d.y));
                if far > 1.5 && off.abs() > 0.03 {
                    hands.keys.push(if off > 0.0 { KeyCode::KeyA } else { KeyCode::KeyD });
                }
                if far < 0.3 + speed * speed / 10.0 {
                    hands.keys.push(KeyCode::Space);
                } else if speed < 1.8 {
                    // At walking pace: whoever steps in the way is not knocked down.
                    hands.keys.push(KeyCode::KeyW);
                }
                done = (far < 0.8 && speed.abs() < 0.2).then_some(true);
            }
            // A garage takes the car as soon as it stands.
            if own.is_none() || t > 15.0 {
                done = Some(own.is_none() && !first);
            }
        }
        "park" => {
            if let Some(seat) = seated {
                send.teleport.write(Teleport { who: seat.car, at: Vec3::new(to.x, 0.2, to.y), yaw: number(3, 0.0).to_radians() });
            }
            done = Some(seated.is_some());
        }
        "fuel" => {
            let share = number(1, 0.1).clamp(0.0, 1.0);
            if let Some(car) = seated.map(|s| s.car) {
                commands.queue(move |world: &mut bevy::prelude::World| {
                    if let Some(mut tank) = world.get_mut::<oc_fuel::plugin::Tank>(car) {
                        tank.litres = tank.full * share;
                    }
                });
            }
            done = Some(seated.is_some());
        }
        // The engine of the car driven now goes bad, and a tyre with it.
        "wear" => {
            let bad = number(1, 0.5).clamp(0.0, 0.7);
            if let Some(car) = seated.map(|s| s.car) {
                commands.queue(move |world: &mut bevy::prelude::World| {
                    if let Some(mut damage) = world.get_mut::<oc_vehicles::damage::Damage>(car) {
                        damage.engine = bad;
                        damage.tyres.0[0].hit(1.0, true);
                    }
                });
            }
            done = Some(seated.is_some());
        }
        // What the next two and `marked` speak of is the nearest car. `dent left 14`: something runs into that side at
        // so many metres a second. `lid 5 30`: that door, the bonnet (4) or the boot (5) is held open for so long.
        "dent" | "lid" | "marked" => {
            let near = w.cars.iter().min_by(|a, b| a.at.distance(w.me.at).total_cmp(&b.at.distance(w.me.at)));
            if let Some(car) = near.map(|c| c.id) {
                let (does, side, amount) = (word(0).to_owned(), word(1).to_owned(), number(2, 14.0));
                let slot = number(1, 0.0) as usize;
                commands.queue(move |world: &mut bevy::prelude::World| match does.as_str() {
                    "lid" => _ = world.write_message(oc_bodywork::wants::OpenPanel { car, slot, seconds: amount }),
                    "dent" => {
                        let Some(model) = world.get::<Vehicle>(car).map(|v| v.model.clone()) else { return };
                        let f = oc_vehicles::facts::of(&model);
                        let way = match side.as_str() {
                            "left" => Vec3::NEG_X,
                            "right" => Vec3::X,
                            "rear" => Vec3::Z,
                            _ => Vec3::NEG_Z,
                        };
                        let at = Vec3::new(0.0, 0.7, f.middle()) - way * f.half() * Vec3::new(1.0, 0.0, 1.0);
                        if let Some(mut damage) = world.get_mut::<oc_vehicles::damage::Damage>(car) {
                            damage.crash(f, at, way, amount);
                        }
                    }
                    _ => {
                        let damage = world.get::<oc_vehicles::damage::Damage>(car);
                        let panels = world.get::<oc_bodywork::wants::Panels>(car);
                        let open = panels.map(|p| p.all.map(|s| u8::from(s.angle > 0.3)));
                        let torn = damage.map(|d| (d.dents.len(), d.glass.map(u8::from), d.breaks.loose, d.breaks.torn));
                        info!(
                            "play: marked {model:?}: dents, glass, loose, torn {torn:?}, open {open:?}",
                            model = world.get::<Vehicle>(car).map(|v| &v.model)
                        );
                    }
                });
            }
            done = Some(near.is_some());
        }
        "dress" => {
            // A top of one colour, over whatever the wardrobe gave: it stays until the wardrobe is next used.
            let colour = u32::from_str_radix(word(1), 16).ok();
            if let Some(colour) = colour {
                commands.queue(move |world: &mut bevy::prelude::World| {
                    if let Some(mut wears) = world.get_mut::<oc_figures::wants::Wears>(me_id) {
                        wears.0.cloth = colour;
                        wears.0.top = oc_figures::looks::Top::Jacket;
                    }
                });
            }
            done = Some(colour.is_some());
        }
        "speaks" => {
            let text = line.splitn(3, ' ').nth(2).unwrap_or("").to_owned();
            let said = Say { who: "Harbour".into(), text, seconds: number(1, 5.0), kind: Spoken::Mission };
            commands.queue(move |world: &mut bevy::prelude::World| _ = world.write_message(said));
            done = Some(true);
        }
        "alight" => {
            // `alight near`: the nearest car round somebody on foot, and they turn to it; `alight wreck` has it burnt out at once, and
            // `alight look` only turns to it.
            let near = |c: &&Wagon| c.at.distance(w.me.at) < 30.0;
            let nearest = w.cars.iter().filter(near).min_by(|a, b| a.at.distance(w.me.at).total_cmp(&b.at.distance(w.me.at)));
            let nearest = nearest.filter(|_| matches!(word(1), "near" | "wreck" | "look"));
            if let Some(c) = nearest {
                play.look(&w, &mut hands, c.at);
                println!("play: alight: the car at {:.1}", c.at);
            }
            let car = if matches!(word(1), "near" | "wreck") { nearest.map(|c| c.id) } else { seated.map(|s| s.car) };
            if let Some(car) = car.filter(|_| word(1) != "look") {
                let wrecks = word(1) == "wreck";
                commands.queue(move |world: &mut bevy::prelude::World| {
                    let model = world.get::<oc_contract::Vehicle>(car).map(|v| v.model.clone());
                    if let Some(mut damage) = world.get_mut::<oc_vehicles::damage::Damage>(car) {
                        match model.filter(|_| wrecks) {
                            Some(model) => damage.wreck(oc_vehicles::facts::of(&model)),
                            None => damage.ignite(),
                        }
                    }
                });
            }
            done = Some(if word(1) == "look" { nearest.is_some() } else { car.is_some() });
        }
        // `census label`: how many live here and how many cars there are, the friends' among them, for the log.
        "strings" => {
            // `strings near` fails unless the string nearest the eye is hung; `strings near lit` also needs it lit (at night).
            let c = look.christmas.as_deref().copied().unwrap_or_default();
            let lit = word(2) == "lit";
            println!("play: strings near: {:.1} m away, hung {}, lit {}", c.near_distance, c.near_hung, c.near_lit);
            done = Some(c.near_chunk.is_some() && c.near_hung && (!lit || c.near_lit));
        }
        "census" => {
            let living = w.people.iter().filter(|p| !p.dead).count();
            let close = w.people.iter().filter(|p| !p.dead && p.at.distance(w.me.at) < 150.0).count();
            let of = |owner: &str| look.owned.iter().filter(|(_, o)| o.0 == owner).count();
            let (traffic, friends) = (of(oc_traffic::wants::TRAFFIC), of("net"));
            let by = |owner: &str| look.whose.iter().filter(|(o, dead)| !dead && o.0 == owner).count();
            let (crowd, puppets) = (by("people"), by("net"));
            println!(
                "play: census {}: {living} living, {close} of them within 150 m, {crowd} of the crowd, {puppets} of friends; {} cars, {traffic} of traffic, {friends} of friends",
                word(1),
                look.owned.iter().count()
            );
            if let Some(c) = look.walkers.as_deref() {
                println!("play: walkers {}: {} alive, {} within 40 m, nearest ahead {:.1} m", word(1), c.alive, c.near, c.nearest);
            }
            done = Some(true);
        }
        // `walker metres limit`: once a beach walker stands within those metres of the eye, the player is put six metres beside them,
        // facing them, so that their clothes can be seen; fails at the limit if none came.
        "walker" => {
            let c = look.walkers.as_deref().copied().unwrap_or_default();
            match c.closest {
                Some(at) if c.closest_d <= number(1, 80.0) => {
                    let eye = look.view.eye;
                    let away = Vec3::new(at.x - eye.x, 0.0, at.z - eye.z).normalize_or_zero();
                    let spot = at + Vec3::new(-away.z, 0.0, away.x) * 6.0;
                    let yaw = (at.x - spot.x).atan2(at.z - spot.z);
                    send.teleport.write(Teleport { who: me_id, at: Vec3::new(spot.x, at.y, spot.z), yaw });
                    done = Some(true);
                }
                _ => done = (t > number(2, 150.0)).then_some(false),
            }
        }
        // `season name`: the season setting changes as the player's own setting does (Automatic, Spring, Summer, Autumn or Winter), so a
        // change while the player looks can be played without the menu.
        "season" => {
            let index = oc_hud::settings::SEASONS.iter().position(|s| s.eq_ignore_ascii_case(word(1))).unwrap_or(0);
            commands.queue(move |world: &mut bevy::prelude::World| world.resource_mut::<oc_hud::wants::Settings>().season = index);
            done = Some(true);
        }
        // `day 26` sets the game day (counted from 0), so that a picture can stand in the last winter days: the lights are on then.
        "day" => {
            let day = number(1, 0.0) as u32;
            commands.queue(move |world: &mut bevy::prelude::World| world.resource_mut::<oc_contract::Clock>().day = day);
            done = Some(true);
        }
        "size" => {
            let size = number(1, 2.0) as usize;
            commands.queue(move |world: &mut bevy::prelude::World| world.resource_mut::<oc_hud::wants::Settings>().picture = size);
            done = Some(true);
        }
        // How fine the picture is made: 0, 1 or 2; and lines round things: `lines on`, `lines off`.
        "quality" => {
            let (quality, auto) = (number(1, 1.0).clamp(0.0, 2.0) as usize, word(2) == "auto");
            commands.queue(move |world: &mut bevy::prelude::World| {
                let mut settings = world.resource_mut::<oc_hud::wants::Settings>();
                (settings.quality, settings.auto, settings.thin) = (quality, auto, false);
            });
            done = Some(true);
        }
        "theft" if word(1) == "lock" => {
            // The nearest car of this model is locked and guarded, as if it stood at the kerb.
            let of = |c: &&Wagon| named(c, word(2));
            let near = w.cars.iter().filter(of).min_by(|a, b| a.at.distance(w.me.at).total_cmp(&b.at.distance(w.me.at)));
            if let Some(c) = near {
                let mut guard = oc_theft::locks::Guard::of(word(2), number(3, 1.0) as u32, false);
                guard.alarm |= word(4) == "alarm";
                commands.entity(c.id).try_insert((oc_theft::wants::Guarded(guard), Unstarted));
            }
            done = Some(near.is_some());
        }
        "theft" if word(1) == "bolt" => {
            // Everybody who drives has locked the door: a shade of paint nobody can see makes them somebody who does.
            commands.queue(|world: &mut bevy::prelude::World| {
                for mut v in world.query::<&mut Vehicle>().iter_mut(world) {
                    let old = v.paint;
                    if oc_theft::locks::grade(&v.model) > 0 && v.keeper == Keeper::Civilian && v.seats[0].is_some() {
                        v.paint = (0..64).map(|k| old ^ k).find(|p| crate::doors::bolts(&v.model, v.own ^ p)).unwrap_or(old);
                    }
                }
            });
            done = Some(true);
        }
        "theft" => {
            // The tool is there and is the one in hand; the lock has to be opened all the same.
            // `theft <tool> until-bolts`: the rehearsal answers the dial, and is switched off when the bolts begin (they are the player's).
            let tool = oc_theft::kit::Tool::ALL.into_iter().find(|t| format!("{t:?}").eq_ignore_ascii_case(word(1)));
            let until_bolts = word(2) == "until-bolts";
            if let Some(tool) = tool.filter(|_| first || !until_bolts) {
                commands.queue(move |world: &mut bevy::prelude::World| {
                    world.insert_resource(oc_theft::wants::Rehearsal(Some(tool)));
                    world.write_message(oc_theft::wants::Bought(tool));
                });
            }
            if until_bolts {
                let bolts = look.robs.as_ref().is_some_and(|r| r.describe().contains("Signs"));
                if bolts {
                    commands.queue(|world: &mut bevy::prelude::World| world.insert_resource(oc_theft::wants::Rehearsal(None)));
                    println!("play: rehearsal off, the bolts begin");
                }
                done = bolts.then_some(true);
            } else {
                done = Some(tool.is_some());
            }
        }
        "rob" => {
            // What one needs for a safe is in the pocket.
            commands.queue(|world: &mut bevy::prelude::World| {
                let mut r = world.resource_mut::<crate::join::rob::Robberies>();
                r.bought("rob-drill");
                r.bought("rob-charge");
            });
            done = Some(true);
        }
        "offers" => {
            let on = word(1) == "on";
            commands.queue(move |world: &mut bevy::prelude::World| world.insert_resource(crate::limit::Offers(on)));
            done = Some(true);
        }
        "streets" => {
            let streets = oc_hud::settings::STREETS.iter().position(|s| s.eq_ignore_ascii_case(word(1))).unwrap_or(0);
            commands.queue(move |world: &mut bevy::prelude::World| world.resource_mut::<oc_hud::wants::Settings>().streets = streets);
            done = Some(true);
        }
        "lines" => {
            let on = word(1) != "off";
            commands.queue(move |world: &mut bevy::prelude::World| world.resource_mut::<oc_hud::wants::Settings>().outline = on);
            done = Some(true);
        }
        "small-map" => {
            let seldom = word(1) == "seldom";
            commands.queue(move |world: &mut bevy::prelude::World| world.insert_resource(oc_hud::wants::MapSeldom(seldom)));
            done = Some(true);
        }
        "shaders" => done = Some(look.shaders.as_deref().is_none_or(|s| s.faults().is_empty())),
        "ending" => {
            // Every system writes down what it knows, and reads it again with the end of the story in it.
            if first {
                commands.queue(|world: &mut bevy::prelude::World| _ = world.write_message(Saving));
            } else if t > 0.4 {
                let over = serde_json::json!({ format!("fine-print/{}", if word(1) == "burnt" { "burn" } else { "sign" }): 1 });
                commands.queue(move |world: &mut bevy::prelude::World| {
                    world.resource_mut::<SaveParts>().0.insert(oc_missions::plugin::MISSIONS.into(), over);
                    world.write_message(Restored);
                });
                done = Some(true);
            }
        }
        "gate" => {
            // The front door nearest to the player.
            let open = look.doors.as_ref().and_then(|d| d.open_at(w.me.at));
            let is = open.is_some_and(|o| if word(1) == "open" { o > 0.9 } else { o == 0.0 });
            done = if is { Some(true) } else { (t > number(2, 3.0)).then_some(false) };
            if done == Some(false) {
                println!("the door here is {open:?} open");
            }
        }
        "storey" => {
            // So high over the ground the player's feet are.
            let is = (w.me.at.y - number(1, 0.0)).abs() < 1.0;
            done = if is { Some(true) } else { (t > number(2, 3.0)).then_some(false) };
            if done == Some(false) {
                println!("the player is at {:?}", w.me.at);
            }
        }
        "officers" if word(1) == "inside" => {
            // `officers inside 90 barber`: one officer on foot stands within the room of that name, as the room table has it, within so
            // many seconds. A radius would count an officer in the street outside.
            let rect = oc_interiors::rooms().into_iter().find(|r| r.name == word(3)).map(|r| (r.low, r.high));
            let inside = rect.is_some_and(|(lo, hi)| {
                w.people.iter().any(|p| {
                    p.role == Role::Officer
                        && !p.dead
                        && p.seated.is_none()
                        && (lo.x..=hi.x).contains(&p.at.x)
                        && (lo.y..=hi.y).contains(&p.at.z)
                })
            });
            done = if inside { Some(true) } else { (t > number(2, 90.0)).then_some(false) };
            if done == Some(false) {
                let near: Vec<Vec3> = w.people.iter().filter(|p| p.role == Role::Officer && !p.dead).map(|p| p.at).collect();
                println!("officers inside {:?} never came; officers at {near:?}", rect);
            }
        }
        "officers" => {
            // `officers here 60`: one stands on the storey of the player within so many seconds. `officers street 60`: nobody is above.
            let on_foot = || w.people.iter().filter(|p| p.role == Role::Officer && !p.dead && p.seated.is_none());
            let near = |p: &&Man| flat(p.at).distance(flat(w.me.at)) < 45.0;
            let is = match word(1) {
                "here" => on_foot().filter(near).any(|p| (p.at.y - w.me.at.y).abs() < 1.5),
                _ => on_foot().all(|p| p.at.y < 4.0),
            };
            done = if is { Some(true) } else { (t > number(2, 3.0)).then_some(false) };
            if done == Some(false) {
                println!("officers on foot at {:?}", on_foot().map(|p| p.at).collect::<Vec<_>>());
            }
        }
        "partner" => {
            let friend = look.partner.as_ref().and_then(|p| p.who());
            if word(1) == "meet" {
                // Up to them and turned towards them, from the side the player is on.
                let them = friend.and_then(|f| look.people.get(f).ok()).map(|p| p.1.at);
                if let Some(at) = them {
                    let off = (w.me.at - at).with_y(0.0).normalize_or(Vec3::Z);
                    send.teleport.write(Teleport { who: me_id, at: at + off * 1.4, yaw: (-off.x).atan2(-off.z) });
                }
                done = Some(them.is_some());
            } else if word(1) == "hurt" {
                commands.queue(move |world: &mut bevy::prelude::World| {
                    if let Some(mut health) = friend.and_then(|f| world.get_mut::<Health>(f)) {
                        health.now = 10.0;
                    }
                });
                done = Some(friend.is_some());
            } else if word(1) == "cab" {
                // Beside the cab that was rung for, on its right.
                let marks = look.blips.0.iter().filter(|b| b.0.ends_with("cab")).map(|b| b.1.at);
                let mark = marks.min_by(|a, b| a.distance(w.me.at).total_cmp(&b.distance(w.me.at)));
                let near = |at: Vec3| w.cars.iter().min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)));
                if let Some(c) = mark.and_then(near) {
                    let side = Vec2::new(-c.yaw.cos(), c.yaw.sin()) * (c.half.x + 1.2);
                    place = Some((flat(c.at) + side, c.yaw));
                }
                done = if place.is_some() { Some(true) } else { (t > 3.0).then_some(false) };
            } else if word(1) == "watch" {
                let at = friend.and_then(|f| look.people.get(f).ok()).map(|p| p.1.at);
                if let Some(at) = at {
                    play.look(&w, &mut hands, at + Vec3::Y);
                }
                done = (t > number(2, 1.0)).then_some(at.is_some());
            } else if word(1) == "to" {
                let at = Vec2::new(number(2, 0.0), number(3, 0.0));
                commands.queue(move |world: &mut bevy::prelude::World| _ = world.write_message(oc_hud::wants::SetMarker(Some(at))));
                done = Some(true);
            } else if word(1) == "guilty" || word(1) == "aims" {
                let others = w.people.iter().filter(|p| Some(p.id) != friend && !p.dead && p.seated.is_none() && p.role != Role::Player);
                let near = others.min_by(|a, b| a.at.distance(w.me.at).total_cmp(&b.at.distance(w.me.at)));
                let aims = word(1) == "aims";
                if let Some(p) = near.filter(|_| aims) {
                    play.look(&w, &mut hands, p.at + Vec3::Y * 1.2);
                }
                let near = near.map(|p| p.id);
                commands.queue(move |world: &mut bevy::prelude::World| {
                    if let Some(mut person) = near.filter(|_| !aims).and_then(|p| world.get_mut::<Person>(p)) {
                        person.role = Role::Criminal;
                    }
                });
                done = (!aims || t > number(2, 1.0)).then_some(near.is_some());
            } else {
                let them = friend.and_then(|f| look.people.get(f).ok());
                let (at, rides, limp) = them.map_or((None, None, false), |p| (Some(p.1.at), p.4.map(|s| s.car), *p.3 == Act::Limp));
                let mine = w.me.seated.map(|s| s.car);
                let is = match word(1) {
                    "near" => at.is_some_and(|a| a.distance(w.me.at) < 5.0),
                    "rides" => rides.is_some() && rides == mine,
                    "walks" => at.is_some() && rides.is_none(),
                    "down" => limp,
                    "drives" => {
                        rides.is_some() && rides == mine && look.partner.as_ref().is_some_and(|p| mine.is_some_and(|c| p.drives(c)))
                    }
                    "wheel" => rides.is_some() && look.partner.as_ref().is_some_and(|p| rides.is_some_and(|c| p.drives(c))),
                    "after" => rides.is_some() && rides != mine && at.is_some_and(|a| a.distance(w.me.at) < 45.0),
                    "fights" => look.partner.as_ref().is_some_and(|p| p.fights()),
                    "covers" => look.partner.as_ref().is_some_and(|p| p.covers()),
                    "picks" => look.partner.as_ref().is_some_and(|p| p.picks()),
                    "lures" => look.partner.as_ref().is_some_and(|p| p.lures()),
                    "aboard" => look.partner.as_ref().is_some_and(|p| p.aboard()),
                    "eats" => look.partner.as_ref().is_some_and(|p| p.eats()),
                    "sits" => look.sitting.as_ref().is_some_and(|s| s.together()),
                    "ducks" => them.is_some_and(|p| *p.3 == Act::Cover),
                    _ => friend.is_none(),
                };
                done = if is { Some(true) } else { (t > number(2, 6.0)).then_some(false) };
                if done == Some(false) {
                    println!("the friend is at {at:?}, in {rides:?}, limp {limp}; the player at {:?} in {mine:?}", w.me.at);
                }
            }
        }
        "sits" => {
            let is = look.sitting.as_ref().is_some_and(|s| s.sits()) != (word(1) == "no");
            done = if is { Some(true) } else { (t > number(2, 4.0)).then_some(false) };
        }
        "told" => {
            // Heard at any time since the script began, so that neither of two has to be there first.
            let word = word(1).to_lowercase();
            let is = play.heard.iter().any(|h| h.1.ends_with(&word));
            done = if is { Some(true) } else { (t > number(2, 60.0)).then_some(false) };
        }
        "say" => {
            let text = line.split_once(' ').map_or("", |(_, text)| text).trim().to_owned();
            send.party.write(oc_hud::party::PartyOrder::Say(text));
            done = Some(true);
        }
        // `friend wire 30`: what went over the wire while it waited, and the ping.
        "friend" if word(1) == "wire" => {
            let over = number(2, 10.0);
            if first {
                commands.queue(|world: &mut bevy::prelude::World| wire::mark(world));
            }
            done = (t > over).then(|| {
                commands.queue(move |world: &mut bevy::prelude::World| wire::report(world, over));
                true
            });
        }
        "friend" => {
            // Their figure where it is here; far off there is none, and only the place is known.
            let figure = look.friends.iter().next().map(|(b, s, wears)| coop::Figure {
                at: b.at,
                yaw: b.yaw,
                velocity: b.velocity,
                car: s.map(|s| s.car),
                cloth: wears.map(|w| w.0.cloth),
            });
            let friend = figure.or_else(|| {
                let other = look.party.0.iter().find(|f| f.number != mine)?;
                Some(coop::Figure { at: other.at, yaw: 0.0, velocity: Vec3::ZERO, car: None, cloth: None })
            });
            let car = friend.and_then(|f| f.car).and_then(|c| w.cars.iter().find(|w| w.id == c));
            let near = |at: Vec3| at.distance(w.me.at) < 200.0;
            let seen = coop::Seen {
                friend,
                me: w.me.at,
                my_car: w.me.seated.map(|s| s.car),
                health: w.me.health,
                car: car.map(|c| (c.at, c.yaw, c.half.x)),
                life: (
                    look.owned.iter().filter(|(b, o)| o.0 == oc_traffic::wants::TRAFFIC && near(b.at)).count(),
                    w.people.iter().filter(|p| !p.dead && near(p.at)).count(),
                ),
            };
            let words: Vec<&str> = line.split_whitespace().collect();
            let does = coop::step(&mut mate, &words, &seen, t, w.dt, first);
            place = does.place.or(place);
            if let Some(at) = does.look {
                play.look(&w, &mut hands, at);
            }
            if let Some(text) = does.say {
                play.say(w.clock.seconds, text);
            }
            done = does.done;
        }
        // `handed theirs`: picks the nearest car a friend drives for, on the move. `handed look`: turns to it and writes how it is
        // doing; fails if it has gone or nobody is at its wheel.
        "handed" if word(1) == "theirs" => {
            let far = |c: &Wagon| c.at.distance(w.me.at);
            let driven = |c: &&Wagon| c.afar && c.half.x > 0.6 && c.vehicle.seats[0].is_some() && c.velocity.length() > 4.0;
            let near = w.cars.iter().filter(driven).filter(|c| far(c) < number(2, 30.0)).min_by(|a, b| far(a).total_cmp(&far(b)));
            if let Some(car) = near {
                watched.tail.take(car.id);
                println!("play: handed: a {} at {:.1}, {:.0} m off", car.vehicle.model, car.at, far(car));
            }
            done = if near.is_some() { Some(true) } else { (t > 120.0).then_some(false) };
        }
        "handed" => {
            let car = watched.tail.car.and_then(|car| w.cars.iter().find(|c| c.id == car));
            if let Some(c) = car {
                // A little to one side of it: the player's own figure stands in the middle of the picture.
                let aside = w.view.eye + Quat::from_rotation_y(0.2) * (c.at - w.view.eye);
                play.look(&w, &mut hands, aside + Vec3::Y * c.half.y);
                if t >= number(2, 0.3) {
                    let driver = if c.vehicle.seats[0].is_some() { "a driver" } else { "NOBODY at the wheel" };
                    let kept = if c.afar { "there" } else { "here" };
                    let speed = c.velocity.length();
                    println!(
                        "play: handed: {speed:.1} m/s, {:.0} m off, {driver}, kept {kept}; {}",
                        c.at.distance(w.me.at),
                        watched.tail.told()
                    );
                }
            }
            done = match car {
                Some(c) => (t >= number(2, 0.3)).then_some(c.vehicle.seats[0].is_some()),
                None => {
                    println!("play: handed: the car has gone; {}", watched.tail.told());
                    Some(false)
                }
            };
        }
        "watch" if matches!(word(1), "cars" | "people") => {
            let (reach, model) = (number(2, 30.0), word(3));
            let near = |at: Vec3| at.distance(w.me.at) < reach;
            let many = if word(1) == "cars" {
                // `still`: those that stand with nobody in them, so that only what is set moving moves.
                let is = |c: &Wagon| match model {
                    "" | "any" => true,
                    "still" => c.velocity.length() < 0.1 && c.vehicle.seats.iter().all(Option::is_none),
                    name => c.vehicle.model.starts_with(name),
                };
                let right = |c: &&Wagon| near(c.at) && is(c);
                watched.take(w.cars.iter().filter(right).map(|c| (c.id, c.at)))
            } else {
                let right = |p: &&Man| near(p.at) && p.role != Role::Player && p.id != me_id;
                watched.take(w.people.iter().filter(right).map(|p| (p.id, p.at)))
            };
            let wanted = words.get(4).and_then(|n| n.parse::<usize>().ok());
            play.say(w.clock.seconds, format!("watches {many} {}", word(1)));
            done = Some(wanted.map_or(many > 0, |n| many == n));
        }
        "kept" => {
            done = (t > number(1, 5.0)).then(|| {
                let (is, text) = watched.kept();
                play.say(w.clock.seconds, text);
                is
            });
        }
        "moved" => {
            let (far, limit) = (watched.moved(), number(2, 10.0));
            done = if far >= number(1, 2.0) { Some(true) } else { (t > limit).then_some(false) };
            if done.is_some() {
                play.say(w.clock.seconds, format!("the watched have moved {far:.1} m"));
            }
        }
        "roll" => {
            let empty = |c: &&Wagon| !c.afar && c.motion != Motion::Guided && c.half.x > 0.6 && c.vehicle.seats.iter().all(Option::is_none);
            let far = |c: &Wagon| c.at.distance(w.me.at);
            if let Some(car) = w.cars.iter().filter(empty).min_by(|a, b| far(a).total_cmp(&far(b))) {
                let (id, speed, way) = (car.id, number(1, 9.0), Vec3::new(car.yaw.sin(), 0.0, car.yaw.cos()));
                watched.take(std::iter::once((id, car.at)));
                play.say(w.clock.seconds, format!("rolls a {} at {:.0}", car.vehicle.model, flat(car.at)));
                commands.queue(move |world: &mut bevy::prelude::World| {
                    if let Some(mut motion) = world.get_mut::<Motion>(id) {
                        *motion = Motion::Free;
                    }
                    if let Some(mut body) = world.get_mut::<Body>(id) {
                        body.velocity = way * speed;
                    }
                });
                done = Some(true);
            } else {
                done = Some(false);
            }
        }
        "place" => {
            place = Some((to, number(3, 0.0).to_radians()));
            done = Some(true);
        }
        "box-front" => {
            // `box-front <home> [metres] [degrees]`: in front of the money box of that home, looking at it, as a player would stand to
            // use it. With degrees, the player stands that far round from the box's front, looking at it from the side: the box shows
            // beside the figure in a picture (the camera is behind him), and the prompt still holds within 60 degrees.
            if let Some(s) = oc_economy::strongbox::spot(word(1)) {
                let theta = s.yaw + number(3, 0.0).to_radians();
                let out = Vec2::new(theta.sin(), theta.cos());
                place = Some((s.at + out * number(2, 1.0), theta + std::f32::consts::PI));
                info!("box-front {} at {:.2} {:.2} facing {:.2}", word(1), s.at.x, s.at.y, s.yaw);
            }
            done = Some(place.is_some());
        }
        "air" => {
            let (id, at) = (word(1).to_owned(), Vec3::new(number(2, 0.0), number(3, 100.0), number(4, 0.0)));
            let (yaw, speed) = (number(5, 0.0).to_radians(), number(6, 0.0));
            commands.queue(move |world: &mut bevy::prelude::World| _ = crate::join::air::aloft(world, me_id, &id, at, yaw, speed));
            done = Some(true);
        }
        "air-visitor" => {
            play.made.drain(..).for_each(|e| commands.entity(e).try_despawn());
            if word(1) == "off" {
                done = Some(true);
            } else if let Some(kind) = AIRCRAFT.iter().position(|id| *id == word(1)) {
                let entity = commands.spawn_empty().id();
                let mode = word(2);
                let (air, parked) = (mode == "air", mode == "parked");
                commands.queue(move |world: &mut bevy::prelude::World| {
                    let hangar = world.resource::<Hangar>().clone();
                    let spec = &hangar.0[kind].spec;
                    let at = if !air && spec.id == "pelican_seaplane" {
                        Vec3::new(740.0, SEA, -120.0)
                    } else {
                        Vec3::new(
                            RUNWAY_X,
                            if air {
                                40.0
                            } else if spec.is_heli() && !parked {
                                0.55
                            } else {
                                0.0
                            },
                            0.0,
                        )
                    };
                    let paint = 0xe7b14b;
                    if parked {
                        let craft = Aircraft::new(kind, AirCraft::new(at, 0.0));
                        world.entity_mut(entity).insert(craft.bundle(&hangar, paint, Keeper::Civilian));
                    } else {
                        let speed = if air { spec.cruise } else { 3.5 };
                        let way = [at, at + Vec3::Z * 150.0].map(|at| Point { at, speed, stay: 0.0 });
                        let flight = Visit::new(spec, way.to_vec());
                        let body = Body { at, yaw: flight.yaw, velocity: flight.velocity(), half: Vec3::new(1.0, 1.0, 2.0) };
                        world.entity_mut(entity).insert((Visitor { kind, paint, flight, moving: default() }, body, Owner("script")));
                    }
                });
                play.made.push(entity);
                done = Some(matches!(mode, "air" | "ground" | "parked"));
            } else {
                done = Some(false);
            }
        }
        "boat" => {
            if first {
                play.made.drain(..).for_each(|e| commands.entity(e).try_despawn());
                let at = Vec3::new(number(2, 0.0), SEA, number(3, 0.0));
                let yaw = number(4, 0.0).to_radians();
                let mut new = || commands.spawn_empty().id();
                // With `empty` nobody sits in it, and the player can take the helm.
                let crew: Vec<Entity> = (0..if word(5) == "empty" { 0 } else { 4 }).map(|_| new()).collect();
                let entity = new();
                let (owner, model) = ("script", word(1).into());
                send.car.write(MakeCar { entity, owner, model, paint: 0xc8482e, keeper: Keeper::Player, at, yaw, motion: Motion::Free });
                play.made.push(entity);
                for (seed, entity) in (11..).zip(crew.iter().copied()) {
                    send.person.write(MakePerson { entity, owner, role: Role::Civilian, seed, at, yaw });
                }
                play.made.extend(crew);
            } else if let Some((car, crew)) = play.made.split_first() {
                let sits = |who: Entity| w.people.iter().any(|p| p.id == who && p.seated.is_some());
                let left: Vec<(u8, Entity)> = (0..).zip(crew.iter().copied()).filter(|c| !sits(c.1)).collect();
                if t < 1.0 {
                    send.get_in.write_batch(left.iter().map(|&(seat, who)| GetIn { who, car: *car, seat, force: false }));
                } else {
                    // There are not four seats in every boat.
                    play.say(now, format!("{} with {} aboard", word(1), crew.len() - left.len()));
                    left.iter().for_each(|c| commands.entity(c.1).try_despawn());
                    done = Some(crew.is_empty() || left.len() < crew.len());
                }
            }
        }
        "door" => {
            play.door = (word(1) != "off").then(|| (number(1, 25.0).to_radians(), number(2, 4.0), None));
            done = Some(true);
        }
        "side" => {
            play.side = (word(1) != "off").then(|| (number(1, 90.0).to_radians(), number(2, 2.6)));
            done = Some(true);
        }
        "cam" => {
            play.cam = (word(1) != "off").then(|| {
                let (yaw, pitch) = (number(4, 0.0).to_radians(), number(5, 0.0).to_radians());
                let forward = Vec3::new(yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos());
                (Vec3::new(number(1, 0.0), number(2, 0.0), number(3, 0.0)), forward)
            });
            play.cam_hand = false;
            done = Some(true);
        }
        "cam-at" => {
            // `cam-at hand 20`: waits up to that many seconds for someone of the crew to be on the ladder or the deck, then follows them.
            if first {
                (play.cam_hand, play.cam_found) = (word(1) == "hand", false);
            }
            done = if word(1) != "hand" {
                Some(false)
            } else if play.cam_found {
                Some(true)
            } else if t >= number(2, 20.0) {
                Some(false)
            } else {
                None
            };
        }
        "die" => {
            // A blow that kills, as the ring's `with=die` gives: combat makes the player dead, drops the weapons and turns them over.
            // Setting the health alone does nothing. `guard off` first, or the guard puts the health back full every frame.
            let at = w.me.at + Vec3::Y * 1.2;
            send.hurt.write(Hurt { who: w.me.id, by: None, amount: 900.0, how: Harm::Fall, at, push: Vec3::ZERO });
            done = Some(true);
        }
        "hour" => {
            send.sky.write(SkyOrder { hour: Some(number(1, 12.0)), weather: None, seconds: 0.0 });
            done = Some(true);
        }
        "films" => {
            look.films_off.0 = word(1) == "off";
            done = Some(true);
        }
        "film" => {
            // `film name 12` begins at the twelfth second, as the cast, camera, light and music are then.
            match words.get(2).and_then(|w| w.parse::<f32>().ok()) {
                Some(at) => {
                    send.seek.write(Seek { id: word(1).into(), at });
                }
                None => {
                    send.roll.write(Roll(word(1).into()));
                }
            }
            done = Some(true);
        }
        "live-film" => {
            // A debug look: the director films the nearest pair who talk, or else the nearest walker, for this many seconds.
            let seconds = number(1, 10.0);
            if first {
                send.live_film.write(LiveFilmOrder { seconds });
            }
            done = (t >= seconds).then_some(true);
        }
        "film-stills" => {
            // One picture from the middle of each shot, as `name-shot.png`; nothing else of the film is played.
            if first {
                send.stills.write(Stills(word(1).into()));
                play.stills_begun = false;
            }
            let showing = &look.showing;
            if showing.on || showing.stills > 0 {
                play.stills_begun = true;
            }
            if showing.still && showing.black < 0.01 && showing.picture.is_some() && showing.number != play.still_number {
                play.still_number = showing.number;
                if let Some(image) = output.as_ref().and_then(|o| o.image.clone()) {
                    let (path, pending) = (play.dir.join(format!("{}-{}.png", showing.id, showing.shot)), play.pending.clone());
                    pending.fetch_add(1, Ordering::SeqCst);
                    commands.spawn(Screenshot::image(image)).observe(move |shot: On<ScreenshotCaptured>| {
                        smoke::save_apart(&shot.image, path.clone(), pending.clone(), |written| {
                            if let Err(e) = written {
                                println!("play: {e}");
                            }
                        });
                    });
                }
            }
            done = if play.stills_begun && !showing.on && showing.stills == 0 {
                Some(true)
            } else {
                (t > 60.0).then(|| {
                    println!("play: film-stills of {} did not finish in 60 s", word(1));
                    false
                })
            };
        }
        "new-game" => {
            send.new_game.write(NewGame);
            done = Some(true);
        }
        "weather" => {
            // Snow at once lies there already, and other weather at once finds none; with some seconds one sees it come and go.
            send.sky.write(SkyOrder { hour: None, weather: Some(word(1).into()), seconds: number(2, 0.0) });
            done = Some(true);
        }
        "give" => {
            // A weapon, part or kit that the game knows; money is `cash`, not `give cash`. A name that is none of them fails the step.
            let weapon = word(1);
            let known = matches!(weapon, "medkit" | "armour" | "vest" | "plates" | "ammo")
                || oc_combat::parts::part(weapon).is_some()
                || oc_combat::weapons::find(weapon).is_some();
            if known {
                send.give.write(GiveWeapon { who: me_id, weapon: weapon.into(), rounds: number(2, 0.0) as u32 });
            }
            done = Some(known);
        }
        "cash" => {
            send.pay.write(Pay { amount: number(1, 0.0) as i64, why: "script".into() });
            done = Some(true);
        }
        // A script for the hacking says so first: without it the game has no hacking, and the steps would fail for no clear reason.
        "early" => {
            let on = crate::systems::early();
            if !on {
                play.say(now, "NEEDS OPENCITY_EARLY=1: the hacking is off without it");
                // Nothing after it can pass, so the rest of the script is not played.
                play.steps.clear();
            }
            done = Some(on);
        }
        "dirty" => {
            // Dirty money as a crime pays it: into the purse, where no shop takes it.
            send.dirty.write(Dirty { amount: number(1, 0.0) as i64, why: "script".into() });
            done = Some(true);
        }
        "hideout" => {
            // `hideout clear <id>`: its people are taken out of sight (the group is gone), and the hideout reports it cleared by its own
            // state; the books hear of that news. Through the world: `act` already reads the news from this crate (prowl).
            let hideout = words.get(2).map(|w| w.to_string()).unwrap_or_default();
            commands.queue(move |world: &mut bevy::prelude::World| {
                world.write_message(oc_hideouts::wants::ClearHideout { hideout });
            });
            done = Some(true);
        }
        "heat" => {
            // Heat on the hottest criminal place, as a crime or a complaint puts it: the rules bring the letter, the watch, the warrant or the raid.
            send.heat.write(Heat { amount: number(1, 0.0) as i64 });
            done = Some(true);
        }
        "purse" => {
            let cash = look.wallet.cash;
            done = if cash == number(1, 0.0) as i64 { Some(true) } else { (t > number(2, 5.0)).then_some(false) };
            if done == Some(false) {
                play.status(&w, cash, look.wallet.dirty);
            }
        }
        // The player has no star now. Logged as `STARS now n`, next to the changes of the stars that the log already tells.
        "nostars" => {
            play.say(now, format!("STARS now {}", look.wanted.stars));
            done = Some(look.wanted.stars == 0);
        }
        "stars" => {
            // `SetStars` only ever adds some.
            let stars = number(1, 1.0) as u8;
            if stars == 0 {
                send.calm.write(oc_police::wants::ClearStars);
            } else {
                send.stars.write(oc_police::wants::SetStars { stars });
            }
            done = Some(true);
        }
        "mark" => {
            play.mark = Some([look.wallet.cash, look.wallet.account, look.wallet.dirty, i64::from(w.wanted.stars)]);
            println!(
                "mark: cash {} account {} dirty {} stars {}",
                look.wallet.cash, look.wallet.account, look.wallet.dirty, w.wanted.stars
            );
            done = Some(true);
        }
        "watch" => {
            // `watch courier|victim|robber|officer|raid [seconds] [within] [metres]`: the player stands `metres` from the nearest one (5 by
            // default), on ground that is not inside anything, facing it. `victim` is the nearest bag on the ground (where a courier fell).
            // Waited for up to the seconds (3 by default), and taken only once it is within `within` metres (any distance by default). Nobody
            // of that kind in time, or no ground to stand on: the step fails, and so does the script.
            let fits = |m: &&Man| match word(1) {
                "courier" => look.carriers.contains(m.id) && !m.dead,
                "robber" => look.thieves.contains(m.id) && !m.dead,
                "officer" => m.role == Role::Officer && !m.dead && m.seated.is_none(),
                "raid" => look.raiders.contains(m.id) && !m.dead,
                _ => false,
            };
            let mut target = w.people.iter().filter(fits).map(|m| m.at).min_by(|a, b| a.distance(w.me.at).total_cmp(&b.distance(w.me.at)));
            if word(1) == "victim" {
                target = look.bags.iter().map(|t| t.translation).min_by(|a, b| a.distance(w.me.at).total_cmp(&b.distance(w.me.at)));
            }
            let within = number(3, f32::MAX);
            match target {
                Some(at) if flat(at).distance(flat(w.me.at)) <= within => {
                    let metres = number(4, 5.0);
                    let spot = [metres, 8.0, 12.0, 20.0, 30.0].into_iter().find_map(|d| {
                        (0..12)
                            .map(|k| flat(at) + Vec2::from_angle(k as f32 * std::f32::consts::TAU / 12.0) * d)
                            .find(|p| !oc_people::streets::in_solid(&w.game.solids, *p, at.y))
                    });
                    place = spot.map(|p| {
                        let face = flat(at) - p;
                        (p, face.x.atan2(face.y))
                    });
                    if place.is_none() {
                        println!("watch {}: no ground to stand on {metres} m from it at {at:?}", word(1));
                    }
                    done = place.is_some().then_some(true).or((t > number(2, 3.0)).then_some(false));
                }
                _ => done = (t > number(2, 3.0)).then_some(false),
            }
            if done == Some(false) {
                let seen: Vec<(Vec3, bool)> = w.people.iter().filter(fits).map(|m| (m.at, m.dead)).collect();
                println!("watch {}: nobody of that kind in time; candidates {seen:?}", word(1));
            }
        }
        "bribe" => {
            // `bribe no|yes`: the next bribe at a front is refused, or paid, whatever the dice say. Set once, then the bribe takes it.
            let refuse = word(1) == "no";
            commands.queue(move |world: &mut bevy::prelude::World| {
                if let Some(mut l) = world.get_resource_mut::<oc_laundry::plugin::Laundering>() {
                    l.0.next_refusal = Some(refuse);
                }
            });
            done = Some(true);
        }
        "strike" => {
            // Shots that never miss, to see what comes after many deaths.
            let mut near: Vec<&Man> = w.people.iter().filter(|m| !m.dead && m.role == role(word(1)) && m.id != me_id).collect();
            near.sort_by(|a, b| a.at.distance(w.me.at).total_cmp(&b.at.distance(w.me.at)));
            for m in near.into_iter().filter(|m| m.at.distance(w.me.at) < number(3, 60.0)).take(number(2, 1.0) as usize) {
                let at = m.at + Vec3::Y * 1.2;
                send.hurt.write(Hurt { who: m.id, by: Some(me_id), amount: 500.0, how: Harm::Shot, at, push: Vec3::ZERO });
            }
            done = Some(true);
        }
        "blast" => {
            if let Some(car) = w.car() {
                let blast = Alarm { at: car.at, kind: AlarmKind::Blast, by: None, reach: 60.0 };
                send.alarm.write_batch(std::iter::repeat_n(blast, number(1, 1.0) as usize));
            }
            done = Some(true);
        }
        "tip" => {
            // As a hard hit in the side of the nearest car would.
            let near = w
                .cars
                .iter()
                .filter(|c| word(2).is_empty() || named(c, word(2)))
                .min_by(|a, b| a.at.distance(w.me.at).total_cmp(&b.at.distance(w.me.at)));
            if let Some(c) = near {
                // To the left, or where no other car would hold it up.
                let (ahead, left) = (Vec2::new(c.yaw.sin(), c.yaw.cos()), Vec2::new(c.yaw.cos(), -c.yaw.sin()));
                let held = |side: f32| {
                    w.cars.iter().filter(|o| o.id != c.id).any(|o| {
                        let d = flat(o.at - c.at);
                        (0.5..5.0).contains(&(d.dot(left) * side)) && d.dot(ahead).abs() < c.half.z + o.half.z
                    })
                };
                let side = if held(1.0) && !held(-1.0) { -1.0 } else { 1.0 };
                let change = Vec3::new(left.x, 0.0, left.y) * side * number(1, 9.0);
                send.shove.write(oc_vehicles::wants::Shove { who: c.id, change, spin: 0.0 });
            }
            play.tipped = near.map(|c| c.id);
            done = Some(near.is_some());
        }
        "stopped-log" => {
            // What the camera is set from: the car a car stop landed on, its place and heading, its bonnet (the angle of its panel,
            // over 0.3 is open) and where its driver is. Logged at once, so that `beside front stopped OUT ASIDE` can be checked against it.
            let car = look.last_stop.as_ref().and_then(|l| l.0);
            match w.cars.iter().find(|c| Some(c.id) == car) {
                None => done = Some(false),
                Some(c) => {
                    let (id, at, yaw) = (c.id, c.at, c.yaw);
                    let driver = c.vehicle.seats[0];
                    let speed = c.velocity.length();
                    let (model, blinker) = (c.vehicle.model.clone(), c.vehicle.blinker);
                    commands.queue(move |world: &mut bevy::ecs::world::World| {
                        let bonnet = world.get::<oc_bodywork::wants::Panels>(id).map(|p| p.all[oc_bodywork::BONNET].angle);
                        // Whether the model has a bonnet the code knows how to open (its shape plan has a panel for it).
                        let joint = world.get_resource::<oc_bodywork::wants::Shapes>().map(|s| s.0.get(&model).is_some_and(|s| s.plan.panels[oc_bodywork::BONNET].is_some()));
                        // The driver who got out of the car (the seat is empty by now), followed by the stop itself.
                        let out = world.resource::<crate::hacking::Stopping>().driver();
                        let seat = out.and_then(|d| world.get::<Body>(d).map(|b| (d, b.at)));
                        let walk = out.and_then(|d| world.get::<Walk>(d).map(|w| (w.speed, w.way)));
                        let seated = out.is_some_and(|d| world.get::<oc_contract::Seated>(d).is_some());
                        let motion = world.get::<oc_contract::Motion>(id).copied();
                        let pedals = world.get::<oc_contract::Pedals>(id).copied();
                        info!(
                            "play: stopped-log t {:.2} car {id:?} model {model} bonnet joint {joint:?} at {at:?} yaw {yaw:.3} speed {speed:.2} hazards {blinker} motion {motion:?} pedals {pedals:?} seat0 {driver:?} seated {seated} driver {seat:?} walk {walk:?} bonnet angle {bonnet:?}",
                            world.resource::<oc_contract::Clock>().seconds
                        );
                    });
                    done = Some(true);
                }
            }
        }
        "beside" => {
            // On foot at one side of the nearest car, looking at it.
            let of = |c: &&Wagon| word(2).is_empty() || named(c, word(2));
            let near = w.cars.iter().filter(of).min_by(|a, b| a.at.distance(w.me.at).total_cmp(&b.at.distance(w.me.at)));
            if let Some(c) = near {
                let (ahead, left) = (Vec3::new(c.yaw.sin(), 0.0, c.yaw.cos()), Vec3::new(c.yaw.cos(), 0.0, -c.yaw.sin()));
                // Or so much farther out, and so far to the left of it.
                let (out, aside) = (number(3, 0.0), number(4, 0.0));
                let to = match word(1) {
                    "left" => left * (c.half.x + 0.8 + out),
                    "right" => -left * (c.half.x + 0.8 + out),
                    "front" => ahead * (c.half.z + 0.7 + out) + left * aside,
                    _ => -ahead * (c.half.z + 0.7 + out) + left * aside,
                };
                place = Some((flat(c.at + to), (-to.x).atan2(-to.z)));
            }
            done = Some(near.is_some());
        }
        "quiet" => {
            // `quiet`: no subtitles and no tip cards for the rest of the play, so that the street's remarks do not cover a picture.
            // `quiet on` again shows them. Change detection is bypassed, so the player's saved settings are not written.
            let on = word(1) != "off";
            commands.queue(move |world: &mut bevy::prelude::World| {
                world.resource_mut::<oc_hud::wants::Hush>().0 = on;
                let mut settings = world.resource_mut::<oc_hud::wants::Settings>();
                let settings = settings.bypass_change_detection();
                settings.subtitles = !on;
                settings.tips = !on;
            });
            done = Some(true);
        }
        "no" => {
            // `no calls`: the phone does not ring for the rest of the play (a picture of a house is not a call).
            if let Some(phone) = look.phone.as_deref_mut().filter(|_| word(1) == "calls") {
                phone.quiet = true;
            }
            // `no tips`: no tip card for the rest of the play. Change detection is bypassed, so the player's saved settings are not written.
            if word(1) == "tips" {
                commands.queue(|world: &mut bevy::prelude::World| {
                    world.resource_mut::<oc_hud::wants::Settings>().bypass_change_detection().tips = false;
                });
            }
            done = Some(true);
        }
        "guard" => {
            play.guard = word(1) != "off";
            done = Some(true);
        }
        "nocuffs" => {
            hands_off.0 = word(1) != "off";
            done = Some(true);
        }
        // `join 127.0.0.1:48731`: as from the pause menu, in the middle of a game of its own.
        "join" => {
            let address = word(1).to_owned();
            commands.queue(move |world: &mut bevy::prelude::World| world.resource_mut::<crate::net::NetAsk>().join = Some(address));
            done = Some(true);
        }
        "unseen" => {
            unseen.0 = word(1) != "off";
            done = Some(true);
        }
        "heal" => {
            if let Ok((.., Some(mut health), _)) = look.people.get_mut(me_id) {
                // Or so much of it, as after a fight.
                health.now = health.full * number(1, 1.0);
            }
            done = Some(true);
        }
        "title" => {
            title.0 = word(1) != "off";
            done = Some(true);
        }
        "shot" => {
            hands.keys.extend(word(2).split('+').filter_map(key));
            match output.as_ref().and_then(|o| o.image.clone()) {
                None => done = Some(true),
                Some(image) => {
                    // A frame first, so the picture shows this very moment.
                    if first {
                        println!(
                            "play: shot {} eye {:?} facing {:.2} walker {:?}",
                            word(1),
                            game.eye.place,
                            game.eye.facing(),
                            game.walker.position
                        );
                        play.pending.fetch_add(1, Ordering::SeqCst);
                        let (path, pending) = (play.dir.join(format!("{}.png", word(1))), play.pending.clone());
                        commands.spawn(Screenshot::image(image)).observe(move |shot: On<ScreenshotCaptured>| {
                            smoke::save_apart(&shot.image, path.clone(), pending.clone(), |written| {
                                if let Err(e) = written {
                                    println!("play: {e}");
                                }
                            });
                        });
                    }
                    done = Some(true);
                }
            }
        }
        "ring" => {
            // `ring <yaw> <pitch> <secs> [picture] [click]`: holds Tab for the seconds. The view is not turned, so the pointer of the
            // vehicle's ring goes the way given, from where one looks (degrees; pitch down is positive). The picture is taken while
            // the ring is open, and `click` presses the mouse button once near the end, which acts on the field pointed at. `with=<key>`
            // presses that key once early in the hold, while Tab is still down: a phone, map or pause key then closes the ring.
            let yaw = w.game.eye.yaw + number(1, 0.0).to_radians();
            let pitch = number(2, 0.0).to_radians();
            let secs = number(3, 1.5);
            let dir = Vec3::new(yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos());
            play.look(&w, &mut hands, w.view.eye + dir * 10.0);
            hands.keys.push(KeyCode::Tab);
            let ends = t >= secs - 0.6 && t < secs - 0.48;
            if word(5) == "click" && ends {
                hands.buttons.push(MouseButton::Left);
            }
            let with = word(5).strip_prefix("with=").and_then(key);
            let early = t >= 0.3 * secs && t < 0.3 * secs + 0.12;
            if let Some(k) = with.filter(|_| early) {
                hands.keys.push(k);
            }
            // `with=die` takes the player's life as the ring is open, as the `die` step does.
            if word(5) == "with=die" && early {
                let at = w.me.at + Vec3::Y * 1.2;
                send.hurt.write(Hurt { who: w.me.id, by: None, amount: 900.0, how: Harm::Fall, at, push: Vec3::ZERO });
            }
            // The picture is taken once, as the seconds are about three quarters gone.
            let at = 0.75 * secs;
            if !word(4).is_empty()
                && t >= at
                && t - dt < at
                && let Some(image) = output.as_ref().and_then(|o| o.image.clone())
            {
                play.pending.fetch_add(1, Ordering::SeqCst);
                let (path, pending) = (play.dir.join(format!("{}.png", word(4))), play.pending.clone());
                commands.spawn(Screenshot::image(image)).observe(move |shot: On<ScreenshotCaptured>| {
                    smoke::save_apart(&shot.image, path.clone(), pending.clone(), |written| {
                        if let Err(e) = written {
                            println!("play: {e}");
                        }
                    });
                });
            }
            done = (t >= secs).then_some(true);
        }
        "measure" => {
            // The mean brightness of a rectangle of the picture as drawn: `measure name x0 y0 x1 y1`, in the picture's pixels.
            let rect = [number(2, 0.0) as u32, number(3, 0.0) as u32, number(4, 0.0) as u32, number(5, 0.0) as u32];
            match output.as_ref().and_then(|o| o.image.clone()) {
                None => {}
                Some(image) => {
                    if first {
                        let (name, gauges) = (word(1).to_string(), play.gauges.clone());
                        commands.spawn(Screenshot::image(image)).observe(move |shot: On<ScreenshotCaptured>| {
                            let mean = mean_brightness(&shot.image, rect);
                            if let Ok(mut all) = gauges.lock() {
                                all.push((name.clone(), mean));
                            }
                        });
                    }
                    done = Some(true);
                }
            }
        }
        "gauge" => {
            // `gauge a below b`: the picture region `a` is darker than `b`; `above`: lighter. Waits until both are measured.
            let (a, relation, b) = (word(1), word(2), word(3));
            let all = play.gauges.lock().map(|g| g.clone()).unwrap_or_default();
            let find = |name: &str| all.iter().rev().find(|(n, _)| n == name).map(|(_, v)| *v);
            if let (Some(x), Some(y)) = (find(a), find(b)) {
                let ok = match relation {
                    "below" => x < y,
                    "above" => x > y,
                    _ => false,
                };
                let line = format!("play: gauge {a} {x:.1} {relation} {b} {y:.1}: {}", if ok { "as expected" } else { "NOT as expected" });
                println!("{line}");
                record(&line);

                done = Some(ok);
            }
        }
        "hazards" => {
            // `hazards on|off`: the hazard lights of the car nearest the player (within 8 m), and whether its driver is out of it. `on`
            // wants the lights on and the seat empty; `off` the lights out and the driver back in. Waits up to 60 s, and says what it saw.
            // The car a car stop landed on is the one watched; before any stop, the nearest car within 8 m.
            let want_on = word(1) == "on";
            let landed = look.last_stop.as_ref().and_then(|l| l.0);
            let near = match landed {
                Some(car) => w.cars.iter().find(|c| c.id == car),
                None => w
                    .cars
                    .iter()
                    .filter(|c| c.at.distance(w.me.at) < 8.0)
                    .min_by(|a, b| a.at.distance(w.me.at).total_cmp(&b.at.distance(w.me.at))),
            };
            // Every change of what the watch sees is written to play.log, with no car too, so that a failed watch says why.
            let seen = near.map_or((-1, false), |c| (c.vehicle.blinker, c.vehicle.seats[0].is_some()));
            if play.hazards_last != Some(seen) {
                play.hazards_last = Some(seen);
                // Printed as well as recorded: the smoke script writes play.log from what the game prints.
                let line = match near {
                    Some(c) => format!(
                        "play: hazards watch at {t:.1} s: car {:?} blinker {}, driver {}, at {:.1}, {:.1}, {:.1} m from the player, landed {landed:?}",
                        c.id,
                        c.vehicle.blinker,
                        if c.vehicle.seats[0].is_some() { "in the car" } else { "out" },
                        c.at.x,
                        c.at.z,
                        c.at.distance(w.me.at)
                    ),
                    None => format!("play: hazards watch at {t:.1} s: no car within 8 m, landed {landed:?}"),
                };
                println!("{line}");
                record(&line);
            }
            match near {
                None => done = (t > 60.0).then_some(false),
                // Off means nothing before a car has been seen with its hazards on.
                Some(_) if !want_on && !play.hazards_on => {
                    let line = "play: hazards off: no car was seen with its hazards on before it: NOT as expected";
                    println!("{line}");
                    record(line);
                    done = Some(false);
                }
                Some(c) => {
                    let (lights, driver_in) = (c.vehicle.blinker, c.vehicle.seats[0].is_some());
                    let ok = if want_on { lights == 2 && !driver_in } else { lights == 0 && driver_in };
                    if ok || t > 60.0 {
                        let verdict = if ok { "as expected" } else { "NOT as expected" };
                        let driver = if driver_in { "in the car" } else { "out" };
                        let line = format!("play: hazards {} at {t:.1} s: blinker {lights}, driver {driver}: {verdict}", word(1));
                        println!("{line}");
                        record(&line);
                        if ok && want_on {
                            play.hazards_on = true;
                        }
                        done = Some(ok);
                    }
                }
            }
        }
        "signal" => {
            // `signal ns|ew green|red [x z]`: the lamps of the crossing nearest x, z (152.24, 252.68 by default), as traffic set them.
            // North and south are the z approaches, east and west the x ones. Waits up to 120 s; the line says what the lamps showed.
            let (axis, want) = (word(1), word(2));
            let at = Vec2::new(number(3, 152.24), number(4, 252.68));
            let pair = if axis == "ns" { [2, 3] } else { [0, 1] };
            let crossing = look.lights.junctions.iter().min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)));
            match crossing {
                None => {
                    record("play: signal: no crossing with lights near the place");
                    done = Some(false);
                }
                Some(j) => {
                    let shown = pair.map(|i| j.lamps[i]);
                    let ok = shown.iter().all(|&l| match want {
                        "green" => l == oc_traffic::wants::Lamp::Green,
                        _ => l == oc_traffic::wants::Lamp::Red,
                    });
                    if ok || t > 120.0 {
                        let verdict = if ok { "as expected" } else { "NOT as expected" };
                        let line = format!(
                            "play: signal {axis} {want} at {:.2}, {:.2}: {:?} {:?} at {t:.1} s: {verdict}",
                            j.at.x, j.at.y, shown[0], shown[1]
                        );
                        println!("{line}");
                        record(&line);
                        done = Some(ok);
                    }
                }
            }
        }
        "set" | "sweep" | "lay" | "arm" | "holds" | "stun" | "upto" | "regard" | "how" | "fell" | "helped" => {
            let mut range = std::mem::take(&mut play.range);
            done = range.go(play, &w, (&mut send, &mut shelf, &mut commands, &mut hands), &words, first, &mut place);
            play.range = range;
        }
        "case" => done = look.desk.go(play, &w, (&mut send, &mut hands), &words, first),
        "knock" => done = play.knock_step(&w, &mut hands, &look.prompt.line()),
        "swim" if word(1).starts_with(char::is_alphabetic) && look.sealife.nearest(word(1), w.me.at).is_none() => {
            done = (t > 4.0).then_some(false);
        }
        other => {
            // After an animal: it is somewhere else in each frame. The chest is to be as high as it is.
            let after = (other == "swim").then(|| look.sealife.nearest(word(1), w.me.at)).flatten();
            let line = after.map_or(line.clone(), |p| format!("swim {} {} {} {} 16", p.x, p.y - 0.8, p.z, number(2, 2.5)));
            let mut told = std::mem::take(&mut play.told);
            done = told.go(play, &w, (&mut look.tale, &mut send, &mut hands), &line, first).unwrap_or_else(|| {
                println!("play: no command '{other}'");
                Some(false)
            });
            play.told = told;
        }
    }
    if play.guard && w.prompt.text.contains("BREAK FREE") && play.shake() {
        hands.keys.push(KeyCode::KeyE);
    }
    drop(w);
    if let Some(yaw) = aim {
        game.eye.yaw = yaw;
        game.eye.pitch = 0.0;
    }
    if let (Some((to, yaw)), Some(seat)) = (play.jump.take(), seated) {
        play.say(now, format!("(set down at {to:.0})"));
        send.teleport.write(Teleport { who: seat.car, at: Vec3::new(to.x, 0.2, to.y), yaw });
    }
    if let Some((to, yaw)) = place.or(play.land.take()) {
        game.place(to, yaw);
    }
    if let Some(ok) = done {
        if !ok {
            play.say(now, format!("FAILED '{line}'"));
            play.failed.push(format!("{now:.0} {line}"));
        }
        play.steps.pop_front();
        (play.t, play.first) = (0.0, true);
    }
    play.pad.send(&hands, &look.eyes, &look.menu, dt, &mut send.plug, &mut commands);
    // Only changes are sent, as a keyboard does.
    let window = Entity::PLACEHOLDER;
    (play.keys, play.buttons) = (hands.keys.clone(), hands.buttons.clone());
    let (keys, buttons) = if play.pad.on { Default::default() } else { (hands.keys, hands.buttons) };
    let old = std::mem::replace(&mut play.typed, (keys.clone(), buttons.clone()));
    let changes = old.0.iter().filter(|k| !keys.contains(k)).map(|k| (*k, ButtonState::Released));
    for (key_code, state) in changes.chain(keys.iter().filter(|k| !old.0.contains(k)).map(|k| (*k, ButtonState::Pressed))) {
        send.keys.write(KeyboardInput { key_code, logical_key: smoke::logical(key_code), state, text: None, repeat: false, window });
    }
    let changes = old.1.iter().filter(|b| !buttons.contains(b)).map(|b| (*b, ButtonState::Released));
    for (button, state) in changes.chain(buttons.iter().filter(|b| !old.1.contains(b)).map(|b| (*b, ButtonState::Pressed))) {
        send.buttons.write(MouseButtonInput { button, state, window });
    }
    if hands.turn != Vec2::ZERO && !play.pad.on {
        send.mouse.write(MouseMotion { delta: Vec2::new(-hands.turn.x, hands.turn.y) / 0.0025 });
    }
}

/// How often a chained mission is played before the story goes on without it, as a player would try it again.
const TRIES: u32 = 3;

impl Play {
    /// The next chained script begins. What went wrong on the way to a mission that was won in the end does not count.
    fn turn_page(&mut self, now: f64, id: &str) {
        let (old, _, tries, before) = std::mem::take(&mut self.chapter);
        if !old.is_empty() {
            let won = self.told.over(&old) == Some(true);
            println!(
                "{now:7.1}  CHAPTER {old} {} at try {tries}{}",
                if won { "WON" } else { "NOT WON" },
                if tries == TRIES { ", its wounds closing" } else { "" }
            );
            if won {
                self.failed.truncate(before);
            } else {
                self.failed.push(format!("{now:.0} chapter {old}"));
            }
        }
        if !id.is_empty() {
            let its = self.steps.iter().enumerate().take_while(|(i, l)| *i == 0 || !l.starts_with("chapter ")).skip(1);
            self.chapter = (id.into(), its.map(|l| l.1.clone()).collect(), 1, self.failed.len());
        }
    }

    fn expects_loss(&self) -> bool {
        self.chapter.1.iter().any(|l| l.starts_with("lost"))
    }

    /// The mission of this chapter is lost: from its start again, or on to the next.
    fn again(&mut self, now: f64) {
        // A script that waits for that goes on.
        if self.expects_loss() {
            return;
        }
        let rest = self.steps.iter().position(|l| l.starts_with("chapter ")).unwrap_or(self.steps.len());
        self.steps.drain(..rest);
        (self.t, self.first) = (0.0, true);
        if self.chapter.2 >= TRIES {
            let id = self.chapter.0.clone();
            self.turn_page(now, "");
            println!("{now:7.1}  GIVEN UP {id}");
            return;
        }
        self.chapter.2 += 1;
        println!("{now:7.1}  AGAIN {}, try {}", self.chapter.0, self.chapter.2);
        self.told.forget();
        for line in self.chapter.1.iter().rev() {
            self.steps.push_front(line.clone());
        }
        // The last time with wounds that close, so that the story goes on: after the lines of the script that say otherwise.
        if self.chapter.2 == TRIES
            && let Some(i) = self.steps.iter().position(|l| l.starts_with("next "))
        {
            self.steps.insert(i, "guard".into());
        }
        // Until the hospital or the police have let the player go.
        self.steps.push_front("wait 6".into());
    }
}

fn finish(play: &mut Play, send: &mut Send) {
    play.done = true;
    let errors = smoke::errors();
    for e in &errors {
        println!("ERROR {e}");
    }
    let faults = faults::all();
    for f in &faults {
        println!("ENGINE FAULT {} times: {}", f.times, f.text);
    }
    if play.vis.jumps > 0 {
        play.failed.push(format!("{} drawn resident jumps", play.vis.jumps));
    }
    let dead = play.officers.values().filter(|d| **d).count();
    println!(
        "play: {} steps failed {:?}, {} errors, {} officers seen, {dead} died, {} police cars, {:.0} s",
        play.failed.len(),
        play.failed,
        errors.len(),
        play.officers.len(),
        play.units.len(),
        play.started.elapsed().as_secs_f32()
    );
    let good = play.failed.is_empty() && errors.is_empty() && faults.is_empty();
    record(&format!("play: {} steps failed {:?}, {} errors, {} faults", play.failed.len(), play.failed, errors.len(), faults.len()));
    // A failed step is no logged error, so the game's fault file would say it did not know why: it is logged here, after the counts.
    if !play.failed.is_empty() {
        bevy::log::error!("play: steps failed {:?}", play.failed);
    }
    send.exit.write(if good { AppExit::Success } else { AppExit::error() });
}

/// `side`: the picture follows the script's aircraft or boat crew.
/// The sources the pad's mixer hears, said in the play's log when one starts or stops: so a play shows that the engine, a passing
/// lorry and a shot reached the hands. Only the edges are said, not every frame.
fn mix_lines(play: ResMut<Play>, feel: Res<crate::join::feelmix::Feel>, clock: Res<Clock>, mut was: Local<crate::join::feelmix::Heard>) {
    let now = feel.heard;
    let before = *was;
    let at = clock.seconds;
    if now.engine != before.engine {
        play.say(at, if now.engine { "MIX engine on" } else { "MIX engine off" });
    }
    if now.passing.is_some() != before.passing.is_some() {
        match now.passing {
            Some((right, distance)) => {
                let side = if right { "right" } else { "left" };
                play.say(at, format!("MIX passing on the {side} at {distance:.1} m"));
            }
            None => play.say(at, "MIX passing gone"),
        }
    }
    for (on, was_on, what) in [
        (now.shot, before.shot, "MIX shot"),
        (now.crash, before.crash, "MIX crash"),
        (now.blast, before.blast, "MIX blast"),
        (now.thunder, before.thunder, "MIX thunder"),
    ] {
        if on && !was_on {
            play.say(at, what);
        }
    }
    *was = now;
}

fn look_aside(
    mut play: ResMut<Play>,
    riders: Query<&Rider>,
    bodies: Query<(&Body, Option<&Visitor>, Option<&Aircraft>)>,
    (doors, cars): (Query<(Entity, &Body), With<oc_police::wants::AtDoor>>, Query<(&Body, &Vehicle)>),
    hangar: Option<Res<Hangar>>,
    mut game: ResMut<Game>,
    mut view: ResMut<View>,
    crew: Query<(&oc_build::plugin::Hand, &Transform)>,
) {
    if play.cam_hand {
        // Up on the ladder or the deck: the height the hand last reached is above the ground, and they are still at work there or
        // on the way up or down the tower (`level` keeps its last height after they are back on the ground, so the path counts too).
        let up =
            crew.iter().find(|(hand, _)| hand.level > 0.05 && (hand.stance == oc_build::plugin::Stance::Working || !hand.path.is_empty()));
        if let Some((_, at)) = up {
            let aim = at.translation + Vec3::Y * 0.9;
            let eye = aim + Vec3::X * 4.0 + Vec3::Y * 0.5;
            play.cam = Some((eye, (aim - eye).normalize()));
            play.cam_found = true;
        }
    }
    if let Some((eye, forward)) = play.cam {
        game.eye.place = eye;
        game.eye.own = None;
        (game.eye.yaw, game.eye.pitch) = (forward.x.atan2(forward.z), -forward.y.asin());
        *view = View { eye, forward };
        return;
    }
    if let Some((from, near, who)) = play.door {
        let me = game.eye.place;
        let nearest = || doors.iter().min_by(|a, b| a.1.at.distance(me).total_cmp(&b.1.at.distance(me)));
        let Some((entity, at)) = who.and_then(|e| Some((e, bodies.get(e).ok()?.0.at))).or_else(|| nearest().map(|n| (n.0, n.1.at))) else {
            return;
        };
        play.door = Some((from, near, Some(entity)));
        let Some((car, _)) = cars.iter().min_by(|a, b| a.0.at.distance(at).total_cmp(&b.0.at.distance(at))) else { return };
        let ahead = Vec3::new(car.yaw.sin(), 0.0, car.yaw.cos());
        let left = Vec3::new(ahead.z, 0.0, -ahead.x);
        let out = left * (at - car.at).dot(left).signum() * from.cos() + ahead * from.sin();
        let eye = at + out * near + Vec3::Y * 1.5;
        let forward = (at + Vec3::Y * 0.85 - eye).normalize();
        game.eye.place = eye;
        game.eye.own = None;
        (game.eye.yaw, game.eye.pitch) = (forward.x.atan2(forward.z), -forward.y.asin());
        *view = View { eye, forward };
        return;
    }
    let (Some((from, near)), Some((entity, crew))) = (play.side, play.made.split_first()) else { return };
    let Ok((body, visitor, aircraft)) = bodies.get(*entity) else { return };
    let plane = visitor.map(|v| (v.kind, v.flight.craft())).or_else(|| aircraft.map(|a| (a.kind, a.craft)));
    let (middle, distance, rise) = if let Some(((kind, craft), hangar)) = plane.zip(hangar) {
        let seat = hangar.0[kind].spec.seats[0].at;
        (craft.at + craft.turn * (seat + Vec3::Y * 0.62), near, 0.04)
    } else {
        let hips: Vec<Vec3> = crew.iter().filter_map(|e| riders.get(*e).ok()).map(|r| r.hip).collect();
        if hips.is_empty() {
            return;
        }
        let middle = hips.iter().sum::<Vec3>() / hips.len() as f32;
        let wide = hips.iter().map(|h| h.distance(middle)).fold(0.0, f32::max);
        (middle + Vec3::Y * 0.25, near + 1.1 * wide, 0.2)
    };
    let yaw = body.yaw + from;
    let out = Vec3::new(yaw.sin(), rise, yaw.cos()).normalize();
    game.eye.place = middle + out * distance;
    game.eye.own = None;
    (game.eye.yaw, game.eye.pitch) = ((-out.x).atan2(-out.z), out.y.asin());
    *view = View { eye: game.eye.place, forward: -out };
}

/// Writes down what the systems tell each other about the player.
fn listen(
    mut play: ResMut<Play>,
    clock: Res<Clock>,
    player: Query<Entity, With<Player>>,
    people: Query<(&Person, Option<&oc_army::wants::Soldier>, Option<&oc_army::wants::Gunship>)>,
    (mut notices, mut says, mut crimes, mut deaths): (MessageReader<Notice>, MessageReader<Say>, MessageReader<Crime>, MessageReader<Died>),
    (mut started, mut ended, mut setbacks, mut pays): (
        MessageReader<MissionStarted>,
        MessageReader<MissionEnded>,
        MessageReader<Setback>,
        MessageReader<Pay>,
    ),
    (mut got_in, mut got_out, mut crashes, mut saving, mut restored): (
        MessageReader<GotIn>,
        MessageReader<GotOut>,
        MessageReader<Crash>,
        MessageReader<Saving>,
        MessageReader<Restored>,
    ),
    seated: Query<&Seated, With<Player>>,
    wallet: Res<Wallet>,
    mut money: Local<Option<(i64, i64)>>,
) {
    let now = clock.seconds;
    // Every change of the pocket or the account, as the game holds them, with the `pay` lines of the same frame: a change
    // with no `pay` line before it was made by something that gives no reason.
    let held = (wallet.cash, wallet.account);
    if let Some(was) = *money
        && was != held
    {
        play.say(now, format!("MONEY pocket {} -> {}, account {} -> {}", was.0, held.0, was.1, held.1));
    }
    *money = Some(held);
    let Ok(me) = player.single() else { return };
    let role = |e: Entity| match people.get(e) {
        Ok((_, Some(_), _)) => "Soldier".to_string(),
        Ok((p, ..)) => format!("{:?}", p.role),
        Err(_) => "?".into(),
    };
    let mine = seated.single().ok().map(|s| s.car);
    for n in notices.read() {
        play.heard.push((now, n.text.to_lowercase()));
        play.say(now, format!("NOTICE '{}'{}", n.text, if n.big { " big" } else { "" }));
    }
    for s in says.read() {
        if s.who == "Behind the door" {
            play.said_back.push(now);
        }
        play.heard.push((now, s.text.to_lowercase()));
        play.say(now, format!("SAY {}: {}", s.who, s.text));
    }
    for c in crimes.read().filter(|c| c.by == me) {
        play.say(now, format!("crime {:?} on {}", c.kind, c.victim.map_or("-".into(), role)));
    }
    for d in deaths.read() {
        play.say(now, format!("DIED {} by {} {:?}", role(d.who), d.by.map_or("-".into(), role), d.how));
    }
    for m in started.read() {
        play.say(now, format!("MISSION {} starts", m.id));
    }
    for m in ended.read() {
        play.say(now, format!("MISSION {} {}", m.id, if m.won { "WON" } else { "lost" }));
    }
    for s in setbacks.read() {
        play.setbacks += 1;
        play.say(now, if s.arrested { "SETBACK arrested" } else { "SETBACK hospital" });
    }
    for p in pays.read() {
        play.say(now, format!("pay {} {}", p.amount, p.why));
    }
    for g in got_in.read().filter(|g| g.who == me) {
        play.say(now, format!("in seat {} pulled out {}", g.seat, g.pulled_out.is_some()));
    }
    for _ in got_out.read().filter(|g| g.who == me) {
        play.say(now, "out of the car");
    }
    for c in crashes.read().filter(|c| Some(c.car) == mine && c.speed > 4.0) {
        play.say(now, format!("crash at {:.1} m/s", c.speed));
        play.crash = Some((c.other, c.at));
    }
    if saving.read().count() > 0 {
        play.say(now, "SAVING");
    }
    if restored.read().count() > 0 {
        play.say(now, "RESTORED");
    }
}

/// The steps of a script, with those of the ones that it chains.
fn steps(script: &str, file: &dyn Fn(&str) -> String) -> VecDeque<String> {
    let lines = |of: &str| -> Vec<String> {
        of.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect()
    };
    let mut out = VecDeque::new();
    for line in lines(script) {
        let Some(name) = line.strip_prefix("chain ") else {
            out.push_back(line);
            continue;
        };
        let theirs = lines(&file(name));
        let from = theirs.iter().position(|l| l.starts_with("mission ")).unwrap_or_else(|| panic!("no mission in {name}"));
        let id = theirs[from].split(' ').nth(1).unwrap_or("");
        out.push_back(format!("chapter {id}"));
        out.extend(["state", "guard off", "nocuffs off", "unseen off"].map(String::from));
        // What it set up for itself is what the player has by now, or has not.
        let kept = ["give", "guard", "nocuffs", "unseen", "hour", "weather"];
        out.extend(theirs[..from].iter().filter(|l| kept.contains(&l.split(' ').next().unwrap_or(""))).cloned());
        out.push_back(format!("next {id}"));
        out.extend(theirs[from + 1..].iter().cloned());
    }
    out
}

pub struct PlayPlugin {
    pub script: PathBuf,
    /// Where pictures go.
    pub dir: PathBuf,
    /// Real seconds before it gives up.
    pub limit: f32,
    /// Game seconds a frame are this many thirtieths.
    pub haste: f32,
    /// Does not wait for the next thirtieth of a second. Nobody sees or hears such a run.
    pub hurry: bool,
}

impl Plugin for PlayPlugin {
    fn build(&self, app: &mut App) {
        fs::create_dir_all(&self.dir).expect("cannot make the output folder");
        let script = fs::read_to_string(&self.script).unwrap_or_else(|e| panic!("{}: {e}", self.script.display()));
        // In a page nothing goes on beside the game, and whoever looks on can close it.
        #[cfg(not(target_arch = "wasm32"))]
        let hard = Duration::from_secs_f32(self.limit + 20.0);
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::spawn(move || {
            std::thread::sleep(hard);
            eprintln!("play: hung, giving up after {hard:?}");
            std::process::exit(3);
        });
        // The clock never steps more than a tenth of a second.
        let step = FRAME.mul_f32(self.haste.clamp(0.5, 3.0));
        let (laps, drawing) = (Laps::new(), Laps::new());
        // A script takes cars as if every lock were open, unless it is about locks.
        let locks = script.lines().any(|l| l.trim_start().starts_with("theft "));
        app.insert_resource(oc_theft::wants::NoGuards(!locks))
            .insert_resource(TimeUpdateStrategy::ManualDuration(step))
            .insert_resource(Play {
                steps: steps(&script, &|name| fs::read_to_string(self.script.with_file_name(format!("{name}.txt"))).unwrap_or_default()),
                mark: None,
                cam: None,
                cam_hand: false,
                cam_found: false,
                t: 0.0,
                first: true,
                sign_key: None,
                depth: None,
                keys: Vec::new(),
                buttons: Vec::new(),
                typed: Default::default(),
                pad: pad::Pad::default(),
                grip: Vec::new(),
                map: None,
                feet: Feet::default(),
                line: Vec::new(),
                line_to: Vec2::ZERO,
                resident: None,
                driver: Driver::default(),
                road_to: Vec2::splat(f32::MAX),
                road_at: 0.0,
                held_up: (Vec2::ZERO, 0.0, 0.0),
                tried: None,
                stands: 0.0,
                past: None,
                went_past: None,
                askew: 0.0,
                backed: Vec2::INFINITY,
                past_end: 0.0,
                came: Vec::new(),
                backs: None,
                went_back: Vec2::INFINITY,
                out_to: Vec2::INFINITY,
                slow: (0.0, 0.0),
                owed: 0.0,
                keep: 0.0,
                passing: None,
                ride: None,
                off: false,
                steer: 0.0,
                hit_min: f32::MAX,
                still: 0.0,
                last: Vec2::ZERO,
                behind: 0.0,
                crash: None,
                guard: false,
                stock: None,
                counts: false,
                skip: false,
                jump: None,
                land: None,
                flips: 0,
                round: None,
                gas: 0.0,
                target: None,
                trace: VecDeque::new(),
                tipped: None,
                part: 0.0,
                quiet: 0.0,
                shut_out: HashSet::new(),
                pending: Arc::default(),
                timed_out: false,
                gauges: Arc::default(),
                hazards_on: false,
                hazards_last: None,
                dir: self.dir.clone(),
                started: Instant::now(),
                limit: self.limit,
                hurry: self.hurry,
                settled: 0,
                step: step.as_secs_f32(),
                setbacks: 0,
                before: 0,
                officers: HashMap::new(),
                units: HashSet::new(),
                stars: 0,
                goal: String::new(),
                text: String::new(),
                answers: Default::default(),
                film: String::new(),
                film_at: 0.0,
                still_number: 0,
                stills_begun: false,
                health: 100.0,
                home: Vec2::ZERO,
                shakes: false,
                done: false,
                failed: Vec::new(),
                vis: Visitors::default(),
                knock: None,
                said_back: Vec::new(),
                chapter: Default::default(),
                heard: Vec::new(),
                fast: None,
                made: Vec::new(),
                side: None,
                door: None,
                prowl: prowl::Prowl::default(),
                clock: clock::Clock::default(),
                clock_of_costs: clock::Clock::default(),
                range: range::Range::default(),
                told: story::Told::of(&self.script),
                since: 0.0,
            })
            .insert_resource(laps)
            .insert_resource(Drawing(drawing.clone()))
            .insert_resource(Pace::of((!self.hurry).then_some(FRAME)))
            .add_plugins((PacePlugin, WatchPlugin))
            .add_systems(First, (begin_laps, act).chain())
            .add_systems(
                Update,
                (
                    look_aside.after(Between::Drive).before(Phase::Contact).run_if(resource_exists::<Game>),
                    mix_lines.after(crate::join::feelmix::mix).run_if(resource_exists::<Game>),
                    lap("input").after(Phase::Input).before(Between::Begin),
                    lap("think").after(Phase::Think).before(Between::Answer),
                    lap("answer").after(Between::Answer).before(Phase::Move),
                    lap("move").after(Phase::Move).before(Between::Drive),
                    lap("drive").after(Between::Drive).before(Phase::Contact),
                    lap("react").after(Phase::React).before(Phase::Show),
                    (lap("show"), busy).chain().after(Phase::Show),
                ),
            )
            .add_systems(Last, (lap("rest"), listen, hops::watch).chain());
        if script.lines().any(|l| l.trim() == "card") {
            card::add(app);
        }
        let game = app.world().resource::<Laps>().clone();
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            // The game's thread waits for the drawing side to be done, and then copies to it what the next picture needs.
            if let Some(mut copy) = render.take_extract() {
                render.set_extract(move |world, drawn| {
                    game.mark("wait");
                    copy(world, drawn);
                    game.mark("copy");
                });
            }
            let there = resource_exists::<RenderDevice>;
            render.insert_resource(drawing).add_systems(
                Render,
                (
                    begin_laps.in_set(RenderSystems::ExtractCommands),
                    lap("prepare").after(RenderSystems::PrepareBindGroups).before(RenderSystems::Render),
                    (lap("draw"), card::wait.run_if(there), lap("gpu")).chain().after(RenderSystems::Render),
                    stock::drawn.after(RenderSystems::Cleanup),
                ),
            );
            if script.lines().any(|l| l.trim_start().starts_with("blocks")) {
                blocks::add(render);
            }
        }
    }

    fn finish(&self, app: &mut App) {
        timetable::claim_drawing(app);
    }
}

/// The mean brightness, 0 to 255, of a rectangle `[x0, y0, x1, y1]` of a picture, in its pixels.
fn mean_brightness(image: &Image, rect: [u32; 4]) -> f32 {
    let Some(data) = image.data.as_deref() else { return 0.0 };
    let size = image.size();
    let [x0, y0, x1, y1] = rect;
    let (x1, y1) = (x1.min(size.x), y1.min(size.y));
    let (mut sum, mut n) = (0.0f32, 0u32);
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * size.x + x) * 4) as usize;
            if let Some(px) = data.get(i..i + 3) {
                sum += 0.299 * px[0] as f32 + 0.587 * px[1] as f32 + 0.114 * px[2] as f32;
                n += 1;
            }
        }
    }
    if n == 0 { 0.0 } else { sum / n as f32 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_system_of_the_runner_asks_for_the_same_thing_twice() {
        // Bevy stops the game at its start when one does, and nothing else in the tests starts the runner.
        let mut world = bevy::ecs::world::World::new();
        IntoSystem::into_system(act).initialize(&mut world);
        IntoSystem::into_system(listen).initialize(&mut world);
        IntoSystem::into_system(look_aside).initialize(&mut world);
    }

    #[test]
    fn a_bus_is_as_long_as_it_is_and_a_car_as_the_driver_is_used_to() {
        let (east, bus) = (Vec2::X, Vec3::new(1.25, 1.5, 5.5));
        let near = |a: (f32, f32), b: (f32, f32)| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01;
        let turned = std::f32::consts::FRAC_PI_2;
        assert!(near(reach(Vec3::new(0.95, 0.7, 2.3), turned, east), (0.95, 0.95)));
        assert!(near(reach(bus, turned, east), (1.25, 4.1)), "its back comes long before its middle");
        assert!(near(reach(bus, 0.0, east), (5.5, 1.25)), "across the road it bars both lanes");
        assert!(reach(bus, turned + 0.3, east).0 < 1.3, "on a bend it keeps to its own");
    }

    #[test]
    fn only_the_red_light_that_one_drives_towards_counts() {
        let crossing = |x: f32, red: Vec2| {
            let mut lamps = [Lamp::Green; 4];
            lamps[Approach::of(red).index()] = Lamp::Red;
            Junction { id: String::new(), at: Vec2::new(x, 0.0), lamps, walk: Default::default() }
        };
        let east = Vec2::X;
        let two = [crossing(40.0, -east), crossing(20.0, east)];
        assert!(red_ahead(&two, Vec2::new(0.0, 3.0), east), "the next one is red for whoever drives east");
        assert!(!red_ahead(&two, Vec2::new(25.0, 3.0), east), "behind them, and the other is red the other way only");
        assert!(!red_ahead(&two, Vec2::new(0.0, 40.0), east), "another street");
        assert!(!red_ahead(&two, Vec2::new(-90.0, 3.0), east), "far off yet");
    }

    #[test]
    fn the_pieces_of_all_frames_are_told_on_average() {
        let laps = Laps::new();
        for _ in 0..4 {
            laps.begin();
            laps.mark("think");
            laps.mark("show");
        }
        // The one that runs is not whole yet, and before the first there was none.
        let told = laps.mean();
        assert!(told.starts_with(" think 0.") && told.contains(" show 0."), "{told}");
        assert_eq!(laps.mean(), "", "and then it begins anew");
        laps.0.lock().unwrap().now = vec![("think", 3.0)];
        laps.begin();
        laps.0.lock().unwrap().now = vec![("think", 1.0), ("show", 2.0)];
        laps.begin();
        assert_eq!(laps.mean(), " think 2.000 show 1.000");
    }

    #[test]
    fn the_slowest_hundredth_is_told_by_itself_and_waiting_is_not_slow() {
        let laps = Laps::new();
        laps.note();
        for i in 0..205 {
            // The first of them do not count, and one waited long.
            let (think, wait) = if i < 5 || i == 100 || i == 150 { (9.0, 1.0) } else { (1.0, if i == 20 { 50.0 } else { 2.0 }) };
            laps.0.lock().unwrap().now = vec![("think", think), ("wait", wait)];
            laps.begin();
        }
        assert_eq!(laps.slowest(), " think 9.000 wait 1.000");
        assert_eq!(laps.slowest(), "", "nobody notes any more");
    }

    #[test]
    fn a_parked_car_is_passed_with_a_little_more_room() {
        assert_eq!((squeeze(2.4, 1.9), squeeze(-2.4, 1.9)), (None, None), "well clear");
        assert!(squeeze(2.0, 1.9).is_some_and(|k| (k + 0.25).abs() < 0.01), "to the left of one at the right");
        assert!(squeeze(-1.7, 1.9).is_some_and(|k| (k - 0.55).abs() < 0.01), "and the other way about");
        assert_eq!(squeeze(0.5, 1.9), None, "in the middle of the road one goes round it");
    }

    #[test]
    fn nobody_goes_round_a_car_that_drives_on() {
        let line = [Vec2::new(0.0, 0.0), Vec2::new(0.0, 40.0), Vec2::new(30.0, 40.0)];
        let ahead = Vec2::new(0.5, 26.0);
        assert!(!leaves_it(0.4, &line, Vec2::new(-4.5, 20.0), ahead), "beside a car that stands");
        assert!(leaves_it(4.0, &line, Vec2::new(-1.0, 20.0), ahead), "it drives on");
        assert!(leaves_it(0.4, &line, Vec2::new(-8.0, 20.0), ahead), "far off the way");
        assert!(!leaves_it(0.4, &line, Vec2::new(28.0, 43.0), Vec2::new(33.0, 41.0)), "beside the second leg");
        assert!(!leaves_it(0.4, &line, Vec2::new(-12.0, 20.0), Vec2::new(-11.0, 26.0)), "both in a car park beside the way");
        assert!(!leaves_it(0.4, &[], Vec2::ZERO, ahead), "without a way only the speed counts");
    }
    #[test]
    fn a_way_is_straight_until_its_next_bend() {
        // East along a street, and north at its end.
        let line = [Vec2::new(-20.0, 0.0), Vec2::new(60.0, 0.0), Vec2::new(60.0, -80.0)];
        let from = |x: f32| straight(&line, Vec2::new(x, 0.5), Vec2::X, 50.0);
        assert!(from(0.0));
        assert!(!from(20.0), "the bend is 40 m off");
        assert!(straight(&line, Vec2::new(60.0, -10.0), Vec2::NEG_Y, 50.0), "what lies behind does not count");
    }

    #[test]
    fn a_car_goes_round_another_on_the_side_that_is_free() {
        // East along a street; left is north, towards smaller z.
        let side = |others: &[(Vec2, f32)], wall: Option<f32>| {
            let open = |to: Vec2| wall.is_none_or(|z| (to.y - z).abs() > 1.0);
            free_side(Vec2::ZERO, Vec2::X, 0.9, (Vec2::new(7.0, 0.0), 0.9), others, open)
        };
        let (left, right) = ((Vec2::new(8.0, -2.8), 0.9), (Vec2::new(6.0, 2.8), 0.3));
        assert_eq!(side(&[], None), Some(1.0), "the left first");
        assert_eq!(side(&[left], None), Some(-1.0), "a car stands on the left");
        assert_eq!(side(&[right], None), Some(1.0));
        assert_eq!(side(&[left, right], None), None, "a car on the left and somebody on foot on the right");
        assert_eq!(side(&[], Some(-2.7)), Some(-1.0), "a wall on the left");
        assert_eq!(side(&[(Vec2::new(30.0, -2.8), 0.9)], None), Some(1.0), "that one is far enough away");
    }
}
