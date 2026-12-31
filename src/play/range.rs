//! The shooting range of the scripts: people and cars set down to be shot at, things that lie there lit, and one careful shot.

use super::*;
use bevy::input::{
    mouse::{MouseScrollUnit, MouseWheel},
    touch::TouchPhase,
};
use oc_combat::{plugin::Launch, throw::Thing, wants::Incoming};

/// The messages of these steps.
#[derive(SystemParam)]
pub(super) struct Shelf<'w, 's> {
    blocks: MessageWriter<'w, oc_economy::wants::Blocks>,
    scrap: Query<'w, 's, &'static crate::join::bodywork::Off>,
    launch: MessageWriter<'w, Launch>,
    release: MessageWriter<'w, Release>,
    /// The red rings.
    pub(super) rings: Res<'w, Incoming>,
}

/// The seat of a motorbike, off its middle: to the left, ahead and up to the rider's chest.
const SEAT: Vec3 = Vec3::new(0.38, 1.0, 0.05);
/// From the hips of somebody who sits up to their chest.
pub(super) const LAP: f32 = 0.48;
/// The stunner carries nine metres, and somebody takes a step meanwhile.
const NEAR: f32 = 8.0;

#[derive(Default)]
pub(super) struct Range {
    made: Vec<Entity>,
    /// Whom the last careful shot was meant for.
    last: Option<Entity>,
    /// Where the one who fell was last seen, and whether a medic has been beside them since.
    lay: Vec2,
    tended: bool,
    /// When the trigger, or the wheel of the mouse, was last used in this step.
    pressed_at: f32,
}

/// So near a medic is at work on somebody.
const TENDS: f32 = 3.5;

/// Whether medics have helped: `out` of a car, or up or away. `there` is (seated, dead) of the patient, or nobody if they are gone, and
/// `tended` whether a medic has been beside them. Nobody can still help one who is gone.
fn helped(out: bool, there: Option<(bool, bool)>, tended: bool) -> (Option<bool>, &'static str) {
    match there {
        None if out || !tended => (Some(false), "gone, and nobody had been at work"),
        None => (Some(true), "taken along"),
        _ if !tended => (None, "no medic has been there"),
        Some((_, false)) if !out => (Some(true), "on their feet"),
        Some((false, _)) if out => (Some(true), "lifted out of the car"),
        Some((true, _)) => (None, "still in the car"),
        Some(_) => (None, "still lies there"),
    }
}

impl Range {
    /// In every frame, whatever the step: who helps comes and goes while the script looks elsewhere.
    pub fn watch(&mut self, people: &[Man]) {
        let Some(who) = self.last else { return };
        if let Some(m) = people.iter().find(|m| m.id == who) {
            self.lay = flat(m.at);
        }
        let medic = |m: &&Man| m.role == Role::Medic && m.id != who && m.seated.is_none() && !m.dead;
        self.tended = self.tended || people.iter().filter(medic).any(|m| flat(m.at).distance(self.lay) < TENDS);
    }

    /// Whom `fight` has just seen fall: `regard` and `upto` are about them now.
    pub(super) fn fell(&mut self, who: Entity) {
        self.last = Some(who);
    }

    /// Where to aim for the chest of somebody.
    fn chest(w: &World, who: &Man) -> Vec3 {
        match who.seated.and_then(|s| w.cars.iter().find(|c| c.id == s.car)) {
            // They are where their hips are.
            Some(c) if c.half.x > 0.6 => who.at + Vec3::Y * LAP,
            Some(c) => {
                let (ahead, left) = (Vec3::new(c.yaw.sin(), 0.0, c.yaw.cos()), Vec3::new(c.yaw.cos(), 0.0, -c.yaw.sin()));
                c.at + left * SEAT.x + Vec3::Y * SEAT.y + ahead * SEAT.z
            }
            None if who.act == Act::Limp || who.dead => who.at + Vec3::Y * 0.3,
            None => who.at + Vec3::Y * 1.2,
        }
    }

    fn target<'a>(&self, w: &'a World, drivers: bool) -> Option<&'a Man> {
        let stands = |car: Entity| w.cars.iter().any(|c| c.id == car && c.vehicle.keeper == Keeper::Civilian && c.velocity.length() < 1.0);
        let fits = |m: &&Man| {
            let made = self.made.contains(&m.id);
            let right = if drivers { !made && m.seated.is_some_and(|s| s.seat == 0 && stands(s.car)) } else { made };
            right && !m.dead && m.act != Act::Limp && m.at.distance(w.me.at) < NEAR
        };
        w.people.iter().filter(fits).min_by(|a, b| a.at.distance(w.me.at).total_cmp(&b.at.distance(w.me.at)))
    }

    /// Whether the step is done and whether it worked; a place for the player goes into `place`.
    pub fn go(
        &mut self,
        play: &Play,
        w: &World,
        (send, shelf, commands, hands): (&mut Send, &mut Shelf, &mut Commands, &mut Hands),
        words: &[&str],
        first: bool,
        place: &mut Option<(Vec2, f32)>,
    ) -> Option<bool> {
        let number = |i: usize| words.get(i).and_then(|w| w.parse::<f32>().ok());
        let word = |i: usize| words.get(i).copied().unwrap_or("");
        let (t, now) = (play.t, w.clock.seconds);
        match word(0) {
            "set" => {
                let (what, model) = (word(1), word(5));
                if first {
                    let at = Vec3::new(number(2).unwrap_or(0.0), 0.4, number(3).unwrap_or(0.0));
                    let yaw = number(4).unwrap_or(0.0).to_radians();
                    // A resident is one of the crowd, so the street gives them a walk and the hacks' owners are among them.
                    let owner = if what == "resident" { oc_people::plugin::PEOPLE } else { "script" };
                    // A removable test post. Like a garage shutter its drawing and solid share one key.
                    if matches!(what, "post" | "clearpost") {
                        let post = oc_economy::buildings::Block {
                            centre: at.with_y(0.9),
                            size: Vec3::new(0.16, 1.8, 0.16),
                            yaw,
                            colour: 0xe6a43b,
                            solid: true,
                        };
                        let blocks = if what == "post" { vec![post] } else { Vec::new() };
                        shelf.blocks.write(oc_economy::wants::Blocks { key: "script/shutter/post".into(), blocks });
                        return None;
                    }
                    if !matches!(what, "person" | "resident") {
                        let entity = commands.spawn_empty().id();
                        let (model, keeper) = (model.into(), Keeper::Civilian);
                        let paint = u32::from_str_radix(word(6), 16).unwrap_or(0xc8482e);
                        // `set car x z yaw model paint parked`: a civilian car at rest, as the city parks them, not one on the move.
                        let motion = if word(7) == "parked" { Motion::Still } else { Motion::Free };
                        send.car.write(MakeCar { entity, owner, model, paint, keeper, at, yaw, motion });
                        self.made.push(entity);
                    }
                    if what != "car" {
                        let entity = commands.spawn_empty().id();
                        let seed = 20 + self.made.len() as u32;
                        send.person.write(MakePerson { entity, owner, role: Role::Civilian, seed, at, yaw });
                        self.made.push(entity);
                    }
                    return None;
                }
                if what != "driver" {
                    // Once they are there.
                    if matches!(what, "person" | "resident") && !model.is_empty() && t > 0.15 && t - w.dt <= 0.15 {
                        let Some(&who) = self.made.last() else { return Some(false) };
                        send.give.write(GiveWeapon { who, weapon: model.into(), rounds: 0 });
                    }
                    return (t > 0.3).then_some(true);
                }
                let &[.., car, who] = self.made.as_slice() else { return Some(false) };
                if w.people.iter().any(|m| m.id == who && m.seated.is_some()) {
                    return Some(true);
                }
                send.get_in.write(GetIn { who, car, seat: 0, force: false });
                (t > 3.0).then_some(false)
            }
            "sweep" => {
                self.made.drain(..).for_each(|e| commands.entity(e).try_despawn());
                self.last = None;
                Some(true)
            }
            "lay" => {
                let thing = match word(1) {
                    "grenade" => Thing::Grenade,
                    "gas" => Thing::Gas,
                    "smoke" => Thing::Smoke,
                    "flare" => Thing::Flare,
                    "firebottle" => Thing::Bottle,
                    _ => return Some(false),
                };
                let at = Vec3::new(number(2).unwrap_or(0.0), number(3).unwrap_or(0.0), number(4).unwrap_or(0.0));
                let velocity = Vec3::NEG_Y * 0.2;
                let fuse = number(5).map(f64::from);
                shelf.launch.write(Launch { thing, at, velocity, by: w.me.id, own: None, harm: 0.0, fuse, mark: None });
                Some(true)
            }
            // Whether that weapon is in the hand, or nothing at all: `holds none`.
            "holds" => {
                let held = if w.held.weapon.is_empty() { "none" } else { w.held.weapon.as_str() };
                if held == word(1) { Some(true) } else { (t > 2.0).then_some(false) }
            }
            "arm" => {
                if first {
                    self.pressed_at = 0.0;
                }
                if w.held.weapon == word(1) {
                    // Until it is in the hand.
                    return (t > self.pressed_at + 1.0).then_some(true);
                }
                self.pressed_at = t;
                if t > 14.0 {
                    return Some(false);
                }
                // One notch of the wheel at a time.
                if (t % 0.3) < w.dt {
                    let (unit, window, phase) = (MouseScrollUnit::Line, Entity::PLACEHOLDER, TouchPhase::Moved);
                    send.wheel.write(MouseWheel { unit, x: 0.0, y: -1.0, window, phase });
                }
                None
            }
            "stun" => {
                if first {
                    (self.last, self.pressed_at) = (None, -1.0);
                }
                let shot = self.last.and_then(|who| w.people.iter().find(|m| m.id == who));
                if let Some(m) = shot.filter(|m| m.act == Act::Limp) {
                    play.say(
                        now,
                        format!("stunned at {:.1} m, seated {}, health {:.0}", m.at.distance(w.me.at), m.seated.is_some(), m.health),
                    );
                    return Some(true);
                }
                // Lowered until somebody is there: a driver who sees it raised does not stop, but drives off or gets out.
                if let Some(m) = self.target(w, word(1) == "driver") {
                    hands.buttons.push(MouseButton::Right);
                    let (to, far) = (Range::chest(w, m), m.at.distance(w.me.at));
                    let off = play.look(w, hands, to);
                    if off < 0.02 + 0.08 / far.max(1.0) && w.held.aiming && t > self.pressed_at + 0.75 {
                        (self.last, self.pressed_at) = (Some(m.id), t);
                        play.say(now, format!("fires at {:.1} m, seated {}, rounds {}", far, m.seated.is_some(), w.held.loaded));
                    }
                }
                if self.pressed_at >= 0.0 && t < self.pressed_at + 0.1 {
                    hands.buttons.push(MouseButton::Left);
                }
                (t > number(2).unwrap_or(20.0)).then_some(false)
            }
            "upto" | "regard" if word(1) == "door" => {
                let door = shelf.scrap.iter().filter(|p| self.made.contains(&p.car)).find_map(|p| p.resting_door());
                let Some(at) = door else { return (t > 6.0).then_some(false) };
                if word(0) == "upto" {
                    *place = Some((flat(at) + Vec2::X * 2.0, -std::f32::consts::FRAC_PI_2));
                    return Some(true);
                }
                play.look(w, hands, at);
                (t > 1.0).then_some(true)
            }
            "upto" | "regard" => {
                let Some(m) = self.last.and_then(|who| w.people.iter().find(|m| m.id == who)) else { return Some(false) };
                if word(0) == "regard" {
                    play.look(w, hands, Range::chest(w, m));
                    return (t > number(1).unwrap_or(1.0)).then_some(true);
                }
                let car = m.seated.and_then(|s| w.cars.iter().find(|c| c.id == s.car));
                let (yaw, wide) = car.map_or((m.yaw, 0.6), |c| (c.yaw, c.half.x));
                let left = Vec2::new(yaw.cos(), -yaw.sin());
                *place = Some((flat(m.at) + left * (wide + number(1).unwrap_or(1.6)), (-left.x).atan2(-left.y)));
                Some(true)
            }
            "fell" => {
                if first {
                    let Some(m) = self.made.iter().rev().find_map(|e| w.people.iter().find(|m| m.id == *e)) else { return Some(false) };
                    let at = Range::chest(w, m);
                    // Nobody's deed: with a culprit the police would hunt the player while the medics are on their way.
                    send.hurt.write(Hurt { who: m.id, by: None, amount: 500.0, how: Harm::Shot, at, push: Vec3::ZERO });
                    // As other systems do with their dead: from now on they are the city's, and so is the car.
                    let theirs = [Some(m.id), m.seated.map(|s| s.car)];
                    shelf.release.write_batch(theirs.into_iter().flatten().map(|entity| Release { entity, to: "core" }));
                    play.say(now, format!("fells the one at {:.0}, seated {}", m.at, m.seated.is_some()));
                    (self.last, self.lay, self.tended) = (Some(m.id), flat(m.at), false);
                    return None;
                }
                let dead = w.people.iter().any(|m| Some(m.id) == self.last && m.dead);
                (dead || t > 1.0).then_some(dead)
            }
            "helped" => {
                let Some(who) = self.last else { return Some(false) };
                let there = w.people.iter().find(|m| m.id == who).map(|m| (m.seated.is_some(), m.dead));
                let (done, how) = helped(word(1) == "out", there, self.tended);
                let done = done.or((t > number(2).unwrap_or(30.0)).then_some(false));
                if let Some(helped) = done {
                    play.say(now, format!("{}: {how}", if helped { "helped" } else { "NOT helped" }));
                }
                done
            }
            "how" => {
                for m in w.people.iter().filter(|m| self.made.contains(&m.id)) {
                    let car = m.seated.and_then(|s| w.cars.iter().find(|c| c.id == s.car)).map(|c| c.vehicle.model.as_str());
                    play.say(now, format!("HOW at {:.1}: health {:.0}, {:?}, dead {}, in {car:?}", m.at, m.health, m.act, m.dead));
                }
                Some(true)
            }
            _ => Some(false),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_those_a_medic_was_with_are_helped() {
        let is = |out, there, tended| helped(out, there, tended).0;
        // Somebody who vanished with nobody at work.
        assert_eq!([is(false, None, false), is(true, None, false), is(true, None, true)], [Some(false); 3]);
        assert_eq!([is(false, None, true), is(false, Some((false, false)), true), is(true, Some((false, true)), true)], [Some(true); 3]);
        // Not yet: nobody is there, still in the car, still on the ground.
        assert_eq!(
            [is(true, Some((false, true)), false), is(true, Some((true, true)), true), is(false, Some((false, true)), true)],
            [None; 3]
        );
    }

    #[test]
    fn a_medic_counts_only_beside_the_patient() {
        let mut world = bevy::ecs::world::World::new();
        let [who, medic] = [(); 2].map(|()| world.spawn_empty().id());
        let man = |id, role, x: f32, dead| Man {
            id,
            at: Vec3::new(x, 0.0, 0.0),
            role,
            yaw: 0.0,
            act: Act::Move,
            seated: None,
            dead,
            health: 0.0,
            seed: 0,
        };
        let mut range = Range { last: Some(who), ..Range::default() };
        range.watch(&[man(who, Role::Civilian, 20.0, true), man(medic, Role::Medic, 0.0, false)]);
        assert!(!range.tended);
        range.watch(&[man(who, Role::Civilian, 20.0, true), man(medic, Role::Civilian, 21.0, false)]);
        assert!(!range.tended);
        // Also when the patient is gone in the same frame, and it is not forgotten.
        range.watch(&[man(medic, Role::Medic, 21.0, false)]);
        range.watch(&[]);
        assert!(range.tended);
    }
}
