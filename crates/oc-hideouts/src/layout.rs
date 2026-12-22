//! The hideouts as data: `assets/hideouts/hideouts.json`, in metres around each place's own middle, turned into boxes and places in
//! the city. Heights count from the floor of the place.

use crate::{
    build::Block,
    groups::{GROUPS, Group},
    sense::clear,
};
use glam::{Vec2, Vec3};
use oc_city::collide::World;
use serde::Deserialize;
use std::sync::LazyLock;

pub static LAYOUTS: LazyLock<Vec<Layout>> =
    LazyLock::new(|| read(include_str!("../../../assets/hideouts/hideouts.json")).expect("hideouts.json"));

#[derive(Clone, Debug)]
pub struct Layout {
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static Group,
    /// The middle, on its floor.
    pub at: Vec3,
    pub half: Vec2,
    /// The heights of its floors: its own, and those of the upper ones that belong to it.
    pub floors: Vec<f32>,
    /// Where anybody may be, such as the front of a lobby.
    pub open: Vec<(Vec3, Vec3)>,
    pub lifts: Vec<Lift>,
    pub blocks: Vec<Block>,
    pub bulbs: Vec<Bulb>,
    /// Where one stands to switch off all lamps.
    pub fuse: Vec3,
    /// What howls while the alarm runs: over the fuse box, and where that is out of hearing.
    pub horns: Vec<Vec3>,
    /// Just outside each way in.
    pub ways: Vec<(&'static str, Vec3)>,
    /// The middle of the best guarded room, near the safe and the boss.
    pub heart: Vec3,
    pub safe: Vec3,
    pub safe_yaw: f32,
    pub shelves: Vec<Vec3>,
    /// Places with a name that a story can ask for.
    pub marks: Vec<(&'static str, Vec3)>,
    /// Where something may land, and how far around nobody of theirs stands or walks: the largest rotor and a little more.
    pub pads: Vec<(Vec3, f32)>,
    pub loot: Vec<Loot>,
    /// Where a stolen car stands whose key lies here.
    pub key_car: Option<(Vec3, f32)>,
    pub guards: Vec<Post>,
    /// The way of the car with reinforcements; empty where no car can go.
    pub drive: Vec<Vec2>,
}

/// Two doors; who goes in at one comes out at the other. For the player, and for those who come to help.
#[derive(Clone, Copy, Debug)]
pub struct Lift {
    /// What is there, where one stands, and the way one looks when coming out.
    pub ends: [(&'static str, Vec3, f32); 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bulb {
    pub at: Vec3,
    pub reach: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum What {
    Safe,
    Cash,
    /// A box to carry to a buyer.
    Goods,
    /// `name` is a weapon.
    Arms,
    /// `name` is a car, which stands in the yard.
    Key,
    /// `name` is a boat, which lies at the quay.
    Boat,
}
#[derive(Clone, Copy, Debug)]
pub struct Loot {
    pub id: &'static str,
    pub what: What,
    pub at: Vec3,
    pub worth: i64,
    pub name: &'static str,
}

/// What a guard does at a stop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Doing {
    #[default]
    Stand,
    Sit,
    Talk,
    Phone,
    Work,
}
#[derive(Clone, Copy, Debug)]
pub struct Stop {
    pub at: Vec3,
    pub yaw: f32,
    pub seconds: f32,
    pub doing: Doing,
}
/// A guard's day: one stop after the other, round and round.
#[derive(Clone, Debug)]
pub struct Post {
    pub weapon: &'static str,
    pub boss: bool,
    /// Only there when the place was robbed this many times lately.
    pub extra: u8,
    pub stops: Vec<Stop>,
}

impl Layout {
    pub fn find(id: &str) -> Option<usize> {
        LAYOUTS.iter().position(|l| l.id == id)
    }
    pub fn radius(&self) -> f32 {
        self.half.length()
    }
    /// Within the fence, or `margin` metres outside it. A place on a roof does not reach down to the street. Where anybody may be
    /// is neither inside nor right before the fence.
    pub fn holds(&self, p: Vec3, margin: f32) -> bool {
        let d = p - self.at;
        let within = d.x.abs() <= self.half.x + margin && d.z.abs() <= self.half.y + margin && self.reaches(p.y, 1.2);
        within && !(margin <= 1.0 && self.open.iter().any(|(low, high)| p.cmpge(*low).all() && p.cmple(*high).all()))
    }
    /// Whether a height belongs to the place, or is at most so far below it.
    pub fn reaches(&self, y: f32, below: f32) -> bool {
        y > self.at.y - below && y < self.top() + 9.0
    }
    /// Its highest floor.
    pub fn top(&self) -> f32 {
        self.floors.iter().fold(self.at.y, |a, b| a.max(*b))
    }
    /// The floor nearest to a height.
    pub fn floor(&self, y: f32) -> f32 {
        self.floors.iter().copied().min_by(|a, b| (a - y).abs().total_cmp(&(b - y).abs())).unwrap_or(self.at.y)
    }
    /// How far on the ground from the fence, 0 inside.
    pub fn away(&self, p: Vec3) -> f32 {
        let d = Vec2::new(p.x - self.at.x, p.z - self.at.z).abs() - self.half;
        d.max(Vec2::ZERO).length()
    }
    /// On foot from somewhere along the car's way: beside that way to its end, and in by the first way in. Straight to the farthest
    /// place on it that he can walk to without a turn.
    pub fn from_the_street(&self, world: &World, from: Vec3) -> Vec<Vec3> {
        let here = Vec2::new(from.x, from.z);
        let stands = |p: Vec2| Vec3::new(p.x, world.ground(p, from.y + 1.0, 0.0), p.y);
        let near = |w: &[Vec2]| {
            let way = w[1] - w[0];
            w[0] + way * ((here - w[0]).dot(way) / way.length_squared().max(0.01)).clamp(0.0, 1.0)
        };
        let legs = self.drive.windows(2).enumerate().map(|(k, w)| (k, near(w)));
        let nearest = legs.min_by(|a, b| a.1.distance(here).total_cmp(&b.1.distance(here)));
        // Not back to where he almost stands already: several get out there.
        let along = nearest.into_iter().flat_map(|(k, p)| [p].into_iter().chain(self.drive[k + 1..].iter().copied()));
        let mut way: Vec<Vec3> = along.skip_while(|p| p.distance(here) < 3.0).map(stands).collect();
        way.push(self.ways[0].1);
        let straight = |to: Vec3| {
            let side = Vec3::new(to.z - from.z, 0.0, from.x - to.x).normalize_or_zero() * 0.4;
            [(side, 0.5), (-side, 0.5), (side, 1.2), (-side, 1.2)].iter().all(|(s, y)| {
                let by = *s + Vec3::Y * *y;
                clear(world, from + by, to + by)
            })
        };
        let first = way.iter().rposition(|p| straight(*p)).unwrap_or(0);
        let mut path = vec![from];
        path.extend(&way[first..]);
        path.push(self.guards[0].stops[0].at);
        path
    }
    /// The safe, with its door shut or open.
    pub fn safe_blocks(&self, open: bool) -> Vec<Block> {
        let block = |low: Vec3, high: Vec3, colour: u32| {
            let turn = glam::Quat::from_rotation_y(self.safe_yaw);
            Block { centre: self.safe + turn * ((low + high) / 2.0), size: high - low, yaw: self.safe_yaw, colour, solid: true }
        };
        let v = Vec3::new;
        if open {
            vec![
                block(v(-0.4, 0.0, -0.35), v(0.4, 0.15, 0.33), 0x3a4148),
                block(v(-0.4, 0.95, -0.35), v(0.4, 1.1, 0.33), 0x3a4148),
                block(v(-0.4, 0.15, -0.35), v(-0.3, 0.95, 0.33), 0x3a4148),
                block(v(0.3, 0.15, -0.35), v(0.4, 0.95, 0.33), 0x3a4148),
                block(v(-0.3, 0.15, -0.35), v(0.3, 0.95, -0.25), 0x15181b),
            ]
        } else {
            vec![
                block(v(-0.4, 0.0, -0.35), v(0.4, 1.1, 0.33), 0x3a4148),
                block(v(-0.32, 0.1, 0.33), v(0.32, 1.0, 0.35), 0x59636c),
                block(v(0.1, 0.5, 0.35), v(0.22, 0.62, 0.4), 0xd9b44a),
            ]
        }
    }
    /// Goods, cash and weapons that still lie there.
    pub fn loot_blocks(&self, taken: impl Fn(&str) -> bool) -> Vec<Block> {
        let mut all = Vec::new();
        for l in self.loot.iter().filter(|l| !taken(l.id)) {
            let mut put = |up: f32, size: [f32; 3], colour: u32| {
                all.push(Block { centre: l.at + Vec3::Y * up, size: size.into(), yaw: 0.0, colour, solid: size[1] > 0.3 });
            };
            match l.what {
                What::Safe => {}
                What::Cash => {
                    put(0.04, [0.3, 0.08, 0.18], 0x6f9a5b);
                    put(0.09, [0.12, 0.03, 0.2], 0xd8d2bf);
                }
                What::Goods => {
                    put(0.3, [0.7, 0.6, 0.6], 0xb58a4f);
                    put(0.61, [0.7, 0.02, 0.1], 0xe8e1cf);
                }
                What::Arms => put(0.05, [0.7, 0.1, 0.14], 0x4c5157),
                What::Key | What::Boat => put(0.03, [0.14, 0.05, 0.08], 0xe2c04c),
            }
        }
        all
    }
}

// ---- the file -----------------------------------------------------------------------------------------------------------

type P3 = [f32; 3];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw<'a> {
    id: &'a str,
    name: &'a str,
    group: &'a str,
    at: P3,
    half: [f32; 2],
    /// Upper floors.
    #[serde(default)]
    floors: Vec<f32>,
    /// Corner to corner: x, z, x, z, and how high.
    #[serde(default)]
    open: Vec<[f32; 5]>,
    #[serde(default, borrow)]
    lifts: Vec<RawLift<'a>>,
    #[serde(borrow)]
    walls: Vec<Wall<'a>>,
    boxes: Vec<(f32, f32, f32, f32, f32, f32, &'a str)>,
    #[serde(default, borrow)]
    stairs: Vec<(f32, f32, f32, f32, f32, f32, &'a str)>,
    #[serde(default, borrow)]
    wrecks: Vec<(f32, f32, f32, u8, &'a str)>,
    #[serde(default, borrow)]
    containers: Vec<(f32, f32, f32, u8, &'a str)>,
    /// The last number is 1 for a lamp on a pole of its own.
    lamps: Vec<(f32, f32, f32, f32, u8)>,
    /// The last number is the way out of the wall it hangs on, in degrees.
    fuse: [f32; 4],
    #[serde(default)]
    horns: Vec<P3>,
    ways: Vec<(&'a str, f32, f32, f32)>,
    heart: P3,
    safe: [f32; 4],
    shelves: Vec<P3>,
    #[serde(default, borrow)]
    marks: Vec<(&'a str, f32, f32, f32)>,
    /// The middle and the radius.
    #[serde(default)]
    pads: Vec<[f32; 4]>,
    loot: Vec<RawLoot<'a>>,
    #[serde(default)]
    key_car: Option<[f32; 4]>,
    guards: Vec<RawPost<'a>>,
    drive: Vec<[f32; 2]>,
}
/// What is there, x, y, z and the way out in degrees, for both ends.
type RawLift<'a> = (&'a str, f32, f32, f32, f32, &'a str, f32, f32, f32, f32);
/// From corner to corner along one axis, 0.2 m thick.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wall<'a> {
    from: [f32; 2],
    to: [f32; 2],
    y: [f32; 2],
    colour: &'a str,
    /// From, to (metres along the wall), then the height of the lintel and of the sill, when it has them.
    #[serde(default)]
    gaps: Vec<Vec<f32>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLoot<'a> {
    id: &'a str,
    what: What,
    at: P3,
    worth: i64,
    #[serde(default)]
    name: &'a str,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPost<'a> {
    weapon: &'a str,
    #[serde(default)]
    boss: bool,
    #[serde(default)]
    extra: u8,
    /// x, y, z, where to look in degrees (0 is +z, 90 is +x), seconds, what to do.
    stops: Vec<(f32, f32, f32, f32, f32, Doing)>,
}

fn colour(name: &str) -> Result<u32, String> {
    Ok(match name {
        "board" => 0x8a7a63,
        "brick" => 0x8d5a48,
        "beige" => 0xcdbb95,
        "plaster" => 0xd9d3c4,
        "cream" => 0xe9e0c9,
        "roof" => 0x55575b,
        "shutter" => 0x8c9499,
        "skip" => 0xb8862f,
        "crate" => 0x9c7747,
        "pallet" => 0xa98a5c,
        "drum" => 0x2f6d7a,
        "desk" => 0x6e4f36,
        "shelf" => 0x6a7076,
        "sofa" => 0x7c4a3f,
        "rust" => 0x8f5b3b,
        "sheet" => 0x7b8a8c,
        "rail" => 0xd8a93a,
        "plank" => 0x84694a,
        "crusher" => 0x4e5a52,
        "yellow" => 0xd9a62e,
        "tyres" => 0x2b2c2e,
        "scrap" => 0x77706a,
        "navy" => 0x2f4360,
        "tar" => 0x3b3631,
        "nets" => 0x4f7a68,
        "hull" => 0xd5d8d6,
        "cabin" => 0x9fb6c0,
        "white" => 0xe6e6e0,
        "green" => 0x5f8f63,
        "concrete" => 0x96948e,
        "hedge" => 0x41663b,
        "model" => 0xb9c7a4,
        "pool" => 0x5fa9c4,
        "sign" => 0x4f9a5a,
        "red" => 0xa3423a,
        "teal" => 0x3f7f80,
        "blue" => 0x3f5f8f,
        "grey" => 0x7f858a,
        "van-beige" => 0xc4b48f,
        "van-navy" => 0x34496a,
        "van-white" => 0xdfe2df,
        _ => return Err(format!("no colour {name}")),
    })
}
const DARK: u32 = 0x23282c;

struct Builder {
    at: Vec3,
    blocks: Vec<Block>,
}
impl Builder {
    fn put(&mut self, low: P3, high: P3, colour: u32) {
        let (low, high) = (Vec3::from(low), Vec3::from(high));
        if (high - low).min_element() > 1e-4 {
            self.blocks.push(Block { centre: self.at + (low + high) / 2.0, size: high - low, yaw: 0.0, colour, solid: true });
        }
    }

    fn wall(&mut self, w: &Wall) -> Result<(), String> {
        const HALF: f32 = 0.1;
        let paint = colour(w.colour)?;
        let ([ax, az], [bx, bz], [low, high]) = (w.from, w.to, w.y);
        let along_x = az == bz;
        if !along_x && ax != bx {
            return Err(format!("a wall that is not along an axis: {:?}", w.from));
        }
        let length = (bx - ax) + (bz - az);
        let mut piece = |a: f32, b: f32, y0: f32, y1: f32| {
            if along_x {
                self.put([ax + a, y0, az - HALF], [ax + b, y1, az + HALF], paint);
            } else {
                self.put([ax - HALF, y0, az + a], [ax + HALF, y1, az + b], paint);
            }
        };
        let mut gaps = w.gaps.clone();
        gaps.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut from = 0.0;
        for g in &gaps {
            piece(from, g[0], low, high);
            if let Some(lintel) = g.get(2) {
                piece(g[0], g[1], *lintel, high);
            }
            if let Some(sill) = g.get(3) {
                piece(g[0], g[1], low, *sill);
            }
            from = g[1];
        }
        piece(from, length, low, high);
        Ok(())
    }

    fn stairs(&mut self, [x0, z0, x1, z1, y0, y1]: [f32; 6], way: &str) {
        let n = ((y1 - y0) / 0.28).ceil();
        for i in 0..n as u32 {
            let (mut a, mut b) = (i as f32 / n, (i + 1) as f32 / n);
            let top = y0 + (y1 - y0) * b;
            if way.starts_with('-') {
                (a, b) = (1.0 - b, 1.0 - a);
            }
            let (low, high) = if way.ends_with('x') {
                ([x0 + (x1 - x0) * a, y0, z0], [x0 + (x1 - x0) * b, top, z1])
            } else {
                ([x0, y0, z0 + (z1 - z0) * a], [x1, top, z0 + (z1 - z0) * b])
            };
            self.put(low, high, 0x96948e);
        }
    }

    /// A box between two corners given across and along, laid along z, or along x when `turned`.
    fn laid(&mut self, [x, y, z]: P3, turned: bool, [w0, l0, low]: P3, [w1, l1, high]: P3, colour: u32) {
        if turned {
            self.put([x + l0, y + low, z + w0], [x + l1, y + high, z + w1], colour);
        } else {
            self.put([x + w0, y + low, z + l0], [x + w1, y + high, z + l1], colour);
        }
    }

    fn wreck(&mut self, at: P3, turned: bool, name: &str) -> Result<(), String> {
        let paint = colour(name)?;
        if name.starts_with("van") {
            self.laid(at, turned, [-1.0, -2.5, 0.0], [1.0, 2.5, 0.35], DARK);
            self.laid(at, turned, [-1.0, -2.5, 0.35], [1.0, 2.5, 2.2], paint);
            self.laid(at, turned, [-0.85, 2.5, 1.1], [0.85, 2.52, 1.8], DARK);
        } else {
            self.laid(at, turned, [-0.9, -2.2, 0.0], [0.9, 2.2, 0.25], DARK);
            self.laid(at, turned, [-0.9, -2.2, 0.25], [0.9, 2.2, 0.9], paint);
            self.laid(at, turned, [-0.8, -1.35, 0.9], [0.8, 0.95, 1.35], DARK);
            self.laid(at, turned, [-0.8, -1.35, 1.35], [0.8, 0.95, 1.45], paint);
        }
        Ok(())
    }

    fn container(&mut self, at: P3, turned: bool, paint: u32) {
        self.laid(at, turned, [-1.22, -3.03, 0.0], [1.22, 3.03, 2.6], paint);
        // The doors' bars.
        for x in [-0.5, 0.5] {
            self.laid(at, turned, [x - 0.04, 3.03, 0.15], [x + 0.04, 3.06, 2.45], 0xc9cdd0);
        }
    }
}

fn read(text: &'static str) -> Result<Vec<Layout>, String> {
    let raw: Vec<Raw<'static>> = serde_json::from_str(text).map_err(|e| e.to_string())?;
    raw.into_iter()
        .map(|r| {
            let id = r.id;
            build(r).map_err(|e| format!("{id}: {e}"))
        })
        .collect()
}

fn build(r: Raw<'static>) -> Result<Layout, String> {
    let at = Vec3::from(r.at);
    let place = |p: P3| at + Vec3::from(p);
    let mut b = Builder { at, blocks: Vec::new() };
    for w in &r.walls {
        b.wall(w)?;
    }
    for &(x0, y0, z0, x1, y1, z1, name) in &r.boxes {
        b.put([x0, y0, z0], [x1, y1, z1], colour(name)?);
    }
    for &(x0, z0, x1, z1, y0, y1, way) in &r.stairs {
        b.stairs([x0, z0, x1, z1, y0, y1], way);
    }
    for &(x, y, z, turned, name) in &r.wrecks {
        b.wreck([x, y, z], turned == 1, name)?;
    }
    for &(x, y, z, turned, name) in &r.containers {
        b.container([x, y, z], turned == 1, colour(name)?);
    }
    for &(x, y, z, _, pole) in &r.lamps {
        if pole == 1 {
            b.put([x - 0.08, 0.0, z - 0.08], [x + 0.08, y, z + 0.08], 0x4a4f54);
        }
        b.put([x - 0.2, y + 0.02, z - 0.2], [x + 0.2, y + 0.12, z + 0.2], 0xf2e6b8);
    }
    let [fx, fy, fz, turn] = r.fuse;
    // The box hangs on the wall behind whoever stands there and looks away from it.
    let (sin, cos) = turn.to_radians().sin_cos();
    let (bx, bz) = (fx - sin * 0.75, fz - cos * 0.75);
    b.put([bx - 0.15, fy + 1.0, bz - 0.15], [bx + 0.15, fy + 1.5, bz + 0.15], 0xb5bcc0);
    let group = GROUPS.iter().find(|g| g.id == r.group).ok_or(format!("no group {}", r.group))?;
    let post = |p: RawPost<'static>| Post {
        weapon: p.weapon,
        boss: p.boss,
        extra: p.extra,
        stops: p
            .stops
            .iter()
            .map(|&(x, y, z, look, seconds, doing)| Stop { at: place([x, y, z]), yaw: look.to_radians(), seconds, doing })
            .collect(),
    };
    Ok(Layout {
        id: r.id,
        name: r.name,
        group,
        at,
        half: r.half.into(),
        floors: [0.0].iter().chain(&r.floors).map(|y| at.y + y).collect(),
        open: r.open.iter().map(|&[x0, z0, x1, z1, high]| (place([x0, -1.0, z0]), place([x1, high, z1]))).collect(),
        lifts: r
            .lifts
            .iter()
            .map(|l| Lift { ends: [(l.0, place([l.1, l.2, l.3]), l.4.to_radians()), (l.5, place([l.6, l.7, l.8]), l.9.to_radians())] })
            .collect(),
        blocks: b.blocks,
        bulbs: r.lamps.iter().map(|l| Bulb { at: place([l.0, l.1, l.2]), reach: l.3 }).collect(),
        fuse: place([fx, fy, fz]),
        horns: [place([fx, fy + 2.0, fz])].into_iter().chain(r.horns.into_iter().map(place)).collect(),
        ways: r.ways.iter().map(|w| (w.0, place([w.1, w.2, w.3]))).collect(),
        heart: place(r.heart),
        safe: place([r.safe[0], r.safe[1], r.safe[2]]),
        safe_yaw: r.safe[3].to_radians(),
        shelves: r.shelves.into_iter().map(place).collect(),
        marks: r.marks.iter().map(|m| (m.0, place([m.1, m.2, m.3]))).collect(),
        pads: r.pads.iter().map(|&[x, y, z, far]| (place([x, y, z]), far)).collect(),
        loot: r.loot.iter().map(|l| Loot { id: l.id, what: l.what, at: place(l.at), worth: l.worth, name: l.name }).collect(),
        key_car: r.key_car.map(|k| (place([k[0], k[1], k[2]]), k[3].to_radians())),
        guards: r.guards.into_iter().map(post).collect(),
        drive: r.drive.into_iter().map(Vec2::from).collect(),
    })
}
