//! Signal lamps. Each corner pole carries an arm with the head for the traffic that comes from across the junction, a low head
//! for the traffic that stops beside it, and walk signs for the two crossings that end at it.

use crate::{
    art::{Atlas, Sprite},
    mesh::{Paint, Patches, Shape, code, facing, rgb},
    roads::{Roads, right, travel},
    wants::{Junction, Lamp, Signals, Walk},
};
use glam::{Vec2, Vec3};
use oc_city::export::{CURB, City};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    /// Cars of this travel: to -x, +x, -z, +z.
    Cars(usize),
    /// People who walk along x (0) or z (1).
    People(usize),
}
#[derive(Clone, Copy, Debug)]
pub struct Head {
    /// Place in [`Layout::junctions`].
    pub junction: usize,
    /// The middle of its front.
    pub at: Vec3,
    pub yaw: f32,
    pub shows: Shows,
}
/// An arm over the road, for the street name that hangs from it.
#[derive(Clone, Copy, Debug)]
pub struct Mast {
    pub junction: usize,
    pub foot: Vec3,
    /// From the pole towards the middle of the road.
    pub way: Vec2,
    pub reach: f32,
    pub travel: usize,
}
#[derive(Clone, Debug, Default)]
pub struct Layout {
    pub junctions: Vec<String>,
    pub heads: Vec<Head>,
    pub masts: Vec<Mast>,
    pub poles: Vec<Vec3>,
}

const LENS: f32 = 0.30;
const ARM: f32 = 5.35;
/// Lamps are drawn this far.
pub const REACH: f32 = 170.0;

pub fn layout(city: &City, roads: &Roads) -> Layout {
    let mut out = Layout::default();
    for pole in city.tiles.iter().flat_map(|t| &t.signal_poles) {
        let Some(junction) = roads.junctions.iter().find(|j| j.id == pole.intersection) else { continue };
        let index = out.junctions.iter().position(|id| *id == junction.id).unwrap_or_else(|| {
            out.junctions.push(junction.id.clone());
            out.junctions.len() - 1
        });
        let comes: Vec<usize> = roads.arms(junction).iter().map(|a| a.travel()).collect();
        let foot = Vec3::new(pole.x, CURB, pole.z);
        out.poles.push(foot);
        // Which corner this is, seen from the middle.
        let (qx, qz) = (-pole.dx.signum(), -pole.dz.signum());
        let same = qx == qz;
        let mut add = |at: Vec3, way: Vec2, shows: Shows| {
            // A head looks at those who come towards it.
            out.heads.push(Head { junction: index, at, yaw: (-way.x).atan2(-way.y), shows });
        };
        // Traffic that keeps right meets this corner across the junction ...
        let far = if same { Vec2::new(qx, 0.0) } else { Vec2::new(0.0, qz) };
        if comes.contains(&travel(far)) {
            let over = -right(far);
            let half = (Vec2::new(pole.x, pole.z) - junction.at()).dot(-over).abs();
            let reach = (half * 0.62).clamp(2.2, 6.2);
            let end = foot + Vec3::new(over.x, 0.0, over.y) * reach + Vec3::Y * ARM;
            add(end - Vec3::new(far.x, 0.0, far.y) * 0.16, far, Shows::Cars(travel(far)));
            out.masts.push(Mast { junction: index, foot, way: over, reach, travel: travel(far) });
        }
        // ... or stops beside it.
        let near = if same { Vec2::new(0.0, -qz) } else { Vec2::new(-qx, 0.0) };
        if comes.contains(&travel(near)) {
            add(foot + Vec3::new(-near.x * 0.36, 3.0, -near.y * 0.36), near, Shows::Cars(travel(near)));
        }
        // A crossing over the arm that lies on this side ends here.
        for (axis, way, arm) in [(0, Vec2::new(qx, 0.0), Vec2::new(0.0, -qz)), (1, Vec2::new(0.0, qz), Vec2::new(-qx, 0.0))] {
            if comes.contains(&travel(arm)) {
                add(foot + Vec3::new(-way.x * 0.30, 2.35, -way.y * 0.30), way, Shows::People(axis));
            }
        }
    }
    out
}

/// The lamps when no traffic system runs them: 40 seconds, each junction at its own moment.
pub fn cycle(id: &str, seconds: f64) -> Junction {
    let phase = id.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) % 8;
    let axis = |k: f64| {
        let t = (seconds + phase as f64 * 5.0 + k * 20.0) % 40.0;
        let lamp = match t {
            t if t < 16.0 => Lamp::Green,
            t if t < 19.0 => Lamp::Amber,
            _ => Lamp::Red,
        };
        let walk = match t {
            t if t < 7.0 => Walk::Go,
            t if t < 16.0 => Walk::Clear,
            _ => Walk::Stop,
        };
        (lamp, walk)
    };
    let ((x, walk_x), (z, walk_z)) = (axis(0.0), axis(1.0));
    Junction { cars: [x, x, z, z], walk: [walk_x, walk_z] }
}

/// What shines on a head: which place (0 top, 1 middle, 2 bottom), which picture and colour.
type Shine = (usize, Sprite, u32);
const RED: u32 = 0xff3a2a;
const AMBER: u32 = 0xffb52e;
const GREEN: u32 = 0x3dff7a;

pub fn shines(shows: Shows, lamps: &Junction, seconds: f64) -> [Option<Shine>; 2] {
    let blink = seconds.rem_euclid(1.0) < 0.5;
    match shows {
        Shows::Cars(travel) => match lamps.cars[travel] {
            Lamp::Red => [Some((0, Sprite::Lens, RED)), None],
            Lamp::Amber => [Some((1, Sprite::Lens, AMBER)), None],
            Lamp::Green => [Some((2, Sprite::Lens, GREEN)), None],
            Lamp::Left => [Some((0, Sprite::Lens, RED)), Some((2, Sprite::Arrow, GREEN))],
            Lamp::Flash => [blink.then_some((1, Sprite::Lens, AMBER)), None],
        },
        Shows::People(axis) => match lamps.walk[axis] {
            Walk::Stop => [Some((0, Sprite::Hand, 0xff7a30)), None],
            Walk::Go => [Some((0, Sprite::Walker, 0xf2f5e6)), None],
            Walk::Clear => [blink.then_some((0, Sprite::Hand, 0xff7a30)), None],
        },
    }
}

impl Layout {
    /// Poles, arms and dark heads.
    pub fn build(&self, patches: &mut Patches) {
        let steel = Paint::new(0x4a5054, code::LIT);
        let case = Paint::new(0x22262a, code::LIT);
        for foot in &self.poles {
            patches.at(*foot).post(*foot, 0.10, 3.7, steel);
        }
        for m in &self.masts {
            let shape = patches.at(m.foot);
            shape.post(m.foot + Vec3::Y * 3.6, 0.08, ARM - 3.45, steel);
            let way = Vec3::new(m.way.x, 0.0, m.way.y);
            shape.block(m.foot + way * (m.reach / 2.0) + Vec3::Y * ARM, m.way.x.atan2(m.way.y), Vec3::new(0.10, 0.10, m.reach), 63, steel);
        }
        for h in &self.heads {
            let shape = patches.at(h.at);
            let front = facing(h.yaw);
            let size = match h.shows {
                Shows::Cars(_) => Vec3::new(0.42, 1.16, 0.24),
                Shows::People(_) => Vec3::new(0.46, 0.46, 0.20),
            };
            shape.block(h.at - front * size.z / 2.0, h.yaw, size, 63, case);
            if let Shows::Cars(_) = h.shows {
                for (i, dark) in [0x4d1b19, 0x4f3a1b, 0x1a4229].into_iter().enumerate() {
                    shape.board(lens(h, i) + front * 0.012, h.yaw, Vec2::splat(LENS * 0.8), [0.0; 4], Paint::new(dark, code::LIT));
                }
            }
        }
    }

    /// The lamps of every junction now, in the order of [`Layout::junctions`].
    pub fn lamps(&self, signals: &Signals, seconds: f64) -> Vec<Junction> {
        let own = |id: &String| cycle(id, seconds);
        self.junctions.iter().map(|id| if signals.live { signals.junctions.get(id).copied().unwrap_or(own(id)) } else { own(id) }).collect()
    }

    /// Draws what shines, for heads that look at the eye.
    pub fn light(&self, lamps: &[Junction], seconds: f64, night: f32, eye: Vec3, axes: [Vec3; 2], atlas: &Atlas, out: &mut Shape) {
        for h in &self.heads {
            let to = eye - h.at;
            let front = facing(h.yaw);
            let distance = to.length();
            if distance > REACH || to.dot(front) < 0.0 {
                continue;
            }
            let people = matches!(h.shows, Shows::People(_));
            if people && distance > REACH * 0.4 {
                continue;
            }
            for (place, sprite, colour) in shines(h.shows, &lamps[h.junction], seconds).into_iter().flatten() {
                let at = if people { h.at } else { lens(h, place) };
                // A lens is never less than about a pixel and a half.
                let size = if people { 0.38 } else { LENS.max(distance * 0.0055) };
                let paint = Paint { colour: rgb(colour), code: code::GLOW, extra: 127 };
                out.board(at + front * 0.03, h.yaw, Vec2::splat(size), atlas.sprite(sprite), paint);
                if night > 0.2 && !people {
                    let r = 0.55 + distance * 0.004;
                    out.sprite(at + front * 0.10, axes[0] * r, axes[1] * r, atlas.sprite(Sprite::Halo), paint.solid(0.55 * night));
                }
            }
        }
    }

    /// What the wet street shows of the lamps for cars.
    pub fn mirrors(&self, lamps: &[Junction], seconds: f64, eye: Vec3, out: &mut Shape) {
        for h in self.heads.iter().filter(|h| !matches!(h.shows, Shows::People(_))) {
            let (to, front) = (eye - h.at, facing(h.yaw));
            if to.length_squared() > 90.0 * 90.0 || to.dot(front) < 0.0 {
                continue;
            }
            for (place, _, colour) in shines(h.shows, &lamps[h.junction], seconds).into_iter().flatten() {
                let at = lens(h, place);
                out.streak(at.with_y(0.0), front, 0.22, at.y, rgb(colour));
            }
        }
    }
}

fn lens(h: &Head, place: usize) -> Vec3 {
    h.at + Vec3::Y * (0.36 - 0.36 * place as f32)
}
