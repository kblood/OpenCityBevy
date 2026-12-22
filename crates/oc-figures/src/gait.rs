//! Legs: feet that are put down once and stay there, at any speed, on kerbs and stairs, in turns, stops and jumps.
//!
//! While a foot is down it only rolls: over the heel as it lands, over the ball as it leaves. So nothing slides. In the air it runs
//! to the place where the body will be. Feet are kept in the world, the rest of the body stands on them.

use crate::rig::{Frame, SIDE, ease, smooth, wrap};
use glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use oc_city::collide::World;

/// Below this speed people stand and shift their feet; a little more is needed to set off.
const STOP: f32 = 0.12;
const START: f32 = 0.30;
/// People step up this much without a jump.
const STEP_UP: f32 = 0.45;

#[derive(Clone, Copy, Debug, Default)]
pub struct Foot {
    /// Under the ankle, on the ground, as if the foot stood flat.
    pub at: Vec3,
    pub yaw: f32,
    /// Toes down.
    pub pitch: f32,
    pub lift: f32,
    /// How the ground it comes down on rises: to the left and ahead, for a metre.
    pub rise: Vec2,
    pub down: bool,
    /// The flight: where from, where to, how far along it is and how long it still takes.
    from: Vec3,
    from_yaw: f32,
    from_pitch: f32,
    goal: Vec3,
    goal_yaw: f32,
    u: f32,
    left: f32,
    /// 0 to 1: it goes down a step.
    drop: f32,
}

impl Foot {
    /// The ankle and the turn of the foot in the world.
    pub fn ankle(&self, f: &Frame) -> (Vec3, Quat) {
        let turn = Quat::from_rotation_y(self.yaw);
        let turn = if self.rise == Vec2::ZERO { turn } else { turn * slope(self.rise) };
        let pivot = Vec3::Z * if self.pitch > 0.0 { f.ball } else { -f.heel };
        let whole = turn * Quat::from_rotation_x(self.pitch);
        (self.at + Vec3::Y * self.lift + turn * pivot + whole * (Vec3::Y * f.ankle - pivot), whole)
    }

    /// Turns the sole to the slope at its goal, not to steps.
    fn feel(&mut self, f: &Frame, solids: &World, rate: f32) {
        let turn = Quat::from_rotation_y(self.goal_yaw);
        let high = |x: f32, z: f32| solids.ground((self.goal + turn * Vec3::new(x, 0.0, z)).xz(), self.goal.y + 0.2, 0.0) - self.goal.y;
        let (heel, ball) = (high(0.0, -f.heel), high(0.0, f.ball));
        let ahead = (ball - heel) / (f.ball + f.heel);
        let left = (high(0.04, 0.0) - high(-0.04, 0.0)) / 0.08;
        let even = (ball - ahead * f.ball).abs() < 0.015 && ahead.abs().max(left.abs()) < 0.75;
        let rise = if even { Vec2::new(left, ahead) } else { Vec2::ZERO };
        self.rise = if rise.distance_squared(self.rise) < 1e-6 { rise } else { self.rise.lerp(rise, rate) };
    }

    fn lift_off(&mut self) {
        (self.from, self.from_yaw, self.from_pitch, self.u, self.down) = (self.at, self.yaw, self.pitch, 0.0, false);
        self.drop = 0.0;
    }

    fn land(&mut self) {
        (self.at, self.yaw, self.lift, self.down, self.u) = (self.goal, self.goal_yaw, 0.0, true, 1.0);
    }

    /// `high` is how far the foot comes off the ground, `kick` how far the heel swings up behind.
    fn fly(&mut self, dt: f32, high: f32, kick: f32) {
        self.u += (1.0 - self.u) * (dt / self.left.max(1e-4)).min(1.0);
        self.left -= dt;
        let u = self.u;
        let up = self.goal.y - self.from.y;
        // Down a step the foot is over its place early and comes down toes first, or the heel would hit the edge.
        self.drop += (smooth(-up / 0.15) - self.drop) * ease(20.0, dt);
        self.at = self.from.lerp(self.goal, smooth(u) + self.drop * (smooth(u / 0.8) - smooth(u)));
        // Up a step early, down a step late.
        let rise = if up > 0.0 { smooth(u / 0.35) } else { smooth((u - 0.35) / 0.65) };
        self.at.y = self.from.y + up * rise;
        self.lift = (high + if up > 0.0 { 0.25 * up } else { -0.08 * up }) * (std::f32::consts::PI * u.powf(0.8)).sin().max(0.0);
        self.yaw = self.from_yaw + wrap(self.goal_yaw - self.from_yaw) * smooth(u);
        let lands = -0.26 + 0.56 * self.drop * (1.0 - smooth(self.rise.length() / 0.2));
        self.pitch = (self.from_pitch + kick * smooth(u / 0.25)) * (1.0 - smooth((u - 0.1) / 0.65)) + lands * smooth((u - 0.6) / 0.4);
    }
}

/// A turn that lays the level on ground that rises like this.
fn slope(rise: Vec2) -> Quat {
    Quat::from_rotation_arc(Vec3::Y, Vec3::new(-rise.x, 1.0, -rise.y).normalize())
}

/// What the legs need to know in one step.
pub struct Ground<'a> {
    pub at: Vec3,
    pub yaw: f32,
    pub dt: f32,
    /// 0 upright to 1 crouched.
    pub crouch: f32,
    /// Hip height the pose wants, for a body of size 1.
    pub hips: f32,
    /// Where the feet stand at rest: to the left, forward, turned to the left. For a body of size 1.
    pub stance: [Vec3; 2],
    pub stride: f32,
    /// Runs for sport.
    pub jog: bool,
    pub solids: &'a World,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Gait {
    pub feet: [Foot; 2],
    phase: f32,
    pub going: bool,
    last: Vec3,
    /// Measured from the way the body goes.
    pub velocity: Vec2,
    /// 0 walking to 1 running.
    pub run: f32,
    /// 0 to 1: at ease, with short low steps, and running at a speed others walk at.
    pub jog: f32,
    /// Body height without the edges of steps, and hip height in the world.
    base: f32,
    /// How fast that goes up or down, on stairs.
    climb: f32,
    pub hips: f32,
    /// -1 to 1: the left foot is that far ahead of the right one.
    pub swing: f32,
    /// 0 on the ground to 1 in the air.
    pub air: f32,
    flying: bool,
    pub fall: f32,
    /// Seconds in the air.
    aloft: f32,
    /// 0 to 1: a long fall, flat on the wind with arms and legs out.
    pub dive: f32,
    /// 0 to 1: slowly down under a parachute, holding its lines.
    pub hang: f32,
    /// Knees give after a landing.
    dip: f32,
    dip_speed: f32,
    alive: bool,
}

fn flat(yaw: f32, left: f32, ahead: f32) -> Vec3 {
    let (s, c) = yaw.sin_cos();
    Vec3::new(c * left + s * ahead, 0.0, -s * left + c * ahead)
}

/// The ground for a foot beside the body. Over an edge it stays level with the body and does not look for the ground far below.
fn beside(g: &Ground, at: Vec3) -> Vec3 {
    let floor = g.solids.ground(at.xz(), g.at.y + STEP_UP, 0.0);
    at.with_y(if floor < g.at.y - STEP_UP { g.at.y } else { floor })
}

impl Gait {
    /// Stand here at once.
    pub fn put(&mut self, f: &Frame, g: &Ground) {
        let floor = g.solids.ground(g.at.xz(), g.at.y + STEP_UP, 0.0).max(g.at.y - 0.4);
        let jog = f32::from(u8::from(g.jog));
        *self = Gait { last: g.at, base: g.at.y, hips: floor + g.hips * f.size, jog, alive: true, ..Gait::default() };
        for i in 0..2 {
            self.feet[i].goal = self.home(f, g, i);
            self.feet[i].goal_yaw = g.yaw + g.stance[i].z;
            self.feet[i].feel(f, g.solids, 1.0);
            self.feet[i].land();
        }
    }

    /// Put the feet where a pose has them, in the world.
    pub fn stand_on(&mut self, feet: [(Vec3, f32); 2]) {
        for (foot, (at, yaw)) in self.feet.iter_mut().zip(feet) {
            *foot = Foot { at, yaw, goal: at, goal_yaw: yaw, down: true, u: 1.0, ..Foot::default() };
        }
    }

    pub fn forget(&mut self) {
        self.alive = false;
    }

    fn home(&self, f: &Frame, g: &Ground, i: usize) -> Vec3 {
        beside(g, g.at + flat(g.yaw, g.stance[i].x, g.stance[i].y) * f.size)
    }

    pub fn step(&mut self, f: &Frame, g: &Ground) {
        let moved = g.at - self.last;
        if !self.alive || moved.length() > 1.5 + 14.0 * g.dt {
            self.put(f, g);
            return;
        }
        if g.dt <= 0.0 {
            return;
        }
        self.last = g.at;
        self.velocity = self.velocity.lerp(moved.xz() / g.dt, ease(22.0, g.dt));
        let speed = self.velocity.length();
        let up = (g.at.y - self.base) * ease(if (g.at.y - self.base).abs() > 0.5 { 60.0 } else { 14.0 }, g.dt);
        self.base += up;
        self.climb += ((up / g.dt).clamp(-1.5, 1.5) - self.climb) * ease(5.0, g.dt);
        self.jog += (f32::from(u8::from(g.jog)) - self.jog) * ease(6.0, g.dt);
        self.run += (smooth(speed - 2.3 + 1.1 * self.jog) * (1.0 - g.crouch) - self.run) * ease(8.0, g.dt);

        // Core lifts a body a little before it is over the next step: that step counts as the floor, or stairs would be jumps.
        let floor = g.solids.ground(g.at.xz(), g.at.y + 0.35, 0.16);
        let (height, climb) = (g.at.y - floor, moved.y / g.dt);
        let was = self.flying;
        self.flying = height > 0.40 || height > 0.04 && climb > 1.5 || was && height > 0.05;
        self.air += (f32::from(u8::from(self.flying)) - self.air) * ease(if self.flying { 12.0 } else { 16.0 }, g.dt);
        if self.flying {
            self.fall = -climb;
            self.aloft += g.dt;
            let (dives, hangs) = (self.fall > 11.0, self.aloft > 1.2 && self.fall < 9.0);
            self.dive += (f32::from(u8::from(dives)) - self.dive) * ease(3.0, g.dt);
            self.hang += (f32::from(u8::from(hangs)) - self.hang) * ease(4.0, g.dt);
            self.tuck(f, g, floor);
        } else {
            if was {
                self.touch_down(g);
            }
            self.aloft = 0.0;
            (self.dive, self.hang) = (self.dive * (1.0 - ease(16.0, g.dt)), self.hang * (1.0 - ease(16.0, g.dt)));
            self.going = if self.going { speed > STOP } else { speed > START };
            if self.going { self.go(f, g, speed) } else { self.stand(f, g) }
        }
        self.dip_speed += (-self.dip * 190.0 - self.dip_speed * 19.0) * g.dt;
        self.dip = (self.dip + self.dip_speed * g.dt).clamp(-0.32, 0.05);
        self.carry(f, g, speed);
    }

    fn tuck(&mut self, f: &Frame, g: &Ground, floor: f32) {
        let up = smooth((g.at.y - floor) / 0.5);
        let ahead = (self.velocity.length() / 5.0).min(1.0);
        // In a short jump the feet stay behind the body; in a long fall that would pull the knees up to the face.
        let far = smooth((self.aloft - 0.4) / 0.4);
        for (i, side) in SIDE.into_iter().enumerate() {
            // One knee up in front, the other leg trails.
            let first = f32::from(u8::from((self.feet[0].at - self.feet[1].at).dot(flat(g.yaw, 0.0, 1.0)) > 0.0)) * 2.0 - 1.0;
            let lead = side * first * (0.35 + 0.65 * ahead);
            let to = g.at + flat(g.yaw, side * 0.10, 0.20 * lead - 0.02) * f.size + Vec3::Y * (0.14 + 0.13 * lead) * up * f.size;
            let to = to.lerp(g.at + (flat(g.yaw, side * 0.24, -0.66) + Vec3::Y * 0.80) * f.size, self.dive);
            let to = to.lerp(g.at + flat(g.yaw, side * (0.08 + 0.02 * side), 0.05) * f.size, self.hang);
            let foot = &mut self.feet[i];
            foot.at = foot.at + Vec3::Y * foot.lift + Vec3::new(self.velocity.x, -self.fall * far, self.velocity.y) * g.dt;
            foot.at = foot.at.lerp(to, ease(13.0, g.dt));
            foot.at.y = foot.at.y.max(floor);
            (foot.lift, foot.down) = (0.0, false);
            foot.yaw += wrap(g.yaw + side * 0.08 - foot.yaw) * ease(10.0, g.dt);
            let pitch = 0.45 - 0.35 * lead * (1.0 - self.dive.max(self.hang)) + 0.75 * self.dive;
            foot.pitch += (pitch - foot.pitch) * ease(10.0, g.dt);
            foot.rise *= 1.0 - ease(10.0, g.dt);
        }
    }

    fn touch_down(&mut self, g: &Ground) {
        self.dip_speed -= (self.fall.max(0.0) * 0.50).min(4.5);
        (self.base, self.climb) = (g.at.y, 0.0);
        for i in 0..2 {
            let foot = &mut self.feet[i];
            foot.lift_off();
            foot.pitch = foot.pitch.min(0.2);
            foot.goal = beside(g, foot.at);
            foot.goal_yaw = foot.yaw;
            foot.left = 0.05;
        }
        // The foot in front takes the weight, the other one steps through.
        let ahead = (self.feet[0].at - self.feet[1].at).xz().dot(self.velocity) > 0.0;
        self.phase = if ahead { 0.02 } else { 0.52 };
    }

    /// The share of a stride a foot is on the ground.
    fn duty(&self) -> f32 {
        0.62 - (0.29 - 0.07 * self.jog) * self.run
    }

    /// That, and the strides a second.
    fn rhythm(&self, f: &Frame, g: &Ground, speed: f32) -> (f32, f32) {
        let ahead = self.velocity.normalize_or_zero().dot(flat(g.yaw, 0.0, 1.0).xz());
        // Backwards and sideways the steps are shorter.
        let short = 0.72 + 0.28 * ahead.max(0.0) - 0.25 * g.crouch;
        // And on the way down, where legs do not reach as far.
        let short = short * (1.0 - 0.3 * smooth(-2.0 * self.climb / speed.max(0.5)));
        let stride = (0.55 + 0.49 * speed).min(2.75) * short * f.size * g.stride;
        (self.duty(), speed / stride)
    }

    fn go(&mut self, f: &Frame, g: &Ground, speed: f32) {
        let (duty, rate) = self.rhythm(f, g, speed);
        let way = self.velocity / speed;
        let forward = way.dot(flat(g.yaw, 0.0, 1.0).xz());
        if self.phase == 0.0 {
            // Set off with the foot in the air, or else with the one behind.
            let behind = usize::from((self.feet[0].at - self.feet[1].at).xz().dot(way) > 0.0);
            let first = self.feet.iter().position(|x| !x.down).unwrap_or(behind);
            // Its flight begins anew from where it is, or it would leap to its new goal.
            let foot = &mut self.feet[first];
            foot.at.y += foot.lift;
            foot.lift_off();
            self.phase = (duty - 0.5 * first as f32).rem_euclid(1.0);
        }
        self.phase = (self.phase + rate * g.dt).fract();
        for (i, side) in SIDE.into_iter().enumerate() {
            let p = (self.phase + 0.5 * i as f32).fract();
            if p < duty {
                if !self.feet[i].down {
                    self.feet[i].land();
                }
                let s = p / duty;
                let toe = 0.72 + 0.20 * self.run - 0.25 * g.crouch;
                let foot = &mut self.feet[i];
                // Who came down toes first only lowers the heel.
                let heel = if foot.pitch > 0.0 { 0.0 } else { -0.26 * (1.0 - self.run) * (1.0 - smooth(s / 0.16)) };
                let roll = heel + toe * smooth((s - 0.60 + 0.12 * self.run) / 0.40);
                foot.pitch += (roll * forward.max(0.15) - foot.pitch) * ease(34.0, g.dt);
                // A turn on the spot or back: this foot can no longer be reached, so the legs begin anew.
                if (foot.at - g.at).xz().length() > 0.80 * f.size {
                    self.feet[i].lift_off();
                    self.phase = (duty + 0.02 - 0.5 * i as f32).rem_euclid(1.0);
                    self.feet[1 - i].goal = self.landing(f, g, 1 - i, 0.05);
                    self.feet[1 - i].goal_yaw = g.yaw;
                }
            } else {
                let flown = (p - duty) / (1.0 - duty);
                if self.feet[i].down {
                    if flown > 0.5 {
                        // Landed early; this step is left out.
                        continue;
                    }
                    self.feet[i].lift_off();
                }
                let left = (1.0 - p) / rate;
                let ahead = (0.43 - 0.08 * self.run) * duty / rate;
                let mut goal = self.landing(f, g, i, left + ahead);
                // Late in the flight it is too late for another step of the stairs.
                if flown > 0.5 && (goal.y - self.feet[i].goal.y).abs() > 0.02 {
                    goal = self.feet[i].goal;
                }
                let toward = wrap(self.velocity.x.atan2(self.velocity.y) - g.yaw);
                let toward = if toward.abs() > 1.9 { wrap(toward + std::f32::consts::PI) } else { toward };
                let foot = &mut self.feet[i];
                (foot.goal, foot.left) = (goal, left);
                foot.goal_yaw = g.yaw + (toward * 0.7).clamp(-0.6, 0.6) + side * 0.09;
                if flown > 0.4 {
                    foot.feel(f, g.solids, ease(24.0, g.dt));
                }
                let (high, kick) = (0.19 - 0.07 * self.jog, 0.45 - 0.17 * self.jog);
                foot.fly(g.dt, 0.050 + high * self.run + 0.03 * g.crouch, 0.10 + kick * self.run);
            }
        }
    }

    /// Where a foot comes down that lands when the body has gone on for `time` seconds.
    fn landing(&self, f: &Frame, g: &Ground, i: usize, time: f32) -> Vec3 {
        let wide = (0.088 - 0.045 * self.run + 0.03 * g.crouch) * f.size;
        let at = g.at + Vec3::new(self.velocity.x, 0.0, self.velocity.y) * time + flat(g.yaw, SIDE[i] * wide, 0.0);
        let high = |p: Vec3| g.solids.ground(p.xz(), self.base + STEP_UP + self.climb.max(0.0) * time, 0.0);
        let ahead = flat(g.yaw, 0.0, 1.0);
        // Heel and toes on one plane with the middle, level or not. On a lower step the toes may stick out, and the heel needs room.
        let whole = |p: Vec3| {
            let (tip, back) = if p.y < self.base - 0.05 { (f.ball - 0.02, f.heel + 0.07) } else { (f.ball + 0.045, f.heel) };
            let (toes, heel) = (high(p + ahead * tip) - p.y, high(p - ahead * back) - p.y);
            toes.abs().max(heel.abs()) < 0.03 || (toes / tip + heel / back).abs() < 0.1 && heel.abs() < 0.05
        };
        let on = |by: f32| {
            let p = at + ahead * by;
            p.with_y(high(p))
        };
        // On the edge of a step the foot goes a little on or back, to where all of it has a place.
        let near = (0..=12).map(|k| on((k + 1) as f32 * 0.5 * if k % 2 == 0 { -0.03 } else { 0.03 }));
        let first = on(0.0);
        let goal = if whole(first) { first } else { near.into_iter().find(|p| whole(*p)).unwrap_or(first) };
        if goal.y > g.at.y - STEP_UP {
            return goal;
        }
        // Stairs lead down there step by step. An edge does not, and the foot stays level with it.
        let mut floor = high(g.at);
        let parts = (goal - g.at).xz().length() / 0.25;
        for k in 1..=parts.ceil() as usize {
            let next = high(g.at.lerp(goal, (k as f32 / parts).min(1.0)));
            if next < floor - STEP_UP {
                return goal.with_y(floor);
            }
            floor = next;
        }
        goal
    }

    fn stand(&mut self, f: &Frame, g: &Ground) {
        self.phase = 0.0;
        for i in 0..2 {
            if !self.feet[i].down {
                let home = self.home(f, g, i);
                let foot = &mut self.feet[i];
                (foot.goal, foot.goal_yaw) = (home, g.yaw + g.stance[i].z);
                foot.left = foot.left.clamp(0.0, 0.22);
                foot.feel(f, g.solids, ease(24.0, g.dt));
                foot.fly(g.dt, 0.045, 0.05);
                if foot.left <= 0.0 || foot.u > 0.999 {
                    foot.land();
                }
            } else {
                let foot = &mut self.feet[i];
                foot.pitch -= foot.pitch * ease(12.0, g.dt);
            }
        }
        // One foot at a time, the worse one first.
        if self.feet.iter().all(|x| x.down) {
            let off = |i: usize| {
                let home = g.at + flat(g.yaw, g.stance[i].x, g.stance[i].y) * f.size;
                (self.feet[i].at - home).xz().length() + 0.22 * wrap(self.feet[i].yaw - g.yaw - g.stance[i].z).abs()
            };
            let (a, b) = (off(0), off(1));
            if a.max(b) > 0.11 {
                let foot = &mut self.feet[usize::from(b > a)];
                foot.lift_off();
                foot.left = (0.17 + 0.20 * a.max(b)).min(0.30);
            }
        }
    }

    /// How high the hips may be so that both legs reach, and where they are then.
    fn carry(&mut self, f: &Frame, g: &Ground, speed: f32) {
        let walk = if self.going { smooth(speed / 1.2) * (1.0 - self.run) } else { 0.0 };
        let crouch = 0.27 * g.crouch;
        let duty = self.duty();
        // Runners are lowest over the foot that stands.
        let bob = if self.going { ((self.phase - duty / 2.0) * 2.0 * std::f32::consts::TAU).cos() } else { 0.0 };
        let height = g.hips - crouch - 0.012 * walk - 0.035 * self.run - (0.028 + 0.012 * self.jog) * self.run * bob + self.dip;
        let want = self.base + height * f.size;
        let mut may = f32::INFINITY;
        for i in 0..2 {
            let foot = &self.feet[i];
            // Down a step the other knee bends early.
            let weight = if foot.down { 1.0 } else { smooth((foot.u - 0.5 + 0.3 * foot.drop) / 0.5) * (1.0 - self.air) };
            if weight > 0.0 {
                may = may.min(want + (self.reachable(f, g, i) - want).min(0.0) * weight);
            }
        }
        let to = want.min(may);
        self.hips += (to - self.hips) * ease(if to < self.hips { 30.0 } else { 16.0 }, g.dt);
        self.hips = self.hips.max(g.at.y + 0.30 * f.size);

        let spread = (self.feet[0].at - self.feet[1].at).dot(flat(g.yaw, 0.0, 1.0));
        let full = if self.going { 0.32 + 0.16 * speed } else { 1.4 };
        self.swing += ((spread / full).clamp(-1.0, 1.0) - self.swing) * ease(16.0, g.dt);
    }

    /// The hip height at which a leg is just straight.
    fn reachable(&self, f: &Frame, g: &Ground, i: usize) -> f32 {
        let (ankle, _) = self.feet[i].ankle(f);
        let hip = g.at + flat(g.yaw, f.joint[crate::rig::LEG[i]].x, 0.0);
        let long = (f.thigh + f.shin) * 0.997;
        ankle.y + (long * long - (ankle - hip).xz().length_squared()).max(0.0).sqrt()
    }
}
