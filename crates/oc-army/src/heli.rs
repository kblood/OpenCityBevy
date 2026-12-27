//! The army's one armed helicopter: it comes, warns, attacks along straight lines, and rests in a wide circle between two attacks.
//!
//! The orders and the way it clears roofs follow the pilot of the aircraft crate, with a simpler machine under it.

use crate::{SEA, ahead, flat, wrap, yaw_of};
use glam::{Vec2, Vec3};
use oc_city::collide::World;

const CRUISE: f32 = 34.0;
const ATTACK: f32 = 27.0;
const ACCEL: f32 = 8.0;
const CLIMB: f32 = 8.0;
/// The room it leaves over roofs, and how far ahead it looks for them, in seconds.
const CLEAR: f32 = 10.0;
const LOOK: f32 = 5.0;
pub const COMES_FROM: f32 = 320.0;
const GONE: f32 = 430.0;
/// Its circle: radius, height, speed. The police fly lower and closer.
const CIRCLE: (f32, f32, f32) = (78.0, 58.0, 17.0);
const LOW: f32 = 27.0;
/// Seconds from the loudspeaker to the first attack, and between two attacks.
pub const WARNING: f64 = 7.0;
pub const REST: f64 = 10.0;
/// It has fuel and rounds for this many attacks, and then it goes.
pub const PASSES: u8 = 6;
/// It fires between these distances from the target.
const FIRE: (f32, f32) = (78.0, 22.0);
const GAP: f64 = 0.1;
/// The rounds walk along the line, from this far before the target to this far behind it.
const WALK: (f32, f32) = (-16.0, 12.0);
pub const HEALTH: f32 = 700.0;
/// Below this share it smokes.
pub const SMOKES: f32 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    /// Fly there; `at.y` is the height.
    FlyTo { at: Vec3, speed: f32 },
    /// Circle a place, `height` above its ground, looking at it.
    Orbit { centre: Vec2, height: f32, radius: f32, speed: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Come,
    Warn {
        until: f64,
    },
    Circle {
        until: f64,
    },
    /// Along `way` over `spot`.
    Pass {
        spot: Vec2,
        way: Vec2,
    },
    Leave,
    Fall,
    Down,
}

/// What it does this frame, for the ears and the eyes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Warn,
    /// It turns in. A good moment to run aside.
    Attack,
    /// One round towards this place on the ground.
    Round(Vec2),
    /// It was hit too often and falls.
    Falls,
    /// Into the bay, where it sinks.
    Splash,
    Crash,
}

#[derive(Clone, Copy, Debug)]
pub struct Heli {
    pub at: Vec3,
    pub velocity: Vec3,
    pub yaw: f32,
    /// Nose down and lean to the left, for drawing.
    pub nose: f32,
    pub bank: f32,
    pub health: f32,
    pub stage: Stage,
    pub passes: u8,
    post: Vec2,
    next_round: f64,
}
impl Heli {
    pub fn new(at: Vec3, goal: Vec2) -> Heli {
        Heli {
            at,
            velocity: Vec3::ZERO,
            yaw: yaw_of(goal - flat(at)),
            nose: 0.0,
            bank: 0.0,
            health: HEALTH,
            stage: Stage::Come,
            passes: 0,
            post: goal,
            next_round: 0.0,
        }
    }
    pub fn flies(&self) -> bool {
        !matches!(self.stage, Stage::Fall | Stage::Down)
    }
    /// Far away on its way home: it can be taken away.
    pub fn gone(&self) -> bool {
        self.stage == Stage::Leave && flat(self.at).distance(self.post) > GONE
    }
    pub fn leave(&mut self) {
        if self.flies() {
            self.stage = Stage::Leave;
        }
    }
    /// The way back while it leaves, when the player was found again. Its attacks are not refilled.
    pub fn back(&mut self) {
        if self.stage == Stage::Leave && self.passes < PASSES {
            self.stage = Stage::Come;
        }
    }
    pub fn hurt(&mut self, amount: f32) {
        self.health = (self.health - amount).max(0.0);
    }

    /// One step. `goal` is where they believe the player is; `seen` whether anybody sees them, and `open` whether it may shoot:
    /// the player has not given up and nobody else is near the line.
    pub fn step(
        &mut self,
        now: f64,
        dt: f32,
        land: &World,
        goal: Vec2,
        seen: bool,
        open: bool,
        chance: impl FnOnce() -> f32,
    ) -> Option<Cue> {
        let here = flat(self.at);
        if self.flies() && self.health <= 0.0 {
            self.stage = Stage::Fall;
            return Some(Cue::Falls);
        }
        if self.stage != Stage::Leave {
            self.post = goal;
        }
        let circle = Order::Orbit { centre: goal, height: CIRCLE.1, radius: CIRCLE.0, speed: CIRCLE.2 };
        match self.stage {
            Stage::Down => None,
            Stage::Fall => {
                self.yaw = wrap(self.yaw + 2.6 * dt);
                self.velocity.y -= 7.0 * dt;
                self.velocity *= Vec3::new(1.0 - 0.3 * dt, 1.0, 1.0 - 0.3 * dt);
                let dry = self.at.y >= SEA;
                self.at += self.velocity * dt;
                (self.nose, self.bank) = (0.35, (self.yaw * 2.0).sin() * 0.3);
                let ground = land.ground(flat(self.at), self.at.y + 3.0, 0.5);
                if self.at.y > ground {
                    let wet = self.at.y < SEA;
                    if wet {
                        self.velocity = self.velocity.clamp_length_max(2.5);
                    }
                    return (dry && wet).then_some(Cue::Splash);
                }
                (self.at.y, self.velocity, self.stage) = (ground, Vec3::ZERO, Stage::Down);
                Some(Cue::Crash)
            }
            Stage::Come => {
                self.fly(circle, land, dt);
                (here.distance(goal) < CIRCLE.0 * 1.5 && seen).then(|| {
                    self.stage = Stage::Warn { until: now + WARNING };
                    Cue::Warn
                })
            }
            Stage::Warn { until } => {
                self.fly(circle, land, dt);
                if now >= until {
                    self.stage = Stage::Circle { until: now };
                }
                None
            }
            Stage::Circle { until } => {
                self.fly(circle, land, dt);
                let far = here.distance(goal);
                if self.passes >= PASSES {
                    self.stage = Stage::Leave;
                } else if now >= until && seen && open && (50.0..120.0).contains(&far) {
                    self.passes += 1;
                    self.stage = Stage::Pass { spot: goal, way: (goal - here) / far };
                    return Some(Cue::Attack);
                }
                None
            }
            Stage::Pass { spot, way } => {
                let left = (spot - here).dot(way);
                let far = spot + way * 110.0;
                self.fly(Order::FlyTo { at: Vec3::new(far.x, LOW, far.y), speed: ATTACK }, land, dt);
                if left < -70.0 {
                    self.stage = Stage::Circle { until: now + REST };
                    return None;
                }
                // Creeping over a roof it does not fire.
                if !(FIRE.1..FIRE.0).contains(&left) || !open || now < self.next_round || flat(self.velocity).length() < 14.0 {
                    return None;
                }
                self.next_round = now + GAP;
                let t = (FIRE.0 - left) / (FIRE.0 - FIRE.1);
                let aside = Vec2::new(-way.y, way.x) * (chance() - 0.5) * 1.8;
                Some(Cue::Round(spot + way * (WALK.0 + (WALK.1 - WALK.0) * t) + aside))
            }
            Stage::Leave => {
                let away = (here - self.post).normalize_or(ahead(self.yaw));
                let to = here + away * 200.0;
                self.fly(Order::FlyTo { at: Vec3::new(to.x, CIRCLE.1 + 30.0, to.y), speed: CRUISE }, land, dt);
                None
            }
        }
    }

    fn fly(&mut self, order: Order, land: &World, dt: f32) {
        let here = flat(self.at);
        let going = flat(self.velocity);
        let (way, mut height, face) = match order {
            Order::FlyTo { at, speed } => {
                let off = flat(at) - here;
                (off.normalize_or_zero() * speed.min(off.length() * 0.5), at.y, None)
            }
            Order::Orbit { centre, height, radius, speed } => {
                let out = here - centre;
                let r = out.length();
                if r > radius * 2.0 {
                    // Come in beside the circle, not across it.
                    let side = Vec2::new(out.y, -out.x) / r * radius;
                    ((centre + side - here).normalize_or_zero() * CRUISE, height, None)
                } else {
                    let out = if r > 0.5 { out / r } else { Vec2::X };
                    let inwards = ((r - radius) * 0.35).clamp(-speed, speed);
                    // Broadside on: its gun looks at the middle.
                    (Vec2::new(out.y, -out.x) * speed - out * inwards, height, Some(yaw_of(-out)))
                }
            }
        };
        // Roofs and trees ahead: rise in time, and wait in front of them if there was none.
        let reach = (going * LOOK).clamp_length_max(150.0);
        let steps = (reach.length() / 9.0).ceil() as u32;
        let ahead_of_it = (0..=steps).map(|i| here + reach * (i as f32 / steps.max(1) as f32));
        let tops = ahead_of_it.map(|p| land.ground(p, 500.0, 6.0).max(land.treetop(p, 6.0)));
        let free = tops.fold(0.0, f32::max) + CLEAR;
        height = height.max(free);
        let short = free - self.at.y;
        let way = if short > 1.0 { way * (1.0 - (short - 1.0) / 9.0).clamp(0.0, 1.0) } else { way };
        let push = (way - going).clamp_length_max(ACCEL * dt);
        let lift = ((height - self.at.y) * 0.6).clamp(-CLIMB, CLIMB);
        self.velocity += Vec3::new(push.x, (lift - self.velocity.y).clamp(-6.0 * dt, 6.0 * dt), push.y);
        self.at += self.velocity * dt;
        let look = face.or((going.length() > 4.0).then(|| yaw_of(going)));
        if let Some(look) = look {
            self.yaw = wrap(self.yaw + wrap(look - self.yaw).clamp(-1.1 * dt, 1.1 * dt));
        }
        let nose = flat(self.velocity).dot(ahead(self.yaw)) / CRUISE * 0.3;
        let bank = -flat(self.velocity).dot(crate::right(self.yaw)) / CRUISE * 0.3;
        self.nose += (nose - self.nose) * (2.0 * dt).min(1.0);
        self.bank += (bank - self.bank) * (2.0 * dt).min(1.0);
    }
}

/// How near a shot from `a` to `b` came to the machine; under 0 it hit.
pub fn passes(at: Vec3, yaw: f32, a: Vec3, b: Vec3) -> f32 {
    let nose = ahead(yaw);
    let way = b - a;
    // The cabin and the tail boom, as balls.
    [(1.4, 1.4, 1.45), (-0.9, 1.6, 1.3), (-3.4, 1.8, 0.6), (-5.6, 2.0, 0.6)]
        .into_iter()
        .map(|(along, up, wide)| {
            let q = at + Vec3::new(nose.x * along, up, nose.y * along);
            let t = ((q - a).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
            q.distance(a + way * t) - wide
        })
        .fold(f32::INFINITY, f32::min)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_city::collide::{Kind, Obb};

    #[test]
    fn it_warns_then_attacks_with_rests_and_goes_home_without_touching_a_roof() {
        let tower = Obb::new(Vec3::new(60.0, 40.0, 20.0), Vec3::new(30.0, 80.0, 30.0), 0.3, 0.0, Kind::Solid);
        let land = World::from_boxes(vec![tower]);
        let goal = Vec2::new(0.0, 0.0);
        let mut h = Heli::new(Vec3::new(0.0, 60.0, COMES_FROM), goal);
        let (mut now, mut warned, mut attacks, mut rounds, mut hits) = (0.0, None, vec![], 0, 0);
        while !h.gone() {
            match h.step(now, 0.05, &land, goal, true, true, || 0.5) {
                Some(Cue::Warn) => warned = Some(now),
                Some(Cue::Attack) => attacks.push(now),
                Some(Cue::Round(p)) => {
                    (rounds, hits) = (rounds + 1, hits + usize::from(p.distance(goal) < 0.7));
                }
                other => assert_eq!(other, None),
            }
            assert!(h.at.y > land.ground(flat(h.at), 500.0, 3.0) + 1.0, "in the tower at {now:.1}: {h:?}");
            now += 0.05;
            assert!(now < 500.0, "{h:?}");
        }
        assert_eq!(attacks.len(), PASSES as usize);
        assert!(attacks[0] - warned.unwrap() >= WARNING && attacks.windows(2).all(|w| w[1] - w[0] > REST));
        // Many rounds near, few where the player stands.
        assert!(rounds > 60 && hits > 0 && hits < rounds / 6, "{hits} of {rounds}");
    }

    /// The real city, where it has been fetched: up from its streets, attacks on somebody there, and home.
    #[test]
    fn it_flies_into_no_tree_of_the_real_city() {
        let folder = std::env::var_os("OC_CITY")
            .map_or(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/imported/city-export"), std::path::PathBuf::from);
        if !folder.exists() {
            return;
        }
        let city = oc_city::export::City::read(&folder).unwrap();
        let land = World::from_city(&city);
        let over = |p: Vec2| land.ground(p, 500.0, 2.0).max(land.treetop(p, 2.0));
        // Places in the streets beside trees, and the way across the tree there.
        let sides = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y];
        let trees = city.tiles.iter().flat_map(|t| &t.trees).step_by(90);
        let starts = trees.filter_map(|t| {
            let free = |s: &Vec2| over(Vec2::new(t.x, t.z) - *s * 7.0) < 0.3;
            sides.into_iter().find(free).map(|s| (Vec2::new(t.x, t.z) - s * 7.0, s))
        });
        let starts: Vec<(Vec2, Vec2)> = starts.collect();
        assert!(starts.len() > 15, "{}", starts.len());
        for (i, (from, way)) in starts.into_iter().enumerate() {
            let goal = from + way * 150.0;
            let mut h = Heli::new(Vec3::new(from.x, 0.0, from.y), goal);
            // Every sixth of them flies all its attacks and leaves.
            let (mut now, end) = (0.0, if i % 6 == 0 { 400.0 } else { 20.0 });
            while now < end && !h.gone() {
                h.step(now, 0.05, &land, goal, true, true, || 0.5);
                assert!(h.at.y > land.treetop(flat(h.at), 2.0) + 1.0, "in a tree at {now:.1}: {h:?}");
                assert!(now < 20.0 || h.at.y > 20.0, "low at {now:.1}: {h:?}");
                now += 0.05;
            }
            assert!(end < 100.0 || h.gone() && h.at.y > 60.0, "{h:?}");
        }
    }

    #[test]
    fn it_can_be_shot_down_and_does_not_attack_somebody_who_gave_up() {
        let land = World::from_boxes(vec![]);
        let mut h = Heli::new(Vec3::new(0.0, 60.0, 100.0), Vec2::ZERO);
        let cue = |c: &Option<Cue>| matches!(c, Some(Cue::Attack | Cue::Round(_)));
        assert!((0..2000).all(|i| !cue(&h.step(i as f64 * 0.05, 0.05, &land, Vec2::ZERO, true, false, || 0.5))));
        let gun = Vec3::new(3.0, 1.4, 2.0);
        assert!(passes(h.at, h.yaw, gun, h.at + Vec3::Y * 1.6) < 0.0 && passes(h.at, h.yaw, gun, h.at + Vec3::Y * 9.0) > 1.0);
        h.hurt(HEALTH);
        let cues: Vec<Cue> =
            (0..400).filter_map(|i| h.step(100.0 + i as f64 * 0.05, 0.05, &land, Vec2::ZERO, true, true, || 0.5)).collect();
        assert_eq!((cues, h.at.y), (vec![Cue::Falls, Cue::Crash], 0.0));
        // Over the bay it goes under and sinks to the bottom.
        let mut bay = World::from_boxes(vec![]);
        bay.shore = Some(oc_city::collide::Shore { bed: |_| -9.0, wheels: |p, _| p });
        let mut h = Heli::new(Vec3::new(0.0, 30.0, 0.0), Vec2::ZERO);
        h.hurt(HEALTH);
        let cues: Vec<Cue> = (0..400).filter_map(|i| h.step(i as f64 * 0.05, 0.05, &bay, Vec2::ZERO, true, true, || 0.5)).collect();
        assert_eq!((cues, h.at.y), (vec![Cue::Falls, Cue::Splash, Cue::Crash], -9.0));
    }
}
