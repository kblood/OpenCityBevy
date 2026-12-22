use super::*;
use bevy::{asset::AssetPlugin, time::TimeUpdateStrategy};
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
    app.world_mut().write_message(Notice { text: "Hello".into(), big: false });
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
fn the_wheel_is_not_upside_down_when_the_look_is() {
    let mut app = app();
    app.world_mut().resource_mut::<Settings>().invert = true;
    app.world_mut().resource_mut::<AccumulatedMouseMotion>().delta = Vec2::new(0.0, -20.0);
    let look = |app: &mut App| {
        app.update();
        app.world().resource::<Pressed>().look.y
    };
    assert!(look(&mut app) < 0.0, "the mouse goes up and the view down");
    app.world_mut().resource_mut::<Wheel>().0 = Some(crate::view::WheelShown::default());
    assert!(look(&mut app) > 0.0, "the wheel points where the mouse goes");
    app.world_mut().resource_mut::<Wheel>().0 = None;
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
