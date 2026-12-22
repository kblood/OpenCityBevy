//! What every animal has: a place, a way it faces and something it does; and how it gets about on foot, in the air and in the water.

use crate::{
    luck::{Luck, ahead, flat, lift, soft, toward, turn, yaw_of},
    pose::Pose,
    shape::{Build, Feet},
};
use glam::{Vec2, Vec3};
use oc_city::collide::{Kind, Obb, World};
use std::f32::consts::TAU;

/// What was and what is, so that the picture runs smoothly between two steps.
#[derive(Clone, Copy, Debug, Default)]
struct Was {
    at: Vec3,
    yaw: f32,
    pitch: f32,
    roll: f32,
    phase: f32,
    look: f32,
}

/// One animal. Call [`Beast::keep`] at the start of each step, then move it, and draw [`Beast::between`].
#[derive(Clone, Copy, Debug)]
pub struct Beast {
    /// Which of your models it wears; the kit does not read it.
    pub model: u16,
    pub size: f32,
    /// The feet; of what swims under water the middle.
    pub at: Vec3,
    pub yaw: f32,
    /// Nose up, and left side up, in radians.
    pub pitch: f32,
    pub roll: f32,
    pub velocity: Vec3,
    /// What it does. Change it with [`Beast::take`], and the change runs softly.
    pub pose: Pose,
    /// Runs on with the steps, the wing beats or the strokes, in radians.
    pub phase: f32,
    /// The head turned to the left, in radians.
    pub look: f32,
    /// How much the tail goes: 0 hangs, 0.3 swishes at flies, 1 wags for joy.
    pub tail: f32,
    /// The ground under it, where its shadow falls.
    pub ground: Option<f32>,
    /// Its own time, so that not all do the same at once.
    pub beat: f32,
    /// Its speed as the legs see it, a little behind the true one.
    pub(crate) pace: f32,
    was: Was,
    before: Pose,
    /// 0 to 1 while one pose turns into the other, and the seconds that takes.
    change: f32,
    takes: f32,
}

/// Seconds of one step of the rules.
pub const STEP: f32 = 1.0 / 30.0;

/// Even steps out of uneven frames, so that the same seed always gives the same day.
///
/// ```
/// # let clock_dt = 0.05;
/// let mut steps = oc_beasts::Steps::default();
/// for _ in 0..steps.take(clock_dt) { /* move everything by oc_beasts::STEP */ }
/// let share = steps.share(); // for Beast::between
/// # assert!(share < 1.0);
/// ```
#[derive(Clone, Copy, Debug, Default)]
pub struct Steps {
    over: f32,
}
impl Steps {
    /// How many steps this frame has: none while the game stands still, and never more than four.
    pub fn take(&mut self, dt: f32) -> u32 {
        self.over += dt;
        let n = ((self.over / STEP) as u32).min(4);
        self.over = (self.over - n as f32 * STEP).min(STEP * 0.999);
        n
    }
    /// How far the picture is between the last two steps.
    pub fn share(&self) -> f32 {
        self.over / STEP
    }
}

/// How far it comes with one round of its legs: Alexander's rule for all that goes on legs, from mouse to elephant.
pub fn stride(leg: f32, speed: f32) -> f32 {
    let froude = speed * speed / (9.8 * leg);
    (2.4 * leg * froude.powf(0.34)).max(0.15 * leg)
}

impl Beast {
    pub fn new(at: Vec3, yaw: f32, luck: &mut Luck) -> Beast {
        let phase = luck.between(0.0, TAU);
        Beast {
            model: 0,
            size: luck.between(0.94, 1.06),
            at,
            yaw,
            pitch: 0.0,
            roll: 0.0,
            velocity: Vec3::ZERO,
            pose: Pose::Stand,
            phase,
            look: 0.0,
            tail: 0.3,
            ground: Some(at.y),
            beat: luck.between(0.0, 60.0),
            pace: 0.0,
            was: Was { at, yaw, phase, ..Was::default() },
            before: Pose::Stand,
            change: 1.0,
            takes: 0.5,
        }
    }

    /// Before each step of `dt` seconds.
    pub fn keep(&mut self, dt: f32) {
        self.was = Was { at: self.at, yaw: self.yaw, pitch: self.pitch, roll: self.roll, phase: self.phase, look: self.look };
        self.pace += (flat(self.velocity).length() - self.pace) * (9.0 * dt).min(1.0);
        self.change = (self.change + dt / self.takes).min(1.0);
    }

    /// As it is seen a share of a step after the last but one.
    pub fn between(&self, t: f32) -> Beast {
        let w = &self.was;
        Beast {
            at: w.at.lerp(self.at, t),
            yaw: w.yaw + turn(w.yaw, self.yaw) * t,
            pitch: w.pitch + (self.pitch - w.pitch) * t,
            roll: w.roll + (self.roll - w.roll) * t,
            phase: w.phase + (self.phase - w.phase) * t,
            look: w.look + (self.look - w.look) * t,
            ..*self
        }
    }

    /// Goes over into a pose; nothing happens if it is in it. Lying down and getting up take a big animal longer.
    pub fn take(&mut self, pose: Pose) {
        if pose == self.pose {
            return;
        }
        // Back to where it came from: the same way back.
        self.change = if self.change < 1.0 && pose == self.before { 1.0 - self.change } else { 0.0 };
        self.before = self.pose;
        self.pose = pose;
        let down = |p: Pose| matches!(p, Pose::Lie | Pose::Sleep | Pose::Sit | Pose::Coil);
        self.takes = match (self.before, pose) {
            (_, Pose::Limp) => 0.45,
            (Pose::Limp, _) => 1.1,
            (a, b) if down(a) != down(b) => 0.9,
            (_, Pose::Call | Pose::Rear | Pose::Buck | Pose::Fly | Pose::Dive) => 0.25,
            _ => 0.45,
        };
    }
    /// At once, without the soft change: for one that nobody saw before.
    pub fn put(&mut self, pose: Pose) {
        (self.pose, self.before, self.change) = (pose, pose, 1.0);
    }
    pub(crate) fn before(&self) -> Pose {
        self.before
    }
    /// How far the change of pose is, 0 to 1.
    pub fn changed(&self) -> f32 {
        soft(0.0, 1.0, self.change)
    }

    /// Where a shot must go to hit it.
    pub fn middle(&self, b: &Build) -> Vec3 {
        self.at + Vec3::Y * b.middle * self.size
    }

    /// Its body as a box, for the solids of the game (see [`crate::mesh::Backs`]): cars and people feel it, itself it does not.
    pub fn solid(&self, b: &Build) -> Obb {
        let low = matches!(self.pose, Pose::Lie | Pose::Sleep | Pose::Limp | Pose::Coil);
        let high = b.high * self.size * if low { 0.55 } else { 1.0 };
        let size = Vec3::new((b.shadow.x * 1.5).max(0.1) * self.size, high, b.length * 0.9 * self.size);
        Obb::new(self.at + Vec3::Y * high * 0.5, size, self.yaw, 0.0, Kind::Solid)
    }

    /// Turns to a yaw, at most so many radians.
    pub fn face(&mut self, yaw: f32, most: f32) {
        self.yaw += turn(self.yaw, yaw).clamp(-most, most);
        self.yaw = turn(0.0, self.yaw);
    }

    /// Looks at a place with the head alone; call it each step. `None`: ahead again.
    pub fn watch(&mut self, at: Option<Vec2>) {
        let to = at.map_or(0.0, |at| turn(self.yaw, yaw_of(at - flat(self.at))));
        // What is behind it, it does not follow round.
        self.look = toward(self.look, if to.abs() < 2.2 { to.clamp(-1.2, 1.2) } else { 0.0 }, 0.1);
    }

    /// Goes that way on foot, round what is solid, and stays out of the water unless it wades. The gait follows the speed.
    /// `Vec2::ZERO` stands. Returns whether something is in the way.
    pub fn tread(&mut self, b: &Build, solids: &World, way: Vec2, speed: f32, dt: f32) -> bool {
        let radius = b.radius * self.size;
        let mut goes = 0.0;
        if way != Vec2::ZERO && speed > 0.0 {
            let yaw = yaw_of(way);
            self.face(yaw, b.quick * dt);
            // Tight turns are slow, but it does go on a little, or it would turn on the spot like a gun.
            goes = speed * turn(self.yaw, yaw).cos().max(0.12);
        }
        let (from, own) = (flat(self.at), ahead(self.yaw) * goes * dt);
        let step = (0.45 * b.leg * self.size).clamp(0.12, 0.5);
        // Its own back may be among the solids, where it was a moment ago.
        let half = self.solid(b).half;
        let mine = |o: &Obb| (o.half.x - half.x).abs() + (o.half.z - half.z).abs() < 1e-4 && flat(o.centre).distance(from) < 1.5;
        let (low, high) = (self.at.y + step, self.at.y + step + b.high * self.size * 0.6);
        let mut to = solids.slide_past(from + own, radius, low, high, mine).0;
        if !b.wades && !solids.walks(to, radius) && solids.walks(from, radius) {
            to = from;
        }
        let gone = to - from;
        let ground = solids.ground(to, self.at.y + step, 0.0);
        self.ground = Some(ground);
        let y = if ground >= self.at.y - 0.12 {
            self.at.y + (ground - self.at.y) * (14.0 * dt).min(1.0)
        } else {
            (self.at.y + (self.velocity.y - 12.0 * dt) * dt).max(ground)
        };
        let falls = (y - self.at.y) / dt;
        self.at = lift(to, y);
        self.velocity = lift(gone / dt, if ground < y - 0.05 { falls } else { 0.0 });
        if b.length > 0.8 && goes > 0.0 {
            // Long ones lie along the slope.
            let along = ahead(self.yaw) * b.length * self.size * 0.4;
            let rise = solids.ground(to + along, self.at.y + step, 0.0) - solids.ground(to - along, self.at.y + step, 0.0);
            let slope = (rise / (2.0 * along.length())).atan().clamp(-0.45, 0.45);
            self.pitch += (slope - self.pitch) * (6.0 * dt).min(1.0);
        }
        self.phase += gone.length() / (b.stride(self.pace / self.size) * self.size) * TAU;
        if goes == 0.0 {
            // The legs come back under the body.
            self.phase += turn(self.phase, 0.0) * (6.0 * dt).min(1.0);
        }
        goes > 0.3 && gone.length() < 0.3 * goes * dt
    }

    /// Slides on after a blow and lies: for a stunned one, each step.
    pub fn slump(&mut self, b: &Build, solids: &World, dt: f32) {
        self.take(Pose::Limp);
        let radius = (b.radius * self.size).min(0.4);
        let (from, slow) = (flat(self.at), (1.0 - 3.0 * dt).max(0.0));
        let half = self.solid(b).half;
        let mine = |o: &Obb| (o.half.x - half.x).abs() + (o.half.z - half.z).abs() < 1e-4 && flat(o.centre).distance(from) < 1.5;
        let to = solids.slide_past(from + flat(self.velocity) * dt, radius, self.at.y + 0.2, self.at.y + 0.6, mine).0;
        let to = if solids.walks(to, radius) || !solids.walks(from, radius) { to } else { from };
        let ground = solids.ground(to, self.at.y + 0.3, 0.0);
        let falls = self.velocity.y - 12.0 * dt;
        let y = (self.at.y + falls * dt).max(ground);
        let on = y <= ground + 1e-3;
        self.ground = Some(ground);
        self.velocity = lift(flat(self.velocity) * if on { slow } else { 1.0 }, if on { 0.0 } else { falls });
        self.at = lift(to, y);
        (self.pitch, self.roll) = (self.pitch * slow, self.roll * slow);
    }

    /// Flies toward a point: turns no faster than it can, leans into the bend, and beats its wings when it climbs or is slow.
    /// It does not look where it goes; ask [`Beast::ahead_is_free`] now and then.
    pub fn fly_to(&mut self, b: &Build, to: Vec3, speed: f32, dt: f32) {
        self.course(to, speed, 2.4 / (0.5 + b.length), 0.9, dt);
        let climbs = self.velocity.y > 0.35 || self.velocity.length() < speed * 0.8;
        // Small ones beat fast and without a pause; the big ones glide longer.
        let beats = (3.2 / (0.25 + b.length)).clamp(1.2, 9.0);
        let glides = (self.beat + self.phase / 40.0).sin() > (0.9 - b.length).clamp(-0.2, 0.95);
        self.take(if self.velocity.y < -0.55 * speed {
            Pose::Dive
        } else if climbs || !glides {
            Pose::Fly
        } else if b.length > 0.55 {
            Pose::Soar
        } else {
            Pose::Glide
        });
        self.phase += beats * TAU * dt * if climbs { 1.0 } else { 0.75 };
    }

    /// Swims under water toward a point. `at` is the middle of the body.
    pub fn swim_to(&mut self, b: &Build, to: Vec3, speed: f32, dt: f32) {
        self.course(to, speed, 2.2 / (0.4 + b.length), 0.25, dt);
        self.pose = Pose::Stand;
        self.ground = None;
        let strokes = (1.6 * self.velocity.length() / b.length.max(0.1)).clamp(0.5, 5.0);
        self.phase += strokes * TAU * dt;
    }

    fn course(&mut self, to: Vec3, speed: f32, quick: f32, lean: f32, dt: f32) {
        let wish = (to - self.at).normalize_or(lift(ahead(self.yaw), 0.0));
        let to_side = turn(self.yaw, yaw_of(flat(wish)));
        let bend = if flat(wish).length() < 0.05 { 0.0 } else { to_side.clamp(-quick * dt, quick * dt) };
        self.yaw = turn(0.0, self.yaw + bend);
        let climb = wish.y.clamp(-0.9, 0.6).asin();
        self.pitch = toward(self.pitch, climb, 1.6 * dt);
        // To the left is the left side down.
        self.roll += (-lean * bend / (quick * dt).max(1e-5) - self.roll) * (4.0 * dt).min(1.0);
        let now = toward(self.velocity.length(), speed, (2.0 + speed) * dt);
        self.velocity = lift(ahead(self.yaw) * self.pitch.cos(), self.pitch.sin()) * now;
        self.at += self.velocity * dt;
    }

    /// Nothing solid on its way for so many seconds.
    pub fn ahead_is_free(&self, b: &Build, solids: &World, seconds: f32) -> bool {
        let far = self.velocity.length() * seconds;
        let way = self.velocity.normalize_or_zero();
        way == Vec3::ZERO || solids.sweep(self.at, way, far, b.radius.min(0.4)) >= far
    }

    /// Whether its feet leave the ground now and then at its speed: for a sound of hoofs.
    pub fn runs(&self, b: &Build) -> bool {
        b.feet != Feet::None && self.pace * self.pace > 9.8 * b.leg * self.size * 2.2
    }
}
