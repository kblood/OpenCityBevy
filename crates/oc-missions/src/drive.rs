//! Driving for story cars, race rivals, cabs and the fire truck: follow a line of points with the pedals a player has.

use crate::map::{forward, heading, left, turn};
use glam::Vec2;

/// What a driver does with the pedals. `steer` 1 is left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Feet {
    pub drive: f32,
    pub steer: f32,
    pub handbrake: bool,
}

/// How a car stands on the road.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub at: Vec2,
    pub yaw: f32,
    /// Along the car, negative backwards.
    pub speed: f32,
}

/// What a driver goes no faster for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Held {
    /// The pace it was told.
    #[default]
    Pace,
    Bend,
    /// Whatever is in front of the bumper.
    Gap,
    /// The end of its line, where it stops.
    End,
}

#[derive(Clone, Debug, Default)]
pub struct Driver {
    pub line: Vec<Vec2>,
    /// The segment of `line` the car is on.
    part: usize,
    /// How long it has wanted to go and stood still.
    stuck: f32,
    /// Backing out of something, for this long.
    back: f32,
    /// How long a standing car has been in the way, and the way round it.
    waited: f32,
    round: Option<Round>,
    tries: u32,
    /// There is a red light on its way within sight, and the line it has made up its mind to stop at.
    red: bool,
    stops: Option<Vec2>,
    held: Held,
}

/// A car in front of the bumper.
#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub at: Vec2,
    /// Half its width.
    pub half: f32,
    /// Somebody sits at its wheel, so it will most likely drive on.
    pub manned: bool,
}

#[derive(Clone, Copy, Debug)]
struct Round {
    block: Block,
    /// How the car stood when it began, and 1 for by the left.
    way: Vec2,
    side: f32,
    since: f32,
    /// So long it still backs up, and so long it has stood still.
    back: f32,
    still: f32,
}

/// How long one waits behind a car that nobody drives, and behind one in traffic.
const PARKED_SECONDS: f32 = 1.5;
const TRAFFIC_SECONDS: f32 = 25.0;
/// How long it backs up at a time, and when it gives a try up.
const BACK_SECONDS: f32 = 1.6;
const ROUND_SECONDS: f32 = 25.0;
/// It stands as far out of the row as this before it straightens up, radians.
const OUT: f32 = 0.6;

/// Full lock of our cars at walking pace, a little less than the smallest.
const LOCK: f32 = 0.6;
/// Sideways acceleration a calm driver takes a bend with, m/s².
const BEND: f32 = 3.4;
const BRAKE: f32 = 4.5;
const WHEELBASE: f32 = 2.6;
/// A line at the traffic lights and what they show now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StopLine {
    /// The middle of the lane at its line, and the way its cars drive.
    pub at: Vec2,
    pub way: Vec2,
    /// May a car go straight on or to the right now, and to the left?
    pub green: bool,
    pub left: bool,
}

/// Seconds until the front wheels are where the driver wants them.
const LATE: f32 = 0.25;
pub const ARRIVED: f32 = 4.0;
/// So far before its place at the kerb a car leaves the lane.
const PULL_IN: f32 = 14.0;
/// Whoever had to go round something at the very end stands behind their place, at most this far.
const PAST: f32 = 15.0;

/// How far ahead a driver sees the lights: a queue before a red one is no longer than this.
const SEES: f32 = 60.0;
/// It stops this far before the line. With the nose this far over it, it has passed.
const BEFORE: f32 = 2.0;
const OVER: f32 = 0.5;
/// Who would have to brake harder than this when the light changes drives on, m/s².
const FIRM: f32 = 6.0;
/// So far behind the line, and so far to the side by then, it has turned left.
const TURNED: (f32, f32) = (25.0, 6.0);

/// How a boat is steered straight for a place over open water. `turning` is how fast it turns now, radians a second.
pub fn sail(pose: Pose, turning: f32, to: Vec2, pace: f32) -> Feet {
    let off = turn(pose.yaw, heading(to - pose.at));
    let steer = (off * 1.6 - turning * 0.8).clamp(-1.0, 1.0);
    Feet { drive: pace * (1.0 - 0.45 * off.abs().min(1.0)), steer, handbrake: false }
}

/// A launch hits another boat no harder than this, metres a second: at full speed one blow would sink it.
const KNOCK: f32 = 5.0;
/// Between the middles of two boats that touch, and the speed a braking boat loses on each metre before that.
const HULLS: f32 = 8.0;
const SLOWS: f32 = 0.6;

/// The same for a boat that hunts the player: as fast as it can, but it slows down before it hits them.
pub fn sail_after(pose: Pose, turning: f32, player: Pose, pace: f32) -> Feet {
    let feet = sail(pose, turning, player.at, pace);
    let way = player.at - pose.at;
    let nears = (forward(pose.yaw) * pose.speed - forward(player.yaw) * player.speed).dot(way.normalize_or_zero());
    if nears > KNOCK + (way.length() - HULLS).max(0.0) * SLOWS { Feet { drive: 0.0, handbrake: true, ..feet } } else { feet }
}

impl Driver {
    pub fn new(line: Vec<Vec2>) -> Driver {
        Driver { line, ..Driver::default() }
    }

    /// Metres of line in front of the car.
    pub fn left(&self, at: Vec2) -> f32 {
        if self.past(at) > 0.0 {
            return 0.0;
        }
        match self.line.get(self.part + 1..) {
            Some(rest) if !rest.is_empty() => crate::map::length(rest) + at.distance(rest[0]),
            _ => 0.0,
        }
    }
    pub fn end(&self) -> Option<Vec2> {
        self.line.last().copied()
    }
    pub fn arrived(&self, pose: Pose) -> bool {
        let near = |e: Vec2| e.distance(pose.at) < if self.past(pose.at) > 0.0 { PAST } else { ARRIVED + 1.0 };
        self.end().is_none_or(near) && pose.speed.abs() < 0.5
    }
    /// Metres beyond the end of the line, below 0 before it.
    fn past(&self, at: Vec2) -> f32 {
        match self.line.get(self.part..) {
            Some(&[a, b]) => (at - b).dot((b - a).normalize_or_zero()),
            _ => f32::NEG_INFINITY,
        }
    }
    /// Another end for the same way.
    pub fn end_at(&mut self, at: Vec2) {
        if let Some(last) = self.line.last_mut() {
            *last = at;
        }
    }
    /// How far a place is beside the way the car is about to take, and where that goes there.
    pub fn beside(&self, at: Vec2) -> Option<(f32, Vec2)> {
        let rest = self.line.get(self.part..).filter(|r| r.len() > 1)?;
        let mut best = (f32::INFINITY, Vec2::ZERO);
        for (n, pair) in rest.windows(2).enumerate() {
            let way = (pair[1] - pair[0]).normalize_or_zero();
            // It may roll on over the end.
            let to = if n + 2 == rest.len() { pair[1] + way * 50.0 } else { pair[1] };
            let off = near(at, pair[0], to);
            if off < best.0 {
                best = (off, way);
            }
        }
        Some(best)
    }
    /// Long enough against something that the caller should think of another way.
    pub fn is_stuck(&self) -> bool {
        self.stuck > 15.0
    }

    /// The pedals for this frame. `pace` is the wanted speed; `gap` the free metres in front of the bumper. With `stop` the car
    /// halts at the end of its line, without it runs over the end at full pace.
    pub fn step(&mut self, pose: Pose, pace: f32, gap: f32, stop: bool, dt: f32) -> Feet {
        if self.line.len() < 2 {
            return Feet { drive: if pose.speed > 0.3 { -1.0 } else { 0.0 }, steer: 0.0, handbrake: true };
        }
        self.advance(pose.at);
        let aim = self.ahead(pose.at, look(pose.speed));
        let bend = self.bend_speed(pose.at, pose.speed);
        let before = (2.0 * BRAKE * (gap - 2.5).max(0.0)).sqrt();
        let end = if stop { (2.0 * BRAKE * 0.7 * (self.left(pose.at) - ARRIVED * 0.6).max(0.0)).sqrt() } else { f32::INFINITY };
        let mut want = pace;
        self.held = Held::Pace;
        for (most, held) in [(bend, Held::Bend), (before, Held::Gap), (end, Held::End)] {
            if most < want {
                (want, self.held) = (most, held);
            }
        }
        self.pedals(pose, aim, want, dt)
    }

    /// What it went no faster for in the last [`Driver::step`].
    pub fn held(&self) -> Held {
        self.held
    }

    /// Where the car comes by when nothing stops it: how it stands now, and after each `step` metres of the way [`Driver::step`] takes.
    pub fn track(&self, pose: Pose, step: f32, steps: usize) -> Vec<Pose> {
        self.track_of(pose, step, steps, 1.0)
    }

    /// The same for a car whose front wheels turn only a `share` as far.
    pub fn track_of(&self, pose: Pose, step: f32, steps: usize, share: f32) -> Vec<Pose> {
        let (mut driver, mut now) = (Driver { line: self.line.clone(), part: self.part, ..Driver::default() }, pose);
        now.speed = pose.speed.max(0.0);
        let (most, late) = (now.speed.max(5.0), now.speed * LATE);
        let mut track = vec![now];
        for n in 1..steps {
            if self.line.len() > 1 && (n - 1) as f32 * step >= late {
                driver.advance(now.at);
                let steer = steers(now, driver.ahead(now.at, look(now.speed)));
                now.yaw += step * (steer * share * lock(now.speed)).tan() / WHEELBASE;
            }
            now.at += forward(now.yaw) * step;
            // As fast as it gets away from a stand.
            now.speed = (now.speed * now.speed + 6.0 * step).sqrt().min(most);
            track.push(now);
        }
        track
    }

    /// Whether it stands or comes before a red light, by what [`Driver::lights`] saw last.
    pub fn at_red(&self) -> bool {
        self.red
    }

    /// The free metres in front of the bumper that the lights leave, as `gap` in [`Driver::step`] counts them. `long` is half the
    /// car's length. `None` when it may go, or can no longer stop.
    pub fn lights(&mut self, pose: Pose, long: f32, lines: &[StopLine]) -> Option<f32> {
        self.red = false;
        let stops = self.stops.take();
        if self.line.len() < 2 || lines.is_empty() {
            return None;
        }
        self.advance(pose.at);
        let near = lines.iter().filter(|l| l.at.distance_squared(pose.at) < SEES * SEES);
        let red = near.filter_map(|l| {
            let metres = self.metres_to(pose.at, l)?;
            let aside = left(l.way).dot(self.ahead(pose.at, metres + TURNED.0) - l.at);
            let open = if aside > TURNED.1 { l.left } else { l.green };
            (!open && metres - long > -OVER).then_some((metres - long, l.at))
        });
        let (far, at) = red.min_by(|a, b| a.0.total_cmp(&b.0))?;
        self.red = true;
        // Whoever has begun to brake for it does not change their mind.
        if stops != Some(at) && pose.speed * pose.speed > 2.0 * FIRM * far.max(0.1) {
            return None;
        }
        self.stops = Some(at);
        Some(far + 2.5 - BEFORE)
    }

    /// Metres along its way to a line across the lane it is on by then.
    fn metres_to(&self, at: Vec2, l: &StopLine) -> Option<f32> {
        let mut from = self.ahead(at, 0.0);
        let mut metres = 0.0;
        for &next in &self.line[self.part + 1..] {
            let (way, length) = ((next - from).normalize_or_zero(), from.distance(next));
            let to = l.at - from;
            if way.dot(l.way) > 0.8 && to.perp_dot(way).abs() < 2.2 && (-0.5..length + 0.5).contains(&to.dot(way)) {
                return Some(metres + to.dot(way));
            }
            metres += length;
            if metres > SEES * 1.5 {
                break;
            }
            from = next;
        }
        None
    }

    /// The car that is being passed, so that it does not count as something in front.
    pub fn passes(&self) -> Option<Vec2> {
        self.round.map(|r| r.block.at)
    }

    /// Nobody waits for ever behind a parked car: out round it, to and fro where it is tight, first on the left. `half` is half
    /// the own width, `block` what `gap` ends at when that is a car. `None` when there is nothing to pass. What stands before a red
    /// light is a queue: the time there does not count.
    pub fn round(&mut self, pose: Pose, half: f32, gap: f32, block: Option<Block>, dt: f32) -> Option<Feet> {
        let Some(mut r) = self.round else {
            if self.red {
                return None;
            }
            let block = block.filter(|_| gap < 4.5 && pose.speed.abs() < 0.6);
            self.waited = if block.is_some() { self.waited + dt } else { (self.waited - dt).max(0.0) };
            let block = block.filter(|b| self.waited > if b.manned { TRAFFIC_SECONDS } else { PARKED_SECONDS })?;
            // Every third time by the kerb, should the left be shut.
            let side = if self.tries % 3 == 2 { -1.0 } else { 1.0 };
            self.round = Some(Round { block, way: forward(pose.yaw), side, since: 0.0, back: BACK_SECONDS, still: 0.0 });
            (self.waited, self.stuck, self.back) = (0.0, 0.0, 0.0);
            return Some(Feet::default());
        };
        r.since += dt;
        let along = (r.block.at - pose.at).dot(r.way);
        if along < -1.0 || r.since > ROUND_SECONDS {
            self.tries = if along < -1.0 { 0 } else { self.tries + 1 };
            (self.round, self.stuck, self.back) = (None, 0.0, 0.0);
            return None;
        }
        r.still = if pose.speed.abs() < 0.3 { r.still + dt } else { 0.0 };
        let touches = r.still > 0.6;
        let out = left(r.way) * r.side;
        let feet = if r.back > 0.0 {
            r.back -= dt;
            if touches {
                (r.back, r.still) = (0.0, 0.0);
            }
            Feet { drive: -0.7, steer: -r.side, handbrake: false }
        } else if gap < 2.5 {
            // Something else comes by there.
            r.still = 0.0;
            Feet { drive: if pose.speed > 0.2 { -1.0 } else { 0.0 }, steer: 0.0, handbrake: pose.speed < 1.0 }
        } else {
            if touches {
                (r.back, r.still) = (BACK_SECONDS, 0.0);
            }
            self.stuck = 0.0;
            let feet = self.pedals(pose, r.block.at + out * (r.block.half + half + 0.9) + r.way * 1.5, 4.0, dt);
            let clear = (pose.at - r.block.at).dot(out) > r.block.half + half + 0.2;
            let turned = turn(crate::map::heading(r.way), pose.yaw) * r.side;
            if clear || turned > OUT { feet } else { Feet { steer: r.side, ..feet } }
        };
        self.round = Some(r);
        Some(feet)
    }

    /// Straight at a point, for the last metres of a hunt.
    pub fn at(&mut self, pose: Pose, aim: Vec2, pace: f32, dt: f32) -> Feet {
        self.pedals(pose, aim, pace, dt)
    }

    fn pedals(&mut self, pose: Pose, aim: Vec2, want: f32, dt: f32) -> Feet {
        // Stood still although it wants to go: back out with the wheel the other way.
        self.stuck = if want > 1.5 && pose.speed.abs() < 0.6 { self.stuck + dt } else { (self.stuck - dt * 0.5).max(0.0) };
        let to = aim - pose.at;
        let off = turn(pose.yaw, heading(to));
        if self.back > 0.0 {
            self.back -= dt;
            return Feet { drive: -0.7, steer: if off > 0.0 { -1.0 } else { 1.0 }, handbrake: false };
        }
        if self.stuck > 2.5 && self.stuck % 5.0 < dt * 1.5 {
            self.back = 1.6;
        }
        let steer = steers(pose, aim);
        let want = if off.abs() > 1.0 { want.min(5.0) } else { want };
        let short = want - pose.speed;
        let drive = if want < 0.2 {
            if pose.speed > 0.2 { -0.8 } else { 0.0 }
        } else if short > 0.0 {
            (short * 0.5).clamp(0.12, 1.0)
        } else if short > -1.0 {
            0.0
        } else {
            (short * 0.3).max(-1.0)
        };
        Feet { drive, steer, handbrake: want < 0.2 && pose.speed.abs() < 0.3 }
    }

    /// Moves on along the line, never back.
    fn advance(&mut self, at: Vec2) {
        while self.part + 2 < self.line.len() {
            let (a, b, c) = (self.line[self.part], self.line[self.part + 1], self.line[self.part + 2]);
            let along = (at - a).dot((b - a).normalize_or_zero());
            if along >= a.distance(b) - 0.5 || near(at, b, c) < near(at, a, b) - 0.5 {
                self.part += 1;
            } else {
                break;
            }
        }
    }

    /// The point `metres` farther along the line than the car.
    fn ahead(&self, at: Vec2, metres: f32) -> Vec2 {
        let (a, b) = (self.line[self.part], self.line[self.part + 1]);
        let way = (b - a).normalize_or_zero();
        let mut rest = metres;
        let mut from = a + way * (at - a).dot(way).clamp(0.0, a.distance(b));
        for &next in &self.line[self.part + 1..] {
            let length = from.distance(next);
            if rest <= length {
                return from + (next - from) * (rest / length.max(1e-3));
            }
            rest -= length;
            from = next;
        }
        // Past the end: keep the last direction.
        let n = self.line.len();
        from + (self.line[n - 1] - self.line[n - 2]).normalize_or_zero() * rest
    }

    /// The speed now that still lets the car take the bends within sight.
    fn bend_speed(&self, at: Vec2, speed: f32) -> f32 {
        let sight = 12.0 + speed * speed / (2.0 * BRAKE);
        let mut best = f32::INFINITY;
        let mut metres = 0.0;
        while metres < sight {
            let (a, b, c) = (self.ahead(at, metres), self.ahead(at, metres + 4.0), self.ahead(at, metres + 8.0));
            let (p, q) = (b - a, c - b);
            if p.length() > 0.5 && q.length() > 0.5 {
                let bend = p.angle_to(q).abs() / 4.0;
                let through = (BEND / bend.max(1e-4)).sqrt().max(3.2);
                best = best.min((through * through + 2.0 * BRAKE * 0.7 * metres).sqrt());
            }
            metres += 4.0;
        }
        best
    }
}

/// So far ahead on its line a driver looks for where to steer.
fn look(speed: f32) -> f32 {
    4.0 + speed.abs() * 0.55
}

/// How far the front wheels turn at most at a speed, radians.
pub fn lock(speed: f32) -> f32 {
    LOCK / (1.0 + (speed.abs() / 15.0).powf(1.5))
}

/// The steering that takes a car through a point, 1 for full lock to the left.
fn steers(pose: Pose, aim: Vec2) -> f32 {
    let to = aim - pose.at;
    let off = turn(pose.yaw, heading(to));
    // The arc through the aim, for a wheelbase of 2.6 m.
    let bend = 2.0 * off.sin() / to.length().max(2.0);
    let angle = if off.abs() > 1.4 { LOCK * off.signum() } else { (bend * WHEELBASE).atan() };
    (angle / lock(pose.speed)).clamp(-1.0, 1.0)
}

/// Distance from a point to a segment.
pub fn near(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let part = b - a;
    let along = ((p - a).dot(part) / part.length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + part * along)
}

/// A rival car that hunts the player: by road from afar, straight at them close by.
#[derive(Clone, Debug, Default)]
pub struct Hunt {
    /// Until the way is planned again.
    pub think: f32,
    pub close: bool,
}
pub const HUNT_REPLAN: f32 = 1.2;
pub const HUNT_PACE: f32 = 1.35;
pub const HUNT_GONE: f32 = 260.0;

impl Hunt {
    /// Whether it drives straight at the player now. Changes over at 40 m and back at 90 m.
    pub fn is_close(&mut self, off: f32) -> bool {
        self.close = if self.close { off < 90.0 } else { off < 40.0 };
        self.close
    }

    /// Where it aims and how fast: ahead of a player who drives, at them when they are near or slow.
    pub fn aim(pose: Pose, player: Pose) -> (Vec2, f32) {
        let off = pose.at.distance(player.at);
        let aim = if player.speed.abs() >= 2.0 && off > 25.0 {
            player.at + forward(player.yaw) * 14.0 * player.speed.signum()
        } else {
            player.at
        };
        let bend = turn(pose.yaw, crate::map::heading(aim - pose.at)).abs();
        (aim, if bend > 0.3 { (14.0 - 9.0 * bend).max(4.5) } else { 16.0 })
    }
}

/// Ends a way at a place beside its end. Until shortly before that it stays in the lane, clear of the cars that are parked on the way.
pub fn pull_in(line: &mut Vec<Vec2>, place: Vec2) {
    let end = line.pop();
    if let (Some(end), Some(&before)) = (end, line.last())
        && before.distance(end) > PULL_IN
    {
        line.push(end + (before - end).normalize_or_zero() * PULL_IN);
    }
    line.push(place);
}

/// The kerb side of a lane, where a car can stop out of the way.
pub fn kerb(at: Vec2, way: Vec2) -> Vec2 {
    at - left(way) * 2.6
}

/// A flat toy car for the tests of this crate: turns by its wheels, brakes and speeds up as ours do on a dry road.
#[cfg(test)]
pub fn roll(pose: &mut Pose, feet: Feet, dt: f32) {
    let push = if feet.drive * pose.speed < -0.1 { 9.0 } else { 4.0 };
    pose.speed += feet.drive * push * dt - pose.speed * 0.01 * dt;
    if feet.handbrake {
        pose.speed *= 1.0 - (6.0 * dt).min(1.0);
    }
    pose.speed = pose.speed.max(-8.0);
    let angle = feet.steer * LOCK / (1.0 + (pose.speed.abs() / 15.0).powf(1.5));
    pose.yaw += pose.speed * angle.tan() / 2.6 * dt;
    pose.at += forward(pose.yaw) * pose.speed * dt;
}

/// How fast somebody drives away from the player, as a share of the speed limit, when the player is so many metres off. Not out of
/// sight in the first minute: a chase needs somebody to chase, and who has just caught one thief on foot has yet to get into a car.
/// **Who is only to be followed (`stay`) nearly waits for a player who is far behind:** that player still has to get into a car and
/// round a corner, and is lost at 150 m. Beyond 110 m they only roll, for whoever is held up in the traffic by then, and at 130 m
/// they stop and wait: a red light with a queue before it takes a minute.
pub fn runs_at(off: f32, stay: bool) -> f32 {
    match off {
        o if o > 130.0 && stay => 0.0,
        o if o > 110.0 && stay => 0.1,
        o if o > 90.0 && stay => 0.3,
        o if o > 90.0 => 0.5,
        o if o > 60.0 => 0.75,
        _ => 1.12,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::small;

    /// Leopoldine starts 100 m ahead, and Cordula's car stands in another street.
    #[test]
    fn who_is_followed_can_be_caught_up_with() {
        // Ten seconds late, over a way 60 m longer, and at 32 km/h all the way.
        let (mut ahead, mut behind, mut lost) = (100.0_f32, -60.0_f32, 0.0);
        for step in 0..1600 {
            let off = ahead - behind.max(0.0);
            ahead += 11.2 * runs_at(off, true) * 0.05;
            behind += if step < 200 { 0.0 } else { 9.0 * 0.05 };
            lost += if off > 150.0 { 0.05 } else { 0.0 };
        }
        assert!(lost < 5.0 && ahead - behind < 65.0, "out of reach for {lost} s, and {} m behind", ahead - behind);
        assert!(runs_at(100.0, false) > runs_at(100.0, true) && runs_at(30.0, true) > 1.0);
        // And whoever stands behind a queue for 25 s half way is not lost for it.
        let (mut ahead, mut behind, mut most) = (80.0_f32, 0.0_f32, 0.0_f32);
        for step in 0..1600 {
            ahead += 11.2 * runs_at(ahead - behind, true) * 0.05;
            behind += if step < 500 { 0.0 } else { 9.0 * 0.05 };
            most = most.max(ahead - behind);
        }
        assert!(most < 145.0 && ahead - behind < 65.0, "{most} m off at most, and {} m in the end", ahead - behind);
        // However long it takes.
        let mut ahead = 80.0_f32;
        (0..6000).for_each(|_| ahead += 11.2 * runs_at(ahead, true) * 0.05);
        assert!(ahead < 135.0, "{ahead} m off after five minutes");
    }

    #[test]
    fn a_driver_knows_where_its_car_comes_by() {
        // From beside its lane and askew, and round a corner.
        let line = vec![Vec2::ZERO, Vec2::new(0.0, 30.0), Vec2::new(30.0, 30.0)];
        for (speed, yaw) in [(0.0, 0.5), (5.0, -0.4), (5.0, 0.0)] {
            let mut pose = Pose { at: Vec2::new(1.5, 2.0), yaw, speed };
            let mut driver = Driver::new(line.clone());
            let track = driver.track(pose, 0.5, 110);
            assert!(track.len() == 110 && track[0].at == pose.at && track[109].at.x > 18.0, "{:?}", track[109]);
            let mut worst = 0.0f32;
            for _ in 0..600 {
                if pose.at.x > 18.0 {
                    break;
                }
                let feet = driver.step(pose, 5.0, 99.0, false, 0.05);
                roll(&mut pose, feet, 0.05);
                worst = worst.max(track.iter().map(|t| t.at.distance(pose.at)).fold(f32::INFINITY, f32::min));
            }
            assert!(pose.at.x > 18.0 && worst < 0.7, "{worst} m beside where it took itself to come by");
        }
    }

    #[test]
    fn a_driver_can_say_what_it_goes_slowly_for() {
        let mut driver = Driver::new(vec![Vec2::ZERO, Vec2::new(0.0, 100.0), Vec2::new(100.0, 100.0)]);
        let mut held = |z: f32, gap: f32, stop: bool| {
            driver.step(Pose { at: Vec2::new(0.0, z), yaw: 0.0, speed: 9.0 }, 9.0, gap, stop, 0.05);
            driver.held()
        };
        assert_eq!(held(10.0, 99.0, true), Held::Pace);
        assert_eq!(held(20.0, 5.0, true), Held::Gap);
        assert_eq!(held(92.0, 99.0, true), Held::Bend);
        let mut driver = Driver::new(vec![Vec2::ZERO, Vec2::new(0.0, 100.0)]);
        let near = Pose { at: Vec2::new(0.0, 92.0), yaw: 0.0, speed: 9.0 };
        driver.step(near, 9.0, 99.0, true, 0.05);
        assert_eq!(driver.held(), Held::End);
        driver.step(near, 9.0, 99.0, false, 0.05);
        assert_eq!(driver.held(), Held::Pace, "it does not stop there");
    }

    #[test]
    fn a_driver_takes_a_corner_and_stops_at_the_end() {
        let map = small();
        let from = map.nearest_lane(Vec2::new(1.7, 100.0), Some(std::f32::consts::PI)).unwrap();
        let to = map.nearest_lane(Vec2::new(-80.0, 1.7), Some(-std::f32::consts::FRAC_PI_2)).unwrap();
        let line = map.road(from, to).unwrap();
        let mut driver = Driver::new(line.clone());
        let mut pose = Pose { at: from.at, yaw: crate::map::heading(from.way), speed: 0.0 };
        let mut worst: f32 = 0.0;
        let mut seconds = 0.0;
        while !driver.arrived(pose) && seconds < 60.0 {
            let feet = driver.step(pose, 11.2, 99.0, true, 0.05);
            roll(&mut pose, feet, 0.05);
            worst = worst.max(line.windows(2).map(|p| near(pose.at, p[0], p[1])).fold(f32::INFINITY, f32::min));
            seconds += 0.05;
        }
        assert!(seconds < 35.0, "arrived after {seconds:.0} s at {}", pose.at);
        assert!(worst < 2.0, "{worst:.1} m off its lane");
        assert!(pose.at.distance(to.at) < 5.0);
    }

    #[test]
    fn a_driver_keeps_to_the_lane_until_shortly_before_the_kerb() {
        // To the left of +z is +x.
        let mut line = vec![Vec2::ZERO, Vec2::new(0.0, 100.0)];
        pull_in(&mut line, kerb(Vec2::new(0.0, 100.0), Vec2::Y));
        assert_eq!(line, [Vec2::ZERO, Vec2::new(0.0, 100.0 - PULL_IN), Vec2::new(-2.6, 100.0)]);
        let driver = Driver::new(line);
        let (off, way) = driver.beside(Vec2::new(-2.9, 50.0)).unwrap();
        assert!((off - 2.9).abs() < 0.01 && way == Vec2::Y, "a parked car on the way is {off} m beside it");
        // A short way has no room for that.
        let mut short = vec![Vec2::ZERO, Vec2::new(0.0, 9.0)];
        pull_in(&mut short, Vec2::new(-2.6, 9.0));
        assert_eq!(short.len(), 2);
        // Whoever comes to stand behind the place has arrived too.
        let mut driver = Driver::new(vec![Vec2::ZERO, Vec2::new(0.0, 30.0)]);
        let there = |z: f32| Pose { at: Vec2::new(0.0, z), ..Pose::default() };
        assert!(driver.arrived(there(27.0)) && driver.arrived(there(38.0)) && !driver.arrived(there(20.0)) && !driver.arrived(there(50.0)));
        assert!(driver.step(Pose { speed: 5.0, ..there(33.0) }, 11.0, 99.0, true, 0.05).drive < 0.0, "it brakes there");
    }

    #[test]
    fn a_driver_waits_behind_a_car_and_backs_out_of_a_wall() {
        let line = vec![Vec2::ZERO, Vec2::new(0.0, 100.0)];
        let mut driver = Driver::new(line);
        let mut pose = Pose { at: Vec2::ZERO, yaw: 0.0, speed: 8.0 };
        for _ in 0..200 {
            let feet = driver.step(pose, 11.0, 30.0 - pose.at.y, true, 0.05);
            roll(&mut pose, feet, 0.05);
        }
        assert!(pose.at.y > 15.0 && pose.at.y < 30.0, "stopped at {}", pose.at.y);
        // A wall nobody told it about: it goes back a little and tries again.
        let backwards = (0..200).filter(|_| driver.step(Pose { speed: 0.0, ..pose }, 11.0, 99.0, true, 0.05).drive < 0.0).count();
        assert!(backwards > 10, "{backwards}");
    }

    /// Tess stood in a row of parked cars with her hatchback, and stayed there.
    #[test]
    fn a_driver_gets_out_of_a_row_of_parked_cars() {
        let (half, long) = (0.9, 2.1);
        for (before, behind) in [(1.2, 0.6), (1.6, 2.4), (2.4, 6.0), (4.0, 2.0)] {
            // The lane is 3 m to the left of the row.
            let line = vec![Vec2::new(3.0, 0.0), Vec2::new(3.0, 80.0)];
            let row = [-2.0 * long - behind, 2.0 * long + before, 4.0 * long + before + 2.0].map(|z| Vec2::new(0.0, z));
            let mut driver = Driver::new(line);
            let mut pose = Pose::default();
            let mut seconds = 0.0;
            while pose.at.y < 60.0 && seconds < 60.0 {
                let ahead = forward(pose.yaw);
                let inside = |c: &&Vec2| (**c - pose.at).dot(ahead) > 0.0 && (**c - pose.at).perp_dot(ahead).abs() < 2.0;
                let front = row.iter().filter(|c| driver.passes() != Some(**c)).filter(inside);
                let next = front.min_by(|a, b| a.distance(pose.at).total_cmp(&b.distance(pose.at))).copied();
                let gap = next.map_or(99.0, |c| (c - pose.at).dot(ahead) - 2.0 * long);
                let block = next.map(|at| Block { at, half, manned: false });
                let feet = driver.round(pose, half, gap, block, 0.05).unwrap_or_else(|| driver.step(pose, 11.0, gap, false, 0.05));
                let old = pose;
                roll(&mut pose, feet, 0.05);
                // Metal stops it: no corner of one car inside the other.
                let hits = |c: &Vec2| {
                    let ahead = forward(pose.yaw);
                    let corners = [(half, long), (-half, long), (half, -long), (-half, -long), (half, 0.0), (-half, 0.0)];
                    corners.iter().any(|(x, z)| {
                        let p = pose.at + left(ahead) * *x + ahead * *z - *c;
                        let q = *c + Vec2::new(*x, *z) - pose.at;
                        p.x.abs() < half && p.y.abs() < long || q.perp_dot(ahead).abs() < half && q.dot(ahead).abs() < long
                    })
                };
                if row.iter().any(hits) {
                    pose = Pose { speed: 0.0, ..old };
                }
                seconds += 0.05;
            }
            assert!(seconds < 45.0, "with {before} m before and {behind} m behind still at {} after a minute", pose.at);
        }
    }

    #[test]
    fn a_driver_does_not_pass_a_car_that_waits_in_traffic() {
        let mut driver = Driver::new(vec![Vec2::ZERO, Vec2::new(0.0, 100.0)]);
        let block = Some(Block { at: Vec2::new(0.0, 7.0), half: 0.9, manned: true });
        let waits = (0..400).take_while(|_| driver.round(Pose::default(), 0.9, 3.0, block, 0.05).is_none()).count();
        assert_eq!(waits, 400, "pulls out at a red light");
    }

    /// Straight on along +z with a light at 60 m, and the speed when it changes to red at `changes` m.
    fn at_the_light(line: Vec<Vec2>, light: [bool; 2], changes: f32) -> (Driver, Pose) {
        let mut driver = Driver::new(line);
        let mut pose = Pose { speed: 11.0, ..Pose::default() };
        for _ in 0..400 {
            let [green, left] = if pose.at.y < changes { [true; 2] } else { light };
            let lines = [
                StopLine { at: Vec2::new(0.0, 60.0), way: Vec2::Y, green, left },
                // Of the lane beside it, and of the street that crosses.
                StopLine { at: Vec2::new(3.3, 60.0), way: Vec2::Y, green: false, left: false },
                StopLine { at: Vec2::new(0.0, 66.0), way: Vec2::X, green: false, left: false },
            ];
            let gap = driver.lights(pose, 2.2, &lines).unwrap_or(99.0);
            let feet = driver.step(pose, 11.0, gap, false, 0.05);
            roll(&mut pose, feet, 0.05);
        }
        (driver, pose)
    }

    #[test]
    fn a_driver_stops_at_a_red_light_and_not_at_a_green_one() {
        let straight = || vec![Vec2::ZERO, Vec2::new(0.0, 60.0), Vec2::new(0.0, 900.0)];
        for changes in [0.0, 30.0, 45.0] {
            let (driver, pose) = at_the_light(straight(), [false, false], changes);
            let nose = pose.at.y + 2.2;
            assert!((55.5..60.0).contains(&nose) && pose.speed.abs() < 0.3, "red at {changes} m: the nose is at {nose:.1} m");
            assert!(driver.at_red() && !driver.is_stuck());
        }
        // Too late to brake.
        assert!(at_the_light(straight(), [false, false], 54.0).1.at.y > 100.0);
        assert!(at_the_light(straight(), [true, false], 0.0).1.at.y > 100.0, "the arrow is for those who turn");
        let turns = || vec![Vec2::ZERO, Vec2::new(0.0, 60.0), Vec2::new(12.0, 72.0), Vec2::new(900.0, 72.0)];
        assert!(at_the_light(turns(), [true, false], 0.0).1.at.y < 60.0, "to the left it waits for the arrow");
        assert!(at_the_light(turns(), [false, true], 0.0).1.at.x > 50.0, "and goes with it");
    }

    #[test]
    fn a_driver_does_not_go_round_a_queue_while_the_light_is_red() {
        let mut driver = Driver::new(vec![Vec2::ZERO, Vec2::new(0.0, 40.0), Vec2::new(0.0, 100.0)]);
        let line = |green| [StopLine { at: Vec2::new(0.0, 40.0), way: Vec2::Y, green, left: green }];
        let mut waits = |green: bool, manned: bool, seconds: f32| {
            let block = Some(Block { at: Vec2::new(0.0, 7.0), half: 0.9, manned });
            (0..(seconds / 0.05) as usize).all(|_| {
                driver.lights(Pose::default(), 2.2, &line(green));
                driver.round(Pose::default(), 0.9, 3.0, block, 0.05).is_none()
            })
        };
        assert!(waits(false, true, 120.0) && waits(false, false, 60.0), "goes round a queue at red");
        // Green, and the one in front stays where it is. The red in between neither counts nor lets it begin anew.
        assert!(waits(true, true, 15.0) && waits(false, true, 60.0));
        assert!(!waits(true, true, 12.0), "stands behind it for ever");
    }

    #[test]
    fn a_rival_aims_in_front_of_a_driving_player() {
        let rival = Pose { at: Vec2::new(0.0, -60.0), yaw: 0.0, speed: 10.0 };
        let (aim, pace) = Hunt::aim(rival, Pose { at: Vec2::ZERO, yaw: 0.0, speed: 9.0 });
        assert_eq!((aim, pace), (Vec2::new(0.0, 14.0), 16.0));
        let (aim, pace) = Hunt::aim(rival, Pose { at: Vec2::new(60.0, -60.0), yaw: 0.0, speed: 0.0 });
        assert!(aim == Vec2::new(60.0, -60.0) && pace < 5.0);
        let mut hunt = Hunt::default();
        assert!(!hunt.is_close(50.0) && hunt.is_close(39.0) && hunt.is_close(80.0) && !hunt.is_close(91.0));
    }
}
