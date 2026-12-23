//! What is held but no steering wheel: the bar of a motorcycle, the sticks and the yoke of an aircraft, and the panel before a pilot.
//! Each is round its own middle, which is where the hands are or what is between them.

use crate::{
    Style,
    dial::{Face, dial},
    kit::{Parts, shade},
};
use glam::Vec3;

const STEEL: u32 = 0x9a9ea8;
const RUBBER: u32 = 0x2a2b30;
const BLACK: u32 = 0x3a3c43;
/// What a hand closes round is this thick, half of it.
const GRIP: f32 = 0.014;

/// How the bar goes down between the hands: its lowest part, from the middle of both grips.
pub const BAR_DIPS: Vec3 = Vec3::new(0.0, -0.048, 0.030);
/// The dials of a motorcycle, from the same middle: where they are, how large, and how they lean. They stand on the lowest part of the
/// bar, over the lines that are spoken.
pub const BAR_DIALS: (Vec3, f32, f32) = (Vec3::new(0.0, -0.004, 0.060), 0.029, 0.5);
/// The same for whoever stands or sits at the wheel of a boat, from its middle: right under the rim, as in a car.
pub const HELM_DIALS: (Vec3, f32, f32) = (Vec3::new(0.0, 0.057, 0.125), 0.038, 0.25);

/// The bar of a bike or a jet ski, with a grip and a lever for each hand. With an engine there are switches too.
pub fn bar(engine: bool) -> Parts {
    let mut p = Parts::default();
    for side in [1.0, -1.0] {
        let to = |v: Vec3| v * Vec3::new(side, 1.0, 1.0);
        let bend = [Vec3::new(0.0, BAR_DIPS.y, BAR_DIPS.z), Vec3::new(0.075, BAR_DIPS.y, BAR_DIPS.z), Vec3::new(0.150, 0.0, 0.0)];
        for way in bend.windows(2) {
            p.rod(to(way[0]), to(way[1]), 0.0105, 6, STEEL);
        }
        let (from, end) = (Vec3::X * 0.165, Vec3::X * 0.330);
        p.stub(to(from), to(end), GRIP, 7, RUBBER);
        // Rings of rubber at both ends of it.
        for x in [0.168, 0.322] {
            p.stub(to(Vec3::X * x), to(Vec3::X * (x + 0.009)), GRIP * 1.35, 8, shade(RUBBER, 1.5));
        }
        let (inner, outer) = (Vec3::new(0.155, -0.004, 0.026), Vec3::new(0.315, -0.012, 0.050));
        p.rod(to(inner), to(outer), 0.0052, 5, STEEL);
        p.rod(to(Vec3::X * 0.152), to(inner), 0.008, 5, BLACK);
        if engine {
            // The dials stand on the bar.
            let foot = Vec3::new(0.030, BAR_DIPS.y, BAR_DIPS.z);
            p.rod(to(foot), to(Vec3::new(foot.x, BAR_DIALS.0.y - BAR_DIALS.1 * 0.9, BAR_DIALS.0.z)), 0.007, 5, BLACK);
            let (a, b) = (to(Vec3::new(0.128, -0.018, -0.018)), to(Vec3::new(0.156, 0.016, 0.014)));
            p.wedge(a, b, 0.004, BLACK);
            let lamp = if side > 0.0 { 0xe0a030 } else { 0xc84a34 };
            p.plate(to(Vec3::new(0.142, 0.003, -0.0185)), 0.010, 0.007, lamp, true);
        }
    }
    p
}

/// What the dials of a boat stand on, from the middle of its wheel.
pub fn post() -> Parts {
    let mut p = Parts::default();
    let top = HELM_DIALS.0 - Vec3::Y * HELM_DIALS.1;
    p.rod(top - Vec3::Y * 0.16, top + Vec3::Z * 0.012, 0.018, 6, BLACK);
    p
}

/// A stick for one hand or for both: the grip is so long to both ways of its middle, along y, and has a button at its top.
pub fn stick(half: f32) -> Parts {
    let mut p = Parts::default();
    p.rod(Vec3::Y * -half, Vec3::Y * half, GRIP, 7, RUBBER);
    p.stub(Vec3::Y * half, Vec3::Y * (half + 0.030), GRIP * 1.35, 8, BLACK);
    p.stub(Vec3::new(0.0, half + 0.030, 0.0), Vec3::new(0.0, half + 0.035, 0.0), GRIP * 0.55, 6, 0xc8402f);
    p.stub(Vec3::Y * (-half - 0.012), Vec3::Y * -half, GRIP * 1.45, 8, shade(BLACK, 0.8));
    p
}

/// So far under its middle the yoke has its hub, where the column ends: the dials are seen over it.
pub const YOKE_DIPS: f32 = 0.040;

/// The yoke of a plane: two horns, bent in one with the bar between them. `horn` is where the left hand is.
pub fn yoke(horn: Vec3) -> Parts {
    let mut p = Parts::default();
    let hub = Vec3::NEG_Y * YOKE_DIPS;
    p.wedge(hub + Vec3::new(-0.052, -0.030, -0.026), hub + Vec3::new(0.052, 0.028, 0.022), 0.008, BLACK);
    p.plate(hub + Vec3::new(0.0, -0.001, -0.027), 0.044, 0.022, 0xb9bdc6, false);
    p.plate(hub + Vec3::new(0.0, -0.001, -0.028), 0.036, 0.014, shade(BLACK, 0.6), false);
    for side in [1.0, -1.0] {
        let to = |v: Vec3| v * Vec3::new(side, 1.0, 1.0);
        let (low, high) = (horn - Vec3::Y * 0.052, horn + Vec3::Y * 0.052);
        let bend = Vec3::new(horn.x - 0.022, -YOKE_DIPS + 0.004, 0.0);
        p.rod(to(hub + Vec3::new(0.045, -0.004, 0.0)), to(bend), 0.0125, 6, BLACK);
        p.rod(to(bend), to(low), 0.0130, 6, BLACK);
        p.stub(to(low), to(high), GRIP, 7, RUBBER);
        p.stub(to(high), to(high + Vec3::new(-0.006, 0.020, 0.0)), GRIP * 1.15, 7, BLACK);
        p.disc(to(high + Vec3::new(-0.004, 0.008, 0.0)) - Vec3::Z * 0.0175, 0.0055, 6, 0xc8402f, false);
    }
    p
}

/// How far under the lid of a panel the middle of its dials is, for each metre of their half and besides.
pub const PANEL_TOP: (f32, f32) = (1.225, 0.005);

/// The instruments of an aircraft between two corners: a box with a lid against the sun, dials and a row of lamps and switches below
/// them. `dials` are the places from left to right, each a half `r` and what it tells, all in one row.
pub fn panel(low: Vec3, high: Vec3, dials: &[(Vec3, Face)], r: f32) -> Parts {
    let mut p = Parts::default();
    let tone = Style::Work.tone();
    p.wedge(low, high, 0.004, 0x5c5f66);
    let lid = (Vec3::new(low.x - 0.01, high.y, low.z - 0.04), high + Vec3::new(0.01, 0.015, 0.0));
    p.wedge(lid.0, lid.1, 0.005, 0x3c3e45);
    let z = low.z - 0.001;
    if let (Some((first, _)), Some((last, _))) = (dials.first(), dials.last()) {
        // A darker plate behind them, with a screw at each of its corners.
        let (middle, wide) = ((first.x + last.x) / 2.0, (first.x - last.x).abs() + r * 2.7);
        p.plate(Vec3::new(middle, first.y, z), wide, r * PANEL_TOP.0 * 2.0, 0x2c2e34, false);
        for (x, y) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            p.disc(Vec3::new(middle + x * (wide / 2.0 - 0.007), first.y + y * r * 1.10, z - 0.001), 0.0032, 6, tone.lip, false);
        }
    }
    for (at, face) in dials {
        dial(&mut p, *at, r, *face, Style::Work);
    }
    // To both sides of them, as far as there is room: air on one, lamps and switches on the other.
    let edge = dials.iter().fold((f32::MAX, f32::MIN), |(a, b), d| (a.min(d.0.x), b.max(d.0.x)));
    for (from, to) in [(edge.1 + r * 1.6, high.x - 0.02), (low.x + 0.02, edge.0 - r * 1.6)] {
        let count = ((to - from) / 0.042).floor().clamp(0.0, 6.0) as usize;
        for i in 0..count {
            let x = (from + to) / 2.0 + (i as f32 - (count as f32 - 1.0) / 2.0) * 0.042;
            for (row, y) in [high.y - 0.040, high.y - 0.085].into_iter().enumerate() {
                let lamp = [0x6fae5a, 0x3a3c42, 0xe0a030, 0x3a3c42, 0xc84a34][(i * 2 + row * 3) % 5];
                p.wedge(Vec3::new(x - 0.014, y - 0.013, z - 0.005), Vec3::new(x + 0.014, y + 0.013, z), 0.002, 0x26282d);
                p.plate(Vec3::new(x, y + 0.004, z - 0.006), 0.014, 0.006, lamp, lamp != 0x3a3c42);
            }
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A hand closes round every grip where the game puts it, so there is nothing thicker in there.
    #[test]
    fn there_is_a_grip_where_the_hands_are() {
        let thick = |p: &Parts, at: Vec3, along: Vec3| {
            // The corners of what goes through that place, and how far they are from its middle line.
            let off = |c: Vec3| (c - at) - along * (c - at).dot(along);
            let of = p.0.iter().filter(|t| {
                let on = t.at.map(|c| (c - at).dot(along));
                on.into_iter().fold(f32::MAX, f32::min) < 0.02 && on.into_iter().fold(f32::MIN, f32::max) > -0.02
            });
            of.flat_map(|t| t.at).map(|c| off(c).length()).filter(|r| *r < 0.020).fold(0.0, f32::max)
        };
        for engine in [true, false] {
            assert!((thick(&bar(engine), Vec3::X * 0.25, Vec3::X) - GRIP).abs() < 1e-4);
        }
        assert!((thick(&stick(0.1), Vec3::Y * 0.045, Vec3::Y) - GRIP).abs() < 1e-4);
        let horn = Vec3::new(0.14, 0.05, 0.0);
        assert!((thick(&yoke(horn), horn, Vec3::Y) - GRIP).abs() < 1e-4);
    }
}
