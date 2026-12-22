//! Things in the hand, and small things on the ground. The grip is at the origin, the barrel or shaft runs along +z, up is +y.

use crate::{rig::HIPS, sculpt::*};
use glam::{Quat, Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// One hand, the other helps when aiming.
    Pistol,
    /// Two hands, the stock at the shoulder.
    Long,
    /// Shaft along the thumb, one hand.
    Bar,
    /// Shaft along the thumb, both hands.
    Bat,
    /// Flat in the hand, looked at or held to the ear.
    Small,
}
impl Hold {
    pub fn gun(self) -> bool {
        matches!(self, Hold::Pistol | Hold::Long)
    }
}

#[derive(Clone, Debug)]
pub struct Prop {
    pub shape: Shape,
    pub hold: Hold,
    /// Where the left hand goes, and how far the stock ends behind the grip.
    pub support: Vec3,
    pub stock: f32,
    /// The tip of the barrel, or of the shaft.
    pub tip: Vec3,
}

const STEEL: u32 = 0x3a3d44;
const DARK: u32 = 0x24262b;
const WOOD: u32 = 0x7a5130;
/// Everything in the hand is a little too large, or it would be thinner than a dot.
const GROWN: f32 = 1.15;

/// Every id [`prop`] knows a shape of its own for.
pub const IDS: [&str; 16] = [
    "kestrel", "pipit", "morrow", "vesper", "harrier", "brant", "tern", "corvid", "osprey", "bat", "crowbar", "pipe", "dagger", "baton",
    "phone", "notes",
];

/// A box for both arms, its middle at the origin, with a strip of tape over it.
pub fn parcel(size: Vec3, colour: u32) -> Shape {
    let (mut s, on, half, tape) = (Sculpt::default(), Skin::on(HIPS), size / 2.0, shade(colour, 1.3));
    s.cube(Vec3::ZERO, size, on, colour);
    let (wide, off) = (0.12 * size.x, 0.003);
    s.plate(Vec3::Y * (half.y + off), Vec3::X * wide, Vec3::NEG_Z * half.z, on, tape);
    for side in [1.0f32, -1.0] {
        let at = Vec3::new(0.0, 0.7 * half.y, side * (half.z + off));
        s.plate(at, Vec3::X * side * wide, Vec3::Y * 0.3 * half.y, on, tape);
    }
    s.finish()
}

struct Smith(Sculpt);
impl Smith {
    /// A box from `z0` to `z1` along the barrel.
    fn bar(&mut self, z0: f32, z1: f32, y: f32, width: f32, height: f32, colour: u32) {
        self.0.cube(Vec3::new(0.0, y, (z0 + z1) / 2.0), Vec3::new(width, height, z1 - z0), Skin::on(HIPS), colour);
    }
    /// A grip or a magazine: hangs down from `y` at `z`, leaning back by `lean`.
    fn peg(&mut self, z: f32, y: f32, long: f32, width: f32, deep: f32, lean: f32, colour: u32) {
        let s = Vec2::new(width, deep);
        let foot = Vec3::new(0.0, y - long * lean.cos(), z - long * lean.sin());
        self.0.block(foot, s, s, long, 0.0, Quat::from_rotation_x(lean), Skin::on(HIPS), ALL, colour);
    }
    fn done(self, hold: Hold, support: Vec3, stock: f32, tip: Vec3) -> Prop {
        let mut shape = self.0.finish();
        shape.verts.iter_mut().for_each(|v| v.at *= GROWN);
        Prop { shape, hold, support: support * GROWN, stock: stock * GROWN, tip: tip * GROWN }
    }
}

/// The shape for a weapon id. Ids nobody drew get the nearest kind, going by the name; empty is bare hands.
pub fn prop(id: &str) -> Option<Prop> {
    let mut s = Smith(Sculpt::default());
    let v = Vec3::new;
    Some(match id {
        "" => return None,
        "kestrel" | "pipit" | "morrow" | "pistol" => {
            let long = if id == "pipit" { 0.12 } else { 0.155 };
            s.bar(-0.050, long, 0.052, 0.030, 0.040, if id == "morrow" { 0x8a8d94 } else { STEEL });
            s.peg(0.012, 0.035, 0.115, 0.030, 0.045, 0.22, DARK);
            s.bar(0.030, 0.075, 0.020, 0.010, 0.026, DARK);
            s.done(Hold::Pistol, v(0.030, -0.030, 0.0), 0.0, v(0.0, 0.055, long))
        }
        "vesper" | "revolver" => {
            s.bar(0.030, 0.190, 0.062, 0.022, 0.030, 0x8a8d94);
            s.bar(-0.030, 0.045, 0.050, 0.046, 0.050, STEEL);
            s.peg(-0.005, 0.035, 0.110, 0.030, 0.042, 0.35, WOOD);
            s.done(Hold::Pistol, v(0.030, -0.030, 0.0), 0.0, v(0.0, 0.062, 0.190))
        }
        "harrier" | "smg" => {
            s.bar(-0.080, 0.190, 0.055, 0.042, 0.062, STEEL);
            s.bar(0.190, 0.260, 0.058, 0.020, 0.020, DARK);
            s.bar(-0.270, -0.080, 0.055, 0.018, 0.024, DARK);
            s.bar(-0.290, -0.270, 0.030, 0.026, 0.090, DARK);
            s.peg(0.010, 0.030, 0.110, 0.030, 0.045, 0.20, DARK);
            s.peg(0.125, 0.030, 0.170, 0.026, 0.036, -0.10, DARK);
            s.done(Hold::Long, v(0.0, 0.020, 0.175), 0.28, v(0.0, 0.058, 0.260))
        }
        "brant" | "shotgun" => {
            s.bar(-0.080, 0.120, 0.050, 0.044, 0.062, STEEL);
            s.bar(0.120, 0.660, 0.066, 0.024, 0.026, DARK);
            s.bar(0.240, 0.440, 0.036, 0.042, 0.042, WOOD);
            s.0.block(
                v(0.0, 0.040, -0.075),
                Vec2::new(0.036, 0.055),
                Vec2::new(0.040, 0.120),
                0.250,
                0.0,
                Quat::from_rotation_x(-1.75),
                Skin::on(HIPS),
                ALL,
                WOOD,
            );
            s.done(Hold::Long, v(0.0, 0.015, 0.330), 0.31, v(0.0, 0.066, 0.660))
        }
        "bat" => {
            let round = |z: f32, r: f32| Ring::new(v(0.0, z, 0.0), r, r, Skin::on(HIPS));
            let rings = [round(-0.10, 0.017), round(0.22, 0.017), round(0.48, 0.034), round(0.72, 0.036)];
            s.0.tube(&rings, 5, 1.0, |i, _| Some(if i == 0 { 0x3a2a22 } else { 0xb98a52 }));
            s.0.lid(&rings[3], 5, 1.0, true, 0xb98a52);
            let mut p = s.done(Hold::Bat, v(0.0, 0.0, -0.11), 0.0, v(0.0, 0.0, 0.72));
            // Tubes stand along y; lay it along z.
            let lay = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
            p.shape.verts.iter_mut().for_each(|v| (v.at, v.normal) = (lay * v.at, lay * v.normal));
            p
        }
        "crowbar" => {
            s.bar(-0.080, 0.470, 0.0, 0.026, 0.026, 0x9a3b30);
            s.0.cube(v(0.0, -0.028, 0.478), v(0.030, 0.080, 0.026), Skin::on(HIPS), 0x9a3b30);
            s.done(Hold::Bar, Vec3::ZERO, 0.0, v(0.0, 0.0, 0.480))
        }
        "dagger" | "knife" | "shear" => {
            s.bar(-0.050, 0.055, 0.0, 0.026, 0.034, DARK);
            s.bar(0.055, 0.240, 0.0, 0.010, 0.034, 0xc9ccd0);
            s.done(Hold::Bar, Vec3::ZERO, 0.0, v(0.0, 0.0, 0.240))
        }
        "baton" => {
            s.bar(-0.080, 0.090, 0.0, 0.034, 0.034, DARK);
            s.bar(0.090, 0.440, 0.0, 0.026, 0.026, 0x17181c);
            s.done(Hold::Bar, Vec3::ZERO, 0.0, v(0.0, 0.0, 0.440))
        }
        "phone" => {
            s.0.cube(v(0.0, 0.020, 0.020), v(0.014, 0.066, 0.135), Skin::on(HIPS), 0x17181c);
            s.0.plate(v(0.0085, 0.020, 0.020), v(0.0, 0.0, -0.058), v(0.0, 0.026, 0.0), Skin::on(HIPS), 0x9fd0e0);
            s.done(Hold::Small, Vec3::ZERO, 0.0, v(0.0, 0.0, 0.08))
        }
        "notes" => {
            s.0.cube(v(0.0, 0.045, 0.0), v(0.210, 0.090, 0.110), Skin::on(HIPS), 0x5f9a5a);
            s.0.cube(v(0.0, 0.045, 0.0), v(0.050, 0.096, 0.116), Skin::on(HIPS), 0xe9e2cf);
            s.done(Hold::Small, Vec3::ZERO, 0.0, Vec3::ZERO)
        }
        "rounds" => {
            s.0.cube(v(0.0, 0.070, 0.0), v(0.230, 0.140, 0.150), Skin::on(HIPS), 0x55614a);
            s.0.cube(v(0.0, 0.105, 0.0), v(0.236, 0.030, 0.156), Skin::on(HIPS), 0xe2c04c);
            s.done(Hold::Small, Vec3::ZERO, 0.0, Vec3::ZERO)
        }
        "vest" => {
            s.0.block(Vec3::ZERO, Vec2::new(0.40, 0.17), Vec2::new(0.32, 0.12), 0.42, 0.0, Quat::IDENTITY, Skin::on(HIPS), ALL, 0x2c323c);
            s.0.cube(v(0.0, 0.16, 0.0), v(0.405, 0.050, 0.175), Skin::on(HIPS), 0x7c8590);
            s.done(Hold::Small, Vec3::ZERO, 0.0, Vec3::ZERO)
        }
        "pip" | "grenade" => {
            s.0.cube(Vec3::ZERO, v(0.075, 0.075, 0.075), Skin::on(HIPS), 0x55614a);
            s.bar(0.035, 0.065, 0.0, 0.025, 0.025, 0x8a8d94);
            s.done(Hold::Small, Vec3::ZERO, 0.0, v(0.0, 0.0, 0.06))
        }
        "pipe" => {
            s.bar(-0.080, 0.460, 0.0, 0.034, 0.034, 0x8a8d94);
            s.done(Hold::Bar, Vec3::ZERO, 0.0, v(0.0, 0.0, 0.460))
        }
        // Rifles and the carbine.
        "tern" | "corvid" | "osprey" | "rook" | "heron" | "auk" | "rifle" | "carbine" => {
            let long = if id == "tern" { 0.47 } else { 0.62 };
            s.bar(-0.110, 0.180, 0.055, 0.044, 0.066, STEEL);
            s.bar(0.180, 0.400, 0.055, 0.046, 0.050, if id == "corvid" { DARK } else { 0x4b4a3c });
            s.bar(0.400, long, 0.060, 0.020, 0.022, DARK);
            s.bar(-0.310, -0.110, 0.042, 0.034, 0.070, if id == "corvid" { DARK } else { 0x4b4a3c });
            s.peg(0.012, 0.030, 0.115, 0.030, 0.042, 0.28, DARK);
            s.peg(0.115, 0.030, 0.170, 0.028, 0.056, -0.22, DARK);
            s.bar(-0.020, 0.080, 0.105, 0.022, 0.034, DARK);
            s.done(Hold::Long, v(0.0, 0.028, 0.300), 0.315, v(0.0, 0.060, long))
        }
        _ if id.contains("gun") || id.contains("rifle") => return prop("corvid"),
        _ if id.contains("sword") || id.contains("club") || id.contains("axe") => return prop("pipe"),
        _ => return prop("pistol"),
    })
}
