//! Draws what the workshop fitted: the second colour, plates and spoilers, wheels, dark glass and how low the car sits. A choice
//! that is only looked at is drawn just the same.

use super::shapes;
use crate::{
    car::{Car, Model},
    core::{Built, Fleet},
    look::*,
    stage::{CarParts, DETAIL_DISTANCE, Drawn, Pieces, Stage, car_mesh, sooty},
};
use bevy::{camera::primitives::Aabb, mesh::MeshTag, prelude::*};
use oc_contract::{Vehicle, View};
use oc_vehicles::{damage::Damage, dent::dent, facts};
use oc_workshop::{
    shape::{Face, Frame, coat, kit},
    tune::Tune,
    wants::{Trying, Tuned},
};
use std::{borrow::Cow, collections::HashMap, f32::consts::TAU};

/// The parts of the query that say what is fitted.
pub type Shown = (Option<&'static Tuned>, Option<&'static Trying>);
type Seen<'a> = (Option<&'a Tuned>, Option<&'a Trying>);

fn tune((tuned, trying): Seen<'_>) -> Option<&Tune> {
    trying.map(|t| &t.tune).or(tuned.map(|t| &t.0))
}
pub fn paint(vehicle: &Vehicle, seen: Seen) -> u32 {
    seen.1.map_or(vehicle.paint, |t| t.paint)
}
/// The bits for dark glass, and how much lower the body sits.
pub fn glass_and_drop(seen: Seen) -> (u32, f32) {
    tune(seen).map_or((0, 0.0), |t| (t.windows.min(3) as u32 * TAG_SHADE, t.drop()))
}

/// Where the wheels and the body go from the middle of a car that leans by `angle` on its side and is `off` its place, when its
/// body sits lower by `drop`: low between its wheels however it lies, and a car on its roof still lies on the ground.
pub fn settle(off: Vec2, angle: f32, drop: f32) -> (Vec2, Vec2) {
    let (s, c) = angle.sin_cos();
    let wheels = off - Vec2::Y * drop * (-c).max(0.0);
    (wheels, wheels + Vec2::new(s, -c) * drop)
}

/// What the body's mesh depends on, and what the bolted-on parts depend on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Skin {
    dents: u32,
    second: u32,
    pattern: u8,
    painted: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
struct Bolts {
    dents: u32,
    spoiler: u8,
    colour: u32,
    plate: String,
    soot: u8,
}

/// On a car that is drawn as it was tuned.
#[derive(Component)]
pub struct Coated {
    skin: Skin,
    bolts: Bolts,
    wheels: u8,
    kit: Option<Entity>,
}

fn frame(model: &Model) -> Frame {
    let f = facts::of(&model.id);
    // The one has a black roof, the other none.
    let open = matches!(f.id, "merrow_sedan" | "marlow_cabrio");
    Frame { size: Vec3::from(model.size), z: model.z, belly: f.belly, belt: f.belt, bike: model.bike.is_some(), open }
}

fn coated_mesh(body: &[[f32; 8]], frame: &Frame, pattern: u8, second: u32, skin: usize) -> (Mesh, Aabb) {
    let mut b = Builder::default();
    let first = Paint { colour: [255; 3], code: CAR, layer: Layer::Cars as u8 + skin as u8 };
    let other = Paint { colour: rgb(second), code: COAT, ..first };
    for (t, second) in coat(body, frame, pattern) {
        b.triangle(t.map(|c| Vec3::new(c[0], c[1], c[2])), t.map(|c| Vec2::new(c[6], c[7])), if second { other } else { first });
    }
    b.finish()
}

fn kit_mesh(faces: &[Face], soot: f32) -> (Mesh, Aabb) {
    let mut b = Builder::default();
    for f in faces {
        b.quad(f.corners, [Vec2::ZERO; 4], Paint::new(sooty(f.colour, soot), Layer::Plain));
    }
    b.finish()
}

/// A wheel of the workshop, from the outside in.
struct Rim {
    /// The colours of its sectors, in turn, and how many there are.
    tones: &'static [u32],
    sectors: usize,
    /// Outer edge of the rim, share of the wheel's radius.
    share: f32,
    /// Where the hub is: 1 flush with the tyre, 0 in the middle of the wheel.
    deep: f32,
    /// A ring on the tyre's flank.
    band: Option<u32>,
    cap: Option<u32>,
}
/// In the order of the workshop's list, without the first, which is the works' own.
#[rustfmt::skip]
const RIMS: [Rim; 6] = [
    Rim { tones: &[0xd4d8dc, 0xd4d8dc, 0x17181b, 0x17181b], sectors: 20, share: 0.76, deep: 0.75, band: None, cap: Some(0x9aa0a6) },
    Rim { tones: &[0x26282c, 0x2f3237], sectors: 12, share: 0.7, deep: 0.8, band: None, cap: Some(0x8a8d92) },
    Rim { tones: &[0xc9ced3, 0xaab0b6], sectors: 12, share: 0.62, deep: 0.95, band: Some(0xe9e5d8), cap: Some(0xeef1f4) },
    Rim { tones: &[0xc8a04a, 0x4e3c1c], sectors: 24, share: 0.76, deep: 0.8, band: None, cap: Some(0xc8a04a) },
    Rim { tones: &[0xe2e6ea, 0xa4aab2], sectors: 16, share: 0.82, deep: 0.3, band: None, cap: Some(0xf2f4f6) },
    Rim { tones: &[0xaeb4bc, 0x767c84, 0x2c2f34], sectors: 24, share: 0.72, deep: 0.85, band: Some(0xc23a34), cap: Some(0x2c2f34) },
];

fn rim_mesh(radius: f32, outward: f32, rim: &Rim) -> (Mesh, Aabb) {
    let mut b = Builder::default();
    let half = (radius * 0.5 - 0.1).max(0.105);
    let tyre = 0x1d1e21;
    let n = rim.sectors;
    let at = |r: f32, i: usize, x: f32| {
        let a = i as f32 / n as f32 * TAU;
        Vec3::new(x, a.cos() * r, a.sin() * r)
    };
    let mut quad = |corners: [Vec3; 4], hex: u32| b.quad(corners, [Vec2::ZERO; 4], Paint::new(hex, Layer::Plain));
    // From a wider ring to a narrower one, on the side of `x`.
    let mut ring = |(r0, x0): (f32, f32), (r1, x1): (f32, f32), hex: &dyn Fn(usize) -> u32| {
        for i in 0..n {
            let (o0, o1, i0, i1) = (at(r0, i, x0), at(r0, i + 1, x0), at(r1, i, x1), at(r1, i + 1, x1));
            quad(if x0 > 0.0 { [o0, o1, i1, i0] } else { [o1, o0, i0, i1] }, hex(i));
        }
    };
    let (out, back) = (half * outward, -half * outward);
    let (edge, hub, middle) = (radius * rim.share, out * rim.deep, radius * 0.16);
    let (wide, thin) = (radius * (rim.share + 0.17).min(0.97), radius * (rim.share + 0.04));
    // The flank of the tyre, with its band.
    ring((radius, out), (wide, out), &|_| tyre);
    ring((wide, out), (thin, out), &|_| rim.band.unwrap_or(tyre));
    ring((thin, out), (edge, out), &|_| tyre);
    // A deep rim shows its dish.
    let foot = if rim.deep < 0.5 { edge * 0.8 } else { edge };
    if rim.deep < 0.5 {
        ring((edge, out), (foot, hub), &|i| rim.tones[i / 2 % rim.tones.len()]);
    }
    let (from, end) = (if rim.deep < 0.5 { hub } else { out * 0.97 }, hub);
    ring((foot, from), (middle, end), &|i| rim.tones[i % rim.tones.len()]);
    ring((middle, end), (radius * 0.01, end), &|_| rim.cap.unwrap_or(tyre));
    ring((radius, back), (radius * 0.01, back), &|_| tyre);
    for i in 0..n {
        quad([at(radius, i, -half), at(radius, i + 1, -half), at(radius, i + 1, half), at(radius, i, half)], tyre);
    }
    b.finish()
}

type Row =
    (&'static Car, &'static Built, &'static Vehicle, &'static mut CarParts, Option<&'static Damage>, Shown, Option<&'static mut Coated>);
type Touched = Or<(With<Tuned>, With<Trying>, With<Coated>)>;

/// Gives tuned cars near the camera their looks, one mesh or set of wheels a frame. All others cost nothing.
pub(crate) fn dress(
    mut commands: Commands,
    (view, fleet, stage, pieces): (Res<View>, Res<Fleet>, Res<Stage>, Res<Pieces>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut cars: Query<(Entity, Row), Touched>,
    // Of a model, a choice and a side.
    mut rims: Local<HashMap<(usize, u8, bool), Drawn>>,
) {
    let standard = Tune::default();
    for (entity, (car, built, vehicle, mut parts, damage, seen, coated)) in &mut cars {
        if car.position.distance_squared(view.eye) > DETAIL_DISTANCE * DETAIL_DISTANCE {
            continue;
        }
        let tune = tune(seen).unwrap_or(&standard);
        let model = &fleet.models[built.model];
        let dents = damage.map_or(0, |d| d.version);
        // In steps, so that a burning car is not built again every frame.
        let soot = (damage.map_or(0.0, |d| d.soot()) * 4.0).round();
        let second = tune.second_colour().map(|c| sooty(c, soot / 4.0));
        let skin = Skin { dents, second: second.unwrap_or(0), painted: second.is_some(), pattern: second.map_or(0, |_| tune.pattern) };
        let bolted = tune.spoiler > 0 || !tune.plate.is_empty();
        let bolts = Bolts {
            dents: if bolted { dents } else { 0 },
            spoiler: tune.spoiler,
            colour: if tune.spoiler > 0 { tune.second_colour().unwrap_or(paint(vehicle, seen)) } else { 0 },
            plate: tune.plate.clone(),
            soot: if bolted { soot as u8 } else { 0 },
        };
        let Some(mut coated) = coated else {
            // As the works made it, whatever the body shows now; the next frames go on from here.
            let skin = Skin { dents: u32::MAX, ..Skin::default() };
            commands.entity(entity).try_insert(Coated { skin, bolts: Bolts::default(), wheels: 0, kit: None });
            continue;
        };
        let body = || match damage {
            Some(d) if !d.dents.is_empty() => Cow::Owned(dent(&model.vertices, &d.dents, Vec3::from(model.size))),
            _ => Cow::Borrowed(&model.vertices),
        };
        if coated.skin != skin {
            let drawn = match second {
                Some(second) => shapes::dress(&stage, &mut meshes, coated_mesh(&body(), &frame(model), skin.pattern, second, built.model)),
                None if damage.is_none_or(|d| d.dents.is_empty()) => pieces.bodies[built.model].clone(),
                None => shapes::dress(&stage, &mut meshes, car_mesh(&body(), built.model)),
            };
            commands.entity(parts.body).try_insert(drawn);
            (coated.skin, parts.worn) = (skin, dents);
            return;
        }
        if coated.bolts != bolts {
            let faces = if bolted { kit(&body(), &frame(model), tune, paint(vehicle, seen)) } else { vec![] };
            if let Some(old) = coated.kit.take() {
                commands.entity(old).try_despawn();
            }
            if !faces.is_empty() {
                let drawn = shapes::dress(&stage, &mut meshes, kit_mesh(&faces, soot / 4.0));
                coated.kit = Some(commands.spawn((drawn, MeshTag::new(TAG_TINT | 0xff_ffff), ChildOf(parts.body))).id());
            }
            coated.bolts = bolts;
            return;
        }
        if coated.wheels != tune.wheels && model.bike.is_none() {
            for (wheel, place) in parts.wheels.iter().zip(&model.wheels) {
                let left = place[0] > 0.0;
                let drawn = match RIMS.get((tune.wheels as usize).wrapping_sub(1)) {
                    Some(rim) => {
                        let build = || rim_mesh(model.wheel_radius, if left { 1.0 } else { -1.0 }, rim);
                        let known = rims.entry((built.model, tune.wheels, left));
                        known.or_insert_with(|| shapes::dress(&stage, &mut meshes, build())).clone()
                    }
                    None => pieces.wheels[built.model][left as usize].clone(),
                };
                commands.entity(*wheel).try_insert(drawn);
            }
            coated.wheels = tune.wheels;
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_workshop::tune::Slot;

    #[test]
    fn there_is_a_rim_for_every_choice() {
        assert_eq!(RIMS.len() + 1, Slot::Wheels.choices().len());
        for r in &RIMS {
            assert_eq!(r.sectors % r.tones.len(), 0, "the colours meet");
            for side in [-1.0, 1.0] {
                let (_, bounds) = rim_mesh(0.33, side, r);
                assert!((bounds.half_extents.y - 0.33).abs() < 0.005 && bounds.half_extents.x < 0.12);
                assert!(bounds.center.x.abs() < 1e-3);
            }
        }
    }

    #[test]
    fn a_car_without_tuning_is_as_before() {
        assert_eq!(glass_and_drop((None, None)), (0, 0.0));
        let dark = Tuned(Tune { windows: 2, suspension: 3, ..Tune::default() });
        let (shade, drop) = glass_and_drop((Some(&dark), None));
        assert_eq!(shade, 2 * TAG_SHADE);
        assert!(drop > 0.0 && shade & (TAG_TINT | TAG_LAMPS | TAG_BRAKE) == 0);
    }
}
