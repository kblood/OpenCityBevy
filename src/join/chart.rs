//! What the maps show round the city: the coast, the airfield, the stables, the army's depot, the docks and the pads. All of it comes from the
//! data these are built from.

use bevy::math::{Vec2, Vec3};
use oc_air::places::{self, Look};
use oc_army::depot::Depot;
use oc_city::collide::LAND;
use oc_city::outland::{self, COAST, ISLES, KNOLLS, MARSH, PIERS, ROAD, ROAD_HALF, TRACK, TRACK_HALF};
use oc_horses::places as stables;
use oc_hud::wants::{Chart, Ground, Patch, Stroke};
use oc_transit::{ferry::LANDINGS, lines::LINES, tram::STATIONS};
use oc_water::water::{self, EDGE, LAKE, LAKE_RADII, MOLE, NORTH, QUAY, SEA, SLABS, SOUTH};
use oc_wilds::shape::{self, Brick};
use oc_zoo::layout as zoo;

/// Aircraft turn round before they are this far out over the sea.
const SEA_END: f32 = 3400.0;
/// What is lower is no house.
const HOUSE: f32 = 2.5;

/// What is thinner is drawn as a stroke.
const THIN: f32 = 4.0;

/// Adds something seen from above: least and greatest corner.
fn lay(out: &mut Chart, ground: Ground, low: Vec2, high: Vec2) {
    let (size, middle) = (high - low, (low + high) / 2.0);
    let width = size.min_element();
    if width < THIN {
        let along = if size.x > size.y { Vec2::X } else { Vec2::Y } * (size.max_element() - width) / 2.0;
        out.strokes.push(Stroke { ground, from: middle - along, to: middle + along, width });
    } else {
        out.patches.push(Patch::new(ground, low, high));
    }
}
/// The same with a box that stands along the axes.
fn plan(out: &mut Chart, ground: Ground, at: Vec3, size: Vec3) {
    let (at, half) = (water::flat(at), water::flat(size) / 2.0);
    lay(out, ground, at - half, at + half);
}

pub fn chart() -> Chart {
    let mut out = Chart::default();
    coast(&mut out);
    airfield(&mut out);
    stable(&mut out);
    depot(&mut out);
    wilds(&mut out);
    zoo(&mut out);
    farm(&mut out);
    for pad in &places::PADS {
        plan(&mut out, Ground::Pad, pad.at, Vec3::splat(places::PAD * 2.0));
    }
    transport(&mut out);
    let v = Vec2::new;
    out.names = vec![
        ("Airfield", v(-850.0, places::FENCE.0.y + 22.0)),
        ("Stables", v(-752.0, 672.0)),
        ("Depot", Depot::built_in().middle()),
        ("Harbour", v(EDGE + 60.0, 320.0)),
        ("Beach", v(EDGE, -400.0)),
        ("Heron Flats", v(470.0, -790.0)),
        ("Bus 10", v(0.0, 480.0)),
        ("Bus 20", v(430.0, 507.0)),
        ("Bus 30", v(-597.0, 160.0)),
        ("Bus depot", oc_transit::depot::YARD),
        ("Hangline", v(-300.0, 0.0)),
        ("Ferry", v(LANDINGS[1].berth.x, 230.0)),
        ("Funfair", v(576.0, -125.0)),
        ("Plaza", v(82.0, 50.0)),
        ("Pelicans", v(EDGE - 19.0, MOLE)),
        ("Alligators", LAKE),
        ("Zoo", v(-270.0, -835.0)),
        ("Farm", v(-806.0, 422.0)),
        ("Larkhaven", v(2304.0, 0.0)),
    ];
    out.names.extend(oc_wilds::places::PLACES.iter().filter(|p| !p.name.is_empty()).map(|p| (p.name, p.middle)));
    out
}

/// The wetland with its channels, the road out there, the islands, and what stands on them.
fn wilds(out: &mut Chart) {
    // The country's edge is dry.
    let rim = Vec2::splat(9.0);
    out.patches.push(Patch::new(Ground::Yard, MARSH.0 + rim, MARSH.1 - rim));
    let line = |out: &mut Chart, ground, line: &[Vec2], width| {
        out.strokes.extend(line.windows(2).map(|w| Stroke { ground, from: w[0], to: w[1], width }));
    };
    for (channel, half) in &outland::CHANNELS {
        line(out, Ground::Water, channel, half * 1.6);
    }
    let (at, radii) = outland::LAGOON;
    out.patches.push(Patch::oval(Ground::Water, at, radii));
    out.patches.extend(KNOLLS.iter().map(|k| Patch::oval(Ground::Sand, k.at, k.radii * (1.0 + k.flat) / 2.0)));
    line(out, Ground::Road, &ROAD, ROAD_HALF * 2.0);
    line(out, Ground::Sand, &TRACK, TRACK_HALF * 2.0);
    for i in &ISLES {
        out.patches.push(Patch::oval(Ground::Sand, i.at, i.radii));
        out.patches.push(Patch::oval(Ground::Yard, i.at, i.radii * oc_wilds::land::brow(i)));
    }
    for (ground, inset) in [(Ground::Sand, 0.0), (Ground::Country, COAST.brow())] {
        let (low, high) = COAST.core();
        let wide = COAST.round - inset;
        out.land.push(Patch::new(ground, low - Vec2::X * wide, high + Vec2::X * wide));
        out.land.push(Patch::new(ground, low - Vec2::Y * wide, high + Vec2::Y * wide));
        for at in [low, high, Vec2::new(low.x, high.y), Vec2::new(high.x, low.y)] {
            out.land.push(Patch::oval(ground, at, Vec2::splat(wide)));
        }
    }
    for b in &PIERS {
        lay(out, Ground::Paved, water::flat(b.low), water::flat(b.high));
    }
    // Houses by their roofs, which lie along the axes.
    let bricks = oc_wilds::places::PLACES.iter().flat_map(|p| &p.shape.bricks);
    let roof = |b: &&Brick| b.solid && matches!(b.look, shape::Look::Tiles | shape::Look::Concrete) && b.size.x.min(b.size.z) > 3.0;
    for b in bricks.filter(roof) {
        let size = if b.yaw.sin().abs() > 0.5 { Vec3::new(b.size.z, b.size.y, b.size.x) } else { b.size };
        plan(out, Ground::House, b.at, size);
    }
}

/// The bus lines, the hanging tram with its stations, and the way of the ferry.
fn transport(out: &mut Chart) {
    let mut line = |ground, from: Vec2, to: Vec2, width| out.strokes.push(Stroke { ground, from, to, width });
    for pair in LINES.iter().flat_map(|l| l.drawn.windows(2)) {
        line(Ground::Bus, pair[0].into(), pair[1].into(), 3.0);
    }
    let stations = STATIONS.each_ref().map(|s| Vec2::new(s.x(), 0.0));
    line(Ground::Rail, stations[0], stations[STATIONS.len() - 1], 3.0);
    for s in stations {
        line(Ground::Rail, s - Vec2::X * 6.0, s + Vec2::X * 6.0, 9.0);
    }
    for (a, b) in oc_transit::ferry::ways() {
        line(Ground::Ferry, a, b, 2.0);
    }
}

fn coast(out: &mut Chart) {
    let v = Vec2::new;
    // Where the still water begins on the sand.
    let beach = (0..60).map(|i| QUAY + i as f32).find(|x| water::bottom(v(*x, MOLE - 50.0)) < SEA).unwrap_or(EDGE);
    out.patches.extend([
        Patch::new(Ground::Country, LAND.0, LAND.1),
        Patch::new(Ground::Water, v(EDGE, LAND.0.y), v(SEA_END, LAND.1.y)),
        Patch::new(Ground::Water, v(QUAY, NORTH), v(EDGE, SOUTH)),
        Patch::new(Ground::Sand, v(QUAY, NORTH), v(beach, MOLE)),
        Patch::oval(Ground::Water, LAKE, LAKE_RADII),
    ]);
    // The mole, the pontoons and their gangways, the jetty; no piles.
    for (low, high) in SLABS.iter().map(|s| (water::flat(s.low), water::flat(s.high))).filter(|s| (s.1 - s.0).min_element() > 1.0) {
        lay(out, Ground::Paved, low, high);
    }
}

fn airfield(out: &mut Chart) {
    lay(out, Ground::Yard, places::FENCE.0, places::FENCE.1);
    // Paint and masts are left out, and the pads come later.
    for b in places::bricks().iter().filter(|b| b.seen && b.size.x.min(b.size.z) > 2.0) {
        let ground = match b.look {
            _ if b.solid && b.at.y + b.size.y / 2.0 > HOUSE => Ground::House,
            Look::Asphalt => Ground::Road,
            Look::Concrete => Ground::Paved,
            Look::Grass => Ground::Yard,
            _ => continue,
        };
        plan(out, ground, b.at, b.size);
    }
    let (x, half) = (places::RUNWAY_X, places::RUNWAY);
    let runway = Vec2::new(x, 0.0);
    lay(out, Ground::Runway, runway - half, runway + half);
    for i in -6..=6 {
        plan(out, Ground::Line, Vec3::new(x, 0.0, i as f32 * 26.0), Vec3::new(1.0, 0.0, 13.0));
    }
}

/// Barn, paddock, arena, the track as a ring of strokes, and the road there.
fn stable(out: &mut Chart) {
    lay(out, Ground::Yard, stables::GROUNDS.0, stables::GROUNDS.1);
    lay(out, Ground::Country, stables::PADDOCK.0, stables::PADDOCK.1);
    lay(out, Ground::Sand, stables::ARENA.0, stables::ARENA.1);
    const PIECES: usize = 24;
    let on = |i: usize| stables::on_track(i as f32 * stables::LAP / PIECES as f32, 0.0).0;
    let width = stables::TRACK_HALF * 2.0;
    out.strokes.extend((0..PIECES).map(|i| Stroke { ground: Ground::Sand, from: on(i), to: on(i + 1), width }));
    for b in stables::bricks().iter().filter(|b| b.seen && b.size.x.min(b.size.z) > 2.0) {
        let ground = match b.look {
            _ if b.solid.is_some() && b.at.y + b.size.y / 2.0 > HOUSE && b.pitch == 0.0 => Ground::House,
            stables::Look::Asphalt => Ground::Road,
            _ => continue,
        };
        // What is turned stands along the axes all the same.
        let size = if b.yaw.sin().abs() > 0.7 { Vec3::new(b.size.z, b.size.y, b.size.x) } else { b.size };
        plan(out, ground, b.at, size);
    }
}

fn depot(out: &mut Chart) {
    let depot = Depot::built_in();
    let [x0, z0, x1, z1] = depot.area;
    lay(out, Ground::Paved, Vec2::new(x0, z0), Vec2::new(x1, z1));
    for b in &depot.blocks {
        let (thin, long) = (b.size.x.min(b.size.z), b.size.x.max(b.size.z));
        if b.solid && b.at.y + b.size.y / 2.0 > HOUSE && long > 2.0 {
            // The wall too: it makes the yard stand out.
            plan(out, Ground::House, b.at, b.size);
        } else if !b.solid && (4.0..20.0).contains(&thin) {
            plan(out, Ground::Road, b.at, b.size);
        }
    }
    plan(out, Ground::Pad, Vec3::new(depot.pad.x, 0.0, depot.pad.y), Vec3::splat(places::PAD * 2.0));
}

/// Its paths, pools and houses.
fn zoo(out: &mut Chart) {
    let mut rect = |ground: Ground, [x0, z0, x1, z1]: zoo::Rect| lay(out, ground, Vec2::new(x0, z0), Vec2::new(x1, z1));
    rect(Ground::Yard, zoo::GROUNDS);
    rect(Ground::Road, zoo::ROAD);
    rect(Ground::Paved, zoo::PLAZA);
    for house in [zoo::CAFE, zoo::BARN, zoo::OFFICE, zoo::PENS[zoo::SNAKES].rect] {
        rect(Ground::House, house);
    }
    for (a, b, _) in zoo::WAYS.iter().filter(|w| w.2 == zoo::Way::Path) {
        let (from, to) = (zoo::NODES[*a], zoo::NODES[*b]);
        out.strokes.push(Stroke { ground: Ground::Paved, from, to, width: 2.0 * zoo::PATH_HALF });
    }
    for pen in zoo::PENS.iter() {
        if let Some((middle, radii)) = pen.pool {
            // Pens look along the axes, so a pool lies along them too.
            let (at, end) = (pen.at(middle.x, middle.y), pen.at(middle.x + radii.x, middle.y + radii.y));
            out.patches.push(Patch::oval(Ground::Water, at, (end - at).abs()));
        }
    }
}

fn farm(out: &mut Chart) {
    use oc_farm::places as f;
    for (ground, plots) in [
        (Ground::Yard, &[f::PASTURE, f::SHEEP_FIELD, f::BULL_FIELD, f::GOAT_FIELD, f::PLOUGH_FIELD, f::WHEAT, f::STY, f::HEN_RUN][..]),
        (Ground::Road, &[f::ROAD, f::DRIVE, f::TRACK, f::LANE]),
        (Ground::Paved, &[f::YARD, f::BACK_YARD]),
        (Ground::House, &[f::BARN, f::SHED, f::HOUSE, f::TOOLS, f::HEN_HOUSE]),
    ] {
        plots.iter().for_each(|p| lay(out, ground, p.0, p.1));
    }
    out.patches.push(Patch::oval(Ground::Water, f::POND, f::POND_RADII));
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_city::export::City;
    use oc_hud::{
        canvas::{Area, Canvas},
        city_map::{CityMap, Flat, NORTH as UP},
    };
    use std::collections::BTreeMap;

    #[test]
    fn the_airfield_and_the_depot_are_on_the_map() {
        let city = City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
        let map = CityMap::of(&city, &chart());
        // How many dots have each colour in a square picture.
        let turned = |x: f32, z: f32, across: i32, scale: f32, up: Vec2| {
            let mut c = Canvas::new(across as usize, across as usize);
            let mid = across as f32 / 2.0;
            let view = Flat { centre: Vec2::new(x, z), mid: (mid, mid), scale, up };
            map.draw(&mut c, Area::new(0, 0, across, across), &view, |_, _| true);
            let mut inks = BTreeMap::<Vec<u8>, usize>::new();
            c.dots.chunks_exact(4).for_each(|d| *inks.entry(d.to_vec()).or_default() += 1);
            inks
        };
        let ink = |x: f32, z: f32| turned(x, z, 1, 1.0, UP).pop_first().unwrap().0;
        // All that is wrong, told together.
        let mut wrong = Vec::new();
        let depot = Depot::built_in();
        for (name, at, least) in [
            ("airfield", Vec2::new(-850.0, 0.0), 6),
            ("stables", Vec2::new(-790.0, 730.0), 4),
            ("depot", depot.middle(), 5),
            ("farm", Vec2::new(-820.0, 420.0), 5),
            ("harbour", Vec2::new(QUAY, water::PONTOONS[0]), 3),
            ("bay pad", Vec2::new(585.0, -60.0), 3),
        ] {
            // As the small map shows it.
            let inks = turned(at.x, at.y, 52, 0.4, UP);
            if inks.len() < least || inks.values().any(|n| *n > 52 * 52 * 4 / 5) {
                wrong.push(format!("{name}: {inks:?}"));
            }
        }
        let (land, sea) = (ink(-1200.0, 400.0), ink(1300.0, 100.0));
        if land == sea {
            wrong.push("land looks like sea".into());
        }
        for (what, x, z, like) in [
            ("open sea", 1000.0, -800.0, &sea),
            ("lake", LAKE.x + 40.0, LAKE.y - 20.0, &sea),
            ("headland", 630.0, 640.0, &land),
            ("a channel", 560.0, -930.0, &sea),
        ] {
            let own = ink(x, z);
            if own != *like {
                wrong.push(format!("{what} is {own:?}, not {like:?}"));
            }
        }
        for (what, x, z) in [
            ("runway", places::RUNWAY_X + 5.0, 100.0),
            ("the road out", -680.0, 0.0),
            ("beach", QUAY + 10.0, -400.0),
            ("mole", QUAY + 20.0, MOLE),
            ("pontoon", 630.0, water::PONTOONS[1]),
            ("a roof pad", places::PADS[3].at.x, places::PADS[3].at.z),
            ("the tower's pad", 496.0, 69.0),
            ("the road to the wetland", 150.0, -748.0),
            ("the reeds", 500.0, -960.0),
            ("the bar", 265.5, -805.0),
            ("the lighthouse", 1094.0, -644.0),
            ("the rich man's dock", 970.0, 759.5),
            ("the bare island", 830.0, -780.0),
        ] {
            let own = ink(x, z);
            if own == land || own == sea {
                wrong.push(format!("{what} is not on the map"));
            }
        }
        // Thin things at every scale of both maps, and however the small one is turned.
        let (line, runway) = (ink(places::RUNWAY_X, 0.0), ink(places::RUNWAY_X + 5.0, 0.0));
        let wall = ink(depot.area[2], depot.middle().y);
        for scale in [0.1, 0.17, 0.25, 0.4, 0.55, 1.0, 2.7, 4.0] {
            for up in [UP, Vec2::from_angle(0.4), Vec2::from_angle(2.0)] {
                let field = turned(places::RUNWAY_X, 0.0, 52, scale, up);
                let (white, dark) = (field.get(&line).copied().unwrap_or(0), field.get(&runway).copied().unwrap_or(0));
                if white == 0 || dark <= white {
                    wrong.push(format!("runway at {scale}, {up}: {white} dots of paint, {dark} of asphalt"));
                }
                if !turned(depot.area[2], depot.middle().y, 52, scale, up).contains_key(&wall) {
                    wrong.push(format!("no wall of the depot at {scale}, {up}"));
                }
            }
        }
        assert!(line != runway && wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
