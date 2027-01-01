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
pub const IDS: [&str; 36] = [
    "kestrel",
    "pipit",
    "morrow",
    "vesper",
    "harrier",
    "brant",
    "tern",
    "corvid",
    "osprey",
    "bat",
    "crowbar",
    "pipe",
    "dagger",
    "baton",
    "phone",
    "notes",
    "bag",
    "hammer",
    "golf",
    "sawnoff",
    "taser",
    "flaregun",
    "marksman",
    "crossbow",
    "launcher",
    "grenade",
    "firebottle",
    "smoke",
    "flare",
    "shell",
    "pistol-quiet",
    "smg-quiet",
    "marksman-quiet",
    "pistol-lamp",
    "shotgun-sight-lamp",
    "rifle-quiet-sight-lamp",
];
/// The size and colour of a duffel bag: the same model in the arms and on the ground (the prop `bag`).
pub const DUFFEL_SIZE: Vec3 = Vec3::new(0.40, 0.34, 0.25);
pub const DUFFEL_COLOUR: u32 = 0x2e3a2c;

/// A duffel bag of `size` (left to right, up, and ahead): a rounded body closed at both ends, with two straps over the top. It is the
/// same model in the arms (`Carries` with a `Duffel`) and on the ground (the prop `bag`).
pub fn duffel(s: &mut Sculpt, size: Vec3, colour: u32) {
    const SIDES: usize = 10;
    let (skin, half, top) = (Skin::on(HIPS), size / 2.0, size.y);
    // Round in the middle, drawn in towards both ends.
    let ring = |y: f32, k: f32| Ring::new(Vec3::Y * y, half.x * k, half.z * k, skin);
    let rings = [ring(0.0, 0.80), ring(top * 0.22, 0.98), ring(top * 0.78, 0.98), ring(top, 0.80)];
    s.tube(&rings, SIDES, 0.8, |_, _| Some(colour));
    s.lid(&rings[0], SIDES, 0.8, false, shade(colour, 0.8));
    s.lid(&rings[3], SIDES, 0.8, true, shade(colour, 1.1));
    // Two straps over the top, one on each side of the middle, along the bag.
    for side in [-1.0f32, 1.0] {
        s.plate(Vec3::new(side * half.x * 0.45, top + 0.004, 0.0), Vec3::X * 0.018, Vec3::Z * (half.z + 0.02), skin, shade(colour, 1.35));
    }
}

/// The duffel in the arms: a shape of its own, its middle at the origin.
pub fn duffel_shape(size: Vec3, colour: u32) -> Shape {
    let mut s = Sculpt::default();
    duffel(&mut s, size, colour);
    s.finish()
}

/// Behind the id of a gun that wears a silencer.
pub const QUIET: &str = "-quiet";
/// Behind that, for a gun with a sight on top and one with a lamp under the barrel: `rifle-quiet-sight-lamp`.
pub const SIGHT: &str = "-sight";
pub const LAMP: &str = "-lamp";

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

/// The same gun with a silencer on its barrel.
fn quiet(gun: Prop) -> Prop {
    const LONG: f32 = 0.150;
    let mut tube = Smith(Sculpt::default());
    let tip = gun.tip / GROWN;
    tube.0.cube(tip + Vec3::Z * (LONG / 2.0 - 0.010), Vec3::new(0.036, 0.036, LONG + 0.020), Skin::on(HIPS), 0x17181c);
    Prop { tip: (tip + Vec3::Z * LONG) * GROWN, ..put_on(gun, tube) }
}

/// The gun with something more on it; how it is held stays.
fn put_on(gun: Prop, more: Smith) -> Prop {
    let more = more.done(gun.hold, Vec3::ZERO, 0.0, Vec3::ZERO).shape;
    let mut shape = gun.shape;
    let first = shape.verts.len() as u16;
    shape.verts.extend(more.verts);
    shape.faces.extend(more.faces.iter().map(|f| f.map(|i| i + first)));
    Prop { shape, ..gun }
}

/// The same gun with a small window on top that has a red dot in it.
fn sighted(id: &str, gun: Prop) -> Prop {
    let v = Vec3::new;
    // The top of the gun where it stands.
    let top = if id.starts_with("smg") {
        0.086
    } else if id.starts_with("shotgun") {
        0.081
    } else {
        0.122
    };
    let mut s = Smith(Sculpt::default());
    s.bar(0.000, 0.070, top + 0.005, 0.026, 0.012, DARK);
    s.bar(0.020, 0.050, top + 0.029, 0.040, 0.038, 0x17181c);
    let y = top + 0.030;
    s.0.plate(v(0.0, y, 0.0505), v(0.015, 0.0, 0.0), v(0.0, 0.014, 0.0), Skin::on(HIPS), 0x7fb0d0);
    s.0.plate(v(0.0, y, 0.0195), v(-0.015, 0.0, 0.0), v(0.0, 0.014, 0.0), Skin::on(HIPS), 0x5a7f90);
    s.0.plate(v(0.0, y, 0.0180), v(-0.004, 0.0, 0.0), v(0.0, 0.004, 0.0), Skin::on(HIPS), 0xff4a30);
    put_on(gun, s)
}

/// The same gun with a lamp under its barrel.
fn lamped(id: &str, gun: Prop) -> Prop {
    let v = Vec3::new;
    // From where to where, and how high its middle is.
    let (from, to, y) = if id.starts_with("smg") {
        (0.195, 0.262, 0.034)
    } else if id.starts_with("shotgun") {
        (0.450, 0.550, 0.038)
    } else if id.starts_with("rifle") {
        (0.335, 0.425, 0.014)
    } else {
        (0.082, 0.145, 0.018)
    };
    let mut s = Smith(Sculpt::default());
    s.bar(from, to, y, 0.026, 0.026, DARK);
    s.bar(to - 0.022, to + 0.006, y, 0.034, 0.032, 0x17181c);
    s.0.plate(v(0.0, y, to + 0.0065), v(0.013, 0.0, 0.0), v(0.0, 0.012, 0.0), Skin::on(HIPS), 0xfff2c8);
    put_on(gun, s)
}

/// The shape for a weapon id. Ids nobody drew get the nearest kind, going by the name; empty is bare hands.
pub fn prop(id: &str) -> Option<Prop> {
    // From the outside in: the lamp is the last word.
    if let Some(bare) = id.strip_suffix(LAMP) {
        return prop(bare).map(|gun| lamped(bare, gun));
    }
    if let Some(bare) = id.strip_suffix(SIGHT) {
        return prop(bare).map(|gun| sighted(bare, gun));
    }
    if let Some(bare) = id.strip_suffix(QUIET) {
        return prop(bare).map(quiet);
    }
    let mut s = Smith(Sculpt::default());
    let v = Vec3::new;
    Some(match id {
        "" => return None,
        "hammer" => {
            s.bar(-0.080, 0.250, 0.0, 0.026, 0.032, WOOD);
            s.0.cube(v(0.0, -0.012, 0.265), v(0.034, 0.105, 0.036), Skin::on(HIPS), STEEL);
            s.0.cube(v(0.0, 0.058, 0.262), v(0.026, 0.050, 0.018), Skin::on(HIPS), 0x8a8d94);
            s.done(Hold::Bar, Vec3::ZERO, 0.0, v(0.0, 0.0, 0.280))
        }
        "golf" => {
            s.bar(-0.120, 0.120, 0.0, 0.028, 0.028, DARK);
            s.bar(0.120, 0.790, 0.0, 0.016, 0.016, 0xb4b8c0);
            s.0.cube(v(0.0, -0.042, 0.800), v(0.022, 0.105, 0.048), Skin::on(HIPS), 0xc9ccd0);
            s.done(Hold::Bat, v(0.0, 0.0, -0.100), 0.0, v(0.0, 0.0, 0.810))
        }
        "sawnoff" => {
            s.bar(-0.040, 0.070, 0.050, 0.050, 0.056, STEEL);
            for side in [-0.0125, 0.0125] {
                s.0.cube(v(side, 0.062, 0.190), v(0.023, 0.026, 0.250), Skin::on(HIPS), DARK);
            }
            s.bar(0.080, 0.190, 0.034, 0.044, 0.030, WOOD);
            s.peg(-0.020, 0.035, 0.120, 0.034, 0.046, 0.60, WOOD);
            s.done(Hold::Pistol, v(0.030, -0.030, 0.0), 0.0, v(0.0, 0.062, 0.315))
        }
        "taser" => {
            s.bar(-0.050, 0.110, 0.052, 0.036, 0.046, 0xe2c04c);
            s.bar(0.110, 0.150, 0.052, 0.040, 0.034, DARK);
            s.peg(0.010, 0.032, 0.110, 0.032, 0.046, 0.20, DARK);
            s.done(Hold::Pistol, v(0.030, -0.030, 0.0), 0.0, v(0.0, 0.052, 0.150))
        }
        "flaregun" => {
            s.bar(-0.030, 0.050, 0.050, 0.036, 0.044, DARK);
            s.bar(0.050, 0.200, 0.058, 0.044, 0.044, 0xd8622e);
            s.peg(0.000, 0.035, 0.110, 0.030, 0.044, 0.35, 0xd8622e);
            s.done(Hold::Pistol, v(0.030, -0.030, 0.0), 0.0, v(0.0, 0.058, 0.200))
        }
        "marksman" => {
            s.bar(-0.110, 0.220, 0.055, 0.040, 0.056, STEEL);
            s.bar(0.220, 0.420, 0.048, 0.040, 0.040, WOOD);
            s.bar(0.220, 0.820, 0.068, 0.018, 0.020, DARK);
            s.bar(-0.330, -0.110, 0.034, 0.036, 0.084, WOOD);
            s.peg(0.010, 0.030, 0.105, 0.030, 0.042, 0.45, WOOD);
            s.peg(0.110, 0.030, 0.070, 0.026, 0.056, 0.0, DARK);
            // The glass, on two feet.
            s.bar(-0.060, 0.190, 0.122, 0.036, 0.036, DARK);
            s.bar(0.150, 0.200, 0.122, 0.048, 0.048, DARK);
            s.0.plate(v(0.0, 0.122, 0.2005), v(0.018, 0.0, 0.0), v(0.0, 0.018, 0.0), Skin::on(HIPS), 0x7fb0d0);
            for z in [0.0, 0.120] {
                s.bar(z - 0.010, z + 0.010, 0.094, 0.016, 0.026, STEEL);
            }
            s.done(Hold::Long, v(0.0, 0.026, 0.320), 0.335, v(0.0, 0.068, 0.820))
        }
        "crossbow" => {
            s.bar(-0.110, 0.400, 0.052, 0.040, 0.044, WOOD);
            s.bar(-0.300, -0.110, 0.030, 0.036, 0.092, WOOD);
            s.peg(0.010, 0.032, 0.105, 0.030, 0.042, 0.35, DARK);
            // The bow lies across, its ends bent back by the string.
            s.bar(0.385, 0.425, 0.066, 0.200, 0.030, STEEL);
            for side in [1.0f32, -1.0] {
                for (z, x) in [(0.365, 0.135), (0.335, 0.190), (0.295, 0.235)] {
                    s.0.cube(v(side * x, 0.066, z), v(0.066, 0.024, 0.044), Skin::on(HIPS), STEEL);
                }
                let (end, nut) = (v(side * 0.255, 0.070, 0.280), v(0.0, 0.078, 0.110));
                s.0.plate((end + nut) / 2.0, (end - nut) / 2.0, Vec3::Y * 0.004, Skin::on(HIPS), 0xd8cfb4);
                s.0.plate((end + nut) / 2.0, (nut - end) / 2.0, Vec3::Y * 0.004, Skin::on(HIPS), 0xd8cfb4);
            }
            // The bolt, with a bright tail, and the stirrup for the foot.
            s.bar(0.110, 0.440, 0.082, 0.010, 0.010, 0xb9a06a);
            s.bar(0.110, 0.160, 0.088, 0.008, 0.026, 0xd0552a);
            s.bar(0.425, 0.480, 0.052, 0.060, 0.012, DARK);
            // A short glass.
            s.bar(-0.040, 0.080, 0.122, 0.030, 0.030, DARK);
            s.bar(0.010, 0.030, 0.094, 0.014, 0.030, STEEL);
            s.done(Hold::Long, v(0.0, 0.028, 0.270), 0.305, v(0.0, 0.082, 0.450))
        }
        "launcher" => {
            s.bar(-0.260, 0.460, 0.090, 0.098, 0.098, 0x55614a);
            s.bar(-0.310, -0.260, 0.090, 0.120, 0.120, DARK);
            s.bar(0.460, 0.500, 0.090, 0.116, 0.116, DARK);
            s.bar(0.060, 0.150, 0.158, 0.024, 0.050, DARK);
            s.peg(0.012, 0.042, 0.115, 0.030, 0.044, 0.20, DARK);
            s.peg(0.260, 0.042, 0.100, 0.030, 0.040, 0.0, DARK);
            s.done(Hold::Long, v(0.0, 0.000, 0.260), 0.310, v(0.0, 0.090, 0.500))
        }
        "firebottle" => {
            s.bar(-0.070, 0.075, 0.0, 0.072, 0.072, 0x5f8a4a);
            s.bar(0.075, 0.140, 0.0, 0.030, 0.030, 0x5f8a4a);
            s.bar(0.130, 0.185, 0.0, 0.038, 0.034, 0xe9e2cf);
            s.done(Hold::Small, Vec3::ZERO, 0.0, v(0.0, 0.0, 0.185))
        }
        "smoke" => {
            s.bar(-0.065, 0.065, 0.0, 0.066, 0.066, 0x8a8d94);
            s.bar(-0.012, 0.020, 0.0, 0.069, 0.069, 0x4f7fb0);
            s.bar(0.065, 0.092, 0.0, 0.030, 0.030, DARK);
            s.done(Hold::Small, Vec3::ZERO, 0.0, v(0.0, 0.0, 0.092))
        }
        "flare" => {
            s.bar(-0.085, 0.105, 0.0, 0.034, 0.034, 0xc23a34);
            s.bar(0.105, 0.130, 0.0, 0.028, 0.028, 0xffe9a8);
            s.done(Hold::Small, Vec3::ZERO, 0.0, v(0.0, 0.0, 0.130))
        }
        "shell" => {
            s.bar(-0.110, 0.060, 0.0, 0.066, 0.066, 0x55614a);
            s.bar(0.060, 0.130, 0.0, 0.044, 0.044, 0xe2c04c);
            for (wide, high) in [(0.140, 0.010), (0.010, 0.140)] {
                s.0.cube(v(0.0, 0.0, -0.100), v(wide, high, 0.045), Skin::on(HIPS), DARK);
            }
            s.done(Hold::Small, Vec3::ZERO, 0.0, v(0.0, 0.0, 0.130))
        }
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
        "bag" => {
            duffel(&mut s.0, DUFFEL_SIZE, DUFFEL_COLOUR);
            s.done(Hold::Small, Vec3::ZERO, 0.0, Vec3::ZERO)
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
        // No shape of its own: the caller shows [`unknown`] and says so, rather than a pistol that is not there.
        _ => return None,
    })
}

/// What stands in for a thing with no shape of its own: a small grey box, so that it is seen and not lost.
pub fn unknown() -> Prop {
    let mut s = Smith(Sculpt::default());
    s.0.cube(Vec3::new(0.0, 0.05, 0.0), Vec3::new(0.12, 0.1, 0.3), Skin::on(HIPS), 0x6a6e74);
    s.done(Hold::Bar, Vec3::ZERO, 0.0, Vec3::new(0.0, 0.0, 0.15))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_on_a_gun_show_and_leave_the_grip_and_the_barrel_where_they_are() {
        for (bare, full) in [
            ("pistol", "pistol-lamp"),
            ("smg", "smg-sight-lamp"),
            ("shotgun", "shotgun-sight-lamp"),
            ("rifle", "rifle-sight-lamp"),
            ("rifle-quiet", "rifle-quiet-sight-lamp"),
        ] {
            let (a, b) = (prop(bare).unwrap(), prop(full).unwrap());
            assert_eq!((a.hold, a.support, a.stock, a.tip), (b.hold, b.support, b.stock, b.tip), "{full}");
            assert!(b.shape.verts.len() > a.shape.verts.len(), "{full}");
            // Nothing stands out before the muzzle.
            assert!(b.shape.verts.iter().all(|v| v.at.z < b.tip.z + 0.02), "{full}");
        }
        assert!(prop("rifle-quiet").unwrap().tip.z > prop("rifle").unwrap().tip.z);
    }
}
