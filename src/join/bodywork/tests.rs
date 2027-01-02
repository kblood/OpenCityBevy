//! Tuned cars that open, lose a panel, are repaired, roll over and come back from a save: what is drawn of them stays theirs.

use super::*;
use crate::{
    core::{CORE, CorePlugin},
    export::City,
    game::{CARS, car_file},
    join::workshop,
};
use bevy::time::TimeUpdateStrategy;
use oc_bodywork::{BONNET, plugin::BodyworkPlugin};
use oc_economy::garage::Place;
use oc_vehicles::wants::Shove;
use oc_workshop::{tune::Tune, wants::Tuned};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

const PAINT: u32 = 0x2a4690;
/// Its boot is a lid that carries the wing; the plates are on the bumpers.
const COUPE: &str = "vireo_coupe";

fn read(id: &str) -> Model {
    Model::read(&car_file(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"), id, "json")).unwrap()
}
/// Two stripes, a wing, plates, dark glass, other wheels, and as low as it goes.
fn everything() -> Tune {
    Tune {
        second: 7,
        pattern: 2,
        spoiler: 2,
        bumpers: 1,
        bonnet: 1,
        skirts: 1,
        exhaust: 1,
        windows: 2,
        suspension: 3,
        wheels: 1,
        plate: "MINE 01".into(),
        ..Tune::default()
    }
}

/// An empty plain with core, this crate, the workshop's book and all that draws cars.
fn game() -> App {
    let models = Arc::new(vec![read("mote_hatch"), read(COUPE)]);
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, CorePlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_nanos(16_666_667)))
        .insert_resource(Game::new(models.clone()))
        .insert_resource(Fleet { models })
        .insert_resource(Town { city: Arc::new(City::default()), solids: Arc::default(), folder: PathBuf::new() })
        .add_message::<hideouts::Haul>()
        .init_resource::<hideouts::Boxes>()
        .init_resource::<Garaged>()
        .init_resource::<workshop::Books>();
    stage::draw_cars(&mut app);
    app.add_plugins((BodyworkPlugin, BodyworkJoin)).add_systems(Update, workshop::books.in_set(Phase::React));
    app.update();
    app
}
fn run(app: &mut App, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        app.update();
    }
}
/// The player's own car number 1.
fn car(app: &mut App) -> Entity {
    let garaged = &mut app.world_mut().resource_mut::<Garaged>().fleet;
    if garaged.cars.is_empty() {
        garaged.add(COUPE, PAINT, 1.0, Place::Street { at: Vec3::new(5.0, 0.0, 0.0), yaw: 0.0 });
    }
    let entity = app.world_mut().spawn((Mine(1), Damage::default())).id();
    let (keeper, at) = (Keeper::Nobody, Vec3::new(5.0, 0.0, 0.0));
    app.world_mut().write_message(MakeCar {
        entity,
        owner: CORE,
        model: COUPE.into(),
        paint: PAINT,
        keeper,
        at,
        yaw: 0.0,
        motion: Motion::Still,
    });
    entity
}
fn tuned_car() -> (App, Entity) {
    let mut app = game();
    let car = car(&mut app);
    app.world_mut().entity_mut(car).insert(Tuned(everything()));
    run(&mut app, 0.5);
    (app, car)
}
fn open_boot(app: &mut App, car: Entity) {
    app.world_mut().write_message(OpenPanel { car, slot: BOOT, seconds: 0.6 });
    run(app, 0.4);
    assert!(app.world().get::<CutOpen>(car).is_some(), "it is open");
}

/// What there is to see of a car, however many pieces it is in.
#[derive(Debug)]
struct Looks {
    /// Square metres in the car's own colour and in the second one.
    first: f32,
    second: f32,
    /// And of what only shows while something is open.
    lining: f32,
    /// Triangles of what is bolted on.
    fittings: usize,
}
impl Looks {
    fn same(&self, other: &Looks) {
        let near = |a: f32, b: f32| (a - b).abs() < 0.01 * b.max(1.0);
        assert!(near(self.first, other.first) && near(self.second, other.second), "{self:?} and not {other:?}");
        assert_eq!(self.fittings, other.fittings);
    }
}
/// Everything drawn but wheels and shadow; `lost` counts what was torn off too.
fn looks(app: &mut App, car: Entity, lost: bool) -> Looks {
    let world = app.world_mut();
    let parts = world.get::<CarParts>(car).expect("it is drawn");
    let (body, wheels) = (parts.body, parts.wheels.clone());
    let mut all = world.query_filtered::<(Entity, &Mesh3d, &MeshTag, &Visibility, &ChildOf), Without<underside::Piece>>();
    let mut off = world.query_filtered::<(Entity, &Mesh3d, &MeshTag, &Visibility), With<Off>>();
    let torn: Vec<Entity> = off.iter(world).map(|o| o.0).collect();
    let mut seen: Vec<(Handle<Mesh>, u32)> = Vec::new();
    for (e, mesh, tag, shown, of) in all.iter(world) {
        let of = of.parent();
        // The shadow is the only piece without a colour in its tag.
        let his = (of == car || of == body) && !wheels.contains(&e) && tag.value != 0;
        if *shown != Visibility::Hidden && (his || lost && torn.contains(&of)) {
            seen.push((mesh.0.clone(), tag.value));
        }
    }
    if lost {
        seen.extend(off.iter(world).map(|o| (o.1.0.clone(), o.2.value)));
    }
    let meshes = world.resource::<Assets<Mesh>>();
    let mut looks = Looks { first: 0.0, second: 0.0, lining: 0.0, fittings: 0 };
    for (mesh, tag) in seen {
        let mesh = meshes.get(&mesh).expect("a mesh");
        let at = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|a| a.as_float3()).unwrap();
        let Some(bevy::mesh::VertexAttributeValues::Unorm8x4(colours)) = mesh.attribute(COLOUR_CODE) else { panic!("no colours") };
        let corners: Vec<usize> = mesh.indices().unwrap().iter().collect();
        for t in corners.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(at[i]));
            let area = (b - a).cross(c - a).length() / 2.0;
            let [.., code] = colours[t[0]];
            if code == CAR || code == COAT {
                assert_eq!((tag & 0xff_ffff, tag & (3 * TAG_SHADE)), (PAINT, 2 * TAG_SHADE), "his paint and his dark glass");
            }
            match code {
                CAR => looks.first += area,
                COAT => looks.second += area,
                LINING => looks.lining += area,
                _ => looks.fittings += 1,
            }
        }
    }
    looks
}
/// How far the body sits below its place between the wheels, across the car and down.
fn sits(app: &App, car: Entity) -> Vec2 {
    let world = app.world();
    let (c, built) = (world.get::<Car>(car).unwrap(), world.get::<Built>(car).unwrap());
    let hull = &world.resource::<Fleet>().models[built.model].hull;
    let at = world.get::<Transform>(world.get::<CarParts>(car).unwrap().body).unwrap().translation;
    let wheels = tuned::settle(c.tip.offset(hull), c.tip.angle, everything().drop()).0;
    Vec2::from_angle(-c.tip.angle).rotate(at.truncate() - wheels)
}
fn low(app: &App, car: Entity) {
    let sits = sits(app, car);
    assert!((sits + Vec2::Y * everything().drop()).length() < 1e-3, "it sits at {sits}");
}

#[test]
fn a_tuned_car_keeps_its_looks_when_its_boot_opens_and_shuts() {
    let (mut app, car) = tuned_car();
    let whole = looks(&mut app, car, false);
    assert!(whole.second > 0.5 && whole.first > 5.0 && whole.fittings > 100, "{whole:?}");
    low(&app, car);
    open_boot(&mut app, car);
    looks(&mut app, car, false).same(&whole);
    low(&app, car);
    // The wing goes up with the lid. Two bumpers, the bonnet's, two skirts, the exhaust and two plates stay where they are.
    let flaps = &app.world().get::<Shown>(car).unwrap().flaps;
    let own: Vec<&Flap> = flaps.iter().filter_map(|f| app.world().get::<Flap>(*f)).filter(|f| f.own).collect();
    let mut slots: Vec<_> = own.iter().map(|f| f.slot).collect();
    slots.sort_unstable();
    assert_eq!(slots, [[BOOT].as_slice(), &[SLOTS; 8]].concat());
    let wing = flaps.iter().find(|f| app.world().get::<Flap>(**f).is_some_and(|f| f.own && f.slot == BOOT)).unwrap();
    let body = app.world().get::<CarParts>(car).unwrap().body;
    let turn = |e: Entity| app.world().get::<Transform>(e).unwrap().rotation;
    assert!(turn(*wing).angle_between(turn(body)) > 0.8);
    run(&mut app, 1.5);
    assert!(app.world().get::<CutOpen>(car).is_none() && app.world().get::<Shown>(car).is_none(), "shut again");
    looks(&mut app, car, false).same(&whole);
    low(&app, car);
}

/// Who gets in sees a door from behind: its window in the skin of the car, and a card below it.
#[test]
fn an_open_door_has_a_window_from_inside() {
    let (mut app, car) = tuned_car();
    let whole = looks(&mut app, car, false);
    assert_eq!(whole.lining, 0.0);
    app.world_mut().write_message(OpenPanel { car, slot: 0, seconds: 0.6 });
    run(&mut app, 0.4);
    let open = looks(&mut app, car, false);
    let window = open.first + open.second - whole.first - whole.second;
    assert!((0.1..1.0).contains(&window) && open.lining > 1.0 && open.fittings == whole.fittings, "{open:?} and {whole:?}");
    run(&mut app, 1.5);
    looks(&mut app, car, false).same(&whole);
    assert!(tone(Stuff::Card) != tone(Stuff::Seats) && tone(Stuff::Seats) != tone(Stuff::Dim));
}

#[test]
fn a_missing_door_and_bumper_survive_a_save_without_landing_twice() {
    let (mut app, old) = tuned_car();
    let mut d = app.world_mut().get_mut::<Damage>(old).unwrap();
    d.rip(0);
    d.breaks.trim = 1;
    d.breaks.panes = 4;
    let lost = d.breaks;
    run(&mut app, 0.4);
    let pieces = |app: &mut App| {
        let w = app.world_mut();
        let mut slots: Vec<_> = w.query_filtered::<&Off, With<Mesh3d>>().iter(w).map(|p| p.slot).collect();
        slots.sort_unstable();
        slots
    };
    assert_eq!(pieces(&mut app), [0, SLOTS]);
    app.world_mut().write_message(Saving);
    app.update();
    let save = app.world().resource::<SaveParts>().0.clone();
    let mut app = game();
    app.world_mut().resource_mut::<SaveParts>().0 = save;
    let new = car(&mut app);
    app.world_mut().write_message(Restored);
    run(&mut app, 0.4);
    assert_eq!(app.world().get::<Damage>(new).unwrap().breaks, lost);
    assert!(app.world().get::<CutOpen>(new).is_some() && pieces(&mut app).is_empty());
    app.world_mut().get_mut::<Damage>(new).unwrap().repair();
    run(&mut app, 0.4);
    assert!(app.world().get::<CutOpen>(new).is_none());
    app.world_mut().write_message(Saving);
    app.update();
    assert!(!app.world().resource::<SaveParts>().0.contains_key("bodywork/parts"));
}

#[test]
fn a_boot_that_is_torn_off_takes_its_wing_along_and_a_repair_brings_both_back() {
    let (mut app, car) = tuned_car();
    let whole = looks(&mut app, car, false);
    let mut damage = app.world_mut().get_mut::<Damage>(car).unwrap();
    (damage.sides[1], damage.version) = (1.3, damage.version + 1);
    run(&mut app, 0.3);
    let (left, all) = (looks(&mut app, car, false), looks(&mut app, car, true));
    all.same(&whole);
    assert!(left.second < whole.second - 0.05 && left.fittings < whole.fittings && left.fittings > 0, "{left:?} of {whole:?}");
    low(&app, car);
    app.world_mut().get_mut::<Damage>(car).unwrap().repair();
    run(&mut app, 1.0);
    assert!(app.world().get::<CutOpen>(car).is_none() && app.world().get::<Tuned>(car).is_some_and(|t| t.0 == everything()));
    looks(&mut app, car, false).same(&whole);
    low(&app, car);
}

#[test]
fn a_dented_car_is_cut_in_its_colours_and_painted_anew_while_it_is_open() {
    let (mut app, car) = tuned_car();
    let facts = facts::of(COUPE);
    let mut damage = app.world_mut().get_mut::<Damage>(car).unwrap();
    damage.crash(facts, Vec3::new(0.6, 0.6, facts.z[1]), Vec3::NEG_Z, 6.0);
    assert!(!damage.dents.is_empty());
    run(&mut app, 0.3);
    let whole = looks(&mut app, car, false);
    open_boot(&mut app, car);
    looks(&mut app, car, false).same(&whole);
    // The workshop's page is open while the lid is up: one colour, no wing.
    app.world_mut().entity_mut(car).insert(Tuned(Tune { second: 0, pattern: 0, spoiler: 0, ..everything() }));
    run(&mut app, 0.1);
    let plain = looks(&mut app, car, false);
    assert!(app.world().get::<CutOpen>(car).is_some() && plain.second == 0.0 && plain.fittings < whole.fittings, "{plain:?}");
    assert!((plain.first - whole.first - whole.second).abs() < 0.2, "{plain:?} of {whole:?}");
    run(&mut app, 1.5);
    looks(&mut app, car, false).same(&plain);
}

/// Many hits in a row cut the body a few times only, but the last one shows, and new paint does not wait long either.
#[test]
fn an_open_car_shows_its_last_dent_and_new_paint_soon() {
    let (mut app, car) = tuned_car();
    app.world_mut().write_message(OpenPanel { car, slot: BOOT, seconds: 5.0 });
    run(&mut app, 0.5);
    let facts = facts::of(COUPE);
    let body = app.world().get::<CarParts>(car).unwrap().body;
    let mesh = |app: &App| app.world().get::<Mesh3d>(body).unwrap().0.clone();
    let shows = |app: &App| {
        let (world, car) = (app.world(), app.world().entity(car));
        let outfit = Outfit::of(car.get().unwrap(), car.get(), (car.get(), None));
        assert!(car.contains::<CutOpen>() && world.get_entity(body).is_ok());
        car.get::<Shown>().unwrap().outfit == outfit
    };
    assert!(shows(&app));
    let (mut cuts, mut before) = (0, mesh(&app));
    for i in 0..30 {
        let mut damage = app.world_mut().get_mut::<Damage>(car).unwrap();
        damage.crash(facts, Vec3::new(0.7 - 0.045 * i as f32, 0.6, facts.z[1]), Vec3::NEG_Z, 3.0);
        app.update();
        cuts += (mesh(&app) != before) as usize;
        before = mesh(&app);
    }
    assert!((1..=3).contains(&cuts), "{cuts} times in half a second");
    run(&mut app, RECUT as f32 + 0.05);
    assert!(shows(&app), "the last dent");
    let mut tune = everything();
    for second in [3, 5] {
        tune.second = second;
        app.world_mut().entity_mut(car).insert(Tuned(tune.clone()));
        run(&mut app, RECUT as f32 + 0.05);
        assert!(shows(&app), "the last colour");
    }
}

#[test]
fn a_tuned_car_that_rolls_over_stays_low_between_its_wheels() {
    let (mut app, car) = tuned_car();
    let whole = looks(&mut app, car, false);
    app.world_mut().write_message(Shove { who: car, change: Vec3::X * 11.0, spin: 0.0 });
    let mut over = false;
    assert!(beneath(&mut app).is_empty(), "nobody sees what is under it");
    for _ in 0..30 {
        run(&mut app, 0.1);
        low(&app, car);
        let now = app.world().get::<Car>(car).unwrap().tip.over();
        over |= now;
        if now {
            let body = app.world().get::<CarParts>(car).unwrap().body;
            assert_eq!(beneath(&mut app), [body], "one underside, on its body");
        }
    }
    assert!(over, "it fell over");
    let lies = app.world().get::<Car>(car).unwrap().tip.over();
    looks(&mut app, car, false).same(&whole);
    if lies {
        app.world_mut().write_message(Upright(car));
    }
    run(&mut app, 0.5);
    assert!(!app.world().get::<Car>(car).unwrap().tip.over());
    assert!(beneath(&mut app).is_empty(), "away again");
    looks(&mut app, car, false).same(&whole);
    low(&app, car);
}

/// The bodies that show what is under them.
fn beneath(app: &mut App) -> Vec<Entity> {
    let world = app.world_mut();
    world.query_filtered::<&ChildOf, With<underside::Piece>>().iter(world).map(ChildOf::parent).collect()
}

#[test]
fn what_is_under_a_car_shows_in_a_jump_near_by_only() {
    let (mut app, car) = tuned_car();
    // Straight up, metres a second.
    let jump = |app: &mut App, up: f32| {
        app.world_mut().write_message(Shove { who: car, change: Vec3::Y * up, spin: 0.0 });
    };
    jump(&mut app, 1.5);
    for _ in 0..20 {
        app.update();
        assert!(beneath(&mut app).is_empty(), "over a kerb");
    }
    jump(&mut app, 6.0);
    run(&mut app, 0.3);
    assert!(app.world().get::<Car>(car).unwrap().position.y > 0.5);
    assert_eq!(beneath(&mut app).len(), 1, "in the air");
    run(&mut app, 1.5);
    assert!(beneath(&mut app).is_empty(), "down again");
    // The camera goes with the player.
    let world = app.world_mut();
    world.query_filtered::<&mut Body, With<Player>>().single_mut(world).unwrap().at = Vec3::new(5.0, 0.0, 80.0);
    run(&mut app, 0.5);
    assert!(app.world().resource::<View>().eye.z > 65.0);
    jump(&mut app, 6.0);
    run(&mut app, 0.3);
    assert!(app.world().get::<Car>(car).unwrap().position.y > 0.5);
    assert!(beneath(&mut app).is_empty(), "too far away");
}

/// On its roof a lowered car neither hovers nor sinks in: its body lies as deep as that of any other.
#[test]
fn a_low_car_lies_on_the_ground() {
    use std::f32::consts::PI;
    let off = Vec2::new(0.2, 1.3);
    for drop in [0.0, 0.06] {
        let (wheels, body) = tuned::settle(off, PI, drop);
        assert!((body - off).length() < 1e-5 && (off.y - drop - wheels.y).abs() < 1e-5, "on the roof");
        assert!((tuned::settle(off, PI / 2.0, drop).1.y - off.y).abs() < 1e-5, "on its side");
        assert_eq!(tuned::settle(Vec2::ZERO, 0.0, drop), (Vec2::ZERO, Vec2::NEG_Y * drop), "on its wheels");
    }
}

#[test]
fn a_saved_car_comes_back_as_it_was_tuned_and_opens_so() {
    let (mut app, car_then) = tuned_car();
    let whole = looks(&mut app, car_then, false);
    // Saved with the lid up.
    open_boot(&mut app, car_then);
    app.world_mut().write_message(Saving);
    app.update();
    let text = serde_json::to_string(&app.world().resource::<SaveParts>().0).unwrap();

    let mut app = game();
    app.world_mut().resource_mut::<SaveParts>().0 = serde_json::from_str(&text).unwrap();
    let car = car(&mut app);
    app.world_mut().write_message(Restored);
    run(&mut app, 0.5);
    assert_eq!(app.world().get::<Tuned>(car).map(|t| t.0.clone()), Some(everything()));
    assert!(app.world().get::<CutOpen>(car).is_none(), "doors and lids are not saved");
    looks(&mut app, car, false).same(&whole);
    low(&app, car);
    open_boot(&mut app, car);
    looks(&mut app, car, false).same(&whole);
}

#[test]
fn every_car_of_the_city_opens() {
    let area = |t: &[Triangle]| -> f32 {
        let at = |v: &[f32; 8]| Vec3::new(v[0], v[1], v[2]);
        t.iter().map(|t| (at(&t[1]) - at(&t[0])).cross(at(&t[2]) - at(&t[0])).length() / 2.0).sum()
    };
    let mut faults = Vec::new();
    for id in CARS {
        let model = read(id);
        let plan = shape(&model).plan;
        if id == "burdock_tractor" {
            // One climbs on it; there is nothing to open, and nothing asks for it.
            assert!(plan.panels.iter().all(Option::is_none) && plan.boot_at().is_none());
            continue;
        }
        let c = cut(&model.vertices, &plan, [true; SLOTS]);
        for slot in [0, 1, BOOT] {
            match &c.panels[slot] {
                None if (id, slot) == ("tow_truck", BOOT) => {}
                Some(p) if area(&p.outside) > 0.1 => {}
                p => faults.push(format!("{id} {slot}: {:?} m²", p.as_ref().map(|p| area(&p.outside)))),
            }
        }
        // What stands on it finds its panel.
        let tune = Tuned(Tune { spoiler: 2, ..Tune::default() });
        let fittings = Outfit::of(&Vehicle::default(), None, (Some(&tune), None)).fittings(&model.vertices, &model);
        let on = fittings.first().map(|f| carrier(&c, f.foot));
        let wanted = match id {
            COUPE | "police_saloon" | "harrow_pickup" => BOOT,
            "halden_suv" | "tarn_offroad" => SLOTS,
            _ => continue,
        };
        if on != Some(wanted) {
            faults.push(format!("{id}: the wing stands on {on:?}"));
        }
    }
    assert!(faults.is_empty(), "{faults:#?}");
    // The tailgate of a pickup falls open; its hinge is at the foot.
    let pickup = shape(&read("harrow_pickup")).plan;
    let gate = pickup.panels[BOOT].as_ref().unwrap();
    let edge = gate.pivot + gate.turn(1.0) * (Vec3::Y * 0.35);
    assert!(edge.z < gate.pivot.z - 0.3 && edge.y < gate.pivot.y + 0.1 && pickup.panels[BONNET].is_some(), "{edge}");
}

/// A door that stands open stops bullets, on its own side only, and no longer once it is shut. The police know theirs beforehand.
#[test]
fn an_open_door_is_in_the_way_of_bullets_and_a_police_car_has_two_to_hide_behind() {
    let mut app = game();
    let car = car(&mut app);
    run(&mut app, 0.3);
    assert!(app.world().get::<police::Shields>(car).is_none(), "nobody hides behind a civilian's");
    app.world_mut().get_mut::<Vehicle>(car).unwrap().keeper = Keeper::Police;
    run(&mut app, 0.1);
    let [left, right] = app.world().get::<police::Shields>(car).unwrap().0.map(Option::unwrap);
    assert!(left.hinge.x < 0.0 && right.hinge.x > 0.0, "x to the right: {left:?} {right:?}");
    assert!(left.edge.x < left.hinge.x - 0.4 && right.edge.x > right.hinge.x + 0.4, "wide open: {left:?} {right:?}");
    assert!(app.world().get::<combat::OpenDoors>(car).is_none(), "both are shut");

    app.world_mut().write_message(police::HoldDoor { car, side: 1 });
    run(&mut app, 0.4);
    let [none, Some(leaf), ..] = app.world().get::<combat::OpenDoors>(car).unwrap().0 else { panic!("the right one") };
    assert!(none.is_none());
    // Bullets count to the left.
    assert!((leaf.edge.x + right.edge.x).abs() < 0.15 && (leaf.edge.y - right.edge.y).abs() < 0.3, "{leaf:?} {right:?}");
    assert!(leaf.low < leaf.high && leaf.high < 1.3, "the pane is above it: {leaf:?}");
    run(&mut app, 2.0);
    assert!(app.world().get::<combat::OpenDoors>(car).is_none(), "it fell shut");
}

/// Which car models have a bonnet panel the code can open (`cut.rs` gives none where the driver sits over the engine).
/// The hacking docs table (`docs/HACKING.md`) is this list: a change here changes it too.
const BONNETS: [(&str, bool); 25] = [
    ("ambulance_van", true),
    ("army_scout", false),
    ("army_tracked", false),
    ("army_truck", false),
    ("bobbin_city", false),
    ("brannock_muscle", true),
    ("burdock_tractor", false),
    ("carter_van", false),
    ("city_bus", false),
    ("city_taxi", true),
    ("dray_box", false),
    ("fire_engine", false),
    ("halden_suv", true),
    ("harrow_pickup", true),
    ("linden_saloon", true),
    ("marlow_cabrio", false),
    ("merrow_sedan", true),
    ("mote_hatch", true),
    ("police_saloon", true),
    ("sirel_sport", false),
    ("skarv_gt", true),
    ("tarn_offroad", true),
    ("tolvan_box", false),
    ("tow_truck", false),
    ("vireo_coupe", true),
];

#[test]
fn which_models_have_a_bonnet_panel() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let models = crate::game::read_fleet(&dir).unwrap();
    let cars: Vec<_> = models.iter().filter(|m| m.bike.is_none()).collect();
    assert_eq!(cars.len(), BONNETS.len(), "every car model is in the table");
    for (id, bonnet) in BONNETS {
        let m = cars.iter().find(|m| m.id == id).unwrap_or_else(|| panic!("{id} is a model"));
        assert_eq!(shape(m).plan.panels[BONNET].is_some(), bonnet, "{id} has a bonnet panel: {bonnet}");
    }
}

/// A real bonnet opens 45 to 60 degrees and its front edge ends 1.5 to 1.8 m over the ground. Checked on mote_hatch and linden_saloon.
#[test]
fn the_bonnets_of_mote_hatch_and_linden_saloon_open_like_real_ones() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    let models = crate::game::read_fleet(&dir).unwrap();
    for id in ["mote_hatch", "linden_saloon"] {
        let m = models.iter().find(|m| m.id == id).unwrap();
        let sh = shape(m);
        let panel = sh.plan.panels[BONNET].as_ref().expect("a bonnet panel");
        let front = (panel.middle - panel.pivot) * 2.0;
        let a = panel.open.abs();
        let edge = panel.pivot.y + front.y * a.cos() + front.z * a.sin();
        assert!((45.0..=60.0).contains(&a.to_degrees()), "{id} opens {:.1} degrees", a.to_degrees());
        assert!((1.5..=1.8).contains(&edge), "{id}: the front edge ends {edge:.2} m over the ground");
    }
}
