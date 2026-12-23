//! A car that rolls over: its cross-section as a box with a round-off at the roof, turning about whichever corner is on the ground.
//!
//! The angle goes from 0 on the wheels to a half turn on the roof, positive over its **right** side. Gravity, the blow that
//! started it, the drag of metal over tar and people who push decide what happens; it comes to rest on a face it can lie on.

use glam::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

const G: f32 = 9.81;
/// Metal on tar slows the car by so much of its weight, and this much of it rolls the car on.
pub const SCRAPES: f32 = 0.5;
const ROLLS: f32 = 0.2;
/// What is left of the turning after a corner hits the ground.
const LANDS: f32 = 0.65;
/// Slower than this, radians a second, it stays on the face it just fell on.
const SETTLES: f32 = 0.35;
/// A blow too weak to lift it to this share of the way to its balance is not worth a rocking car.
const STIRS: f32 = 0.45;
/// Leaning further than this it does not drive, and its doors point to the sky or the ground.
const LEANS: f32 = 0.6;

/// How a car lies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lie {
    #[default]
    Wheels,
    Side,
    Roof,
}

/// The cross-section, from the middle of the car on the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hull {
    /// Half width at the tyres' outer edge.
    pub foot: f32,
    /// The widest place: half width and height.
    pub shoulder: Vec2,
    pub roof: Vec2,
    /// Height of the centre of mass.
    pub centre: f32,
}

impl Hull {
    /// From the corners of a mesh. `size` is width with mirrors, height and length; `wheel` the middle of the outermost tyre.
    pub fn of(points: impl Iterator<Item = Vec3> + Clone, size: Vec3, wheel: f32, centre: f32) -> Hull {
        // Without most of the mirrors.
        let wide = size.x * 0.46;
        let half = points.clone().map(|p| p.x.abs()).filter(|x| *x <= wide).fold(wheel, f32::max);
        let high = points.clone().map(|p| p.y).fold(0.0, f32::max).max(centre * 1.5);
        let shoulder = points.clone().filter(|p| (half * 0.93..=wide).contains(&p.x.abs())).map(|p| p.y).fold(centre, f32::max);
        let roof = points.filter(|p| p.y > high * 0.93 && p.x.abs() <= wide).map(|p| p.x.abs()).fold(half * 0.4, f32::max);
        Hull { foot: (wheel + 0.09).min(half), shoulder: Vec2::new(half, shoulder.min(high * 0.98)), roof: Vec2::new(roof, high), centre }
    }

    /// Corners from the centre of mass, in order round the car, starting at the right wheel.
    fn corners(&self) -> [Vec2; 6] {
        let up = |v: Vec2, side: f32| Vec2::new(v.x * side, v.y - self.centre);
        let foot = Vec2::new(self.foot, 0.0);
        [up(foot, -1.0), up(self.shoulder, -1.0), up(self.roof, -1.0), up(self.roof, 1.0), up(self.shoulder, 1.0), up(foot, 1.0)]
    }

    /// The corner on the ground at an angle, and where it is from the centre of mass.
    fn contact(&self, angle: f32) -> (usize, Vec2) {
        let turn = Vec2::from_angle(angle);
        let turned = self.corners().map(|c| turn.rotate(c));
        let lowest = (0..6).min_by(|a, b| turned[*a].y.total_cmp(&turned[*b].y)).unwrap_or(0);
        (lowest, turned[lowest])
    }

    /// Resistance to turning about the centre of mass, over the mass.
    fn spread(&self) -> f32 {
        ((2.0 * self.shoulder.x).powi(2) + self.roof.y.powi(2)) / 12.0
    }

    /// How fast it must turn, standing on its wheels, to fall over.
    pub fn tips_at(&self) -> f32 {
        let far = Vec2::new(self.foot, self.centre);
        (2.0 * G * (far.length() - self.centre) / (self.spread() + far.length_squared())).sqrt()
    }

    /// The angle at which it falls to one side as easily as to the other.
    pub fn balance(&self) -> f32 {
        (self.foot / self.centre).atan()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tip {
    pub angle: f32,
    /// Radians a second.
    pub rate: f32,
    /// People push it back towards its wheels: how fast at least, and for how many seconds more.
    pub heave: (f32, f32),
    /// It is off its wheels, or on the way.
    on: bool,
    /// It lies still on one of its faces.
    rests: bool,
}

impl Tip {
    /// Only for a picture of a car that is off its wheels: it neither falls on nor rests.
    pub fn shown(angle: f32) -> Tip {
        Tip { angle, on: true, ..Tip::default() }
    }
    pub fn on(&self) -> bool {
        self.on
    }
    /// It leans too far to drive.
    pub fn over(&self) -> bool {
        self.on && self.angle.abs() > LEANS
    }
    pub fn moves(&self) -> bool {
        self.on && !self.rests || self.heave.1 > 0.0
    }
    pub fn lie(&self) -> Lie {
        match self.angle.abs() {
            a if !self.on || a <= LEANS => Lie::Wheels,
            a if a < 0.72 * PI => Lie::Side,
            _ => Lie::Roof,
        }
    }

    /// Where the model's origin is from the point on the ground below the centre of mass: x to the left, y up.
    pub fn offset(&self, hull: &Hull) -> Vec2 {
        if !self.on {
            return Vec2::ZERO;
        }
        let height = -hull.contact(self.angle).1.y;
        Vec2::new(self.angle.sin(), -self.angle.cos()) * hull.centre + Vec2::Y * height
    }

    /// Half the width it takes on the ground.
    pub fn half(&self, hull: &Hull) -> f32 {
        let turn = Vec2::from_angle(self.angle);
        hull.corners().iter().map(|c| turn.rotate(*c).x.abs()).fold(0.0, f32::max)
    }

    /// The car's speed to its left changed at once by `change`: tyres and road hold its feet back, the rest goes on.
    pub fn knock(&mut self, hull: &Hull, change: f32) {
        // Bikes have no hull, and a nudge is not worth waking a car that lies.
        if hull.centre <= 0.0 || change.abs() < 1.0 {
            return;
        }
        let (_, at) = hull.contact(self.angle);
        let rate = -change * -at.y / (hull.spread() + at.length_squared());
        if !self.on {
            let needed = hull.tips_at();
            if rate.abs() < needed * STIRS {
                return;
            }
            // Already a hair over the side it falls to, so that the right wheels carry it.
            *self = Tip { on: true, angle: rate.signum() * 1e-3, ..Tip::default() };
        }
        self.rate = (self.rate + rate).clamp(-6.0, 6.0);
        self.rests = false;
    }

    /// Turns it for one small step. `slides` is its speed to the left. Returns how far the middle of the car moves to the left while
    /// it rolls over its corners.
    pub fn step(&mut self, hull: &Hull, slides: f32, dt: f32) -> f32 {
        let pushed = self.heave.1 > 0.0;
        self.heave.1 = (self.heave.1 - dt).max(0.0);
        if !self.on || self.rests && !pushed {
            return 0.0;
        }
        self.rests = false;
        let (corner, at) = hull.contact(self.angle);
        // From the corner on the ground to the centre of mass.
        let arm = -at;
        let inertia = hull.spread() + arm.length_squared();
        let mut pull = -arm.x;
        if self.over() && slides.abs() > 1.0 {
            pull -= ROLLS * slides.signum() * arm.y;
        }
        self.rate += G * pull / inertia * dt;
        let back = -self.angle.signum();
        if pushed && self.rate * back < self.heave.0 {
            self.rate = back * self.heave.0;
        }
        let moved = -self.rate * arm.y * dt;
        self.angle += self.rate * dt;
        let (next, to) = hull.contact(self.angle);
        if next != corner {
            self.land(hull, (corner, next), arm, -to, pushed);
        }
        self.angle = (self.angle + PI).rem_euclid(TAU) - PI;
        moved
    }

    /// The next corner reaches the ground: a jolt, and perhaps the end.
    fn land(&mut self, hull: &Hull, (last, next): (usize, usize), arm: Vec2, new: Vec2, pushed: bool) {
        let kept = (hull.spread() + arm.dot(new)) / (hull.spread() + new.length_squared());
        self.rate *= kept.clamp(0.0, 1.0) * LANDS;
        let steady = arm.x * new.x < 0.0;
        let wheels = last + next == 5 && last * next == 0;
        if !steady || self.rate.abs() > SETTLES || pushed && !wheels {
            return;
        }
        if wheels {
            *self = Tip::default();
            return;
        }
        // Flat on the face between the two corners.
        let c = hull.corners();
        let edge = c[next] - c[last];
        let level = -edge.y.atan2(edge.x);
        let nearest = [level, level + PI, level - PI, level + TAU, level - TAU];
        let near = nearest.into_iter().min_by(|a, b| (a - self.angle).abs().total_cmp(&(b - self.angle).abs()));
        (self.angle, self.rate, self.rests) = (near.unwrap_or(self.angle), 0.0, true);
    }
}

/// Where the feet of somebody inside go, from the middle of the car on the ground, so that they stay within the metal.
pub fn inside(seat: Vec3, lie: Lie) -> Vec3 {
    match lie {
        Lie::Wheels => seat,
        _ => Vec3::new(0.0, 0.06, seat.z),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 120.0;
    fn saloon() -> Hull {
        Hull { foot: 0.92, shoulder: Vec2::new(0.95, 0.8), roof: Vec2::new(0.58, 1.45), centre: 0.55 }
    }
    fn truck() -> Hull {
        Hull { foot: 1.05, shoulder: Vec2::new(1.13, 3.2), roof: Vec2::new(1.1, 3.35), centre: 1.2 }
    }
    fn run(t: &mut Tip, hull: &Hull, seconds: f32) -> f32 {
        (0..(seconds / DT) as usize).map(|_| t.step(hull, 0.0, DT)).sum()
    }

    #[test]
    fn a_push_rocks_the_car_and_a_blow_lays_it_on_the_far_side() {
        let hull = saloon();
        let mut calm = Tip::default();
        calm.knock(&hull, 2.0);
        assert!(!calm.on(), "a bump does nothing");
        let mut rocks = Tip::default();
        rocks.knock(&hull, 5.5);
        assert!(rocks.on());
        run(&mut rocks, &hull, 4.0);
        assert!(!rocks.on() && !rocks.moves(), "back on its wheels: {rocks:?}");
        for hull in [saloon(), truck()] {
            // Hit from the right: it is thrown to the left and rolls over its left side.
            let mut over = Tip::default();
            over.knock(&hull, 11.0);
            let moved = run(&mut over, &hull, 6.0);
            assert!(over.over() && !over.moves() && over.angle < 0.0 && moved > 0.5, "{over:?} {moved}");
            assert_eq!(over.lie(), Lie::Side);
        }
    }

    #[test]
    fn it_always_comes_to_rest_with_its_lowest_corner_on_the_ground() {
        for hull in [saloon(), truck()] {
            for k in -12..=12 {
                let mut t = Tip::default();
                t.knock(&hull, k as f32 * 2.0);
                run(&mut t, &hull, 12.0);
                assert!(!t.moves(), "{k}: {t:?}");
                let o = t.offset(&hull);
                let turn = Vec2::from_angle(t.angle);
                let low = hull.corners().map(|c| (turn.rotate(c + Vec2::Y * hull.centre) + o).y).into_iter().fold(f32::MAX, f32::min);
                assert!(low.abs() < 1e-3, "{k}: {low}");
                assert!((turn.rotate(Vec2::Y * hull.centre) + o).x.abs() < 1e-4, "the weight stays over the place");
            }
        }
    }

    #[test]
    fn people_push_it_back_on_its_wheels_from_the_side_and_from_the_roof() {
        let hull = saloon();
        let mut side = Tip::default();
        side.knock(&hull, 11.0);
        run(&mut side, &hull, 6.0);
        let mut roof = Tip { angle: PI - 0.01, rate: 0.0, on: true, ..Tip::default() };
        run(&mut roof, &hull, 6.0);
        assert_eq!((side.lie(), roof.lie(), roof.moves()), (Lie::Side, Lie::Roof, false));
        for (t, most) in [(&mut side, 8.0), (&mut roof, 16.0)] {
            let mut seconds = 0.0;
            while t.on() && seconds < 30.0 {
                t.heave = (0.18, 0.1);
                t.step(&hull, 0.0, DT);
                seconds += DT;
            }
            assert!(!t.on() && seconds > 1.5 && seconds < most, "{seconds} s, {t:?}");
        }
        // Letting go too early gives it back to the ground.
        let mut t = Tip::default();
        t.knock(&hull, 11.0);
        run(&mut t, &hull, 6.0);
        let lay = t.angle;
        t.heave = (0.18, 1.0);
        run(&mut t, &hull, 5.0);
        assert!((t.angle - lay).abs() < 0.05 && !t.moves(), "{t:?}");
    }

    #[test]
    fn sliding_on_its_side_it_may_roll_on_over_the_roof() {
        let hull = saloon();
        let mut t = Tip::default();
        t.knock(&hull, 14.0);
        let (mut speed, mut most) = (14.0f32, 0.0f32);
        for _ in 0..1200 {
            t.step(&hull, speed, DT);
            speed = (speed - SCRAPES * G * DT).max(0.0);
            most = most.max(t.angle.abs());
        }
        assert!(!t.moves() && most > 2.0, "{t:?} {most}");
    }

    #[test]
    fn a_hull_is_read_from_a_mesh() {
        let p = |x: f32, y: f32| Vec3::new(x, y, 0.0);
        // Body, roof, and a mirror that does not count.
        let mesh = [p(0.88, 0.3), p(-0.9, 0.8), p(0.55, 1.4), p(-0.5, 1.42), p(1.02, 1.0)];
        let hull = Hull::of(mesh.into_iter(), Vec3::new(2.0, 1.42, 4.0), 0.76, 0.53);
        assert!((hull.foot - 0.85).abs() < 1e-3 && hull.shoulder == Vec2::new(0.9, 0.8) && hull.roof == Vec2::new(0.55, 1.42), "{hull:?}");
    }
}
