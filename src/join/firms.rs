//! The names on the lorries: those in the traffic belong to the shops of the city, and those of one colour to the same shop. Who
//! has a lorry painted, or has a picture put on it, paints the name over. The workshop paints his own on it, and on a van.

use super::{shapes, tuned};
use crate::{
    car::Car,
    core::{Built, Fleet},
    look::*,
    stage::{CarParts, Drawn, Stage, sooty},
};
use bevy::{mesh::MeshTag, prelude::*};
use oc_city::lettering::Surface;
use oc_contract::{Phase, Vehicle, View};
use oc_traffic::fleet::PAINTS;
use oc_vehicles::damage::Damage;
use std::collections::HashMap;

pub struct FirmsJoin;
impl Plugin for FirmsJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (name, letter).chain().in_set(Phase::Show).run_if(resource_exists::<Stage>));
    }
}

/// Nearer than this one can read them.
const READ: f32 = 90.0;

/// In the order of the traffic's colours.
const FIRMS: [&str; PAINTS.len()] = [
    "EARLY CRUST",
    "VOLT AND WIRE",
    "QUAY ICES",
    "IBIS GROCERS",
    "FENNEL GROCER",
    "SATURDAY GREENS",
    "IBIS GROCERS",
    "EARLY CRUST",
    "QUAY ICES",
    "FENNEL GROCER",
];

/// On whatever has room for a name: the colour it had when it came, and its letters.
#[derive(Component)]
struct Firm {
    paint: u32,
    letters: Option<Letters>,
}
/// With the dents they were laid over, what they say, and the colour of the body.
struct Letters {
    drawn: Entity,
    dents: u32,
    text: String,
    paint: u32,
}

/// Where a name goes on the side of a model: from the middle of the car to the side, up and along, and how large it is at most.
pub(super) fn board(model: &str) -> Option<(Vec3, Vec2)> {
    match model {
        "tolvan_box" => Some((Vec3::new(1.1, 2.35, -1.28), Vec2::new(4.6, 0.55))),
        // Above its stripe.
        "dray_box" => Some((Vec3::new(1.1, 2.68, -1.47), Vec2::new(3.8, 0.42))),
        VAN => Some((Vec3::new(1.01, 1.88, -1.4), Vec2::new(2.8, 0.42))),
        _ => None,
    }
}
/// It belongs to the post, whose parcel and name are on its sides. Whoever paints his own on it has to paint over those.
const VAN: &str = "carter_van";
/// How large the white of its sides is, and its colour.
const WHITE: (Vec2, u32) = (Vec2::new(3.16, 1.06), 0xe8e2d6);

fn firm(model: &str, paint: u32) -> Option<&'static str> {
    PAINTS.iter().position(|&p| p == paint && model != VAN).map(|i| FIRMS[i])
}

fn name(mut commands: Commands, new: Query<(Entity, &Vehicle), (Added<CarParts>, Without<Firm>)>) {
    for (car, vehicle) in &new {
        if board(&vehicle.model).is_some() {
            commands.entity(car).try_insert(Firm { paint: vehicle.paint, letters: None });
        }
    }
}

fn lay(body: &[[f32; 8]], model: &str, text: &str, paint: u32) -> Builder {
    let mut b = Builder::default();
    if let Some((at, size)) = board(model) {
        let light = rgb(paint).iter().map(|&c| c as u32).sum::<u32>() > 390;
        // The boxes are white whatever the cab is.
        let ink = if light { 0x24303c } else { paint };
        let over = (model == VAN).then_some(WHITE);
        for side in [-1.0, 1.0] {
            let surface = Surface::new(body, at * Vec3::new(side, 1.0, 1.0), Vec3::NEG_Z * side, Vec3::Y, over.map_or(size, |w| w.0) + 0.1);
            if let Some((white, colour)) = over {
                surface.rect(-white / 2.0, white / 2.0, 0.04, |t| b.triangle(t, [Vec2::ZERO; 3], Paint::new(colour, Layer::Plain)));
            }
            surface.write(text, size, Vec2::ZERO, if over.is_some() { 0.065 } else { 0.03 }, |t| {
                b.triangle(t, [Vec2::ZERO; 3], Paint::new(ink, Layer::Plain))
            });
        }
    }
    b
}

type Lorry = (&'static Car, &'static Built, &'static Vehicle, &'static CarParts, Option<&'static Damage>, tuned::Shown, &'static mut Firm);

/// Lays the letters on at most one lorry a frame.
fn letter(
    mut commands: Commands,
    (view, fleet, stage): (Res<View>, Res<Fleet>, Res<Stage>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut lorries: Query<Lorry>,
    mut tags: Query<&mut MeshTag>,
    mut known: Local<HashMap<(usize, u32), Drawn>>,
) {
    let mut left = 1;
    for (car, built, vehicle, parts, damage, seen, mut firm) in &mut lorries {
        let paint = tuned::paint(vehicle, seen);
        let own = tuned::named(seen);
        let shop = self::firm(&vehicle.model, firm.paint).filter(|_| paint == firm.paint && !tuned::printed(seen));
        let near = car.position.distance_squared(view.eye) < READ * READ;
        let text = own.or(shop).filter(|_| near);
        let dents = damage.filter(|d| !d.dents.is_empty()).map_or(0, |d| d.version);
        if let Some(l) = &firm.letters {
            let same = text == Some(l.text.as_str()) && l.paint == paint;
            if !same || l.dents != dents && left > 0 {
                commands.entity(l.drawn).try_despawn();
                firm.letters = None;
            } else if let Ok(mut tag) = tags.get_mut(l.drawn) {
                tag.set_if_neq(MeshTag::new(TAG_TINT | sooty(0xff_ffff, damage.map_or(0.0, |d| d.soot()))));
            }
        }
        let Some(text) = text.filter(|_| left > 0 && firm.letters.is_none()) else { continue };
        left -= 1;
        let model = &fleet.models[built.model];
        let mut build = || shapes::dress(&stage, &mut meshes, lay(&tuned::dented(model, damage), &model.id, text, paint).finish());
        let drawn = if dents == 0 && own.is_none() { known.entry((built.model, paint)).or_insert_with(build).clone() } else { build() };
        let drawn = commands.spawn((drawn, MeshTag::new(TAG_TINT | 0xff_ffff), ChildOf(parts.body))).id();
        firm.letters = Some(Letters { drawn, dents, text: text.into(), paint });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::car::Model;

    #[test]
    fn a_shop_has_its_name_on_both_sides_of_its_lorries() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        for file in ["cars/tolvan_box", "vehicles/dray_box", "vehicles/carter_van"] {
            let model = Model::read(&assets.join(format!("{file}.json"))).unwrap();
            for paint in PAINTS {
                let shop = firm(&model.id, paint);
                assert_eq!(shop.is_none(), file.ends_with("van"));
                let b = lay(&model.vertices, &model.id, shop.unwrap_or("MY OWN VAN 12"), paint);
                let sides = [-1.0, 1.0].map(|side| b.faces().filter(|(t, ..)| t[0].x * side > 1.05).count());
                assert!(sides[0] > 60 && sides[1] > 60, "{file} {paint:x}: {sides:?}");
            }
            assert_eq!(firm(&model.id, 0xd9e4e8), None, "a van of a story is nobody's");
        }
        assert!(lay(&[], "mote_hatch", "NOBODY", PAINTS[0]).is_empty());
        for text in FIRMS {
            assert!(text.len() <= oc_city::lettering::LIMIT && text.chars().all(|c| oc_city::lettering::LETTERS.contains(c)));
        }
    }
}
