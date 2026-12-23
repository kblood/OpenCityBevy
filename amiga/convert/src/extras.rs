//! What the game's own crates build on top of the city: garages and gates, hideouts, the army depot, piers, and small street things.

use crate::{
    Materials, R4, hex,
    stand::{ALL, Add},
};
use glam::{EulerRot, Mat3, Vec2, Vec3};
use oc_amiga_render::city::{EAST, NORTH, SOUTH, WEST};
use oc_city::{
    collide::World,
    export::{SOLID, Tile},
};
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
        self.adds.push(Add { rect, y, material, sign: None, faces: ALL, far });
    }

    /// A box at any angle, as steps along the axes. What lies on the ground is painted, and what is too small to be missed is not there.
    fn turned(&mut self, materials: &mut Materials, at: Vec3, size: Vec3, yaw: f32, colour: u32, solid: bool) {
        let mut sides = size.to_array();
        sides.sort_by(f32::total_cmp);
        // A post is thin, but it stops a car.
        let least = if solid && size.y > 0.7 {
            0.04
        } else if solid {
            0.2
        } else {
            1.0
        };
        if sides[1] < least {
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

    /// A thin part that is seen from the street all the same.
    fn thin(&mut self, materials: &mut Materials, at: Vec3, size: Vec3, [yaw, pitch, roll]: [f32; 3], colour: u32) {
        let from = self.adds.len();
        self.leaning(materials, at, size, [yaw, pitch, roll], colour, true);
        self.adds[from..].iter_mut().for_each(|a| a.far = 110.0);
    }

    fn bar(&mut self, materials: &mut Materials, at: Vec3, size: Vec3, colour: u32, far: f32) {
        let (low, high) = (at - size / 2.0, at + size / 2.0);
        let material = materials.get(hex(materials.like(colour)), false);
        self.adds.push(Add { rect: [low.x, low.z, high.x, high.z], y: [low.y, high.y], material, sign: None, faces: ALL, far });
    }

    /// The two rims of the big wheel, which look the same however it is turned, and its legs. The cabins and the lamps on the
    /// spokes move, so the play program draws them.
    fn wheel(&mut self, materials: &mut Materials, foot: Vec3) {
        use oc_citylife::wheel::{HUB, RADIUS};
        const STEPS: i32 = 16;
        let hub = foot + Vec3::Y * HUB;
        let on = |i: i32| Vec2::from_angle(i as f32 / STEPS as f32 * std::f32::consts::FRAC_PI_2) * RADIUS;
        for (z, far) in [(-0.95, 420.0), (0.95, 160.0)] {
            for i in 0..STEPS {
                let (a, b) = (on(i), on(i + 1));
                let (middle, wide, high) = ((a + b) / 2.0, a.x - b.x, b.y - a.y + 0.2);
                for (x, y) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
                    // The outermost columns go through from above the hub to below it.
                    let at = Vec3::new(middle.x * x, middle.y * y, z);
                    self.bar(materials, hub + at, Vec3::new(wide.max(0.13), high, 0.16), 0xf0ede4, far);
                }
            }
        }
        for z in [-1.35, 1.35] {
            for x in [-4.6, 4.6] {
                const PIECES: i32 = 9;
                for i in 0..PIECES {
                    let up = (i as f32 + 0.5) / PIECES as f32;
                    let at = foot + Vec3::new(x * (1.0 - up), HUB * up, z);
                    self.bar(materials, at, Vec3::new(4.6 / PIECES as f32 + 0.06, HUB / PIECES as f32 + 0.05, 0.2), 0x3a6ea5, 260.0);
                }
            }
        }
        self.bar(materials, hub, Vec3::new(1.0, 1.0, 1.6), 0xc8402e, 260.0);
    }

    /// A thin bar of which only the sides along its length are drawn: nobody misses its ends, or its top and underside.
    fn rung(&mut self, materials: &mut Materials, at: Vec3, size: Vec3, colour: u32, far: f32) {
        self.bar(materials, at, size, colour, far);
        if let Some(a) = self.adds.last_mut() {
            a.faces = match (size.x > size.y, size.z > size.y) {
                (true, _) => NORTH | SOUTH,
                (_, true) => WEST | EAST,
                _ => WEST | EAST | NORTH | SOUTH,
            };
        }
    }

    /// A crane over the building site, for its outline: the game has none. Its mast stands round a lamp post that is solid.
    /// No part lies over another: what overlaps from above is cut into columns, and each piece is seen as far as the largest.
    fn crane(&mut self, materials: &mut Materials, foot: Vec3) {
        const HIGH: f32 = 24.0;
        const COLOUR: u32 = 0xe0a028;
        for (x, z) in [(-0.6, -0.6), (0.6, -0.6), (-0.6, 0.6), (0.6, 0.6)] {
            self.rung(materials, foot + Vec3::new(x, HIGH / 2.0 + 1.0, z), Vec3::new(0.16, HIGH + 2.0, 0.16), COLOUR, 420.0);
        }
        for i in 1..=8 {
            let y = HIGH * i as f32 / 8.0;
            for side in [-0.6, 0.6] {
                self.rung(materials, foot + Vec3::new(0.0, y, side), Vec3::new(1.04, 0.14, 0.1), COLOUR, 160.0);
                self.rung(materials, foot + Vec3::new(side, y, 0.0), Vec3::new(0.1, 0.14, 1.04), COLOUR, 160.0);
            }
        }
        // The arm: a rail on each side of the mast and one above, with its struts. Then the weight behind, the cab under it and
        // a load on the rope.
        let top = foot + Vec3::Y * (HIGH + 0.3);
        for side in [-0.78, 0.78] {
            self.bar(materials, top + Vec3::new(side, 0.0, 6.5), Vec3::new(0.16, 0.3, 29.0), COLOUR, 420.0);
        }
        for (from, to) in [(-5.0, -0.7), (0.7, 13.2)] {
            self.rung(materials, top + Vec3::new(0.0, 1.5, (from + to) / 2.0), Vec3::new(0.2, 0.2, to - from), COLOUR, 420.0);
        }
        for z in [-4.9, -2.8, 2.8, 4.9, 7.0, 9.1, 11.2, 13.1] {
            self.rung(materials, top + Vec3::new(0.0, 0.7, z), Vec3::new(0.2, 1.4, 0.16), COLOUR, 200.0);
        }
        self.bar(materials, top + Vec3::new(0.0, -0.4, -6.8), Vec3::new(1.36, 1.5, 2.4), 0x8d949b, 420.0);
        self.bar(materials, top + Vec3::new(1.65, -1.3, 0.0), Vec3::new(1.5, 1.9, 1.5), 0xf0ede4, 296.0);
        self.rung(materials, top + Vec3::new(0.0, -5.9, 15.0), Vec3::new(0.1, 11.7, 0.1), 0x2b2d33, 200.0);
        self.bar(materials, top + Vec3::new(0.0, -12.1, 15.0), Vec3::new(1.0, 0.5, 3.2), 0xd0a868, 296.0);
    }

    /// Poles and two decks of boards behind a wall that is being put up.
    fn scaffold(&mut self, materials: &mut Materials, at: Vec3, poles: i32) {
        let long = (poles - 1) as f32 * 1.7;
        for i in 0..poles {
            for z in [-0.5, 0.5] {
                self.rung(materials, at + Vec3::new(i as f32 * 1.7 - long / 2.0, 2.6, z), Vec3::new(0.09, 5.2, 0.09), 0x8d949b, 160.0);
            }
        }
        for y in [2.3, 4.3] {
            self.bar(materials, at + Vec3::Y * y, Vec3::new(long + 0.4, 0.1, 0.86), 0x9a7448, 260.0);
            self.rung(materials, at + Vec3::new(0.0, y + 0.85, -0.6), Vec3::new(long, 0.08, 0.06), 0x8d949b, 160.0);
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

/// The trunk of a palm: it becomes a tree with a crown.
pub fn palm(b: &oc_wilds::shape::Brick) -> bool {
    !b.seen && b.solid && b.size.x == 0.34 && b.size.y > 3.0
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
    // What hardly stands out from a wall is not missed. A house may be several rectangles side by side.
    let within = |r: &R4| {
        let covered = |x: f32, z: f32| houses.iter().any(|h| x > h[0] - 0.35 && x < h[2] + 0.35 && z > h[1] - 0.35 && z < h[3] + 0.35);
        let (nx, nz) = (((r[2] - r[0]) / 2.0).ceil().max(1.0) as i32, ((r[3] - r[1]) / 2.0).ceil().max(1.0) as i32);
        let at = |from: f32, to: f32, i: i32, n: i32| from + (to - from) * i as f32 / n as f32;
        (0..=nx).all(|i| (0..=nz).all(|j| covered(at(r[0], r[2], i, nx), at(r[1], r[3], j, nz))))
    };
    for b in tiles.iter().flat_map(|t| &t.boxes) {
        let size = Vec3::from(b.size);
        let large = size.max_element();
        let top = b.centre[1] + size.y / 2.0;
        let foot = b.centre[1] - size.y / 2.0;
        // Nobody may walk into what is not drawn, however thin; and the shelters at the stops have a roof.
        let bars = b.flags & SOLID != 0 && size.y >= 0.35 && top > 0.5 && foot < 2.2;
        let roof = foot < 4.0 && size.x.min(size.z) > 1.5;
        if top < 0.35 || foot > 6.0 || !(bars || roof || size.y * size.x.max(size.z) >= 1.0 && large >= 1.2) {
            continue;
        }
        let hidden = |r: R4| if bars { within(&r) } else { near(&r) };
        if crate::outline(b).is_some_and(hidden) {
            continue;
        }
        if b.pitch.abs() < 0.02 {
            e.block(materials, b.centre.into(), size, b.yaw, b.colour, true, 260.0);
        } else if bars {
            e.leaning(materials, b.centre.into(), size, [b.yaw, b.pitch, 0.0], b.colour, true);
        }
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
    let transit = [oc_transit::tram::blocks(), oc_transit::ferry::blocks(), oc_transit::depot::blocks()];
    for s in transit.iter().flatten().flat_map(|(_, slabs)| slabs) {
        e.turned(materials, s.at, s.size, 0.0, s.colour, s.solid);
    }
    close(&mut e, "tram, ferry and bus depot");
    for (_, blocks) in oc_leisure::build::all(|p: Vec2| world.ground(p, 1.0, 0.0)) {
        for b in blocks {
            e.turned(materials, b.centre, b.size, b.yaw, b.colour, b.solid);
        }
    }
    close(&mut e, "places for fun");
    // What lives by the hour in the city, as far as it always stands there, and the villages outside.
    for p in oc_citylife::shapes::sets(&|p| world.ground(p, 1.0, 0.0)).iter().filter(|s| s.always).flat_map(|s| &s.parts) {
        // Striped cloth over a stall, and the bare posts of a wall that is being put up, say what the place is.
        let mut sides = p.size.to_array();
        sides.sort_by(f32::total_cmp);
        let (cloth, post) = (p.at.y > 1.8 && sides[1] >= 0.2 && sides[2] >= 0.5, p.size.y > 2.0);
        if !p.solid && (cloth || post) {
            e.thin(materials, p.at, p.size, [p.yaw, p.pitch, p.roll], p.colour);
        } else {
            e.leaning(materials, p.at, p.size, [p.yaw, p.pitch, p.roll], p.colour, p.solid);
        }
    }
    close(&mut e, "places that live by the hour");
    let ground = |p: Vec2| Vec3::new(p.x, world.ground(p, 1.0, 0.0), p.y);
    e.wheel(materials, ground(oc_citylife::wheel::FOOT));
    e.crane(materials, ground(oc_citylife::places::SITE + Vec2::new(-9.0, -8.0)));
    // The first ends where the mast of the crane stands.
    for (at, poles) in [(Vec2::new(264.75, 51.9), 4), (Vec2::new(276.0, 48.6), 5)] {
        e.scaffold(materials, ground(at), poles);
    }
    close(&mut e, "wheel, crane and scaffolding");
    // Rails, barrels and the well have finer shapes in the game; here they are the boxes that stop one there.
    for b in oc_wilds::places::PLACES.iter().flat_map(|p| &p.shape.bricks).filter(|b| (b.seen || b.solid) && !palm(b)) {
        e.leaning(materials, b.at, b.size, [b.yaw, b.pitch, 0.0], b.colour, b.solid);
    }
    close(&mut e, "what is built in the wilds");
    for b in oc_air::places::bricks().iter().filter(|b| b.seen || b.solid) {
        e.turned(materials, b.at, b.size, b.yaw, b.colour, b.solid);
    }
    close(&mut e, "airfield and pads");
    for p in oc_finds::ramps::RAMPS.iter().flat_map(|r| r.parts()).chain(oc_finds::ramps::cart()) {
        e.leaning(materials, p.centre, p.size, [p.yaw, p.pitch, 0.0], p.colour, p.solid.is_some());
    }
    close(&mut e, "ramps");
    for s in &oc_cycling::stands::STANDS {
        let at = s.point(0.0, 0.0);
        for b in oc_cycling::stands::blocks(s, world.ground(at, 1.0, 0.0)) {
            e.turned(materials, b.centre, b.size, b.yaw, b.colour, b.solid);
        }
    }
    for b in oc_hideouts::turf::CORNERS.iter().flat_map(|c| c.wall_blocks()) {
        e.turned(materials, b.centre, b.size, b.yaw, b.colour, b.solid);
    }
    close(&mut e, "bicycle stands and corners");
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
                e.adds.push(Add { rect: [x0, s.low.z, x1, s.high.z], y: [y0, y1], material, sign: None, faces: ALL, far });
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
        e.adds.push(Add {
            rect: upright(Vec2::new(p.x, p.z), 0.0625),
            y: [0.0, high],
            material: steel,
            sign: None,
            faces: ALL,
            far: 150.0,
        });
    }
    for m in &signals.masts {
        let from = Vec2::new(m.foot.x, m.foot.z);
        let to = from + m.way * m.reach;
        let (low, high) = (from.min(to) - 0.0625, from.max(to) + 0.0625);
        e.adds.push(Add { rect: [low.x, low.y, high.x, high.y], y: [5.3, 5.42], material: steel, sign: None, faces: ALL, far: 150.0 });
        e.adds.push(Add { rect: upright(to, 0.17), y: [4.5, 5.5], material: black, sign: None, faces: ALL, far: 150.0 });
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
