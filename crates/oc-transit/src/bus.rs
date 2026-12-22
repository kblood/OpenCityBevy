//! How a bus drives: along its line, at the pace of the road, with an eye on the lights and on whatever is before it.

use crate::{
    ahead,
    roads::{DWELL, EASY, Gate, LOSS, Route, Rule, Turn},
    yaw_of,
};
use glam::Vec2;

pub const MODEL: &str = "city_bus";
pub const HALF: glam::Vec3 = glam::Vec3::new(1.275, 1.55, 6.0);
const WHEELBASE: f32 = 5.9;
/// From the front axle back to the middle, and on to the front.
const TO_MIDDLE: f32 = 3.4;
const NOSE: f32 = 2.6;
const ACCEL: f32 = 1.1;
const BRAKE: f32 = 3.5;
/// It stands so far behind another.
const KEEP: f32 = 1.4;
/// It gives way for so long, and then takes its turn.
const PATIENCE: f32 = 12.0;

/// The front door, the middle door and the driver's seat, in the bus's own frame.
pub const FRONT_DOOR: glam::Vec3 = glam::Vec3::new(-1.3, 0.0, 4.75);
pub const MIDDLE_DOOR: glam::Vec3 = glam::Vec3::new(-1.3, 0.0, 0.0);
pub const TO_DRIVER: glam::Vec3 = glam::Vec3::new(0.7, 0.0, 4.6);

/// What the lights say to one approach.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Lamp {
    #[default]
    Red,
    Amber,
    Green,
    /// Only left turns go.
    Left,
}

/// Anything solid that may be in the way.
#[derive(Clone, Copy, Debug)]
pub struct Other {
    pub at: Vec2,
    pub yaw: f32,
    /// Half width and half length.
    pub half: Vec2,
    pub velocity: Vec2,
    pub person: bool,
    /// Its siren is on.
    pub siren: bool,
}

/// A bus on its line, near or far: how far along it is, and how long it still stands.
#[derive(Clone, Copy, Debug)]
pub struct Run {
    pub line: usize,
    pub s: f32,
    pub stands: f32,
}
impl Run {
    /// The line's buses are spread evenly.
    pub fn new(line: usize, n: usize, of: usize, route: &Route) -> Run {
        Run { line, s: route.length() * (n as f32 + 0.35) / of as f32, stands: 0.0 }
    }
    /// Far from the player a bus is only this.
    pub fn pass(&mut self, route: &Route, dt: f32) {
        if self.stands > 0.0 {
            self.stands -= dt;
            if self.stands <= 0.0 {
                self.leave(route);
            }
            return;
        }
        let (step, (stop, far)) = (route.pace(self.s) * LOSS * dt, route.next_stop(self.s));
        if far <= step {
            (self.s, self.stands) = (route.stops[stop], DWELL);
        } else {
            self.s = (self.s + step).rem_euclid(route.length());
        }
    }
    /// Closes the doors. From here the next stop is the one after.
    pub fn leave(&mut self, route: &Route) {
        self.stands = 0.0;
        self.s = (self.s + 0.6).rem_euclid(route.length());
    }
    /// The stop it stands at.
    pub fn halted(&self, route: &Route) -> Option<usize> {
        let (stop, far) = route.next_stop(self.s - 0.5);
        (self.stands > 0.0 && far < 1.0).then_some(stop)
    }
    /// Seconds until it is at a stop.
    pub fn eta(&self, route: &Route, stop: usize) -> f32 {
        if self.halted(route) == Some(stop) { 0.0 } else { self.stands.max(0.0) + route.seconds(self.s, route.stops[stop]) }
    }
}

/// The body of a bus on the road: the front axle follows the line, the rear axle follows the front.
#[derive(Clone, Copy, Debug)]
pub struct Rig {
    pub speed: f32,
    front: Vec2,
    rear: Vec2,
    /// How far a knock has pushed it off its line. It works its way back.
    slip: Vec2,
    /// How long it has waited at a line.
    pub waited: f32,
}
impl Rig {
    pub fn new(route: &Route, s: f32) -> Rig {
        let (front, back) = (route.place(s).0, route.place(s - WHEELBASE).0);
        Rig { speed: 0.0, front, rear: front - (front - back).normalize_or_zero() * WHEELBASE, slip: Vec2::ZERO, waited: 0.0 }
    }
    /// A bus that has been knocked about goes on from where it stands. Also gives its place along the line.
    pub fn resume(route: &Route, near: f32, middle: Vec2, yaw: f32) -> (Rig, f32) {
        let front = middle + ahead(yaw) * TO_MIDDLE;
        let s = route.path.beside_around(front, near - 25.0, 50.0).s.rem_euclid(route.length());
        (Rig { speed: 0.0, front, rear: front - ahead(yaw) * WHEELBASE, slip: front - route.place(s).0, waited: 0.0 }, s)
    }
    /// The middle of the bus and its heading.
    pub fn pose(&self) -> (Vec2, f32) {
        let way = (self.front - self.rear).normalize_or(Vec2::Y);
        (self.front - way * TO_MIDDLE, yaw_of(way))
    }
    /// How far the line is from where the bus is.
    pub fn off_line(&self) -> f32 {
        self.slip.length()
    }
    /// Goes on for `dt` seconds, at most as fast as `want`. Returns the new place along the line.
    pub fn step(&mut self, route: &Route, s: f32, want: f32, dt: f32) -> f32 {
        self.speed += (want - self.speed).clamp(-BRAKE * dt, ACCEL * dt);
        let s = (s + self.speed * dt).rem_euclid(route.length());
        self.slip *= 1.0 - (dt * self.speed * 0.15).min(1.0);
        self.front = route.place(s).0 + self.slip;
        self.rear = self.front - (self.front - self.rear).normalize_or(Vec2::Y) * WHEELBASE;
        s
    }
}

/// The speed from which one can still stop within `room`, behind something that moves away with `lead`.
fn stopping(room: f32, lead: f32, brake: f32) -> f32 {
    if room <= 0.0 { lead * 0.8 } else { (lead * lead + 2.0 * brake * room).sqrt() }
}

/// How fast a bus at `s` may go for the things before it.
pub fn before(route: &Route, s: f32, speed: f32, others: &[Other]) -> f32 {
    let look = 12.0 + speed * speed / 4.0;
    let mut free = f32::INFINITY;
    let front = route.place(s).0;
    for o in others {
        if o.at.distance_squared(front) > (look + 8.0) * (look + 8.0) {
            continue;
        }
        let b = route.path.beside_around(o.at, s, look + 6.0);
        // What is nearest to the very start of the look lies beside the bus or behind it.
        if b.off > b.right.abs() + 0.4 {
            continue;
        }
        let (yaw, side) = (route.path.around(b.s).1, route.side(b.s));
        let (sin, cos) = (o.yaw - yaw).sin_cos();
        let (wide, long) = (o.half.x * cos.abs() + o.half.y * sin.abs(), o.half.x * sin.abs() + o.half.y * cos.abs());
        if (b.right - side).abs() - HALF.x - wide > if o.person { 0.35 } else { 0.2 } {
            continue;
        }
        free = free.min(stopping(b.s - s - NOSE - long - KEEP, o.velocity.dot(ahead(yaw)).max(0.0), 2.0));
    }
    free
}

/// How fast a bus may go while somebody with a siren comes up behind it: at a walk, so that they get by.
pub fn give_way(at: Vec2, yaw: f32, others: &[Other]) -> f32 {
    let way = ahead(yaw);
    let comes = |o: &Other| {
        let to = o.at - at;
        o.siren && o.velocity.dot(way) > 4.0 && (-45.0..2.0).contains(&to.dot(way)) && to.perp_dot(way).abs() < 8.0
    };
    if others.iter().any(comes) { 2.5 } else { f32::INFINITY }
}

/// Whether nobody will be where the bus goes while it crosses.
pub fn clear(route: &Route, gate: &Gate, others: &[Other]) -> bool {
    let (from, yaw) = route.path.around(gate.s);
    let steps = ((gate.exit - gate.s + 4.0) / 3.0).ceil() as usize;
    others.iter().filter(|o| !o.person && o.velocity.length_squared() > 0.2 && o.at.distance_squared(from) < 4900.0).all(|o| {
        let behind =
            (o.at - from).dot(ahead(yaw)) < 2.0 && o.velocity.dot(ahead(yaw)) > 0.0 && (o.at - from).perp_dot(ahead(yaw)).abs() < 6.0;
        behind
            || (0..=steps)
                .all(|k| route.path.around(gate.s + 3.0 * k as f32).0.distance_squared(o.at + o.velocity * (1.0 + k as f32 * 0.65)) > 18.0)
    })
}

/// Whether a bus whose nose is `room` metres before the line may go over it. `lamp` is `None` where the lights are not known.
pub fn may_enter(gate: &Gate, lamp: Option<Lamp>, room: f32, speed: f32, waited: f32, clear: bool) -> bool {
    let turn = clear || waited > PATIENCE;
    match (gate.rule, lamp) {
        (Rule::Signal, Some(Lamp::Red)) => false,
        // Too late to stop without throwing everybody off their feet.
        (Rule::Signal, Some(Lamp::Amber)) => speed * speed > 2.0 * 2.6 * room.max(0.1),
        (Rule::Signal, Some(Lamp::Left)) => gate.turn == Turn::Left,
        (Rule::Signal, Some(Lamp::Green)) => gate.turn != Turn::Left || turn,
        (Rule::Yield, _) => turn,
        (Rule::Stop | Rule::Signal, _) => waited > 0.8 && turn,
    }
}

/// How fast a bus may go towards the next line, and whether it stands there and waits.
pub fn at_gate(route: &Route, s: f32, rig: &Rig, others: &[Other], lamp: impl Fn(&Gate) -> Option<Lamp>) -> (f32, bool) {
    let Some((gate, far)) = route.next_gate(s) else { return (f32::INFINITY, false) };
    let room = far - NOSE - 0.4;
    if far < 1.8 || room > 45.0 {
        // The front axle is over the line, or the line is far.
        return (f32::INFINITY, false);
    }
    let near = room < 14.0;
    let lamp = lamp(gate);
    // A siren goes first, also on green.
    let called = near && rig.waited < PATIENCE && others.iter().any(|o| o.siren && !clear(route, gate, std::slice::from_ref(o)));
    if !called && may_enter(gate, lamp, room, rig.speed, rig.waited, near && clear(route, gate, others)) {
        // Its turn lasts until it is over the line, or it would stop again at once.
        return (f32::INFINITY, rig.waited > 0.0);
    }
    // Time at a red light is no reason to push in later.
    let red = gate.rule == Rule::Signal && lamp == Some(Lamp::Red);
    (stopping(room, 0.0, EASY + 0.4).max(if room > 0.2 { 0.4 } else { 0.0 }), room < 3.0 && rig.speed < 0.6 && !red)
}

/// How fast a bus may go towards its next stop, and whether it is there.
pub fn at_stop(route: &Route, s: f32) -> (usize, f32, bool) {
    let (stop, far) = route.next_stop(s);
    (stop, stopping(far, 0.0, EASY).max(0.4), far < 0.2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roads::tests::ring;

    const DT: f32 = 1.0 / 60.0;
    fn car(at: [f32; 2], yaw: f32, speed: f32) -> Other {
        Other { at: at.into(), yaw, half: Vec2::new(0.95, 2.3), velocity: ahead(yaw) * speed, person: false, siren: false }
    }
    /// Drives until it stands at a stop, or `seconds` are over.
    fn drive(route: &Route, run: &mut Run, rig: &mut Rig, seconds: f32, others: &[Other], lamp: Lamp) -> bool {
        for _ in 0..(seconds / DT) as u32 {
            let (_, stop, there) = at_stop(route, run.s);
            if there {
                return true;
            }
            let (gate, waits) = at_gate(route, run.s, rig, others, |_| Some(lamp));
            rig.waited = if waits { rig.waited + DT } else { 0.0 };
            let want = route.pace(run.s).min(stop).min(gate).min(before(route, run.s, rig.speed, others));
            run.s = rig.step(route, run.s, want, DT);
        }
        false
    }

    #[test]
    fn it_drives_round_and_halts_at_the_kerb() {
        let route = ring();
        let mut run = Run { line: 0, s: 0.6, stands: 0.0 };
        let mut rig = Rig::new(&route, run.s);
        for expect in [1, 0, 1] {
            assert!(drive(&route, &mut run, &mut rig, 90.0, &[], Lamp::Green), "arrives at {expect}, is at {}", run.s);
            run.stands = 1.0;
            assert_eq!(run.halted(&route), Some(expect));
            assert!(rig.speed < 0.8, "{}", rig.speed);
            run.leave(&route);
        }
        let (p, yaw) = rig.pose();
        assert!(p.distance(Vec2::new(103.4, -100.0)) < 0.5 && (yaw + std::f32::consts::FRAC_PI_2).abs() < 0.05, "{p} {yaw}");
    }

    #[test]
    fn it_waits_at_a_red_light_and_behind_a_car() {
        let route = ring();
        let (mut run, mut rig) = (Run { line: 0, s: 5.0, stands: 0.0 }, Rig::new(&route, 5.0));
        assert!(!drive(&route, &mut run, &mut rig, 40.0, &[], Lamp::Red));
        let room = route.gates[0].s - run.s - NOSE;
        assert!((0.0..1.2).contains(&room), "stands {room} before the line");
        assert!(rig.waited == 0.0 && drive(&route, &mut run, &mut rig, 60.0, &[], Lamp::Green), "goes on green, is at {}", run.s);
        // The lane is z = 0 and it heads for +x, to a line at x = 190.
        let (mut run, mut rig) = (Run { line: 0, s: 5.0, stands: 0.0 }, Rig::new(&route, 5.0));
        assert!(!drive(&route, &mut run, &mut rig, 40.0, &[car([165.0, 0.0], std::f32::consts::FRAC_PI_2, 0.0)], Lamp::Green));
        let nose = rig.pose().0.x + HALF.z;
        assert!((160.0..162.7).contains(&nose), "{nose}");
        assert!(
            before(&route, 5.0, 10.0, &[car([130.0, 4.2], 1.57, 0.0), car([95.0, 0.0], 1.57, 0.0)]).is_infinite(),
            "a parked car beside the lane and one behind do not matter"
        );
    }

    #[test]
    fn rules_of_the_road() {
        let r = ring();
        let mut left = r.gates[0].clone();
        assert_eq!(left.turn, Turn::Left);
        assert!(!may_enter(&left, Some(Lamp::Green), 5.0, 5.0, 0.0, false) && may_enter(&left, Some(Lamp::Green), 5.0, 5.0, 0.0, true));
        assert!(may_enter(&left, Some(Lamp::Left), 5.0, 5.0, 0.0, false) && may_enter(&left, Some(Lamp::Green), 0.0, 0.0, 13.0, false));
        assert!(may_enter(&left, Some(Lamp::Amber), 3.0, 11.0, 0.0, true) && !may_enter(&left, Some(Lamp::Amber), 40.0, 11.0, 0.0, true));
        left.turn = Turn::Straight;
        assert!(may_enter(&left, Some(Lamp::Green), 5.0, 5.0, 0.0, false) && !may_enter(&left, Some(Lamp::Left), 5.0, 5.0, 0.0, true));
        let stop = &r.gates[1];
        assert!(!may_enter(stop, None, 0.5, 0.0, 0.2, true) && may_enter(stop, None, 0.5, 0.0, 1.0, true));
        // Somebody comes from the front, or is long gone.
        assert!(!clear(&r, &r.gates[0], &[car([215.0, -3.0], -1.57, 9.0)]) && clear(&r, &r.gates[0], &[car([215.0, -3.0], 1.57, 9.0)]));
    }

    #[test]
    fn it_lets_a_siren_through() {
        let r = ring();
        let siren = |at, yaw, speed| Other { siren: true, ..car(at, yaw, speed) };
        let east = std::f32::consts::FRAC_PI_2;
        let at = Vec2::new(60.0, 0.0);
        assert_eq!(give_way(at, east, &[siren([30.0, 0.0], east, 15.0)]), 2.5);
        for o in
            [car([30.0, 0.0], east, 15.0), siren([30.0, 0.0], east, 0.0), siren([90.0, 0.0], east, 15.0), siren([30.0, 0.0], -east, 15.0)]
        {
            assert!(give_way(at, east, &[o]).is_infinite(), "{o:?}");
        }
        // Straight on at a green light: a car that crosses has to wait, a siren has not, and for good nobody holds the bus.
        let mut gated = ring();
        gated.gates[0].turn = Turn::Straight;
        let (s, mut rig) = (r.gates[0].s - 6.0, Rig::new(&gated, r.gates[0].s - 6.0));
        let cross = [215.0, -3.0];
        let go = |rig: &Rig, o: Other| at_gate(&gated, s, rig, &[o], |_| Some(Lamp::Green)).0;
        assert!(go(&rig, car(cross, -east, 9.0)).is_infinite() && go(&rig, siren(cross, -east, 9.0)) < 6.0);
        rig.waited = 13.0;
        assert!(go(&rig, siren(cross, -east, 9.0)).is_infinite());
    }

    #[test]
    fn a_far_bus_keeps_the_timetable() {
        let route = ring();
        let mut run = Run::new(0, 0, 1, &route);
        let (stop, _) = route.next_stop(run.s);
        let (eta, mut t) = (run.eta(&route, 0), 0.0);
        assert_eq!(stop, 1);
        while run.halted(&route) != Some(0) && t < 300.0 {
            run.pass(&route, 0.1);
            t += 0.1;
        }
        assert!((t - eta).abs() < 3.0, "said {eta}, took {t}");
        assert_eq!(run.eta(&route, 0), 0.0);
        run.stands = 0.05;
        run.pass(&route, 0.1);
        assert!(run.halted(&route).is_none() && run.eta(&route, 0) > 30.0);
    }

    #[test]
    fn it_finds_its_line_again_after_a_knock() {
        let route = ring();
        let (mut rig, s) = Rig::resume(&route, 40.0, Vec2::new(135.0, 2.0), std::f32::consts::FRAC_PI_2 + 0.2);
        assert!((s - 38.3).abs() < 0.6 && rig.off_line() > 1.0, "{s} {}", rig.off_line());
        let mut at = s;
        for _ in 0..400 {
            at = rig.step(&route, at, 6.0, DT);
        }
        assert!(rig.off_line() < 0.1 && at > s + 20.0, "{} {at}", rig.off_line());
    }
}
