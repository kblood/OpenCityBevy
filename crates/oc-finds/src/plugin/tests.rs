//! The plugin in a small app without a renderer: an empty land with the ramps, and a stand-in for core that makes people and cars.

use super::*;
use crate::{
    crickets::{self, CRICKETS, ODILE, ODILE_AT},
    jumps::SLOW,
    ramps::{self, RAMPS},
    trials::COURSES,
};
use oc_city::{collide::World as Solids, export::City};
use std::{path::PathBuf, sync::Arc};

type Asked<'w, 's> = (MessageReader<'w, 's, MakePerson>, MessageReader<'w, 's, MakeCar>);
fn make((mut people, mut cars): Asked, mut commands: Commands) {
    for m in people.read() {
        commands.entity(m.entity).insert((Body { at: m.at, yaw: m.yaw, ..default() }, Act::Move, Walk::default()));
    }
    for m in cars.read() {
        commands.entity(m.entity).insert(car(&m.model, m.at, m.yaw));
    }
}
fn car(model: &str, at: Vec3, yaw: f32) -> impl Bundle + use<> {
    let half = Vec3::new(1.0, 0.75, 2.0);
    (Body { at, yaw, half, ..default() }, Vehicle { model: model.into(), shape: 1.0, ..default() })
}

#[derive(Resource, Default)]
struct Heard {
    notes: Vec<String>,
    says: Vec<Say>,
    pays: Vec<i64>,
    sounds: Vec<String>,
    launches: Vec<f32>,
    released: Vec<Entity>,
    given: Vec<Entity>,
}
type Ears<'w, 's> = (
    MessageReader<'w, 's, Notice>,
    MessageReader<'w, 's, Say>,
    MessageReader<'w, 's, Pay>,
    MessageReader<'w, 's, PlaySound>,
    MessageReader<'w, 's, Launch>,
    MessageReader<'w, 's, Release>,
    MessageReader<'w, 's, Given>,
);
fn hear((mut n, mut s, mut p, mut o, mut l, mut r, mut g): Ears, mut heard: ResMut<Heard>) {
    heard.notes.extend(n.read().map(|n| n.text.clone()));
    heard.says.extend(s.read().cloned());
    heard.pays.extend(p.read().map(|p| p.amount));
    heard.sounds.extend(o.read().map(|o| o.name.clone()));
    heard.launches.extend(l.read().map(|l| l.up));
    heard.released.extend(r.read().map(|r| r.entity));
    heard.given.extend(g.read().map(|g| g.0));
}

fn app(at: Vec3) -> (App, Entity) {
    let mut app = App::new();
    let city = City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
    let solids = Solids::from_boxes(ramps::solids().collect());
    app.add_plugins(MinimalPlugins)
        .init_resource::<Clock>()
        .init_resource::<Pressed>()
        .init_resource::<Prompt>()
        .init_resource::<Blips>()
        .init_resource::<SaveParts>()
        .init_resource::<Heard>()
        .insert_resource(Town { city: Arc::new(city), solids: Arc::new(solids), folder: PathBuf::new() })
        .add_message::<MakePerson>()
        .add_message::<MakeCar>()
        .add_message::<Release>()
        .add_message::<GotIn>()
        .add_message::<Pay>()
        .add_message::<Notice>()
        .add_message::<Say>()
        .add_message::<PlaySound>()
        .add_message::<Crash>()
        .add_message::<Crime>()
        .add_message::<Setback>()
        .add_message::<Saving>()
        .add_message::<Restored>()
        .configure_sets(Update, (Phase::Input, Phase::Think, Phase::Move, Phase::Contact, Phase::React, Phase::Show).chain())
        .add_plugins(FindsPlugin)
        .add_systems(Update, make.after(Phase::Think).before(Phase::Move))
        .add_systems(PostUpdate, hear);
    let me = app.world_mut().spawn((Player, Body { at, ..default() })).id();
    run(&mut app, 0.1);
    (app, me)
}

const DT: f32 = 1.0 / 30.0;
fn run(app: &mut App, seconds: f32) {
    for _ in 0..(seconds / DT).ceil() as usize {
        let mut clock = app.world_mut().resource_mut::<Clock>();
        clock.dt = DT;
        clock.seconds += f64::from(DT);
        *app.world_mut().resource_mut::<Prompt>() = Prompt::default();
        app.update();
        app.world_mut().resource_mut::<Pressed>().just.clear();
    }
}
fn tap(app: &mut App) {
    app.world_mut().resource_mut::<Pressed>().just.push(Action::Interact);
    run(app, 0.01);
}
fn put(app: &mut App, e: Entity, at: Vec3) {
    app.world_mut().get_mut::<Body>(e).unwrap().at = at;
}
fn get<R: Resource>(app: &App) -> &R {
    app.world().resource::<R>()
}
fn prompt(app: &App) -> &str {
    &get::<Prompt>(app).text
}
fn noted(app: &App, what: &str) -> usize {
    get::<Heard>(app).notes.iter().filter(|n| n.contains(what)).count()
}
/// The player at the wheel of a new car.
fn seat(app: &mut App, me: Entity, at: Vec3, yaw: f32) -> Entity {
    let car = app.world_mut().spawn(car("mote_hatch", at, yaw)).id();
    app.world_mut().get_mut::<Vehicle>(car).unwrap().seats[0] = Some(me);
    app.world_mut().entity_mut(me).insert(Seated { car, seat: 0 });
    put(app, me, at);
    car
}

#[test]
fn a_cricket_is_heard_seen_and_taken_and_the_tenth_pays() {
    let (mut app, me) = app(CRICKETS[0].at + Vec3::new(1.0, 0.0, 0.5));
    assert_eq!(get::<Scene>(&app).crickets, [0]);
    assert!(prompt(&app).contains("TAKE THE TIN CRICKET"), "{}", prompt(&app));
    assert_eq!(get::<Heard>(&app).sounds, ["tin_cricket"]);
    tap(&mut app);
    assert!(get::<Book>(&app).has(0) && noted(&app, "TIN CRICKET 1 OF 55") == 1);
    assert_eq!(get::<Heard>(&app).says[0].text, CRICKETS[0].line);
    run(&mut app, 1.0);
    assert!(prompt(&app).is_empty() && get::<Scene>(&app).crickets.is_empty() && get::<Heard>(&app).pays.is_empty());
    let marks = |app: &App| get::<Blips>(app).0.keys().filter(|k| k.starts_with("finds.cricket")).count();
    assert_eq!(marks(&app), 0);

    // The tenth, under water: the hand reaches from the chest.
    app.world_mut().resource_mut::<Book>().found = 0x1ff;
    app.world_mut().resource_mut::<Facts>().swims = true;
    put(&mut app, me, CRICKETS[24].at - Vec3::Y * 0.2);
    run(&mut app, 0.6);
    tap(&mut app);
    assert_eq!(get::<Heard>(&app).pays, [1_500]);
    run(&mut app, 0.6);
    assert_eq!(get::<Heard>(&app).pays, [1_500], "once");
    let near = marks(&app);
    assert!((1..30).contains(&near), "{near}");
}

#[test]
fn odile_is_there_for_somebody_who_is_set_down_beside_her() {
    let (mut app, me) = app(ODILE_AT.0 - Vec3::X * 600.0);
    run(&mut app, 1.0);
    assert!(get::<Now>(&app).odile.is_none());
    put(&mut app, me, ODILE_AT.0 - Vec3::X * 1.6);
    run(&mut app, 0.7);
    assert!(prompt(&app).contains("TALK TO ODILE"), "{}", prompt(&app));
    // But she does not come out of thin air before somebody who stays near.
    let odile = get::<Now>(&app).odile.unwrap();
    app.world_mut().entity_mut(odile).despawn();
    run(&mut app, 2.0);
    assert!(get::<Now>(&app).odile.is_none() && prompt(&app).is_empty());
}

#[test]
fn odile_tells_her_story_gives_hints_and_a_car_in_the_end() {
    let (mut app, me) = app(ODILE_AT.0 - Vec3::X * 1.5);
    run(&mut app, 0.1);
    assert!(prompt(&app).contains("TALK TO ODILE"), "{}", prompt(&app));
    assert!(get::<Blips>(&app).0.contains_key("finds.odile0"));
    tap(&mut app);
    run(&mut app, 0.1);
    let odile = get::<Now>(&app).odile.unwrap();
    assert_eq!(app.world().get::<Act>(odile), Some(&Act::Talk));
    assert!(get::<Book>(&app).met && prompt(&app).is_empty());
    assert!(get::<Heard>(&app).says.len() == 5 && get::<Heard>(&app).says.iter().all(|s| s.who == ODILE));
    run(&mut app, 35.0);
    assert_eq!(app.world().get::<Act>(odile), Some(&Act::Move));
    tap(&mut app);
    assert!(get::<Heard>(&app).says.len() == 7 && get::<Heard>(&app).says[6].text.contains(" metres "));

    // With all forty the car is there when one comes back, not under one's nose.
    app.world_mut().resource_mut::<Book>().found = (1 << crickets::COUNT) - 1;
    run(&mut app, 1.0);
    assert!(get::<Now>(&app).car.is_none());
    put(&mut app, me, ODILE_AT.0 - Vec3::X * 100.0);
    run(&mut app, 1.0);
    let car = get::<Now>(&app).car.expect("her car");
    assert_eq!(app.world().get::<Vehicle>(car).unwrap().model, crickets::CAR);
    app.world_mut().write_message(GotIn { who: me, car, seat: 0, pulled_out: None });
    run(&mut app, 1.0);
    assert!(
        get::<Book>(&app).car
            && get::<Heard>(&app).released == [car]
            && get::<Heard>(&app).given == [car]
            && get::<Now>(&app).car.is_none()
    );
    assert!(app.world().get_entity(car).is_ok(), "it is the player's now");
}

struct Rolling {
    along: f32,
    y: f32,
    up: Option<f32>,
}
/// A frame of a car that comes to a ramp, goes up, and is thrown.
fn roll(app: &mut App, (me, car): (Entity, Entity), r: &ramps::Ramp, speed: f32, s: &mut Rolling) {
    s.along += speed * DT;
    let ground = if (-r.length()..0.0).contains(&s.along) { r.level(s.along) } else { 0.0 };
    if let Some(up) = &mut s.up {
        *up -= 13.7 * DT;
        s.y = (s.y + *up * DT).max(ground);
    } else {
        s.y = ground;
    }
    let (p, v) = (r.place(s.along, 0.0), r.ahead() * speed);
    let mut body = app.world_mut().get_mut::<Body>(car).unwrap();
    (body.at, body.velocity) = (Vec3::new(p.x, s.y, p.y), Vec3::new(v.x, 0.0, v.y));
    put(app, me, Vec3::new(p.x, s.y, p.y));
    run(app, DT / 2.0);
    s.up = s.up.or(get::<Heard>(app).launches.first().copied());
}

#[test]
fn slow_motion_ends_whatever_comes_in_between() {
    let r = &RAMPS[2];
    let start = r.place(-r.length() - 30.0, 0.0);
    let start = Vec3::new(start.x, 0.0, start.y);
    for what in ["dead or out of the car", "a loaded game", "set down elsewhere", "no car any more", "it hangs there"] {
        let (mut app, me) = app(start);
        let car = seat(&mut app, me, start, r.yaw());
        let mut at = Rolling { along: -r.length() - 30.0, y: 0.0, up: None };
        for _ in 0..(4.0 / DT) as u32 {
            if *get::<Pace>(&app) == Pace(SLOW) {
                break;
            }
            roll(&mut app, (me, car), r, 20.0, &mut at);
        }
        assert!(*get::<Pace>(&app) == Pace(SLOW), "{what}: no jump");
        match what {
            "dead or out of the car" => _ = app.world_mut().entity_mut(me).remove::<Seated>(),
            "a loaded game" => _ = app.world_mut().write_message(Restored),
            "set down elsewhere" => put(&mut app, car, start + Vec3::X * 300.0),
            "no car any more" => _ = app.world_mut().despawn(car),
            _ => run(&mut app, 1.0),
        }
        run(&mut app, 0.1);
        assert!(*get::<Pace>(&app) == Pace(1.0) && *get::<Beside>(&app) == Beside(None), "{what}");
    }
}

#[test]
fn a_jump_is_thrown_shown_slowly_and_paid() {
    let (k, speed) = (2, 20.0);
    let r = &RAMPS[k];
    let start = r.place(-r.length() - 30.0, 0.0);
    let (mut app, me) = app(Vec3::new(start.x, 0.0, start.y));
    let car = seat(&mut app, me, Vec3::new(start.x, 0.0, start.y), r.yaw());
    run(&mut app, 0.1);
    assert!(prompt(&app) == "FULL SPEED! $250 · ALDER HOP", "{}", prompt(&app));
    let (mut at, mut slow) = (Rolling { along: -r.length() - 30.0, y: 0.0, up: None }, 0);
    for _ in 0..(5.0 / DT) as u32 {
        roll(&mut app, (me, car), r, speed, &mut at);
        if get::<Pace>(&app).0 == SLOW {
            assert!(get::<Beside>(&app).0.is_some_and(|b| b.0 == car));
            slow += 1;
        }
    }
    assert_eq!(get::<Heard>(&app).launches.len(), 1);
    assert!((10..25).contains(&slow), "{slow} frames of slow motion");
    assert!(*get::<Pace>(&app) == Pace(1.0) && *get::<Beside>(&app) == Beside(None));
    assert_eq!(get::<Heard>(&app).pays, [r.pays]);
    assert!(noted(&app, "CLEAN JUMP · ALDER HOP") == 1 && noted(&app, "STUNT JUMP 1 OF 15") == 1);
}

#[test]
fn a_trial_is_started_driven_paid_and_given_up() {
    let c = &COURSES[0];
    let (mut app, me) = app(c.start());
    let car = seat(&mut app, me, c.start(), 0.0);
    run(&mut app, 0.1);
    assert!(prompt(&app).starts_with("E  TRIAL · BRONZE ") && prompt(&app).ends_with(" · THE GRID LINE"), "{}", prompt(&app));
    tap(&mut app);
    run(&mut app, 0.1);
    assert!(prompt(&app).starts_with("GATE 1 OF 13 · 0:00 · GOLD"), "{}", prompt(&app));
    assert!(get::<Scene>(&app).gates.len() == 2 && get::<Scene>(&app).trial);
    let mark = |app: &App| get::<Blips>(app).0.get("finds.gate").map(|b| (b.at, b.icon));
    assert_eq!(mark(&app), Some((c.gate(1), BlipIcon::Goal)));
    for i in 1..c.gates.len() {
        put(&mut app, car, c.gate(i));
        run(&mut app, 0.01);
    }
    assert_eq!(get::<Heard>(&app).pays, [1_100]);
    assert!(noted(&app, "GOLD · THE GRID LINE") == 1 && get::<Now>(&app).run.is_none() && mark(&app).is_none());
    assert!(!get::<Scene>(&app).trial);

    put(&mut app, car, c.start());
    run(&mut app, 0.1);
    tap(&mut app);
    assert!(get::<Now>(&app).run.is_some());
    app.world_mut().entity_mut(me).remove::<Seated>();
    run(&mut app, 0.1);
    assert!(noted(&app, "TIME TRIAL OVER") == 1 && get::<Scene>(&app).gates.is_empty() && mark(&app).is_none());
}

#[test]
fn what_one_does_is_counted_saved_and_shown() {
    let from = Vec3::new(30.0, 0.0, 30.0);
    let (mut app, me) = app(from);
    app.world_mut().write_message(Saving);
    run(&mut app, 0.01);
    assert!(get::<SaveParts>(&app).0.is_empty(), "nothing done, nothing written");

    let crime = |by| Crime { kind: CrimeKind::CarTheft, by, victim: None, at: from };
    let other = app.world_mut().spawn_empty().id();
    for by in [me, me, other] {
        app.world_mut().write_message(crime(by));
        run(&mut app, 0.5);
    }
    run(&mut app, 11.0);
    app.world_mut().write_message(crime(me));
    app.world_mut().write_message(Saving);
    run(&mut app, 0.1);
    assert_eq!(get::<Book>(&app).crimes, 2);

    app.world_mut().resource_mut::<Pressed>().focus = Focus::Paused;
    run(&mut app, 0.1);
    let row = |app: &App, what: &str| get::<Page>(app).0.iter().find(|r| r.0 == what).map(|r| r.1.clone());
    assert_eq!(row(&app, "Crimes").as_deref(), Some("2"));

    *app.world_mut().resource_mut::<Book>() = Book::default();
    app.world_mut().write_message(Restored);
    run(&mut app, 0.1);
    assert_eq!(get::<Book>(&app).crimes, 2);
    app.world_mut().resource_mut::<SaveParts>().0.clear();
    app.world_mut().write_message(Restored);
    run(&mut app, 0.1);
    assert_eq!(*get::<Book>(&app), Book::default());
}

#[test]
fn a_cricket_is_left_when_the_key_was_for_something_else() {
    for shown in [false, true] {
        let (mut app, _) = app(CRICKETS[0].at + Vec3::new(1.0, 0.0, 0.5));
        let line = if shown { prompt(&app).to_string() } else { "E  STOP CALL".to_string() };
        let read = move |mut p: ResMut<Prompt>| p.was = Some([line.clone(), String::new()]);
        app.add_systems(Update, read.after(Phase::Input).before(Phase::Think));
        tap(&mut app);
        assert_eq!(get::<Book>(&app).has(0), shown);
    }
}

#[test]
fn the_yard_pays_once_a_day_and_its_cones_fall() {
    use crate::yard::{AT, HALF, PAYS, STARTS, place, yaw};
    let start = place(STARTS[2]);
    let (mut app, me) = app(start);
    let all = get::<Scene>(&app).cones.len();
    assert!(all > 30 && get::<Blips>(&app).0.contains_key("finds.yard0"));
    let car = seat(&mut app, me, start, yaw());
    run(&mut app, 0.1);
    assert_eq!(prompt(&app), "E  THE SLOW LANE");
    // Down the lane at a metre and a half a second; the first time pays, the second does not.
    for paid in [1, 1] {
        tap(&mut app);
        run(&mut app, 0.01);
        assert!(prompt(&app).contains("INTO THE LANE"), "{}", prompt(&app));
        for i in 0..38 * 20 {
            let z = STARTS[2].y - i as f32 / 20.0;
            let x = -10.0 + 1.2 * ((14.0 - z) / 32.0 * std::f32::consts::TAU).sin() * f32::from(z < 14.0);
            let at = place(Vec2::new(x, z));
            put(&mut app, car, at);
            put(&mut app, me, at);
            app.world_mut().get_mut::<Body>(car).unwrap().velocity = (place(-Vec2::Y) - AT) * 1.5;
            run(&mut app, 0.03);
        }
        assert_eq!((get::<Heard>(&app).pays.len(), get::<Heard>(&app).pays[0]), (paid, PAYS[2]), "{:?}", get::<Heard>(&app).notes);
        put(&mut app, car, start);
        run(&mut app, 0.1);
        assert!(prompt(&app).starts_with("E  THE SLOW LANE · BEST 2"), "{}", prompt(&app));
    }
    // Askew on a cone.
    put(&mut app, car, place(Vec2::new(0.0, -1.5)));
    run(&mut app, 0.1);
    let fell = |app: &App| get::<Scene>(app).cones.iter().filter(|c| c.1.is_some()).count();
    assert_eq!((fell(&app), get::<Scene>(&app).cones.len()), (1, all));
    // Far away they are gone, and stand again afterwards.
    put(&mut app, me, AT + Vec3::X * 400.0);
    run(&mut app, 0.1);
    assert!(get::<Scene>(&app).cones.is_empty());
    put(&mut app, me, AT + Vec3::X * HALF.x);
    put(&mut app, car, AT + Vec3::X * 40.0);
    run(&mut app, 0.1);
    assert_eq!((fell(&app), get::<Scene>(&app).cones.len()), (0, all));
}
