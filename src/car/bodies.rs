//! The shape of the bodies as one sees it from outside: `tools/convert-cars.mjs` and the `make-*.mjs` of the vehicles make them.

use super::Model;
use bevy::prelude::*;
use oc_vehicles::facts;
use oc_workshop::shape::{Frame, plate_place};
use std::path::{Path, PathBuf};

/// Every body with four wheels, and how many triangles it had when its corners were still folded.
const BODIES: [(&str, usize); 21] = [
    ("mote_hatch", 394),
    ("vireo_coupe", 446),
    ("halden_suv", 420),
    ("linden_saloon", 420),
    ("skarv_gt", 394),
    ("tolvan_box", 498),
    ("police_saloon", 420),
    ("city_taxi", 364),
    ("ambulance_van", 322),
    ("fire_engine", 440),
    ("dray_box", 214),
    ("bobbin_city", 376),
    ("harrow_pickup", 432),
    ("marlow_cabrio", 516),
    ("brannock_muscle", 420),
    ("merrow_sedan", 452),
    ("tarn_offroad", 644),
    ("carter_van", 472),
    ("sirel_sport", 452),
    ("city_bus", 1308),
    ("tow_truck", 484),
];

/// The bodies with round corners, and at which ends: 1 in front, -1 behind.
const ROUND: [(&str, &[f32]); 5] = [
    ("skarv_gt", &[1.0, -1.0]),
    ("linden_saloon", &[1.0, -1.0]),
    ("vireo_coupe", &[1.0, -1.0]),
    ("mote_hatch", &[1.0]),
    ("halden_suv", &[1.0]),
];

fn file(id: &str, kind: &str) -> PathBuf {
    crate::game::car_file(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"), id, kind)
}

/// The first face that a look meets from outside: how far off, which one, and where on it.
fn first(faces: &[[[f32; 8]; 3]], from: Vec3, way: Vec3) -> Option<(f32, usize, Vec2)> {
    let at = |c: &[f32; 8]| Vec3::new(c[0], c[1], c[2]);
    let met = faces.iter().enumerate().filter_map(|(i, f)| {
        let (along, up, to) = (at(&f[1]) - at(&f[0]), at(&f[2]) - at(&f[0]), from - at(&f[0]));
        let (p, q) = (way.cross(up), to.cross(along));
        let det = along.dot(p);
        if det < 1e-9 {
            return None;
        }
        let (u, v, far) = (to.dot(p) / det, way.dot(q) / det, up.dot(q) / det);
        (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far > 0.0).then_some((far, i, Vec2::new(u, v)))
    });
    met.min_by(|a, b| a.0.total_cmp(&b.0))
}

/// A look at a corner of the body, `degrees` away from straight ahead (`end` 1) or straight from behind (-1), and `deep` metres inside
/// of the corner of its box.
fn at_corner(model: &Model, end: f32, side: f32, y: f32, degrees: f32, deep: f32) -> (Vec3, Vec3) {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let way = Vec3::new(side * sin, 0.0, end * cos);
    let far = if end > 0.0 { model.z[1] } else { -model.z[0] };
    (Vec3::new(side * (model.size[0] / 2.0 - deep), y, end * (far - deep)) + way * 3.0, -way)
}

#[test]
fn round_bodies_cost_hardly_a_triangle_more() {
    for (id, before) in BODIES {
        let now = Model::read(&file(id, "json")).unwrap().vertices.len() / 3;
        assert!(now * 100 <= before * 103, "{id}: {now} triangles, and there were {before}");
    }
}

/// Up to 40 degrees the renderer smooths a fold (`stage::car_mesh`); a little more, on a bumper, still looks round. It was up to 100.
#[test]
fn the_corners_of_the_round_cars_are_not_folded() {
    for (id, ends) in ROUND {
        let model = Model::read(&file(id, "json")).unwrap();
        let faces = model.vertices.as_chunks::<3>().0;
        for (&end, side, y) in ends.iter().flat_map(|e| [1.0, -1.0].into_iter().flat_map(move |s| [0.42, 0.5, 0.58].map(|y| (e, s, y)))) {
            let heading = |step: i32| {
                let (from, way) = at_corner(&model, end, side, y, step as f32 * 3.0, 0.5);
                let f = &faces[first(faces, from, way)?.1];
                let [a, b, c] = [0, 1, 2].map(|k| Vec3::new(f[k][0], f[k][1], f[k][2]));
                let n = (b - a).cross(c - a);
                Some((side * n.x).atan2(end * n.z).to_degrees())
            };
            let all: Vec<f32> = (0..=30).filter_map(heading).collect();
            let fold = all.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
            assert!(all.len() > 25 && fold < 50.0, "{id}: a fold of {fold} degrees at end {end}, side {side}, {y} m up");
        }
    }
}

/// Seen from ahead to the side, a lamp goes on round the corner at nearly the same height. There were notches of up to a hand's width.
#[test]
fn lamps_go_round_the_corner_without_a_notch() {
    for (id, least) in [("police_saloon", 0.55), ("city_taxi", 0.55), ("ambulance_van", 0.7), ("linden_saloon", 0.85)] {
        let model = Model::read(&file(id, "json")).unwrap();
        let skin = crate::look::read_skin(&file(id, "png")).unwrap();
        let faces = model.vertices.as_chunks::<3>().0;
        for side in [1.0, -1.0] {
            let lamp = |y: f32, degrees: f32| {
                let (from, way) = at_corner(&model, 1.0, side, y, degrees, 0.4);
                first(faces, from, way).is_some_and(|(_, i, at)| {
                    let f = &faces[i];
                    let [x, y] = [6, 7].map(|k| f[0][k] * (1.0 - at.x - at.y) + f[1][k] * at.x + f[2][k] * at.y);
                    let texel = |v: f32| ((v * 128.0) as usize).min(127);
                    crate::look::skin_code(skin[(texel(y) * 128 + texel(x)) * 4 + 3]) == 64
                })
            };
            let rows = (30..150).map(|y| (0..7).filter(|k| lamp(y as f32 / 100.0, 25.0 + 5.0 * *k as f32)).count());
            let rows: Vec<usize> = rows.filter(|n| *n > 0).collect();
            let whole = rows.iter().filter(|n| **n == 7).count() as f32 / rows.len().max(1) as f32;
            assert!(whole > least, "{id}, side {side}: {whole} of its lamp goes all round, of {} cm", rows.len());
        }
    }
}

/// The wall behind a cab looks back like the rear end, and wore its tail lamps; the front of a load box wore head lamps and a grille.
#[test]
fn no_wall_in_the_middle_of_a_body_wears_lamps() {
    const GRID: usize = 12;
    for (id, _) in BODIES {
        // One has lamps on a bar over its roof, the other in its cabin.
        if ["tarn_offroad", "city_bus"].contains(&id) {
            continue;
        }
        let model = Model::read(&file(id, "json")).unwrap();
        let skin = crate::look::read_skin(&file(id, "png")).unwrap();
        let mut deep = [0.0f32; 2];
        for f in model.vertices.as_chunks::<3>().0 {
            for (a, b) in (0..GRID).flat_map(|a| (0..GRID - a).map(move |b| (a, b))) {
                let (a, b) = ((a as f32 + 0.33) / GRID as f32, (b as f32 + 0.33) / GRID as f32);
                let mix = |k: usize| f[0][k] * a + f[1][k] * b + f[2][k] * (1.0 - a - b);
                // A corner may lie right on the edge of the skin.
                let place = |k: usize| ((mix(k) * 128.0) as usize).min(127);
                match crate::look::skin_code(skin[(place(7) * 128 + place(6)) * 4 + 3]) {
                    64 => deep[0] = deep[0].max(model.z[1] - mix(2)),
                    32 => deep[1] = deep[1].max(mix(2) - model.z[0]),
                    _ => {}
                }
            }
        }
        assert!(deep.iter().all(|d| *d < 0.6), "{id}: head and tail lamps up to {deep:?} m from their end");
    }
}

/// Between a tyre and the body over it one looks at the inside of the arch, and not into a hole: 53 and 54 % of the ring round the tyres
/// of the fire engine and the tow truck were open. The body of the Dray ends above its wheels, and the wings of the Skarv are low.
#[test]
fn there_is_no_hole_between_a_tyre_and_the_body() {
    for (id, _) in BODIES {
        let model = Model::read(&file(id, "json")).unwrap();
        let (faces, r) = (model.vertices.as_chunks::<3>().0, model.wheel_radius);
        for side in [1.0, -1.0] {
            let near: Vec<_> = faces.iter().filter(|f| f.iter().any(|c| c[0] * side > 0.0)).copied().collect();
            let (mut open, mut all) = (0, 0);
            for wheel in model.wheels.iter().filter(|w| w[0] * side > 0.0) {
                for (step, ring) in (-16..=16).flat_map(|a| (0..8).map(move |k| (a, k))) {
                    let (sin, cos) = (step as f32 * 5.0).to_radians().sin_cos();
                    let out = r * (1.03 + 0.06 * ring as f32);
                    let from = Vec3::new(side * (model.size[0] / 2.0 + 0.3), r + cos * out, wheel[2] + sin * out);
                    all += 1;
                    open += usize::from(first(&near, from, Vec3::NEG_X * side).is_none_or(|(far, ..)| far > 0.58));
                }
            }
            let (open, most) = (open as f32 / all as f32, if ["dray_box", "skarv_gt"].contains(&id) { 0.5 } else { 0.35 });
            assert!(all == 528 && open < most, "{id}, side {side}: {open} of the ring round its tyres is open");
        }
    }
}

/// A plate from the workshop covers the one that is drawn, or a car would have two. The tools that make the cars say where that is.
/// (It is 15 cm high, and the picture of the fire engine is coarse: a centimetre may be left over.)
#[test]
fn a_plate_of_the_workshop_covers_the_one_in_the_skin() {
    const CARS: [&str; 7] = ["mote_hatch", "linden_saloon", "skarv_gt", "city_taxi", "police_saloon", "ambulance_van", "fire_engine"];
    for (id, end) in CARS.iter().flat_map(|id| [(id, 1.0), (id, -1.0)]) {
        let model = Model::read(&file(id, "json")).unwrap();
        let skin = crate::look::read_skin(&file(id, "png")).unwrap();
        let faces = model.vertices.as_chunks::<3>().0;
        let f = facts::of(id);
        let (size, z) = (Vec3::from(model.size), model.z);
        let frame = Frame { size, z, belly: f.belly, belt: f.belt, bike: false, open: false, plates: model.plates };
        let back = plate_place(&model.vertices, &frame, end).unwrap();
        let drawn = |y: &f32| {
            first(faces, Vec3::new(0.1, *y, end * 9.0), Vec3::NEG_Z * end).is_some_and(|(_, i, at)| {
                let f = &faces[i];
                let [x, y] = [6, 7].map(|k| f[0][k] * (1.0 - at.x - at.y) + f[1][k] * at.x + f[2][k] * at.y);
                let texel = (((y * 128.0) as usize).min(127) * 128 + ((x * 128.0) as usize).min(127)) * 4;
                skin[texel..texel + 3] == [222, 222, 210]
            })
        };
        let rows: Vec<f32> = (20..130).map(|y| y as f32 / 100.0).filter(drawn).collect();
        assert!(rows.len() > 1 && rows.iter().all(|y| (y - back.y).abs() < 0.09), "{id}, end {end}: {back} covers not all of {rows:?}");
    }
}
