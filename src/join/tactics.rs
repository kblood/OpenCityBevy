//! What the police need for their tactics and what shows of them: clothes of the special crews, the dog, torches at night, and
//! what the police may know of hiding places, of the player's clothes, and of where the player hides.

use super::{scenes::Moves, shapes::dress};
use crate::{
    core::Between,
    look::*,
    stage::{Drawn, Stage},
};
use bevy::{mesh::MeshTag, prelude::*};
use oc_city::collide::World as Solids;
use oc_contract::{Body, Clock, Person, Phase, Player, Seated, Town, View, Wanted};
use oc_interiors::Room;
use oc_water::{swim::Way, wants as water};
use {
    oc_army::wants as army, oc_combat::wants as combat, oc_figures::wants as figures, oc_hideouts::wants as hideouts, oc_hud::wants as hud,
    oc_police::wants as police, oc_sound::wants::Bulletin,
};

pub struct TacticsJoin;
impl Plugin for TacticsJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (team, plain, kneels, rooms, lenient, air, reach, smoke).in_set(Between::Begin))
            .add_systems(Update, hidden.in_set(Between::Begin).run_if(resource_exists::<Town>))
            .add_systems(Update, (sought, bulletin).in_set(Phase::Show))
            .add_systems(Update, (dog, torches).in_set(Phase::Show).run_if(resource_exists::<Stage>.and_then(resource_exists::<Town>)));
    }
}

/// Dark blue-grey, without any sign on it.
const TEAM: figures::FieldDress = figures::FieldDress {
    helmet: 0x262b33,
    helmet_band: 0x15181d,
    vest: 0x1e2229,
    shirt: 0x39414d,
    trousers: 0x2f3640,
    trim: 0x4b5461,
    boots: 0x17181b,
    soles: 0x0f1012,
    pack: None,
    goggles: Some(0x5b6570),
};
/// Tops and trousers of officers in plain clothes.
const PLAIN: [(u32, u32); 4] = [(0x6b5a48, 0x35383f), (0x4f5b52, 0x2f3340), (0x5a6270, 0x4a4038), (0x7a7468, 0x2c2f36)];

type Undressed = (With<Person>, With<police::Tactical>, Without<figures::FieldDress>);
fn team(mut commands: Commands, new: Query<Entity, Undressed>) {
    for e in &new {
        commands.entity(e).try_insert(TEAM);
    }
}

type Uniformed = (With<police::PlainClothes>, Without<figures::Colours>);
fn plain(mut commands: Commands, new: Query<(Entity, &Person), Uniformed>) {
    for (e, person) in &new {
        let (top, legs) = PLAIN[person.seed as usize % PLAIN.len()];
        commands.entity(e).try_insert(figures::Colours { top, legs, hat: None });
    }
}

fn kneels(mut commands: Commands, new: Query<Entity, Added<police::Kneels>>, mut up: RemovedComponents<police::Kneels>) {
    for e in up.read() {
        if let Ok(mut e) = commands.get_entity(e) {
            e.try_remove::<(figures::Stance, combat::Kneels)>();
        }
    }
    for e in &new {
        commands.entity(e).try_insert((figures::Stance { crouch: true, lean: 0.0 }, combat::Kneels));
    }
}

/// Hideouts are where somebody hides. They never move, so once is enough.
fn rooms(places: Res<hideouts::Hideouts>, mut rooms: ResMut<police::Rooms>) {
    if rooms.0.len() == places.0.len() {
        return;
    }
    let room = |h: &hideouts::Hideout| {
        // Nobody searches from the roof or out of the water.
        let doors = h.ways_in.iter().filter(|w| w.0 != "roof" && w.0 != "water").map(|w| w.1).collect();
        police::Room { at: h.at, radius: h.radius, doors }
    };
    rooms.0 = places.0.iter().map(room).collect();
}

fn lenient(from: Res<police::Lenient>, mut to: ResMut<combat::Lenient>) {
    to.set_if_neq(combat::Lenient(from.0));
}

/// Never the team's smoke and stinging gas at once.
fn air(
    smoke: Res<police::SmokeOut>,
    gas: Res<combat::GasOut>,
    mut no_gas: ResMut<combat::TeamSmoke>,
    mut no_smoke: ResMut<police::GasOut>,
) {
    no_gas.set_if_neq(combat::TeamSmoke(smoke.0));
    no_smoke.set_if_neq(police::GasOut(gas.0));
}

/// What the police look for, in the words of the HUD's box.
fn sought(from: Res<police::Described>, mut to: ResMut<hud::Sought>) {
    if from.is_changed() {
        let signs = from.signs.iter().map(|s| (words(s), s.fits)).collect();
        to.set_if_neq(hud::Sought { signs, known: from.known });
    }
}
fn words(sign: &police::Sign) -> String {
    let of = match &sign.of {
        police::SignOf::Top => "top".into(),
        police::SignOf::Legs => "trousers".into(),
        police::SignOf::Head => "hat or hair".into(),
        police::SignOf::Mask => return "Masked".into(),
        // The police write a boat's kind before its model.
        police::SignOf::Car(model) => oc_economy::dealer::name_of(model.strip_prefix("boat ").unwrap_or(model)),
    };
    let mut colour = sign.colour.to_owned();
    colour[..1].make_ascii_uppercase();
    format!("{colour} {of}")
}

/// Seconds until a witness has reached the radio, and between two bulletins.
const RINGS_UP: f64 = 6.0;
const REPEATS: f64 = 40.0;

/// What the radio in the car says of the player: exactly what somebody has seen of them, so it also tells what nobody has.
fn bulletin(
    (clock, wanted, from): (Res<Clock>, Res<Wanted>, Res<police::Described>),
    player: Query<(), (With<Player>, With<Seated>)>,
    mut radio: MessageWriter<Bulletin>,
    mut told: Local<String>,
    // What is known now, and since when; and when the next may come.
    mut news: Local<(String, f64)>,
    mut next: Local<f64>,
) {
    if wanted.stars == 0 || from.signs.is_empty() {
        if !news.0.is_empty() {
            radio.write(Bulletin(None));
        }
        (*news, *next) = default();
        told.clear();
        return;
    }
    let now = clock.seconds;
    let text = witness(&from.signs);
    if text != news.0 {
        *news = (text, now);
    }
    if news.0 != *told && now - news.1 > RINGS_UP && now > *next && !player.is_empty() {
        radio.write(Bulletin(Some(news.0.clone())));
        told.clone_from(&news.0);
        *next = now + REPEATS;
    }
}
/// The words of a bulletin.
fn witness(signs: &[police::Sign]) -> String {
    let a = |thing: &str| if thing.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
    let with = |s: &police::Sign, what: &str| format!("{} {what}", s.colour);
    let mut car = None;
    let mut worn = Vec::new();
    for s in signs {
        match &s.of {
            police::SignOf::Car(_) => {
                let words = words(s);
                car = Some(words[..1].to_lowercase() + &words[1..]);
            }
            police::SignOf::Top => worn.push(format!("{} {}", a(s.colour), with(s, "top"))),
            police::SignOf::Legs => worn.push(with(s, "trousers")),
            police::SignOf::Head => worn.push(with(s, "hat or hair")),
            police::SignOf::Mask => worn.push("a mask".into()),
        }
    }
    let worn = match &worn[..] {
        [] => None,
        [one] => Some(one.clone()),
        [most @ .., last] => Some(format!("{} and {last}", most.join(", "))),
    };
    match (car, worn) {
        (Some(car), Some(worn)) => format!("The police are looking for {} {car}. A witness saw the driver: {worn}.", a(&car)),
        (Some(car), None) => format!("The police are looking for {} {car}. Nobody saw the driver.", a(&car)),
        (None, Some(worn)) => format!("The police are looking for somebody with {worn}. Nobody saw a car."),
        (None, None) => String::new(),
    }
}

fn reach(from: Res<police::OutOfReach>, mut to: ResMut<combat::OutOfReach>) {
    to.set_if_neq(combat::OutOfReach(from.0));
}

/// Nobody in a hideout sees through the team's smoke either.
fn smoke(all: Res<police::Smokes>, team: Res<police::TeamSmoke>, mut gangs: ResMut<hideouts::Smokes>) {
    if !gangs.0.iter().eq(all.0.iter().chain(&team.0)) {
        gangs.0 = [&all.0[..], &team.0].concat();
    }
}

// ---- where the player hides ---------------------------------------------------------------------------------------------

/// From the feet to the top of the head.
const TALL: f32 = 1.7;
/// A roof higher over somebody than this belongs to something else.
const ROOF: f32 = 12.0;
/// This far before and behind a door.
const STEP: f32 = 1.2;

/// The head is below the surface: swimming alone hides nobody.
fn dives(feet: f32, way: Option<Way>, surface: Option<f32>) -> bool {
    way == Some(Way::Under) && surface.is_some_and(|s| feet + TALL < s)
}

/// The room of a shop or a home somebody with these feet is in.
fn room_of(rooms: &[Room], feet: Vec3) -> Option<&Room> {
    let level = |r: &&Room| feet.y > r.floor - 0.5 && feet.y < r.ceiling;
    rooms.iter().filter(level).find(|r| r.holds(Vec2::new(feet.x, feet.z)))
}

/// The room for the officers who follow, with the door nearest to `at`.
fn house(room: &Room, at: Vec2) -> Option<police::House> {
    let across = room.from(at).x;
    let middles = room.doors.iter().map(|d| (d[0] + d[1]) / 2.0);
    let door = middles.min_by(|a, b| (a - across).abs().total_cmp(&(b - across).abs()))?;
    Some(police::House { low: room.low, high: room.high, outside: room.at(door, -STEP), inside: room.at(door, STEP) })
}

fn roofed(solids: &Solids, feet: Vec3) -> bool {
    solids.ceiling(Vec2::new(feet.x, feet.z), feet.y + TALL) - feet.y < ROOF
}

/// Tells the police and the army whether the player is under water or in a house. Hideouts count only under their roof, not in the yard, and
/// have no door here: the team has its own way in.
fn hidden(
    town: Res<Town>,
    houses: Res<super::rooms::Rooms>,
    dens: Option<Res<hideouts::Hideouts>>,
    player: Query<(&Body, Option<&water::Swimmer>, Option<&water::Floats>), With<Player>>,
    (mut to, mut troops): (ResMut<police::Concealed>, ResMut<army::Concealed>),
) {
    let Ok((body, swimmer, floats)) = player.single() else { return };
    let room = room_of(&houses.0, body.at);
    let den = room.is_none() && dens.is_some_and(|d| d.0.iter().any(|h| h.inside)) && roofed(&town.solids, body.at);
    to.set_if_neq(police::Concealed {
        under_water: dives(body.at.y, swimmer.map(|s| s.way), floats.map(|f| f.surface)),
        indoors: den || room.is_some(),
        house: room.and_then(|r| house(r, Vec2::new(body.at.x, body.at.z))),
    });
    troops.set_if_neq(army::Concealed { under_water: to.under_water, indoors: to.indoors });
}

// ---- the dog ------------------------------------------------------------------------------------------------------------

/// How far its legs are in their swing.
#[derive(Component, Default)]
struct Gait(f32);
/// A leg: where it hangs, and its share of the swing.
#[derive(Component, Clone, Copy)]
struct Leg {
    hip: Vec3,
    share: f32,
}
const LEGS: [Leg; 4] = [
    Leg { hip: Vec3::new(0.085, 0.44, 0.24), share: 0.0 },
    Leg { hip: Vec3::new(-0.085, 0.44, 0.24), share: std::f32::consts::PI },
    Leg { hip: Vec3::new(0.085, 0.44, -0.24), share: std::f32::consts::PI },
    Leg { hip: Vec3::new(-0.085, 0.44, -0.24), share: 0.0 },
];

/// A brown and black shepherd in a plain harness.
fn trunk() -> Builder {
    let [coat, back, harness] = [0x9a6b3c, 0x2b2420, 0x33404d].map(|c| Paint::new(c, Layer::Plain));
    let mut b = Builder::default();
    b.block(Vec3::new(0.0, 0.5, -0.02), Vec3::new(0.21, 0.2, 0.62), coat);
    b.block(Vec3::new(0.0, 0.61, -0.06), Vec3::new(0.19, 0.05, 0.56), back);
    b.block(Vec3::new(0.0, 0.52, 0.2), Vec3::new(0.25, 0.27, 0.2), harness);
    b.block(Vec3::new(0.0, 0.68, 0.34), Vec3::new(0.14, 0.22, 0.16), coat);
    b.block(Vec3::new(0.0, 0.82, 0.44), Vec3::new(0.17, 0.16, 0.2), coat);
    b.block(Vec3::new(0.0, 0.78, 0.6), Vec3::new(0.09, 0.09, 0.15), back);
    for side in [-0.06, 0.06] {
        b.block(Vec3::new(side, 0.94, 0.39), Vec3::new(0.05, 0.11, 0.04), back);
    }
    b.block(Vec3::new(0.0, 0.5, -0.45), Vec3::new(0.06, 0.06, 0.28), back);
    b
}

fn dog(
    mut commands: Commands,
    clock: Res<Clock>,
    stage: Res<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut drawn: Local<Option<(Drawn, Drawn)>>,
    new: Query<Entity, (With<police::Dog>, Without<Gait>)>,
    mut dogs: Query<(&Body, &police::Dog, &Children, &mut Gait, &mut Transform)>,
    mut legs: Query<(&Leg, &mut Transform), Without<Gait>>,
) {
    let tag = MeshTag::new(TAG_TINT | 0xff_ffff);
    for e in &new {
        let (body, leg) = drawn.get_or_insert_with(|| {
            let mut leg = Builder::default();
            leg.block(Vec3::new(0.0, -0.21, 0.0), Vec3::new(0.07, 0.42, 0.08), Paint::new(0x86592f, Layer::Plain));
            (dress(&stage, &mut meshes, trunk().finish()), dress(&stage, &mut meshes, leg.finish()))
        });
        commands.entity(e).try_insert((Gait::default(), Transform::IDENTITY, Visibility::Visible)).with_children(|c| {
            c.spawn((body.clone(), tag.clone(), Transform::IDENTITY, Visibility::Inherited));
            for part in LEGS {
                c.spawn((leg.clone(), tag.clone(), Transform::from_translation(part.hip), Visibility::Inherited, part));
            }
        });
    }
    for (body, dog, children, mut gait, mut at) in &mut dogs {
        // Holding on, it leans back and pulls.
        let pitch = if dog.holds { 0.12 + 0.05 * (clock.seconds as f32 * 17.0).sin() } else { 0.0 };
        let turn = Quat::from_rotation_y(body.yaw) * Quat::from_rotation_x(-pitch);
        at.set_if_neq(Transform::from_translation(body.at).with_rotation(turn));
        gait.0 = (gait.0 + dog.speed * clock.dt * 5.5) % std::f32::consts::TAU;
        let wide = (dog.speed * 0.2).min(0.75);
        for child in children.iter() {
            let Ok((leg, mut own)) = legs.get_mut(child) else { continue };
            let swing = Quat::from_rotation_x((gait.0 + leg.share).sin() * wide);
            own.set_if_neq(Transform::from_translation(leg.hip).with_rotation(swing));
        }
    }
}

// ---- torches ------------------------------------------------------------------------------------------------------------

/// Only the nearest shine: the shader has room for eight lamps in all, and those of the hideouts need some.
const TORCHES: usize = 4;
/// Their colour, which also tells them from the lamps of the hideouts.
const BEAM: u32 = 0xfff2d8;
const SEEN: f32 = 90.0;

/// This frame's torches in place of the last one's. At the front of the list: the end belongs to the lamps of [`super::citylife`].
pub(super) fn shine(lamps: &mut Vec<hideouts::Lamp>, at: impl Iterator<Item = Vec3>) {
    lamps.retain(|l| l.colour != BEAM);
    lamps.splice(..0, at.map(|at| hideouts::Lamp { at, reach: 5.0, colour: BEAM }));
}

/// A torch lights the ground some steps ahead of whoever holds it.
fn torches(
    mut commands: Commands,
    view: Res<View>,
    stage: Res<Stage>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut lamps: ResMut<hideouts::Lamps>,
    (mut pool, mut shone): (Local<Vec<Entity>>, Local<bool>),
    held: Query<(&Body, Option<&oc_figures::plugin::Drawn>), With<police::Torch>>,
    mut shown: Query<(&mut Transform, &mut Visibility), Without<Body>>,
) {
    let mut near: Vec<(f32, &Body, Option<&oc_figures::plugin::Drawn>)> =
        held.iter().map(|(b, drawn)| (b.at.distance(view.eye), b, drawn)).filter(|b| b.0 < SEEN).collect();
    // The hideouts may have made the list anew just now, so it alone does not tell whether torches still hang in the air.
    let before = std::mem::replace(&mut *shone, !near.is_empty());
    if near.is_empty() && !before && !lamps.0.iter().any(|l| l.colour == BEAM) {
        return;
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(TORCHES);
    let way = |b: &Body| Vec3::new(b.yaw.sin(), 0.0, b.yaw.cos());
    shine(&mut lamps.0, near.iter().map(|(_, b, _)| b.at + way(b) * 4.5 + Vec3::Y * 1.6));
    if pool.is_empty() {
        let mut b = Builder::default();
        // Larger than a real one, or it is less than a point of the picture some steps away.
        b.block(Vec3::ZERO, Vec3::new(0.07, 0.07, 0.3), Paint::new(0x1b1d20, Layer::Plain));
        b.block(Vec3::new(0.0, 0.0, 0.18), Vec3::new(0.14, 0.14, 0.07), Paint::new(BEAM, Layer::Plain).code(GLOW));
        let torch = dress(&stage, &mut meshes, b.finish());
        for _ in 0..TORCHES {
            let parts = (torch.clone(), MeshTag::new(TAG_TINT | TAG_LAMPS | 0xff_ffff), Transform::IDENTITY, Visibility::Hidden, Moves);
            pool.push(commands.spawn(parts).id());
        }
        return;
    }
    for (i, e) in pool.iter().enumerate() {
        let Ok((mut at, mut visible)) = shown.get_mut(*e) else { continue };
        let Some((_, b, drawn)) = near.get(i) else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        // In the left hand; the right one is for the weapon. The hand is where the figure draws it, so the torch moves with the arm, the
        // crouch and the fall. Without a figure, the place of a standing person.
        let ahead = way(b);
        let left = Vec3::new(ahead.z, 0.0, -ahead.x);
        let place = match drawn {
            Some(drawn) => Vec3::from(drawn.held_place(0).translation),
            None => b.at + ahead * 0.46 + left * 0.3 + Vec3::Y * 1.2,
        };
        at.set_if_neq(Transform::from_translation(place).with_rotation(Quat::from_rotation_y(b.yaw)));
        visible.set_if_neq(Visibility::Visible);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use oc_city::collide::{Kind, Obb};
    use oc_police::{force, nav};
    use std::io::Write;

    /// How many torches hang in the air, and how many of the lamps are theirs.
    fn seen(app: &mut App) -> (usize, usize) {
        app.update();
        let hang = app.world_mut().query::<(&MeshTag, &Visibility)>().iter(app.world()).filter(|(_, v)| **v == Visibility::Visible).count();
        (hang, app.world().resource::<hideouts::Lamps>().0.iter().filter(|l| l.colour == BEAM).count())
    }

    #[test]
    fn torches_shine_with_their_officers_and_go_out_with_them() {
        let mut app = App::new();
        app.init_resource::<View>().init_resource::<Stage>().init_resource::<Assets<Mesh>>().init_resource::<hideouts::Lamps>();
        app.add_systems(Update, torches);
        assert_eq!(seen(&mut app), (0, 0));
        let officers: Vec<Entity> =
            (0..6).map(|i| app.world_mut().spawn((Body { at: Vec3::X * 10.0 * i as f32, ..default() }, police::Torch)).id()).collect();
        seen(&mut app);
        assert_eq!(seen(&mut app), (TORCHES, TORCHES), "the lamps of the hideouts keep the other half of the shader's eight");
        // They leave in the same frame in which a hideout makes its lamps anew.
        let bulb = hideouts::Lamp { at: Vec3::ZERO, reach: 6.0, colour: 0xffe2a8 };
        for e in officers {
            app.world_mut().despawn(e);
        }
        app.world_mut().resource_mut::<hideouts::Lamps>().0 = vec![bulb];
        assert_eq!(seen(&mut app), (0, 0));
        assert_eq!(app.world().resource::<hideouts::Lamps>().0, [bulb]);
    }

    /// The radio tells what a witness saw and no more, once, and is silent as soon as nobody looks for the player.
    #[test]
    fn the_radio_says_what_a_witness_saw() {
        let sign = |of, colour| police::Sign { of, colour, fits: true };
        let car = sign(police::SignOf::Car("mote_hatch".into()), "orange");
        let clothes = [sign(police::SignOf::Top, "green"), sign(police::SignOf::Legs, "black"), sign(police::SignOf::Mask, "")];
        assert_eq!(witness(std::slice::from_ref(&car)), "The police are looking for an orange Mote Hatch. Nobody saw the driver.");
        let on_foot = "The police are looking for somebody with a green top, black trousers and a mask. Nobody saw a car.";
        assert_eq!(witness(&clothes), on_foot);

        let mut app = App::new();
        app.init_resource::<Clock>().init_resource::<Wanted>().init_resource::<police::Described>().add_message::<Bulletin>();
        app.add_systems(Update, bulletin);
        let me = app.world_mut().spawn(Player).id();
        let run = |app: &mut App, seconds: usize| {
            let mut said = Vec::new();
            for _ in 0..seconds {
                app.world_mut().resource_mut::<Clock>().seconds += 1.0;
                app.update();
                said.extend(app.world_mut().resource_mut::<Messages<Bulletin>>().drain().map(|b| b.0));
            }
            said
        };
        app.world_mut().resource_mut::<Wanted>().stars = 2;
        app.world_mut().resource_mut::<police::Described>().signs = clothes.to_vec();
        assert!(run(&mut app, 60).is_empty(), "nobody hears it in the street");
        app.world_mut().entity_mut(me).insert(Seated { car: Entity::PLACEHOLDER, seat: 0 });
        assert_eq!(run(&mut app, 60), [Some(on_foot.to_string())]);
        app.world_mut().resource_mut::<police::Described>().signs.push(car);
        assert!(
            matches!(&run(&mut app, 60)[..], [Some(text)] if text.contains("an orange Mote Hatch") && text.contains("driver: a green top"))
        );
        app.world_mut().resource_mut::<Wanted>().stars = 0;
        assert_eq!(run(&mut app, 60), [None]);
    }

    #[test]
    fn a_hideout_hears_of_the_teams_smoke_and_of_its_end() {
        let mut world = World::new();
        let (grenade, thrown) = ((Vec3::X, 3.0), (Vec3::Z, 4.2));
        world.insert_resource(police::Smokes(vec![grenade]));
        world.insert_resource(police::TeamSmoke(vec![thrown]));
        world.init_resource::<hideouts::Smokes>();
        world.run_system_once(smoke).unwrap();
        assert_eq!(world.resource::<hideouts::Smokes>().0, [grenade, thrown]);
        world.resource_mut::<police::TeamSmoke>().0.clear();
        world.run_system_once(smoke).unwrap();
        assert_eq!(world.resource::<hideouts::Smokes>().0, [grenade]);
    }

    #[test]
    fn only_a_head_below_the_surface_hides() {
        let feet = -2.0 - TALL;
        assert!(dives(feet - 0.1, Some(Way::Under), Some(-2.0)));
        assert!(!dives(feet + 0.1, Some(Way::Under), Some(-2.0)), "the head is just out");
        assert!(!dives(feet - 0.1, Some(Way::Surface), Some(-2.0)), "a wave went over it");
        assert!(!dives(-9.0, None, None), "nobody swims there");
    }

    #[test]
    fn in_a_shop_is_between_its_walls_floor_and_ceiling() {
        let rooms = oc_interiors::rooms();
        let bank = rooms.iter().find(|r| r.name == "bank-1").unwrap();
        let name = |x: f32, y: f32, z: f32| room_of(&rooms, Vec3::new(x, y, z)).map(|r| r.name);
        assert_eq!(name(89.97, bank.floor, 148.0), Some("bank-1"));
        assert_eq!(name(89.97, bank.floor, 136.0), None, "in the street");
        assert_eq!(name(89.97, bank.ceiling + 1.0, 148.0), None, "on its roof");
        // A landing has only its lift.
        for room in rooms.iter().filter(|r| !r.doors.is_empty()) {
            let middle = (room.low + room.high) / 2.0;
            let house = house(room, middle).unwrap();
            assert!(room.holds(house.inside) && !room.holds(house.outside), "{}", room.name);
            assert!((house.inside.distance(house.outside) - 2.0 * STEP).abs() < 1e-3);
        }
    }

    #[test]
    fn the_truth_about_the_player_reaches_the_police_and_the_army() {
        assert_eq!(oc_army::UNDER, oc_police::hide::UNDER);
        let mut world = World::new();
        world.insert_resource(super::super::rooms::Rooms::default());
        world.init_resource::<police::Concealed>();
        world.init_resource::<army::Concealed>();
        let city = oc_city::export::City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
        let solids = Solids::from_boxes(vec![]);
        world.insert_resource(Town { city: std::sync::Arc::new(city), solids: std::sync::Arc::new(solids), folder: "none".into() });
        let at = |x: f32, y: f32, z: f32| Body { at: Vec3::new(x, y, z), ..default() };
        let me = world.spawn((at(89.97, 0.3, 148.0), Player)).id();
        let now = |world: &mut World| {
            world.run_system_once(hidden).unwrap();
            let c = *world.resource::<police::Concealed>();
            assert_eq!(*world.resource::<army::Concealed>(), army::Concealed { under_water: c.under_water, indoors: c.indoors });
            (c.under_water, c.indoors, c.house.is_some())
        };
        assert_eq!(now(&mut world), (false, true, true));
        world.entity_mut(me).insert(at(89.97, 0.2, 136.0));
        assert_eq!(now(&mut world), (false, false, false));
        let mut swimmer = water::Swimmer::default();
        swimmer.way = Way::Under;
        world.entity_mut(me).insert((at(700.0, -8.0, 20.0), swimmer, water::Floats { surface: -2.0 }));
        assert_eq!(now(&mut world), (true, false, false));
    }

    #[test]
    fn a_yard_has_no_roof_and_the_sky_is_none() {
        let roof = Obb::new(Vec3::new(0.0, 5.0, 0.0), Vec3::new(10.0, 0.3, 10.0), 0.0, 0.0, Kind::Solid);
        let solids = Solids::from_boxes(vec![roof]);
        assert!(roofed(&solids, Vec3::ZERO) && !roofed(&solids, Vec3::X * 20.0));
        assert!(!roofed(&solids, Vec3::Y * 5.2), "up on it");
    }

    #[test]
    fn officers_get_in_at_the_doors_of_the_real_shops() {
        let folder = oc_city::export::folder();
        if !folder.join("layout.json").exists() {
            println!("skipped: the city is not there");
            return;
        }
        let rooms = oc_interiors::rooms();
        let mut solids = Solids::from_city(&oc_city::export::City::read(&folder).unwrap());
        solids.add(oc_interiors::solids(&rooms));
        let shut = |r: &&Room| {
            let h = house(r, (r.low + r.high) / 2.0).unwrap();
            !nav::clear(&solids, Vec3::new(h.outside.x, r.floor, h.outside.y), h.inside, &[])
        };
        // A flat up in a tower is reached by its lift and has no door to the street.
        let closed: Vec<&str> = rooms.iter().filter(|r| !r.doors.is_empty()).filter(shut).map(|r| r.name).collect();
        // Past the test's own capture: whoever adds a room looks here.
        let _ = writeln!(std::io::stderr(), "rooms officers do not get into: {closed:?} of {}", rooms.len());
        assert!(closed.len() * 4 < rooms.len(), "{closed:?}");
    }

    #[test]
    fn whoever_is_brought_in_on_foot_gets_in_at_the_door_of_the_real_station() {
        let rooms = oc_interiors::rooms();
        let room = rooms.iter().find(|r| r.name == "police").unwrap();
        let (told, spot) = police::STATION_ROOM;
        let real = house(room, told.outside).unwrap();
        for (a, b) in [(told.low, real.low), (told.high, real.high), (told.outside, real.outside), (told.inside, real.inside)] {
            assert!(a.distance(b) < 0.02, "{told:?} instead of {real:?}");
        }
        let folder = oc_city::export::folder();
        if !folder.join("layout.json").exists() {
            println!("skipped: the city is not there");
            return;
        }
        let mut solids = Solids::from_city(&oc_city::export::City::read(&folder).unwrap());
        solids.add(oc_interiors::solids(&rooms));
        const DT: f32 = 1.0 / 15.0;
        for from in [Vec2::new(227.7, 137.6), Vec2::new(200.0, 137.6), Vec2::new(262.0, 137.6)] {
            let feet = Vec3::new(from.x, solids.ground(from, 0.6, 0.1), from.y);
            let (mut legs, mut walker, mut time) = (crate::player::Walker::new(feet, 0.0), nav::Walker::default(), 0.0);
            // As the police lead them: to the door first, and once they are there in.
            let (mut there, mut inside) = (None, None);
            loop {
                let at = Vec2::new(legs.position.x, legs.position.z);
                if at.distance(told.outside) < 1.0 {
                    there.get_or_insert(time);
                }
                if real.holds(at) {
                    inside.get_or_insert(time);
                    if at.distance(spot) < 1.0 {
                        break;
                    }
                }
                let to = if there.is_some() { police::into_station(at) } else { told.outside };
                assert!(time < 60.0, "from {from} no further than {at} on the way to {to}");
                time += DT;
                let way = walker.way(&solids, &[], legs.position, to, 10.0 + f64::from(time), DT, &mut 1);
                legs.go(way * 1.35, None, false, (&solids).into(), DT);
            }
            // After ten seconds at the door the police do not wait any longer for them to go in.
            let takes = inside.unwrap() - there.unwrap();
            assert!(takes < 7.0, "from {from} it takes {takes} s to get in");
        }
    }

    /// How an officer on foot leaves the army's fight round `middle` with the suspect at `spot`: seconds until out, if ever, and
    /// how much nearer to the middle the way led. `looks` at the ways first, or goes to any place where one can stand. `slides` along
    /// walls with the walk that everybody in the game has, or stops dead at each corner that is touched.
    fn leaves(solids: &Solids, middle: Vec2, spot: Vec2, mut at: Vec2, looks: bool, slides: bool) -> (Option<f32>, f32) {
        const DT: f32 = 1.0 / 15.0;
        let (start, mut deeper, mut walker) = (at.distance(middle), 0.0_f32, nav::Walker::default());
        let mut legs = crate::player::Walker::new(Vec3::new(at.x, solids.ground(at, 0.6, 0.1), at.y), 0.0);
        for i in 0..225 {
            let (feet, time) = (if slides { legs.position } else { Vec3::new(at.x, 0.0, at.y) }, i as f32 * DT);
            let good = |q: Vec2| nav::stands(solids, 0.0, q, &[]);
            let to = force::make_way(&[(middle, 26.0)], at, spot, good, |q| looks && nav::clear(solids, feet, q, &[]));
            let Some(to) = to.filter(|to| *to != at) else { return (Some(time), deeper) };
            let way = walker.way(solids, &[], feet, solids.ashore(to), 10.0 + f64::from(time), DT, &mut 1);
            let run = way * oc_police::officer::RUN;
            if slides {
                for _ in 0..2 {
                    legs.go(run, None, false, solids.into(), DT / 2.0);
                }
                at = Vec2::new(legs.position.x, legs.position.z);
            } else if good(at + run * DT) {
                at += run * DT;
            }
            deeper = deeper.max(start - at.distance(middle));
        }
        (None, deeper)
    }

    #[test]
    fn officers_on_foot_do_not_leave_a_fight_through_its_middle() {
        let folder = oc_city::export::folder();
        if !folder.join("layout.json").exists() {
            println!("skipped: the city is not there");
            return;
        }
        let solids = Solids::from_city(&oc_city::export::City::read(&folder).unwrap());
        let mut cases = vec![];
        // As it was in the joined test once: the suspect at the edge of the fight and an officer beside them.
        for at in [Vec2::new(247.0, 251.0), Vec2::new(252.0, 252.0), Vec2::new(252.0, 264.0)] {
            cases.push((Vec2::new(270.0, 254.0), Vec2::new(250.0, 254.6), at));
        }
        for n in 0..49 {
            let spot = Vec2::new(139.0 + 37.0 * (n % 7) as f32, 143.0 + 37.0 * (n / 7) as f32);
            let middle = spot + Vec2::from_angle(n as f32 * 2.4) * 20.0;
            let round = (0..10).map(|k| (middle, spot, middle + Vec2::from_angle(k as f32 * 2.4) * (5.0 + 2.0 * k as f32)));
            cases.extend(round.filter(|c| [c.1, c.2].iter().all(|q| nav::stands(&solids, 0.0, *q, &[]))));
        }
        let [_, _, any, looks] = [(false, false), (true, false), (false, true), (true, true)].map(|(looks, slides)| {
            let ways: Vec<_> = cases.iter().map(|(middle, spot, at)| leaves(&solids, *middle, *spot, *at, looks, slides)).collect();
            let (never, deep) = (ways.iter().filter(|w| w.0.is_none()).count(), ways.iter().filter(|w| w.1 > 5.0).count());
            let mean = ways.iter().filter_map(|w| w.0).sum::<f32>() / (ways.len() - never).max(1) as f32;
            // Past the test's own capture: the numbers belong into every log.
            let _ = writeln!(
                std::io::stderr(),
                "officers leave a fight, look first {looks}, slide {slides}: {} of them, {deep} over 5 m deeper in, {never} not out \
                 after 15 s, mean {mean:.1} s; the first three {:.1?}",
                ways.len(),
                &ways[..3]
            );
            (deep, never)
        });
        assert!(cases.len() > 100, "{} cases", cases.len());
        // As everybody walks in the game. Those who stop dead at each corner are only for the log: most of them hang on to one.
        assert!(looks.0 < any.0 && looks.1 <= any.1, "{looks:?} instead of {any:?}");
    }
}
