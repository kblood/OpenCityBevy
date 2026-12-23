//! The shapes of the animals: skins drawn over rings, each on a joint. Made once at the start, from numbers.

use crate::beast::{Kind, Luck};
use glam::{Vec3, Vec3A};

/// Four feet: 0 body, 1 neck, 2 head, 3 tail, 4 and 5 fore legs, 6 and 7 hind legs, 8 to 11 their lower halves, 12 end of the tail.
/// Birds: 0 body, 1 neck, 2 head, 3 tail, 4 and 5 legs, 6 and 7 wings. The left one of a pair has the even number.
pub const JOINTS: usize = 13;
pub const PARENT: [usize; JOINTS] = [0, 0, 1, 0, 0, 0, 0, 0, 4, 5, 6, 7, 3];

#[derive(Clone, Copy, Debug)]
pub struct Vert {
    pub at: Vec3A,
    pub normal: Vec3A,
    pub colour: [u8; 4],
}
/// Everything on one joint; four points a face.
#[derive(Clone, Debug, Default)]
pub struct Part {
    pub joint: usize,
    pub verts: Vec<Vert>,
}
#[derive(Clone, Debug)]
pub struct Model {
    /// Where each joint is while the animal stands and looks along +z, its left at +x.
    pub bones: [Vec3; JOINTS],
    pub near: Vec<Part>,
    /// What is left of it from far away.
    pub far: Vec<Part>,
    /// The height of the belly: so far it sinks when it lies down.
    pub belly: f32,
    /// How far neck and head bend, and how far the neck sinks in the chest, until the mouth is at the ground.
    pub bend: [f32; 3],
}
impl Model {
    pub fn faces(&self, far: bool) -> usize {
        let parts = if far { &self.far } else { &self.near };
        parts.iter().map(|p| p.verts.len() / 4).sum()
    }
}

// What a skin is of; the coat gives each its colour.
const HAIR: u8 = 0;
const FACE: u8 = 1;
const SHIN: u8 = 2;
const HORN: u8 = 3;
const SKIN: u8 = 4;
const DARK: u8 = 5;
const TUFT: u8 = 6;

/// x, y, z, half width, half height.
type Ring = [f32; 5];

/// A cross-section, counter-clockwise as seen from the end of the way.
fn section(sides: usize) -> &'static [[f32; 2]] {
    match sides {
        4 => &[[1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]],
        6 => &[[1.0, 0.0], [0.55, 1.0], [-0.55, 1.0], [-1.0, 0.0], [-0.55, -1.0], [0.55, -1.0]],
        _ => &[[1.0, 0.45], [0.58, 1.0], [-0.58, 1.0], [-1.0, 0.45], [-1.0, -0.45], [-0.58, -1.0], [0.58, -1.0], [1.0, -0.45]],
    }
}

type Coat = Box<dyn Fn(u8, Vec3) -> u32>;

struct Clay {
    near: Vec<Part>,
    far: Vec<Part>,
    coat: Coat,
    dice: Luck,
    /// How much single faces differ in brightness.
    grain: f32,
}
impl Clay {
    fn new(coat: Coat, grain: f32) -> Clay {
        let none = || (0..JOINTS).map(|joint| Part { joint, verts: Vec::new() }).collect();
        Clay { near: none(), far: none(), coat, dice: Luck(0xFA12), grain }
    }

    fn face(&mut self, far: bool, joint: usize, tone: u8, corners: [Vec3; 4]) {
        let [a, b, c, d] = corners;
        // The diagonals see both halves.
        let normal = (c - a).cross(d - b).normalize_or(Vec3::Y);
        let hex = (self.coat)(tone, (a + b + c + d) / 4.0);
        // The belly is a little darker than light alone would make it.
        let light = (1.0 + self.grain * (self.dice.unit() - 0.5)) * if normal.y < -0.5 { 0.82 } else { 1.0 };
        let one = |shift: u32| ((hex >> shift & 255) as f32 * light).min(255.0) as u8;
        let colour = [one(16), one(8), one(0), 0];
        let part = if far { &mut self.far[joint] } else { &mut self.near[joint] };
        part.verts.extend(corners.map(|p| Vert { at: p.into(), normal: normal.into(), colour }));
    }

    fn skin(&mut self, far: bool, joint: usize, sides: usize, tone: u8, rings: &[Ring]) {
        let shape = section(sides);
        let at = |i: usize| Vec3::new(rings[i][0], rings[i][1], rings[i][2]);
        let all: Vec<Vec<Vec3>> = (0..rings.len())
            .map(|i| {
                let way = (at((i + 1).min(rings.len() - 1)) - at(i.saturating_sub(1))).normalize_or(Vec3::Z);
                // Across the way: the animal's side, unless the way itself goes there.
                let right = if way.x.abs() > 0.8 { Vec3::Z } else { Vec3::X };
                let right = (right - way * right.dot(way)).normalize();
                let up = way.cross(right);
                shape.iter().map(|[x, y]| at(i) + right * (x * rings[i][3]) + up * (y * rings[i][4])).collect()
            })
            .collect();
        let n = shape.len();
        for pair in all.windows(2) {
            for k in 0..n {
                let j = (k + 1) % n;
                self.face(far, joint, tone, [pair[0][k], pair[0][j], pair[1][j], pair[1][k]]);
            }
        }
        let (first, last) = (&all[0], &all[all.len() - 1]);
        for k in (1..n - 1).step_by(2) {
            self.face(far, joint, tone, [last[0], last[k], last[k + 1], last[(k + 2) % n]]);
            self.face(far, joint, tone, [first[0], first[(k + 2) % n], first[k + 1], first[k]]);
        }
    }

    /// A skin over rings. From afar every second ring and four sides are enough.
    fn loft(&mut self, joint: usize, sides: usize, tone: u8, rings: &[Ring]) {
        self.skin(false, joint, sides, tone, rings);
        let last = rings.len() - 1;
        let some = rings.iter().enumerate().filter(|(i, _)| i % 2 == 0 || *i == last || last < 3);
        let slim = if sides > 4 { 0.86 } else { 1.0 };
        let some: Vec<Ring> = some.map(|(_, r)| [r[0], r[1], r[2], r[3] * slim, r[4] * slim]).collect();
        self.skin(true, joint, 4, tone, &some);
    }
    /// Something small that is left out from afar.
    fn fine(&mut self, joint: usize, sides: usize, tone: u8, rings: &[Ring]) {
        self.skin(false, joint, sides, tone, rings);
    }
    fn mirrored(joint: usize, rings: &[Ring]) -> (usize, Vec<Ring>) {
        let other = if (4..12).contains(&joint) { joint + 1 } else { joint };
        (other, rings.iter().map(|r| [-r[0], r[1], r[2], r[3], r[4]]).collect())
    }
    /// On the left as given, and the same on the right.
    fn pair(&mut self, joint: usize, sides: usize, tone: u8, rings: &[Ring]) {
        let (other, there) = Clay::mirrored(joint, rings);
        self.loft(joint, sides, tone, rings);
        self.loft(other, sides, tone, &there);
    }
    fn fine_pair(&mut self, joint: usize, sides: usize, tone: u8, rings: &[Ring]) {
        let (other, there) = Clay::mirrored(joint, rings);
        self.fine(joint, sides, tone, rings);
        self.fine(other, sides, tone, &there);
    }

    fn done(self, bones: &[(usize, [f32; 3])], belly: f32, bend: [f32; 3]) -> Model {
        let mut places = [Vec3::ZERO; JOINTS];
        for (joint, at) in bones {
            places[*joint] = Vec3::from_array(*at);
            // The other one of a pair.
            if (4..12).contains(joint) {
                places[joint + 1] = Vec3::new(-at[0], at[1], at[2]);
            }
        }
        // Points count from their joint.
        let used = |parts: Vec<Part>| {
            let some = parts.into_iter().filter(|p| !p.verts.is_empty());
            some.map(|mut p| {
                p.verts.iter_mut().for_each(|v| v.at -= Vec3A::from(places[p.joint]));
                p
            })
            .collect()
        };
        Model { bones: places, near: used(self.near), far: used(self.far), belly, bend }
    }
}

/// Patches: smooth noise in space, 0 to 1.
fn blotch(p: Vec3, size: f32, seed: u64) -> f32 {
    let p = p / size;
    let (low, part) = (p.floor(), p - p.floor());
    let part = part * part * (Vec3::splat(3.0) - 2.0 * part);
    let corner = |x: f32, y: f32, z: f32| {
        let c = (low + Vec3::new(x, y, z)).as_ivec3();
        let key = (c.x as i64 * 73_856_093) ^ (c.y as i64 * 19_349_663) ^ (c.z as i64 * 83_492_791);
        Luck(seed ^ key as u64).unit()
    };
    let row = |y: f32, z: f32| corner(0.0, y, z) + (corner(1.0, y, z) - corner(0.0, y, z)) * part.x;
    let sheet = |z: f32| row(0.0, z) + (row(1.0, z) - row(0.0, z)) * part.y;
    sheet(0.0) + (sheet(1.0) - sheet(0.0)) * part.z
}

/// One colour for each of the seven kinds of skin.
fn plain(colours: [u32; 7]) -> Coat {
    Box::new(move |tone, _| colours[usize::from(tone)])
}

pub fn model(kind: Kind, coat: u8) -> Model {
    match kind {
        Kind::Cow => cattle(coat, Cattle::COW),
        Kind::Calf => cattle(coat, Cattle::CALF),
        Kind::Bull => cattle(3, Cattle::BULL),
        Kind::Sheep => sheep(coat),
        Kind::Goat => goat(coat),
        Kind::Pig => pig(coat),
        Kind::Donkey => donkey(),
        Kind::Dog => dog(),
        Kind::Cat => cat(),
        Kind::Hen => hen(coat, false),
        Kind::Rooster => hen(1, true),
        Kind::Duck => duck(coat),
        Kind::Goose => goose(),
    }
}

struct Cattle {
    /// Everything times this.
    size: f32,
    /// How deep and wide the body is, how long the legs, how large the head, how strong neck and shoulders.
    bulk: f32,
    leg: f32,
    head: f32,
    neck: f32,
    horns: f32,
    udder: bool,
}
impl Cattle {
    const COW: Cattle = Cattle { size: 1.0, bulk: 1.0, leg: 1.0, head: 1.0, neck: 1.0, horns: 0.7, udder: true };
    const CALF: Cattle = Cattle { size: 0.6, bulk: 0.78, leg: 1.12, head: 1.22, neck: 0.95, horns: 0.0, udder: false };
    const BULL: Cattle = Cattle { size: 1.1, bulk: 1.1, leg: 0.92, head: 1.12, neck: 1.6, horns: 1.35, udder: false };
}

fn cattle(coat: u8, c: Cattle) -> Model {
    let paint: Coat = match coat {
        // Black patches on white, a dark face with a blaze.
        0 => Box::new(|tone, p| match tone {
            HAIR if blotch(p + Vec3::new(3.1, 0.4, 1.7), 0.62, 11) > 0.5 => 0x24211f,
            HAIR => 0xeae6dc,
            FACE if p.x.abs() < 0.05 => 0xeae6dc,
            FACE => 0x272321,
            SHIN => 0xdcd6c8,
            HORN => 0x4a423a,
            SKIN => 0xd9a79a,
            DARK => 0x100d0c,
            _ => 0xefeadf,
        }),
        1 => Box::new(|tone, p| match tone {
            HAIR if p.y < 0.72 && p.z.abs() < 0.7 => 0xe4d6bf,
            HAIR => 0x8e4526,
            FACE => 0xeee4d2,
            SHIN => 0xe7dcc8,
            HORN => 0x5a4a3c,
            SKIN => 0xdba597,
            DARK => 0x17100c,
            _ => 0xefe4d0,
        }),
        2 => Box::new(|tone, p| match tone {
            HAIR if p.y < 0.8 => 0xdcb98a,
            HAIR => 0xb9824c,
            FACE => 0x9a6a3d,
            SHIN => 0x7c5632,
            HORN => 0x38302a,
            SKIN => 0x3a2c25,
            DARK => 0x15100d,
            _ => 0x4b3524,
        }),
        _ => plain([0x3a2620, 0x2b1c18, 0x211713, 0xd8cdb4, 0x5b4038, 0x0e0a09, 0x1c1310]),
    };
    let mut m = Clay::new(paint, 0.1);
    let (b, n, h) = (c.bulk, c.neck, c.head);
    let up = 0.6 * c.leg;
    // The back stays level; what is thicker hangs lower.
    let ring = |z: f32, y: f32, w: f32, hh: f32| [0.0, up + y + hh * (b - 1.0) * 0.4, z, w * b, hh * b];
    m.loft(
        0,
        8,
        HAIR,
        &[
            ring(-1.0, 0.56, 0.13, 0.14),
            ring(-0.93, 0.5, 0.27, 0.29),
            ring(-0.7, 0.44, 0.34, 0.36),
            ring(-0.4, 0.42, 0.37, 0.4),
            ring(-0.05, 0.4, 0.4, 0.42),
            ring(0.3, 0.42, 0.37, 0.41),
            ring(0.6, 0.47, 0.31 + 0.06 * (n - 1.0), 0.38 + 0.1 * (n - 1.0)),
            ring(0.82, 0.54, 0.19 + 0.08 * (n - 1.0), 0.25 + 0.1 * (n - 1.0)),
        ],
    );
    if c.udder {
        m.loft(0, 6, SKIN, &[[0.0, up + 0.06, -0.72, 0.1, 0.08], [0.0, up + 0.0, -0.52, 0.17, 0.13], [0.0, up + 0.06, -0.3, 0.08, 0.06]]);
        m.fine_pair(0, 4, SKIN, &[[0.07, up - 0.1, -0.55, 0.018, 0.018], [0.07, up - 0.2, -0.55, 0.012, 0.012]]);
        m.fine_pair(0, 4, SKIN, &[[0.07, up - 0.1, -0.42, 0.018, 0.018], [0.07, up - 0.19, -0.42, 0.012, 0.012]]);
    }
    let top = up + 0.62;
    m.loft(
        1,
        8,
        HAIR,
        &[
            [0.0, top - 0.06, 0.55, 0.17 * n, 0.27 * n.sqrt()],
            [0.0, top + 0.06, 0.88, 0.125 * n, 0.2 * n.sqrt()],
            [0.0, top + 0.2, 1.12, 0.11 * n.sqrt(), 0.15 * n.sqrt()],
        ],
    );
    // The head hangs forward and down from the poll.
    let (hy, hz) = (top + 0.26, 1.1);
    let on = |x: f32, y: f32, z: f32, w: f32, t: f32| [x * h, hy + y * h, hz + z * h, w * h, t * h];
    m.loft(
        2,
        8,
        FACE,
        &[
            on(0.0, 0.03, -0.05, 0.1, 0.11),
            on(0.0, 0.02, 0.07, 0.125, 0.135),
            on(0.0, -0.05, 0.22, 0.105, 0.115),
            on(0.0, -0.16, 0.42, 0.075, 0.085),
        ],
    );
    m.loft(2, 6, SKIN, &[on(0.0, -0.15, 0.4, 0.088, 0.085), on(0.0, -0.205, 0.51, 0.08, 0.07)]);
    m.fine_pair(2, 4, DARK, &[on(0.105, 0.035, 0.12, 0.022, 0.026), on(0.105, 0.015, 0.17, 0.02, 0.022)]);
    m.fine_pair(2, 4, DARK, &[on(0.045, -0.185, 0.5, 0.014, 0.014), on(0.045, -0.2, 0.53, 0.012, 0.012)]);
    m.pair(2, 4, HAIR, &[on(0.1, 0.05, 0.0, 0.022, 0.03), on(0.2, 0.05, -0.03, 0.035, 0.055), on(0.3, 0.0, -0.05, 0.014, 0.02)]);
    if c.horns > 0.0 {
        let k = c.horns;
        m.fine_pair(
            2,
            4,
            HORN,
            &[
                on(0.08, 0.12, 0.02, 0.026, 0.026),
                on(0.08 + 0.13 * k, 0.15, 0.03, 0.022, 0.022),
                on(0.08 + 0.19 * k, 0.16 + 0.14 * k, 0.06, 0.008, 0.008),
            ],
        );
    }
    if n > 1.3 {
        // A ring in the nose, and the hump of a bull.
        m.fine(2, 4, HORN, &[on(0.0, -0.24, 0.5, 0.03, 0.01), on(0.0, -0.3, 0.52, 0.03, 0.01)]);
        m.loft(0, 6, HAIR, &[[0.0, top + 0.12, 0.05, 0.1, 0.06], [0.0, top + 0.2, 0.45, 0.2, 0.17], [0.0, top + 0.16, 0.8, 0.13, 0.12]]);
    }
    let (knee, hock) = (up * 0.8, up * 0.92);
    m.pair(
        4,
        6,
        HAIR,
        &[[0.2 * b, up + 0.4, 0.55, 0.1, 0.18], [0.19 * b, up + 0.08, 0.56, 0.08, 0.1], [0.18 * b, knee, 0.57, 0.056, 0.062]],
    );
    m.pair(8, 4, SHIN, &[[0.18 * b, knee + 0.02, 0.57, 0.05, 0.056], [0.18 * b, 0.11, 0.57, 0.04, 0.045]]);
    m.pair(8, 4, HORN, &[[0.18 * b, 0.115, 0.575, 0.05, 0.056], [0.18 * b, 0.0, 0.6, 0.062, 0.072]]);
    m.pair(
        6,
        6,
        HAIR,
        &[[0.2 * b, up + 0.5, -0.72, 0.13, 0.24], [0.21 * b, up + 0.18, -0.74, 0.1, 0.17], [0.2 * b, hock, -0.83, 0.058, 0.075]],
    );
    m.pair(10, 4, SHIN, &[[0.2 * b, hock + 0.03, -0.83, 0.05, 0.065], [0.2 * b, 0.11, -0.79, 0.04, 0.05]]);
    m.pair(10, 4, HORN, &[[0.2 * b, 0.115, -0.785, 0.05, 0.056], [0.2 * b, 0.0, -0.76, 0.062, 0.072]]);
    m.loft(
        3,
        4,
        HAIR,
        &[[0.0, top + 0.08, -0.96, 0.03, 0.04], [0.0, top - 0.1, -1.06, 0.022, 0.024], [0.0, top - 0.45, -1.07, 0.018, 0.018]],
    );
    m.loft(
        12,
        4,
        TUFT,
        &[[0.0, top - 0.42, -1.07, 0.02, 0.02], [0.0, top - 0.6, -1.07, 0.05, 0.045], [0.0, top - 0.76, -1.07, 0.015, 0.015]],
    );
    let bones = [
        (1, [0.0, top - 0.02, 0.62]),
        (2, [0.0, hy, hz - 0.03]),
        (3, [0.0, top + 0.08, -0.96]),
        (4, [0.19 * b, up + 0.3, 0.55]),
        (6, [0.2 * b, up + 0.36, -0.72]),
        (8, [0.18 * b, knee, 0.57]),
        (10, [0.2 * b, hock, -0.83]),
        (12, [0.0, top - 0.44, -1.07]),
    ];
    let mut all = m.done(&bones, up, [1.38, 0.0, 0.12]);
    // A calf is the same with other parts, then smaller.
    let s = c.size;
    all.bones.iter_mut().for_each(|b| *b *= s);
    all.near.iter_mut().chain(&mut all.far).flat_map(|p| &mut p.verts).for_each(|v| v.at *= s);
    all.belly *= s;
    all.bend[2] *= s;
    all
}

fn sheep(coat: u8) -> Model {
    let wool = [0xe6dfcd, 0xd9d0ba, 0x5a4d42][usize::from(coat % 3)];
    let face = [0x2b2725, 0xe0d6c4, 0x2a2420][usize::from(coat % 3)];
    let mut m = Clay::new(plain([wool, face, face, 0x2a2522, 0xc79a8c, 0x0f0d0c, wool]), 0.2);
    // Lumps in the wool, from ring to ring.
    m.loft(
        0,
        8,
        HAIR,
        &[
            [0.0, 0.66, -0.52, 0.15, 0.15],
            [0.0, 0.62, -0.45, 0.27, 0.27],
            [0.0, 0.63, -0.3, 0.3, 0.3],
            [0.0, 0.61, -0.16, 0.34, 0.3],
            [0.0, 0.63, 0.0, 0.32, 0.33],
            [0.0, 0.61, 0.15, 0.34, 0.3],
            [0.0, 0.64, 0.29, 0.29, 0.31],
            [0.0, 0.68, 0.42, 0.2, 0.23],
        ],
    );
    m.loft(1, 8, HAIR, &[[0.0, 0.7, 0.3, 0.19, 0.22], [0.0, 0.82, 0.46, 0.15, 0.17], [0.0, 0.92, 0.55, 0.12, 0.12]]);
    m.loft(2, 6, FACE, &[[0.0, 0.95, 0.52, 0.075, 0.085], [0.0, 0.92, 0.62, 0.075, 0.085], [0.0, 0.83, 0.76, 0.045, 0.055]]);
    m.fine(2, 6, HAIR, &[[0.0, 1.0, 0.46, 0.09, 0.05], [0.0, 1.02, 0.57, 0.075, 0.05]]);
    m.pair(2, 4, FACE, &[[0.06, 0.98, 0.54, 0.02, 0.025], [0.18, 0.95, 0.52, 0.025, 0.035], [0.23, 0.91, 0.52, 0.01, 0.015]]);
    m.fine_pair(2, 4, DARK, &[[0.066, 0.95, 0.63, 0.014, 0.014], [0.066, 0.935, 0.66, 0.014, 0.014]]);
    m.pair(4, 4, HAIR, &[[0.15, 0.55, 0.3, 0.075, 0.1], [0.14, 0.33, 0.3, 0.055, 0.065]]);
    m.pair(8, 4, SHIN, &[[0.14, 0.36, 0.3, 0.033, 0.036], [0.14, 0.0, 0.31, 0.033, 0.04]]);
    m.pair(6, 4, HAIR, &[[0.15, 0.6, -0.34, 0.09, 0.14], [0.15, 0.34, -0.37, 0.055, 0.07]]);
    m.pair(10, 4, SHIN, &[[0.15, 0.37, -0.38, 0.033, 0.04], [0.15, 0.0, -0.35, 0.033, 0.04]]);
    m.loft(3, 4, HAIR, &[[0.0, 0.72, -0.5, 0.05, 0.05], [0.0, 0.52, -0.59, 0.04, 0.035]]);
    let bones = [
        (1, [0.0, 0.74, 0.34]),
        (2, [0.0, 0.93, 0.53]),
        (3, [0.0, 0.72, -0.5]),
        (4, [0.14, 0.52, 0.3]),
        (6, [0.15, 0.56, -0.34]),
        (8, [0.14, 0.34, 0.3]),
        (10, [0.15, 0.35, -0.37]),
    ];
    m.done(&bones, 0.33, [1.2, 0.1, 0.27])
}

fn goat(coat: u8) -> Model {
    let paint: Coat = match coat {
        0 => plain([0xe9e4d8, 0xdcd5c6, 0xcfc7b6, 0x5c5247, 0xd5a596, 0x14100e, 0xf2eee4]),
        1 => Box::new(|tone, p| match tone {
            // A brown one with a black line along its back.
            HAIR if p.y > 0.79 && p.x.abs() < 0.1 => 0x2c211b,
            HAIR => 0x95643c,
            FACE => 0x7d5230,
            SHIN => 0x2f241d,
            HORN => 0x4d453c,
            SKIN => 0xb98474,
            DARK => 0x120e0c,
            _ => 0x2c211b,
        }),
        _ => Box::new(|tone, p| match tone {
            HAIR if p.z > 0.1 => 0x2d2826,
            HAIR => 0xe7e1d4,
            FACE => 0x2d2826,
            SHIN => 0xd9d2c3,
            HORN => 0x6a6055,
            SKIN => 0xb98474,
            DARK => 0xd9a33c,
            _ => 0xe7e1d4,
        }),
    };
    let mut m = Clay::new(paint, 0.12);
    m.loft(
        0,
        8,
        HAIR,
        &[
            [0.0, 0.68, -0.46, 0.08, 0.1],
            [0.0, 0.64, -0.38, 0.15, 0.17],
            [0.0, 0.6, -0.12, 0.19, 0.21],
            [0.0, 0.61, 0.14, 0.17, 0.2],
            [0.0, 0.66, 0.36, 0.11, 0.15],
        ],
    );
    m.loft(1, 6, HAIR, &[[0.0, 0.68, 0.24, 0.1, 0.16], [0.0, 0.82, 0.42, 0.07, 0.1], [0.0, 0.96, 0.5, 0.06, 0.075]]);
    m.loft(2, 6, FACE, &[[0.0, 1.0, 0.46, 0.055, 0.065], [0.0, 0.97, 0.56, 0.06, 0.07], [0.0, 0.88, 0.73, 0.035, 0.042]]);
    m.loft(2, 4, TUFT, &[[0.0, 0.88, 0.66, 0.025, 0.03], [0.0, 0.74, 0.65, 0.008, 0.01]]);
    m.pair(2, 4, HORN, &[[0.03, 1.05, 0.5, 0.02, 0.025], [0.05, 1.17, 0.44, 0.017, 0.022], [0.08, 1.22, 0.31, 0.007, 0.008]]);
    m.pair(2, 4, HAIR, &[[0.05, 1.0, 0.47, 0.016, 0.022], [0.15, 0.98, 0.45, 0.022, 0.034], [0.2, 0.93, 0.45, 0.008, 0.012]]);
    m.fine_pair(2, 4, DARK, &[[0.053, 0.995, 0.57, 0.012, 0.012], [0.052, 0.98, 0.6, 0.012, 0.012]]);
    m.pair(4, 4, HAIR, &[[0.09, 0.62, 0.26, 0.05, 0.08], [0.09, 0.36, 0.27, 0.036, 0.04]]);
    m.pair(8, 4, SHIN, &[[0.09, 0.38, 0.27, 0.03, 0.034], [0.09, 0.0, 0.28, 0.03, 0.038]]);
    m.pair(6, 4, HAIR, &[[0.1, 0.66, -0.31, 0.06, 0.12], [0.1, 0.4, -0.36, 0.036, 0.05]]);
    m.pair(10, 4, SHIN, &[[0.1, 0.42, -0.37, 0.03, 0.038], [0.1, 0.0, -0.33, 0.03, 0.038]]);
    m.loft(3, 4, TUFT, &[[0.0, 0.76, -0.43, 0.035, 0.03], [0.0, 0.9, -0.52, 0.03, 0.02]]);
    let bones = [
        (1, [0.0, 0.72, 0.3]),
        (2, [0.0, 0.98, 0.49]),
        (3, [0.0, 0.76, -0.43]),
        (4, [0.09, 0.58, 0.26]),
        (6, [0.1, 0.6, -0.31]),
        (8, [0.09, 0.37, 0.27]),
        (10, [0.1, 0.41, -0.36]),
    ];
    m.done(&bones, 0.4, [1.4, 0.0, 0.22])
}

fn pig(coat: u8) -> Model {
    let paint: Coat = match coat {
        0 => plain([0xe3a597, 0xe0a092, 0xd9978a, 0x7a5750, 0xc9796d, 0x1a1210, 0xe3a597]),
        1 => Box::new(|tone, p| match tone {
            HAIR if blotch(p + Vec3::splat(2.3), 0.34, 5) > 0.58 => 0x3a302e,
            HAIR | TUFT => 0xdda597,
            FACE => 0xd79d90,
            SHIN => 0xcf9486,
            HORN => 0x5b4640,
            SKIN => 0xc07568,
            _ => 0x16100e,
        }),
        // A black one with a pale belt.
        _ => Box::new(|tone, p| match tone {
            HAIR if (0.1..0.32).contains(&p.z) => 0xdba99c,
            HAIR | FACE | TUFT => 0x36302f,
            SHIN => 0x3b3432,
            HORN => 0x241f1e,
            SKIN => 0x84574f,
            _ => 0x0c0a0a,
        }),
    };
    let mut m = Clay::new(paint, 0.07);
    m.loft(
        0,
        8,
        HAIR,
        &[
            [0.0, 0.5, -0.6, 0.1, 0.12],
            [0.0, 0.47, -0.52, 0.22, 0.23],
            [0.0, 0.45, -0.28, 0.27, 0.27],
            [0.0, 0.44, 0.02, 0.28, 0.28],
            [0.0, 0.46, 0.28, 0.25, 0.26],
            [0.0, 0.5, 0.46, 0.17, 0.19],
        ],
    );
    m.loft(1, 8, HAIR, &[[0.0, 0.5, 0.34, 0.2, 0.22], [0.0, 0.52, 0.54, 0.16, 0.18]]);
    m.loft(2, 8, FACE, &[[0.0, 0.53, 0.5, 0.155, 0.175], [0.0, 0.5, 0.63, 0.12, 0.135], [0.0, 0.45, 0.76, 0.07, 0.075]]);
    m.loft(2, 6, SKIN, &[[0.0, 0.45, 0.75, 0.07, 0.07], [0.0, 0.435, 0.81, 0.074, 0.072]]);
    m.fine_pair(2, 4, DARK, &[[0.03, 0.44, 0.805, 0.012, 0.02], [0.03, 0.438, 0.818, 0.012, 0.02]]);
    m.fine_pair(2, 4, DARK, &[[0.105, 0.565, 0.61, 0.013, 0.015], [0.09, 0.555, 0.65, 0.013, 0.015]]);
    // Ears that hang over the eyes.
    m.pair(2, 4, FACE, &[[0.09, 0.67, 0.5, 0.05, 0.02], [0.13, 0.7, 0.6, 0.065, 0.014], [0.14, 0.6, 0.7, 0.02, 0.008]]);
    m.pair(4, 4, HAIR, &[[0.15, 0.4, 0.3, 0.075, 0.1], [0.15, 0.17, 0.3, 0.05, 0.055]]);
    m.pair(8, 4, SHIN, &[[0.15, 0.19, 0.3, 0.043, 0.047], [0.15, 0.05, 0.305, 0.04, 0.045]]);
    m.pair(8, 4, HORN, &[[0.15, 0.05, 0.31, 0.042, 0.05], [0.15, 0.0, 0.32, 0.044, 0.055]]);
    m.pair(6, 4, HAIR, &[[0.15, 0.44, -0.4, 0.085, 0.14], [0.15, 0.19, -0.44, 0.05, 0.06]]);
    m.pair(10, 4, SHIN, &[[0.15, 0.21, -0.45, 0.043, 0.05], [0.15, 0.05, -0.43, 0.04, 0.045]]);
    m.pair(10, 4, HORN, &[[0.15, 0.05, -0.425, 0.042, 0.05], [0.15, 0.0, -0.415, 0.044, 0.055]]);
    m.fine(
        3,
        4,
        FACE,
        &[
            [0.0, 0.58, -0.6, 0.016, 0.016],
            [0.05, 0.63, -0.66, 0.014, 0.014],
            [0.0, 0.67, -0.68, 0.013, 0.013],
            [-0.04, 0.61, -0.71, 0.011, 0.011],
        ],
    );
    let bones = [
        (1, [0.0, 0.5, 0.4]),
        (2, [0.0, 0.52, 0.52]),
        (3, [0.0, 0.58, -0.6]),
        (4, [0.15, 0.36, 0.3]),
        (6, [0.15, 0.4, -0.4]),
        (8, [0.15, 0.18, 0.3]),
        (10, [0.15, 0.2, -0.44]),
    ];
    m.done(&bones, 0.17, [0.6, 0.3, 0.12])
}

fn donkey() -> Model {
    let paint: Coat = Box::new(|tone, p| match tone {
        // The dark line down the back and across the shoulders, and a pale belly.
        HAIR if p.y > 1.13 && p.x.abs() < 0.09 || (0.3..0.4).contains(&p.z) && p.y > 0.95 => 0x4d443e,
        HAIR if p.y < 0.75 => 0xc9bfb0,
        HAIR => 0x8f857b,
        FACE => 0x897f75,
        SHIN => 0x7a7067,
        HORN => 0x35302c,
        SKIN => 0xddd3c4,
        DARK => 0x14110f,
        _ => 0x3a332e,
    });
    let mut m = Clay::new(paint, 0.1);
    m.loft(
        0,
        8,
        HAIR,
        &[
            [0.0, 0.98, -0.72, 0.1, 0.13],
            [0.0, 0.93, -0.62, 0.21, 0.24],
            [0.0, 0.88, -0.3, 0.25, 0.27],
            [0.0, 0.86, 0.02, 0.26, 0.28],
            [0.0, 0.89, 0.34, 0.23, 0.27],
            [0.0, 0.94, 0.54, 0.14, 0.2],
        ],
    );
    m.loft(1, 8, HAIR, &[[0.0, 0.98, 0.38, 0.13, 0.23], [0.0, 1.14, 0.62, 0.09, 0.17], [0.0, 1.3, 0.78, 0.075, 0.12]]);
    // The mane stands.
    m.loft(1, 4, TUFT, &[[0.0, 1.24, 0.42, 0.02, 0.05], [0.0, 1.37, 0.58, 0.026, 0.06], [0.0, 1.46, 0.74, 0.02, 0.04]]);
    m.loft(2, 8, FACE, &[[0.0, 1.36, 0.74, 0.085, 0.11], [0.0, 1.33, 0.88, 0.095, 0.12], [0.0, 1.21, 1.08, 0.065, 0.08]]);
    m.loft(2, 6, SKIN, &[[0.0, 1.22, 1.06, 0.07, 0.082], [0.0, 1.13, 1.2, 0.062, 0.065]]);
    m.pair(2, 4, FACE, &[[0.05, 1.44, 0.77, 0.03, 0.022], [0.09, 1.6, 0.74, 0.046, 0.022], [0.13, 1.79, 0.72, 0.012, 0.008]]);
    m.fine_pair(2, 4, DARK, &[[0.085, 1.36, 0.88, 0.016, 0.018], [0.08, 1.34, 0.92, 0.016, 0.018]]);
    m.pair(4, 6, HAIR, &[[0.14, 0.9, 0.38, 0.075, 0.13], [0.13, 0.5, 0.4, 0.045, 0.052]]);
    m.pair(8, 4, SHIN, &[[0.13, 0.52, 0.4, 0.038, 0.044], [0.13, 0.09, 0.4, 0.032, 0.037]]);
    m.pair(8, 4, HORN, &[[0.13, 0.09, 0.405, 0.04, 0.046], [0.13, 0.0, 0.42, 0.048, 0.058]]);
    m.pair(6, 6, HAIR, &[[0.14, 0.95, -0.48, 0.09, 0.18], [0.14, 0.55, -0.55, 0.045, 0.062]]);
    m.pair(10, 4, SHIN, &[[0.14, 0.57, -0.56, 0.038, 0.05], [0.14, 0.09, -0.52, 0.032, 0.04]]);
    m.pair(10, 4, HORN, &[[0.14, 0.09, -0.515, 0.04, 0.046], [0.14, 0.0, -0.5, 0.048, 0.058]]);
    m.loft(3, 4, HAIR, &[[0.0, 1.06, -0.7, 0.026, 0.03], [0.0, 0.72, -0.8, 0.018, 0.018]]);
    m.loft(12, 4, TUFT, &[[0.0, 0.74, -0.8, 0.02, 0.02], [0.0, 0.6, -0.81, 0.045, 0.045], [0.0, 0.42, -0.81, 0.012, 0.012]]);
    let bones = [
        (1, [0.0, 1.0, 0.44]),
        (2, [0.0, 1.34, 0.77]),
        (3, [0.0, 1.06, -0.7]),
        (4, [0.13, 0.84, 0.38]),
        (6, [0.14, 0.86, -0.48]),
        (8, [0.13, 0.5, 0.4]),
        (10, [0.14, 0.55, -0.55]),
        (12, [0.0, 0.73, -0.8]),
    ];
    m.done(&bones, 0.6, [1.4, 0.0, 0.2])
}

fn dog() -> Model {
    let paint: Coat = Box::new(|tone, p| match tone {
        // Black and white: collar, chest and socks.
        HAIR if p.z > 0.16 && p.y < 0.56 || p.y < 0.34 && p.z.abs() < 0.2 => 0xece7dc,
        HAIR => 0x232124,
        FACE if p.x.abs() < 0.02 || p.z > 0.55 => 0xece7dc,
        FACE => 0x232124,
        SHIN | TUFT => 0xece7dc,
        SKIN => 0x8a5a3a,
        _ => 0x0c0b0c,
    });
    let mut m = Clay::new(paint, 0.1);
    m.loft(
        0,
        8,
        HAIR,
        &[
            [0.0, 0.47, -0.33, 0.08, 0.09],
            [0.0, 0.45, -0.22, 0.125, 0.13],
            [0.0, 0.43, 0.02, 0.13, 0.135],
            [0.0, 0.44, 0.2, 0.13, 0.155],
            [0.0, 0.48, 0.31, 0.08, 0.1],
        ],
    );
    m.loft(1, 6, HAIR, &[[0.0, 0.5, 0.2, 0.1, 0.13], [0.0, 0.6, 0.34, 0.08, 0.09]]);
    m.loft(
        2,
        6,
        FACE,
        &[[0.0, 0.66, 0.3, 0.07, 0.07], [0.0, 0.65, 0.4, 0.075, 0.078], [0.0, 0.62, 0.47, 0.045, 0.045], [0.0, 0.595, 0.6, 0.03, 0.03]],
    );
    m.fine(2, 4, DARK, &[[0.0, 0.61, 0.595, 0.016, 0.014], [0.0, 0.605, 0.62, 0.014, 0.012]]);
    m.pair(2, 4, HAIR, &[[0.045, 0.71, 0.35, 0.026, 0.02], [0.07, 0.79, 0.35, 0.02, 0.014], [0.095, 0.775, 0.39, 0.008, 0.006]]);
    m.fine_pair(2, 4, SKIN, &[[0.038, 0.675, 0.455, 0.01, 0.01], [0.036, 0.668, 0.475, 0.01, 0.01]]);
    m.pair(4, 4, HAIR, &[[0.075, 0.44, 0.2, 0.045, 0.06], [0.075, 0.26, 0.19, 0.03, 0.034]]);
    m.pair(8, 4, SHIN, &[[0.075, 0.28, 0.19, 0.027, 0.03], [0.075, 0.0, 0.21, 0.027, 0.036]]);
    m.pair(6, 4, HAIR, &[[0.08, 0.47, -0.22, 0.05, 0.09], [0.08, 0.26, -0.29, 0.028, 0.036]]);
    m.pair(10, 4, SHIN, &[[0.08, 0.28, -0.3, 0.025, 0.03], [0.08, 0.0, -0.25, 0.027, 0.036]]);
    m.loft(3, 6, HAIR, &[[0.0, 0.52, -0.31, 0.035, 0.035], [0.0, 0.42, -0.46, 0.05, 0.05], [0.0, 0.34, -0.56, 0.045, 0.045]]);
    m.loft(12, 6, TUFT, &[[0.0, 0.35, -0.55, 0.043, 0.043], [0.0, 0.33, -0.67, 0.012, 0.012]]);
    let bones = [
        (1, [0.0, 0.52, 0.24]),
        (2, [0.0, 0.64, 0.33]),
        (3, [0.0, 0.52, -0.31]),
        (4, [0.075, 0.42, 0.2]),
        (6, [0.08, 0.42, -0.22]),
        (8, [0.075, 0.27, 0.19]),
        (10, [0.08, 0.27, -0.29]),
        (12, [0.0, 0.35, -0.55]),
    ];
    m.done(&bones, 0.29, [1.05, 0.1, 0.18])
}

fn cat() -> Model {
    let paint: Coat = Box::new(|tone, p| match tone {
        // Ginger with darker bands.
        HAIR if (p.z * 21.0).rem_euclid(2.0) < 0.8 && p.y > 0.17 => 0xa9561f,
        HAIR => 0xd07a33,
        FACE => 0xd58440,
        SHIN | TUFT => 0xf0e4d0,
        SKIN => 0xd9948a,
        _ => 0x5c8a3a,
    });
    let mut m = Clay::new(paint, 0.08);
    m.loft(
        0,
        6,
        HAIR,
        &[
            [0.0, 0.215, -0.17, 0.04, 0.045],
            [0.0, 0.205, -0.1, 0.062, 0.066],
            [0.0, 0.2, -0.02, 0.064, 0.064],
            [0.0, 0.205, 0.07, 0.058, 0.066],
            [0.0, 0.22, 0.14, 0.04, 0.05],
        ],
    );
    m.loft(1, 6, HAIR, &[[0.0, 0.225, 0.1, 0.042, 0.05], [0.0, 0.265, 0.165, 0.036, 0.04]]);
    m.loft(2, 6, FACE, &[[0.0, 0.29, 0.145, 0.045, 0.045], [0.0, 0.285, 0.2, 0.05, 0.047], [0.0, 0.27, 0.235, 0.028, 0.026]]);
    m.pair(2, 4, HAIR, &[[0.028, 0.32, 0.17, 0.018, 0.01], [0.036, 0.372, 0.168, 0.003, 0.003]]);
    m.fine_pair(2, 4, DARK, &[[0.022, 0.298, 0.214, 0.008, 0.008], [0.022, 0.294, 0.226, 0.008, 0.008]]);
    m.pair(4, 4, HAIR, &[[0.036, 0.2, 0.08, 0.022, 0.03], [0.036, 0.1, 0.08, 0.016, 0.018]]);
    m.pair(8, 4, SHIN, &[[0.036, 0.11, 0.08, 0.014, 0.016], [0.036, 0.0, 0.088, 0.015, 0.02]]);
    m.pair(6, 4, HAIR, &[[0.038, 0.21, -0.11, 0.026, 0.045], [0.038, 0.11, -0.14, 0.015, 0.02]]);
    m.pair(10, 4, SHIN, &[[0.038, 0.12, -0.145, 0.014, 0.016], [0.038, 0.0, -0.12, 0.015, 0.02]]);
    m.loft(3, 4, HAIR, &[[0.0, 0.24, -0.16, 0.016, 0.016], [0.0, 0.32, -0.25, 0.015, 0.015]]);
    m.loft(12, 4, HAIR, &[[0.0, 0.31, -0.245, 0.015, 0.015], [0.0, 0.44, -0.27, 0.013, 0.013]]);
    let bones = [
        (1, [0.0, 0.23, 0.12]),
        (2, [0.0, 0.28, 0.17]),
        (3, [0.0, 0.24, -0.16]),
        (4, [0.036, 0.19, 0.08]),
        (6, [0.038, 0.19, -0.11]),
        (8, [0.036, 0.105, 0.08]),
        (10, [0.038, 0.115, -0.14]),
        (12, [0.0, 0.32, -0.25]),
    ];
    m.done(&bones, 0.13, [1.0, 0.1, 0.07])
}

/// Hens and the rooster. Comb and tail are larger than life: they are what one sees from ten metres.
fn hen(coat: u8, proud: bool) -> Model {
    let colours = match coat {
        0 => [0xece6da, 0xece6da, 0xd9a13a, 0xe0a030, 0xc72f25, 0x120f0e, 0xe2dac9],
        1 => [0x9a4d23, 0xb8662e, 0xd9a13a, 0xe0a030, 0xc72f25, 0x120f0e, 0x5e2e18],
        _ => [0x4a4643, 0x6b6560, 0xc9953a, 0xd29a34, 0xc72f25, 0x0e0c0b, 0x2f2b2a],
    };
    let paint = if proud {
        // A copper neck, a dark breast, and green in the tail.
        plain([0x7a2f1a, 0xd4852e, 0xd9a13a, 0xe0a030, 0xd42a20, 0x120f0e, 0x1f4a3c])
    } else {
        plain(colours)
    };
    let mut m = Clay::new(paint, 0.14);
    m.loft(
        0,
        8,
        HAIR,
        &[
            [0.0, 0.27, -0.15, 0.04, 0.05],
            [0.0, 0.24, -0.08, 0.09, 0.095],
            [0.0, 0.225, 0.02, 0.105, 0.11],
            [0.0, 0.24, 0.1, 0.085, 0.095],
            [0.0, 0.27, 0.155, 0.045, 0.055],
        ],
    );
    let tall = if proud { 0.07 } else { 0.0 };
    m.loft(1, 6, FACE, &[[0.0, 0.26, 0.09, 0.072, 0.075], [0.0, 0.35, 0.14, 0.045, 0.05], [0.0, 0.4 + tall, 0.15, 0.035, 0.036]]);
    m.loft(2, 6, FACE, &[[0.0, 0.42 + tall, 0.115, 0.034, 0.036], [0.0, 0.42 + tall, 0.18, 0.032, 0.032]]);
    m.loft(2, 4, HORN, &[[0.0, 0.415 + tall, 0.18, 0.014, 0.014], [0.0, 0.405 + tall, 0.225, 0.003, 0.003]]);
    let comb = if proud { 1.5 } else { 1.0 };
    m.loft(
        2,
        4,
        SKIN,
        &[
            [0.0, 0.46 + tall, 0.1, 0.008, 0.018 * comb],
            [0.0, 0.475 + tall, 0.14, 0.01, 0.03 * comb],
            [0.0, 0.455 + tall, 0.19, 0.008, 0.016 * comb],
        ],
    );
    m.loft(2, 4, SKIN, &[[0.0, 0.4 + tall, 0.185, 0.012, 0.01], [0.0, 0.36 + tall - 0.02 * comb, 0.18, 0.013, 0.011]]);
    m.fine_pair(2, 4, DARK, &[[0.03, 0.428 + tall, 0.15, 0.006, 0.007], [0.03, 0.428 + tall, 0.163, 0.006, 0.007]]);
    if proud {
        // Long feathers that go up and over.
        for (x, high) in [(0.0, 1.0), (0.03, 0.88), (-0.03, 0.88)] {
            m.loft(
                3,
                4,
                TUFT,
                &[
                    [x * 0.4, 0.28, -0.11, 0.022, 0.05],
                    [x, 0.28 + 0.24 * high, -0.2, 0.018, 0.045],
                    [x * 1.6, 0.28 + 0.27 * high, -0.32, 0.015, 0.035],
                    [x * 2.2, 0.28 + 0.12 * high, -0.42, 0.006, 0.012],
                ],
            );
        }
    } else {
        m.loft(3, 4, TUFT, &[[0.0, 0.28, -0.11, 0.025, 0.05], [0.0, 0.38, -0.21, 0.014, 0.06], [0.0, 0.42, -0.25, 0.008, 0.03]]);
    }
    wings_and_legs(&mut m, [0.095, 0.27, 0.07], 0.23, 0.045, 0.14, if proud { 1.15 } else { 1.0 });
    let bones =
        [(1, [0.0, 0.28, 0.1]), (2, [0.0, 0.4 + tall, 0.14]), (3, [0.0, 0.28, -0.12]), (4, [0.045, 0.14, 0.0]), (6, [0.095, 0.29, 0.02])];
    m.done(&bones, 0.12, [1.55, 0.5, 0.0])
}

/// Folded wings that lie on the sides, thin legs with toes.
fn wings_and_legs(m: &mut Clay, [x, y, z]: [f32; 3], long: f32, foot: f32, leg: f32, wide: f32) {
    m.pair(
        6,
        4,
        TUFT,
        &[
            [x, y - 0.03, z, 0.01, 0.04 * wide],
            [x + 0.012, y - 0.045, z - long * 0.45, 0.012, 0.058 * wide],
            [x - 0.02, y - 0.02, z - long, 0.006, 0.015],
        ],
    );
    m.pair(4, 4, SHIN, &[[foot, leg, 0.0, 0.01 * wide, 0.01 * wide], [foot, 0.0, 0.01, 0.009 * wide, 0.009 * wide]]);
    m.fine_pair(4, 4, SHIN, &[[foot, 0.008, -0.025, 0.012 * wide, 0.006], [foot, 0.006, 0.06, 0.026 * wide, 0.005]]);
}

fn duck(coat: u8) -> Model {
    let colours = match coat {
        // The drake's green head, the brown duck, a white one.
        0 => [0x9a948a, 0x1f5a3c, 0xe08a2a, 0xd9b03a, 0x5a3322, 0x0e0c0b, 0x6f675e],
        1 => [0x8a6a48, 0x7a5c3e, 0xd9822c, 0xb8823a, 0x7d6042, 0x0e0c0b, 0x5f4830],
        _ => [0xf0ede4, 0xf0ede4, 0xe88a26, 0xe8a030, 0xf0ede4, 0x0e0c0b, 0xe0dccf],
    };
    let mut m = Clay::new(plain(colours), 0.1);
    m.loft(
        0,
        8,
        HAIR,
        &[[0.0, 0.2, -0.21, 0.035, 0.03], [0.0, 0.17, -0.12, 0.09, 0.075], [0.0, 0.16, 0.0, 0.11, 0.09], [0.0, 0.17, 0.1, 0.09, 0.085]],
    );
    m.loft(0, 8, SKIN, &[[0.0, 0.17, 0.09, 0.088, 0.083], [0.0, 0.19, 0.165, 0.045, 0.05]]);
    m.loft(1, 6, FACE, &[[0.0, 0.2, 0.11, 0.045, 0.05], [0.0, 0.29, 0.14, 0.032, 0.034], [0.0, 0.34, 0.15, 0.03, 0.03]]);
    m.loft(2, 6, FACE, &[[0.0, 0.355, 0.11, 0.032, 0.034], [0.0, 0.355, 0.17, 0.038, 0.038], [0.0, 0.345, 0.2, 0.024, 0.022]]);
    m.loft(2, 4, HORN, &[[0.0, 0.34, 0.19, 0.02, 0.014], [0.0, 0.325, 0.27, 0.026, 0.008]]);
    m.fine_pair(2, 4, DARK, &[[0.033, 0.367, 0.165, 0.006, 0.007], [0.033, 0.367, 0.18, 0.006, 0.007]]);
    m.loft(3, 4, TUFT, &[[0.0, 0.21, -0.18, 0.045, 0.018], [0.0, 0.245, -0.27, 0.03, 0.008]]);
    wings_and_legs(&mut m, [0.1, 0.22, 0.08], 0.27, 0.05, 0.1, 1.1);
    let bones = [(1, [0.0, 0.22, 0.12]), (2, [0.0, 0.34, 0.14]), (3, [0.0, 0.21, -0.18]), (4, [0.05, 0.1, 0.0]), (6, [0.1, 0.24, 0.03])];
    m.done(&bones, 0.075, [1.2, 0.7, 0.0])
}

fn goose() -> Model {
    let mut m = Clay::new(plain([0xeeece4, 0xf2f0e8, 0xe58a2c, 0xe58a2c, 0xeeece4, 0x0e0c0b, 0xd9d6ca]), 0.08);
    m.loft(
        0,
        8,
        HAIR,
        &[
            [0.0, 0.38, -0.33, 0.05, 0.04],
            [0.0, 0.33, -0.2, 0.13, 0.12],
            [0.0, 0.31, 0.0, 0.17, 0.15],
            [0.0, 0.34, 0.17, 0.13, 0.13],
            [0.0, 0.39, 0.27, 0.07, 0.08],
        ],
    );
    m.loft(1, 6, FACE, &[[0.0, 0.38, 0.2, 0.07, 0.085], [0.0, 0.54, 0.29, 0.042, 0.045], [0.0, 0.76, 0.29, 0.036, 0.038]]);
    m.loft(2, 6, FACE, &[[0.0, 0.79, 0.245, 0.04, 0.042], [0.0, 0.785, 0.33, 0.045, 0.045], [0.0, 0.775, 0.37, 0.03, 0.03]]);
    m.loft(2, 4, HORN, &[[0.0, 0.785, 0.355, 0.026, 0.026], [0.0, 0.755, 0.46, 0.016, 0.01]]);
    m.fine_pair(2, 4, DARK, &[[0.04, 0.8, 0.32, 0.007, 0.008], [0.04, 0.8, 0.337, 0.007, 0.008]]);
    m.loft(3, 4, TUFT, &[[0.0, 0.38, -0.29, 0.06, 0.022], [0.0, 0.42, -0.42, 0.04, 0.008]]);
    wings_and_legs(&mut m, [0.15, 0.41, 0.15], 0.46, 0.075, 0.2, 1.7);
    let bones = [(1, [0.0, 0.42, 0.24]), (2, [0.0, 0.76, 0.28]), (3, [0.0, 0.38, -0.29]), (4, [0.075, 0.2, 0.0]), (6, [0.15, 0.44, 0.05])];
    m.done(&bones, 0.16, [1.6, 0.4, 0.0])
}
