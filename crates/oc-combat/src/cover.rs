//! Taking cover: find a wall or a car, stay against it, move along it, look out over the top or round the edge, fire blind.
//! Numbers from our own GameSystems cover package. The walls are found by casting rays, so everything solid works.

use glam::{Vec2, Vec3};

/// How far a ray flies, or `max` when it meets nothing.
pub type Cast<'a> = &'a dyn Fn(Vec3, Vec3, f32) -> f32;

/// The middle of the body from the wall.
const OFFSET: f32 = 0.42;
const FIND: f32 = 2.0;
/// Widest angle between the wish and the way to the wall (cosine).
const CONE: f32 = std::f32::consts::FRAC_1_SQRT_2;
const SNAP_SPEED: f32 = 6.5;
const LOW_SPEED: f32 = 1.8;
const HIGH_SPEED: f32 = 2.2;
/// Stay this far inside an open edge, and this far from a wall in the corner.
const EDGE_STOP: f32 = 0.1;
const CORNER_STOP: f32 = 0.34 + 0.25;
/// An edge this near can be leaned out of; the body goes this far past it.
const LEAN_FROM: f32 = 1.2;
const LEAN: f32 = 0.42;
/// Walls lower than this are no cover; higher than the second one they cannot be shot over.
const LOWEST: f32 = 0.84;
const LOW_MOST: f32 = 1.36;
pub const LOW_HEAD: f32 = 0.92;

#[derive(Clone, Copy, Debug)]
pub struct Wall {
    /// Flat unit vector away from it.
    pub normal: Vec2,
    pub gap: f32,
    /// Too high to shoot over.
    pub tall: bool,
}
impl Wall {
    fn along(&self) -> Vec2 {
        Vec2::new(self.normal.y, -self.normal.x)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Peek {
    Over,
    /// Round the edge: 1 to the left of somebody with their back to the wall, -1 to the right. And how far off it is.
    Side(f32, f32),
}

/// What the player wants.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wish {
    /// World direction, length 0 to 1.
    pub step: Vec2,
    pub look: Vec2,
    pub aim: bool,
    pub fire: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fire {
    No,
    Aimed,
    Blind,
}

/// What the body does about it.
#[derive(Clone, Copy, Debug)]
pub struct Stance {
    pub velocity: Vec2,
    pub face: f32,
    /// Crouched with the head at this height.
    pub low: Option<f32>,
    pub fire: Fire,
    /// The gun is held out here when firing blind.
    pub muzzle: Option<Vec3>,
    /// The share of a hit from the covered side that still counts.
    pub shield: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Cover {
    pub wall: Wall,
    /// Where the body is, or comes back to after looking out.
    home: Vec3,
    entering: Option<f64>,
    /// The way they moved last along the wall.
    side: f32,
    pub peek: Option<Peek>,
    /// How far out, 0 to 1.
    pub out: f32,
    aimed: bool,
    blind_until: f64,
    pulled: f32,
    pushed: f32,
    round: Option<Corner>,
}

/// On the way round a corner to the next face.
#[derive(Clone, Copy, Debug)]
struct Corner {
    since: f64,
    /// Out past the edge, then along the new face.
    points: [Vec3; 2],
    passed: bool,
    wall: Wall,
}

fn up(v: Vec2) -> Vec3 {
    Vec3::new(v.x, 0.0, v.y)
}

/// The wall in the direction `into`, seen from `feet`.
fn probe(cast: Cast, feet: Vec3, into: Vec2, max: f32) -> Option<Wall> {
    let at = |height: f32, aside: Vec2| cast(feet + up(aside) + Vec3::Y * height, up(into), max);
    let gap = at(0.7, Vec2::ZERO);
    // Something at this height, no more than `behind` further back.
    let goes_up = |height: f32, behind: f32| at(height, Vec2::ZERO) < max.min(gap + behind);
    if gap >= max || !goes_up(LOWEST, 0.35) {
        return None;
    }
    let side = into.perp();
    let (a, b) = (at(0.7, side * -0.08), at(0.7, side * 0.08));
    let normal = if (a - b).abs() < 0.3 && a < max && b < max { (side * 0.16 + into * (b - a)).perp().normalize_or(-into) } else { -into };
    let normal = if normal.dot(into) > 0.0 { -normal } else { normal };
    Some(Wall { normal, gap: gap * -normal.dot(into), tall: goes_up(LOW_MOST, 0.5) })
}

/// The best wall within reach, roughly in the direction `wish`.
pub fn find(cast: Cast, feet: Vec3, wish: Vec2) -> Option<Wall> {
    let wish = wish.try_normalize()?;
    let mut best: Option<(f32, Wall)> = None;
    for i in -3i8..=3 {
        let into = Vec2::from_angle(f32::from(i) * 0.26).rotate(wish);
        if into.dot(wish) < CONE {
            continue;
        }
        if let Some(wall) = probe(cast, feet, into, FIND)
            && wall.normal.dot(wish) < -0.3
        {
            let cost = wall.gap + 1.0 + wall.normal.dot(wish);
            if best.is_none_or(|(c, _)| cost < c) {
                best = Some((cost, wall));
            }
        }
    }
    best.map(|(_, wall)| wall)
}

/// How far along the wall goes on, up to 1.6 m.
fn edge(cast: Cast, home: Vec3, wall: &Wall, side: f32) -> Option<f32> {
    (1..=16).map(|i| i as f32 * 0.1).find(|s| {
        let from = home + up(wall.along() * side * *s) + Vec3::Y * 0.7;
        cast(from, up(-wall.normal), wall.gap + 0.45) >= wall.gap + 0.45
    })
}

fn yaw_of(v: Vec2) -> f32 {
    v.x.atan2(v.y)
}

impl Cover {
    /// The way along the wall they look out, or went last.
    pub fn towards(&self) -> Vec2 {
        self.wall.along() * self.side
    }

    pub fn enter(wall: Wall, feet: Vec3, now: f64) -> Self {
        Cover {
            wall,
            home: feet,
            entering: Some(now),
            side: 1.0,
            peek: None,
            out: 0.0,
            aimed: false,
            blind_until: 0.0,
            pulled: 0.0,
            pushed: 0.0,
            round: None,
        }
    }

    /// One frame. `None` when they left it, or the wall did.
    pub fn step(&mut self, cast: Cast, feet: Vec3, wish: Wish, now: f64, dt: f32) -> Option<Stance> {
        if let Some(corner) = &mut self.round {
            let to = |p: Vec3| Vec2::new(p.x - feet.x, p.z - feet.z);
            corner.passed |= to(corner.points[0]).length() < 0.15;
            let way = to(corner.points[usize::from(corner.passed)]);
            if now - corner.since > 1.5 {
                return None;
            }
            if corner.passed && way.length() < 0.2 {
                (self.wall, self.entering, self.round) = (corner.wall, Some(now), None);
                // The stick still points the old way, which is off the new face: give them time to let go of it.
                self.pulled = -1.0;
            } else {
                return Some(Stance { velocity: (way * 10.0).clamp_length_max(3.0), ..self.hidden() });
            }
        }
        if self.peek.is_none() {
            self.home = feet;
        }
        let reach = if self.entering.is_some() { FIND + 0.3 } else { 1.0 };
        self.wall = probe(cast, self.home, -self.wall.normal, reach)?;
        let normal = self.wall.normal;

        let off = self.wall.gap - OFFSET;
        if let Some(since) = self.entering {
            if off.abs() < 0.1 {
                self.entering = None;
            } else if now - since > 1.0 {
                return None;
            }
            return Some(Stance { velocity: -normal * (off * 12.0).clamp(-SNAP_SPEED, SNAP_SPEED), ..self.hidden() });
        }

        self.pulled = if wish.step.dot(normal) > 0.6 { self.pulled + dt } else { 0.0 };
        if self.pulled > 0.2 {
            return None;
        }

        if wish.fire {
            self.blind_until = now + 0.6;
        }
        let wants = wish.aim || now < self.blind_until;
        if wants && wish.look.dot(normal) > 0.3 {
            // Somebody behind them: turn round, the wall does not matter.
            self.back(feet, dt);
            return Some(Stance {
                velocity: self.homeward(feet),
                face: yaw_of(wish.look),
                low: None,
                fire: Fire::Aimed,
                muzzle: None,
                shield: 1.0,
            });
        }
        if wants && self.peek.is_none() {
            self.peek = self.way_out(cast);
        }
        if wants && self.peek.is_some() {
            self.aimed = wish.aim;
            self.out = (self.out + dt / 0.15).min(1.0);
        } else {
            self.back(feet, dt);
        }
        if let Some(peek) = self.peek {
            return Some(self.looking_out(peek, feet, wish));
        }
        Some(self.slide_along(cast, wish, now, dt))
    }

    fn hidden(&self) -> Stance {
        Stance {
            velocity: Vec2::ZERO,
            face: yaw_of(self.wall.along() * self.side),
            low: (!self.wall.tall).then_some(LOW_HEAD),
            fire: Fire::No,
            muzzle: None,
            shield: 0.15,
        }
    }

    fn back(&mut self, feet: Vec3, dt: f32) {
        self.out = (self.out - dt / 0.12).max(0.0);
        if self.out == 0.0 && (self.home - feet).with_y(0.0).length() < 0.15 {
            self.peek = None;
        }
    }

    fn homeward(&self, feet: Vec3) -> Vec2 {
        let to = self.home - feet;
        (Vec2::new(to.x, to.z) * 10.0).clamp_length_max(3.0)
    }

    /// Over a low wall, or round the nearer edge; the side they moved to last wins when it is close.
    fn way_out(&mut self, cast: Cast) -> Option<Peek> {
        if !self.wall.tall {
            return Some(Peek::Over);
        }
        let near = |side: f32| edge(cast, self.home, &self.wall, side).filter(|s| *s <= LEAN_FROM).map(|s| (side, s));
        let (a, b) = (near(self.side), near(-self.side));
        let (side, s) = match (a, b) {
            (Some(a), Some(b)) => {
                if b.1 + 0.4 < a.1 {
                    b
                } else {
                    a
                }
            }
            (a, b) => a.or(b)?,
        };
        self.side = side;
        Some(Peek::Side(side, s))
    }

    fn looking_out(&self, peek: Peek, feet: Vec3, wish: Wish) -> Stance {
        let ready = self.out >= 0.9;
        let into = -self.wall.normal;
        let hidden = self.hidden();
        if self.aimed {
            let to = match peek {
                Peek::Over => self.home,
                Peek::Side(side, s) => self.home + up(self.wall.along() * side * (s + LEAN)),
            };
            let goal = self.home.lerp(to, if self.out >= 1.0 { 1.0 } else { self.out });
            let to_goal = Vec2::new(goal.x - feet.x, goal.z - feet.z);
            let there = to_goal.length() < 0.15;
            return Stance {
                velocity: (to_goal * 10.0).clamp_length_max(4.5),
                face: yaw_of(wish.look),
                low: None,
                fire: if ready && there { Fire::Aimed } else { Fire::No },
                muzzle: None,
                shield: if peek == Peek::Over { 0.6 } else { 0.5 },
            };
        }
        let muzzle = match peek {
            Peek::Over => self.home + up(into * 0.35) + Vec3::Y * 1.45,
            Peek::Side(side, s) => self.home + up(self.wall.along() * side * (s + 0.15)) + Vec3::Y * 1.25,
        };
        Stance {
            velocity: self.homeward(feet),
            face: yaw_of(into),
            fire: if ready { Fire::Blind } else { Fire::No },
            muzzle: Some(muzzle),
            ..hidden
        }
    }

    fn slide_along(&mut self, cast: Cast, wish: Wish, now: f64, dt: f32) -> Stance {
        let normal = self.wall.normal;
        let hold = -normal * ((self.wall.gap - OFFSET) * 8.0).clamp(-2.0, 2.0);
        let along = wish.step.dot(self.wall.along());
        if along.abs() < 0.25 {
            self.pushed = 0.0;
            return Stance { velocity: hold, ..self.hidden() };
        }
        self.side = along.signum();
        let way = self.wall.along() * self.side;
        let blocked = cast(self.home + Vec3::Y * 0.5, up(way), CORNER_STOP) < CORNER_STOP;
        let end = edge(cast, self.home, &self.wall, self.side).filter(|s| *s <= EDGE_STOP + 0.1);
        let speed = if self.wall.tall { HIGH_SPEED } else { LOW_SPEED };
        if let Some(s) = end.filter(|_| !blocked) {
            // Held against the edge: round the corner to the next face.
            self.pushed += dt;
            if self.pushed > 0.3 {
                self.pushed = 0.0;
                let past = self.home + up(way * (s + OFFSET));
                let there = past - up(normal * (self.wall.gap + 0.3));
                if let Some(wall) = probe(cast, there, -way, 1.0) {
                    self.round = Some(Corner { since: now, points: [past, there], passed: false, wall });
                }
            }
        } else {
            self.pushed = 0.0;
        }
        let along = if blocked || end.is_some() { Vec2::ZERO } else { way * speed * along.abs().min(1.0) };
        Stance { velocity: hold + along, ..self.hidden() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_city::collide::{Kind, Obb, World};

    /// A wall from x -2 to 2 whose near face is at z = 1.
    fn wall(height: f32) -> World {
        World::from_boxes(vec![Obb::new(Vec3::new(0.0, height / 2.0, 2.0), Vec3::new(4.0, height, 2.0), 0.0, 0.0, Kind::Solid)])
    }
    struct Hider<'a> {
        world: &'a World,
        cover: Cover,
        feet: Vec3,
        now: f64,
        last: Stance,
    }
    impl<'a> Hider<'a> {
        fn new(world: &'a World, feet: Vec3) -> Option<Self> {
            let cast = |from: Vec3, way: Vec3, max: f32| world.sweep(from, way, max, 0.0);
            let cover = Cover::enter(find(&cast, feet, Vec2::Y)?, feet, 0.0);
            let last = cover.hidden();
            let mut hider = Hider { world, cover, feet, now: 0.0, last };
            hider.go(Wish::default(), 0.6).then_some(hider)
        }
        /// False when the cover is left.
        fn go(&mut self, wish: Wish, seconds: f32) -> bool {
            let cast = |from: Vec3, way: Vec3, max: f32| self.world.sweep(from, way, max, 0.0);
            for _ in 0..(seconds * 50.0) as u32 {
                self.now += 0.02;
                let Some(stance) = self.cover.step(&cast, self.feet, wish, self.now, 0.02) else { return false };
                let to = Vec2::new(self.feet.x, self.feet.z) + stance.velocity * 0.02;
                let (to, _) = self.world.slide(to, 0.34, 0.35, 1.76);
                self.feet = up(to);
                self.last = stance;
            }
            true
        }
    }
    const LOOK: Vec2 = Vec2::Y;

    #[test]
    fn a_low_wall_is_looked_over_and_shot_over() {
        let world = wall(1.05);
        let mut h = Hider::new(&world, Vec3::new(0.3, 0.0, -0.6)).unwrap();
        assert!((h.feet.z - (1.0 - OFFSET)).abs() < 0.11, "against the wall: {}", h.feet);
        assert_eq!((h.last.low, h.last.fire), (Some(LOW_HEAD), Fire::No));
        assert!(h.go(Wish { look: LOOK, aim: true, ..Wish::default() }, 0.4));
        assert_eq!((h.last.low, h.last.fire, h.cover.peek), (None, Fire::Aimed, Some(Peek::Over)));
        assert!(h.go(Wish::default(), 0.4) && h.cover.peek.is_none() && h.last.low.is_some());
        // Blind: the head stays down and the gun goes over the top.
        assert!(h.go(Wish { look: LOOK, fire: true, ..Wish::default() }, 0.3));
        assert_eq!((h.last.low, h.last.fire), (Some(LOW_HEAD), Fire::Blind));
        let muzzle = h.last.muzzle.unwrap();
        assert_eq!(world.sweep(muzzle, Vec3::Z, 20.0, 0.0), 20.0, "nothing in the way of the blind shot");
    }

    #[test]
    fn a_high_wall_is_only_left_at_its_edge() {
        let world = wall(3.0);
        let mut h = Hider::new(&world, Vec3::new(0.0, 0.0, 0.0)).unwrap();
        let aim = Wish { look: LOOK, aim: true, ..Wish::default() };
        assert!(h.go(aim, 0.5));
        assert_eq!((h.cover.peek, h.last.fire), (None, Fire::No), "no edge near enough");
        assert!(h.go(Wish { step: Vec2::X, ..Wish::default() }, 0.9));
        let hidden = h.feet;
        assert!(hidden.x > 1.0 && hidden.x < 2.0);
        assert!(h.go(aim, 0.6));
        assert_eq!(h.last.fire, Fire::Aimed);
        assert!(h.feet.x > 2.2 && world.sweep(h.feet + Vec3::Y * 1.4, Vec3::Z, 20.0, 0.0) == 20.0, "{}", h.feet);
        assert!(h.go(Wish::default(), 0.6) && (h.feet - hidden).length() < 0.2, "back behind the wall");
    }

    #[test]
    fn it_stops_at_the_edge_goes_round_and_lets_go() {
        let world = wall(3.0);
        let mut h = Hider::new(&world, Vec3::new(1.2, 0.0, 0.0)).unwrap();
        assert!(h.go(Wish { step: Vec2::X, ..Wish::default() }, 0.45));
        assert!(h.feet.x < 2.0 && h.cover.wall.normal.dot(Vec2::NEG_Y) > 0.99);
        assert!(h.go(Wish { step: Vec2::X, ..Wish::default() }, 1.5));
        assert!(h.cover.wall.normal.dot(Vec2::X) > 0.99, "round on the next face: {:?}", h.cover);
        assert!((h.feet.x - 2.0 - OFFSET).abs() < 0.12 && h.feet.z > 1.0, "{}", h.feet);
        assert!(h.go(Wish::default(), 0.1));
        assert!(!h.go(Wish { step: Vec2::X, ..Wish::default() }, 0.4), "pulling away lets go");
    }

    #[test]
    fn a_kerb_or_open_ground_is_no_cover() {
        let from = Vec3::ZERO;
        for (world, wish) in [(wall(0.6), Vec2::Y), (World::default(), Vec2::Y), (wall(3.0), Vec2::NEG_Y)] {
            let cast = |from: Vec3, way: Vec3, max: f32| world.sweep(from, way, max, 0.0);
            assert!(find(&cast, from, wish).is_none());
        }
    }
}
