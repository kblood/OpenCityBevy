//! Where the camera stands. Each shot has a place it would like best, and tries others until nothing is between it and the car.

use crate::moment::{Kind, Moment};
use glam::{Quat, Vec3};

/// The camera looks at this height over the road.
pub const UP: f32 = 0.7;
/// Nearer than this the car would run into the camera.
const CLOSE: f32 = 2.6;
/// So often within a shot it is tried whether the car can be seen, and so often it must be, or the camera follows behind instead.
const LOOKS: usize = 5;
const ENOUGH: usize = 3;
/// Behind the car there is always room: it has just come from there.
const CHASE: [f32; 2] = [6.5, 2.4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stand {
    /// It stays where it is and turns with the car.
    Fixed(Vec3),
    /// It goes along, so far from the car.
    Beside(Vec3),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    /// Seconds of the game's clock.
    pub from: f64,
    pub to: f64,
    /// Below 1 is slow motion.
    pub speed: f32,
    pub stand: Stand,
}
impl Shot {
    pub fn eye(&self, car: Vec3) -> Vec3 {
        match self.stand {
            Stand::Fixed(at) => at,
            Stand::Beside(off) => car + off,
        }
    }
    /// How long it is on the screen.
    pub fn seconds(&self) -> f64 {
        (self.to - self.from) / self.speed as f64
    }
}

/// What is asked of the world.
pub struct Scene<'a> {
    /// Where the car was.
    pub path: &'a dyn Fn(f64) -> Vec3,
    /// Nothing is between the first, where a camera would be, and the second.
    pub clear: &'a dyn Fn(Vec3, Vec3) -> bool,
    /// The ground below a place.
    pub floor: &'a dyn Fn(Vec3) -> f32,
}

/// What a shot would like.
struct Wish {
    from: f64,
    to: f64,
    speed: f32,
    /// Where the car is then, the camera stands. `None`: it goes along.
    by: Option<f64>,
    /// Then the car moves in the direction that the angle counts from: 0 is before it, 90 at its side, 180 behind.
    way: f64,
    angle: f32,
    far: f32,
    high: f32,
}

fn wishes(m: &Moment) -> [Wish; 3] {
    match m.kind {
        // It comes past the roadside, then the hit from near, then all of it from above.
        Kind::Crash => [
            Wish { from: m.at - 2.2, to: m.at + 0.35, speed: 0.65, by: Some(m.at), way: m.at, angle: 105.0, far: 9.0, high: 1.3 },
            Wish { from: m.at - 0.3, to: m.at + 0.9, speed: 0.25, by: Some(m.at), way: m.at, angle: 70.0, far: 6.0, high: 0.9 },
            Wish { from: m.at - 0.7, to: m.until, speed: 0.5, by: Some(m.at), way: m.at, angle: 155.0, far: 12.0, high: 6.0 },
        ],
        // The take-off, along with it through the air, and the landing.
        Kind::Jump => [
            Wish { from: m.begun - 1.3, to: m.begun + 0.4, speed: 0.7, by: Some(m.begun), way: m.begun, angle: 40.0, far: 10.0, high: 1.0 },
            Wish {
                from: m.begun + 0.1,
                to: (m.at - 0.1).min(m.begun + 2.5),
                speed: 0.4,
                by: None,
                way: m.begun,
                angle: 80.0,
                far: 7.0,
                high: 0.6,
            },
            Wish { from: m.at - 0.8, to: m.at + 1.1, speed: 0.35, by: Some(m.at), way: m.at, angle: 50.0, far: 9.0, high: 1.1 },
        ],
    }
}

/// The shots of a moment, of which the tape has everything from `first` on.
pub fn plan(m: &Moment, first: f64, scene: &Scene) -> Vec<Shot> {
    let mut side = 1.0;
    let mut shots = Vec::with_capacity(3);
    for mut wish in wishes(m) {
        (wish.from, wish.to) = (wish.from.max(m.from).max(first), wish.to.min(m.until));
        if wish.to - wish.from < 0.15 {
            continue;
        }
        let stand;
        (stand, side) = stand_for(&wish, side, scene);
        shots.push(Shot { from: wish.from, to: wish.to, speed: wish.speed, stand });
    }
    shots
}

/// The first place from which the car is in sight all the time, on the same side of the road as the last one if there is one.
fn stand_for(wish: &Wish, side: f32, scene: &Scene) -> (Stand, f32) {
    let way = (scene.path)(wish.way) - (scene.path)(wish.way - 0.5);
    let way = Vec3::new(way.x, 0.0, way.z).normalize_or(Vec3::Z);
    let times: [f64; LOOKS] = std::array::from_fn(|k| wish.from + (wish.to - wish.from) * k as f64 / (LOOKS - 1) as f64);
    let path = times.map(scene.path);
    let by = wish.by.map(scene.path);
    let mut best = (ENOUGH - 1, Stand::Beside(way * -CHASE[0] + Vec3::Y * CHASE[1]), side);
    for far in [1.0, 0.7, 1.4] {
        for high in [1.0, 2.5] {
            for turn in [0.0, 25.0, -25.0, 50.0] {
                for side in [side, -side] {
                    let angle = ((wish.angle + turn).min(180.0) * side).to_radians();
                    let off = Quat::from_rotation_y(angle) * way * wish.far * far + Vec3::Y * wish.high * high;
                    let stand = match by {
                        Some(by) => {
                            let at = by + off;
                            Stand::Fixed(at.with_y(at.y.max((scene.floor)(at) + 0.4)))
                        }
                        None => Stand::Beside(off),
                    };
                    let sees = |car: &&Vec3| {
                        let eye = match stand {
                            Stand::Fixed(at) => at,
                            Stand::Beside(off) => **car + off,
                        };
                        eye.distance(**car) > CLOSE && (scene.clear)(eye, **car + Vec3::Y * UP)
                    };
                    let seen = path.iter().filter(sees).count();
                    if seen > best.0 {
                        best = (seen, stand, side);
                    }
                    if seen == LOOKS {
                        return (best.1, best.2);
                    }
                }
            }
        }
    }
    (best.1, best.2)
}

/// How wide the lens is, so that a car is about as large whether it is near or far. Radians.
pub fn lens(far: f32) -> f32 {
    (2.0 * (2.75 / far.max(0.1)).atan()).clamp(0.35, 0.95)
}

/// The shots one after another.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reel {
    shots: Vec<Shot>,
    shot: usize,
    when: Option<f64>,
}

/// What is to be seen now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub shot: Shot,
    pub number: usize,
    pub when: f64,
    /// So much of the game's time has passed since the last one.
    pub dt: f32,
}

impl Reel {
    pub fn new(shots: Vec<Shot>) -> Reel {
        Reel { shots, ..Default::default() }
    }
    /// `real` seconds later. `None` at the end.
    pub fn step(&mut self, real: f32) -> Option<Frame> {
        let mut shot = *self.shots.get(self.shot)?;
        let when = match self.when {
            None => shot.from,
            Some(when) => {
                let when = when + (real * shot.speed) as f64;
                if when <= shot.to {
                    when
                } else {
                    self.shot += 1;
                    shot = *self.shots.get(self.shot)?;
                    shot.from
                }
            }
        };
        self.when = Some(when);
        Some(Frame { shot, number: self.shot, when, dt: real * shot.speed })
    }
}
