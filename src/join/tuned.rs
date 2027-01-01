//! Draws what the workshop fitted: the second colour, plates and spoilers, wheels, dark glass and how low the car sits. A choice
//! that is only looked at is drawn just the same.

use super::shapes;
use crate::{
    car::{Car, Model},
    core::{Built, Fleet},
    look::*,
    stage::{self, CarParts, CutOpen, Drawn, Pieces, Stage, sooty},
};
use bevy::{camera::primitives::Aabb, mesh::MeshTag, prelude::*};
use oc_contract::{Vehicle, View};
use oc_vehicles::{damage::Damage, dent::dent, facts};
use oc_workshop::{
    decal::Prints,
    shape::{Face, Fitting, Frame, STEEL, coat, fittings},
    tune::Tune,
    wants::{Trying, Tuned},
};
use std::{borrow::Cow, collections::HashMap, f32::consts::TAU};

/// Nearer than this a car gets its looks, at every quality: its second colour is seen from afar.
const SEEN: f32 = 125.0;

/// The parts of the query that say what is fitted.
pub type Shown = (Option<&'static Tuned>, Option<&'static Trying>);
type Seen<'a> = (Option<&'a Tuned>, Option<&'a Trying>);

fn tune((tuned, trying): Seen<'_>) -> Option<&Tune> {
    trying.map(|t| &t.tune).or(tuned.map(|t| &t.0))
}
/// The colour of the seats, where the workshop covered them.
pub fn hide(seen: Seen) -> Option<u32> {
    tune(seen).and_then(Tune::hide)
}
/// Whether there are pictures on it.
pub fn printed(seen: Seen) -> bool {
    tune(seen).is_some_and(|t| t.decals.iter().any(Option::is_some))
}
/// The name that its owner had painted on its sides.
pub fn named(seen: Seen<'_>) -> Option<&str> {
    tune(seen).map(|t| t.name.as_str()).filter(|n| !n.is_empty())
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

/// What the body's mesh depends on.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Skin {
    dents: u32,
    second: u32,
    pattern: u8,
    finish: u8,
    fade_from: u32,
    decals: Prints,
    ink_soot: u8,
    painted: bool,
}
/// What the bolted-on parts depend on.
#[derive(Clone, Debug, Default, PartialEq)]
struct Bolts {
    dents: u32,
    /// The spoiler, bumpers, bonnet, skirts and exhaust.
    parts: [u8; 5],
    colour: u32,
    plate: String,
    /// In quarters, so that a burning car is not built again every frame.
    soot: u8,
}

/// How a body looks, whole or with its doors open. Whoever draws one goes by this.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Outfit {
    skin: Skin,
    bolts: Bolts,
}
impl Outfit {
    pub(crate) fn of(vehicle: &Vehicle, damage: Option<&Damage>, seen: Seen) -> Outfit {
        let dents = damage.map_or(0, |d| d.version);
        let Some(tune) = tune(seen) else { return Outfit { skin: Skin { dents, ..Skin::default() }, ..Outfit::default() } };
        let soot = (damage.map_or(0.0, |d| d.soot()) * 4.0).round();
        let second = tune.second_colour().map(|c| sooty(c, soot / 4.0));
        let pattern = second.map_or(0, |_| tune.pattern);
        let fade_from = if pattern == oc_workshop::tune::FADE { sooty(paint(vehicle, seen), soot / 4.0) } else { 0 };
        let ink_soot = if tune.decals.iter().any(Option::is_some) { soot as u8 } else { 0 };
        let skin = Skin {
            dents,
            second: second.unwrap_or(0),
            painted: second.is_some(),
            pattern,
            finish: tune.finish,
            fade_from,
            decals: tune.decals,
            ink_soot,
        };
        let parts = [tune.spoiler, tune.bumpers, tune.bonnet, tune.skirts, tune.exhaust];
        if parts == [0; 5] && tune.plate.is_empty() {
            return Outfit { skin, bolts: Bolts::default() };
        }
        let colour = if parts != [0; 5] { tune.second_colour().unwrap_or(paint(vehicle, seen)) } else { 0 };
        Outfit { skin, bolts: Bolts { dents, parts, colour, plate: tune.plate.clone(), soot: soot as u8 } }
    }
    /// Nothing on it that its model does not have, but for dents.
    pub(crate) fn plain(&self) -> bool {
        !self.decorated() && !self.bolted()
    }
    fn decorated(&self) -> bool {
        self.skin.painted || self.skin.finish != 0 || self.skin.decals.iter().any(Option::is_some)
    }
    fn bolted(&self) -> bool {
        self.bolts.parts != [0; 5] || !self.bolts.plate.is_empty()
    }
    /// Lays a body, or a part that was cut out of one, in its colours. `skin` is the model's place in the fleet.
    pub(crate) fn lay(&self, b: &mut Builder, body: &[[f32; 8]], model: &Model, skin: usize) {
        parcel_van(b, body, &model.id);
        for (place, decal) in self.skin.decals.iter().enumerate() {
            if let Some(decal) = decal {
                stamp(b, body, model, place, *decal, self.skin.ink_soot);
            }
        }
        // Bits 7 and 6 select the finish in retro.wesl for the two car paints.
        let polish = match self.skin.finish {
            1 => 128,
            2 => 192,
            _ => 0,
        };
        let first = Paint { colour: [255; 3], code: CAR | polish, layer: Layer::Cars as u8 + skin as u8, stuck: false };
        let other = Paint { colour: rgb(self.skin.second), code: COAT | polish, ..first };
        if self.skin.pattern == oc_workshop::tune::FADE {
            let [rear, front] = model.z;
            let from = rgb(self.skin.fade_from);
            for t in body.chunks_exact(3) {
                let points = [0, 1, 2].map(|i| Vec3::new(t[i][0], t[i][1], t[i][2]));
                let uv = [0, 1, 2].map(|i| Vec2::new(t[i][6], t[i][7]));
                let colours = points.map(|p| {
                    let amount = ((front - p.z) / (front - rear)).clamp(0.0, 1.0);
                    let colour = std::array::from_fn(|i| (from[i] as f32 * (1.0 - amount) + other.colour[i] as f32 * amount).round() as u8);
                    Paint { colour, ..other }
                });
                b.triangle_colours(points, uv, colours);
            }
            return;
        }
        let mut put = |t: &[[f32; 8]], paint: Paint| {
            let (at, uv) = (|i: usize| Vec3::new(t[i][0], t[i][1], t[i][2]), |i: usize| Vec2::new(t[i][6], t[i][7]));
            b.triangle([at(0), at(1), at(2)], [uv(0), uv(1), uv(2)], paint);
        };
        if !self.skin.painted {
            return body.chunks_exact(3).for_each(|t| put(t, first));
        }
        for (t, second) in coat(body, &frame(model), self.skin.pattern) {
            put(&t, if second { other } else { first });
        }
    }
    /// What is bolted on, and where each thing stands on the whole body.
    pub(crate) fn fittings(&self, body: &[[f32; 8]], model: &Model) -> Vec<Fitting> {
        if !self.bolted() {
            return Vec::new();
        }
        // The colour is known already.
        let [spoiler, bumpers, bonnet, skirts, exhaust] = self.bolts.parts;
        let plate = self.bolts.plate.clone();
        let tune = Tune { spoiler, bumpers, bonnet, skirts, exhaust, plate, ..Tune::default() };
        fittings(body, &frame(model), &tune, self.bolts.colour)
    }
    pub(crate) fn sheet(&self, faces: &[Face]) -> (Mesh, Aabb) {
        let mut b = Builder::default();
        for f in faces {
            let paint = Paint::new(sooty(f.colour, self.bolts.soot as f32 / 4.0), Layer::Plain);
            b.quad(f.corners, [Vec2::ZERO; 4], if f.colour == STEEL { paint.code(METAL) } else { paint });
        }
        b.finish()
    }
}

/// Origins come from the complete car even when only one torn panel is being drawn.
/// The bonnet reads to someone in front of the car, the roof and the boot lid to someone behind it.
/// On a hatchback the rear print faces back, below the window. Left and right doors
/// read in the same direction to someone standing outside.
fn stamp(b: &mut Builder, body: &[[f32; 8]], model: &Model, place: usize, decal: oc_workshop::decal::Decal, soot: u8) {
    use oc_city::lettering::Surface;
    use oc_workshop::tune::COLOURS;
    if body.is_empty() || !decal.valid() {
        return;
    }
    let ink = Paint::new(sooty(COLOURS[decal.colour as usize].1, soot as f32 / 4.0), Layer::Plain).code(LINING);
    let mut stamp_at = |at, right, up, room| {
        let surface = Surface::new(body, at, right, up, room);
        decal.print(&surface, room, |tri| b.triangle(tri, [Vec2::ZERO; 3], ink));
    };
    let f = frame(model);
    let [back, front] = f.z;
    let (width, long, depth) = (f.size.x, front - back, f.belt - f.belly);
    let shift = decal.shift as f32 - 1.0;
    let x = shift * width * 0.095;
    let id = model.id.as_str();
    let centre = (front + back) * 0.5;
    let top = |z: f32| model.roof.at(z - centre) - 0.25;
    match place {
        0 => {
            let z = front - long * 0.145;
            stamp_at(Vec3::new(x, top(z), z), Vec3::X, Vec3::NEG_Z, Vec2::new(width * 0.58, long * 0.17));
        }
        1 if id != "marlow_cabrio" => {
            let pickup = id == "harrow_pickup";
            let z = centre + long * if pickup { 0.01 } else { -0.10 };
            stamp_at(Vec3::new(-x, top(z), z), Vec3::NEG_X, Vec3::Z, Vec2::new(width * 0.51, long * if pickup { 0.12 } else { 0.17 }));
        }
        2 => {
            for side in [-1.0, 1.0] {
                let at = Vec3::new(side * width * 0.31, f.belly + depth * 0.57, centre - shift * long * 0.083);
                stamp_at(at, Vec3::NEG_Z * side, Vec3::Y, Vec2::new(long * 0.32, depth * 0.66));
            }
        }
        3 if matches!(id, "mote_hatch" | "halden_suv" | "bobbin_city" | "harrow_pickup" | "tarn_offroad") => {
            let at = Vec3::new(-x, f.belt - depth * 0.18, back + long * 0.12);
            stamp_at(at, Vec3::NEG_X, Vec3::Y, Vec2::new(width * 0.50, depth * 0.30));
        }
        3 => {
            let z = back + long * 0.098;
            stamp_at(Vec3::new(-x, top(z), z), Vec3::NEG_X, Vec3::Z, Vec2::new(width * 0.55, long * 0.108));
        }
        _ => {}
    }
}

/// The two halves of the postmark flank the orange parcel. Printed once in the shared body,
/// or clipped to the pieces of the box when a van is damaged.
pub(crate) fn parcel_van(b: &mut Builder, body: &[[f32; 8]], model: &str) {
    if model != "carter_van" {
        return;
    }
    let ink = Paint::new(0x1b3555, Layer::Plain).code(LINING);
    for side in [-1.0, 1.0] {
        let surface =
            oc_city::lettering::Surface::new(body, Vec3::new(side * 1.01, 1.78, -1.4), Vec3::NEG_Z * side, Vec3::Y, Vec2::new(3.1, 0.3));
        for (x, word) in [(-1.1, "WREN"), (1.1, "POST")] {
            surface.write(word, Vec2::new(0.74, 0.25), Vec2::X * x, 0.03, |t| b.triangle(t, [Vec2::ZERO; 3], ink));
        }
    }
}

/// The body of a model with its dents.
pub(crate) fn dented<'a>(model: &'a Model, damage: Option<&Damage>) -> Cow<'a, [[f32; 8]]> {
    match damage {
        Some(d) if !d.dents.is_empty() => Cow::Owned(dent(&model.vertices, &d.dents, Vec3::from(model.size))),
        _ => Cow::Borrowed(&model.vertices),
    }
}

/// On a car that is drawn as it was tuned.
#[derive(Component)]
pub struct Coated {
    skin: Skin,
    bolts: Bolts,
    wheels: u8,
    kit: Option<Entity>,
    /// The body without openings.
    whole: Option<Drawn>,
}
impl Coated {
    /// Something opened: the parts that are bolted on are drawn with the pieces from now on.
    pub(crate) fn opened(&self, commands: &mut Commands) {
        self.show_kit(commands, Visibility::Hidden);
    }
    /// All is shut again: the body as it was before. What changed meanwhile follows within a few frames.
    pub(crate) fn shut(&self, commands: &mut Commands) -> Option<Drawn> {
        self.show_kit(commands, Visibility::Inherited);
        self.whole.clone()
    }
    fn show_kit(&self, commands: &mut Commands, seen: Visibility) {
        if let Some(kit) = self.kit
            && let Ok(mut kit) = commands.get_entity(kit)
        {
            kit.try_insert(seen);
        }
    }
}

fn frame(model: &Model) -> Frame {
    let f = facts::of(&model.id);
    // The one has a black roof, the other none.
    let open = matches!(f.id, "merrow_sedan" | "marlow_cabrio");
    Frame { size: Vec3::from(model.size), z: model.z, belly: f.belly, belt: f.belt, bike: model.bike.is_some(), open, plates: model.plates }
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
    let half = stage::tyre_half(radius);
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

type Row = (
    (&'static Car, &'static Built, &'static Vehicle),
    &'static mut CarParts,
    Option<&'static Damage>,
    Shown,
    Option<&'static mut Coated>,
    Has<CutOpen>,
);
type Touched = Or<(With<Tuned>, With<Trying>, With<Coated>)>;

/// Gives tuned cars near the camera their looks, one mesh or set of wheels a frame. All others cost nothing. While something of a
/// car is open, [`super::bodywork`] draws its body and what is bolted on.
pub(crate) fn dress(
    mut commands: Commands,
    (view, fleet, stage, pieces): (Res<View>, Res<Fleet>, Res<Stage>, Res<Pieces>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut cars: Query<(Entity, Row), Touched>,
    // Of a model, a choice, a side, and behind or not.
    mut rims: Local<HashMap<(usize, u8, bool, bool), Drawn>>,
) {
    let standard = Tune::default();
    for (entity, ((car, built, vehicle), mut parts, damage, seen, coated, open)) in &mut cars {
        if car.position.distance_squared(view.eye) > SEEN * SEEN {
            continue;
        }
        let model = &fleet.models[built.model];
        let Some(mut coated) = coated else {
            // As the works made it, whatever the body shows now; the next frames go on from here.
            let skin = Skin { dents: u32::MAX, ..Skin::default() };
            commands.entity(entity).try_insert(Coated { skin, bolts: Bolts::default(), wheels: 0, kit: None, whole: None });
            continue;
        };
        let outfit = Outfit::of(vehicle, damage, seen);
        if !open && coated.skin != outfit.skin {
            let body = dented(model, damage);
            let drawn = if outfit.decorated() || matches!(body, Cow::Owned(_)) {
                let mut b = Builder::default();
                outfit.lay(&mut b, &body, model, built.model);
                shapes::dress(&stage, &mut meshes, b.finish())
            } else {
                pieces.bodies[built.model].clone()
            };
            coated.whole = Some(drawn.clone());
            commands.entity(parts.body).try_insert(drawn);
            (coated.skin, parts.worn) = (outfit.skin, outfit.skin.dents);
            return;
        }
        if !open && coated.bolts != outfit.bolts {
            let faces: Vec<Face> = outfit.fittings(&dented(model, damage), model).into_iter().flat_map(|f| f.faces).collect();
            if let Some(old) = coated.kit.take() {
                commands.entity(old).try_despawn();
            }
            if !faces.is_empty() {
                let drawn = shapes::dress(&stage, &mut meshes, outfit.sheet(&faces));
                coated.kit = Some(commands.spawn((drawn, MeshTag::new(TAG_TINT | 0xff_ffff), ChildOf(parts.body))).id());
            }
            coated.bolts = outfit.bolts;
            return;
        }
        let tune = tune(seen).unwrap_or(&standard);
        if coated.wheels != tune.wheels && model.bike.is_none() {
            for (k, (wheel, place)) in parts.wheels.iter().zip(&model.wheels).enumerate() {
                let left = place[0] > 0.0;
                let drawn = match RIMS.get((tune.wheels as usize).wrapping_sub(1)) {
                    Some(rim) => {
                        let build = || rim_mesh(model.radius(k), if left { 1.0 } else { -1.0 }, rim);
                        let known = rims.entry((built.model, tune.wheels, left, k >= 2));
                        known.or_insert_with(|| shapes::dress(&stage, &mut meshes, build())).clone()
                    }
                    None => pieces.wheel(built.model, k, left).clone(),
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
    fn the_postmark_is_on_both_sides_of_the_parcel_box_only() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/vehicles/carter_van.json");
        let body = Model::read(&path).unwrap().vertices;
        let mut b = Builder::default();
        parcel_van(&mut b, &body, "ambulance_van");
        assert!(b.is_empty());
        parcel_van(&mut b, &body, "carter_van");
        let mut halves = [0; 4];
        for ([a, c, d], _, _) in b.faces() {
            let normal = (c - a).cross(d - a);
            assert!(normal.x * a.x > 0.0);
            assert!((a.x.abs() - 1.09).abs() < 0.001);
            halves[usize::from(a.x > 0.0) * 2 + usize::from(a.z > -1.4)] += 1;
        }
        assert!(halves.iter().all(|&n| n > 20), "{halves:?}");
    }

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
    fn brannock_prints_stay_on_their_own_pieces() {
        use oc_workshop::decal::{DRAWINGS, Decal, Design};
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/vehicles/brannock_muscle.json");
        let model = Model::read(&path).unwrap();
        let body = &model.vertices;
        let half = body.len() / 6 * 3;
        for place in 0..4 {
            for n in 0..DRAWINGS.len() {
                let d = Decal { design: Design::Drawing(n as u8), ..default() };
                let count = |part: &[[f32; 8]]| {
                    let mut b = Builder::default();
                    stamp(&mut b, part, &model, place, d, 0);
                    b.triangles()
                };
                let all = count(body);
                assert!(all > 0, "{place} / {n}");
                assert_eq!(all, count(&body[..half]) + count(&body[half..]));
            }
        }
        let mut b = Builder::default();
        stamp(&mut b, body, &model, 2, Decal::default(), 0);
        for sign in [-1.0, 1.0] {
            assert!(b.faces().any(|(t, _, _)| t.iter().all(|p| p.x * sign > 0.6)));
        }
    }

    #[test]
    fn bonnet_ink_leaves_with_the_cut_panel() {
        use oc_bodywork::{
            BONNET, SLOTS,
            cut::{DoorAt, Plan, Shell, cut},
        };
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let model = Model::read(&crate::game::car_file(&assets, "linden_saloon", "json")).unwrap();
        let f = facts::of(&model.id);
        let doors: Vec<_> = f.doors.iter().map(|d| DoorAt { seat: d.seat, hinge: d.hinge, handle: d.handle }).collect();
        let plan = Plan::of(&Shell {
            vertices: &model.vertices,
            size: model.size.into(),
            z: model.z,
            belly: f.belly,
            belt: f.belt,
            doors: &doors,
        });
        let mut open = [false; SLOTS];
        open[BONNET] = true;
        let split = cut(&model.vertices, &plan, open);
        let panel = split.panels[BONNET].as_ref().unwrap();
        let ink = |part: &[[f32; 8]]| {
            let mut b = Builder::default();
            stamp(&mut b, part, &model, 0, oc_workshop::decal::Decal::default(), 0);
            b.faces().map(|([a, c, d], _, _)| (c - a).cross(d - a).length() * 0.5).sum::<f32>()
        };
        let whole = ink(&model.vertices);
        let loose = ink(panel.outside.as_flattened());
        assert!(loose > 0.01);
        assert!((whole - loose - ink(split.body.as_flattened())).abs() < 0.001);
    }

    #[test]
    fn bought_stripes_cover_the_ones_from_the_works() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let skin = read_skin(&crate::game::car_file(&assets, "brannock_muscle", "png")).unwrap();
        let wide = facts::of("brannock_muscle").size.x;
        // The view from above: 42 rows from one side to the other, below the 42 rows of the side view.
        let mut rows = 0;
        for y in 0..42 {
            let row = &skin[(42 + y) * 128 * 4..(43 + y) * 128 * 4];
            if row.chunks_exact(4).any(|p| p[3] == 200) {
                rows += 1;
                let x = ((y as f32 + 0.5) / 42.0 - 0.5) * wide;
                let up = |x: f32, z: f32| [x, 1.0, z, 0.0, 1.0, 0.0, 0.0, 0.0];
                let bit = [up(x, 0.0), up(x, 0.01), up(x + 0.001, 0.0)];
                let frame = Frame {
                    size: Vec3::new(wide, 1.4, 4.8),
                    z: [-2.4, 2.4],
                    belly: 0.2,
                    belt: 0.9,
                    bike: false,
                    open: false,
                    plates: [None; 2],
                };
                assert!(coat(&bit, &frame, 2).iter().all(|t| t.1), "row {y} at {x}");
            }
        }
        assert_eq!(rows, 10, "two stripes");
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
