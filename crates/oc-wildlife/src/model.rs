//! From the tables in [`shapes`](crate::shapes) to faces: tapered bars on joints, the way the city's other animals are built.

use crate::{
    creature::{Kind, Rig},
    shapes::{Bar, Four, MARKS, Table, table},
};
use glam::{Vec2, Vec3, Vec3A};

/// Four legs: 0 body, 1 neck, 2 head, 3 tail, 4 and 5 front thighs, 6 and 7 hind thighs, 8 to 11 the legs under them, 12 throat,
/// 13 the tip of the tail. Snakes: 0 the head, then one behind the other. Insects: 0 body, 2 to 5 wings.
pub const JOINTS: usize = 14;
/// The material's code for what shines by itself.
const GLOW: u8 = 13;

/// Four corners in the order that looks outward. As small as a line of the processor's cache: thousands are read in each frame.
#[derive(Clone, Copy, Debug)]
pub struct Face {
    pub corners: [Vec3; 4],
    pub normal: Vec3,
    pub colour: [u8; 4],
}

/// What hangs stiffly on one joint. Its places are seen from the joint.
#[derive(Clone, Debug, Default)]
pub struct Part {
    pub joint: usize,
    pub faces: Vec<Face>,
}

/// The measures the poses need.
#[derive(Clone, Copy, Debug, Default)]
pub struct Frame {
    /// Height of the hips, and where they are behind the middle.
    pub hip: f32,
    pub back: f32,
    /// Height of the belly, the middle and the back of the body, and half its width.
    pub belly: f32,
    pub middle: f32,
    pub top: f32,
    pub wide: f32,
    /// How far the neck goes down until the nose is at the ground.
    pub graze: f32,
    /// How far the whole animal bows for that.
    pub bow: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Model {
    /// Parent and place of each joint in the resting animal.
    pub bones: Vec<(usize, Vec3A)>,
    pub near: Vec<Part>,
    /// What is left of it from far away.
    pub far: Vec<Part>,
    /// Rolled up.
    pub ball: Option<Part>,
    pub frame: Frame,
}

fn colour(hex: u32, code: u8) -> [u8; 4] {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, code]
}

impl Part {
    /// A face in the order that looks outward; one without a size is left out.
    pub fn face(&mut self, corners: [Vec3; 4], paint: [u8; 4]) {
        let [a, b, c, d] = corners;
        let normal = (c - a).cross(d - b);
        if normal.length_squared() > 1e-16 {
            self.faces.push(Face { corners, normal: normal.normalize(), colour: paint });
        }
    }

    /// A tapered bar from one end to the other. Its ends are cut straight across the axis it mostly runs along, so that the next
    /// bar fits on without a gap; what is above is its upper side.
    pub fn bar(&mut self, a: Vec3, half_a: Vec2, b: Vec3, half_b: Vec2, [over, side, under]: [[u8; 4]; 3]) {
        let way = b - a;
        let size = way.abs();
        let (axis, wide) = if size.y > size.x.max(size.z) {
            (Vec3::Y * way.y.signum(), Vec3::X)
        } else if size.x > size.z {
            (Vec3::X * way.x.signum(), Vec3::NEG_Z * way.x.signum())
        } else {
            (Vec3::Z * way.z.signum(), Vec3::X * way.z.signum())
        };
        let high = axis.cross(wide);
        let low = |x: f32, y: f32| a + wide * half_a.x * x + high * half_a.y * y;
        let far = |x: f32, y: f32| b + wide * half_b.x * x + high * half_b.y * y;
        self.face([low(1.0, -1.0), low(1.0, 1.0), far(1.0, 1.0), far(1.0, -1.0)], side);
        self.face([low(-1.0, -1.0), far(-1.0, -1.0), far(-1.0, 1.0), low(-1.0, 1.0)], side);
        self.face([low(-1.0, 1.0), far(-1.0, 1.0), far(1.0, 1.0), low(1.0, 1.0)], over);
        self.face([low(-1.0, -1.0), low(1.0, -1.0), far(1.0, -1.0), far(-1.0, -1.0)], under);
        self.face([far(-1.0, -1.0), far(1.0, -1.0), far(1.0, 1.0), far(-1.0, 1.0)], side);
        self.face([low(-1.0, -1.0), low(-1.0, 1.0), low(1.0, 1.0), low(1.0, -1.0)], side);
    }

    /// An upright box by its centre and full size, in one colour with a code of the material.
    pub fn block(&mut self, centre: Vec3, size: Vec3, hex: u32, code: u8) {
        let (half, paint) = (size / 2.0, colour(hex, code));
        let foot = centre - Vec3::Y * half.y;
        // The upper side of an upright bar is a side wall of it: all are alike here.
        self.box_up(foot, half, size.y, paint);
    }
    fn box_up(&mut self, foot: Vec3, half: Vec3, high: f32, paint: [u8; 4]) {
        let p = |x: f32, y: f32, z: f32| foot + Vec3::new(x * half.x, y * high, z * half.z);
        self.face([p(-1.0, 1.0, -1.0), p(-1.0, 1.0, 1.0), p(1.0, 1.0, 1.0), p(1.0, 1.0, -1.0)], paint);
        self.face([p(-1.0, 0.0, -1.0), p(1.0, 0.0, -1.0), p(1.0, 0.0, 1.0), p(-1.0, 0.0, 1.0)], paint);
        self.face([p(-1.0, 0.0, 1.0), p(1.0, 0.0, 1.0), p(1.0, 1.0, 1.0), p(-1.0, 1.0, 1.0)], paint);
        self.face([p(1.0, 0.0, -1.0), p(-1.0, 0.0, -1.0), p(-1.0, 1.0, -1.0), p(1.0, 1.0, -1.0)], paint);
        self.face([p(1.0, 0.0, 1.0), p(1.0, 0.0, -1.0), p(1.0, 1.0, -1.0), p(1.0, 1.0, 1.0)], paint);
        self.face([p(-1.0, 0.0, -1.0), p(-1.0, 0.0, 1.0), p(-1.0, 1.0, 1.0), p(-1.0, 1.0, -1.0)], paint);
    }
}

/// The same joint on the other side.
fn twin(kind: Kind, joint: u8) -> u8 {
    let paired = match kind.rig() {
        Rig::Insect => (2..=5).contains(&joint),
        Rig::Snake => false,
        _ => (4..=11).contains(&joint),
    };
    if paired { joint ^ 1 } else { joint }
}

type Ring = [f32; 4];
/// From one ring of the body, the neck or the tail (z, y, half width, half height) to the next.
fn between(joint: u8, a: Ring, b: Ring, paint: [u8; 3]) -> Bar {
    Bar(joint, [0.0, a[1], a[0]], [a[2], a[3]], [0.0, b[1], b[0]], [b[2], b[3]], paint)
}
fn middle(a: Ring, b: Ring, t: f32) -> Ring {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// All bars of a four-legged animal.
fn four(f: &Four, antlers: bool) -> Vec<Bar> {
    let mut out: Vec<Bar> = f.body.windows(2).map(|r| between(0, r[0], r[1], [0, 1, 2])).collect();
    out.push(between(1, f.neck[0], f.neck[1], [0, 1, f.throat]));
    let [skull, brow, nose] = f.head;
    out.push(between(2, skull, brow, [0, 1, f.throat]));
    out.push(between(2, brow, nose, [f.muzzle, f.muzzle, f.throat]));
    // The tip of the nose, and the eyes.
    let tip = [nose[0] + nose[3] * 0.5, nose[1] + nose[3] * 0.3, nose[2] * 0.75, nose[3] * 0.6];
    out.push(between(2, [nose[0] - nose[3] * 0.3, tip[1], tip[2], tip[3]], tip, [4, 4, 4]));
    let (eye, wide) = (brow[3] * 0.26, brow[2] * 0.96);
    out.push(Bar(
        2,
        [wide, brow[1] + brow[3] * 0.35, brow[0]],
        [eye * 0.5, eye],
        [wide * 0.92, brow[1] + brow[3] * 0.3, brow[0] + 2.0 * eye],
        [eye * 0.5, eye],
        [4, 4, 4],
    ));
    let e = &f.ear;
    out.push(Bar(2, e.0, e.1, e.2, e.3, [e.4; 3]));
    let [root, bend, end] = f.tail;
    let t = f.tail_paint;
    if f.rings {
        for i in 0..4 {
            let (from, to, joint) = if i < 2 { (root, bend, 3) } else { (bend, end, 13) };
            let half = (i % 2) as f32 * 0.5;
            out.push(between(joint, middle(from, to, half), middle(from, to, half + 0.5), [if i % 2 == 0 { t[0] } else { 4 }; 3]));
        }
    } else {
        let last = middle(bend, end, 0.55);
        out.push(between(3, root, bend, [t[0], t[0], t[2]]));
        out.push(between(13, bend, last, [t[0], t[0], t[2]]));
        out.push(between(13, last, end, [t[1], t[1], t[2]]));
    }
    let [thigh, knee, ankle] = f.thick;
    for (hind, (x, z)) in [(0, f.front), (2, f.hind)] {
        // A hind leg is thicker above, and its heel stands back.
        let (more, heel): (f32, f32) = if hind == 0 { (1.0, 0.0) } else { (1.35, -f.hock) };
        let (hip, bent) = ([x, f.top, z], [x, f.knee, z + heel]);
        out.push(Bar(4 + hind, hip, [thigh * more.min(1.15), thigh * more * 1.25], bent, [knee, knee * more], [1, 1, 1]));
        out.push(Bar(8 + hind, bent, [knee, knee], [x, f.foot.1 * 0.3, z + heel * 0.3], [ankle, ankle], [3, 3, 3]));
        let long = if hind == 0 { f.foot.1 } else { f.foot.1 * f.long_feet };
        let (y, z) = (f.foot.0 * 0.42, z + heel * 0.3);
        out.push(Bar(8 + hind, [x, y, z - ankle], [f.foot.0, y], [x, y * 0.9, z + long], [f.foot.0 * 0.9, y * 0.8], [f.hoof; 3]));
    }
    out.extend(f.more);
    if antlers {
        out.extend(f.antlers);
    }
    out
}

/// The same from far away, in twelve bars.
fn four_far(f: &Four) -> Vec<Bar> {
    let (first, last) = (f.body[0], f.body[f.body.len() - 1]);
    let big = f.body.iter().fold([0.0f32; 2], |b, r| [b[0].max(r[2]), b[1].max(r[3])]);
    let middle = f.body[f.body.len() / 2];
    let middle = [middle[0], middle[1], big[0], big[1]];
    let leg = |joint: u8, (x, z): (f32, f32)| {
        Bar(joint, [x, f.top, z], [f.thick[0], f.thick[0] * 1.2], [x, 0.0, z], [f.thick[2] * 1.2, f.thick[2] * 1.2], [1, 3, 3])
    };
    vec![
        between(0, first, middle, [0, 1, 2]),
        between(0, middle, last, [0, 1, 2]),
        between(1, f.neck[0], f.neck[1], [0, 1, f.throat]),
        between(2, f.head[0], f.head[2], [0, f.muzzle, f.throat]),
        between(3, f.tail[0], f.tail[1], [f.tail_paint[0]; 3]),
        between(13, f.tail[1], f.tail[2], [f.tail_paint[1]; 3]),
        leg(4, f.front),
        leg(6, f.hind),
    ]
}

fn bones_of(f: &Four) -> Vec<(u8, [f32; 3])> {
    let ring = |r: Ring| [0.0, r[1], r[0]];
    let (front, hind) = (f.front, f.hind);
    let heel = hind.1 - f.hock;
    vec![
        (0, [0.0; 3]),
        (0, ring(f.neck[0])),
        (1, ring(f.neck[1])),
        (0, ring(f.tail[0])),
        (0, [front.0, f.top, front.1]),
        (0, [-front.0, f.top, front.1]),
        (0, [hind.0, f.top, hind.1]),
        (0, [-hind.0, f.top, hind.1]),
        (4, [front.0, f.knee, front.1]),
        (5, [-front.0, f.knee, front.1]),
        (6, [hind.0, f.knee, heel]),
        (7, [-hind.0, f.knee, heel]),
        (2, ring(f.neck[1])),
        (3, ring(f.tail[1])),
    ]
}

/// The turn of the neck that brings the nose to the ground, and how far the animal has to bow if it is too short for that.
fn graze(f: &Four) -> (f32, f32) {
    let (pivot, nose) = (f.neck[0], f.head[2]);
    let (dz, dy) = (nose[0] - pivot[0], nose[1] - pivot[1]);
    let low = |a: f32| pivot[1] + dy * a.cos() - dz * a.sin() - nose[3] - 0.03 * f.top;
    // The nose stays before the feet.
    let most = 1.15 + dy.atan2(dz);
    let neck = (0..=40).map(|i| i as f32 * 0.05).find(|a| low(*a) < 0.0).unwrap_or(most).min(most);
    (neck, (low(neck) / (pivot[0] + 0.4 * dz.hypot(dy))).clamp(0.0, 0.24))
}

fn frame(f: &Four) -> Frame {
    let rings = || f.body.iter();
    let belly = rings().map(|r| r[1] - r[3]).fold(f32::MAX, f32::min);
    let top = rings().map(|r| r[1] + r[3]).fold(0.0, f32::max);
    let wide = rings().map(|r| r[2]).fold(0.0, f32::max);
    let (neck, bow) = graze(f);
    Frame { hip: f.top, back: f.hind.1, belly, middle: (belly + top) / 2.0, top, wide, graze: neck, bow }
}

impl Model {
    pub fn new(kind: Kind, coat: u8) -> Model {
        let (shape, coats) = table(kind);
        let paint = &coats[usize::from(coat % 4)];
        let (bones, near, far, ball, frame) = match shape {
            Table::Four(f) => (bones_of(f), four(f, coat.is_multiple_of(4)), four_far(f), f.ball, frame(f)),
            Table::Bars { bones, bars, frame } => (bones.to_vec(), bars.to_vec(), bars.to_vec(), &[][..], frame),
        };
        let bones: Vec<(usize, Vec3A)> = bones.iter().map(|(p, at)| (usize::from(*p), Vec3A::from(*at))).collect();
        let build = |bars: &[Bar]| {
            let mut parts: Vec<Part> = Vec::new();
            for Bar(joint, a, half_a, b, half_b, marks) in bars {
                let sides: &[f32] = if a[0] + b[0] > 0.004 { &[1.0, -1.0] } else { &[1.0] };
                for side in sides {
                    let joint = usize::from(if *side < 0.0 { twin(kind, *joint) } else { *joint });
                    let found = parts.iter().position(|p| p.joint == joint).unwrap_or_else(|| {
                        parts.push(Part { joint, faces: Vec::new() });
                        parts.len() - 1
                    });
                    let place = |p: &[f32; 3]| Vec3::new(p[0] * side, p[1], p[2]) - Vec3::from(bones[joint].1);
                    // The mark after the last one is the last colour, shining.
                    let colours = marks.map(|i| {
                        let i = usize::from(i);
                        if i == MARKS { colour(paint[MARKS - 1], GLOW) } else { colour(paint[i], 0) }
                    });
                    parts[found].bar(place(a), Vec2::from(*half_a), place(b), Vec2::from(*half_b), colours);
                }
            }
            parts
        };
        let ball = build(ball).pop();
        Model { near: build(&near), far: build(&far), ball, bones, frame }
    }
}
