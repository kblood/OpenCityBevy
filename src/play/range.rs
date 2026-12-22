//! The shooting range of the scripts: people and cars set down to be shot at, things that lie there lit, and one careful shot.

use super::*;
use bevy::input::{
    mouse::{MouseScrollUnit, MouseWheel},
    touch::TouchPhase,
};
use oc_combat::{plugin::Launch, throw::Thing, wants::Incoming};

/// The messages of these steps.
#[derive(SystemParam)]
pub(super) struct Shelf<'w> {
    launch: MessageWriter<'w, Launch>,
    release: MessageWriter<'w, Release>,
    /// The red rings.
    pub(super) rings: Res<'w, Incoming>,
}

/// The seat behind the wheel, off the middle of a car: to the left, ahead and up to the driver's chest.
const SEAT: Vec3 = Vec3::new(0.38, 1.0, 0.05);
/// The stunner carries nine metres, and somebody takes a step meanwhile.
const NEAR: f32 = 8.0;

#[derive(Default)]
pub(super) struct Range {
    made: Vec<Entity>,
    /// Whom the last careful shot was meant for.
    last: Option<Entity>,
    /// When the trigger, or the wheel of the mouse, was last used in this step.
    pressed_at: f32,
}

impl Range {
    /// Where to aim for the chest of somebody.
    fn chest(w: &World, who: &Man) -> Vec3 {
        match who.seated.and_then(|s| w.cars.iter().find(|c| c.id == s.car)) {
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
                    let owner = "script";
                    if what != "person" {
                        let entity = commands.spawn_empty().id();
                        let (model, keeper) = (model.into(), Keeper::Civilian);
                        send.car.write(MakeCar { entity, owner, model, paint: 0xc8482e, keeper, at, yaw, motion: Motion::Free });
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
                    send.hurt.write(Hurt { who: m.id, by: Some(w.me.id), amount: 500.0, how: Harm::Shot, at, push: Vec3::ZERO });
                    // As other systems do with their dead: from now on they are the city's, and so is the car.
                    let theirs = [Some(m.id), m.seated.map(|s| s.car)];
                    shelf.release.write_batch(theirs.into_iter().flatten().map(|entity| Release { entity, to: "core" }));
                    play.say(now, format!("fells the one at {:.0}, seated {}", m.at, m.seated.is_some()));
                    self.last = Some(m.id);
                    return None;
                }
                let dead = w.people.iter().any(|m| Some(m.id) == self.last && m.dead);
                (dead || t > 1.0).then_some(dead)
            }
            "helped" => {
                let Some(who) = self.last else { return Some(false) };
                let there = w.people.iter().find(|m| m.id == who);
                let helped = match word(1) {
                    "out" => there.is_some_and(|m| m.seated.is_none()),
                    _ => there.is_none_or(|m| !m.dead),
                };
                if helped {
                    let how = there.map_or("taken along", |m| if m.dead { "lifted out of the car" } else { "on their feet" });
                    play.say(now, format!("helped: {how}"));
                }
                (helped || t > number(2).unwrap_or(30.0)).then_some(helped)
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
