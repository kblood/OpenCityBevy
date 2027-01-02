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
        .insert_resource(GameVersion("0.5.28".into()))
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
        .insert_resource(Wallet { cash: 500, ..default() })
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

/// Down and up again.
fn strike(app: &mut App, key: KeyCode) {
    press(app, key);
    change(app, |k| k.release(key));
}

#[test]
fn writing_keeps_game_keys_out_of_the_menu() {
    let mut app = app();
    app.world_mut().resource_mut::<Menu>().owner = "workshop".into();
    app.world_mut().resource_mut::<Writing>().owner = "workshop";
    app.world_mut().resource_mut::<Menu>().rows.push(MenuRow { text: "Letter 1".into(), right: "< W >".into(), greyed: false });
    app.world_mut().resource_mut::<Pressed>().focus = Focus::Menu;
    app.update();
    for code in [KeyCode::KeyW, KeyCode::KeyP, KeyCode::Space, KeyCode::Backspace] {
        app.world_mut().write_message(KeyboardInput {
            key_code: code,
            logical_key: bevy::input::keyboard::Key::Character("w".into()),
            state: bevy::input::ButtonState::Pressed,
            text: (code == KeyCode::KeyP).then(|| "p".into()),
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(code);
    }
    app.update();
    assert_eq!(app.world().resource::<Writing>().typed, "Wp \u{8}");
    assert!(app.world().resource::<Pressed>().just.is_empty());
    press(&mut app, KeyCode::ArrowRight);
    assert!(app.world().resource::<Pressed>().now(Action::Right));
    assert!(app.world().resource::<Writing>().typed.is_empty());
    change(&mut app, |k| k.release(KeyCode::ArrowRight));
    app.world_mut().resource_mut::<PointAt>().0 = Some("letter 1".into());
    app.world_mut().resource_mut::<ButtonInput<MouseButton>>().press(MouseButton::Left);
    app.update();
    assert_eq!(app.world().resource::<Pressed>().just, [Action::Left]);
}
fn screen(app: &App) -> &Screen {
    app.world().resource::<Hud>().screen.as_ref().unwrap()
}

#[test]
fn another_size_of_the_hud_is_another_picture() {
    let mut app = app();
    let first = app.world().resource::<HudPicture>().image.clone();
    app.update();
    assert_eq!(app.world().resource::<HudPicture>().image, first, "the same size keeps its picture");
    app.world_mut().resource_mut::<HudPicture>().size = UVec2::new(480, 270);
    app.update();
    let now = app.world().resource::<HudPicture>().image.clone();
    assert_ne!(now, first);
    let picture = app.world().resource::<Assets<Image>>().get(&now).unwrap();
    assert_eq!(picture.size(), UVec2::new(480, 270));
    assert!(picture.data.as_ref().unwrap().iter().any(|dot| *dot != 0), "it is drawn at once");
}

#[test]
fn on_a_slow_processor_the_small_map_rests_and_nothing_else_does() {
    let mut app = app();
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_micros(16_667)));
    // How often the map and the money change in a second of a car's drive.
    let mut drive = |seldom: bool| {
        app.insert_resource(MapSeldom(seldom));
        let (mut maps, mut sums, mut last) = (0, 0, (None, String::new()));
        for _ in 0..60 {
            let mut player = app.world_mut().query_filtered::<&mut Body, With<Player>>();
            player.single_mut(app.world_mut()).unwrap().at.x += 4.0;
            app.world_mut().resource_mut::<Wallet>().cash += 5;
            app.update();
            let Screen::Play(shown) = screen(&app) else { panic!("not in play") };
            let now = (shown.map.clone(), shown.money.cash.clone());
            (maps, sums) = (maps + u32::from(now.0 != last.0), sums + u32::from(now.1 != last.1));
            last = now;
        }
        (maps, sums)
    };
    let (always, seldom) = (drive(false), drive(true));
    assert_eq!((always.0, seldom.1), (60, always.1));
    assert!((20..=21).contains(&seldom.0), "{seldom:?}");
}

#[test]
fn a_renderer_of_its_own_gets_notes_and_no_picture() {
    let mut app = app();
    app.insert_resource(HudNotes { pause: 0.3, ..Default::default() });
    app.world_mut().resource_mut::<HudPicture>().size = UVec2::new(480, 270);
    app.world_mut().resource_mut::<Hud>().screen = None;
    app.update();
    let taken = |app: &mut App| std::mem::take(&mut app.world_mut().resource_mut::<HudNotes>().orders);
    let first = taken(&mut app);
    assert!(first.iter().any(|o| matches!(o, Order::Text { .. })) && first.iter().any(|o| matches!(o, Order::Plan { .. })));
    let picture = app.world().resource::<HudPicture>().image.clone();
    assert_eq!(app.world().resource::<Assets<Image>>().get(&picture).unwrap().size(), UVec2::ONE);
    assert!(app.world().resource::<Hud>().canvas.dots.is_empty());

    // What is shown in play waits for the pause to be over, a menu does not.
    app.world_mut().resource_mut::<Wallet>().cash = 900;
    app.update();
    assert!(taken(&mut app).is_empty());
    for _ in 0..8 {
        app.update();
    }
    assert!(!taken(&mut app).is_empty());
    press(&mut app, KeyCode::KeyP);
    assert!(!taken(&mut app).is_empty());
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
fn save_game_leaves_the_screen_to_the_choice_of_slots() {
    let mut app = app();
    press(&mut app, KeyCode::KeyP);
    change(&mut app, |k| k.release(KeyCode::KeyP));
    let Screen::Sheet(sheet) = screen(&app) else { panic!("no pause menu") };
    let save = sheet.rows.iter().position(|r| r.text == "Save game").unwrap();
    app.world_mut().resource_mut::<Hud>().pages.point(save, None);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.world().resource::<Messages<SaveRequest>>().len(), 1);
    assert_eq!(app.world().resource::<Pressed>().focus, Focus::Paused, "the economy opens the choice only in a pause");

    // What the economy does in the same frame.
    let menu = Menu { owner: "economy".into(), title: "Save game".into(), rows: vec![MenuRow::default()], ..Default::default() };
    *app.world_mut().resource_mut::<Menu>() = menu;
    app.update();
    let Screen::Sheet(sheet) = screen(&app) else { panic!("no choice") };
    assert_eq!((sheet.title.as_str(), app.world().resource::<Pressed>().just.len()), ("Save game", 0), "Enter is still held");
    change(&mut app, |k| k.release(KeyCode::Enter));
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.world().resource::<Pressed>().just, [Action::Accept]);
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
    *app.world_mut().resource_mut::<Menu>() = Menu {
        owner: "shop".into(),
        title: "Market".into(),
        rows: vec![row("First aid"), row("Vest")],
        chosen: 0,
        note: String::new(),
        beside: false,
    };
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
fn the_key_of_the_phone_puts_it_away_and_does_nothing_in_a_shop() {
    let mut app = app();
    let row = MenuRow { text: "Contacts".into(), right: "".into(), greyed: false };
    for (owner, does) in [("phone", Some(Action::Phone)), ("people", Some(Action::Back)), ("shop", None)] {
        app.insert_resource(Menu {
            owner: owner.into(),
            title: "".into(),
            rows: vec![row.clone()],
            chosen: 0,
            note: "".into(),
            beside: false,
        });
        app.world_mut().resource_mut::<Pressed>().focus = Focus::Menu;
        app.update();
        press(&mut app, KeyCode::KeyT);
        assert_eq!(app.world().resource::<Pressed>().just.first().copied(), does, "{owner}");
        change(&mut app, |k| k.release(KeyCode::KeyT));
        app.update();
    }
}

#[test]
fn a_menu_that_wants_an_answer_offers_no_way_back() {
    let hint = |owner: &str, side| {
        let menu = Menu { owner: owner.into(), ..Default::default() };
        their_sheet(&menu, None, &MenuPicture::default(), &Mirror::default(), &Bindings::default(), side).hint
    };
    assert_eq!((hint("shop", Side::Pad).as_str(), hint(Menu::MUST_CHOOSE, Side::Pad).as_str()), ("A: choose  B: back", "A: choose"));
    assert_eq!(
        (hint("shop", Side::Keys).as_str(), hint(Menu::MUST_CHOOSE, Side::Keys).as_str()),
        ("Enter: choose  Esc: back", "Enter: choose")
    );
}

#[test]
fn menus_of_others_name_the_keys_and_write_money_alike() {
    let row = |right: &str| MenuRow { text: "A bow".into(), right: right.into(), greyed: false };
    let menu = Menu {
        owner: "lodge".into(),
        rows: vec![row("$1150"), row("+$62"), row("On your map")],
        note: "Call it off? {accept}: yes  {cancel}: no. It cost $20500.".into(),
        ..Default::default()
    };
    let sheet = |side| their_sheet(&menu, None, &MenuPicture::default(), &Mirror::default(), &Bindings::default(), side);
    assert_eq!(sheet(Side::Keys).note, "Call it off? Enter: yes  Esc: no. It cost $20,500.");
    assert!(sheet(Side::Pad).note.starts_with("Call it off? A: yes  B: no."));
    assert_eq!(sheet(Side::Pad).rows.iter().map(|r| r.right.clone()).collect::<Vec<_>>(), ["$1,150", "+$62", "On your map"]);
    for (from, to) in [("$1,150 and $999", "$1,150 and $999"), ("$1234567", "$1,234,567"), ("9000 m, $1.62", "9000 m, $1.62"), ("$", "$")] {
        assert_eq!(commas(from), to);
    }
}

#[test]
fn spoken_lines_keep_their_kind() {
    let mut app = app();
    let say = |app: &mut App, who: &str, kind| {
        app.world_mut().write_message(Say { who: who.into(), text: "Well, then.".into(), seconds: 1.5, kind });
        app.update();
    };
    say(&mut app, "Driver", Spoken::Street);
    say(&mut app, "Officer", Spoken::Warning);
    say(&mut app, "Guard", Spoken::Force);
    say(&mut app, "Ann", Spoken::Mission);
    let mut order = Vec::new();
    for _ in 0..120 {
        app.update();
        let Screen::Play(shown) = screen(&app) else { panic!("not playing") };
        if !shown.line.who.is_empty() && order.last() != Some(&shown.line.who) {
            order.push(shown.line.who.clone());
        }
    }
    assert_eq!(order, ["Driver", "Ann", "Guard", "Officer"]);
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
    app.world_mut().resource_mut::<LooksOut>().0 = true;
    assert!(changed(&mut app));
    let Screen::Play(shown) = screen(&app) else { panic!("not playing") };
    assert!(shown.dials);
    assert_eq!((shown.notice.text.as_str(), shown.money.change.as_str(), shown.stars.lit), ("Hello", "+$120", 2));

    app.world_mut().write_message(Setback { arrested: true });
    app.update();
    assert!(matches!(screen(&app), Screen::Down { arrested: true, .. }));
    app.world_mut().resource_mut::<AtTitle>().0 = true;
    app.update();
    let Screen::Sheet(sheet) = screen(&app) else { panic!("no title") };
    assert_eq!((sheet.look, sheet.corner.as_str()), (Look::Title, "0.5.28"));
    app.world_mut().write_message(Saving);
    app.update();
    assert!(app.world().resource::<SaveParts>().0.contains_key("hud"));
}

#[test]
fn held_keys_go_on_while_the_game_stands_still() {
    let mut app = app();
    // The made-up city is empty, and the map does not leave the land.
    use crate::city_map::{Chart, Ground, Patch};
    let land = Patch::new(Ground::Country, Vec2::splat(-1000.0), Vec2::splat(1000.0));
    app.insert_resource(Chart { patches: vec![land], ..Default::default() });
    press(&mut app, KeyCode::KeyP);
    change(&mut app, |k| k.release(KeyCode::KeyP));
    // As the core does in every pause.
    app.world_mut().resource_mut::<Time<Virtual>>().pause();
    let hold = |app: &mut App, key| {
        press(app, key);
        (0..13).for_each(|_| app.update());
        change(app, |k| k.release(key));
    };
    hold(&mut app, KeyCode::ArrowDown);
    let Screen::Sheet(sheet) = screen(&app) else { panic!("no pause menu") };
    assert!(sheet.chosen > 2, "row {}", sheet.chosen);

    app.world_mut().resource_mut::<Hud>().pages.show(Page::Map);
    let middle = |app: &App| app.world().resource::<Hud>().pages.map.centre;
    let before = middle(&app);
    hold(&mut app, KeyCode::ArrowRight);
    assert!(middle(&app).distance(before) > 10.0, "{before} to {}", middle(&app));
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
    for (button, hidden) in
        [(GamepadButton::DPadLeft, 1), (GamepadButton::DPadRight, 0), (GamepadButton::DPadRight, 0), (GamepadButton::DPadLeft, 1)]
    {
        tap(&mut app, pad, button);
        assert_eq!(app.world().resource::<Settings>().hidden.len(), hidden, "left hides, right shows: {button:?}");
    }
    tap(&mut app, pad, GamepadButton::East);
    assert_eq!(map(&app).1, None, "back on the map");
    tap(&mut app, pad, GamepadButton::South);
    assert!(app.world().resource::<Hud>().gps.marker.is_some_and(|m| m.length() < 3.0), "marked under the cross");
    tap(&mut app, pad, GamepadButton::East);
    assert!(matches!(screen(&app), Screen::Play(_)));
    assert_eq!(app.world().resource::<Pressed>().focus, Focus::Game);
}

#[test]
fn the_list_leads_from_one_mark_of_a_kind_to_the_next() {
    let mut app = app();
    let blip = |x: f32, icon| Blip { at: Vec3::new(x, 0.0, 0.0), icon, far: false };
    let blips = [
        ("economy/market", blip(4.0, BlipIcon::Shop)),
        ("economy/car/7", blip(-9.0, BlipIcon::Car)),
        ("water.boat", blip(8.0, BlipIcon::Car)),
        ("economy/armory", blip(-3.0, BlipIcon::Shop)),
    ];
    app.insert_resource(Blips(blips.map(|(key, blip)| (key.to_owned(), blip)).into_iter().collect()));
    let names = [("economy/market", "Corner Market"), ("water.boat", "Your boat")].map(|(key, name)| (key.to_owned(), name.to_owned()));
    app.insert_resource(MapNames(names.into_iter().collect()));
    // The made-up city is small, and the map keeps to it.
    app.world_mut().resource_mut::<Hud>().city.reach = (Vec2::splat(-50.0), Vec2::splat(50.0));
    let looks = |app: &App| {
        let Screen::Map(map) = screen(app) else { panic!("no map") };
        (map.view.centre.x.round() as i32, map.status.split("  -  ").next().unwrap_or_default().to_owned())
    };
    strike(&mut app, KeyCode::KeyM);
    strike(&mut app, KeyCode::Period);
    assert_eq!(looks(&app), (-3, "Shop".to_owned()), "the nearest of all, and nobody has named it");
    strike(&mut app, KeyCode::Period);
    assert_eq!(looks(&app), (4, "Corner Market".to_owned()));
    // The second row of the list is that of the cars.
    strike(&mut app, KeyCode::Tab);
    strike(&mut app, KeyCode::ArrowDown);
    for expected in [(8, "Your boat"), (-9, "Your car"), (8, "Your boat")] {
        strike(&mut app, KeyCode::Period);
        assert_eq!(looks(&app), (expected.0, expected.1.to_owned()));
    }
    strike(&mut app, KeyCode::Comma);
    assert_eq!(looks(&app).0, -9);
    // Escape leaves the list first and then the map.
    strike(&mut app, KeyCode::Escape);
    assert!(matches!(screen(&app), Screen::Map(map) if map.focus.is_none()));
    strike(&mut app, KeyCode::Escape);
    assert!(matches!(screen(&app), Screen::Play(_)));
}

#[test]
fn the_keys_under_the_map_have_room_on_the_smallest_picture() {
    let mut app = app();
    app.world_mut().resource_mut::<HudPicture>().size = UVec2::new(320, 180);
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    let hint = |app: &App| {
        let Screen::Map(map) = screen(app) else { panic!("no map") };
        assert!(crate::canvas::width(&map.hint) <= 320 - 8, "{}", map.hint);
        map.hint.clone()
    };
    strike(&mut app, KeyCode::KeyM);
    assert!(hint(&app).ends_with("Esc: back") && hint(&app).contains(": next"));
    strike(&mut app, KeyCode::Tab);
    assert!(hint(&app).contains(": next"));
    tap(&mut app, pad, GamepadButton::East);
    assert!(hint(&app).ends_with("B: back"));
    tap(&mut app, pad, GamepadButton::North);
    assert!(hint(&app).contains("RB: next"));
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
    // Also when it goes in the middle of a sequence.
    let film = |on: bool| Film { on, ..Default::default() };
    app.insert_resource(film(true));
    app.update();
    app.world_mut().despawn(pad);
    app.update();
    assert!(app.world().resource::<FilmKeys>().paused);
    app.insert_resource(film(false));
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
    press(&mut app, KeyCode::KeyR);
    assert_eq!(app.world().resource::<Pressed>().just, [Action::Interact], "a talk can be skipped up there too");
    app.world_mut().resource_mut::<Flight>().0 = None;
    app.update();
    let p = app.world().resource::<Pressed>();
    assert!(p.fly == Vec2::ZERO && p.is(Action::Handbrake), "in a car the same key is the handbrake");
}

#[test]
fn a_trigger_held_since_the_map_gives_no_gas() {
    let mut app = app();
    let player = app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap();
    app.world_mut().entity_mut(player).insert(Seated { car: player, seat: 0 });
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    let pull = |app: &mut App, depth: f32| {
        let trigger = GamepadButton::RightTrigger2;
        let mut there = app.world_mut().get_mut::<Gamepad>(pad).unwrap();
        there.analog_mut().set(GamepadInput::Button(trigger), depth);
        if depth > 0.7 {
            there.digital_mut().press(trigger)
        } else {
            there.digital_mut().release(trigger)
        }
        app.update();
        app.world_mut().get_mut::<Gamepad>(pad).unwrap().digital_mut().clear();
        app.world().resource::<Pressed>().step.y
    };
    assert_eq!(pull(&mut app, 0.4), 0.4, "a light touch counts");
    pull(&mut app, 0.0);
    tap(&mut app, pad, GamepadButton::Select);
    pull(&mut app, 0.9);
    tap(&mut app, pad, GamepadButton::East);
    assert!(matches!(screen(&app), Screen::Play(_)));
    assert_eq!(pull(&mut app, 0.9), 0.0, "it was for the map");
    pull(&mut app, 0.0);
    assert_eq!(pull(&mut app, 0.9), 0.9);
    // Together with another button it is something else.
    pull(&mut app, 0.0);
    app.world_mut().resource_mut::<Bindings>().set("horn", Side::Pad, Chord::parse("Pad.LB+Pad.RT").unwrap());
    app.world_mut().get_mut::<Gamepad>(pad).unwrap().digital_mut().press(GamepadButton::LeftTrigger);
    assert_eq!(pull(&mut app, 0.9), 0.0);
    assert!(app.world().resource::<Pressed>().now(Action::Horn));
}

/// Holds these buttons of a pad down from now on, and lets go of the others.
fn hold(app: &mut App, pad: Entity, buttons: &[GamepadButton]) {
    let mut there = app.world_mut().get_mut::<Gamepad>(pad).unwrap();
    let old: Vec<_> = there.digital().get_pressed().copied().filter(|b| !buttons.contains(b)).collect();
    there.digital_mut().clear();
    old.into_iter().for_each(|b| there.digital_mut().release(b));
    buttons.iter().for_each(|b| there.digital_mut().press(*b));
    app.update();
}

/// The stick at once, as far as it goes.
fn lean(app: &mut App, pad: Entity, axes: [GamepadAxis; 2], to: Vec2) {
    let mut there = app.world_mut().get_mut::<Gamepad>(pad).unwrap();
    there.analog_mut().set(GamepadInput::Axis(axes[0]), to.x);
    there.analog_mut().set(GamepadInput::Axis(axes[1]), to.y);
    app.update();
}
const LEFT: [GamepadAxis; 2] = [GamepadAxis::LeftStickX, GamepadAxis::LeftStickY];

#[test]
fn a_bicycle_and_a_horse_go_by_the_stick() {
    let mut app = app();
    let player = app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap();
    let bicycle = app.world_mut().spawn(Vehicle { model: "tallow_city".into(), ..Default::default() }).id();
    let horse = app.world_mut().spawn((Vehicle::default(), OffRoad::Horse)).id();
    let car = app.world_mut().spawn(Vehicle::default()).id();
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    for (seat, goes) in [(bicycle, Vec2::ONE), (horse, Vec2::ONE), (car, Vec2::new(0.707, 0.0))] {
        app.world_mut().entity_mut(player).insert(Seated { car: seat, seat: 0 });
        lean(&mut app, pad, LEFT, Vec2::splat(0.8));
        let step = app.world().resource::<Pressed>().step;
        assert!(step.distance(goes) < 0.01, "{step}: a car only steers with it, and has its pedals under the triggers");
        lean(&mut app, pad, LEFT, Vec2::ZERO);
    }
    app.world_mut().entity_mut(player).insert(Seated { car: bicycle, seat: 0 });
    hold(&mut app, pad, &[GamepadButton::LeftTrigger, GamepadButton::RightTrigger2]);
    let p = app.world().resource::<Pressed>();
    assert!(p.is(Action::Run) && p.now(Action::Fire) && !p.is(Action::Aim) && p.step == Vec2::ZERO, "{p:?}");
}

#[test]
fn the_page_that_is_open_is_told() {
    let mut app = app();
    let now = |app: &App| app.world().resource::<PageNow>().clone();
    assert_eq!(now(&app), PageNow::default(), "in play there is none");
    strike(&mut app, KeyCode::KeyP);
    strike(&mut app, KeyCode::ArrowDown);
    let page = now(&app);
    assert_eq!((page.title.as_str(), page.rows[page.chosen].0.as_str()), ("Paused", "Map"));
    strike(&mut app, KeyCode::Enter);
    assert_eq!((now(&app).title.as_str(), now(&app).rows.len()), ("Map", 0));
    strike(&mut app, KeyCode::Tab);
    let page = now(&app);
    assert_eq!(page.rows[page.chosen], ("Marker".to_owned(), "shown".to_owned()), "the only kind there is");
    strike(&mut app, KeyCode::KeyM);
    strike(&mut app, KeyCode::Escape);
    app.update();
    assert_eq!(now(&app), PageNow::default());
    // Somebody else's menu is in the contract already.
    *app.world_mut().resource_mut::<Menu>() = Menu { owner: "shop".into(), title: "Guns".into(), ..Default::default() };
    app.update();
    assert!(matches!(screen(&app), Screen::Sheet(_)) && now(&app).title.is_empty());
}

#[test]
fn the_tip_that_is_shown_is_told_and_ends_aboard() {
    let mut app = app();
    app.world_mut().resource_mut::<Hud>().tips = Tips::from_json(&serde_json::json!(["controls", "map"]));
    app.world_mut().resource_mut::<Swims>().0 = true;
    for _ in 0..80 {
        app.update();
    }
    let now = |app: &App| app.world().resource::<PageNow>().clone();
    assert_eq!(now(&app), PageNow { tip: "Swimming".into(), ..Default::default() }, "no page is open");
    // Under a page it is not on the screen.
    strike(&mut app, KeyCode::KeyP);
    assert_eq!((now(&app).title.as_str(), now(&app).tip.as_str()), ("Paused", ""));
    strike(&mut app, KeyCode::KeyP);
    app.update();
    assert_eq!(now(&app).tip, "Swimming");
    // Long before its nine seconds are over.
    app.world_mut().resource_mut::<Swims>().0 = false;
    app.update();
    assert_eq!(now(&app), PageNow::default());
}

#[test]
fn a_script_that_ends_the_title_gets_the_game() {
    let mut app = app();
    app.world_mut().resource_mut::<AtTitle>().0 = true;
    app.update();
    assert_eq!(app.world().resource::<PageNow>().title, "Title");
    app.world_mut().resource_mut::<AtTitle>().0 = false;
    app.update();
    app.update();
    assert!(matches!(screen(&app), Screen::Play(_)) && app.world().resource::<PageNow>().title.is_empty());
    strike(&mut app, KeyCode::KeyP);
    assert_eq!(app.world().resource::<PageNow>().title, "Paused");
}

#[test]
fn a_touch_of_the_pad_does_not_end_a_flight() {
    let mut app = app();
    let player = app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap();
    let craft = app.world_mut().spawn(Vehicle::default()).id();
    app.world_mut().entity_mut(player).insert(Seated { car: craft, seat: 0 });
    app.world_mut().resource_mut::<Flight>().0 = Some(Instruments::default());
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    app.update();
    // In which of so many frames of 50 ms it goes down to the street, the button being held all the time.
    let downs = |app: &mut App, frames: usize| -> Vec<usize> {
        let mut at = Vec::new();
        for frame in 0..frames {
            hold(app, pad, &[GamepadButton::DPadDown]);
            if app.world().resource::<Pressed>().now(Action::Unstick) {
                at.push(frame);
            }
        }
        hold(app, pad, &[]);
        assert!(!app.world().resource::<Pressed>().now(Action::Unstick), "not on letting go");
        at
    };
    assert!(downs(&mut app, 6).is_empty(), "0.3 s");
    assert!(downs(&mut app, 6).is_empty(), "two touches do not add up");
    let long = downs(&mut app, 30);
    assert!(long.len() == 1 && (9..=10).contains(&long[0]), "once, after half a second: {long:?}");
    // The key needs no holding.
    press(&mut app, KeyCode::KeyU);
    assert!(app.world().resource::<Pressed>().now(Action::Unstick));
}

#[test]
fn the_shoulder_button_dives_and_only_in_the_water() {
    let mut app = app();
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    hold(&mut app, pad, &[GamepadButton::RightTrigger]);
    let p = app.world().resource::<Pressed>();
    assert!(p.is(Action::Block) && !p.is(Action::Crouch));
    app.world_mut().resource_mut::<Swims>().0 = true;
    hold(&mut app, pad, &[GamepadButton::RightTrigger]);
    let p = app.world().resource::<Pressed>();
    assert!(p.is(Action::Crouch) && !p.is(Action::Block));
}

#[test]
fn gas_held_on_getting_out_is_no_shot() {
    let mut app = app();
    let player = app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap();
    let car = app.world_mut().spawn(Vehicle::default()).id();
    app.world_mut().entity_mut(player).insert(Seated { car, seat: 0 });
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    hold(&mut app, pad, &[GamepadButton::RightTrigger2]);
    assert_eq!(app.world().resource::<Pressed>().step, Vec2::Y);
    app.world_mut().entity_mut(player).remove::<Seated>();
    for _ in 0..3 {
        hold(&mut app, pad, &[GamepadButton::RightTrigger2]);
        assert!(!app.world().resource::<Pressed>().is(Action::Fire));
    }
    hold(&mut app, pad, &[]);
    hold(&mut app, pad, &[GamepadButton::RightTrigger2]);
    assert!(app.world().resource::<Pressed>().now(Action::Fire), "let go and pulled again it is one");
}

#[test]
fn a_script_leans_the_stick_as_far_as_the_view_shall_turn() {
    let mut app = app();
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    let settings = app.world().resource::<Settings>().clone();
    for turn in [Vec2::new(0.05, -0.03), Vec2::new(-0.01, 0.0), Vec2::ZERO] {
        lean(&mut app, pad, [GamepadAxis::RightStickX, GamepadAxis::RightStickY], lean_for(turn, &settings, 0.05));
        let look = app.world().resource::<Pressed>().look;
        assert!(look.distance(turn) < 1e-4, "{look} for {turn}");
    }
    assert!(lean_for(Vec2::splat(9.0), &settings, 0.05).length() <= RIM + 1e-4, "no further than it goes");
}

#[test]
fn a_pad_alone_changes_a_button_and_it_is_kept() {
    let mut app = app();
    let path = std::env::temp_dir().join(format!("oc-hud-pad-{}", std::process::id())).join("settings.json");
    app.insert_resource(SettingsFile(Some(path.clone())));
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    tap(&mut app, pad, GamepadButton::Start);
    app.world_mut().resource_mut::<Hud>().pages.show(Page::Controls);
    app.update();
    let sheet = |app: &App| {
        let Screen::Sheet(sheet) = screen(app) else { panic!("no page") };
        (sheet.rows[sheet.chosen].text.clone(), sheet.rows[sheet.chosen].third.clone(), sheet.note.clone())
    };
    // A page down and one row more.
    tap(&mut app, pad, GamepadButton::RightTrigger);
    tap(&mut app, pad, GamepadButton::DPadDown);
    assert_eq!((sheet(&app).0.as_str(), sheet(&app).1.as_str()), ("Get in or out", "Y"));
    tap(&mut app, pad, GamepadButton::South);
    assert_eq!(sheet(&app).1, "press...");
    tap(&mut app, pad, GamepadButton::RightTrigger);
    let (_, button, note) = sheet(&app);
    assert_eq!(button, "! RB");
    assert!(note.starts_with("Also used for: ") && note.contains("Block") && note.contains("Dive"), "{note}");
    tap(&mut app, pad, GamepadButton::East);
    tap(&mut app, pad, GamepadButton::East);
    hold(&mut app, pad, &[GamepadButton::RightTrigger]);
    assert!(app.world().resource::<Pressed>().now(Action::EnterCar));
    let (_, kept, problems) = settings::read(&path);
    _ = std::fs::remove_dir_all(path.parent().unwrap());
    assert_eq!((kept.label("enter", Side::Pad), problems.len()), ("RB".into(), 0), "{problems:?}");
}

#[test]
fn only_the_last_station_is_told() {
    let mut app = app();
    let mut told = Vec::new();
    for station in ["Harbour", "Hill", "Night"] {
        *app.world_mut().resource_mut::<OnAir>() = OnAir { station: station.into(), title: "Song".into() };
        app.update();
    }
    for _ in 0..80 {
        let Screen::Play(shown) = screen(&app) else { panic!("not playing") };
        if !shown.notice.text.is_empty() && told.last() != Some(&shown.notice.text) {
            told.push(shown.notice.text.clone());
        }
        app.update();
    }
    assert_eq!(told, ["Night - Song"]);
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

#[test]
fn photo_mode_takes_the_keys_until_it_is_left() {
    let mut app = app();
    app.world_mut().write_message(Say { who: "Ann".into(), text: "Well, then.".into(), seconds: 60.0, kind: Spoken::Mission });
    app.world_mut().resource_mut::<Hud>().feed.notice("Hello", false);
    for key in [KeyCode::KeyP, KeyCode::ArrowDown, KeyCode::ArrowDown] {
        press(&mut app, key);
        change(&mut app, |k| k.release(key));
    }
    let photo = |app: &App| *app.world().resource::<PhotoMode>();
    press(&mut app, KeyCode::Enter);
    assert!(photo(&app).on && !photo(&app).shoot, "the press that chose it takes no picture");
    assert_eq!(app.world().resource::<Pressed>().focus, Focus::Paused);
    assert!(matches!(screen(&app), Screen::Nothing));
    change(&mut app, |k| k.release(KeyCode::Enter));
    app.world_mut().resource_mut::<Finder>().0 = Some(Framed { title: "Photo mode".into(), ..Default::default() });
    press(&mut app, KeyCode::KeyD);
    assert_eq!((photo(&app).go, photo(&app).shoot), (Vec2::X, false));
    let Screen::Finder(shown) = screen(&app) else { panic!("no list") };
    assert!(shown.line.text.is_empty() && shown.notice.text.is_empty(), "nothing said stands before the list");
    press(&mut app, KeyCode::ArrowRight);
    assert_eq!((photo(&app).tap, photo(&app).held), (1, 1));
    press(&mut app, KeyCode::Space);
    assert_eq!((photo(&app).tap, photo(&app).held, photo(&app).shoot), (0, 1, true));
    app.update();
    assert!(!photo(&app).shoot, "one picture for one press");
    // Also while the player is taken away: the dark would hide the keys and the picture.
    app.insert_resource(Curtain { dark: 0.8, arrested: true });
    app.update();
    assert!(matches!(screen(&app), Screen::Finder(_)));
    press(&mut app, KeyCode::Escape);
    assert_eq!(photo(&app), PhotoMode::default());
    let Screen::Sheet(sheet) = screen(&app) else { panic!("no pause menu") };
    assert_eq!((sheet.title.as_str(), sheet.rows[sheet.chosen].text.as_str()), ("Paused", "Photo mode"));
}

#[test]
fn the_ring_is_not_upside_down_when_the_look_is() {
    let mut app = app();
    app.world_mut().resource_mut::<Settings>().invert = true;
    app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::new(0.0, -20.0);
    let look = |app: &mut App| {
        app.update();
        app.world().resource::<Pressed>().look.y
    };
    assert!(look(&mut app) < 0.0, "the mouse goes up and the view down");
    app.world_mut().resource_mut::<Hud>().one.open = true;
    app.update();
    assert!(app.world().resource::<Hud>().one_look.y > 0.0, "the ring points where the mouse goes");
    app.world_mut().resource_mut::<Hud>().one.open = false;
    assert!(look(&mut app) < 0.0);
}

#[test]
fn the_breath_has_its_tip_until_it_is_held() {
    let mut app = app();
    app.world_mut().resource_mut::<Hud>().tips = Tips::from_json(&serde_json::json!(["controls", "weapons", "map"]));
    app.world_mut().resource_mut::<Scope>().0 = true;
    for _ in 0..80 {
        app.update();
    }
    let tip = |app: &App| if let Screen::Play(p) = screen(app) { (p.tip.title.clone(), p.aim.scope) } else { panic!("not playing") };
    assert_eq!(tip(&app), ("Sight".into(), true));
    app.world_mut().resource_mut::<Bars>().0.insert("breath", Bar { text: "BREATH".into(), fill: 0.8, good: true });
    app.world_mut().resource_mut::<Veil>().0 = 0.6;
    app.update();
    assert_eq!(tip(&app).0, "");
    assert!(matches!(screen(&app), Screen::Play(p) if p.veil == 3 && p.bar.is_some()));
}

#[test]
fn a_sequence_has_the_screen_and_the_keys_until_it_is_over() {
    let mut app = app();
    let focus = |app: &App| app.world().resource::<Pressed>().focus;
    let keys = |app: &App| *app.world().resource::<FilmKeys>();
    let film = Film { on: true, line: "Remy: None?".into(), hint: true, bars: 1.0, ..Default::default() };
    app.insert_resource(film.clone());
    press(&mut app, KeyCode::Space);
    assert_eq!((focus(&app), keys(&app)), (Focus::Paused, FilmKeys { skip: true, paused: false }));
    let Screen::Film(shown) = screen(&app) else { panic!("no film: {:?}", screen(&app)) };
    assert_eq!((shown.line.who.as_str(), shown.hint.as_str(), shown.bars), ("Remy", "Hold Space to skip", 16));

    // The pause menu lies over it, and nothing moves on when it shuts.
    press(&mut app, KeyCode::Escape);
    change(&mut app, |k| k.release(KeyCode::Escape));
    assert_eq!((focus(&app), keys(&app)), (Focus::Paused, FilmKeys { skip: false, paused: true }));
    assert!(matches!(screen(&app), Screen::Sheet(_)));
    press(&mut app, KeyCode::Escape);
    assert_eq!(focus(&app), Focus::Paused, "the film goes on, not the game");
    change(&mut app, |k| k.release(KeyCode::Escape));
    assert!(!keys(&app).paused);

    // The key that skipped it does not jump in the game.
    app.insert_resource(Film::default());
    app.update();
    let pressed = app.world().resource::<Pressed>();
    assert_eq!((pressed.focus, pressed.is(Action::Jump)), (Focus::Game, false));
    assert!(matches!(screen(&app), Screen::Play(_)));

    // Whoever walks on already while it ends does walk on.
    change(&mut app, |k| k.release(KeyCode::Space));
    app.insert_resource(film.clone());
    press(&mut app, KeyCode::KeyW);
    press(&mut app, KeyCode::KeyV);
    app.insert_resource(Film::default());
    app.update();
    let pressed = app.world().resource::<Pressed>();
    assert!(pressed.step.y > 0.9 && !pressed.is(Action::Melee), "{pressed:?}");
    change(&mut app, |k| {
        k.release(KeyCode::KeyW);
        k.release(KeyCode::KeyV);
    });

    app.insert_resource(Film { runs: true, black: 1.0, ..film });
    app.update();
    assert_eq!(focus(&app), Focus::Menu, "the game goes on behind the black");
    app.insert_resource(Film::default());
    app.update();
    assert_eq!(focus(&app), Focus::Game);
}

#[test]
fn a_sequence_plays_over_the_title_page_and_without_subtitles() {
    let mut app = app();
    app.world_mut().resource_mut::<AtTitle>().0 = true;
    app.update();
    app.world_mut().resource_mut::<Settings>().subtitles = false;
    app.insert_resource(Film { on: true, line: "Tess: Coffee!".into(), ..Default::default() });
    press(&mut app, KeyCode::Escape);
    let Screen::Film(shown) = screen(&app) else { panic!("no film") };
    assert_eq!(shown.line, LineShown::default());
    assert!(!app.world().resource::<FilmKeys>().paused, "there is no pause menu before a game");
    app.insert_resource(Film::default());
    app.update();
    assert!(matches!(screen(&app), Screen::Sheet(s) if s.look == Look::Title));
}

/// Presses one button, reads what the frame says, and lets it go again.
fn push_pad(app: &mut App, pad: Entity, button: GamepadButton) -> Pressed {
    app.world_mut().get_mut::<Gamepad>(pad).unwrap().digital_mut().press(button);
    app.update();
    let said = app.world().resource::<Pressed>().clone();
    let mut there = app.world_mut().get_mut::<Gamepad>(pad).unwrap();
    there.digital_mut().clear();
    there.digital_mut().release(button);
    app.update();
    said
}

/// Presses and lets go, and reads the frame of the letting go: a button that may be held for a chord (X, the shoulders, LT) is
/// only said on its release.
fn tap_read_at_release(app: &mut App, pad: Entity, button: GamepadButton) -> Pressed {
    app.world_mut().get_mut::<Gamepad>(pad).unwrap().digital_mut().press(button);
    app.update();
    let mut there = app.world_mut().get_mut::<Gamepad>(pad).unwrap();
    there.digital_mut().clear();
    there.digital_mut().release(button);
    app.update();
    let said = app.world().resource::<Pressed>().clone();
    app.world_mut().get_mut::<Gamepad>(pad).unwrap().digital_mut().clear();
    said
}

#[test]
fn a_pad_alone_plays_darts_pool_tables_and_fishing() {
    let mut app = app();
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    // On foot: the trigger throws, the left trigger steadies the aim, X lets a fish go or reloads, and B leaves.
    for _ in 0..3 {
        let p = push_pad(&mut app, pad, GamepadButton::RightTrigger2);
        assert!(p.now(Action::Fire), "each dart is one press of the trigger: {p:?}");
    }
    hold(&mut app, pad, &[GamepadButton::LeftTrigger2]);
    assert!(app.world().resource::<Pressed>().is(Action::Aim), "the steady hold");
    hold(&mut app, pad, &[]);
    assert!(tap_read_at_release(&mut app, pad, GamepadButton::West).now(Action::Reload), "the fish goes with X");
    assert!(push_pad(&mut app, pad, GamepadButton::East).now(Action::Interact), "B leaves the game");
}

#[test]
fn a_pad_alone_opens_the_phone_pauses_and_moves_the_menus() {
    let mut app = app();
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    assert!(push_pad(&mut app, pad, GamepadButton::DPadUp).now(Action::Phone), "the phone is up on the cross");
    push_pad(&mut app, pad, GamepadButton::Start);
    assert!(matches!(screen(&app), Screen::Sheet(s) if s.title == "Paused"));
    // A page takes its own presses: the game hears none of them while it is open.
    let chosen = |app: &App| {
        let page = app.world().resource::<PageNow>().clone();
        page.rows[page.chosen].0.clone()
    };
    let first = chosen(&app);
    let said = push_pad(&mut app, pad, GamepadButton::DPadDown);
    assert!(said.focus == Focus::Paused && said.just.is_empty(), "{said:?}");
    assert_ne!(chosen(&app), first, "the cross moves down the list");
    push_pad(&mut app, pad, GamepadButton::East);
    assert!(matches!(screen(&app), Screen::Play(_)), "B goes back to the game");
}

#[test]
fn a_pad_alone_drives_a_boat_and_flies_an_aircraft() {
    let mut app = app();
    let player = app.world_mut().query_filtered::<Entity, With<Player>>().single(app.world()).unwrap();
    let boat = app.world_mut().spawn(Vehicle::default()).id();
    app.world_mut().entity_mut(player).insert(Seated { car: boat, seat: 0 });
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    hold(&mut app, pad, &[GamepadButton::RightTrigger2]);
    assert_eq!(app.world().resource::<Pressed>().step.y, 1.0, "the throttle is the right trigger");
    hold(&mut app, pad, &[GamepadButton::LeftTrigger2]);
    assert_eq!(app.world().resource::<Pressed>().step.y, -1.0, "the brake is the left trigger");
    assert!(push_pad(&mut app, pad, GamepadButton::South).now(Action::Handbrake));
    assert!(push_pad(&mut app, pad, GamepadButton::LeftThumb).now(Action::Horn));
    // The same player in the air: the triggers climb and descend, the shoulders turn.
    app.world_mut().resource_mut::<Flight>().0 = Some(Instruments::default());
    hold(&mut app, pad, &[GamepadButton::RightTrigger2]);
    assert_eq!(app.world().resource::<Pressed>().fly.y, 1.0, "up");
    hold(&mut app, pad, &[GamepadButton::LeftTrigger2]);
    assert_eq!(app.world().resource::<Pressed>().fly.y, -1.0, "down");
    hold(&mut app, pad, &[GamepadButton::RightTrigger]);
    assert_eq!(app.world().resource::<Pressed>().fly.x, 1.0, "the right shoulder turns right");
    assert!(push_pad(&mut app, pad, GamepadButton::South).now(Action::Fire), "A fires from the air");
    assert!(push_pad(&mut app, pad, GamepadButton::East).now(Action::Interact), "B uses the craft");
}

#[test]
fn the_pad_and_the_keys_take_turns_for_the_prompts() {
    let mut app = app();
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    push_pad(&mut app, pad, GamepadButton::South);
    assert!(app.world().resource::<OnPad>().0, "a button of the pad: the prompts name the pad's buttons");
    strike(&mut app, KeyCode::KeyW);
    assert!(!app.world().resource::<OnPad>().0, "a key: the prompts name the keys again");
    push_pad(&mut app, pad, GamepadButton::South);
    assert!(app.world().resource::<OnPad>().0, "and back to the pad");
}

/// Holds `button` for `frames` updates and reads each one; returns the first frame on which `action` is `now`, if any.
fn first_said(app: &mut App, pad: Entity, button: GamepadButton, action: Action, frames: u32) -> Option<u32> {
    let mut said = None;
    for frame in 1..=frames {
        hold(app, pad, &[button]);
        if said.is_none() && app.world().resource::<Pressed>().now(action) {
            said = Some(frame);
        }
    }
    hold(app, pad, &[]);
    said
}

#[test]
fn a_held_x_for_reload_is_said_within_a_tenth_of_a_second_not_only_on_release() {
    let mut app = app();
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    // Frames are 50 ms in the tests: the wait is two frames, so the reload is said by the third, with X still held.
    assert_eq!(first_said(&mut app, pad, GamepadButton::West, Action::Reload, 6), Some(3));
}

#[test]
fn a_quick_x_tap_for_reload_is_said_on_the_release() {
    let mut app = app();
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    let said = tap_read_at_release(&mut app, pad, GamepadButton::West);
    assert!(said.now(Action::Reload));
}

#[test]
fn x_with_a_chord_does_not_say_reload() {
    let mut app = app();
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    hold(&mut app, pad, &[GamepadButton::West]);
    hold(&mut app, pad, &[GamepadButton::West, GamepadButton::East]);
    for _ in 0..4 {
        hold(&mut app, pad, &[GamepadButton::West, GamepadButton::East]);
        assert!(!app.world().resource::<Pressed>().now(Action::Reload), "X with B is the chord, not a reload");
    }
    hold(&mut app, pad, &[]);
    assert!(!app.world().resource::<Pressed>().now(Action::Reload));
}

#[test]
fn a_held_x_for_a_hold_action_starts_on_the_press() {
    let mut app = app();
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    hold(&mut app, pad, &[GamepadButton::West]);
    assert!(app.world().resource::<Pressed>().is(Action::Reload), "a hold is down on the first frame, never waits");
}

#[test]
fn the_shoulders_and_lt_are_said_on_the_press() {
    let mut app = app();
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    assert_eq!(first_said(&mut app, pad, GamepadButton::LeftTrigger, Action::Run, 3), Some(1));
    assert_eq!(first_said(&mut app, pad, GamepadButton::RightTrigger, Action::Block, 3), Some(1));
    assert_eq!(first_said(&mut app, pad, GamepadButton::LeftTrigger2, Action::Aim, 3), Some(1));
}

/// What the games and the lists read, each with the pad's button for it: A jumps and leaves a car, B uses and leaves a game, Y gets
/// in or out, RT fires and LT aims (held), and X reloads: a one-off of a button a chord also uses, so it is said at once or after 100 ms.
#[test]
fn the_games_and_lists_have_a_pad_button_for_everything_they_read() {
    let mut app = app();
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    assert!(push_pad(&mut app, pad, GamepadButton::South).now(Action::Jump), "A jumps: the pairs table and the darts line take it");
    assert!(push_pad(&mut app, pad, GamepadButton::East).now(Action::Interact), "B uses, and leaves a game");
    assert!(push_pad(&mut app, pad, GamepadButton::North).now(Action::EnterCar), "Y gets in or out");
    assert!(push_pad(&mut app, pad, GamepadButton::RightTrigger2).now(Action::Fire), "RT throws, fires and plays the pairs' main key");
    assert_eq!(first_said(&mut app, pad, GamepadButton::LeftTrigger2, Action::Aim, 3), Some(1), "LT aims and steadies, said at once");
    assert!(tap_read_at_release(&mut app, pad, GamepadButton::West).now(Action::Reload), "X is the pool's other key and the fish let go");
}
