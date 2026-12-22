//! What people have put there: the buoy over the reef and the board by the manatees.

use crate::{
    batch::Batch,
    body::Build,
    geo::{Luck, ahead, flat, lift},
    places::{BOARD, BOARD_YAW, BUOY},
    senses::Senses,
};
use glam::{Quat, Vec2, Vec3};
use oc_city::collide::{Kind, Obb};

/// The material's code for a lamp.
const LAMP: u8 = 4;
pub const BOARD_TEXT: &str = "MANATEES · DEAD SLOW · THEY WERE HERE FIRST";
const BOARD_SIZE: Vec3 = Vec3::new(1.3, 0.85, 0.07);

/// Where the buoy floats now: whoever comes too near pushes it aside, and it comes back on its chain.
pub fn buoy(s: &Senses) -> Vec3 {
    let mut p = BUOY;
    for h in s.hulls.iter().filter(|h| flat(h.at).distance(BUOY) < 20.0) {
        let d = p - flat(h.at);
        let way = ahead(h.yaw);
        let side = Vec2::new(way.y, -way.x);
        let (along, across) = (d.dot(way), d.dot(side));
        let room = h.half.x + 0.7 - across.abs();
        if along.abs() < h.half.z + 0.6 && room > 0.0 {
            p += side * room * if across < 0.0 { -1.0 } else { 1.0 };
        }
    }
    lift(p, (s.swell)(p))
}

/// The posts and the plate, for whoever runs into them.
pub fn board() -> Obb {
    Obb::new(BOARD + Vec3::Y * 0.85, Vec3::new(BOARD_SIZE.x, 1.7, 0.12), BOARD_YAW, 0.0, Kind::Solid)
}

pub fn draw(s: &Senses, seconds: f32, out: &mut Batch) {
    let far = s.away(BUOY);
    let at = buoy(s);
    if far < 420.0 && s.eye.sees(at, 4.0, if s.under() { 40.0 } else { 420.0 }).is_some() {
        let mut b = Build::default();
        let lean = Quat::from_rotation_z(0.07 * (seconds * 0.9).sin()) * Quat::from_rotation_x(0.06 * (seconds * 0.7).cos());
        let to = |y: f32| at + lean * Vec3::Y * y;
        b.bar(to(-0.45), to(0.35), (0.42, 0.55), 0xe8b818);
        b.bar(to(0.35), to(1.7), (0.3, 0.12), 0xf0c830);
        b.bar(to(0.85), to(1.1), (0.26, 0.23), 0x20242a);
        b.bar(to(-6.8), to(-0.45), (0.025, 0.025), 0x4a4640);
        // Two short flashes every four seconds.
        let beat = seconds.rem_euclid(4.0);
        b.code = if beat < 0.35 || (0.7..1.05).contains(&beat) { LAMP } else { 0 };
        b.bar(to(1.7), to(1.95), (0.11, 0.1), 0xf8f0c0);
        out.faces(&b.faces);
    }
    if s.eye.sees(BOARD, 2.0, 60.0).is_some() {
        let mut b = Build::default();
        let turn = Quat::from_rotation_y(BOARD_YAW);
        let to = |x: f32, y: f32, z: f32| BOARD + turn * Vec3::new(x, y, z);
        for x in [-0.5, 0.5] {
            b.bar(to(x, 0.0, -0.05), to(x, 1.7, -0.05), (0.035, 0.035), 0x6a5038);
        }
        let plate = |b: &mut Build, low: [f32; 2], high: [f32; 2], z: f32, colour: u32| {
            let at = [to(low[0], low[1], z), to(high[0], low[1], z), to(high[0], high[1], z), to(low[0], high[1], z)];
            b.quad(at, colour);
            b.quad([at[3], at[2], at[1], at[0]].map(|p| p - turn * Vec3::Z * z * 2.0), colour);
        };
        let (x, y) = (BOARD_SIZE.x / 2.0, 1.62);
        plate(&mut b, [-x, y - BOARD_SIZE.y], [x, y], 0.035, 0xf0e8d0);
        plate(&mut b, [-x + 0.05, y - BOARD_SIZE.y + 0.05], [x - 0.05, y - 0.05], 0.04, 0x2a6a80);
        // The animal in grey, and a white wave under it.
        for (low, high, colour) in [
            ([-0.32, 1.13], [0.3, 1.37], 0xa8a8a0),
            ([0.26, 1.16], [0.44, 1.32], 0xa8a8a0),
            ([-0.5, 1.18], [-0.32, 1.28], 0x90908a),
            ([0.08, 1.05], [0.2, 1.14], 0x90908a),
            ([0.33, 1.25], [0.36, 1.28], 0x101010),
            ([-0.5, 0.92], [0.5, 0.97], 0xf0f0e8),
        ] {
            plate(&mut b, low, high, 0.045, colour);
        }
        out.faces(&b.faces);
    }
}

/// Close enough to read it, on foot.
pub fn reads(at: Vec3) -> bool {
    at.distance(lift(flat(BOARD) - Vec2::X * 1.0, 0.0)) < 1.9
}

/// Breath over the water, or ink under it: a cloud of flecks that rises, spreads and thins out.
pub fn puff(s: &Senses, at: Vec3, size: f32, since: f32, ink: bool, out: &mut Batch) {
    if s.eye.sees(at, size, if ink { 36.0 } else { 420.0 }).is_none() || since > 3.0 {
        return;
    }
    let (count, high, wide, fleck) = if ink { (28, 0.8, 1.0, 0.11) } else { (22, 0.42 * size, 0.12 * size, 0.055 * size) };
    // Breath takes the light of the sky, whichever side one sees it from.
    let normal = if ink { -s.eye.forward } else { Vec3::Y };
    let side = s.eye.forward.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = side.cross(s.eye.forward);
    let grown = 1.0 - (-since * 2.6).exp();
    for i in 0..count {
        let mut luck = Luck(i * 7919 + 13);
        let k = luck.unit();
        // Its own spread, narrow below and wide above.
        let drift = lift(ahead(luck.between(-3.1, 3.1)) * wide * (0.25 + k) * grown * (0.6 + 0.4 * since), 0.0);
        let p = at + drift + Vec3::Y * (high * (0.15 + k) * grown - if ink { 0.0 } else { 0.5 * (since - 1.0).max(0.0) });
        let r = fleck * luck.between(0.6, 1.3) * (1.0 - since / 3.0).sqrt() * (0.5 + grown * 0.7);
        let (x, y) = (side * r, up * r);
        let colour = if ink { [0x24, 0x1e, 0x2a, 0] } else { [0xec, 0xf2, 0xf4, 0] };
        out.quad([p - x - y, p + x - y, p + x + y, p - x + y], normal, [[0.0; 2]; 4], colour);
    }
}
