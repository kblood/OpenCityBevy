//! What a diver wears over any clothes: fins, a mask with a lamp, one tank or two on the back, and the hose to the mouth.

use super::*;

const RUBBER: u32 = 0x23282b;
const TANK: u32 = 0xe3b32a;
const STEEL: u32 = 0x8b9498;
const GLASS: u32 = 0x9fd3da;

/// A thin rod from one point to another.
fn rod(s: &mut Sculpt, from: Vec3, to: Vec3, wide: f32, skin: Skin, colour: u32) {
    let way = to - from;
    let turn = Quat::from_rotation_arc(Vec3::Y, way.normalize_or(Vec3::Y));
    s.block(from, Vec2::splat(wide), Vec2::splat(wide), way.length(), 0.0, turn, skin, ALL, colour);
}

/// The fins on both feet.
fn fins(t: &mut Tailor<'_>) {
    for (i, side) in SIDE.into_iter().enumerate() {
        let foot = Skin::on(LEG[i] + 2);
        let at = Vec3::new(side * t.hips, 0.012, 0.0);
        t.s.cube(at + Vec3::new(0.0, 0.045, 0.02), Vec3::new(0.112, 0.090, 0.265), foot, RUBBER);
        let (heel, tip) = (Vec2::new(0.120, 0.030), Vec2::new(0.215, 0.010));
        t.s.block(at + Vec3::new(0.0, 0.02, 0.14), heel, tip, 0.40, 0.0, Quat::from_rotation_x(1.52), foot, ALL, TANK);
        for edge in SIDE {
            rod(&mut t.s, at + Vec3::new(edge * 0.055, 0.035, 0.14), at + Vec3::new(edge * 0.100, 0.018, 0.53), 0.014, foot, RUBBER);
        }
    }
}

/// Over water, with the mask up on the forehead, and under water, with the mask on the face and the hose in the mouth.
pub fn gear(l: &Looks, on: Diver) -> [Shape; 2] {
    [false, true].map(|under| {
        let mut t = tailor(l);
        let (chest, head) = (Skin::on(CHEST), Skin::on(HEAD));
        if on.fins {
            fins(&mut t);
        }
        let (_, deep, ahead) = t.torso(1.28);
        let pack = if matches!(l.extra, Some((Extra::Backpack | Extra::Pack, _))) { 0.15 } else { 0.0 };
        let back = ahead - deep - pack;

        let bottles: &[f32] = match () {
            _ if on.twins => &[-0.088, 0.088],
            _ if on.tank => &[0.0],
            _ => &[],
        };
        let bottle =
            [(0.98, 0.060), (1.01, 0.080), (1.10, 0.082), (1.13, 0.082), (1.32, 0.082), (1.35, 0.082), (1.42, 0.078), (1.47, 0.032)];
        for &x in bottles {
            let bottle = bottle.map(|(y, r)| Ring::new(Vec3::new(x, y, back - 0.105), r, r, chest));
            t.s.tube(&bottle, 8, 1.0, |i, _| Some(if matches!(i, 2 | 4) { RUBBER } else { TANK }));
            t.s.lid(&bottle[0], 8, 1.0, false, RUBBER);
            t.s.cube(Vec3::new(x, 1.495, back - 0.105), Vec3::new(0.075, 0.055, 0.050), chest, STEEL);
        }
        if bottles.is_empty() && !on.lamp {
            return finish(t);
        }
        // The mask hangs on a band round the head.
        let (low, tilt) = if under { (1.628, 0.0) } else { (1.715, -0.45) };
        t.shell(&[(low + 0.020, 0.022), (low + 0.042, 0.022)], false, |_, _| Some(RUBBER));
        let turn = Quat::from_rotation_x(tilt);
        let at = t.face(0.0, low, if under { 0.004 } else { 0.0 });
        let frame = Vec2::new(0.170, 0.062);
        t.s.block(at, frame, frame, 0.074, 0.0, turn, head, ALL, RUBBER);
        t.s.plate(at + turn * Vec3::new(0.0, 0.038, 0.033), Vec3::X * 0.071, turn * Vec3::Y * 0.027, head, GLASS);
        if on.lamp {
            let at = t.face(-0.082, low + 0.040, -0.075);
            t.s.cube(at, Vec3::new(0.040, 0.040, 0.105), head, TANK);
            t.s.plate(at + Vec3::Z * 0.054, Vec3::X * 0.016, Vec3::Y * 0.016, head, GLASS);
        }
        if bottles.is_empty() {
            return finish(t);
        }

        t.s.cube(Vec3::new(0.0, 1.22, back - 0.015), Vec3::new(0.200, 0.340, 0.030), chest, RUBBER);
        for side in SIDE {
            t.strip(false, side * 0.112, 0.018, &[1.10, 1.29, 1.42], 0.008, RUBBER);
        }
        t.strip(false, 0.0, 0.130, &[1.085, 1.125], 0.010, RUBBER);

        // Over the right shoulder.
        let shoulder = Vec3::new(-0.125, 1.505, ahead - 0.01);
        let valve = Vec3::new(-0.03, 1.50, back - 0.10);
        let end = if under { t.face(0.0, 1.588, 0.030) } else { Vec3::new(-0.115, 1.30, ahead + deep + 0.020) };
        let skin = if under { Skin::between(CHEST, HEAD, 0.6) } else { chest };
        rod(&mut t.s, valve, shoulder, 0.020, chest, RUBBER);
        rod(&mut t.s, shoulder, end, 0.020, skin, RUBBER);
        t.s.cube(end, Vec3::new(0.062, 0.046, 0.046), if under { head } else { chest }, STEEL);
        finish(t)
    })
}
