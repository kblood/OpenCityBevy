//! The insides of the buildings, see [`oc_interiors`]: solid from the start, drawn and lit only near the camera.

use super::{shapes::dress, solids::edit};
use crate::{
    cab,
    game::Game,
    look::*,
    stage::{Drawn, Stage},
};
use bevy::{mesh::MeshTag, prelude::*};
use oc_build::{plugin::Yard, shape::Space, shells::Use};
use oc_contract::{Body, Phase, Player, Town};
use oc_interiors::{Kind, Piece, Room, Skin};
use oc_sky::wants::Indoors;
use oc_sound::wants as sound;

/// From the street a room is only seen through its open door.
const NEAR: f32 = 25.0;

#[derive(Resource)]
pub struct Rooms(pub Vec<Room>);
impl Default for Rooms {
    fn default() -> Rooms {
        Rooms(oc_interiors::rooms())
    }
}

/// The rooms of the houses that the players have built. They give light, rain and sound like the rooms of the city, but
/// their walls and furniture are drawn by oc-build, so they are never built a second time here.
#[derive(Resource, Default)]
pub struct Houses(pub Vec<Room>);

/// A room of a built house as a room of the city: the light and the sound of its use.
fn room_of(space: &Space) -> Room {
    let (name, kind) = match space.usage {
        Use::Home if space.storey == 0 => ("built home", Kind::Garage),
        Use::Home => ("built home upstairs", Kind::Apartment),
        Use::Shop => ("built shop", Kind::Store),
        Use::Club => ("built club", Kind::Diner),
    };
    Room { name, kind, low: space.low, high: space.high, out: 1.0, floor: space.floor, ceiling: space.ceiling, doors: Vec::new() }
}

/// The rooms of one plot's house, if it has one.
pub fn rooms_of_build(plot: &oc_build::plots::Plot, build: &oc_build::shells::Build) -> Vec<Room> {
    oc_build::shape::shape(plot, build).spaces.iter().map(room_of).collect()
}

/// Every room of every house that is standing, from the yard.
pub fn houses_of(yard: &Yard) -> Vec<Room> {
    oc_build::plots::PLOTS.iter().filter(|p| yard.save.owned(p)).flat_map(|plot| rooms_of_build(plot, &yard.save.build(plot))).collect()
}

/// Writes the new list only when it differs: a changed yard is not always a changed house, and `show` clears its state on every write.
fn renew(current: &mut Vec<Room>, next: Vec<Room>) -> bool {
    if *current == next {
        return false;
    }
    *current = next;
    true
}

/// Keeps the houses in step with the yard: a house that is torn down is gone the same frame.
fn houses(yard: Option<Res<Yard>>, mut houses: ResMut<Houses>) {
    let Some(yard) = yard else { return };
    if yard.is_changed() {
        renew(&mut houses.0, houses_of(&yard));
    }
}

/// The ceilings and the furniture stand in the way of people and of the camera.
pub fn solids(town: Option<ResMut<Town>>, game: Option<ResMut<Game>>, rooms: Res<Rooms>, mut built: Local<bool>) {
    let (Some(mut town), Some(mut game)) = (town, game) else { return };
    if !std::mem::replace(&mut *built, true) {
        edit(&mut town, &mut game, |world| world.add(oc_interiors::solids(&rooms.0)));
    }
}

/// One mesh for all of a room.
fn build(pieces: &[Piece]) -> Builder {
    let mut out = Builder::default();
    for p in pieces {
        let (layer, code) = match p.skin {
            Skin::Plain => (Layer::Plain, PLAIN),
            Skin::Plaster => (Layer::Stucco, PLAIN),
            Skin::Concrete => (Layer::Concrete, PLAIN),
            Skin::Block => (Layer::Block, PLAIN),
            Skin::Boards => (Layer::Boards, PLAIN),
            Skin::Checker => (Layer::Checker, PLAIN),
            Skin::Tiles => (Layer::Tiles, PLAIN),
            Skin::Plates => (Layer::Plates, PLAIN),
            Skin::Leaf => (Layer::Leaf, PLAIN),
            Skin::Glass => (Layer::Glass, PLAIN),
            Skin::Pane => (Layer::Glass, PANE),
            Skin::Goods => (Layer::Goods, PLAIN),
            Skin::Bottles => (Layer::Bottles, PLAIN),
            Skin::Gear => (Layer::Gear, PLAIN),
            Skin::Lamp => (Layer::Plain, LAMP),
            Skin::Glow => (Layer::Plain, GLOW),
        };
        let paint = Paint::new(p.colour, layer).code(code);
        // No two shelves begin with the same tin.
        let shelf = matches!(p.skin, Skin::Goods | Skin::Bottles | Skin::Gear);
        let seed = p.centre.round().as_ivec3();
        out.shift = if shelf { (chance(seed.x, seed.z, 0) * 16.0).floor() / 16.0 } else { 0.0 };
        out.cuboid(p.centre, p.size / 2.0, Mat3::IDENTITY, p.faces, paint, paint);
    }
    out
}

/// The rooms near the eye, nearest first, as their places in the list.
fn nearest<'a>(rooms: impl IntoIterator<Item = &'a Room>, eye: Vec3) -> Vec<usize> {
    // What is upstairs is not seen from the street.
    let level = |r: &Room| (eye.y - r.ceiling).max(if r.upstairs() { (r.floor - eye.y) * 2.0 } else { 0.0 }).max(0.0);
    let far = |r: &Room| r.distance(Vec2::new(eye.x, eye.z)).hypot(level(r));
    let mut near: Vec<(f32, usize)> = rooms.into_iter().enumerate().map(|(i, r)| (far(r), i)).filter(|r| r.0 < NEAR).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.into_iter().take(ROOMS).map(|r| r.1).collect()
}

/// Shows the nearest rooms and gives the shaders their light. A room is built when it is first near, one in a frame.
fn show(
    mut commands: Commands,
    game: Res<Game>,
    rooms: Res<Rooms>,
    houses: Res<Houses>,
    stage: Res<Stage>,
    mut indoors: ResMut<Indoors>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut live: ResMut<Live>,
    mut built: Local<Vec<(usize, Entity)>>,
    mut shown: Local<Vec<usize>>,
    mut seen: Query<&mut Visibility>,
    crafts: Query<&oc_air::plugin::Aircraft>,
) {
    let eye = game.eye_transform().translation;
    // The city's rooms come first, then the houses: a house has no room of its own to build.
    let all: Vec<&Room> = rooms.0.iter().chain(&houses.0).collect();
    let near = nearest(all.iter().copied(), eye);
    // A house that is torn down or built is seen at once: the places in the list have moved.
    if houses.is_changed() {
        shown.clear();
    }
    if let Some(&i) = near.iter().find(|i| **i < rooms.0.len() && built.iter().all(|b| b.0 != **i)) {
        let drawn: Drawn = dress(&stage, &mut meshes, build(&oc_interiors::pieces(&rooms.0[i])).finish());
        built.push((i, commands.spawn((drawn, MeshTag::new(TAG_ROOM), Transform::IDENTITY, Visibility::Visible)).id()));
    }
    // It does not rain in the car or the aircraft either that the player looks out of.
    let dry = cab::dry(&game)
        .or_else(|| cab::deck::dry(&game, &crafts))
        .or_else(|| near.first().map(|i| all[*i]).filter(|r| eye.y < r.ceiling + 1.0).map(|r| r.light()[0]));
    indoors.set_if_neq(Indoors(dry.unwrap_or(Vec4::ZERO)));
    if near == *shown {
        return;
    }
    for (i, entity) in built.iter() {
        if let Ok(mut visible) = seen.get_mut(*entity) {
            visible.set_if_neq(if near.contains(i) { Visibility::Visible } else { Visibility::Hidden });
        }
    }
    let mut lights = [Vec4::ZERO; 3 * ROOMS];
    for (to, i) in lights.chunks_exact_mut(3).zip(&near) {
        to.copy_from_slice(&all[*i].light());
    }
    live.rooms = lights;
    *shown = near;
}

/// The room nearest to somebody's feet, for the ears: how it sounds and how far it reaches.
fn around<'a>(rooms: impl IntoIterator<Item = &'a Room>, feet: Vec3) -> Option<sound::Inside> {
    let place = |r: &Room| sound::Inside {
        kind: sound::Room::of(&format!("{:?}", r.kind)),
        low: Vec3::new(r.low.x, r.floor, r.low.y),
        high: Vec3::new(r.high.x, r.ceiling, r.high.y),
    };
    let head = feet + Vec3::Y;
    let far = |r: &&Room| {
        let (low, high) = (Vec3::new(r.low.x, r.floor, r.low.y), Vec3::new(r.high.x, r.ceiling, r.high.y));
        head.distance_squared(head.clamp(low, high))
    };
    rooms.into_iter().min_by(|a, b| far(a).total_cmp(&far(b))).map(place)
}

/// Tells the sound which room the player may be in. Works without a picture too.
fn heard(rooms: Res<Rooms>, houses: Res<Houses>, player: Query<&Body, With<Player>>, mut inside: ResMut<sound::Inside>) {
    let Ok(body) = player.single() else { return };
    if let Some(now) = around(rooms.0.iter().chain(&houses.0), body.at) {
        inside.set_if_neq(now);
    }
}

/// Draws the rooms.
pub struct RoomsPlugin;
impl Plugin for RoomsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<sound::Inside>();
        app.init_resource::<Houses>();
        app.add_systems(Update, (houses, heard).chain().in_set(Phase::React).run_if(resource_exists::<Rooms>));
        app.add_systems(Update, show.in_set(Phase::Show).run_if(resource_exists::<Stage>.and_then(resource_exists::<Game>)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn a_house_list_is_written_only_when_it_differs() {
        let rooms = Rooms::default().0;
        let mut current = rooms[..2].to_vec();
        assert!(!renew(&mut current, rooms[..2].to_vec()), "the same houses are not written again");
        assert_eq!(current, rooms[..2].to_vec());
        assert!(renew(&mut current, rooms[..3].to_vec()), "a new house is written");
        assert_eq!(current.len(), 3);
        assert!(renew(&mut current, Vec::new()), "a house torn down is written");
        assert!(current.is_empty());
    }

    #[test]
    fn the_ears_know_the_room_they_are_in() {
        let rooms = Rooms::default().0;
        let at = |p: Vec3| {
            let now = around(&rooms, p).unwrap();
            let head = p + Vec3::Y * 1.6;
            (now.kind, head.cmpge(now.low).all() && head.cmple(now.high).all())
        };
        let bank = rooms.iter().find(|r| r.name == "bank-1").unwrap();
        assert_eq!(at(Vec3::new(89.97, bank.floor, 148.0)), (sound::Room::Bank, true));
        assert!(!at(Vec3::new(89.97, bank.floor, 136.0)).1, "out in the street");
        for room in &rooms {
            let middle = (room.low + room.high) / 2.0;
            assert!(at(Vec3::new(middle.x, room.floor, middle.y)).1, "{}", room.name);
        }
    }

    /// Nothing of an errand or a side story is behind a shop's wall: nobody who gives or takes something, no car, no place to go
    /// to, and none of what they leave in the street.
    #[test]
    fn errands_and_side_stories_are_out_of_doors() {
        use oc_errands::{people::PEOPLE, scenes};
        use oc_missions::mission::{Mission, Place};
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/missions");
        let mut all: Vec<(String, Vec2)> = Vec::new();
        for (id, m) in Mission::read_with_hacks(&folder).unwrap().iter().filter(|(_, m)| m.asked_by.is_some() || m.side.is_some()) {
            for (what, place, _) in m.places() {
                // The named places are doors, stops and hideouts.
                if let Place::Point(p) = place {
                    all.push((format!("{id}: {what}"), Vec2::from(*p)));
                }
            }
        }
        for p in PEOPLE {
            all.extend(p.spots().map(|s| (format!("{} {}", p.name, s.words), Vec2::from(s.at))));
        }
        for s in scenes::all() {
            let things = s.folk.iter().map(|e| (e.name, e.at)).chain(s.bricks.iter().map(|b| ("a box", b.at)));
            all.extend(things.map(|(what, at)| (format!("{}: {what}", s.id), Vec2::from(at))));
        }
        assert!(all.len() > 400, "{}", all.len());
        let rooms = Rooms::default().0;
        let inside = |p: Vec2| rooms.iter().find(|r| r.holds(p)).map(|r| r.name);
        let lost: Vec<String> = all.iter().filter_map(|(what, p)| inside(*p).map(|room| format!("{what} is in {room}, {p}"))).collect();
        assert!(lost.is_empty(), "{lost:#?}");
    }

    /// A finished house gives a room at the hall, on the ground and above; none before it is built and none once it is torn down.
    #[test]
    fn a_built_house_is_a_room_while_it_stands() {
        use oc_build::{
            plots::PLOTS,
            shells::{Build, Shell},
        };
        let plot = &PLOTS[0];
        assert!(rooms_of_build(plot, &Build::default()).is_empty(), "no house yet");
        let house = Build { shell: Some(Shell::S), floors: 1, ..Build::default() };
        let standing = rooms_of_build(plot, &house);
        let hall = standing.iter().find(|r| r.name == "built home" && r.floor == 0.0 && r.kind == Kind::Garage).expect("the ground floor");
        let middle = (hall.low + hall.high) / 2.0;
        let eye = Vec3::new(middle.x, 1.6, middle.y);
        assert!(standing.iter().any(|r| r.holds(middle) && r.floor > 0.0), "the storey above is a room too");
        assert_eq!(standing[nearest(&standing, eye)[0]].floor, 0.0, "the ground floor is the nearest from the hall");
        assert!(around(&standing, eye).is_some(), "the ears know the house");
        assert!(rooms_of_build(plot, &Build::default()).is_empty(), "torn down: no room is left");
    }

    /// What a room may cost, and that only the nearest are drawn.
    #[test]
    fn rooms_are_cheap_and_few() {
        let rooms = Rooms::default().0;
        let mut worst = (0, "");
        for room in &rooms {
            let triangles = build(&oc_interiors::pieces(room)).triangles();
            assert_eq!(triangles as u32, oc_interiors::pieces(room).iter().map(Piece::triangles).sum::<u32>());
            worst = worst.max((triangles, room.name));
        }
        // One room of each kind, also when it passes.
        let mut kinds: Vec<(String, usize)> = Vec::new();
        for room in &rooms {
            let kind = format!("{:?}", room.kind);
            if kinds.iter().all(|k| k.0 != kind) {
                kinds.push((kind, build(&oc_interiors::pieces(room)).triangles()));
            }
        }
        let _ = writeln!(std::io::stderr(), "rooms: triangles {kinds:?}, the most {worst:?}");
        assert!(worst.0 < 12_000, "{worst:?}");
        // On the High Street, in the bank, and high over it.
        assert_eq!(nearest(&rooms, Vec3::new(89.97, 1.6, 136.0)).len(), ROOMS);
        assert_eq!(rooms[nearest(&rooms, Vec3::new(89.97, 1.6, 148.0))[0]].name, "bank-1");
        assert!(nearest(&rooms, Vec3::new(89.97, 60.0, 148.0)).is_empty());
        assert!(nearest(&rooms, Vec3::new(0.0, 1.6, 0.0)).is_empty());
    }
}
