//! What the game's own crates build on top of the city: garages and gates, hideouts, the army depot, piers, and small street things.

use crate::{Materials, R4, hex, stand::Add};
use glam::{EulerRot, Mat3, Vec2, Vec3};
use oc_city::{collide::World, export::Tile};
use oc_sky::signals;
use oc_water::water::{SLABS, Stuff, still};

/// Paint lies on the ground; the rest stands on it.
#[derive(Default)]
pub struct Extras {
    pub paint: Vec<(R4, u8)>,
    pub adds: Vec<Add>,
    skipped: usize,
}

impl Extras {
    fn block(&mut self, materials: &mut Materials, centre: Vec3, size: Vec3, yaw: f32, colour: u32, solid: bool, far: f32) {
        let quarter = yaw / std::f32::consts::FRAC_PI_2;
        if (quarter - quarter.round()).abs() > 0.03 {
            self.skipped += 1;
            return;
        }
        let (w, d) = if quarter.round() as i32 % 2 == 0 { (size.x, size.z) } else { (size.z, size.x) };
        let rect = [centre.x - w / 2.0, centre.z - d / 2.0, centre.x + w / 2.0, centre.z + d / 2.0];
        let y = [centre.y - size.y / 2.0, centre.y + size.y / 2.0];
        let material = materials.get(hex(colour), false);
        if (!solid || y[1] - y[0] < 0.12) && y[0] < 0.25 && y[1] < 0.3 {
            self.paint.push((rect, material));
            return;
        }
        // The small things of a room are seen from inside it, its walls from the street.
        let large = size.max_element();
        let far = far.min(if large < 0.5 { 45.0 } else { 60.0 + 22.0 * large });
        self.adds.push(Add { rect, y, material, sign: None, far });
    }

    /// A box at any angle, as steps along the axes. What lies on the ground is painted, and what is too small to be missed is not there.
    fn turned(&mut self, materials: &mut Materials, at: Vec3, size: Vec3, yaw: f32, colour: u32, solid: bool) {
        let mut sides = size.to_array();
        sides.sort_by(f32::total_cmp);
        if sides[1] < if solid { 0.2 } else { 1.0 } {
            return;
        }
        let colour = materials.like(colour);
        let quarter = yaw / std::f32::consts::FRAC_PI_2;
        if (quarter - quarter.round()).abs() <= 0.03 || size.x.max(size.z) < 0.6 {
            return self.block(materials, at, size, quarter.round() * std::f32::consts::FRAC_PI_2, colour, solid, 260.0);
        }
        // Its half sides on the plan. Cut across the axis along which it is longest.
        let (long, wide) = (Vec2::new(yaw.cos(), -yaw.sin()) * size.x / 2.0, Vec2::new(yaw.sin(), yaw.cos()) * size.z / 2.0);
        let corners = [long + wide, long - wide, -long - wide, wide - long];
        let reach = corners.iter().fold(Vec2::ZERO, |m, c| m.max(c.abs()));
        let along = |p: Vec2| if reach.x >= reach.y { p } else { p.perp() };
        let end = reach.max_element();
        let steps = (end * 2.0 / 1.5).ceil().clamp(2.0, 10.0) as i32;
        for i in 0..steps {
            let (from, to) = (end * (2.0 * i as f32 / steps as f32 - 1.0), end * (2.0 * (i + 1) as f32 / steps as f32 - 1.0));
            let middle = (from + to) / 2.0;
            let (mut low, mut high) = (f32::MAX, f32::MIN);
            for k in 0..4 {
                let (a, b) = (along(corners[k]), along(corners[(k + 1) % 4]));
                if (a.x - middle) * (b.x - middle) <= 0.0 && (a.x - b.x).abs() > 1e-4 {
                    let across = a.y + (b.y - a.y) * (middle - a.x) / (b.x - a.x);
                    (low, high) = (low.min(across), high.max(across));
                }
            }
            if high - low < 0.02 {
                continue;
            }
            // Back from `perp`.
            let (off, span) = (Vec2::new(middle, (low + high) / 2.0), Vec2::new(to - from, high - low));
            let (off, span) = if reach.x >= reach.y { (off, span) } else { (Vec2::new(off.y, -off.x), Vec2::new(span.y, span.x)) };
            self.block(materials, at + Vec3::new(off.x, 0.0, off.y), Vec3::new(span.x, size.y, span.y), 0.0, colour, solid, 260.0);
        }
    }

    /// The same for a box that may lean: then it is short pieces along its length, each as large as the box round it.
    fn leaning(&mut self, materials: &mut Materials, at: Vec3, size: Vec3, [yaw, pitch, roll]: [f32; 3], colour: u32, solid: bool) {
        if pitch.abs().max(roll.abs()) < 0.05 {
            return self.turned(materials, at, size, yaw, colour, solid);
        }
        let turn = Mat3::from_euler(EulerRot::YXZ, yaw, pitch, roll);
        let along = if size.x >= size.y.max(size.z) {
            Vec3::X
        } else if size.y >= size.z {
            Vec3::Y
        } else {
            Vec3::Z
        };
        let long = size.dot(along);
        let steps = (long / 1.5).ceil().clamp(1.0, 10.0);
        let piece = size * (Vec3::ONE - along) + along * long / steps;
        let round = turn.x_axis.abs() * piece.x + turn.y_axis.abs() * piece.y + turn.z_axis.abs() * piece.z;
        for i in 0..steps as i32 {
            let middle = at + turn * along * long * ((i as f32 + 0.5) / steps - 0.5);
            self.turned(materials, middle, round, 0.0, colour, solid);
        }
    }

    fn report(&mut self, what: &str, before: (usize, usize)) {
        println!(
            "  {what}: {} boxes, {} painted, {} at an angle left out",
            self.adds.len() - before.0,
            self.paint.len() - before.1,
            self.skipped
        );
        self.skipped = 0;
    }
}

pub fn extras(tiles: &[&Tile], world: &World, signals: &signals::Layout, houses: &[R4], materials: &mut Materials) -> Extras {
    let mut e = Extras::default();
    let mut before = (0, 0);
    let mut close = |e: &mut Extras, what: &str| {
        e.report(what, before);
        before = (e.adds.len(), e.paint.len());
    };
    // Loose boxes of the city itself that belong to no building: fences, walls, sheds, containers, shelters.
    let near = |r: &R4| houses.iter().any(|h| crate::overlap(h, &[r[0] - 0.6, r[1] - 0.6, r[2] + 0.6, r[3] + 0.6]));
    for b in tiles.iter().flat_map(|t| &t.boxes).filter(|b| b.pitch.abs() < 0.02) {
        let size = Vec3::from(b.size);
        let large = size.max_element();
        let top = b.centre[1] + size.y / 2.0;
        if top < 0.35 || size.y * size.x.max(size.z) < 1.0 || large < 1.2 || b.centre[1] - size.y / 2.0 > 6.0 {
            continue;
        }
        if crate::outline(b).is_some_and(|r| near(&r)) {
            continue;
        }
        e.block(materials, b.centre.into(), size, b.yaw, b.colour, true, 260.0);
    }
    close(&mut e, "loose boxes of the city");
    for (_, blocks) in oc_economy::buildings::all(|p: Vec2| world.ground(p, 1.0, 0.0)) {
        for b in blocks {
            e.block(materials, b.centre, b.size, b.yaw, b.colour, b.solid, 300.0);
        }
    }
    close(&mut e, "garages, dealer and tow lot");
    for l in oc_hideouts::layout::LAYOUTS.iter() {
        for b in &l.blocks {
            e.block(materials, b.centre, b.size, b.yaw, b.colour, b.solid, 300.0);
        }
        println!("    {}: heart {}, ways in {:?}", l.id, l.heart, l.ways.iter().map(|w| w.1.to_array()).collect::<Vec<_>>());
    }
    close(&mut e, "hideouts");
    for b in oc_army::depot::Depot::built_in().blocks {
        e.block(materials, b.at, b.size, b.yaw, b.colour, b.solid, 300.0);
    }
    close(&mut e, "army depot");
    // What lives by the hour in the city, as far as it always stands there, and the villages outside.
    for p in oc_citylife::shapes::sets(&|p| world.ground(p, 1.0, 0.0)).iter().filter(|s| s.always).flat_map(|s| &s.parts) {
        e.leaning(materials, p.at, p.size, [p.yaw, p.pitch, p.roll], p.colour, p.solid);
    }
    close(&mut e, "places that live by the hour");
    for b in oc_wilds::places::PLACES.iter().flat_map(|p| &p.shape.bricks).filter(|b| b.seen) {
        e.leaning(materials, b.at, b.size, [b.yaw, b.pitch, 0.0], b.colour, b.solid);
    }
    close(&mut e, "what is built in the wilds");
    for s in SLABS.iter() {
        let colour = match s.stuff {
            Stuff::Wood => 0x8a7354,
            Stuff::Stone => 0x9a978e,
            Stuff::Steel => 0x6d7378,
        };
        let wet = still(Vec2::new((s.low.x + s.high.x) / 2.0, (s.low.z + s.high.z) / 2.0)).unwrap_or(f32::MIN);
        // A gangway that slopes becomes steps.
        let steps = if s.drop.abs() > 0.1 { ((s.high.x - s.low.x) / 0.8).ceil() as usize } else { 1 };
        let thick = s.high.y - s.low.y;
        for i in 0..steps {
            let at = |i: usize| s.low.x + (s.high.x - s.low.x) * i as f32 / steps as f32;
            let (x0, x1) = (at(i), at(i + 1));
            let y1 = s.top((x0 + x1) / 2.0);
            // Nothing is seen below the water.
            let y0 = (if steps > 1 { y1 - thick.min(0.3) } else { s.low.y }).max(wet);
            if y1 > y0 + 0.03 {
                let material = materials.get(hex(colour), false);
                let far = if x1 - x0 < 0.5 { 120.0 } else { 400.0 };
                e.adds.push(Add { rect: [x0, s.low.z, x1, s.high.z], y: [y0, y1], material, sign: None, far });
            }
        }
    }
    close(&mut e, "piers");
    for p in tiles.iter().flat_map(|t| &t.props) {
        let (size, colour) = match p.kind.as_str() {
            "hydrant" => (Vec3::new(0.38, 0.8, 0.38), 0xb03426),
            "bin" => (Vec3::new(0.54, 0.95, 0.54), 0x3f5a4a),
            "bench" => (Vec3::new(1.8, 0.5, 0.6), 0x7a5a3a),
            _ => continue,
        };
        e.block(materials, Vec3::new(p.x, p.y + size.y / 2.0, p.z), size, p.yaw, colour, true, 70.0);
    }
    close(&mut e, "hydrants, bins and benches");
    // The arms from which signals and street names hang.
    let steel = materials.get([74.0, 80.0, 84.0], false);
    let black = materials.get([38.0, 40.0, 42.0], false);
    let upright = |at: Vec2, half: f32| [at.x - half, at.y - half, at.x + half, at.y + half];
    for p in &signals.poles {
        let high = if signals.masts.iter().any(|m| m.foot == *p) { 5.45 } else { 3.6 };
        e.adds.push(Add { rect: upright(Vec2::new(p.x, p.z), 0.0625), y: [0.0, high], material: steel, sign: None, far: 150.0 });
    }
    for m in &signals.masts {
        let from = Vec2::new(m.foot.x, m.foot.z);
        let to = from + m.way * m.reach;
        let (low, high) = (from.min(to) - 0.0625, from.max(to) + 0.0625);
        e.adds.push(Add { rect: [low.x, low.y, high.x, high.y], y: [5.3, 5.42], material: steel, sign: None, far: 150.0 });
        e.adds.push(Add { rect: upright(to, 0.17), y: [4.5, 5.5], material: black, sign: None, far: 150.0 });
    }
    close(&mut e, "signal posts and arms");
    e
}

/// How many pieces of buildings one can walk into from outside, although here they are solid: `(pieces, square metres)`.
pub fn rooms(world: &World, houses: &[R4]) -> (usize, f32) {
    const STEP: f32 = 0.5;
    let (mut count, mut area) = (0, 0.0);
    for h in houses {
        let (x0, z0) = (h[0] - 2.0, h[1] - 2.0);
        let (nx, nz) = (((h[2] - h[0] + 4.0) / STEP) as usize, ((h[3] - h[1] + 4.0) / STEP) as usize);
        let at = |i: usize| Vec2::new(x0 + (i % nx) as f32 * STEP, z0 + (i / nx) as f32 * STEP);
        let deep = |i: usize| {
            let p = at(i);
            p.x > h[0] + 0.8 && p.x < h[2] - 0.8 && p.y > h[1] + 0.8 && p.y < h[3] - 0.8
        };
        let outside = |i: usize| {
            let p = at(i);
            !houses.iter().any(|h| p.x > h[0] - 0.4 && p.x < h[2] + 0.4 && p.y > h[1] - 0.4 && p.y < h[3] + 0.4)
        };
        let free = |i: usize| world.slide(at(i), 0.28, 0.45, 1.8).1.is_none();
        let mut seen = vec![false; nx * nz];
        let mut next: Vec<usize> = (0..nx * nz).filter(|&i| i < 4 * nx || i >= (nz - 4) * nx || i % nx < 4 || i % nx >= nx - 4).collect();
        next.retain(|&i| outside(i) && free(i));
        next.iter().for_each(|&i| seen[i] = true);
        let mut found = 0;
        while let Some(i) = next.pop() {
            found += deep(i) as usize;
            for n in [i.wrapping_sub(1), i + 1, i.wrapping_sub(nx), i + nx] {
                if n < nx * nz && !seen[n] && (n / nx == i / nx || n % nx == i % nx) && free(n) {
                    seen[n] = true;
                    next.push(n);
                }
            }
        }
        if found >= 16 {
            count += 1;
            area += found as f32 * STEP * STEP;
        }
    }
    (count, area)
}
