//! Sews a person: a near body of a few hundred triangles and a far one of about seventy. Written for a body of 1.78 m and scaled.

use crate::{
    eyes,
    looks::{Cut, Diver, Extra, Hat, HatShape, Legs, Looks, Top},
    more::{Beard, Feet, Mask, mix},
    rig::{ARM, CHEST, Frame, HEAD, HIPS, LEG, SIDE, SPINE},
    sculpt::*,
};
use glam::{Quat, Vec2, Vec3};

mod more;

/// Height, half width, half depth, how far forward.
type Outline = [(f32, f32, f32, f32)];

const MAN: &Outline = &[
    (0.85, 0.150, 0.102, 0.000),
    (0.93, 0.162, 0.112, -0.004),
    (1.03, 0.150, 0.102, 0.000),
    (1.12, 0.154, 0.106, 0.004),
    (1.25, 0.182, 0.120, 0.004),
    (1.36, 0.200, 0.118, -0.002),
    (1.435, 0.176, 0.096, -0.008),
    (1.49, 0.070, 0.064, -0.008),
];
const WOMAN: &Outline = &[
    (0.85, 0.156, 0.106, 0.000),
    (0.93, 0.172, 0.120, -0.006),
    (1.03, 0.138, 0.094, 0.000),
    (1.12, 0.134, 0.094, 0.004),
    (1.25, 0.158, 0.126, 0.014),
    (1.36, 0.174, 0.108, 0.000),
    (1.435, 0.152, 0.088, -0.006),
    (1.49, 0.060, 0.058, -0.008),
];
const LEG_OUTLINE: &Outline = &[
    (0.05, 0.042, 0.046, -0.004),
    (0.14, 0.042, 0.046, -0.006),
    (0.36, 0.056, 0.060, -0.012),
    (0.50, 0.058, 0.062, 0.005),
    (0.70, 0.074, 0.082, 0.002),
    (0.92, 0.088, 0.098, -0.002),
];
const ARM_OUTLINE: &Outline = &[
    (0.88, 0.028, 0.032, 0.0),
    (1.04, 0.040, 0.042, 0.0),
    (1.14, 0.042, 0.044, -0.003),
    (1.30, 0.051, 0.054, 0.0),
    (1.40, 0.058, 0.063, 0.0),
    (1.458, 0.030, 0.042, 0.0),
];
const SKULL: &Outline = &[
    (1.533, 0.044, 0.050, 0.030),
    (1.575, 0.066, 0.076, 0.014),
    (1.640, 0.077, 0.094, 0.004),
    (1.700, 0.079, 0.098, 0.000),
    (1.760, 0.066, 0.084, -0.006),
    (1.790, 0.034, 0.046, -0.008),
];
/// Heads are drawn a little too large, so that a face is more than two dots.
const HEAD_SCALE: f32 = 1.10;
const NECK: f32 = 1.495;

fn outline(of: &Outline, y: f32) -> (f32, f32, f32) {
    let i = of.iter().position(|o| o.0 >= y).unwrap_or(of.len() - 1).max(1);
    let (a, b) = (of[i - 1], of[i]);
    let t = ((y - a.0) / (b.0 - a.0)).clamp(0.0, 1.0);
    let mix = |a: f32, b: f32| a + (b - a) * t;
    (mix(a.1, b.1), mix(a.2, b.2), mix(a.3, b.3))
}

/// The share of the upper bone's neighbour at a height: 0 above the joint, 1 below it.
fn below(y: f32, joint: f32) -> f32 {
    ((joint - y) / 0.10 + 0.5).clamp(0.0, 1.0)
}

fn torso_skin(y: f32) -> Skin {
    match y {
        y if y < 1.105 => Skin::between(SPINE, HIPS, below(y, 1.03)),
        y if y < 1.45 => Skin::between(CHEST, SPINE, below(y, 1.18)),
        _ => Skin::between(CHEST, HEAD, 0.3),
    }
}

fn leg_skin(i: usize, y: f32) -> Skin {
    match y {
        y if y > 0.9 => Skin::between(LEG[i], HIPS, 0.4),
        y => Skin::between(LEG[i], LEG[i] + 1, below(y, 0.50)),
    }
}

/// The colour of a hand, or of the glove on it.
pub(crate) fn hand_colour(l: &Looks) -> u32 {
    l.more.gloves.unwrap_or(if l.top == Top::Turnout { 0x2a2b30 } else { l.skin })
}

fn arm_skin(i: usize, y: f32) -> Skin {
    match y {
        y if y > 1.45 => Skin::between(ARM[i], CHEST, 0.5),
        y => Skin::between(ARM[i], ARM[i] + 1, below(y, 1.14)),
    }
}

/// How the clothes sit: which part has which colour.
struct Wear {
    /// Up to here the torso shows the legs' cloth.
    hem: f32,
    belt: Option<u32>,
    /// The front panel of an open jacket.
    open: Option<u32>,
    collar: Option<u32>,
    /// Bare arms start here.
    sleeve: f32,
    /// The skirt of a coat or dress ends here.
    skirt: Option<f32>,
    thick: f32,
    /// A bright band round the chest and the sleeves.
    band: bool,
}

fn wear(l: &Looks) -> Wear {
    let plain = Wear { hem: 0.0, belt: None, open: None, collar: None, sleeve: 0.0, skirt: None, thick: 0.004, band: false };
    let dark = shade(l.leg_cloth, 0.6);
    let mut w = match l.top {
        Top::Tee => Wear { hem: 0.905, sleeve: 1.21, ..plain },
        Top::Polo => Wear { hem: 0.905, sleeve: 1.21, collar: Some(shade(l.cloth, 0.86)), ..plain },
        Top::Sweater => Wear { hem: 0.905, collar: Some(shade(l.cloth, 0.88)), thick: 0.013, ..plain },
        Top::Swim => Wear { hem: 0.905, thick: 0.002, ..plain },
        Top::Tank => Wear { hem: 0.905, sleeve: 2.0, thick: 0.0, ..plain },
        Top::Shirt => Wear { hem: 0.97, belt: Some(dark), collar: Some(shade(l.cloth, 1.12)), ..plain },
        Top::Jacket => Wear { hem: 0.905, open: Some(l.under), collar: Some(shade(l.cloth, 0.8)), thick: 0.016, ..plain },
        Top::Hoodie => Wear { hem: 0.905, thick: 0.018, ..plain },
        Top::Suit => Wear { open: Some(l.under), collar: Some(l.under), thick: 0.010, ..plain },
        Top::Vest => Wear { hem: 0.905, open: Some(l.under), thick: 0.022, ..plain },
        Top::Coat => Wear { open: Some(l.under), collar: Some(shade(l.cloth, 0.8)), skirt: Some(0.56), thick: 0.016, ..plain },
        Top::Dress => Wear { sleeve: 1.24, skirt: Some(0.58), thick: 0.002, belt: Some(l.trim), ..plain },
        Top::Uniform => Wear { hem: 0.97, belt: Some(0x17181c), collar: Some(shade(l.cloth, 0.85)), thick: 0.008, ..plain },
        Top::Turnout => Wear { collar: Some(shade(l.cloth, 0.75)), thick: 0.018, band: true, ..plain },
        Top::Field => Wear { hem: 0.97, belt: Some(shade(l.cloth, 0.6)), collar: Some(shade(l.under, 0.9)), thick: 0.026, ..plain },
    };
    if l.legs == Legs::Skirt && w.skirt.is_none() {
        w.skirt = Some(0.60);
    }
    if l.more.long && w.skirt.is_some() && l.top != Top::Coat {
        w.skirt = Some(0.38);
    }
    w
}

struct Tailor<'a> {
    s: Sculpt,
    l: &'a Looks,
    w: Wear,
    shoulders: f32,
    hips: f32,
}

/// Half the distance between the shoulder and between the hip joints.
fn widths(l: &Looks) -> (f32, f32) {
    let (s, h) = if l.woman { (0.162, 0.098) } else { (0.186, 0.092) };
    (s + 0.012 * (l.build - 0.4), h + 0.010 * (l.build - 0.4))
}

pub fn frame(l: &Looks) -> Frame {
    let (shoulders, hips) = widths(l);
    Frame::new(l.size, shoulders, hips)
}

const TORSO_BOXY: f32 = 0.78;
const HEAD_BOXY: f32 = 0.60;
/// How far out the flat front of a tube of eight sides is.
fn front(boxy: f32) -> f32 {
    0.924f32.powf(boxy)
}

impl Tailor<'_> {
    fn torso(&self, y: f32) -> (f32, f32, f32) {
        let (x, z, ahead) = outline(if self.l.woman { WOMAN } else { MAN }, y);
        let b = self.l.build - 0.4;
        // A heavy body is heaviest at the belly.
        let belly = (1.0 - ((y - 1.08) / 0.24).powi(2)).max(0.0) * b.max(0.0);
        let thick = if y > self.w.hem { self.w.thick } else { 0.0 };
        (x * (1.0 + 0.16 * b) + 0.045 * belly + thick, z * (1.0 + 0.14 * b) + 0.075 * belly + thick, ahead + 0.040 * belly)
    }

    fn torso_ring(&self, y: f32) -> Ring {
        let (x, z, ahead) = self.torso(y);
        Ring::new(Vec3::new(0.0, y, ahead), x, z, torso_skin(y))
    }

    fn arm_ring(&self, i: usize, y: f32) -> Ring {
        let (x, z, ahead) = outline(ARM_OUTLINE, y);
        let k = (if self.l.woman { 0.86 } else { 1.0 }) * (1.0 + 0.22 * (self.l.build - 0.4));
        let cloth = if y > self.w.sleeve { 0.4 * self.w.thick + 0.006 } else { 0.0 };
        // The top leans in, so that shoulder and neck are one slope.
        let inward = 0.034 * ((y - 1.40) / 0.058).clamp(0.0, 1.0);
        Ring::new(Vec3::new(SIDE[i] * (self.shoulders - inward), y, ahead - 0.005), x * k + cloth, z * k + cloth, arm_skin(i, y))
    }

    fn leg_ring(&self, i: usize, y: f32, cloth: bool) -> Ring {
        let (x, z, ahead) = outline(LEG_OUTLINE, y);
        let k = (if self.l.woman { 0.94 } else { 1.0 }) * (1.0 + 0.24 * (self.l.build - 0.4));
        // Trousers fall straight from the knee.
        let cloth = if cloth { 0.006 + 0.012 * ((0.5 - y) / 0.4).clamp(0.0, 1.0) } else { 0.0 };
        Ring::new(Vec3::new(SIDE[i] * self.hips, y, ahead), x * k + cloth, z * k + cloth, leg_skin(i, y))
    }

    /// A flat strip on the front (or back) of the torso, `off` over the cloth.
    fn strip(&mut self, behind: bool, x: f32, half: f32, ys: &[f32], off: f32, colour: u32) {
        let way = if behind { -1.0 } else { 1.0 };
        let at = |t: &Self, y: f32| {
            let (_, z, ahead) = t.torso(y);
            Vec3::new(x, y, ahead + way * (z * front(TORSO_BOXY) + off))
        };
        for pair in ys.windows(2) {
            let (low, high) = (at(self, pair[0]), at(self, pair[1]));
            self.s.plate((low + high) / 2.0, Vec3::X * half * way, (high - low) / 2.0, torso_skin((pair[0] + pair[1]) / 2.0), colour);
        }
    }

    fn trunk(&mut self) {
        let (l, bands) = (self.l, self.w.band);
        let mut cuts = vec![0.85, 0.95, 1.00, 1.14, 1.29, 1.42, 1.49];
        if bands {
            cuts = vec![0.85, 0.90, 0.95, 1.10, 1.20, 1.26, 1.42, 1.49];
        }
        let w = &self.w;
        let (hem, belt, open) = (w.hem, w.belt, w.open);
        let rings: Vec<Ring> = cuts.iter().map(|&y| self.torso_ring(y)).collect();
        let paint = |i: usize, k: usize| {
            let y: f32 = (cuts[i] + cuts[i + 1]) / 2.0;
            Some(match y {
                y if bands && ((0.90..0.95).contains(&y) || (1.20..1.26).contains(&y)) => l.trim,
                y if (0.95..1.0).contains(&y) && belt.is_some() => belt.unwrap_or(0),
                y if y < hem => l.leg_cloth,
                y if k == 0 && y > 0.95 && open.is_some() => open.unwrap_or(0),
                y if y > 1.42 && l.top == Top::Field => l.under,
                y if y > 1.42 && matches!(l.top, Top::Tee | Top::Tank | Top::Dress) => {
                    if l.top == Top::Tee {
                        l.cloth
                    } else {
                        l.skin
                    }
                }
                _ => l.cloth,
            })
        };
        self.s.tube(&rings, 8, TORSO_BOXY, paint);
        // Seen from below when somebody lies on the back or kicks.
        self.s.lid(&rings[0], 8, TORSO_BOXY, false, l.leg_cloth);
    }

    fn arms(&mut self) {
        let l = self.l;
        for i in 0..2 {
            let sleeve = self.w.sleeve;
            let band = if l.top == Top::Uniform || self.w.band { 1.27..1.31 } else { 9.0..9.0 };
            let cuts: &[f32] = match sleeve {
                _ if band.start < 2.0 => &[1.458, 1.40, 1.31, 1.27, 1.14, 0.89],
                s if s > 1.2 && s < 1.3 => &[1.458, 1.40, s, 1.14, 0.89],
                _ => &[1.458, 1.40, 1.28, 1.14, 0.89],
            };
            let rings: Vec<Ring> = cuts.iter().map(|&y| self.arm_ring(i, y)).collect();
            let vest = matches!(l.top, Top::Vest | Top::Field);
            let paint = |j: usize, _: usize| {
                let y: f32 = (cuts[j] + cuts[j + 1]) / 2.0;
                Some(match y {
                    y if band.contains(&y) => l.trim,
                    _ if vest => l.under,
                    y if y > sleeve => l.cloth,
                    _ => l.skin,
                })
            };
            self.s.tube(&rings, 5, 1.0, paint);
            // The lower end is open but for the hand, which in first person is a narrower one.
            self.s.lid(&rings[rings.len() - 1], 5, 1.0, false, paint(rings.len() - 2, 0).map_or(l.skin, |c| shade(c, 0.62)));
            self.s.lid(
                &rings[0],
                5,
                1.0,
                true,
                if sleeve > 1.9 {
                    l.skin
                } else if vest {
                    l.under
                } else {
                    l.cloth
                },
            );
            // A mitten with a thumb; the grip is made by squeezing its bone.
            let (side, hand) = (SIDE[i], Skin::on(ARM[i] + 2));
            let glove = hand_colour(l);
            let wrist = Vec3::new(side * self.shoulders, 0.892, -0.005);
            let k = if l.woman { 0.88 } else { 1.0 };
            let (low, high) = (Vec2::new(0.034, 0.066) * k, Vec2::new(0.044, 0.072) * k);
            self.s.block(wrist - Vec3::Y * 0.165, low, high, 0.165, 0.0, Quat::IDENTITY, hand, ALL & !TOP, glove);
            let thumb = wrist + Vec3::new(-side * 0.006, -0.105, 0.046);
            self.s.block(
                thumb,
                Vec2::splat(0.022),
                Vec2::splat(0.030),
                0.075,
                -0.022,
                Quat::IDENTITY,
                hand,
                FRONT | LEFT | RIGHT | UNDER,
                shade(glove, 0.93),
            );
        }
    }

    fn feet(&mut self) {
        let l = self.l;
        for (i, side) in SIDE.into_iter().enumerate() {
            let hidden = self.w.skirt.is_some();
            let cloth = l.legs == Legs::Trousers && !(l.top == Top::Dress);
            let boots = l.top == Top::Field;
            let cuts: &[f32] = match (l.legs, hidden) {
                _ if boots => &[0.92, 0.70, 0.50, 0.27, 0.24, 0.07],
                (Legs::Shorts, _) => &[0.92, 0.71, 0.56, 0.50, 0.34, 0.07],
                (_, true) => &[0.74, 0.50, 0.34, 0.07],
                _ => &[0.92, 0.70, 0.50, 0.34, 0.07],
            };
            let wide = |y: f32| if boots { y > 0.25 } else { cloth || l.legs == Legs::Shorts && y > 0.55 };
            let rings: Vec<Ring> = cuts.iter().map(|&y| self.leg_ring(i, y, wide(y))).collect();
            let paint = |j: usize, _: usize| {
                let y: f32 = (cuts[j] + cuts[j + 1]) / 2.0;
                Some(match y {
                    y if boots && y < 0.25 => l.shoe,
                    y if cloth || l.legs == Legs::Shorts && y > 0.56 => l.leg_cloth,
                    _ => l.skin,
                })
            };
            self.s.tube(&rings, 6, 0.9, paint);
            let (foot, at) = (Skin::on(LEG[i] + 2), Vec3::new(side * self.hips, 0.0, 0.052));
            let k = if l.woman { 0.90 } else { 1.0 };
            let sole = Vec2::new(0.098, 0.275) * k;
            let shoe = if l.more.feet == Feet::Sandals { l.skin } else { l.shoe };
            self.s.block(at, sole, sole, 0.026, 0.0, Quat::IDENTITY, foot, ALL & !TOP, l.sole);
            let toe = at + Vec3::Y * 0.026;
            self.s.block(toe, sole * 0.97, Vec2::new(0.074, 0.130) * k, 0.084, -0.052, Quat::IDENTITY, foot, ALL & !UNDER, shoe);
        }
    }

    fn skirt(&mut self) {
        let Some(end) = self.w.skirt else { return };
        let l = self.l;
        let (x, z, ahead) = self.torso(0.95);
        let coat = l.top == Top::Coat;
        let wide = if coat { 0.012 } else { 0.035 };
        let legs = [HIPS, LEG[0], LEG[1]];
        let ring = |y: f32, out: f32, over: f32| Ring {
            at: Vec3::new(0.0, y, ahead),
            half: Vec2::new(x + out, z + out * 1.2),
            skin: Hang::Over(legs, over),
        };
        let rings = [ring(0.965, 0.006, 0.0), ring(0.80, wide * 0.7 + 0.010, 0.55), ring(end, wide + 0.012, 0.9)];
        let colour = if coat || l.top == Top::Dress { l.cloth } else { l.leg_cloth };
        self.s.tube(&rings, 8, TORSO_BOXY, |_, k| (!coat || k != 0).then_some(colour));
    }

    fn skull(&self, y: f32, off: f32) -> Ring {
        let (x, z, ahead) = outline(SKULL, y);
        let k = HEAD_SCALE * if self.l.woman { 0.95 } else { 1.0 };
        let at = Vec3::new(0.0, NECK + (y - NECK) * k, ahead * k);
        let skin = if y < 1.5 { Skin::between(HEAD, CHEST, 0.6) } else { Skin::on(HEAD) };
        Ring::new(at, x * k + off, z * k + off, skin)
    }

    /// A point on the front of the face.
    fn face(&self, x: f32, y: f32, off: f32) -> Vec3 {
        let r = self.skull(y, 0.0);
        Vec3::new(x * HEAD_SCALE, r.at.y, r.at.z + r.half.y * front(HEAD_BOXY) + off)
    }

    fn head(&mut self) {
        let l = self.l;
        let on = Skin::on(HEAD);
        let neck = [(1.44, 0.056, CHEST), (1.575, 0.050, HEAD)].map(|(y, r, bone)| {
            let r = if l.woman { r * 0.85 } else { r };
            Ring::new(Vec3::new(0.0, y, -0.006), r, r, Skin::on(bone))
        });
        if let Some(colour) = l.more.scarf {
            let ahead = self.torso(1.49).2;
            let k = if l.woman { 0.90 } else { 1.0 };
            let ring = |y: f32, r: f32, skin: Skin| Ring::new(Vec3::new(0.0, y, ahead), r * k, r * k, skin);
            let low = Skin::between(CHEST, HEAD, 0.3);
            let wool = [ring(1.455, 0.104, low), ring(1.522, 0.108, low), ring(1.575, 0.062, on)];
            self.s.tube(&wool, 6, 1.0, |i, _| Some(if i == 0 { shade(colour, 0.88) } else { colour }));
        } else {
            self.s.tube(&neck, 5, 1.0, |_, _| Some(shade(l.skin, 0.90)));
        }

        let bare = matches!(l.cut, Cut::Bald | Cut::Buzz | Cut::Mohawk) && l.hat.is_none();
        let cuts: &[f32] = if bare { &[1.533, 1.575, 1.640, 1.700, 1.760, 1.790] } else { &[1.533, 1.575, 1.640, 1.712] };
        let rings: Vec<Ring> = cuts.iter().map(|&y| self.skull(y, 0.0)).collect();
        let stubble = shade(l.hair, 1.15);
        let beard = if l.beard { Some(l.hair) } else { (l.more.beard == Some(Beard::Stubble)).then(|| mix(l.skin, l.hair, 0.38)) };
        self.s.tube(&rings, 8, HEAD_BOXY, |i, k| {
            let ahead = matches!(k, 0 | 1 | 7);
            Some(match i {
                0 if ahead && let Some(beard) = beard => beard,
                1 if matches!(k, 1 | 7)
                    && let Some(beard) = beard =>
                {
                    beard
                }
                2 if l.cut == Cut::Buzz && !ahead => stubble,
                3 | 4 if l.cut == Cut::Buzz => stubble,
                _ => l.skin,
            })
        });
        self.s.lid(&rings[0], 8, HEAD_BOXY, false, beard.unwrap_or(shade(l.skin, 0.9)));
        if bare {
            self.s.lid(&rings[5], 8, HEAD_BOXY, true, if l.cut == Cut::Buzz { stubble } else { l.skin });
        }
        if let Some(glass) = l.goggles {
            let at = self.face(0.0, 1.643, -0.012);
            let size = Vec2::new(0.138, 0.046);
            self.s.block(at, size, size * 0.96, 0.042, 0.0, Quat::IDENTITY, on, FRONT | LEFT | RIGHT | UNDER, glass);
        }
        let covered = l.hat.is_some_and(|h| h.shape == HatShape::Field) || l.more.mask.is_some_and(|m| m.0 == Mask::Knitted);
        for side in SIDE.into_iter().filter(|_| l.goggles.is_none()) {
            let eye = self.face(side * 0.029, 1.662, 0.002);
            match l.glasses {
                Some(dark) => self.s.plate(eye + Vec3::Z * 0.006, Vec3::X * 0.021, Vec3::Y * 0.014, on, dark),
                None => self.s.eye(eye, 1.0, on, shade(l.skin, 0.80), eyes::iris(l)),
            }
            let brow = self.face(side * 0.029, 1.690, 0.003);
            self.s.plate(brow, Vec3::X * 0.016, Vec3::Y * 0.0045, on, shade(l.hair, 0.9));
            if !covered && matches!(l.cut, Cut::Bald | Cut::Buzz | Cut::Short | Cut::Quiff | Cut::Mohawk | Cut::Topknot) {
                let ear = self.skull(1.655, 0.0);
                let at = Vec3::new(side * (ear.half.x * 0.96), ear.at.y - 0.028, ear.at.z - 0.004);
                let faces = FRONT | BACK | if side > 0.0 { LEFT } else { RIGHT };
                self.s.block(
                    at,
                    Vec2::new(0.018, 0.022),
                    Vec2::new(0.034, 0.040),
                    0.055,
                    -0.004,
                    Quat::IDENTITY,
                    on,
                    faces,
                    shade(l.skin, 0.95),
                );
            }
        }
        let nose = self.face(0.0, 1.622, -0.006);
        self.s.block(
            nose,
            Vec2::new(0.032, 0.044),
            Vec2::new(0.018, 0.014),
            0.050,
            0.0,
            Quat::IDENTITY,
            on,
            FRONT | LEFT | RIGHT | UNDER,
            l.skin,
        );
        let mouth = self.face(0.0, 1.598, 0.003);
        self.s.plate(mouth, Vec3::X * 0.022, Vec3::Y * 0.004, on, if l.woman { 0xa84f4c } else { shade(l.skin, 0.62) });
    }

    /// A shell round the skull: heights with their distance from it, and which of its sides are there.
    fn shell(&mut self, rings: &[(f32, f32)], lid: bool, colour: impl Fn(usize, usize) -> Option<u32>) {
        let rings: Vec<Ring> = rings.iter().map(|&(y, off)| self.skull(y, off)).collect();
        let last = rings.len() - 1;
        self.s.tube(&rings, 8, HEAD_BOXY, &colour);
        if lid && let Some(top) = colour(last - 1, 4) {
            self.s.lid(&rings[last], 8, HEAD_BOXY, true, top);
        }
    }

    fn hair(&mut self) {
        let l = self.l;
        let on = Skin::on(HEAD);
        let (hair, low) = (l.hair, shade(l.hair, 0.88));
        // Sides 2 to 6 are the temples and the back of the head.
        let back = |k: usize| (2..=6).contains(&k);
        let hidden = l.hat.is_some();
        match l.cut {
            Cut::Bald | Cut::Buzz => {}
            Cut::Mohawk if hidden => {}
            Cut::Mohawk => {
                // Round the crown, from the brow to the neck.
                for turn in [0.95f32, 0.38, -0.20, -0.80, -1.40] {
                    let way = Quat::from_rotation_x(turn);
                    let foot = Vec3::new(0.0, 1.715, -0.006) + way * Vec3::Y * 0.088;
                    self.s.block(foot, Vec2::new(0.040, 0.070), Vec2::new(0.018, 0.092), 0.060, 0.0, way, on, ALL & !UNDER, hair);
                }
            }
            Cut::Sidecut => {
                let shell: &[(f32, f32)] = if hidden {
                    &[(1.575, 0.012), (1.712, 0.013)]
                } else {
                    &[(1.575, 0.012), (1.712, 0.016), (1.768, 0.018), (1.800, 0.008)]
                };
                // Long over the left ear, short on the right.
                self.shell(shell, !hidden, |i, k| match (i, k) {
                    (0, 2..=4) => Some(low),
                    (0, 5 | 6) => Some(mix(l.skin, hair, 0.45)),
                    (0, _) => None,
                    _ => Some(hair),
                });
            }
            Cut::Short | Cut::Quiff | Cut::Bun | Cut::Ponytail | Cut::Braids | Cut::Topknot => {
                let side = if l.woman { 1.590 } else { 1.612 };
                let shell: &[(f32, f32)] = if hidden {
                    &[(side, 0.008), (1.712, 0.012)]
                } else {
                    &[(side, 0.008), (1.712, 0.014), (1.768, 0.016), (1.800, 0.008)]
                };
                self.shell(shell, !hidden, |i, k| match i {
                    0 => matches!(k, 2..=6).then_some(low),
                    _ => Some(hair),
                });
                let tail = self.skull(1.70, 0.0);
                let at = Vec3::new(0.0, tail.at.y, tail.at.z - tail.half.y);
                match l.cut {
                    Cut::Quiff if !hidden => {
                        let brow = self.face(0.0, 1.735, -0.055);
                        self.s.block(
                            brow,
                            Vec2::new(0.125, 0.075),
                            Vec2::new(0.095, 0.050),
                            0.062,
                            0.006,
                            Quat::IDENTITY,
                            on,
                            ALL & !UNDER,
                            hair,
                        );
                    }
                    Cut::Topknot if !hidden => {
                        self.s.cube(Vec3::new(0.0, at.y + 0.128, -0.030), Vec3::new(0.070, 0.062, 0.070), on, low);
                    }
                    Cut::Braids => {
                        for side in SIDE {
                            let foot = at + Vec3::new(side * 0.060, -0.290, 0.006);
                            let (thin, thick) = (Vec2::splat(0.022), Vec2::splat(0.042));
                            self.s.block(foot, thin, thick, 0.270, 0.004, Quat::from_rotation_x(0.10), on, ALL, low);
                        }
                    }
                    Cut::Bun => self.s.cube(at + Vec3::new(0.0, 0.035, -0.025), Vec3::new(0.085, 0.080, 0.075), on, low),
                    Cut::Ponytail => {
                        let turn = Quat::from_rotation_x(0.22);
                        self.s.block(
                            at + Vec3::new(0.0, -0.215, -0.075),
                            Vec2::splat(0.030),
                            Vec2::new(0.062, 0.055),
                            0.230,
                            0.030,
                            turn,
                            on,
                            ALL,
                            low,
                        );
                    }
                    _ => {}
                }
            }
            Cut::Bob | Cut::Long => {
                let end = if l.cut == Cut::Bob { (1.545, 0.022) } else { (1.440, 0.014) };
                let shell: &[(f32, f32)] = if hidden {
                    &[end, (1.62, 0.018), (1.712, 0.014)]
                } else {
                    &[end, (1.62, 0.018), (1.712, 0.016), (1.768, 0.018), (1.800, 0.008)]
                };
                self.shell(shell, !hidden, |i, k| match i {
                    0 => back(k).then_some(low),
                    1 => back(k).then_some(hair),
                    _ => Some(hair),
                });
            }
            Cut::Afro => {
                let shell: &[(f32, f32)] = if hidden {
                    &[(1.60, 0.020), (1.712, 0.030)]
                } else {
                    &[(1.60, 0.020), (1.705, 0.046), (1.790, 0.062), (1.850, 0.030)]
                };
                self.shell(shell, !hidden, |i, k| match i {
                    0 => back(k).then_some(low),
                    _ => Some(hair),
                });
            }
        }
    }

    fn hat(&mut self) {
        let Some(Hat { shape, colour, band }) = self.l.hat else { return };
        let on = Skin::on(HEAD);
        let peak = |t: &mut Self, y: f32, long: f32, dark: u32| {
            let at = t.face(0.0, y, -0.03 + long / 2.0);
            t.s.block(
                at,
                Vec2::new(0.150, long),
                Vec2::new(0.165, long - 0.02),
                0.014,
                -0.010,
                Quat::from_rotation_x(0.16),
                on,
                ALL & !BACK,
                dark,
            );
        };
        match shape {
            HatShape::Cap => {
                self.shell(&[(1.700, 0.014), (1.766, 0.018), (1.812, 0.004)], true, |_, _| Some(colour));
                peak(self, 1.708, 0.125, if band == 0 { colour } else { shade(colour, 0.75) });
            }
            HatShape::Beanie => {
                self.shell(&[(1.682, 0.018), (1.722, 0.022), (1.785, 0.020), (1.830, 0.002)], true, |i, _| {
                    Some(if i == 0 { shade(colour, 0.78) } else { colour })
                });
            }
            HatShape::Peaked => {
                self.shell(&[(1.690, 0.012), (1.722, 0.014), (1.772, 0.056), (1.800, 0.050)], true, |i, _| {
                    Some(if i == 0 { band } else { colour })
                });
                peak(self, 1.692, 0.100, 0x17181c);
            }
            HatShape::Helmet => {
                self.shell(&[(1.672, 0.062), (1.694, 0.020), (1.730, 0.028), (1.800, 0.022), (1.838, 0.004)], true, |i, _| {
                    Some(if i == 1 { band } else { colour })
                });
            }
            HatShape::Field => {
                // Open over the face, down to the neck behind.
                self.shell(&[(1.622, 0.026), (1.692, 0.034), (1.716, 0.037), (1.772, 0.050), (1.816, 0.028)], true, |i, k| match i {
                    0 => (2..=6).contains(&k).then_some(colour),
                    1 => Some(band),
                    _ => Some(colour),
                });
            }
            HatShape::Bucket => {
                self.shell(&[(1.672, 0.058), (1.704, 0.017), (1.728, 0.018), (1.780, 0.026), (1.806, 0.024)], true, |i, _| {
                    Some(if i == 1 { band } else { colour })
                });
            }
            HatShape::Flat => {
                self.shell(&[(1.698, 0.014), (1.728, 0.030), (1.772, 0.040), (1.800, 0.022)], true, |_, _| Some(colour));
                peak(self, 1.704, 0.085, shade(colour, 0.8));
            }
            HatShape::Brimmed => {
                self.shell(&[(1.684, 0.082), (1.704, 0.014), (1.732, 0.016), (1.782, 0.024), (1.826, 0.026)], true, |i, _| {
                    Some(if i == 1 { band } else { colour })
                });
            }
            HatShape::Sun => {
                self.shell(&[(1.676, 0.110), (1.702, 0.014), (1.728, 0.016), (1.800, 0.006)], true, |i, _| {
                    Some(if i == 1 { band } else { colour })
                });
            }
        }
    }

    fn details(&mut self) {
        let l = self.l;
        if let Some(colour) = l.more.scarf {
            self.strip(false, 0.045, 0.030, &[1.16, 1.30, 1.46], 0.014, shade(colour, 0.94));
        } else if let Some(colour) = self.w.collar {
            let (_, _, ahead) = self.torso(1.49);
            let ring = |y: f32, r: f32| Ring::new(Vec3::new(0.0, y, ahead), r, r, Skin::between(CHEST, HEAD, 0.3));
            let r = if l.woman { 0.062 } else { 0.072 } + self.w.thick;
            self.s.tube(&[ring(1.462, r + 0.012), ring(1.528, r)], 6, 1.0, |_, k| (k != 0).then_some(colour));
        }
        let shoulder = Skin::on(CHEST);
        match l.top {
            Top::Suit => self.strip(false, 0.0, 0.020, &[1.10, 1.29, 1.45], 0.005, l.trim),
            Top::Uniform => {
                self.strip(false, 0.0, 0.017, &[1.06, 1.29, 1.45], 0.004, l.under);
                self.strip(false, 0.085, 0.024, &[1.315, 1.345], 0.004, l.trim);
                for side in SIDE {
                    let at = Vec3::new(side * (self.shoulders - 0.035), 1.462, -0.008);
                    let lean = Quat::from_rotation_z(-side * 0.42);
                    self.s.block(at, Vec2::new(0.090, 0.050), Vec2::new(0.086, 0.044), 0.018, 0.0, lean, shoulder, ALL & !UNDER, l.trim);
                }
                // The holster on the right hip, a radio on the left.
                let hip = self.torso(0.95).0;
                let on = Skin::on(HIPS);
                self.s.block(
                    Vec3::new(-hip - 0.018, 0.83, 0.0),
                    Vec2::new(0.040, 0.060),
                    Vec2::new(0.050, 0.095),
                    0.15,
                    0.0,
                    Quat::IDENTITY,
                    on,
                    ALL,
                    0x17181c,
                );
                self.s.cube(Vec3::new(hip + 0.014, 0.955, 0.02), Vec3::new(0.036, 0.095, 0.060), on, 0x2c2f38);
            }
            Top::Jacket if l.trim != l.cloth => {
                for side in [1.0f32, -1.0] {
                    self.strip(false, side * 0.093, 0.014, &[1.00, 1.14, 1.29, 1.40], 0.004, l.trim);
                }
                self.strip(true, 0.0, 0.080, &[1.24, 1.29], 0.004, l.trim);
            }
            Top::Tee if l.trim != l.cloth => self.strip(false, 0.0, 0.078, &[1.20, 1.29, 1.33], 0.003, l.trim),
            Top::Field => {
                let on = torso_skin(1.05);
                for (x, ends) in [(0.092f32, LEFT | RIGHT), (0.0, 0), (-0.092, LEFT | RIGHT)] {
                    let (_, z, ahead) = self.torso(1.06);
                    let at = Vec3::new(x, 1.005, ahead + z * front(TORSO_BOXY) + 0.010);
                    let size = Vec2::new(0.078, 0.042);
                    self.s.block(at, size, size, 0.115, 0.0, Quat::IDENTITY, on, FRONT | TOP | ends, shade(l.cloth, 0.78));
                }
                // No insignia: a level dash and a dot.
                self.strip(false, 0.070, 0.030, &[1.333, 1.349], 0.004, l.trim);
                self.strip(false, 0.120, 0.008, &[1.333, 1.349], 0.004, l.trim);
            }
            Top::Hoodie => {
                let (_, z, ahead) = self.torso(1.44);
                let at = Vec3::new(0.0, 1.405, ahead - z * 0.75 - 0.012);
                self.s.block(
                    at,
                    Vec2::new(0.190, 0.075),
                    Vec2::new(0.215, 0.110),
                    0.115,
                    0.012,
                    Quat::from_rotation_x(-0.25),
                    shoulder,
                    ALL,
                    shade(l.cloth, 0.82),
                );
                self.strip(false, 0.0, 0.082, &[0.99, 1.11], 0.006, shade(l.cloth, 0.86));
            }
            _ => {}
        }
        let (_, deep, ahead) = self.torso(1.28);
        match l.extra {
            Some((Extra::Backpack, colour)) => {
                let at = Vec3::new(0.0, 1.05, ahead - deep - 0.055);
                self.s.block(at, Vec2::new(0.270, 0.135), Vec2::new(0.220, 0.090), 0.370, 0.014, Quat::IDENTITY, shoulder, ALL, colour);
                for side in [1.0f32, -1.0] {
                    self.strip(false, side * 0.105, 0.017, &[1.10, 1.29, 1.42], 0.006, shade(colour, 0.7));
                }
            }
            Some((Extra::Pack, colour)) => {
                let at = Vec3::new(0.0, 1.02, ahead - deep - 0.065);
                self.s.block(
                    at,
                    Vec2::new(0.310, 0.170),
                    Vec2::new(0.280, 0.140),
                    0.350,
                    0.010,
                    Quat::IDENTITY,
                    shoulder,
                    ALL & !FRONT,
                    colour,
                );
                let (at, roll) = (at + Vec3::new(0.0, 0.350, 0.005), Vec2::new(0.380, 0.115));
                self.s.block(at, roll, roll, 0.110, 0.0, Quat::IDENTITY, shoulder, ALL & !UNDER, l.under);
                for side in [1.0f32, -1.0] {
                    self.strip(false, side * 0.128, 0.015, &[1.14, 1.29, 1.42], 0.005, shade(colour, 0.7));
                }
            }
            Some((Extra::Apron, colour)) => {
                self.strip(false, 0.0, 0.110, &[0.98, 1.14, 1.32], 0.008, colour);
                let (_, z, ahead) = self.torso(0.95);
                let y = |y: f32, out: f32, over: f32| Ring {
                    at: Vec3::new(0.0, y, ahead),
                    half: Vec2::new(0.175 + out, z + 0.014 + out),
                    skin: Hang::Over([HIPS, LEG[0], LEG[1]], over),
                };
                self.s.tube(&[y(1.0, 0.0, 0.0), y(0.80, 0.012, 0.55), y(0.60, 0.018, 0.9)], 8, TORSO_BOXY, |_, k| {
                    matches!(k, 0 | 1 | 7).then_some(colour)
                });
            }
            Some((Extra::Satchel, colour)) => {
                let hip = self.torso(0.95).0;
                let at = Vec3::new(hip + 0.045, 0.80, -0.02);
                self.s.block(at, Vec2::new(0.075, 0.250), Vec2::new(0.060, 0.230), 0.190, 0.0, Quat::IDENTITY, Skin::on(HIPS), ALL, colour);
                self.strip(false, 0.045, 0.012, &[1.05, 1.29, 1.42], 0.006, shade(colour, 0.7));
            }
            None => {}
        }
    }
}

fn tailor(l: &Looks) -> Tailor<'_> {
    let (shoulders, hips) = widths(l);
    Tailor { s: Sculpt::default(), l, w: wear(l), shoulders, hips }
}

fn finish(t: Tailor<'_>) -> Shape {
    let size = t.l.size;
    let mut shape = t.s.finish();
    shape.verts.iter_mut().for_each(|v| v.at *= size);
    shape
}

/// The body as seen within some forty metres.
pub fn near(l: &Looks) -> Shape {
    let mut t = tailor(l);
    t.trunk();
    t.arms();
    t.feet();
    t.skirt();
    t.head();
    t.hair();
    t.hat();
    t.details();
    t.more();
    finish(t)
}

/// The body as a few dots far away: no hands, no face, straight arms.
pub fn far(l: &Looks) -> Shape {
    let mut t = tailor(l);
    let trunk = [0.84, 1.0, 1.29, 1.49].map(|y| t.torso_ring(y));
    let open = t.w.open;
    let band = t.w.band;
    t.s.tube(&trunk, 4, 0.5, |i, k| {
        Some(match (i, k) {
            (0, _) if t.w.hem > 0.9 => l.leg_cloth,
            (1, _) if band => l.trim,
            (1 | 2, 0) if open.is_some() => l.under,
            _ => l.cloth,
        })
    });
    let bare = l.cut == Cut::Bald && l.hat.is_none();
    let top = l.hat.map_or(if bare { l.skin } else { l.hair }, |h| h.colour);
    let brim = if l.hat.is_some_and(|h| h.shape == HatShape::Field) { (1.650, 0.030) } else { (1.690, 0.006) };
    let head = [t.skull(1.533, 0.004), t.skull(brim.0, brim.1), t.skull(1.790, if l.hat.is_some() { 0.05 } else { 0.03 })];
    t.s.tube(&head, 4, 0.5, |i, k| {
        Some(if i == 1 {
            top
        } else if k == 2 && !bare {
            l.hair
        } else {
            l.skin
        })
    });
    t.s.lid(&head[2], 4, 0.5, true, top);
    for (i, side) in SIDE.into_iter().enumerate() {
        let arm = |y: f32, r: f32, bone: usize| Ring::new(Vec3::new(side * (t.shoulders + 0.01), y, -0.005), r, r, Skin::on(bone));
        let sleeve = if t.w.sleeve > 1.0 {
            l.skin
        } else if matches!(l.top, Top::Vest | Top::Field) {
            l.under
        } else {
            l.cloth
        };
        t.s.tube(&[arm(1.47, 0.062, ARM[i]), arm(0.80, 0.042, ARM[i] + 2)], 3, 1.0, |_, _| Some(sleeve));
        let leg = |y: f32, r: f32, skin: Skin| Ring::new(Vec3::new(side * t.hips, y, 0.0), r, r * 1.15, skin);
        let leg = [leg(0.92, 0.095, Skin::on(LEG[i])), leg(0.50, 0.074, leg_skin(i, 0.5)), leg(0.0, 0.064, Skin::on(LEG[i] + 2))];
        let bare = l.legs != Legs::Trousers || l.top == Top::Dress;
        t.s.tube(&leg, 3, 1.0, |j, _| Some(if bare && (j == 1 || l.legs != Legs::Shorts) { l.skin } else { l.leg_cloth }));
    }
    if let Some((Extra::Pack, colour)) = l.extra {
        let (low, high) = (Vec2::new(0.310, 0.170), Vec2::new(0.340, 0.140));
        t.s.block(Vec3::new(0.0, 1.02, -0.19), low, high, 0.42, 0.01, Quat::IDENTITY, Skin::on(CHEST), ALL & !(FRONT | UNDER), colour);
    }
    if let Some(end) = t.w.skirt {
        let (x, z, ahead) = t.torso(0.95);
        let ring = |y: f32, out: f32, over: f32| Ring {
            at: Vec3::new(0.0, y, ahead),
            half: Vec2::new(x + out, z + out),
            skin: Hang::Over([HIPS, LEG[0], LEG[1]], over),
        };
        let colour = if matches!(l.top, Top::Coat | Top::Dress) { l.cloth } else { l.leg_cloth };
        t.s.tube(&[ring(0.96, 0.01, 0.0), ring(end, 0.04, 0.85)], 4, 0.5, |_, _| Some(colour));
    }
    finish(t)
}

mod gear;
pub use gear::gear;
