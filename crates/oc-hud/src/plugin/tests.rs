use super::*;
use bevy::{asset::AssetPlugin, input::gamepad::GamepadInput, time::TimeUpdateStrategy};
use std::{sync::Arc, time::Duration};

/// A small app with the contract's items, a made-up city and a player at its middle, without window, drawing or sound.
fn app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default()))
        .init_asset::<Image>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(50)))
        .insert_resource(SettingsFile(None))
        .configure_sets(Update, (Phase::Input, Phase::Think, Phase::React, Phase::Show).chain())
        // Without Bevy's own input plugin, which would clear what a test presses.
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<ButtonInput<MouseButton>>()
        .init_resource::<AccumulatedMouseMotion>()
        .init_resource::<AccumulatedMouseScroll>()
        .init_resource::<Pressed>()
        .init_resource::<Menu>()
        .init_resource::<SaveParts>()
        .init_resource::<Prompt>()
        .init_resource::<Held>()
        .init_resource::<Wanted>()
        .insert_resource(Wallet { cash: 500 })
        .add_message::<Notice>()
        .add_message::<Say>()
        .add_message::<Fired>()
        .add_message::<Hurt>()
        .add_message::<Died>()
        .add_message::<Setback>()
        .add_message::<SaveRequest>()
        .add_message::<PlaySound>()
        .add_message::<Saving>()
        .add_message::<Restored>()
        .add_plugins(HudPlugin);
    let city = oc_city::export::City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
    let solids = Arc::new(oc_city::collide::World::from_boxes(Vec::new()));
    app.insert_resource(Town { city: Arc::new(city), solids, folder: "no such folder".into() });
    app.world_mut().spawn((Player, Body::default(), Health { now: 80.0, full: 100.0, armour: 0.0 }));
    app.update();
    app
}

/// Changes a key for one frame, and then forgets that it was new.
fn change(app: &mut App, change: impl Fn(&mut ButtonInput<KeyCode>)) {
    change(&mut app.world_mut().resource_mut::<ButtonInput<KeyCode>>());
    app.update();
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().clear();
}
fn press(app: &mut App, key: KeyCode) {
    change(app, |k| k.press(key));
}

fn screen(app: &App) -> &Screen {
    app.world().resource::<Hud>().screen.as_ref().unwrap()
}

#[test]
fn keys_fill_pressed_and_the_pause_menu_takes_them() {
    let mut app = app();
    press(&mut app, KeyCode::KeyW);
    press(&mut app, KeyCode::KeyF);
    let p = app.world().resource::<Pressed>();
    assert_eq!((p.step, p.focus), (Vec2::Y, Focus::Game));
    assert!(p.now(Action::EnterCar) && p.is(Action::EnterCar));
    assert!(matches!(screen(&app), Screen::Play(_)));

    press(&mut app, KeyCode::KeyP);
    assert_eq!(app.world().resource::<Pressed>().focus, Focus::Paused);
    let Screen::Sheet(sheet) = screen(&app) else { panic!("no pause menu") };
    assert_eq!((sheet.title.as_str(), sheet.chosen), ("Paused", 0), "W is still held and does not move it");
    change(&mut app, |k| k.release(KeyCode::KeyP));
    press(&mut app, KeyCode::Enter);
    let p = app.world().resource::<Pressed>();
    assert_eq!((p.focus, p.just.len()), (Focus::Game, 0), "resumed, and Enter does nothing else");
    app.update();
    assert!(matches!(screen(&app), Screen::Play(_)));
}

#[test]
fn a_stick_that_leans_when_the_menu_opens_moves_nothing() {
    let mut app = app();
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    let push = |app: &mut App, y: f32| {
        app.world_mut().get_mut::<Gamepad>(pad).unwrap().analog_mut().set(GamepadInput::Axis(GamepadAxis::LeftStickY), y);
        app.update();
    };
    let chosen = |app: &App| {
        let Screen::Sheet(sheet) = screen(app) else { panic!("no pause menu") };
        sheet.chosen
    };
    push(&mut app, -1.0);
    assert_eq!(app.world().resource::<Pressed>().step, Vec2::NEG_Y, "walking");
    press(&mut app, KeyCode::KeyP);
    for _ in 0..20 {
        app.update();
    }
    assert_eq!(chosen(&app), 0, "still walking, as far as the thumb knows");
    push(&mut app, 0.0);
    push(&mut app, -1.0);
    assert_eq!(chosen(&app), 1, "let go and pushed again it is a key");
}

#[test]
fn another_systems_menu_gets_menu_keys_and_is_drawn() {
    let mut app = app();
    let row = |text: &str| MenuRow { text: text.into(), right: "$60".into(), greyed: false };
    *app.world_mut().resource_mut::<Menu>() =
        Menu { owner: "shop".into(), title: "Market".into(), rows: vec![row("First aid"), row("Vest")], chosen: 0, note: String::new() };
    app.world_mut().resource_mut::<Pressed>().focus = Focus::Menu;
    app.update();
    let Screen::Sheet(sheet) = screen(&app) else { panic!("no menu") };
    assert_eq!((sheet.cash.as_str(), sheet.rows.len()), ("$500", 2));
    press(&mut app, KeyCode::ArrowDown);
    assert_eq!(app.world().resource::<Pressed>().just, [Action::Down]);
    press(&mut app, KeyCode::Escape);
    let p = app.world().resource::<Pressed>();
    assert_eq!((p.just.clone(), p.focus), (vec![Action::Back], Focus::Menu), "its owner closes it, no pause menu");
}

#[test]
fn spoken_lines_keep_their_kind() {
    let mut app = app();
    let say = |app: &mut App, who: &str, kind| {
        app.world_mut().write_message(Say { who: who.into(), text: "Well, then.".into(), seconds: 2.0, kind });
        app.update();
    };
    say(&mut app, "Driver", Spoken::Street);
    say(&mut app, "Officer", Spoken::Warning);
    say(&mut app, "Ann", Spoken::Mission);
    let mut order = Vec::new();
    for _ in 0..120 {
        app.update();
        let Screen::Play(shown) = screen(&app) else { panic!("not playing") };
        if !shown.line.who.is_empty() && order.last() != Some(&shown.line.who) {
            order.push(shown.line.who.clone());
        }
    }
    assert_eq!(order, ["Driver", "Ann", "Officer"]);
}

#[test]
fn answers_show_at_once_and_after_loading() {
    let mut app = app();
    let shown = |app: &App| {
        let Screen::Play(shown) = screen(app) else { panic!("not playing") };
        shown.notice.text.clone()
    };
    app.world_mut().write_message(Notice { text: "+$1,000".into(), big: false, answer: false });
    app.update();
    assert_eq!(shown(&app), "+$1,000");
    app.world_mut().write_message(Notice { text: "Autosaved".into(), big: false, answer: false });
    app.world_mut().write_message(Notice { text: "Game saved".into(), big: false, answer: true });
    app.update();
    assert_eq!(shown(&app), "Game saved");
    app.world_mut().write_message(Restored);
    app.world_mut().write_message(Notice { text: "Loaded".into(), big: false, answer: true });
    app.update();
    assert_eq!(shown(&app), "Loaded");
}

#[test]
fn facts_show_and_only_changes_touch_the_picture() {
    let mut app = app();
    for _ in 0..3 {
        app.update();
    }
    let changed = |app: &mut App| {
        app.world_mut().resource_mut::<Hud>().canvas.dirty = None;
        let before = app.world().resource::<Assets<Image>>().iter().next().unwrap().1.data.clone();
        app.update();
        before != app.world().resource::<Assets<Image>>().iter().next().unwrap().1.data
    };
    assert!(!changed(&mut app), "nothing happened");
    app.world_mut().write_message(Notice { text: "Hello".into(), big: false, answer: false });
    app.world_mut().write_message(Setback { arrested: false });
    app.world_mut().resource_mut::<Wallet>().cash = 620;
    app.world_mut().resource_mut::<Wanted>().stars = 2;
    assert!(changed(&mut app));
    let Screen::Play(shown) = screen(&app) else { panic!("not playing") };
    assert_eq!((shown.notice.text.as_str(), shown.money.change.as_str(), shown.stars.lit), ("Hello", "+$120", 2));

    app.world_mut().write_message(Setback { arrested: true });
    app.update();
    assert!(matches!(screen(&app), Screen::Down { arrested: true, .. }));
    app.world_mut().resource_mut::<AtTitle>().0 = true;
    app.update();
    let Screen::Sheet(sheet) = screen(&app) else { panic!("no title") };
    assert_eq!(sheet.look, Look::Title);
    app.world_mut().write_message(Saving);
    app.update();
    assert!(app.world().resource::<SaveParts>().0.contains_key("hud"));
}

#[test]
fn others_may_set_the_marker() {
    let mut app = app();
    let at = Vec2::new(300.0, -80.0);
    app.world_mut().write_message(SetMarker(Some(at)));
    app.update();
    assert_eq!(app.world().resource::<Hud>().gps.marker, Some(at));
    app.world_mut().write_message(SetMarker(None));
    app.update();
    assert_eq!(app.world().resource::<Hud>().gps.marker, None);
}

/// Presses and lets go of a pad's button.
fn tap(app: &mut App, pad: Entity, button: GamepadButton) {
    app.world_mut().get_mut::<Gamepad>(pad).unwrap().digital_mut().press(button);
    app.update();
    let mut there = app.world_mut().get_mut::<Gamepad>(pad).unwrap();
    there.digital_mut().clear();
    there.digital_mut().release(button);
    app.update();
    app.world_mut().get_mut::<Gamepad>(pad).unwrap().digital_mut().clear();
}

#[test]
fn a_pad_alone_works_the_map() {
    let mut app = app();
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    let blip = |x: f32, icon| Blip { at: Vec3::new(x, 0.0, 0.0), icon, far: false };
    let blips = [("shop".to_owned(), blip(20.0, BlipIcon::Shop)), ("bus".to_owned(), blip(-20.0, BlipIcon::Bus))];
    app.insert_resource(Blips(blips.into_iter().collect()));
    let map = |app: &App| {
        let Screen::Map(map) = screen(app) else { panic!("no map") };
        (map.marks.iter().map(|m| m.icon).collect::<Vec<_>>(), map.focus, map.hint.clone())
    };
    tap(&mut app, pad, GamepadButton::Select);
    let (marks, focus, hint) = map(&app);
    assert_eq!((marks.len(), focus), (2, None));
    assert!(hint.starts_with("A: mark  Y: list"), "{hint}");
    tap(&mut app, pad, GamepadButton::North);
    tap(&mut app, pad, GamepadButton::South);
    assert_eq!((map(&app).0, map(&app).1), (vec![Icon::Bus], Some(0)), "shops are the first of the list");
    assert_eq!(app.world().resource::<Settings>().hidden, ["Shop"]);
    tap(&mut app, pad, GamepadButton::East);
    assert_eq!(map(&app).1, None, "back on the map");
    tap(&mut app, pad, GamepadButton::South);
    assert!(app.world().resource::<Hud>().gps.marker.is_some_and(|m| m.length() < 3.0), "marked under the cross");
    tap(&mut app, pad, GamepadButton::East);
    assert!(matches!(screen(&app), Screen::Play(_)));
    assert_eq!(app.world().resource::<Pressed>().focus, Focus::Game);
}

#[test]
fn a_stick_rests_in_its_dead_zone_and_a_lost_pad_pauses() {
    let mut app = app();
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    let push = |app: &mut App, y: f32| {
        app.world_mut().get_mut::<Gamepad>(pad).unwrap().analog_mut().set(GamepadInput::Axis(GamepadAxis::LeftStickY), y);
        app.update();
        app.world().resource::<Pressed>().step.y
    };
    assert_eq!(push(&mut app, 0.12), 0.0);
    let half = push(&mut app, 0.555);
    assert!((half - 0.5).abs() < 0.01, "{half}");
    assert_eq!(push(&mut app, 0.97), 1.0);
    app.world_mut().despawn(pad);
    app.update();
    let Screen::Sheet(sheet) = screen(&app) else { panic!("no pause menu") };
    assert!(sheet.title == "Paused" && sheet.note.contains("gamepad is gone"), "{sheet:?}");
    assert_eq!((app.world().resource::<Pressed>().focus, app.world().resource::<OnPad>().0), (Focus::Paused, false));
}

#[test]
fn in_the_air_the_keys_fly() {
    let mut app = app();
    let player = app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap();
    app.world_mut().entity_mut(player).insert(Seated { car: player, seat: 0 });
    app.world_mut().resource_mut::<Flight>().0 = Some(Instruments::default());
    press(&mut app, KeyCode::Space);
    press(&mut app, KeyCode::KeyE);
    let p = app.world().resource::<Pressed>();
    assert_eq!((p.fly, p.just.len(), p.is(Action::Jump)), (Vec2::ONE, 0, false));
    app.world_mut().resource_mut::<Flight>().0 = None;
    app.update();
    let p = app.world().resource::<Pressed>();
    assert!(p.fly == Vec2::ZERO && p.is(Action::Handbrake), "in a car the same key is the handbrake");
}

#[test]
fn notices_and_hints_name_the_players_keys() {
    let mut app = app();
    app.world_mut().write_message(Hint { id: "fair".into(), title: "The fair".into(), text: "{interact} buys a ride.".into() });
    app.world_mut().write_message(Notice { text: "{enter} gets you out".into(), big: false, answer: true });
    app.update();
    let Screen::Play(shown) = screen(&app) else { panic!("not playing") };
    assert_eq!(shown.notice.text, "F gets you out");
    for _ in 0..70 {
        app.update();
    }
    let Screen::Play(shown) = screen(&app) else { panic!("not playing") };
    assert_eq!((shown.tip.title.as_str(), shown.tip.text.as_str(), shown.tip.hint.as_str()), ("The fair", "E buys a ride.", "Bksp: hide"));
}
