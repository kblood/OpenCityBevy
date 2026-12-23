//! Police cars that work together: who takes which side of a fleeing car, how they slow it down, when one nudges it, and where
//! others wait ahead of it. Everything starts from what the police see or were told, never from where the suspect really is.

use crate::{
    Plan, ahead,
    drive::{Order, TURN_RADIUS},
    right,
    roads::Roads,
    wrap, yaw_of,
};
use glam::Vec2;

/// Stars from which cars box in, nudge, and close the last side.
pub const BOX_FROM: u8 = 2;
pub const NUDGE_FROM: u8 = 3;
pub const CLOSE_FROM: u8 = 4;
/// Cars this near to the suspect take a side.
pub const NEAR: f32 = 28.0;
/// Slower than this there is nothing to box in: the crews get out.
pub const ROLLS: f32 = 2.0;
/// The free road between two bumpers, and between two doors.
const GAP: (f32, f32) = (3.0, 0.7);
/// The car in front brakes the suspect by this much, metres a second.
const HOLDS_UP: f32 = 2.6;
const FASTEST: f32 = 27.0;
const GRIP: f32 = 6.5;

/// A side of the fleeing car.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Behind,
    Left,
    Ahead,
    Right,
}

/// Which side each car takes, in the order of `cars`. The hindmost stays behind, the foremost goes ahead, one comes up on the left,
/// and only from [`CLOSE_FROM`] stars does a fourth shut the side of the kerb: until then there is a way out.
pub fn sides(stars: u8, suspect: &Plan, cars: &[Vec2]) -> Vec<Option<Side>> {
    let mut out = vec![None; cars.len()];
    if stars < BOX_FROM {
        return out;
    }
    let mut order: Vec<(usize, Vec2)> = cars.iter().map(|c| suspect.local(*c)).enumerate().collect();
    order.sort_by(|a, b| a.1.y.total_cmp(&b.1.y));
    let Some((last, others)) = order.split_first() else { return out };
    out[last.0] = Some(Side::Behind);
    match others {
        [] => {}
        [one] => out[one.0] = Some(Side::Left),
        [between @ .., first] => {
            out[first.0] = Some(Side::Ahead);
            let mut across: Vec<_> = between.iter().map(|c| (c.1.x, c.0)).collect();
            across.sort_by(|a, b| a.0.total_cmp(&b.0));
            if let [left, others @ ..] = &across[..] {
                out[left.1] = Some(Side::Left);
                if let Some(right) = others.last().filter(|_| stars >= CLOSE_FROM) {
                    out[right.1] = Some(Side::Right);
                }
            }
        }
    }
    out
}

/// So much further away the car in front stays from a suspect who drives at `going`. Whoever has been braked can turn out to the side
/// of the kerb; only from [`CLOSE_FROM`] stars are they held bumper to bumper.
pub fn room(stars: u8, going: f32) -> f32 {
    if stars >= CLOSE_FROM { 0.0 } else { 6.0 * ((8.0 - going) / 5.0).clamp(0.0, 1.0) }
}

/// How a car drives to its side and stays there. `shut` says that the others are there too, so the one in front slows down, and how
/// much [`room`] it leaves; `push` lets the one behind lean on the rear corner.
pub fn steer(side: Side, me: &Plan, speed: f32, suspect: &Plan, velocity: Vec2, push: bool, shut: Option<f32>) -> Order {
    let going = velocity.length();
    let way = if going > 1.0 { yaw_of(velocity) } else { suspect.yaw };
    let (f, r) = (ahead(way), right(way));
    let (long, wide) = (suspect.half.y + me.half.y, suspect.half.x + me.half.x);
    let (along, across) = match side {
        // Overlapping its corner a little: that is the push.
        Side::Behind if push => (0.5 - long, wide * 0.55),
        Side::Behind => (-long - GAP.0, 0.0),
        Side::Left => (0.6, -wide - GAP.1),
        Side::Right => (0.6, wide + GAP.1),
        Side::Ahead => (long + GAP.0 + shut.unwrap_or(0.0), 0.0),
    };
    let from = me.at - suspect.at;
    let (mine, beside) = (from.dot(f), from.dot(r));
    // Whoever goes ahead comes past on the left and turns in only when clear of its nose.
    let past = wide + GAP.1 + 0.3;
    let lane = match side {
        Side::Ahead if mine < long + 0.8 => -past,
        // Whoever has to fall in behind but is still beside or before it lets it by first, and turns in only when clear of its tail.
        Side::Behind if !push && mine > -long - 0.8 => past.copysign(if beside > wide * 0.5 { 1.0 } else { -1.0 }),
        _ => across,
    };
    let missing = along - mine;
    let mut want = going + (missing * 0.8).clamp(-4.0, 8.0);
    if push {
        want = want.min(going + PUSH);
    }
    if side == Side::Ahead && shut.is_some() && missing.abs() < 3.0 && beside.abs() < 1.4 {
        want = going - HOLDS_UP;
    }
    if !push && beside.abs() < wide && mine < 0.0 {
        // Still in its lane behind it: not into its boot.
        want = want.min(going + ((-mine - long) * 0.8 - 0.8).max(-2.0));
    }
    // Far enough ahead that changing the lane needs little grip.
    let look = 6.0 + speed.abs() * 0.9;
    let aim = f * look + r * (lane - beside);
    let turn = wrap(yaw_of(aim) - me.yaw);
    let curve = if turn.abs() > 1.5 { turn.signum() / TURN_RADIUS } else { 2.0 * turn.sin() / aim.length() };
    let curve = curve.clamp(-1.0 / TURN_RADIUS, 1.0 / TURN_RADIUS);
    let want = want.min((GRIP / curve.abs().max(1e-3)).sqrt()).clamp(0.0, FASTEST);
    Order { speed: want, curve }
}

/// So much faster than the suspect is a nudge, and it lasts so long. Then the car hangs back.
const PUSH: f32 = 2.2;
const LASTS: f64 = 1.1;
const AGAIN: f64 = 5.0;
/// From the warning to the first one.
const WARNED: f64 = 3.0;
/// Slower it is no use, faster it would throw somebody off the road for good.
const PUSHES_AT: std::ops::RangeInclusive<f32> = 5.0..=19.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Push {
    No,
    /// Say it first.
    Warn,
    Go,
}

/// Nobody on foot may be this near to the way of a nudged car, or to the road just ahead of it, where it swings round.
const BESIDE: f32 = 10.0;
const CLEAR: f32 = 16.0;

/// Whether a car nudged at `at`, going along `way` at `speed`, comes to a stand on dry land and far from `folk`. It may slide
/// sideways, the more the further it goes.
pub fn safe(at: Vec2, way: Vec2, speed: f32, wet: impl Fn(Vec2) -> bool, folk: impl IntoIterator<Item = Vec2>) -> bool {
    let reach = (8.0 + speed * speed / 12.0).max(22.0);
    let looks = (reach / 5.0).ceil();
    let dry = (1..=looks as u32).all(|i| {
        let far = reach * i as f32 / looks;
        let wide = 7.0 + far * 0.2;
        [-1.0, -0.5, 0.0, 0.5, 1.0].into_iter().all(|s| !wet(at + way * far + way.perp() * wide * s))
    });
    dry && folk.into_iter().all(|f| {
        let nearest = at + way * (f - at).dot(way).clamp(0.0, reach);
        f.distance(nearest) > BESIDE && f.distance(at + way * 8.0) > CLEAR
    })
}

/// When the car behind may nudge.
#[derive(Clone, Copy, Debug, Default)]
pub struct Nudge {
    next: Option<f64>,
    until: f64,
}
impl Nudge {
    /// `in_place` means right behind the suspect, `safe` that nobody on foot and no water is in the way that car would go.
    pub fn step(&mut self, now: f64, stars: u8, speed: f32, in_place: bool, safe: bool) -> Push {
        if stars < NUDGE_FROM || !safe || !PUSHES_AT.contains(&speed) {
            self.until = 0.0;
            return Push::No;
        }
        if now < self.until {
            return Push::Go;
        }
        let Some(next) = self.next else {
            if !in_place {
                return Push::No;
            }
            self.next = Some(now + WARNED);
            return Push::Warn;
        };
        if in_place && now >= next {
            (self.until, self.next) = (now + LASTS, Some(now + AGAIN));
            return Push::Go;
        }
        Push::No
    }
}

/// How far before the next crossing a waiting car stands, and how far into a side street.
const BEFORE: f32 = 12.0;
const INTO: f32 = 30.0;

/// Where cars wait for somebody who was last seen at `lead` driving along `heading`: at the far end of the road they will most
/// likely take, then in each of the other roads at the next crossing.
pub fn posts(roads: &Roads, lead: Vec2, heading: f32) -> Vec<Vec2> {
    let Some(on) = roads.nearest(lead, Some(heading), true).filter(|s| s.off < 14.0) else { return vec![] };
    let end = |edge: usize| {
        let path = &roads.edges[edge].path;
        path.sample(path.length()).1
    };
    let mut arms: Vec<(f32, usize)> = vec![];
    for &way in roads.next(on.edge) {
        let lanes = if roads.edges[way].lane { std::slice::from_ref(&way) } else { roads.next(way) };
        for &lane in lanes.iter().filter(|l| roads.edges[**l].lane) {
            let turn = wrap(roads.edges[lane].path.sample(0.0).1 - end(on.edge)).abs();
            if turn < 2.6 && arms.iter().all(|a| a.1 != lane) {
                arms.push((turn, lane));
            }
        }
    }
    arms.sort_by(|a, b| a.0.total_cmp(&b.0));
    let place = |(i, (_, lane)): (usize, &(f32, usize))| {
        let path = &roads.edges[*lane].path;
        path.sample(if i == 0 { (path.length() - BEFORE).max(path.length() * 0.5) } else { INTO.min(path.length() * 0.5) }).0
    };
    arms.iter().enumerate().map(place).collect()
}

/// Where somebody who drove along `heading` at `at` is after `far` more metres, if they stay on that road: over a junction the
/// straightest way. Nothing when that was not on a road.
pub fn onward(roads: &Roads, at: Vec2, heading: f32, mut far: f32) -> Option<Vec2> {
    let on = roads.nearest(at, Some(heading), true).filter(|s| s.off < 14.0)?;
    let (mut edge, mut from) = (on.edge, on.s);
    loop {
        let path = &roads.edges[edge].path;
        let left = path.length() - from;
        let (end, yaw) = path.sample(path.length());
        let turn = |e: usize| {
            let way = &roads.edges[e].path;
            wrap(way.sample(way.length()).1 - yaw).abs()
        };
        let next = roads.next(edge).iter().copied().min_by(|a, b| turn(*a).total_cmp(&turn(*b)));
        // A way without a length would never end.
        let Some(next) = next.filter(|_| far > left) else { return Some(if far > left { end } else { path.sample(from + far).0 }) };
        (far, edge, from) = (far - left.max(0.5), next, 0.0);
    }
}

/// The post of a unit. Every third one always follows, so that somebody keeps the suspect in sight.
pub fn post(number: u32, posts: &[Vec2]) -> Option<Vec2> {
    if number % 3 == 1 || posts.is_empty() {
        return None;
    }
    Some(posts[(number - number / 3) as usize % posts.len()])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roads::tests::block;
    use std::f32::consts::FRAC_PI_2;

    const HALF: Vec2 = Vec2::new(1.0, 2.4);

    #[test]
    fn the_kerb_side_stays_open_until_four_stars() {
        let suspect = Plan { at: Vec2::ZERO, yaw: 0.0, half: HALF };
        // To the right is -x here. One behind, one ahead, two beside.
        let cars = [Vec2::new(0.0, -9.0), Vec2::new(0.0, 9.0), Vec2::new(3.0, 1.0), Vec2::new(-3.0, 0.0)];
        assert_eq!(sides(1, &suspect, &cars), [None; 4], "at one star they only follow");
        assert_eq!(sides(3, &suspect, &cars), [Some(Side::Behind), Some(Side::Ahead), Some(Side::Left), None]);
        assert_eq!(sides(4, &suspect, &cars), [Some(Side::Behind), Some(Side::Ahead), Some(Side::Left), Some(Side::Right)]);
        assert_eq!(sides(2, &suspect, &cars[..2]), [Some(Side::Behind), Some(Side::Left)]);
        assert!(sides(5, &suspect, &[]).is_empty());
    }

    /// Drives a police car beside a suspect who goes straight on at 14 m/s.
    fn drive(side: Side, from: Vec2, seconds: f32) -> (Vec2, f32) {
        let (mut suspect, velocity) = (Plan { at: Vec2::ZERO, yaw: 0.0, half: HALF }, Vec2::new(0.0, 14.0));
        let (mut me, mut speed, dt) = (Plan { at: from, yaw: 0.0, half: HALF }, 14.0, 1.0 / 30.0);
        for _ in 0..(seconds / dt) as u32 {
            let order = steer(side, &me, speed, &suspect, velocity, false, None);
            (me.at, me.yaw, speed) = crate::drive::roll(me.at, me.yaw, speed, order, dt);
            suspect.at += velocity * dt;
            let apart = suspect.local(me.at).abs() - HALF * 2.0;
            assert!(apart.x > 0.0 || apart.y > 0.0, "{side:?} ran into the suspect at {}", suspect.local(me.at));
        }
        (suspect.local(me.at), speed)
    }

    #[test]
    fn cars_come_up_beside_and_ahead_without_touching() {
        let (left, speed) = drive(Side::Left, Vec2::new(0.0, -16.0), 14.0);
        assert!((left - Vec2::new(-2.7, 0.6)).length() < 0.8 && (speed - 14.0).abs() < 1.0, "{left} at {speed}");
        let (front, _) = drive(Side::Ahead, Vec2::new(0.0, -16.0), 20.0);
        assert!((front - Vec2::new(0.0, 7.8)).length() < 1.0, "{front}");
        let (behind, _) = drive(Side::Behind, Vec2::new(0.0, -25.0), 15.0);
        assert!((behind - Vec2::new(0.0, -7.8)).length() < 1.2, "{behind}");
    }

    #[test]
    fn whoever_is_still_beside_or_before_the_suspect_lets_them_pass_and_then_falls_in_behind() {
        // To the left is where x grows. The last two come from half in the lane, further on.
        for from in [Vec2::new(2.7, 0.0), Vec2::new(-2.7, 1.0), Vec2::new(2.4, 6.0), Vec2::new(1.4, 14.0), Vec2::new(-1.4, 14.0)] {
            let (behind, _) = drive(Side::Behind, from, 15.0);
            assert!((behind - Vec2::new(0.0, -7.8)).length() < 1.2, "{behind} from {from}");
        }
    }

    #[test]
    fn the_one_in_front_slows_down_once_the_others_are_there() {
        let (me, suspect) = (Plan { at: Vec2::new(0.0, 7.8), yaw: 0.0, half: HALF }, Plan { at: Vec2::ZERO, yaw: 0.0, half: HALF });
        let order = |shut| steer(Side::Ahead, &me, 14.0, &suspect, Vec2::new(0.0, 14.0), false, shut).speed;
        assert!((order(None) - 14.0).abs() < 0.1);
        assert!((order(Some(room(3, 14.0))) - 11.4).abs() < 0.1);
    }

    #[test]
    fn whoever_was_braked_can_turn_out_until_four_stars() {
        // The suspect gives in and brakes down to walking pace, with one right in front.
        let gap = |stars| {
            let (mut suspect, mut going) = (Plan { at: Vec2::ZERO, yaw: 0.0, half: HALF }, 10.0_f32);
            let (mut me, mut speed, dt) = (Plan { at: Vec2::new(0.0, 7.8), yaw: 0.0, half: HALF }, 10.0, 1.0 / 30.0);
            for _ in 0..300 {
                let order = steer(Side::Ahead, &me, speed, &suspect, Vec2::new(0.0, going), false, Some(room(stars, going)));
                (me.at, me.yaw, speed) = crate::drive::roll(me.at, me.yaw, speed, order, dt);
                going = (going - 3.0 * dt).max(2.5);
                suspect.at.y += going * dt;
            }
            suspect.local(me.at).y - HALF.y * 2.0
        };
        assert!(gap(3) > 5.0 && gap(4) < 1.5, "{} and {}", gap(3), gap(4));
    }

    #[test]
    fn a_nudge_needs_dry_land_and_nobody_as_far_as_the_car_may_slide() {
        let safe = |speed, folk: &[Vec2]| super::safe(Vec2::ZERO, Vec2::Y, speed, |q| q.y > 30.0, folk.iter().copied());
        assert!(safe(12.0, &[]) && !safe(19.0, &[]), "a fast one would reach the water");
        let safe = |speed, folk| super::safe(Vec2::ZERO, Vec2::Y, speed, |_| false, [folk]);
        let ahead = Vec2::new(4.0, 34.0);
        assert!(safe(8.0, ahead) && !safe(19.0, ahead), "a fast one would reach them");
        assert!(!safe(8.0, Vec2::new(-14.0, 8.0)), "where it swings round");
        assert!(safe(8.0, Vec2::new(0.0, -12.0)), "behind it nobody is in danger");
        assert!(!super::safe(Vec2::ZERO, Vec2::Y, 8.0, |q| q.x > 8.0, []), "water beside the road");
    }

    #[test]
    fn a_nudge_is_said_first_and_never_near_somebody_on_foot() {
        let mut n = Nudge::default();
        assert_eq!(n.step(0.0, 2, 12.0, true, true), Push::No, "not at two stars");
        assert_eq!(n.step(0.0, 3, 12.0, true, true), Push::Warn);
        assert_eq!(n.step(2.9, 3, 12.0, true, true), Push::No);
        assert_eq!(n.step(3.0, 3, 12.0, true, false), Push::No, "somebody is in the way");
        assert_eq!(n.step(3.1, 3, 25.0, true, true), Push::No, "too fast");
        assert_eq!(n.step(3.2, 3, 12.0, true, true), Push::Go);
        assert_eq!(n.step(4.0, 3, 12.0, false, true), Push::Go);
        assert_eq!(n.step(4.5, 3, 12.0, true, true), Push::No, "then it hangs back");
        assert_eq!(n.step(8.3, 3, 12.0, true, true), Push::Go);
    }

    #[test]
    fn whoever_was_seen_driving_off_is_looked_for_further_along_that_road() {
        let roads = Roads::parse(&block()).unwrap();
        let on = |far| onward(&roads, Vec2::new(0.0, -98.0), FRAC_PI_2, far).unwrap();
        assert!(on(50.0).distance(Vec2::new(50.0, -98.0)) < 0.5, "{}", on(50.0));
        let round = on(150.0);
        assert!((round.x - 98.0).abs() < 0.5 && (-75.0..-20.0).contains(&round.y), "round the corner: {round}");
        assert!(onward(&roads, Vec2::ZERO, 0.0, 50.0).is_none(), "nobody can tell off the road");
    }

    #[test]
    fn others_wait_at_the_end_of_the_road_the_suspect_will_take() {
        let roads = Roads::parse(&block()).unwrap();
        // Eastwards on the north side: the only way on is round the corner.
        let ahead = posts(&roads, Vec2::new(0.0, -98.0), FRAC_PI_2);
        assert_eq!(ahead.len(), 1, "{ahead:?}");
        assert!(ahead[0].distance(Vec2::new(98.0, 78.0)) < 0.5, "{ahead:?}");
        assert!(posts(&roads, Vec2::new(0.0, 0.0), 0.0).is_empty(), "off the road nobody can tell");
        assert_eq!([1, 4, 7].map(|n| post(n, &ahead)), [None; 3], "every third one follows");
        assert_eq!(post(2, &ahead), Some(ahead[0]));
    }
}
