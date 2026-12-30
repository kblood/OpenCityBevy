//! What the player feels through the pad's motors, from the game's state: the engine of the car they sit in, the traffic that passes
//! close, the road under the wheels, a helicopter overhead, thunder, blasts, their own shots and crashes and their steps. The levels
//! are made here, from the game's numbers; the mix itself is in `oc_dualsense::haptic`. The DualSense takes these motors next to its
//! triggers (`dualsense`), and a plain gamepad takes them as rumble (`rumble`).
//!
//! Nothing runs while the game stands still: in a menu, a pause, a film, when the player is dead, when the window is not in focus,
//! and when no pad of either kind is there. Then every level is back at rest.

use crate::game::Game;
use bevy::{prelude::*, window::PrimaryWindow};
use oc_contract::*;
use oc_dualsense::haptic::{self, Engine as Revs, Mix, Passing, World};
use oc_fuel::plugin::Tank as Fuel;
use oc_sound::{
    drive::{self, Engine, Make},
    wants::{Hum, Lightning},
};

/// Below this share of the tank the engine stumbles.
const LOW_FUEL: f32 = 0.1;
/// Traffic farther than this does not reach the hands.
const PASSING_REACH: f32 = 40.0;
/// A rotor farther than this is not felt.
const ROTOR_REACH: f32 = 400.0;

/// The car the player sits in, and its engine as the ear has it (oc-sound's [`Engine`]), with its last gear and the gear change.
#[derive(Clone, Copy, Debug)]
pub struct Carried {
    car: Entity,
    engine: Engine,
    gear: usize,
    shift: f32,
}

/// The mixer's state: the engine of the car the player is in, and what has just happened, each fading after its own time.
#[derive(Resource, Default)]
pub struct Feel {
    carried: Option<Carried>,
    shot: f32,
    crash: f32,
    blast: f32,
    thunder: f32,
    step: f32,
    step_clock: f32,
    /// What the mixer hears now, limited but before the controller feel (the pad and the rumble apply that).
    pub mix: Mix,
    /// The same mix as two motors, `(light, heavy)` 0 to 255.
    pub motors: (u8, u8),
    /// The sources that were on at the last frame, for the play's log.
    pub heard: Heard,
}

/// Which of the sources the mixer hears, so that a play can say when one starts.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heard {
    pub engine: bool,
    pub passing: Option<(bool, f32)>,
    pub shot: bool,
    pub crash: bool,
    pub thunder: bool,
    pub blast: bool,
}

/// Fades a level by its time constant: after `seconds` it is about a third of what it was.
pub fn fade(level: f32, dt: f32, seconds: f32) -> f32 {
    level * (-dt / seconds).exp()
}

/// The level of a thing that has just happened: the louder of it and what is still fading.
fn bump(level: &mut f32, to: f32) {
    *level = level.max(to.clamp(0.0, 1.0));
}

/// How hard a crash is, 0 to 1, from the speed into the obstacle: a touch is nothing, a hard hit is all of it.
pub fn crash_level(speed: f32) -> f32 {
    ((speed - 1.5) / 14.0).clamp(0.0, 1.0)
}

/// Thunder that a flash `distance` metres away makes: nearly all of it close by, nothing past three kilometres.
pub fn thunder_level(strength: f32, distance: f32) -> f32 {
    strength.clamp(0.0, 1.0) * (1.0 - distance / 3000.0).clamp(0.0, 1.0)
}

/// A vehicle as the hands feel it passing: where it is from the player, and how fast, heavy or not. `None` beyond the reach.
/// `lateral` is metres to the player's right (negative to the left), the way the pan goes.
pub fn passing(me: &Body, car: &Body, heavy: bool) -> Option<Passing> {
    let offset = car.at - me.at;
    let flat = Vec2::new(offset.x, offset.z);
    let distance = flat.length();
    if distance > PASSING_REACH {
        return None;
    }
    // The player's forward is (sin yaw, cos yaw) in the ground plane, as oc-sound has it; to its right is (-cos, sin).
    let (sin, cos) = me.yaw.sin_cos();
    let lateral = flat.dot(Vec2::new(-cos, sin));
    let speed = Vec2::new(car.velocity.x, car.velocity.z).length();
    Some(Passing { distance, speed, heavy, lateral })
}

/// Whether `p` is felt more than the one felt most so far. A car that is not felt never is.
fn felt_more(p: Passing, so_far: Option<Passing>) -> bool {
    haptic::passing_level(p) > so_far.map_or(0.0, haptic::passing_level)
}

/// The engine of the car the player sits in, as the ear hears it, one car at a time: the same revs and load as oc-sound's engine.
/// A bicycle has no gears, so its revs are its speed. Returns the revs, the load and the gear change still fading (0 to 1).
pub fn wire_engine(carried: &mut Option<Carried>, car: Entity, make: Make, speed: f32, throttle: f32, dt: f32) -> (f32, f32, f32) {
    if carried.is_none_or(|c| c.car != car) {
        *carried = Some(Carried { car, engine: Engine::default(), gear: 0, shift: 0.0 });
    }
    let Some(c) = carried.as_mut() else { return (0.0, 0.0, 0.0) };
    if make == Make::Bicycle {
        return ((speed.abs() / 12.0).min(1.0), throttle.clamp(0.0, 1.0), 0.0);
    }
    c.engine.step(make, speed, throttle, dt);
    if c.engine.gear != c.gear {
        c.gear = c.engine.gear;
        c.shift = 1.0;
    } else {
        c.shift = fade(c.shift, dt, 0.25);
    }
    (drive::revs(c.engine.rpm), c.engine.load, c.shift)
}

/// Clears what the mixer keeps: the envelopes and the engine. Used when the game stands still.
fn rest(feel: &mut Feel) {
    *feel = Feel { motors: (0, 0), ..Feel::default() };
}

/// Each frame: the mix for what the game knows now. Reads what happened (crashes, shots, blasts, thunder) and fades the rest.
pub(crate) fn mix(
    time: Res<Time>,
    game: Option<Res<Game>>,
    pressed: Option<Res<Pressed>>,
    filming: Option<Res<Filming>>,
    (windows, link, pads, play): (
        Query<&Window, With<PrimaryWindow>>,
        Res<DualSense>,
        Query<(), With<Gamepad>>,
        Option<Res<crate::play::Play>>,
    ),
    mut feel: ResMut<Feel>,
    cars: Query<(Entity, &Body, &Vehicle, Option<&Pedals>, Option<&Fuel>, Has<Stalled>, Has<Unstarted>)>,
    people: Query<(&Body, &Health, Has<Dead>, Option<&Seated>)>,
    hums: Query<(&Body, &Hum)>,
    (mut crashes, mut shots, mut effects, mut lightning): (
        MessageReader<Crash>,
        MessageReader<Fired>,
        MessageReader<Effect>,
        MessageReader<Lightning>,
    ),
) {
    let dt = time.delta_secs().min(0.1);
    // A played script has no pad and mostly no focus, and writes down what the hands would have felt.
    let nobody = play.is_none() && (windows.iter().next().is_some_and(|w| !w.focused) || (!link.connected && pads.is_empty()));
    let still = nobody
        || game.is_none()
        || pressed.is_some_and(|p| matches!(p.focus, Focus::Paused | Focus::Menu))
        || filming.is_some_and(|f| f.on);
    let Some(game) = game.as_deref().filter(|_| !still) else {
        crashes.clear();
        shots.clear();
        effects.clear();
        lightning.clear();
        rest(&mut feel);
        return;
    };
    let Ok((me, health, dead, seated)) = people.get(game.me) else {
        rest(&mut feel);
        return;
    };
    if dead || health.now <= 0.0 {
        crashes.clear();
        shots.clear();
        effects.clear();
        lightning.clear();
        rest(&mut feel);
        return;
    }
    let own_car = seated.map(|s| s.car);

    // What happened since the last frame.
    for c in crashes.read().filter(|c| game.at_wheel.is_some_and(|m| c.car == m || c.other == Some(m))) {
        bump(&mut feel.crash, crash_level(c.speed));
    }
    // Counted, not searched: a search would leave the rest of the frame's shots unread for the next one.
    if shots.read().filter(|f| f.by == game.me).count() > 0 {
        bump(&mut feel.shot, 1.0);
    }
    for e in effects.read().filter(|e| e.kind == Fx::Blast) {
        bump(&mut feel.blast, haptic::blast_level(e.at.distance(me.at), e.size));
    }
    for l in lightning.read() {
        bump(&mut feel.thunder, thunder_level(l.strength, l.distance));
    }
    feel.shot = fade(feel.shot, dt, 0.12);
    feel.crash = fade(feel.crash, dt, 0.35);
    feel.blast = fade(feel.blast, dt, 0.6);
    feel.thunder = fade(feel.thunder, dt, 1.5);
    feel.step = fade(feel.step, dt, 0.1);

    // Footsteps on foot, faint: one a half second while the player walks.
    let walking = Vec2::new(me.velocity.x, me.velocity.z).length() > 1.0 && own_car.is_none();
    feel.step_clock = if walking { feel.step_clock + dt } else { 0.0 };
    if feel.step_clock >= 0.5 {
        feel.step_clock -= 0.5;
        feel.step = 1.0;
    }

    // The engine of the car the player sits in, and its road.
    let mut engine = None;
    let mut road_speed = 0.0;
    if let Some(car) = own_car {
        if let Ok((entity, body, vehicle, pedals, fuel, stalled, unstarted)) = cars.get(car) {
            let make = Make::of(&vehicle.model);
            let speed = body.velocity.dot(Vec3::new(body.yaw.sin(), 0.0, body.yaw.cos()));
            let drive = pedals.map_or(0.0, |p| p.drive);
            let throttle = if speed > 0.5 { drive.max(0.0) } else { drive.abs() };
            if stalled || unstarted || (vehicle.shape <= 0.0 && vehicle.on_fire) {
                feel.carried = None;
            } else {
                let (revs, load, shift) = wire_engine(&mut feel.carried, entity, make, speed, throttle, dt);
                let share = fuel.map_or(1.0, |t| t.share());
                engine = Some(Revs { revs, load, damage: (1.0 - vehicle.shape).clamp(0.0, 1.0), low_fuel: share < LOW_FUEL, shift });
            }
            if matches!(make, Make::Car | Make::Motorcycle | Make::Bicycle) {
                road_speed = speed.abs();
            }
        }
    } else {
        feel.carried = None;
    }

    // The car going by that is felt the most (a parked one close by is not felt at all), and the nearest rotor.
    let mut nearest: Option<Passing> = None;
    for (entity, body, vehicle, _, _, _, _) in &cars {
        if Some(entity) == own_car || !matches!(Make::of(&vehicle.model), Make::Car | Make::Motorcycle) {
            continue;
        }
        let heavy = drive::heavy_layer(&vehicle.model, 1000.0).is_some();
        if let Some(p) = passing(me, body, heavy)
            && felt_more(p, nearest)
        {
            nearest = Some(p);
        }
    }
    let helicopter =
        hums.iter().filter(|(_, h)| h.sound == "rotor").map(|(b, _)| b.at.distance(me.at)).filter(|d| *d < ROTOR_REACH).reduce(f32::min);

    let world = World {
        engine,
        road_speed,
        passing: nearest,
        train: None,
        helicopter,
        thunder: feel.thunder,
        blast: (feel.blast > 0.0).then_some((0.0, feel.blast)),
        shot: feel.shot,
        crash: feel.crash,
        step: feel.step,
    };
    let limited = haptic::limit(haptic::raw(&world));
    feel.motors = haptic::motors(&limited);
    feel.mix = limited;
    feel.heard = Heard {
        engine: engine.is_some_and(|e| e.revs > 0.0),
        passing: nearest.filter(|p| haptic::passing_level(*p) > 0.02).map(|p| (p.lateral >= 0.0, p.distance)),
        shot: feel.shot > 0.5,
        crash: feel.crash > 0.2,
        thunder: feel.thunder > 0.1,
        blast: feel.blast > 0.1,
    };
}

pub struct FeelMixJoin;

impl Plugin for FeelMixJoin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Feel>().add_systems(Update, mix.in_set(Phase::Show).before(crate::join::rumble::rumble));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(at: Vec3, velocity: Vec3, yaw: f32) -> Body {
        Body { at, yaw, velocity, half: Vec3::ONE }
    }

    #[test]
    fn a_lorry_on_the_right_is_passing_on_the_right_and_far_ones_are_not_felt() {
        let me = body(Vec3::ZERO, Vec3::ZERO, 0.0);
        // Facing +z, the right is -x (as Bevy and oc-sound have it).
        let on_right = passing(&me, &body(Vec3::new(-6.0, 0.0, 3.0), Vec3::new(0.0, 0.0, 15.0), 0.0), true).unwrap();
        assert!(on_right.lateral > 5.5 && on_right.heavy && (on_right.speed - 15.0).abs() < 1e-4);
        let on_left = passing(&me, &body(Vec3::new(6.0, 0.0, 3.0), Vec3::new(0.0, 0.0, 15.0), 0.0), false).unwrap();
        assert!(on_left.lateral < -5.5 && !on_left.heavy);
        assert!(passing(&me, &body(Vec3::new(0.0, 0.0, 90.0), Vec3::ZERO, 0.0), true).is_none());
    }

    #[test]
    fn a_parked_car_next_to_the_player_is_heard_by_nothing() {
        let me = body(Vec3::ZERO, Vec3::ZERO, 0.0);
        let parked = passing(&me, &body(Vec3::new(2.0, 0.0, 0.0), Vec3::ZERO, 0.0), true).unwrap();
        assert_eq!(haptic::passing_level(parked), 0.0, "a car that is not moving does not swell past");
        let lorry = passing(&me, &body(Vec3::new(6.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 15.0), 0.0), true).unwrap();
        assert!(!felt_more(parked, None) && felt_more(lorry, Some(parked)), "a parked car does not hide the lorry behind it");
    }

    #[test]
    fn the_engine_reaches_the_mixer_with_its_revs_load_and_gear_change() {
        let car = Entity::from_raw_u32(7).unwrap();
        let mut carried = None;
        let (revs0, _, _) = wire_engine(&mut carried, car, Make::Car, 0.0, 0.0, 0.1);
        assert_eq!(revs0, 0.0, "idle to start with");
        let (mut revs, mut load, mut shifts): (f32, f32, f32) = (0.0, 0.0, 0.0);
        for i in 0..40 {
            // Pull away from standstill so the car climbs through its gears, as a drive does.
            let speed = i as f32 * 0.8;
            let (r, l, s) = wire_engine(&mut carried, car, Make::Car, speed, 1.0, 0.05);
            (revs, load, shifts) = (r.max(revs), l, shifts.max(s));
        }
        assert!(revs > 0.2 && load > 0.5, "revs {revs} load {load}: the car is pulling");
        assert!(shifts > 0.0, "a gear change is heard as it comes");
        let other = Entity::from_raw_u32(8).unwrap();
        let (fresh, _, _) = wire_engine(&mut carried, other, Make::Car, 0.0, 0.0, 0.1);
        assert_eq!(fresh, 0.0, "another car starts from idle");
    }

    #[test]
    fn a_bicycle_has_no_gears_and_its_revs_are_its_speed() {
        let bike = Entity::from_raw_u32(9).unwrap();
        let mut carried = None;
        let (revs, load, shift) = wire_engine(&mut carried, bike, Make::Bicycle, 6.0, 0.5, 0.1);
        assert!((revs - 0.5).abs() < 1e-5 && (load - 0.5).abs() < 1e-5 && shift == 0.0);
    }

    #[test]
    fn what_happens_fades_and_thunder_is_loud_close_and_silent_far() {
        assert_eq!(crash_level(1.0), 0.0, "a touch is nothing");
        assert!(crash_level(20.0) > crash_level(5.0) && crash_level(60.0) == 1.0);
        assert!((fade(1.0, 0.12, 0.12) - (-1.0f32).exp()).abs() < 1e-5, "a third after its time");
        assert!(thunder_level(1.0, 200.0) > thunder_level(1.0, 2000.0));
        assert_eq!(thunder_level(1.0, 3500.0), 0.0);
        let mut level = 0.2;
        bump(&mut level, 0.1);
        assert_eq!(level, 0.2, "the louder of a thing and what is still fading");
    }

    #[test]
    fn a_crash_of_the_player_sets_the_crash_level_and_nothing_else_does() {
        // The wire, as the system does it: a hard crash, then the level is in the mix only while it lasts.
        let mut crash = 0.0;
        bump(&mut crash, crash_level(20.0));
        let world = World { crash, ..World::default() };
        let m = haptic::limit(haptic::raw(&world));
        assert!(m.impact > 0.5 && m.engine == 0.0 && m.traffic == 0.0, "the crash is the impact alone");
        assert_eq!(haptic::motors(&haptic::limit(haptic::raw(&World::default()))), (0, 0));
    }
}
