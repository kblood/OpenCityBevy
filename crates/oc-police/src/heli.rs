//! The police helicopter: it lifts off from its pad at three stars, follows whoever its crew sees, looks along the streets for
//! whoever they lost, and goes home. It can be driven off and shot down. And the rules of its door gunner.

use crate::{
    ahead, flat, over_water, right,
    roads::{Path, Roads},
    wrap, yaw_of,
};
use glam::{Vec2, Vec3};

pub const FROM_STARS: u8 = 3;
/// It stays while there are this many.
pub const STAYS_TO: u8 = 2;
pub const GUNS_FROM: u8 = 4;
/// Seconds from the third star until it lifts off, and from a loss until the next one does.
pub const CALL: f64 = 12.0;
pub const AGAIN: f64 = 75.0;
/// Helicopters in one hunt, never two at a time.
pub const PER_HUNT: u32 = 2;

/// Height over the streets, over the roofs in its way, and over somebody who flies.
pub const ALTITUDE: f32 = 46.0;
const OVER_ROOFS: f32 = 12.0;
const OVER_TARGET: f32 = 22.0;
const TOP: f32 = 42.0;
const ACCEL: f32 = 9.0;
const CLIMB: f32 = 9.0;
/// Radius of its circle over somebody on the ground and round an aircraft, and how fast it goes round.
const ORBIT: (f32, f32, f32) = (26.0, 45.0, 0.11);
/// Radius and height when a story has called it: far enough off and low enough to be in the picture of whoever flees from it.
const CALLED: (f32, f32) = (58.0, 30.0);
const LINGER: f32 = 8.0;
/// From the middle of the cabin down to the skids.
pub const SKID: f32 = 1.31;
/// The hull of the model as balls: how far ahead of the middle of the cabin and above it, and the radius. Nose, cabin, engine, boom, fin.
const HULL: [(f32, f32, f32); 9] = [
    (2.5, -0.25, 0.6),
    (1.4, 0.1, 1.1),
    (0.0, 0.1, 1.15),
    (-0.8, 1.2, 0.75),
    (-2.1, 0.4, 0.85),
    (-3.5, 0.55, 0.5),
    (-4.7, 0.55, 0.5),
    (-5.9, 0.6, 0.5),
    (-7.2, 0.9, 1.0),
];
pub const BEAM_RADIUS: f32 = 5.5;
const SLEW: f32 = 22.0;
const WORKS_WITHIN: f32 = 110.0;
/// Speed of the search along the streets, and how wide the light swings.
const SEARCH: (f32, f32) = (11.0, 8.0);

pub const HEALTH: f32 = 260.0;
/// It smokes below the first share of its health and flies home below the second.
pub const SMOKES: f32 = 0.6;
const DRIVEN_OFF: f32 = 0.35;
/// How fast it comes down without an engine, and how far it can still steer.
const FALL: (f32, f32) = (7.5, 13.0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Flying,
    /// Back on the pad.
    Landed,
    /// The engine is dead: down to this place.
    Falling(Vec2),
    /// A wreck, for this many seconds.
    Down(f32),
}

#[derive(Clone, Copy, Debug)]
pub enum Task {
    /// Somebody the police can see.
    Follow { at: Vec3, velocity: Vec2 },
    /// Along a street.
    Search { at: Vec2, yaw: f32 },
}

#[derive(Clone, Copy, Debug)]
pub struct Heli {
    /// The middle of the cabin.
    pub at: Vec3,
    pub velocity: Vec3,
    pub yaw: f32,
    /// Nose down and right side down are positive.
    pub pitch: f32,
    pub roll: f32,
    /// Where the light falls.
    pub beam: Vec3,
    pub lit: bool,
    pub health: f32,
    pub state: State,
    /// On the way home.
    pub leaving: bool,
    /// Called by a story.
    pub called: bool,
    angle: f32,
    low: f32,
    time: f32,
}
impl Heli {
    pub fn new(at: Vec3, yaw: f32) -> Heli {
        Heli {
            at,
            velocity: Vec3::ZERO,
            yaw,
            pitch: 0.0,
            roll: 0.0,
            beam: at,
            lit: false,
            health: HEALTH,
            state: State::Flying,
            leaving: false,
            called: false,
            angle: 0.0,
            low: 0.0,
            time: 0.0,
        }
    }
    pub fn on_pad(pad: Vec3, yaw: f32) -> Heli {
        Heli::new(pad + Vec3::Y * SKID, yaw)
    }
    /// Its crew can do something.
    pub fn works(&self) -> bool {
        self.state == State::Flying && !self.leaving
    }
    /// Whether it is still fit for a hunt.
    pub fn fit(&self) -> bool {
        self.health >= HEALTH * DRIVEN_OFF
    }
    pub fn lights(&self, p: Vec3) -> bool {
        self.lit && p.distance(self.beam) <= BEAM_RADIUS
    }

    /// One step. Without a task it flies to its pad. `roof` is the height of whatever is solid at a point, and `over` the same with the
    /// crowns of the trees: it never flies into one, and only a machine without an engine comes down through the leaves.
    pub fn step(&mut self, dt: f32, stars: u8, task: Option<Task>, pad: Vec3, roof: impl Fn(Vec2) -> f32, over: impl Fn(Vec2) -> f32) {
        self.time += dt;
        self.low = if stars >= STAYS_TO { 0.0 } else { self.low + dt };
        let task = task.filter(|_| self.low < LINGER && self.fit());
        match self.state {
            State::Falling(to) => return self.fall(dt, to, roof),
            State::Down(t) => {
                self.state = State::Down(t + dt);
                // One in the water goes under.
                self.at.y -= if over_water(flat(self.at)) { dt } else { 0.0 };
                return;
            }
            State::Landed if task.is_none() => return,
            _ => self.state = State::Flying,
        }
        self.leaving = task.is_none();
        let me = flat(self.at);
        let above = self.at.y - SKID - over(me);
        let (want, reach);
        let (mut height, mut landing) = (ALTITUDE, false);
        let (mut look, mut spot, mut slew) = (None, None, SLEW);
        match task {
            Some(Task::Follow { at, velocity }) => {
                let centre = flat(at);
                let (radius, least) = match () {
                    _ if at.y > ALTITUDE * 0.5 => (ORBIT.1, ALTITUDE),
                    _ if self.called => CALLED,
                    _ => (ORBIT.0, ALTITUDE),
                };
                if me.distance(centre) > radius * 2.0 {
                    self.angle = yaw_of(me - centre);
                }
                self.angle += ORBIT.2 * dt;
                let way = centre + ahead(self.angle) * radius - me;
                want = velocity + way * 0.5;
                reach = way.length() + velocity.length() * 2.0 + 15.0;
                height = least.max(at.y + OVER_TARGET);
                // Called to somebody, the light goes straight to them.
                let turn = if self.called { SLEW * 2.0 } else { SLEW };
                (look, spot, slew) = (Some(centre), Some(at), turn + velocity.length());
            }
            Some(Task::Search { at, yaw }) => {
                let way = at - ahead(yaw) * 14.0 - me;
                want = ahead(yaw) * SEARCH.0 + way * 0.5;
                reach = way.length() + 30.0;
                let q = at + right(yaw) * (self.time * 0.9).sin() * SEARCH.1;
                (look, spot) = (Some(at), Some(Vec3::new(q.x, roof(q), q.y)));
            }
            None => {
                let way = flat(pad) - me;
                want = way * 0.5;
                reach = way.length();
                landing = way.length() < 2.5;
                height = if landing { pad.y + SKID } else { ALTITUDE.min(pad.y + 30.0) };
            }
        }
        // Up before along: over roofs in time, and off the pad first.
        let mut top = if above < 10.0 && !landing { (above - 2.0).max(0.0) * 1.5 } else { TOP };
        let way = if want.length() > 1.0 { want.normalize() } else { ahead(self.yaw) };
        if !landing {
            for far in [6.0f32, 14.0, 25.0, 40.0, 60.0, 85.0, 115.0, 150.0].into_iter().filter(|f| *f < reach + 8.0) {
                let top_there = over(me + way * far);
                height = height.max(top_there + OVER_ROOFS);
                let lacks = top_there + OVER_ROOFS * 0.7 - self.at.y;
                if lacks > 0.0 {
                    top = top.min((far - 8.0).max(0.0) * CLIMB / lacks);
                }
            }
        }
        let v = flat(self.velocity);
        let push = (want.clamp_length_max(top) - v).clamp_length_max(ACCEL * dt);
        let v = v + push;
        let up = ((height - self.at.y) * 0.8).clamp(if landing && above < 12.0 { -3.0 } else { -6.0 }, CLIMB);
        let up = self.velocity.y + (up - self.velocity.y).clamp(-7.0 * dt, 7.0 * dt);
        self.velocity = Vec3::new(v.x, up, v.y);
        self.advance(dt, &over);
        if landing && self.at.y <= pad.y + SKID + 0.05 {
            (self.state, self.velocity, self.pitch, self.roll) = (State::Landed, Vec3::ZERO, 0.0, 0.0);
            (self.lit, self.beam) = (false, pad);
            return;
        }
        // The nose goes ahead when it is fast and towards the suspect otherwise.
        let nose = match look {
            Some(c) if v.length() < 16.0 || me.distance(c) < 30.0 => c - me,
            _ => v,
        };
        let turn = if nose.length() > 1.0 { wrap(yaw_of(nose) - self.yaw).clamp(-1.1, 1.1) } else { 0.0 };
        self.yaw = wrap(self.yaw + turn * dt);
        let ease = (dt * 2.5).min(1.0);
        let lean = v / TOP * 0.25 + push / dt.max(1e-3) / ACCEL * 0.1;
        self.pitch += (lean.dot(ahead(self.yaw)) - self.pitch) * ease;
        self.roll += (lean.dot(right(self.yaw)) - self.roll) * ease;
        let near = spot.filter(|s| flat(*s).distance(me) < WORKS_WITHIN);
        self.lit = near.is_some();
        self.beam = match near {
            Some(spot) => self.beam + (spot - self.beam).clamp_length_max(slew * dt),
            None => Vec3::new(self.at.x, roof(flat(self.at)), self.at.z),
        };
    }

    /// Moves it, but never into what `roof` says is in the way.
    fn advance(&mut self, dt: f32, roof: &impl Fn(Vec2) -> f32) {
        let next = self.at + self.velocity * dt;
        if roof(flat(next)) > next.y - SKID + 0.2 {
            (self.velocity.x, self.velocity.z) = (0.0, 0.0);
            self.at.y = next.y;
        } else {
            self.at = next;
        }
        self.at.y = self.at.y.max(roof(flat(self.at)) + SKID);
    }

    /// Without an engine the rotor still turns: it comes down turning, steered to an empty place.
    fn fall(&mut self, dt: f32, to: Vec2, roof: impl Fn(Vec2) -> f32) {
        self.lit = false;
        let want = ((to - flat(self.at)) * 0.5).clamp_length_max(FALL.1);
        let v = flat(self.velocity);
        let v = v + (want - v).clamp_length_max(ACCEL * dt);
        self.velocity = Vec3::new(v.x, self.velocity.y + (-FALL.0 - self.velocity.y).clamp(-6.0 * dt, 6.0 * dt), v.y);
        self.yaw = wrap(self.yaw + 2.4 * dt);
        self.roll = (self.time * 3.0).sin() * 0.15;
        self.advance(dt, &roof);
        let floor = roof(flat(self.at));
        if self.at.y <= floor + SKID + 0.02 {
            (self.state, self.velocity) = (State::Down(0.0), Vec3::ZERO);
            (self.pitch, self.roll) = (0.08, 0.3);
        }
    }

    /// It takes a hit. Returns whether that brought it down, or made it turn for home.
    pub fn hit(&mut self, amount: f32) -> Hit {
        if !matches!(self.state, State::Flying | State::Landed) {
            return Hit::None;
        }
        let before = self.health;
        self.health = (before - amount).max(0.0);
        match () {
            _ if self.health <= 0.0 => Hit::Down,
            _ if self.health < HEALTH * DRIVEN_OFF && before >= HEALTH * DRIVEN_OFF => Hit::DrivenOff,
            _ => Hit::Holds,
        }
    }

    /// The hull as spheres in the world: the middle and the radius of each. What [`Heli::touched`] tests against.
    pub fn hull(&self) -> Vec<(Vec3, f32)> {
        let nose = ahead(self.yaw);
        let nose = Vec3::new(nose.x, 0.0, nose.y);
        HULL.iter().map(|(along, up, radius)| (self.at + nose * *along + Vec3::Y * *up, *radius)).collect()
    }

    /// Whether a bullet from `a` to `b` goes through the hull.
    pub fn touched(&self, a: Vec3, b: Vec3) -> bool {
        let nose = ahead(self.yaw);
        let nose = Vec3::new(nose.x, 0.0, nose.y);
        let way = b - a;
        HULL.iter().any(|(along, up, radius)| {
            let p = self.at + nose * *along + Vec3::Y * *up;
            let t = ((p - a).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
            (a + way * t).distance(p) < *radius
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    None,
    Holds,
    DrivenOff,
    Down,
}

/// The emptiest place a helicopter without an engine can reach: no people, no roofs, no trees, nothing in the way.
pub fn landing(from: Vec3, people: &[Vec2], roof: impl Fn(Vec2) -> f32) -> Vec2 {
    let me = flat(from);
    let reach = (from.y / FALL.0 * FALL.1 * 0.7).min(70.0);
    let mut best = (f32::INFINITY, me);
    for i in 0..61u32 {
        let (ring, turn) = if i == 0 { (0, 0) } else { ((i - 1) / 12 + 1, (i - 1) % 12) };
        let far = reach * ring as f32 / 5.0;
        let p = me + ahead(turn as f32 * std::f32::consts::TAU / 12.0) * far;
        let crowd = people.iter().filter(|q| q.distance(p) < 14.0).count() as f32;
        let walls = [0.3f32, 0.6, 0.85].iter().filter(|t| roof(me.lerp(p, **t)) > from.y * (1.0 - **t) - 1.0).count() as f32;
        let cost = far * 0.05 + crowd * 10.0 + walls * 25.0 + if roof(p) > 0.6 { 40.0 } else { 0.0 };
        if cost < best.0 {
            best = (cost, p);
        }
    }
    best.1
}

/// The search along the streets round the last lead.
#[derive(Clone, Debug, Default)]
pub struct Sweep {
    path: Path,
    s: f32,
    from: Vec2,
    round: f32,
}
impl Sweep {
    /// Where to look now, and the way along there. It goes on once the helicopter is near.
    pub fn step(
        &mut self,
        dt: f32,
        roads: &Roads,
        me: Vec2,
        (lead, heading): (Vec2, Option<f32>),
        reach: f32,
        pick: impl FnMut(usize) -> usize,
    ) -> (Vec2, f32) {
        let fresh = self.from.distance(lead) > 25.0;
        if !over_water(lead) && (fresh || self.s >= self.path.length()) {
            // On from the end of the last street while that is still near, else out from the lead again.
            let on = self.path.end().filter(|e| !fresh && e.distance(lead) < reach * 0.7);
            let yaw = on.map(|_| self.path.sample(self.path.length()).1).or(heading).unwrap_or(0.0);
            self.path = roads.wander(on.unwrap_or(lead), yaw, 120.0, pick).unwrap_or_default();
            (self.s, self.from) = (0.0, lead);
        }
        if over_water(lead) || self.path.length() < 1.0 {
            self.round += 0.3 * dt;
            return (lead + ahead(self.round) * 25.0, self.round + std::f32::consts::FRAC_PI_2);
        }
        let (at, yaw) = self.path.sample(self.s);
        if me.distance(at) < 60.0 {
            self.s += SEARCH.0 * dt;
        }
        (at, yaw)
    }
}

/// The door gunner: warns, waits, aims, shoots a few rounds, rests.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gunner {
    warned: bool,
    next: f64,
    seen: f64,
    shots: u32,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gun {
    Hold,
    Warn,
    Aim,
    Fire,
}
/// Seconds from the warning to the first shot, the last of them aiming; between shots; rest after so many shots; and how long out of
/// sight until there is a new warning.
const GUN: (f64, f64, f64, f64, u32, f64) = (4.5, 1.0, 0.13, 4.0, 5, 10.0);
impl Gunner {
    /// `may` by the stars and because nobody gave up; `clear` when nobody else would be hit.
    pub fn think(&mut self, now: f64, may: bool, sees: bool, clear: bool) -> Gun {
        if !may || now - self.seen > GUN.5 {
            self.warned = false;
        }
        if !may || !sees {
            // Aims anew when they come out again.
            self.next = self.next.max(now + GUN.1);
            return Gun::Hold;
        }
        self.seen = now;
        if !self.warned {
            *self = Gunner { warned: true, next: now + GUN.0, seen: now, shots: 0 };
            return Gun::Warn;
        }
        if !clear {
            self.next = self.next.max(now + GUN.1 * 0.5);
        }
        if now < self.next {
            return if now > self.next - GUN.1 { Gun::Aim } else { Gun::Hold };
        }
        self.shots += 1;
        self.next = now + if self.shots.is_multiple_of(GUN.4) { GUN.3 } else { GUN.2 };
        Gun::Fire
    }
}

/// What one hit from a gun does to the helicopter, by the gun's id; `None` for a weapon that does nothing to a machine.
pub fn round_harm(weapon: &str) -> Option<f32> {
    Some(match weapon {
        "shotgun" | "sawnoff" => 15.0,
        "smg" => 30.0,
        "rifle" => 47.0,
        "marksman" => 95.0,
        // Its wires do not reach so far, and do nothing to a machine.
        "taser" => return None,
        _ => 38.0,
    })
}

/// How likely a round from up there hits.
pub fn chance(distance: f32, speed: f32) -> f32 {
    (0.6 - distance / 260.0 - speed * 0.012).clamp(0.06, 0.6)
}

/// The name of a heading for the radio. North is -z.
pub fn compass(yaw: f32) -> &'static str {
    let way = ahead(yaw);
    let eighth = (way.x.atan2(-way.y) / std::f32::consts::FRAC_PI_4).round() as i32;
    ["north", "north-east", "east", "south-east", "south", "south-west", "west", "north-west"][eighth.rem_euclid(8) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roads::tests::block;

    /// How many hits of this much bring it down, from full health.
    fn hits_to_bring_down(amount: f32) -> u32 {
        let mut heli = Heli::new(Vec3::new(0.0, ALTITUDE, 0.0), 0.0);
        (1..=100).find(|_| heli.hit(amount) == Hit::Down).unwrap_or(u32::MAX)
    }

    #[test]
    fn a_round_from_straight_below_goes_through_the_cabin() {
        let heli = Heli::new(Vec3::new(0.0, ALTITUDE, 0.0), 0.0);
        // Up from the chest, along the middle of the cabin and well past it.
        assert!(heli.touched(Vec3::new(0.0, 1.3, 0.0), Vec3::new(0.0, ALTITUDE + 30.0, 0.0)));
        // Up beside it, out of the hull, passes by.
        assert!(!heli.touched(Vec3::new(6.0, 1.3, 0.0), Vec3::new(6.0, ALTITUDE + 30.0, 0.0)));
        // Turned a quarter round, the nose points along +x: the hull turns with it, and what hit the old nose now misses.
        let turned = Heli::new(Vec3::new(0.0, ALTITUDE, 0.0), std::f32::consts::FRAC_PI_2);
        assert!(turned.touched(Vec3::new(2.5, 1.3, 0.0), Vec3::new(2.5, ALTITUDE + 30.0, 0.0)), "the nose");
        assert!(!turned.touched(Vec3::new(0.0, 1.3, 2.5), Vec3::new(0.0, ALTITUDE + 30.0, 2.5)), "beside the nose now");
    }

    #[test]
    fn the_rounds_each_gun_needs_to_bring_it_down_are_within_a_magazine() {
        // A pistol's magazine holds 15, a Harrier's and a Corvid's 30.
        let (smg, pistol, rifle) = (
            hits_to_bring_down(round_harm("smg").unwrap()),
            hits_to_bring_down(round_harm("pistol").unwrap()),
            hits_to_bring_down(round_harm("rifle").unwrap()),
        );
        assert_eq!((smg, pistol, rifle), (9, 7, 6));
        assert!(smg <= 30 && pistol <= 15 && rifle <= 30);
        assert_eq!(round_harm("taser"), None, "a stunner does nothing to it");
    }

    const DT: f32 = 1.0 / 30.0;
    const PAD: Vec3 = Vec3::new(200.0, 11.5, 0.0);

    /// The pad's roof, and a tower between it and the suspect.
    fn roof(p: Vec2) -> f32 {
        match p {
            _ if (p - flat(PAD)).abs().max_element() < 14.0 => PAD.y,
            _ if (p.x - 100.0).abs() < 15.0 && p.y.abs() < 40.0 => 90.0,
            _ => 0.0,
        }
    }
    fn fly(h: &mut Heli, seconds: f32, stars: u8, task: Option<Task>) {
        for _ in 0..(seconds / DT) as u32 {
            h.step(DT, stars, task, PAD, roof, roof);
            assert!(h.at.y - SKID >= roof(flat(h.at)) - 0.01, "inside a building: {h:?}");
        }
    }

    #[test]
    fn it_comes_over_the_roofs_lights_the_suspect_and_lands_at_home() {
        let mut h = Heli::on_pad(PAD, 0.0);
        let goal = Vec3::new(-20.0, 0.0, 5.0);
        let task = Some(Task::Follow { at: goal, velocity: Vec2::ZERO });
        fly(&mut h, 1.5, 3, task);
        assert!(flat(h.at).distance(flat(PAD)) < 6.0 && h.at.y > PAD.y + 3.0, "straight up first");
        fly(&mut h, 38.0, 3, task);
        assert!(h.lights(goal) && flat(h.at).distance(flat(goal)) < 40.0, "{h:?}");
        fly(&mut h, 6.0, 1, task);
        assert!(h.works(), "it does not leave at once");
        fly(&mut h, 75.0, 0, None);
        assert_eq!((h.state, h.lit), (State::Landed, false), "{h:?}");
        assert!(flat(h.at).distance(flat(PAD)) < 3.0);
    }

    #[test]
    fn it_keeps_up_with_a_fast_car_and_with_a_plane() {
        for (height, speed) in [(0.0, 28.0), (70.0, 34.0)] {
            let mut h = Heli::new(Vec3::new(-60.0, 50.0, -900.0), 0.0);
            let mut at = Vec3::new(0.0, height, -800.0);
            for i in 0..30 * 40 {
                at.z += speed * DT;
                h.step(DT, 3, Some(Task::Follow { at, velocity: Vec2::new(0.0, speed) }), PAD, |_| 0.0, |_| 0.0);
                // It starts 110 m behind and is only 8 m/s faster than the plane. Once there, it stays.
                assert!(i < 30 * 25 || h.lights(at) && h.at.distance(at) < 80.0, "{speed}: {h:?} {at}");
            }
            assert!(h.at.y > height + 10.0);
        }
    }

    #[test]
    fn called_by_a_story_it_stays_where_whoever_flees_from_it_sees_it() {
        let mut at = Vec3::new(0.0, crate::SEA, 100.0);
        let mut h = Heli { called: true, ..Heli::new(Vec3::new(0.0, 71.0, -100.0), 0.0) };
        for i in 0..30 * 50 {
            at.z += 17.0 * DT;
            h.step(DT, 3, Some(Task::Follow { at, velocity: Vec2::new(0.0, 17.0) }), PAD, |_| 0.0, |_| 0.0);
            let (far, up) = (flat(h.at).distance(flat(at)), h.at.y - at.y);
            assert!(i < 30 * 14 || h.lights(at) && (40.0..75.0).contains(&far) && (25.0..40.0).contains(&up), "{far} {up} {h:?}");
        }
    }

    /// The real city, where it has been fetched: up from low between its trees, over somebody, home without stars, and down when shot.
    #[test]
    fn it_flies_into_no_tree_of_the_real_city() {
        let folder = oc_city::export::folder();
        if !folder.exists() {
            return;
        }
        let city = oc_city::export::City::read(&folder).unwrap();
        let land = oc_city::collide::World::from_city(&city);
        let roof = |p: Vec2| land.ground(p, 400.0, 2.0).max(crate::SEA);
        let over = |p: Vec2| roof(p).max(land.treetop(p, 2.0));
        // Places in the streets beside trees, and the way across the tree there.
        let sides = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y];
        let trees = city.tiles.iter().flat_map(|t| &t.trees).step_by(90);
        let starts = trees.filter_map(|t| {
            let free = |s: &Vec2| over(Vec2::new(t.x, t.z) - *s * 7.0) < 0.3;
            sides.into_iter().find(free).map(|s| (Vec2::new(t.x, t.z) - s * 7.0, s))
        });
        let starts: Vec<(Vec2, Vec2)> = starts.collect();
        assert!(starts.len() > 15, "{}", starts.len());
        // The roof of the police station.
        let pad = Vec2::new(227.7, 155.2);
        let pad = Vec3::new(pad.x, land.ground(pad, 400.0, 0.0), pad.y);
        let step = |h: &mut Heli, stars: u8, task: Option<Task>| {
            let was = h.at.y;
            h.step(DT, stars, task, pad, roof, over);
            assert!(h.at.y - SKID >= land.treetop(flat(h.at), 1.9), "in a tree: {h:?}");
            assert!((h.at.y - was).abs() < 0.5, "no jumps: {h:?}");
        };
        for (i, (from, way)) in starts.into_iter().enumerate() {
            // As low as the one in the picture, and already on its way into the leaves.
            let mut h = Heli::new(Vec3::new(from.x, roof(from) + SKID + 4.0, from.y), 0.0);
            h.velocity = Vec3::new(way.x, 0.0, way.y) * 8.0;
            let goal = from + way * 120.0;
            let task = Some(Task::Follow { at: Vec3::new(goal.x, 0.0, goal.y), velocity: Vec2::ZERO });
            (0..420).for_each(|_| step(&mut h, 3, task));
            assert!(h.at.y > 40.0, "{h:?}");
            if i % 4 != 0 {
                continue;
            }
            // Shot down, it finds a place without a tree.
            let mut hit = h;
            let to = landing(h.at, &[], over);
            hit.state = State::Falling(to);
            (0..900).for_each(|_| hit.step(DT, 3, None, pad, roof, over));
            assert!(matches!(hit.state, State::Down(_)) && land.treetop(to, 2.0) < 0.0, "{hit:?} {to}");
            // Without stars it goes home, high over the streets until it is there.
            for _ in 0..30 * 100 {
                step(&mut h, 0, None);
                assert!(h.at.y > 35.0 || flat(h.at).distance(flat(pad)) < 6.0, "low on its way home: {h:?}");
            }
            assert_eq!(h.state, State::Landed, "{h:?}");
        }
    }

    #[test]
    fn the_search_follows_streets_round_the_lead() {
        let roads = Roads::parse(&block()).unwrap();
        let (mut sweep, lead) = (Sweep::default(), Vec2::new(0.0, -98.0));
        let (mut me, mut seen) = (lead, std::collections::HashSet::new());
        for i in 0..30 * 60 {
            let (at, _) = sweep.step(DT, &roads, me, (lead, Some(0.0)), 90.0, |n| i % n);
            assert!(roads.nearest(at, None, false).unwrap().off < 12.0, "{at}");
            assert!(at.distance(lead) < 230.0);
            me = at;
            seen.insert((at / 20.0).as_ivec2());
        }
        assert!(seen.len() > 10, "{}", seen.len());
        let sea = Vec2::new(oc_city::collide::QUAY + 60.0, 0.0);
        assert!(sweep.step(DT, &roads, sea, (sea, None), 90.0, |_| 0).0.distance(sea) < 30.0, "over the sea it circles");
        let names = [Vec2::NEG_Y, Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::new(1.0, -1.0)].map(|w| compass(yaw_of(w)));
        assert_eq!(names, ["north", "east", "south", "west", "north-east"]);
    }

    #[test]
    fn the_gunner_warns_aims_shoots_and_rests() {
        let mut g = Gunner::default();
        let mut log = vec![];
        for i in 0..200 {
            let now = 100.0 + i as f64 * 0.05;
            log.push(g.think(now, true, true, true));
        }
        let first = |what| log.iter().position(|g| *g == what).unwrap();
        assert_eq!(first(Gun::Warn), 0);
        assert!(first(Gun::Aim) >= 65 && first(Gun::Fire) >= 88, "warned, then aimed, then shot");
        let shots: Vec<usize> = (0..200).filter(|i| log[*i] == Gun::Fire).collect();
        assert!((5..=10).contains(&shots.len()) && shots.windows(2).any(|w| w[1] - w[0] >= 75), "with rests: {shots:?}");
        assert!((0..200).all(|i| g.think(120.0 + i as f64 * 0.05, true, true, false) != Gun::Fire), "not with somebody beside them");
        assert!((0..200).all(|i| g.think(130.0 + i as f64 * 0.05, false, true, true) == Gun::Hold), "not at three stars");
        assert_eq!(g.think(141.0, true, true, true), Gun::Warn, "a new warning");
    }

    #[test]
    fn hits_drive_it_off_or_bring_it_down_where_nobody_is() {
        let mut h = Heli::new(Vec3::new(0.0, 46.0, 0.0), 0.0);
        assert!(h.touched(Vec3::Z * -7.0, Vec3::new(0.0, 90.0, -7.0)), "the tail is part of it");
        assert!(h.touched(Vec3::ZERO, Vec3::Y * 90.0) && !h.touched(Vec3::X * 4.0, Vec3::new(4.0, 90.0, 0.0)));
        assert_eq!((h.hit(100.0), h.hit(80.0)), (Hit::Holds, Hit::DrivenOff));
        fly(&mut h, 75.0, 5, Some(Task::Follow { at: Vec3::ZERO, velocity: Vec2::ZERO }));
        assert_eq!(h.state, State::Landed, "home, whatever the stars");

        let mut h = Heli::new(Vec3::new(40.0, 46.0, 0.0), 0.0);
        assert_eq!((h.hit(400.0), h.hit(400.0)), (Hit::Down, Hit::Down));
        let people: Vec<Vec2> = (0..20).map(|i| Vec2::new(30.0 + i as f32, (i % 5) as f32 * 4.0 - 8.0)).collect();
        let to = landing(h.at, &people, roof);
        assert!(people.iter().all(|p| p.distance(to) >= 14.0) && roof(to) == 0.0, "{to}");
        h.state = State::Falling(to);
        fly(&mut h, 12.0, 5, None);
        assert!(matches!(h.state, State::Down(_)) && flat(h.at).distance(to) < 6.0, "{h:?} {to}");
        assert_eq!(h.hit(50.0), Hit::None);
    }
}
