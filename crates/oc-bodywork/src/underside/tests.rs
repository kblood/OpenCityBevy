//! Every car of the game from below.

use super::*;
use serde_json::{Value, from_value};

struct Model {
    id: String,
    vertices: Vec<Vertex>,
    size: [f32; 3],
    z: [f32; 2],
    wheels: [[f32; 3]; 4],
    radius: f32,
    steer: f32,
    rear_drive: f32,
}

impl Model {
    fn under(&self) -> Under<'_> {
        Under {
            vertices: &self.vertices,
            size: self.size.into(),
            z: self.z,
            wheels: self.wheels,
            radius: self.radius,
            steer: self.steer,
            rear_drive: self.rear_drive,
        }
    }
}

/// All models with four wheels.
fn models() -> Vec<Model> {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let mut all = Vec::new();
    for folder in ["cars", "vehicles", "army"] {
        for file in std::fs::read_dir(assets.join(folder)).unwrap().map(|f| f.unwrap().path()) {
            if file.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let v: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
            if v["schema"] != "opencity-bevy.car.v1" || v["wheels"].is_null() {
                continue;
            }
            let get = |key: &str| v[key].clone();
            let number = |v: &Value| v.as_f64().unwrap() as f32;
            all.push(Model {
                id: v["id"].as_str().unwrap().into(),
                vertices: from_value(get("vertices")).unwrap(),
                size: from_value(get("size")).unwrap(),
                z: from_value(get("z")).unwrap(),
                wheels: from_value(get("wheels")).unwrap(),
                radius: number(&v["wheelRadius"]),
                steer: number(&v["tuning"]["maxSteerRad"]),
                rear_drive: number(&v["tuning"]["rearDrive"]),
            });
        }
    }
    assert!(all.len() > 20, "{} models", all.len());
    all
}

/// Points all over a face.
fn points(f: &Face) -> impl Iterator<Item = Vec3> + '_ {
    let [a, b, c, d] = f.at;
    (0..25).map(move |i| {
        let (s, t) = ((i % 5) as f32 / 4.0, (i / 5) as f32 / 4.0);
        a.lerp(b, s).lerp(d.lerp(c, s), t)
    })
}

/// Tells of the first faults of every model at once.
fn check(of: impl Fn(&Model, &mut Vec<String>)) {
    let mut all = Vec::new();
    for m in models() {
        let mut faults = Vec::new();
        of(&m, &mut faults);
        all.extend(faults.iter().take(3).map(|f| format!("{}: {f} ({} in all)", m.id, faults.len())));
    }
    assert!(all.is_empty(), "{all:#?}");
}

#[test]
fn it_stays_off_the_road_and_inside_the_car() {
    check(|m, faults| {
        let faces = of(&m.under());
        if !(40..900).contains(&faces.len()) {
            faults.push(format!("{} faces", faces.len()));
        }
        for p in faces.iter().flat_map(|f| f.at) {
            if !p.is_finite() || p.y < 0.06 {
                faults.push(format!("{p} is in the road"));
            }
            if p.x.abs() > m.size[0] / 2.0 || p.z < m.z[0] - 0.02 || p.z > m.z[1] + 0.02 {
                faults.push(format!("{p} sticks out"));
            }
        }
        for f in &faces {
            if (f.at[1] - f.at[0]).cross(f.at[3] - f.at[0]).length() < 1e-7 {
                faults.push(format!("{:?} has no side", f.at));
            }
        }
    });
}

#[test]
fn the_wheels_turn_beside_it() {
    check(|m, faults| {
        let car = m.under();
        if build(&car) == Build::Tracks {
            return;
        }
        let (r, half) = (m.radius, tyre(m.radius));
        for p in of(&car).iter().flat_map(points) {
            for (i, wheel) in m.wheels.iter().enumerate() {
                let way = p - Vec3::new(wheel[0], r, wheel[2]);
                // What holds the wheel reaches its hub.
                if way.y.hypot(way.z) < 0.16 {
                    continue;
                }
                let turns: &[f32] = if i < 2 { &[-1.0, 0.0, 1.0] } else { &[0.0] };
                for turn in turns {
                    let q = glam::Quat::from_rotation_y(turn * m.steer.min(0.7)) * way;
                    if q.y.hypot(q.z) < r && q.x.abs() < half {
                        faults.push(format!("{p} is in wheel {i}"));
                    }
                }
            }
        }
    });
}

/// From below one sees the pan and not the flat face of the body, but where the wheels are.
#[test]
fn it_covers_the_body() {
    check(|m, faults| {
        let car = m.under();
        let shop = Shop::new(car);
        let below: Vec<Vertex> = (of(&car).iter())
            .flat_map(|f| [0, 1, 2, 0, 2, 3].map(|i| [f.at[i].x, f.at[i].y, f.at[i].z, 0.0, 0.0, 0.0, 0.0, 0.0]))
            .collect();
        let parts = Shop::new(Under { vertices: &below, ..car });
        for pair in shop.ribs.windows(2).filter(|p| p[1].z - p[0].z < STEP * 1.5) {
            for share in [-0.85, -0.5, 0.01, 0.4, 0.85] {
                let (x, z) = (pair[0].edge.min(pair[1].edge) * share, pair[0].z + 0.03);
                let (body, part) = (lowest(shop.down.iter(), x.abs(), z), lowest(parts.down.iter(), x, z));
                if part > body - 0.005 {
                    faults.push(format!("the pan at {part} and the body at {body}, {x} {z}"));
                }
            }
        }
    });
}

#[test]
fn it_goes_by_the_kind_of_car() {
    let all = models();
    let of = |id: &str| build(&all.iter().find(|m| m.id == id).unwrap().under());
    for (kind, ids) in [
        (Build::Shell, &["mote_hatch", "halden_suv", "linden_saloon", "city_taxi"][..]),
        (Build::Sport, &["sirel_sport", "skarv_gt", "vireo_coupe"]),
        (Build::Van, &["carter_van"]),
        (Build::Frame, &["dray_box", "tolvan_box", "city_bus", "tarn_offroad", "harrow_pickup", "army_truck"]),
        (Build::Tracks, &["army_tracked"]),
    ] {
        for id in ids {
            assert_eq!(of(id), kind, "{id}");
        }
    }
}

#[test]
fn the_steel_is_grey_with_some_dirt_and_rust() {
    let all: Vec<[f32; 3]> = (0..TEXELS * TEXELS).map(|i| texel(i % TEXELS, i / TEXELS)).collect();
    assert!(all.iter().flatten().all(|v| (0.0..=1.0).contains(v)));
    let share = |of: &dyn Fn(&[f32; 3]) -> bool| all.iter().filter(|t| of(t)).count() as f32 / all.len() as f32;
    let rust = share(&|t| t[0] > t[2] * 1.7);
    assert!((0.02..0.2).contains(&rust), "{rust} is rust");
    let clean = share(&|t| t[0] - t[2] < 0.02);
    assert!((0.2..0.8).contains(&clean), "{clean} is clean");
}
