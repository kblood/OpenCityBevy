//! A small made-up street, no window and no city files.

use super::*;
use oc_city::{
    collide::{Kind, Obb, World as Solids},
    export::City,
};
use oc_contract::Action;
use std::sync::Arc;

struct Street {
    app: App,
    player: Entity,
}

impl Street {
    fn new(boxes: Vec<Obb>) -> Self {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        app.configure_sets(Update, (Phase::Input, Phase::Think, Phase::Move, Phase::Contact, Phase::React, Phase::Show).chain());
        app.add_message::<Attack>().add_message::<Hurt>().add_message::<Struck>().add_message::<Crash>().add_message::<GetOut>();
        app.add_message::<Teleport>().add_message::<Pay>().add_message::<GiveWeapon>().add_message::<Notice>().add_message::<PlaySound>();
        app.add_message::<Effect>().add_message::<Fired>().add_message::<Died>().add_message::<Alarm>().add_message::<Crime>();
        app.add_message::<Setback>().add_message::<Saving>().add_message::<Restored>();
        app.init_resource::<Pressed>().init_resource::<SaveParts>().insert_resource(Wallet { cash: 50 });
        app.insert_resource(Clock { seconds: 100.0, dt: 0.02, ..default() });
        app.insert_resource(View { eye: Vec3::new(0.0, 1.7, -3.0), forward: Vec3::Z });
        let city = City { tiles: vec![], parking: vec![], spawn: [0.0, 0.0, -40.0], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(boxes)), folder: "".into() });
        app.add_plugins(CombatPlugin);
        // Core's part: walkers go where they are told, and a teleport is done.
        let walk = |clock: Res<Clock>, mut t: MessageReader<Teleport>, mut all: Query<(Entity, &mut Body, Option<&Walk>)>| {
            for (_, mut b, w) in &mut all {
                let Some(w) = w else { continue };
                b.yaw = w.face.unwrap_or(b.yaw);
                b.at += Vec3::new(w.way.x, 0.0, w.way.y) * (w.speed * clock.dt);
            }
            for t in t.read() {
                if let Ok((_, mut b, _)) = all.get_mut(t.who) {
                    (b.at, b.yaw) = (t.at, t.yaw);
                }
            }
        };
        app.add_systems(Update, walk.in_set(Phase::Move));
        let player = app.world_mut().spawn((Player, Person { role: Role::Player, seed: 1 }, Body::default())).id();
        let mut street = Street { app, player };
        street.run(0.04);
        street
    }

    fn person(&mut self, role: Role, z: f32, yaw: f32) -> Entity {
        let body = Body { at: Vec3::new(0.0, 0.0, z), yaw, ..default() };
        let id = self.app.world_mut().spawn((Person { role, seed: 2 }, body)).id();
        self.run(0.04);
        id
    }

    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds * 50.0).round() as u32 {
            self.app.world_mut().resource_mut::<Clock>().seconds += 0.02;
            self.app.update();
            self.app.world_mut().resource_mut::<Pressed>().just.clear();
        }
    }

    fn hold(&mut self, down: &[Action]) {
        *self.app.world_mut().resource_mut::<Pressed>() = Pressed { down: down.to_vec(), just: down.to_vec(), ..default() };
    }

    fn send<M: Message>(&mut self, m: M) {
        self.app.world_mut().write_message(m);
    }
    fn health(&self, who: Entity) -> f32 {
        self.app.world().get::<Health>(who).unwrap().now
    }
    /// What is written while it runs. Messages live for two frames, so it looks in every one.
    fn watch<M: Message, T>(&mut self, seconds: f32, what: impl Fn(&M) -> T) -> Vec<T> {
        let mut cursor = self.app.world().resource::<Messages<M>>().get_cursor_current();
        let mut all = vec![];
        for _ in 0..(seconds * 50.0).round() as u32 {
            self.run(0.02);
            all.extend(cursor.read(self.app.world().resource::<Messages<M>>()).map(&what));
        }
        all
    }
    fn crimes(&mut self, seconds: f32) -> Vec<CrimeKind> {
        self.watch(seconds, |c: &Crime| c.kind)
    }
}

#[test]
fn the_player_aims_shoots_and_answers_for_it() {
    let mut s = Street::new(vec![]);
    let victim = s.person(Role::Civilian, 12.0, 0.0);
    s.hold(&[Action::Aim]);
    s.run(0.8);
    assert_eq!(s.health(victim), 100.0);
    assert!(s.app.world().resource::<Held>().aiming && s.app.world().resource::<Held>().weapon == "pistol");
    s.hold(&[Action::Aim, Action::Fire]);
    let crimes = s.crimes(0.6);
    // One press of a pistol is one shot, however long the trigger is held.
    assert_eq!(s.app.world().resource::<Held>().loaded, 14);
    let left = s.health(victim);
    assert!(left == 62.0 || (left - 39.2).abs() < 0.1, "one hit: {left}");
    assert!(crimes.contains(&CrimeKind::ShotFired) && crimes.iter().filter(|c| **c == CrimeKind::Assault).count() == 1, "{crimes:?}");
    // Dead at last, once, and limp.
    s.send(Hurt { who: victim, by: Some(s.player), amount: 200.0, how: Harm::Shot, at: Vec3::ZERO, push: Vec3::Z });
    s.send(Hurt { who: victim, by: Some(s.player), amount: 200.0, how: Harm::Shot, at: Vec3::ZERO, push: Vec3::Z });
    let crimes = s.crimes(0.2);
    assert_eq!(crimes.iter().filter(|c| **c == CrimeKind::Murder).count(), 1);
    assert!(s.app.world().get::<Dead>(victim).is_some() && *s.app.world().get::<Act>(victim).unwrap() == Act::Limp);
}

#[test]
fn an_officer_holds_fire_behind_a_wall_and_then_hits() {
    let wall = Obb::new(Vec3::new(0.0, 2.0, 5.0), Vec3::new(4.0, 4.0, 0.3), 0.0, 0.0, Kind::Solid);
    for (boxes, hurt) in [(vec![wall], false), (vec![], true)] {
        let mut s = Street::new(boxes);
        let officer = s.person(Role::Officer, 8.0, std::f32::consts::PI);
        let mut shots = s.app.world().resource::<Messages<Fired>>().get_cursor_current();
        let mut fired = 0;
        for _ in 0..150 {
            s.send(Attack { who: officer, target: Vec3::ZERO, skill: 0.8 });
            s.run(0.02);
            fired += shots.read(s.app.world().resource::<Messages<Fired>>()).count();
        }
        let player = s.app.world().get::<Health>(s.player).unwrap();
        assert_eq!((fired > 2, player.armour < 40.0), (hurt, hurt), "{fired} shots");
        assert!(player.now > 50.0, "three seconds of one officer do not kill");
    }
}

#[test]
fn a_blow_hits_once_and_a_car_hits_once() {
    let mut s = Street::new(vec![]);
    let foe = s.person(Role::Civilian, 1.1, std::f32::consts::PI);
    s.hold(&[Action::Melee]);
    let crimes = s.crimes(0.6);
    assert_eq!((s.health(foe), crimes), (89.0, vec![CrimeKind::Assault]));

    let driver = s.player;
    let vehicle = Vehicle { seats: [Some(driver), None, None, None], ..default() };
    let car = s.app.world_mut().spawn((vehicle, Body { velocity: Vec3::Z * 8.0, half: Vec3::new(0.9, 0.7, 2.1), ..default() })).id();
    let mut crimes = vec![];
    for _ in 0..10 {
        s.send(Struck { who: foe, car, speed: 8.0, at: Vec3::ZERO });
        crimes.extend(s.crimes(0.02));
    }
    assert!((s.health(foe) - (89.0 - 4.9 * 8.0)).abs() < 0.01, "ten frames of contact are one hit: {}", s.health(foe));
    // The police heard of this one against this victim just now.
    assert!(crimes.is_empty(), "{crimes:?}");
}

#[test]
fn death_costs_a_little_and_arrest_costs_the_weapons() {
    let mut s = Street::new(vec![]);
    s.send(Hurt { who: s.player, by: None, amount: 500.0, how: Harm::Fall, at: Vec3::ZERO, push: Vec3::ZERO });
    s.run(1.0);
    assert!(s.app.world().get::<Dead>(s.player).is_some());
    assert_eq!(s.watch(1.7, |p: &Pay| p.amount), [-50], "no more than there is");
    s.run(1.5);
    let world = s.app.world();
    assert!(world.get::<Dead>(s.player).is_none() && s.health(s.player) == 100.0);
    assert_eq!(world.get::<Body>(s.player).unwrap().at.x, 25.0);
    assert_eq!(world.resource::<Blackout>().dark, 0.0);
    assert!(!world.get::<Combatant>(s.player).unwrap().arms.all().is_empty(), "the hospital gives the weapons back");

    s.send(Cuffed { who: s.player });
    s.run(4.2);
    let world = s.app.world();
    assert!(world.get::<Combatant>(s.player).unwrap().arms.all().is_empty());
    assert!((world.get::<Body>(s.player).unwrap().at.x - 227.719).abs() < 0.01);
}

#[test]
fn the_save_brings_back_health_and_weapons() {
    let mut s = Street::new(vec![]);
    s.send(GiveWeapon { who: s.player, weapon: "shotgun".into(), rounds: 10 });
    s.send(Hurt { who: s.player, by: None, amount: 60.0, how: Harm::Fall, at: Vec3::ZERO, push: Vec3::ZERO });
    s.run(0.1);
    s.send(Saving);
    s.run(0.1);
    s.app.world_mut().get_mut::<Combatant>(s.player).unwrap().arms.clear();
    s.app.world_mut().get_mut::<Health>(s.player).unwrap().now = 5.0;
    s.send(Restored);
    s.run(0.1);
    let held = s.app.world().resource::<Held>();
    assert_eq!((held.weapon.as_str(), held.loaded, held.spare), ("shotgun", 6, 4));
    assert_eq!(s.health(s.player), 40.0);
}

#[test]
fn only_real_crimes_are_told() {
    use CrimeKind::*;
    for (by, victim, died, how, defended, wanted) in [
        (Role::Player, Role::Civilian, false, Harm::Fist, false, Some(Assault)),
        (Role::Player, Role::Civilian, false, Harm::Fist, true, None),
        (Role::Player, Role::Officer, false, Harm::Fist, true, Some(OfficerHurt)),
        (Role::Player, Role::Civilian, false, Harm::Car, false, Some(HitAndRun)),
        (Role::Player, Role::Officer, true, Harm::Car, false, Some(OfficerKilled)),
        (Role::Officer, Role::Player, true, Harm::Shot, false, None),
        (Role::Player, Role::Story, true, Harm::Shot, false, None),
        (Role::Criminal, Role::Civilian, true, Harm::Blade, false, Some(Murder)),
    ] {
        assert_eq!(crime_of(by, victim, died, how, defended), wanted, "{by:?} {victim:?}");
    }
}
