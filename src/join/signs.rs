//! What shines like a sign, whoever built it, held against the letters that the sky hangs up (`oc_sky::signs`). A box with the code of a
//! lamp glows all over: as large and as flat as a board it is one bright, blank plate, as over the bar in the wetland, the bait shop,
//! the beach kiosk and the cash machines.

use crate::{collide::World, export::City, join::water, look::LAMP};
use bevy::math::{Quat, Vec2, Vec3};
use oc_sky::{
    mesh::facing,
    signs::{self, Board},
};
use std::{path::Path, sync::LazyLock};

/// A box that somebody has built.
struct Plate {
    whose: &'static str,
    at: Vec3,
    size: Vec3,
    yaw: f32,
    lamp: bool,
}

/// What the systems build beside the city's own houses, whether it shines or not.
static PLATES: LazyLock<Vec<Plate>> = LazyLock::new(|| {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/imported/city-export");
    // Without the exported city there is still the beach.
    let there = folder.join("layout.json").exists();
    let mut world = if there { World::from_city(&City::read(&folder).unwrap()) } else { World::from_boxes(Vec::new()) };
    water::shore(&mut world);
    let ground = |p: Vec2| world.ground(p, 1.0, 0.0);

    let mut all = Vec::new();
    let mut put = |whose, at, size, yaw, lamp| all.push(Plate { whose, at, size, yaw, lamp });
    for b in oc_wilds::places::PLACES.iter().flat_map(|p| &p.shape.bricks).filter(|b| b.seen) {
        put("the country", b.at, b.size, b.yaw, b.code == LAMP);
    }
    for b in oc_air::places::bricks().iter().filter(|b| b.seen) {
        put("the airfield", b.at, b.size, b.yaw, b.code == LAMP);
    }
    for b in oc_horses::places::bricks().iter().filter(|b| b.seen) {
        put("the horses", b.at, b.size, b.yaw, b.code == LAMP);
    }
    for b in oc_farm::places::SITES.iter().flat_map(|s| &s.shape.bricks).filter(|b| b.seen) {
        put("the farm", b.at, b.size, b.yaw, b.code == LAMP);
    }
    for b in oc_zoo::build::PIECES.iter().flat_map(|s| &s.bricks).filter(|b| b.seen) {
        put("the zoo", b.at, b.size, b.yaw, b.code == LAMP);
    }
    for p in oc_citylife::shapes::sets(&ground).iter().flat_map(|s| &s.parts) {
        put("the city life", p.at, p.size, p.yaw, p.glow == oc_citylife::shapes::Glow::Lamp);
    }
    for m in &oc_cash::places::MACHINES {
        let screen = oc_cash::places::lit(m);
        put("a cash machine", screen.centre, screen.size, screen.yaw, true);
        oc_cash::places::blocks(m).iter().for_each(|b| put("a cash machine", b.centre, b.size, b.yaw, false));
    }
    for b in oc_economy::buildings::all(ground).iter().flat_map(|b| &b.1) {
        put("a workshop", b.centre, b.size, b.yaw, false);
    }
    let rides = oc_transit::tram::blocks().into_iter().chain(oc_transit::ferry::blocks()).chain(oc_transit::depot::blocks());
    for s in rides.flat_map(|b| b.1) {
        put("a ride", s.at, s.size, 0.0, s.lit);
    }
    for p in oc_interiors::rooms().iter().flat_map(oc_interiors::pieces) {
        put("a room", p.centre, p.size, 0.0, matches!(p.skin, oc_interiors::Skin::Lamp));
    }
    all
});

/// As large and as flat as a board that somebody should read. A floodlight is deeper, a tube lower, and a screen or a bulb smaller.
fn is_board(size: Vec3) -> bool {
    size.x.max(size.z) >= 0.6 && size.y >= 0.18 && size.x.min(size.z) <= 0.125
}

/// Whether a lettered board hangs right before one of the broad sides of a box, faces the same way and does not stand out over its edge.
fn carries(p: &Plate, b: &Board) -> bool {
    let turn = Quat::from_rotation_y(p.yaw);
    let off = turn.inverse() * (b.at - p.at);
    let wide = p.size.x > p.size.z;
    let (along, out) = if wide { (off.x, off.z) } else { (off.z, off.x) };
    let (long, deep) = if wide { (p.size.x, p.size.z) } else { (p.size.z, p.size.x) };
    let side = if wide { Vec3::Z } else { Vec3::X };
    let front = turn * side * out.signum();
    along.abs() + b.size.x / 2.0 < long / 2.0 + 0.02
        && off.y.abs() + b.size.y / 2.0 < p.size.y / 2.0 + 0.02
        && (0.0..0.06).contains(&(out.abs() - deep / 2.0))
        && facing(b.yaw).dot(front) > 0.99
}

#[test]
fn nothing_shines_like_a_sign_without_letters() {
    // What the bar, the kiosk and the cash machines had, and what is only a lamp.
    let boards = [[6.0, 0.9, 0.12], [2.2, 0.5, 0.08], [0.78, 0.2, 0.04]].map(Vec3::from_array);
    let lamps = [[1.0, 0.34, 0.16], [1.4, 0.16, 0.1], [0.42, 0.3, 0.02], [6.0, 0.2, 1.0]].map(Vec3::from_array);
    assert!(boards.into_iter().all(is_board) && !lamps.into_iter().any(is_board));
    let transit = signs::read(include_str!("../../assets/transit/signs.json")).unwrap();
    let boards = [signs::city().unwrap(), transit, signs::places().unwrap()].concat();
    assert!(PLATES.iter().filter(|p| p.lamp).count() > 60);
    for p in PLATES.iter().filter(|p| p.lamp && is_board(p.size)) {
        assert!(boards.iter().any(|b| carries(p, b)), "{}: the lit board at {} of {} says nothing", p.whose, p.at, p.size);
    }
}

#[test]
fn letters_of_places_hang_on_what_was_built_for_them() {
    let letters = signs::places().unwrap();
    assert_eq!(letters.iter().filter(|b| b.text == "CASH").count(), oc_cash::places::MACHINES.len());
    for b in &letters {
        assert!(PLATES.iter().any(|p| !p.lamp && carries(p, b)), "{} at {} hangs in the air", b.text, b.at);
    }
}
