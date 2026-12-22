//! What the maps show round the city: the coast, the airfield, the army's depot, the docks and the pads. All of it comes from the
//! data these are built from.

use bevy::math::{Vec2, Vec3};
use oc_air::places::{self, Look};
use oc_army::depot::Depot;
use oc_city::collide::LAND;
use oc_hideouts::layout::LAYOUTS;
use oc_hud::wants::{Chart, Ground, Patch};
use oc_water::water::{self, EDGE, LAKE, LAKE_RADII, MOLE, NORTH, QUAY, SEA, SLABS, SOUTH};

/// Aircraft turn round before they are this far out over the sea.
const SEA_END: f32 = 1700.0;
/// What is lower is no house.
const HOUSE: f32 = 2.5;

/// Seen from above, a box that stands along the axes.
fn plan(ground: Ground, at: Vec3, size: Vec3) -> Patch {
    let (at, half) = (water::flat(at), water::flat(size) / 2.0);
    Patch::new(ground, at - half, at + half)
}

pub fn chart() -> Chart {
    let mut out = Vec::new();
    coast(&mut out);
    airfield(&mut out);
    depot(&mut out);
    let roof = LAYOUTS.iter().flat_map(|l| &l.marks).filter(|m| m.0 == "helipad").map(|m| m.1);
    out.extend(places::PADS.iter().map(|p| p.at).chain(roof).map(|at| plan(Ground::Pad, at, Vec3::splat(places::PAD * 2.0))));
    let v = Vec2::new;
    let names = vec![
        ("Airfield", v(-850.0, places::FENCE.0.y + 22.0)),
        ("Depot", Depot::built_in().middle()),
        ("Harbour", v(EDGE + 60.0, 320.0)),
        ("Beach", v(EDGE, -400.0)),
    ];
    Chart { patches: out, names }
}

fn coast(out: &mut Vec<Patch>) {
    let v = Vec2::new;
    // Where the still water begins on the sand.
    let beach = (0..60).map(|i| QUAY + i as f32).find(|x| water::bottom(v(*x, MOLE - 50.0)) < SEA).unwrap_or(EDGE);
    out.extend([
        Patch::new(Ground::Country, LAND.0, LAND.1),
        Patch::new(Ground::Water, v(EDGE, LAND.0.y), v(SEA_END, LAND.1.y)),
        Patch::new(Ground::Water, v(QUAY, SOUTH), v(EDGE, NORTH)),
        Patch::new(Ground::Sand, v(QUAY, SOUTH), v(beach, MOLE)),
        Patch::oval(Ground::Water, LAKE, LAKE_RADII),
    ]);
    // The mole, the pontoons and their gangways, the jetty; no piles.
    let decks = SLABS.iter().filter(|s| (s.high - s.low).x.min((s.high - s.low).z) > 1.0);
    out.extend(decks.map(|s| Patch::new(Ground::Paved, water::flat(s.low), water::flat(s.high))));
}

fn airfield(out: &mut Vec<Patch>) {
    out.push(Patch::new(Ground::Yard, places::FENCE.0, places::FENCE.1));
    // Paint and masts are left out, and the pads come later.
    for b in places::bricks().iter().filter(|b| b.seen && b.size.x.min(b.size.z) > 2.0) {
        let ground = match b.look {
            _ if b.solid && b.at.y + b.size.y / 2.0 > HOUSE => Ground::House,
            Look::Asphalt => Ground::Road,
            Look::Concrete => Ground::Paved,
            Look::Grass => Ground::Yard,
            _ => continue,
        };
        out.push(plan(ground, b.at, b.size));
    }
    let (x, half) = (places::RUNWAY_X, places::RUNWAY);
    let runway = Vec2::new(x, 0.0);
    out.push(Patch::new(Ground::Runway, runway - half, runway + half));
    let dashes = (-6..=6).map(|i| Vec3::new(x, 0.0, i as f32 * 26.0));
    out.extend(dashes.map(|at| plan(Ground::Line, at, Vec3::new(1.0, 0.0, 13.0))));
}

fn depot(out: &mut Vec<Patch>) {
    let depot = Depot::built_in();
    let [x0, z0, x1, z1] = depot.area;
    out.push(Patch::new(Ground::Paved, Vec2::new(x0, z0), Vec2::new(x1, z1)));
    for b in &depot.blocks {
        let (thin, long) = (b.size.x.min(b.size.z), b.size.x.max(b.size.z));
        if b.solid && b.at.y + b.size.y / 2.0 > HOUSE && long > 2.0 {
            // The wall too: it makes the yard stand out.
            out.push(plan(Ground::House, b.at, b.size));
        } else if !b.solid && (4.0..20.0).contains(&thin) {
            out.push(plan(Ground::Road, b.at, b.size));
        }
    }
    out.push(plan(Ground::Pad, Vec3::new(depot.pad.x, 0.0, depot.pad.y), Vec3::splat(places::PAD * 2.0)));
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
        // As the small map shows it: how many dots have each colour.
        let shown = |x: f32, z: f32, across: i32, scale: f32| {
            let mut c = Canvas::new(across as usize, across as usize);
            let mid = across as f32 / 2.0;
            map.draw(&mut c, Area::new(0, 0, across, across), &Flat { centre: Vec2::new(x, z), mid: (mid, mid), scale, up: UP }, |_, _| {
                true
            });
            let mut inks = BTreeMap::<Vec<u8>, usize>::new();
            c.dots.chunks_exact(4).for_each(|d| *inks.entry(d.to_vec()).or_default() += 1);
            inks
        };
        let ink = |x: f32, z: f32| shown(x, z, 1, 1.0).pop_first().unwrap().0;
        let depot = Depot::built_in();
        for (name, at, least) in [
            ("airfield", Vec2::new(-850.0, 0.0), 6),
            ("depot", depot.middle(), 5),
            ("harbour", Vec2::new(QUAY, water::PONTOONS[0]), 3),
            ("bay pad", Vec2::new(585.0, -60.0), 3),
        ] {
            let inks = shown(at.x, at.y, 52, 0.4);
            let most = *inks.values().max().unwrap();
            assert!(inks.len() >= least && most < 52 * 52 * 4 / 5, "{name}: {inks:?}");
        }
        let (land, sea) = (ink(-1200.0, 400.0), ink(1300.0, 100.0));
        assert_ne!(land, sea);
        assert_eq!((ink(1000.0, -800.0), ink(LAKE.x + 40.0, LAKE.y - 20.0)), (sea.clone(), sea.clone()));
        assert_eq!(ink(630.0, 640.0), land, "the headland");
        for (what, x, z) in [
            ("runway", places::RUNWAY_X + 5.0, 100.0),
            ("the road out", -680.0, 0.0),
            ("beach", QUAY + 10.0, -400.0),
            ("mole", QUAY + 20.0, MOLE),
            ("pontoon", 630.0, water::PONTOONS[1]),
            ("a roof pad", places::PADS[3].at.x, places::PADS[3].at.z),
            ("the tower's pad", 496.0, 69.0),
        ] {
            let own = ink(x, z);
            assert!(own != land && own != sea, "{what} is not on the map");
        }
    }
}
