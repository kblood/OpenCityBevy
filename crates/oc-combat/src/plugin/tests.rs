//! A small made-up street, no window and no city files.

use super::*;
use crate::{
    pickups::Loot,
    throw::Thing,
    wants::{self, CarAim, GasOut, OutOfReach, Pickup, TeamSmoke},
};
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
        app.add_message::<Effect>()
            .add_message::<Fired>()
            .add_message::<oc_contract::Rocket>()
            .add_message::<Died>()
            .add_message::<Alarm>()
            .add_message::<Crime>();
        app.add_message::<Setback>().add_message::<Saving>().add_message::<Restored>();
        app.init_resource::<Pressed>().init_resource::<SaveParts>().insert_resource(Wallet { cash: 50, ..default() });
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

/// The time of the last throw is 0 for whoever has not thrown yet, which is no throw at the first second.
#[test]
fn nobody_throws_when_the_game_begins() {
    let mut s = Street::new(vec![]);
    s.app.world_mut().resource_mut::<Clock>().seconds = 0.0;
    let passer = s.person(Role::Civilian, 12.0, 0.0);
    for _ in 0..12 {
        s.run(0.02);
        for who in [s.player, passer] {
            let act = *s.app.world().get::<Act>(who).unwrap();
            assert!(!matches!(act, Act::Swing(_) | Act::Punch(_)), "{act:?} with nothing pressed");
        }
    }
}

#[test]
fn an_arrest_stops_pickups_from_the_first_frame() {
    let mut s = Street::new(vec![]);
    let pocket = |cash| (Pickup { loot: Loot::Cash(cash), until: None }, Transform::IDENTITY);
    s.app.world_mut().spawn(pocket(10));
    assert_eq!(s.watch(0.02, |p: &Pay| p.amount), [10]);

    let cash = s.app.world_mut().spawn(pocket(20)).id();
    s.send(Cuffed { who: s.player });
    assert!(s.watch(0.1, |p: &Pay| p.amount).is_empty());
    assert!(s.app.world().get::<Pickup>(cash).is_some());
}

/// Hauled out of the water into a boat: that is seen to its end, but not for ever.
#[test]
fn it_stays_light_while_the_police_haul_somebody_aboard() {
    for (hauls, ends) in [(0.0, 2.6), (4.0, 5.8), (30.0, 10.8)] {
        let mut s = Street::new(vec![]);
        s.app.world_mut().entity_mut(s.player).insert(if hauls > 0.0 { Motion::Guided } else { Motion::Free });
        s.send(Cuffed { who: s.player });
        let mut t = 0.0f32;
        while s.watch(0.1, |t: &Teleport| t.at).is_empty() {
            t += 0.1;
            if t > hauls {
                s.app.world_mut().entity_mut(s.player).insert(Motion::Free);
            }
            assert!(t < 12.0, "never at the station");
        }
        assert!((t - ends).abs() < 0.4, "{hauls} s: after {t} s, not {ends}");
    }
}

impl Street {
    /// Somebody of that role dies there, with this in the hand. Tells what lies about then, but for the boxes at the start.
    fn falls(&mut self, role: Role, z: f32, weapon: Option<(&str, u32)>) -> Vec<Loot> {
        let who = self.person(role, z, 0.0);
        if let Some((weapon, rounds)) = weapon {
            self.send(GiveWeapon { who, weapon: weapon.into(), rounds });
        }
        self.run(0.04);
        self.send(Hurt { who, by: None, amount: 500.0, how: Harm::Shot, at: Vec3::ZERO, push: Vec3::ZERO });
        // What the dead leave falls once they lie: LAY_DOWN seconds after the blow.
        self.run(0.6);
        self.lying()
    }
    fn lying(&mut self) -> Vec<Loot> {
        let world = self.app.world_mut();
        world.query::<&Pickup>().iter(world).filter(|p| p.until.is_some()).map(|p| p.loot.clone()).collect()
    }
    fn rounds(&self, weapon: &str) -> Option<(u32, u32)> {
        let arms = &self.app.world().get::<Combatant>(self.player).unwrap().arms;
        arms.all().iter().find(|c| c.weapon.id == weapon).map(|c| (c.rounds.loaded, c.rounds.spare))
    }
    /// The player steps to a gun that lies there with so many rounds in it, and back again. What they are told when they take it.
    fn steps_over(&mut self, weapon: &str, rounds: u32) -> Vec<String> {
        let at = Vec3::new(30.0, 0.0, 0.0);
        let loot = Loot::Weapon(weapon.into(), rounds);
        let gun = self.app.world_mut().spawn((Pickup { loot, until: None }, Transform::from_translation(at))).id();
        self.app.world_mut().get_mut::<Body>(self.player).unwrap().at = at;
        let told = self.watch(0.06, |n: &Notice| n.text.clone());
        self.app.world_mut().get_mut::<Body>(self.player).unwrap().at = Vec3::ZERO;
        let lies = self.app.world_mut().get_entity_mut(gun).map(|e| e.despawn()).is_ok();
        assert_eq!(lies, told.is_empty(), "{weapon} with {rounds}: {told:?}");
        told
    }
}

#[test]
fn the_dead_drop_the_weapon_in_their_hand_with_the_rounds_in_it() {
    let gun = |id: &str, n| Loot::Weapon(id.into(), n);
    let cases = [
        (Role::Criminal, Some(("smg", 50)), vec![gun("smg", 30)]),
        (Role::Officer, Some(("shotgun", 4)), vec![gun("shotgun", 4)]),
        (Role::Civilian, Some(("knife", 0)), vec![gun("knife", 0)]),
        // Nothing in the hand: the gun that is holstered drops, and a criminal with no gun leaves a magazine as ever.
        (Role::Criminal, None, vec![Loot::Rounds(0)]),
        (Role::Officer, None, vec![gun("pistol", 15)]),
        (Role::Civilian, None, vec![]),
    ];
    for (role, weapon, leaves) in cases {
        let mut lies = Street::new(vec![]).falls(role, 12.0, weapon);
        let all = lies.len();
        lies.retain(|l| !matches!(l, Loot::Cash(_)));
        assert_eq!((&lies, all), (&leaves, leaves.len() + 1), "{role:?} with {weapon:?}");
    }
    for role in [Role::Story, Role::Medic, Role::Firefighter] {
        assert!(Street::new(vec![]).falls(role, 12.0, Some(("pistol", 12))).is_empty(), "{role:?}");
    }
}

/// An officer who lost the gun in a knock-out and wakes up still meaning to shoot does not aim empty hands.
#[test]
fn an_officer_who_lost_the_gun_in_a_knock_out_does_not_aim_empty_handed() {
    let mut s = Street::new(vec![]);
    let cop = s.person(Role::Officer, 12.0, std::f32::consts::PI);
    let now = s.app.world().resource::<Clock>().seconds;
    {
        let mut fight = s.app.world_mut().get_mut::<Combatant>(cop).unwrap();
        fight.arms.give(crate::weapons::find("pistol").unwrap(), 12);
        fight.arms.draw(Some("pistol"), now);
    }
    // With the gun in hand, aiming stays.
    s.app.world_mut().entity_mut(cop).insert(Act::Aim(0.0));
    s.run(0.1);
    assert!(matches!(s.app.world().get::<Act>(cop), Some(Act::Aim(_))), "armed officers aim");
    // Knocked out: the gun lies on the floor and the hands are empty.
    let now = s.app.world().resource::<Clock>().seconds;
    s.app.world_mut().get_mut::<Combatant>(cop).unwrap().sleep_until(now + 2.0);
    s.run(0.1);
    assert!(s.app.world().get::<Combatant>(cop).unwrap().arms.held().is_none(), "the gun was let go");
    // Still down, with the police's plan saying aim: it lies limp.
    s.app.world_mut().entity_mut(cop).insert(Act::Aim(0.0));
    s.run(0.1);
    assert!(matches!(s.app.world().get::<Act>(cop), Some(Act::Limp)), "down, it lies limp: {:?}", s.app.world().get::<Act>(cop));
    // Awake again with no gun: it neither aims nor fires.
    s.run(2.5);
    s.app.world_mut().entity_mut(cop).insert(Act::Fire(0.0));
    s.run(0.1);
    let act = s.app.world().get::<Act>(cop);
    assert!(!matches!(act, Some(Act::Aim(_) | Act::Fire(_))), "awake with empty hands it does not aim or fire: {act:?}");
}

/// Someone else's to draw: an officer with nothing in the hand who was never knocked out keeps the aim another plan gives them.
#[test]
fn an_officer_with_nothing_drawn_who_was_never_knocked_out_keeps_the_aim() {
    let mut s = Street::new(vec![]);
    let cop = s.person(Role::Officer, 12.0, std::f32::consts::PI);
    assert!(!s.app.world().get::<Combatant>(cop).unwrap().disarmed);
    s.app.world_mut().entity_mut(cop).insert(Act::Aim(0.0));
    s.run(0.1);
    assert!(
        matches!(s.app.world().get::<Act>(cop), Some(Act::Aim(_))),
        "nothing drawn and never disarmed: {:?}",
        s.app.world().get::<Act>(cop)
    );
}

/// Or every fight after it would go another way.
#[test]
fn a_dropped_weapon_uses_none_of_the_luck() {
    let next = |weapon| {
        let mut s = Street::new(vec![]);
        s.falls(Role::Criminal, 12.0, weapon);
        s.app.world_mut().resource_mut::<Luck>().0.unit()
    };
    assert_eq!(next(Some(("smg", 50))), next(None));
}

#[test]
fn a_dropped_weapon_lies_longer_than_money_and_does_not_go_while_it_is_seen() {
    // The camera is at z = -3 and looks along +z.
    for (z, seen) in [(12.0, true), (-30.0, false)] {
        let mut s = Street::new(vec![]);
        s.falls(Role::Criminal, z, Some(("pistol", 12)));
        let mut later = |seconds: f64| {
            s.app.world_mut().resource_mut::<Clock>().seconds += seconds;
            s.run(0.06);
            s.lying().len()
        };
        assert_eq!([later(30.0), later(80.0), later(15.0)], if seen { [2, 2, 2] } else { [2, 1, 0] }, "seen: {seen}");
    }
}

#[test]
fn a_weapon_from_the_ground_is_carried_or_gives_its_rounds() {
    let mut s = Street::new(vec![]);
    assert_eq!(s.steps_over("smg", 7), ["Harrier SMG"]);
    assert_eq!(s.rounds("smg"), Some((7, 0)));
    assert_eq!(s.app.world().resource::<Held>().weapon, "", "nothing jumps into the hand");
    // One like it has only its rounds to give, and an empty one nothing.
    assert_eq!((s.steps_over("smg", 9).len(), s.steps_over("smg", 0).len()), (1, 0));
    assert_eq!(s.rounds("smg"), Some((7, 9)));
    // An empty one that is new comes empty, not with a full magazine.
    assert_eq!(s.steps_over("rifle", 0), ["Corvid AR"]);
    assert_eq!(s.rounds("rifle"), Some((0, 0)));
    assert!(s.steps_over("bat", 0).is_empty(), "there is one already");
}

#[test]
fn one_dive_at_12_metres_a_second_takes_its_harm_once() {
    let mut s = Street::new(vec![]);
    let who = s.player;
    let speed = 12.0;
    let want = 100.0 - crate::health::bail_out(speed).unwrap().0;
    s.send(DivedOut { who, speed, bike: false });
    s.run(0.02);
    s.run(1.0);
    assert!((s.health(who) - want).abs() < 0.01, "{} not {want}", s.health(who));
    assert!(s.health(who) > 70.0, "a scrape, not a wreck: {}", s.health(who));
}

#[test]
fn a_blocked_dive_does_no_harm_but_a_confirmed_exit_does() {
    let mut s = Street::new(vec![]);
    let who = s.player;
    let speed = 16.0;
    let body = Body { velocity: Vec3::Z * speed, half: Vec3::ONE, ..default() };
    let car = s.app.world_mut().spawn((body, Vehicle::default())).id();
    s.app.world_mut().entity_mut(who).insert(Seated { car, seat: 0 });
    s.run(0.02);

    s.send(GetOut { who, dive: true });
    s.run(0.02);
    assert_eq!(s.health(who), 100.0);
    assert!(s.app.world().get::<Seated>(who).is_some());

    s.app.world_mut().entity_mut(who).remove::<Seated>();
    s.send(DivedOut { who, speed, bike: false });
    s.run(0.02);
    assert!((s.health(who) - (100.0 - crate::health::bail_out(speed).unwrap().0)).abs() < 0.01);
    s.run(0.1);
    assert!((s.health(who) - (100.0 - crate::health::bail_out(speed).unwrap().0)).abs() < 0.01);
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

/// Whoever defended an old man with a bat against three who stood round him hit him as well, and he died of it.
#[test]
fn in_a_crowd_the_blow_meets_whoever_fights_and_not_a_bystander() {
    // One who stands there with a bat and only threatens yet counts too.
    for (fights, bat) in [(true, false), (false, true), (false, false)] {
        let mut s = Street::new(vec![]);
        let bystander = s.person(Role::Story, 0.8, std::f32::consts::PI);
        let foe = s.person(Role::Story, 1.2, std::f32::consts::PI);
        if bat {
            let mut arms = s.app.world_mut().get_mut::<Combatant>(foe).unwrap();
            arms.arms.give(crate::weapons::find("bat").unwrap(), 0);
            arms.arms.draw(Some("bat"), 0.0);
        }
        for step in 0..40 {
            if fights {
                s.send(Attack { who: foe, target: Vec3::Z * 30.0, skill: 0.0 });
            }
            s.hold(if step > 2 { &[Action::Melee] } else { &[] });
            s.run(0.02);
        }
        let hurt = [bystander, foe].map(|who| s.health(who) < 100.0);
        assert_eq!(hurt, [!fights && !bat, fights || bat], "fights: {fights}, bat: {bat}");
    }
}

/// Somebody with a bat struck the player down again each time they stood up, and there was nothing to do about it.
#[test]
fn whoever_gets_up_has_a_moment_before_the_next_blow() {
    let mut s = Street::new(vec![]);
    let foe = s.person(Role::Story, 1.0, std::f32::consts::PI);
    let up = s.app.world().resource::<Clock>().seconds + 1.0;
    let id = s.player;
    s.app.world_mut().get_mut::<Combatant>(id).unwrap().sleep_until(up);
    let before = s.health(id);
    while s.health(id) >= before {
        s.send(Attack { who: foe, target: Vec3::Y * 1.2, skill: 1.0 });
        s.run(0.02);
        assert!(s.app.world().resource::<Clock>().seconds < up + 4.0, "no blow at all");
    }
    assert!(s.app.world().resource::<Clock>().seconds > up + 0.8);
}

/// Three with bats who had turned on the player struck the friend beside them dead.
#[test]
fn in_a_crowd_a_blow_meets_whom_it_is_meant_for() {
    for (for_player, z) in [(true, 0.0), (false, 0.6)] {
        let mut s = Street::new(vec![]);
        let friend = s.person(Role::Story, 0.6, 0.0);
        let foe = s.person(Role::Story, 1.2, std::f32::consts::PI);
        let before = s.health(s.player);
        for _ in 0..100 {
            s.send(Attack { who: foe, target: Vec3::new(0.0, 1.2, z), skill: 1.0 });
            s.run(0.02);
        }
        let hurt = [s.health(s.player) < before, s.health(friend) < 100.0];
        assert_eq!(hurt, [for_player, !for_player], "for the player: {for_player}");
    }
}

/// A request stood long enough for two blows, and two of a bat are the end of whoever the player defends.
#[test]
fn one_request_is_one_blow() {
    let mut s = Street::new(vec![]);
    let (friend, foe) = (s.person(Role::Story, 1.0, 0.0), s.person(Role::Story, 2.0, std::f32::consts::PI));
    let mut healths = vec![];
    for _ in 0..2 {
        s.send(Attack { who: foe, target: Vec3::new(0.0, 1.2, 1.0), skill: 1.0 });
        for _ in 0..100 {
            s.run(0.02);
            let health = s.health(friend);
            if healths.last() != Some(&health) {
                healths.push(health);
            }
        }
    }
    assert_eq!(healths.len(), 3, "{healths:?}");
}

/// The hint goes by `would`: from every side the key does what that says, and nothing else.
#[test]
fn the_hold_is_offered_exactly_where_the_key_does_it() {
    let wall = Obb::new(Vec3::new(0.0, 1.5, 0.65), Vec3::new(4.0, 3.0, 0.1), 0.0, 0.0, Kind::Solid);
    let sides = [(90.0, false), (115.0, false), (118.0, false), (122.0, true), (150.0, true), (180.0, true)];
    let open = sides.map(|(side, held)| (vec![], side, false, held));
    let others = [(vec![wall], 180.0, false, false), (vec![], 180.0, true, false)];
    for (boxes, side, fights, held) in open.into_iter().chain(others) {
        let mut s = Street::new(boxes);
        // So many degrees off the way they look, the player stands.
        let victim = s.person(Role::Criminal, 1.3, std::f32::consts::PI - f32::to_radians(side));
        if fights {
            s.send(Attack { who: victim, target: Vec3::Z * 30.0, skill: 0.0 });
            s.run(0.04);
        }
        let now = |s: &Street| *s.app.world().resource::<Takedown>();
        let is = held.then_some(victim);
        assert_eq!(now(&s), Takedown { would: is, on: None }, "offered at {side}, fights: {fights}");
        s.hold(&[Action::Melee]);
        s.run(0.02);
        assert_eq!(now(&s), Takedown { would: None, on: is }, "done at {side}, fights: {fights}");
        s.hold(&[]);
        s.run(1.2);
        let asleep = s.app.world().get::<Combatant>(victim).unwrap().down(s.app.world().resource::<Clock>().seconds);
        assert_eq!(asleep, held, "asleep at {side}, fights: {fights}");
        s.run(0.6);
        assert_eq!(now(&s).on, None, "it is over");
    }
}

#[test]
fn nobody_strikes_or_shoots_with_their_hands_full() {
    let mut s = Street::new(vec![]);
    let (me, foe) = (s.player, s.person(Role::Civilian, 1.1, std::f32::consts::PI));
    let held = |s: &Street| s.app.world().get::<Combatant>(me).unwrap().arms.held().map(|c| c.weapon.id);
    s.send(GiveWeapon { who: me, weapon: "shotgun".into(), rounds: 10 });
    s.run(0.1);
    assert_eq!(held(&s), Some("shotgun"));
    s.app.world_mut().entity_mut(me).insert(HandsFull);
    s.hold(&[Action::Melee]);
    s.run(0.6);
    s.hold(&[Action::Aim, Action::Fire]);
    s.run(1.0);
    assert!(s.health(foe) == 100.0 && s.act(me) == Act::Move && held(&s).is_none(), "{:?}", s.act(me));
    s.app.world_mut().entity_mut(me).remove::<HandsFull>();
    s.hold(&[]);
    s.run(0.1);
    // It comes back by itself; one that was put away before stays away.
    assert_eq!(held(&s), Some("shotgun"));
    s.app.world_mut().get_mut::<Combatant>(me).unwrap().arms.draw(None, 0.0);
    for full in [true, false] {
        let mut e = s.app.world_mut().entity_mut(me);
        if full {
            e.insert(HandsFull)
        } else {
            e.remove::<HandsFull>()
        };
        s.run(0.1);
    }
    assert_eq!(held(&s), None);
    s.hold(&[Action::Melee]);
    s.run(0.6);
    assert_eq!(s.health(foe), 89.0);
}

#[test]
fn the_story_can_take_the_weapons_for_a_while() {
    let mut s = Street::new(vec![]);
    let (me, foe) = (s.player, s.person(Role::Civilian, 1.1, std::f32::consts::PI));
    s.send(GiveWeapon { who: me, weapon: "smg".into(), rounds: 60 });
    s.run(1.0);
    let held = |s: &Street| s.app.world().get::<Combatant>(me).unwrap().arms.held().map(|c| c.weapon.id);
    let next = |s: &mut Street| {
        s.hold(&[]);
        s.run(0.1);
        s.hold(&[Action::NextWeapon]);
        s.run(0.1);
    };
    if held(&s).is_none() {
        next(&mut s);
    }
    assert!(held(&s).is_some());
    s.app.insert_resource(Unarmed(true));
    s.run(0.1);
    assert_eq!(held(&s), None);
    next(&mut s);
    assert_eq!(held(&s), None);
    for keys in [&[Action::Aim, Action::Fire][..], &[Action::Melee]] {
        s.hold(keys);
        s.run(0.8);
    }
    assert!(s.health(foe) == 100.0 && s.act(me) == Act::Move, "{:?}", s.act(me));
    s.app.insert_resource(Unarmed(false));
    s.hold(&[]);
    s.run(0.1);
    assert!(held(&s).is_some(), "the weapon did not come back");
}

#[test]
fn whoever_gives_up_keeps_the_weapons_and_pays_half() {
    let mut s = Street::new(vec![]);
    let arms = |s: &Street| s.app.world().get::<Combatant>(s.player).unwrap().arms.all().len();
    let had = arms(&s);
    assert!(had > 0);
    // Gave up before, but died this time: a hospital is a hospital.
    s.app.world_mut().resource_mut::<crate::wants::Lenient>().0 = true;
    s.send(Hurt { who: s.player, by: None, amount: 500.0, how: Harm::Fall, at: Vec3::ZERO, push: Vec3::ZERO });
    assert_eq!((s.watch(4.2, |p: &Pay| p.amount), arms(&s)), (vec![-50], had));
    s.send(Cuffed { who: s.player });
    assert_eq!((s.watch(4.2, |p: &Pay| p.amount), arms(&s)), (vec![-25], had));
    s.app.world_mut().resource_mut::<crate::wants::Lenient>().0 = false;
    s.send(Cuffed { who: s.player });
    assert_eq!((s.watch(4.2, |p: &Pay| p.amount), arms(&s)), (vec![-50], 0));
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
fn what_was_paid_for_comes_back_from_the_station() {
    let mut s = Street::new(vec![]);
    s.send(GiveWeapon { who: s.player, weapon: "rifle".into(), rounds: 40 });
    s.send(GiveWeapon { who: s.player, weapon: "shotgun".into(), rounds: 8 });
    s.send(wants::Bought("rifle".into()));
    s.run(0.1);
    s.send(Cuffed { who: s.player });
    s.run(4.2);
    let ids = |s: &Street| s.app.world().get::<Combatant>(s.player).unwrap().arms.all().iter().map(|c| c.weapon.id).collect::<Vec<_>>();
    assert_eq!(ids(&s), ["rifle"]);
    // It is still paid for after a game was saved and loaded.
    s.send(Saving);
    s.run(0.1);
    s.send(Restored);
    s.run(0.1);
    s.send(Cuffed { who: s.player });
    s.run(4.2);
    assert_eq!(ids(&s), ["rifle"]);
}

#[test]
fn the_boot_takes_a_weapon_and_keeps_it_through_an_arrest_and_a_save() {
    let mut s = Street::new(vec![]);
    s.send(GiveWeapon { who: s.player, weapon: "shotgun".into(), rounds: 8 });
    s.run(0.1);
    s.send(wants::OpenBoot::Car);
    s.run(0.04);
    let row = |s: &Street, text: &str| s.app.world().resource::<Menu>().rows.iter().position(|r| r.text.starts_with(text));
    let name = crate::weapons::find("shotgun").unwrap().name;
    let put = row(&s, &format!("Put in {name}")).expect("the page is open");
    s.app.world_mut().resource_mut::<Menu>().chosen = put;
    s.app.world_mut().resource_mut::<Pressed>().just = vec![Action::Accept];
    s.run(0.02);
    let has = |s: &Street| s.app.world().get::<Combatant>(s.player).unwrap().arms.all().iter().any(|c| c.weapon.id == "shotgun");
    assert!(!has(&s) && row(&s, &format!("Take {name}")).is_some());
    s.app.world_mut().resource_mut::<Pressed>().just = vec![Action::Back];
    s.run(0.04);
    assert!(s.app.world().resource::<Menu>().owner.is_empty() && s.app.world().resource::<Pressed>().focus == Focus::Game);
    s.send(Cuffed { who: s.player });
    s.run(4.2);
    s.send(Saving);
    s.run(0.1);
    s.send(Restored);
    s.run(0.1);
    s.send(wants::OpenBoot::Car);
    s.run(0.04);
    assert!(row(&s, &format!("Take {name}")).is_some());
}

#[test]
fn an_arrest_does_not_follow_the_player_into_another_game() {
    let mut s = Street::new(vec![]);
    s.send(Cuffed { who: s.player });
    // Half dark, and not yet at the station.
    s.run(2.2);
    assert!(s.app.world().resource::<Blackout>().dark > 0.0);
    s.send(Restored);
    s.run(0.1);
    assert_eq!(*s.app.world().resource::<Blackout>(), Blackout::default());
    assert!(s.watch(4.0, |b: &Setback| b.arrested).is_empty(), "no bail, no station");
    let world = s.app.world();
    assert!(!world.get::<Combatant>(s.player).unwrap().arms.all().is_empty(), "still armed");
    assert!(world.get::<Body>(s.player).unwrap().at.x.abs() < 1.0 && s.act(s.player) == Act::Move);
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

impl Street {
    /// A car with these people in its seats.
    fn car(&mut self, at: Vec3, yaw: f32, people: &[(Entity, u8)]) -> Entity {
        let mut vehicle = Vehicle::default();
        for (who, seat) in people {
            vehicle.seats[usize::from(*seat)] = Some(*who);
        }
        let body = Body { at, yaw, half: Vec3::new(1.0, 0.74, 2.0), ..default() };
        let car = self.app.world_mut().spawn((vehicle, body)).id();
        for (who, seat) in people {
            let mut who = self.app.world_mut().entity_mut(*who);
            who.insert((Seated { car, seat: *seat }, Act::Sit, Body { at, yaw, ..default() }));
        }
        car
    }
    /// The camera of a car: behind and above the middle, looking this way.
    fn look(&mut self, way: Vec3) {
        let forward = way.normalize();
        self.app.insert_resource(View { eye: Vec3::Y * 1.6 - forward * 4.0, forward });
    }
    fn act(&self, who: Entity) -> Act {
        *self.app.world().get::<Act>(who).unwrap()
    }
}

#[test]
fn the_player_shoots_out_of_the_drivers_window_and_answers_for_it() {
    let mut s = Street::new(vec![]);
    let (mate, left, right) = (s.person(Role::Story, 0.0, 0.0), s.person(Role::Civilian, 0.0, 0.0), s.person(Role::Civilian, 0.0, 0.0));
    s.app.world_mut().get_mut::<Body>(left).unwrap().at = Vec3::new(9.0, 0.0, 0.4);
    s.app.world_mut().get_mut::<Body>(right).unwrap().at = Vec3::new(-9.0, 0.0, 0.4);
    let player = s.player;
    s.car(Vec3::ZERO, 0.0, &[(player, 0), (mate, 1)]);
    // The first press only takes the gun out.
    s.look(Vec3::new(1.0, -0.03, 0.04));
    s.hold(&[Action::Fire]);
    s.run(0.6);
    assert_eq!((s.app.world().resource::<Held>().weapon.as_str(), s.app.world().resource::<Held>().loaded), ("pistol", 15));
    s.hold(&[Action::Aim]);
    s.run(0.5);
    assert!(matches!(s.act(player), Act::Aim(_)) && s.app.world().get::<CarAim>(player).is_some_and(|a| a.from.x > 1.0 && a.way.x > 0.9));
    s.hold(&[Action::Aim, Action::Fire]);
    let mut fired = s.app.world().resource::<Messages<Fired>>().get_cursor_current();
    let mut alarms = s.app.world().resource::<Messages<Alarm>>().get_cursor_current();
    let mut crimes = vec![];
    let (mut shots, mut bangs) = (vec![], 0);
    for _ in 0..20 {
        crimes.extend(s.crimes(0.02));
        shots.extend(fired.read(s.app.world().resource::<Messages<Fired>>()).copied());
        bangs += alarms.read(s.app.world().resource::<Messages<Alarm>>()).filter(|a| a.kind == AlarmKind::Gunshot).count();
    }
    assert!(shots.len() == 1 && bangs == 1 && shots[0].hit == Some(left) && shots[0].by == player, "{shots:?}");
    assert!(shots[0].from.x > 1.0, "the shot starts outside the door");
    assert!(crimes.contains(&CrimeKind::ShotFired) && crimes.contains(&CrimeKind::Assault), "{crimes:?}");
    assert!(s.health(left) < 100.0);
    // The other side is the passenger's: no shot across the lap, and the gun comes in.
    s.look(Vec3::new(-1.0, 0.0, 0.0));
    s.hold(&[Action::Aim, Action::Fire]);
    assert!(s.watch(0.6, |_: &Fired| ()).is_empty());
    assert_eq!((s.health(right), s.health(mate), s.act(player)), (100.0, 100.0, Act::Sit));
    assert!(s.app.world().get::<CarAim>(player).is_none() && s.app.world().resource::<Held>().loaded == 14);
}

#[test]
fn a_passenger_hits_the_car_ahead_and_never_the_own_one() {
    let mut s = Street::new(vec![]);
    let (driver, player) = (s.person(Role::Civilian, 0.0, 0.0), s.player);
    let own = s.car(Vec3::ZERO, 0.0, &[(driver, 0), (player, 1)]);
    let ahead = s.car(Vec3::Z * 12.0, 0.0, &[]);
    s.send(GiveWeapon { who: player, weapon: "smg".into(), rounds: 60 });
    s.look(Vec3::new(0.0, -0.05, 1.0));
    s.hold(&[Action::Aim]);
    s.run(1.0);
    s.hold(&[Action::Aim, Action::Fire]);
    let hit = s.watch(1.0, |c: &ShotCar| c.car);
    assert!(hit.len() >= 8 && hit.iter().all(|c| *c == ahead && *c != own), "{hit:?}");
    assert_eq!(s.health(driver), 100.0);
}

#[test]
fn with_a_wall_at_the_window_a_shot_from_inside_spares_the_driver() {
    let wall = Obb::new(Vec3::new(1.2, 2.0, -1.0), Vec3::new(0.3, 4.0, 4.0), 0.0, 0.0, Kind::Solid);
    let mut s = Street::new(vec![wall]);
    let (driver, player) = (s.person(Role::Civilian, 0.0, 0.0), s.player);
    // Right behind the driver.
    let own = s.car(Vec3::ZERO, 0.0, &[(driver, 0), (player, 2)]);
    s.app.world_mut().get_mut::<Body>(player).unwrap().at.z = -0.85;
    let ahead = s.car(Vec3::Z * 12.0, 0.0, &[]);
    s.look(Vec3::new(0.0, -0.05, 1.0));
    s.hold(&[Action::Aim]);
    s.run(1.0);
    s.hold(&[Action::Aim, Action::Fire]);
    let hit = s.watch(0.3, |c: &ShotCar| c.car);
    assert!(hit == [ahead] && ahead != own, "{hit:?}");
    assert_eq!(s.health(driver), 100.0);
}

#[test]
fn big_guns_stay_under_the_seat_and_an_empty_gun_loads_itself() {
    let mut s = Street::new(vec![]);
    let player = s.player;
    s.send(GiveWeapon { who: player, weapon: "rifle".into(), rounds: 30 });
    s.run(0.1);
    assert_eq!(s.app.world().resource::<Held>().weapon, "rifle");
    let car = s.car(Vec3::ZERO, 0.0, &[(player, 0)]);
    s.run(0.1);
    assert_eq!(s.app.world().resource::<Held>().weapon, "");
    for _ in 0..3 {
        s.hold(&[Action::NextWeapon]);
        s.run(0.02);
        assert!(["", "pistol"].contains(&s.app.world().resource::<Held>().weapon.as_str()), "neither rifle nor bat");
    }
    // Fifteen shots, and the next magazine without a key for it.
    s.look(Vec3::X);
    s.hold(&[Action::Aim]);
    s.run(1.0);
    for _ in 0..15 {
        s.hold(&[Action::Aim, Action::Fire]);
        s.run(0.02);
        s.hold(&[Action::Aim]);
        s.run(0.18);
    }
    assert_eq!((s.app.world().resource::<Held>().loaded, s.act(player)), (0, Act::Reload));
    s.run(1.3);
    assert_eq!((s.app.world().resource::<Held>().loaded, s.app.world().resource::<Held>().spare), (15, 15));
    s.hold(&[]);
    s.app.world_mut().entity_mut(player).remove::<Seated>();
    s.app.world_mut().despawn(car);
    s.run(0.1);
    s.hold(&[Action::NextWeapon]);
    s.run(0.1);
    assert_eq!(s.app.world().resource::<Held>().weapon, "rifle", "on foot everything can be drawn again");
}

#[test]
fn an_officer_in_a_car_fires_back_only_out_of_the_own_window() {
    let wall = Obb::new(Vec3::new(-5.0, 2.0, 0.0), Vec3::new(0.3, 4.0, 6.0), 0.0, 0.0, Kind::Solid);
    for (boxes, seat, shoots) in [(vec![], 1, true), (vec![], 0, false), (vec![wall], 1, false)] {
        let mut s = Street::new(boxes);
        let (officer, driver) = (s.person(Role::Officer, 0.0, 0.0), s.person(Role::Officer, 0.0, 0.0));
        let own = s.car(Vec3::ZERO, 0.0, &[(officer, seat), (driver, 1 - seat)]);
        // The player drives past on the right.
        let player = s.player;
        s.car(Vec3::new(-10.0, 0.0, 1.0), 0.0, &[(player, 0)]);
        let mut cars = s.app.world().resource::<Messages<ShotCar>>().get_cursor_current();
        let mut fired = s.app.world().resource::<Messages<Fired>>().get_cursor_current();
        let mut shots = 0;
        for _ in 0..200 {
            s.send(Attack { who: officer, target: Vec3::new(-10.0, 0.9, 1.0), skill: 0.8 });
            s.run(0.02);
            shots += fired.read(s.app.world().resource::<Messages<Fired>>()).filter(|f| f.by == officer).count();
            assert!(cars.read(s.app.world().resource::<Messages<ShotCar>>()).all(|c| c.car != own));
        }
        assert_eq!(shots > 3, shoots, "{shots} shots from seat {seat}");
        assert_eq!(s.app.world().get::<Health>(player).unwrap().armour < 40.0, shoots);
        assert_eq!(s.health(driver), 100.0);
    }
}

impl Street {
    /// Gives the player something and takes it into the hand.
    fn arm(&mut self, weapon: &str, rounds: u32) {
        self.send(GiveWeapon { who: self.player, weapon: weapon.into(), rounds });
        self.run(0.04);
        let mut me = self.app.world_mut().get_mut::<Combatant>(self.player).unwrap();
        me.arms.draw(Some(weapon), 0.0);
        self.run(0.04);
    }
    fn held(&self) -> &Held {
        self.app.world().resource::<Held>()
    }
}

#[test]
fn everybody_else_knows_what_the_weapons_are() {
    use oc_contract::Hands;
    for w in &crate::weapons::WEAPONS {
        let hands = match (w.gun(), w.club()) {
            (Some(gun), _) if gun.one_hand => vec![Hands::Short],
            // The small machine gun is held in both hands, but goes through a window.
            (Some(_), _) => vec![Hands::Long, Hands::Short],
            (_, Some(_)) => vec![Hands::Melee],
            _ => vec![Hands::Thrown],
        };
        assert!(hands.contains(&Hands::of(w.id)), "{}", w.id);
    }
}

#[test]
fn number_keys_draw_but_not_in_a_menu_and_say_what_is_missing() {
    let mut s = Street::new(vec![]);
    let player = s.player;
    s.send(GiveWeapon { who: player, weapon: "rifle".into(), rounds: 30 });
    s.run(0.1);
    // One press, however long it is held.
    s.hold(&[Action::Weapon(3)]);
    s.run(0.3);
    assert_eq!(s.held().weapon, "pistol");
    s.hold(&[Action::Weapon(2)]);
    s.run(0.1);
    assert_eq!(s.held().weapon, "bat");
    for focus in [Focus::Menu, Focus::Play, Focus::Paused] {
        s.hold(&[Action::Weapon(6)]);
        s.app.world_mut().resource_mut::<Pressed>().focus = focus;
        s.run(0.1);
        assert_eq!(s.held().weapon, "bat", "{focus:?}");
    }
    s.hold(&[Action::Weapon(5)]);
    let said = s.watch(0.1, |n: &Notice| n.text.clone());
    assert_eq!((said, s.held().weapon.as_str()), (vec!["You carry none of those".into()], "bat"));
    // While the wheel is open a number points; letting go takes it.
    s.hold(&[Action::Wheel]);
    s.run(0.1);
    s.hold(&[Action::Wheel, Action::Weapon(6)]);
    s.run(0.1);
    assert_eq!((s.app.world().resource::<WheelNow>().0.unwrap().at, s.held().weapon.as_str()), (5, "bat"));
    s.hold(&[]);
    s.run(0.1);
    assert_eq!(s.held().weapon, "rifle");
    // In a car only what fits out of the window.
    s.car(Vec3::ZERO, 0.0, &[(player, 0)]);
    s.run(0.1);
    s.hold(&[Action::Weapon(3)]);
    s.run(0.1);
    assert_eq!(s.held().weapon, "pistol");
    s.hold(&[Action::Weapon(6)]);
    let said = s.watch(0.1, |n: &Notice| n.text.clone());
    assert_eq!((said, s.held().weapon.as_str()), (vec!["Not out of the window".into()], "pistol"));
}

#[test]
fn the_wheel_brings_a_grenade_that_goes_off_while_others_run() {
    let mut s = Street::new(vec![]);
    s.send(GiveWeapon { who: s.player, weapon: "grenade".into(), rounds: 2 });
    s.run(0.04);
    s.hold(&[Action::Wheel]);
    // Up and to the left lies what is thrown; the wheel keeps the look for itself.
    s.app.world_mut().resource_mut::<Pressed>().look = Vec2::new(-0.2, 0.2);
    s.run(0.1);
    let open = s.app.world().resource::<WheelNow>().0.expect("open");
    assert_eq!((open.at, open.fields[7].unwrap().id, s.app.world().resource::<Pressed>().look), (7, "grenade", Vec2::ZERO));
    s.hold(&[]);
    s.run(0.6);
    assert_eq!((s.held().weapon.as_str(), s.held().loaded), ("grenade", 2));
    assert!(s.app.world().resource::<WheelNow>().0.is_none());

    s.hold(&[Action::Aim]);
    s.run(0.5);
    let arc = s.app.world().resource::<Aimed>().0.expect("an arc while aiming");
    assert!(arc.count > 3 && (8.0..30.0).contains(&arc.end.expect("it comes down").z), "{arc:?}");
    let passer = s.person(Role::Civilian, arc.end.unwrap().z + 4.0, 0.0);
    let from = s.app.world().get::<Body>(passer).unwrap().at;
    s.hold(&[Action::Fire]);
    let blasts = s.watch(4.0, |b: &Blast| (b.by, b.size));
    assert_eq!(blasts, [(Some(s.player), 0.6)]);
    assert_eq!(s.held().loaded, 1);
    let ran = s.app.world().get::<Body>(passer).unwrap().at.distance(from);
    assert!(ran > 3.0, "{ran} m");
}

#[test]
fn the_stunner_puts_down_and_hurts_nobody() {
    let mut s = Street::new(vec![]);
    s.arm("taser", 4);
    let victim = s.person(Role::Civilian, 5.0, 0.0);
    s.hold(&[Action::Aim]);
    s.run(0.8);
    s.hold(&[Action::Aim, Action::Fire]);
    let heard = s.watch(0.4, |a: &Alarm| (a.kind, a.reach));
    assert!(heard.iter().filter(|a| a.0 == AlarmKind::Gunshot).all(|a| a.1 < 10.0), "{heard:?}");
    let act = |s: &Street| *s.app.world().get::<Act>(victim).unwrap();
    assert_eq!((s.health(victim), act(&s)), (100.0, Act::Limp));
    s.hold(&[]);
    s.run(8.0);
    assert_ne!(act(&s), Act::Limp, "it wears off");
}

#[test]
fn a_silencer_is_fitted_once_and_heard() {
    let mut s = Street::new(vec![]);
    s.person(Role::Civilian, 30.0, 0.0);
    assert!(s.app.world().resource::<Fits>().silencer.is_some());
    s.arm("silencer", 0);
    s.arm("pistol", 0);
    assert!(s.app.world().resource::<Fits>().silencer.is_none(), "no second one, and the bat takes none");
    let reach = s.app.world().get::<Muffled>(s.player).expect("it is quiet").0;
    s.hold(&[Action::Aim]);
    s.run(0.8);
    s.hold(&[Action::Aim, Action::Fire]);
    let heard = s.watch(0.3, |a: &Alarm| (a.kind, a.reach));
    assert!(heard.contains(&(AlarmKind::Gunshot, reach)) && reach < 25.0, "{heard:?}");
}

#[test]
fn the_lamp_on_a_gun_burns_until_it_is_switched_off_and_is_saved() {
    let mut s = Street::new(vec![]);
    let me = s.player;
    let shines = |s: &Street| s.app.world().get::<Shines>(me).is_some();
    let shows = |s: &Street| s.app.world().get::<Fitted>(me).unwrap().0;
    s.arm("rifle", 0);
    s.send(GiveWeapon { who: me, weapon: "sight".into(), rounds: 0 });
    s.run(0.1);
    assert_eq!((shines(&s), shows(&s)), (false, "rifle-sight"));
    s.send(GiveWeapon { who: me, weapon: "lamp".into(), rounds: 0 });
    let told = s.watch(0.1, |h: &Hint| h.id.clone());
    assert_eq!((shines(&s), shows(&s), told), (true, "rifle-sight-lamp", vec!["gun-lamp".into()]));
    // The next ones go on other guns, or on none.
    let fits = *s.app.world().resource::<Fits>();
    assert!(fits.sight.is_none() && fits.lamp.is_some_and(|name| name != s.held().name));
    // The key, however long it is held; and another gun has no lamp.
    s.hold(&[Action::Headlights]);
    s.run(0.3);
    assert!(!shines(&s) && shows(&s) == "rifle-sight-lamp");
    s.hold(&[Action::Headlights]);
    s.run(0.1);
    assert!(shines(&s));
    s.hold(&[Action::Weapon(3)]);
    s.run(0.1);
    assert!(!shines(&s) && s.held().weapon == "pistol");
    s.hold(&[Action::Headlights]);
    s.run(0.1);
    s.hold(&[Action::Weapon(6)]);
    s.run(0.1);
    assert!(shines(&s), "the key did nothing without a lamp in hand");
    s.send(Saving);
    s.run(0.04);
    s.app.world_mut().get_mut::<Combatant>(me).unwrap().arms.clear();
    s.run(0.04);
    assert!(!shines(&s));
    s.send(Restored);
    s.run(0.1);
    assert_eq!((shines(&s), shows(&s)), (true, "rifle-sight-lamp"));
}

#[test]
fn a_save_keeps_every_round_of_a_larger_magazine_and_an_empty_gun_empty() {
    let mut s = Street::new(vec![]);
    s.arm("shotgun", 0);
    s.app.world_mut().get_mut::<Combatant>(s.player).unwrap().arms.load("shotgun", 0);
    s.arm("pistol", 0);
    s.send(GiveWeapon { who: s.player, weapon: "magazine".into(), rounds: 0 });
    s.run(0.04);
    s.arm("pistol", 500);
    let rounds = |s: &Street, id: &str| {
        let arms = &s.app.world().get::<Combatant>(s.player).unwrap().arms;
        arms.all().iter().find(|c| c.weapon.id == id).map(|c| c.rounds.loaded + c.rounds.spare)
    };
    let had = rounds(&s, "pistol").unwrap();
    assert!(had > 120, "more than a plain pistol has room for: {had}");
    s.send(Saving);
    s.run(0.04);
    s.app.world_mut().get_mut::<Combatant>(s.player).unwrap().arms.clear();
    s.send(Restored);
    s.run(0.04);
    assert_eq!((rounds(&s, "pistol"), rounds(&s, "shotgun")), (Some(had), Some(0)));
    assert_eq!((s.held().weapon.as_str(), s.held().loaded), ("pistol", 24));
}

#[test]
fn nobody_is_busted_with_a_gun_in_the_hand() {
    let mut s = Street::new(vec![]);
    s.arm("pistol", 0);
    s.hold(&[Action::Aim]);
    s.run(0.8);
    assert!(s.held().aiming && s.app.world().get::<Wields>(s.player).unwrap().0 == "pistol");
    s.send(Cuffed { who: s.player });
    s.run(0.06);
    // Still aiming and firing, long before the screen is dark.
    s.hold(&[Action::Aim, Action::Fire]);
    let shots = s.watch(1.0, |f: &Fired| f.by).len();
    assert_eq!((s.held().weapon.as_str(), s.held().aiming, shots), ("", false, 0));
    assert_eq!(s.app.world().get::<Wields>(s.player).unwrap().0, "");
}

#[test]
fn the_shops_are_told_what_there_is_room_for() {
    let mut s = Street::new(vec![]);
    s.arm("bat", 0);
    s.arm("grenade", 2);
    s.arm("launcher", 2);
    let room = |s: &Street, id: &str| s.app.world().resource::<Fits>().room.iter().flatten().find(|r| r.0 == id).map(|r| r.1);
    assert_eq!((room(&s, "bat"), room(&s, "grenade"), room(&s, "launcher"), room(&s, "rifle")), (Some(0), Some(4), Some(4), None));
    // What is said to fit is what is taken, to the last one.
    s.arm("launcher", 4);
    s.arm("grenade", 4);
    assert_eq!((s.held().loaded, room(&s, "grenade"), room(&s, "launcher")), (6, Some(0), Some(0)));
    assert!(crate::weapons::WEAPONS.len() <= Fits::default().room.len(), "a place for each weapon there is");
}

// ---- what others throw --------------------------------------------------------------------------------------------------

impl Street {
    fn wanted(&mut self, stars: u8) {
        self.app.insert_resource(Wanted { stars, seen: true, ..default() });
    }

    /// Somebody of one side, without a weapon.
    fn member(&mut self, owner: &'static str, z: f32) -> Entity {
        let who = self.person(Role::Civilian, z, std::f32::consts::PI);
        self.app.world_mut().entity_mut(who).insert(Owner(owner));
        who
    }

    /// `who` attacks all the time while the player goes at `speed`: when somebody shouted, and when the first thing flew.
    fn siege(&mut self, who: Entity, seconds: f64, speed: f32) -> (Vec<f64>, Option<f64>) {
        let mut cursor = self.app.world().resource::<Messages<Say>>().get_cursor_current();
        let mut flying = self.app.world_mut().query::<&throw::Missile>();
        let (mut said, mut flew) = (vec![], None);
        for i in 0..(seconds * 50.0) as u32 {
            let mut me = self.app.world_mut().get_mut::<Body>(self.player).unwrap();
            me.at.x += speed * 0.02;
            let target = me.at;
            self.send(Attack { who, target, skill: 0.0 });
            self.run(0.02);
            let now = f64::from(i) * 0.02;
            let lines = cursor.read(self.app.world().resource::<Messages<Say>>());
            said.extend(lines.filter(|l| l.kind == Spoken::Warning).map(|_| now));
            if flew.is_none() && flying.iter(self.app.world()).next().is_some() {
                flew = Some(now);
            }
        }
        (said, flew)
    }

    /// Something of somebody else's comes down beside the player.
    fn drop(&mut self, thing: Thing, by: Entity, z: f32) {
        let (at, velocity) = (Vec3::new(0.0, 0.8, z), Vec3::NEG_Y * 0.5);
        self.send(throw::Launch { thing, at, velocity, by, own: None, harm: 0.0, fuse: None, mark: Some(Vec3::ZERO) });
    }
}

#[test]
fn they_warn_before_they_throw_and_only_at_who_stays() {
    // The police only over a wall, for who can be seen can be shouted at.
    let wall = || Obb::new(Vec3::new(0.0, 1.0, 1.8), Vec3::new(12.0, 2.0, 0.3), 0.0, 0.0, Kind::Solid);
    for (owner, stars, z, walls, after) in
        [("police", 3, 13.8, vec![wall()], 10.0), ("army", 5, 20.0, vec![], 9.0), ("hideouts", 0, 12.0, vec![], 8.0)]
    {
        let street = |bystander: bool| {
            let mut s = Street::new(walls.clone());
            s.wanted(stars);
            let who = s.member(owner, z);
            if bystander {
                s.person(Role::Civilian, -4.0, 0.0);
            }
            (s, who)
        };
        let (mut s, who) = street(false);
        let (said, flew) = s.siege(who, after + 4.0, 0.0);
        assert_eq!(said.len(), 1, "{owner} {said:?}");
        assert!(said[0] > after - 0.3, "{owner} {said:?}");
        let ahead = flew.expect(owner) - said[0];
        assert!((1.2..1.6).contains(&ahead), "{owner}: {ahead} s");

        let (mut s, who) = street(false);
        assert_eq!(s.siege(who, after + 4.0, 2.5), (vec![], None), "{owner}: who walks on is left alone");
        let (mut s, who) = street(true);
        assert_eq!(s.siege(who, after + 4.0, 0.0), (vec![], None), "{owner}: somebody stands beside the player");
    }
}

#[test]
fn the_police_have_no_gas_for_two_stars_nor_for_who_is_in_the_open() {
    let wall = Obb::new(Vec3::new(0.0, 1.0, 1.8), Vec3::new(12.0, 2.0, 0.3), 0.0, 0.0, Kind::Solid);
    for (stars, walls) in [(2, vec![wall]), (3, vec![])] {
        let mut s = Street::new(walls);
        s.wanted(stars);
        let who = s.member("police", 13.8);
        assert_eq!(s.siege(who, 13.0, 0.0), (vec![], None), "{stars} stars");
    }
}

#[test]
fn gas_waits_until_the_smoke_of_the_team_is_gone() {
    let wall = || Obb::new(Vec3::new(0.0, 1.0, 1.8), Vec3::new(12.0, 2.0, 0.3), 0.0, 0.0, Kind::Solid);
    let street = || {
        let mut s = Street::new(vec![wall()]);
        s.wanted(3);
        let who = s.member("police", 13.8);
        (s, who)
    };
    let gas = |s: &Street| s.app.world().resource::<GasOut>().0;
    let (mut s, who) = street();
    s.app.insert_resource(TeamSmoke(true));
    assert_eq!(s.siege(who, 12.0, 0.0), (vec![], None));
    assert!(!gas(&s));
    s.app.insert_resource(TeamSmoke(false));
    assert_eq!(s.siege(who, 1.2, 0.0).0.len(), 1, "as soon as it is gone");
    assert!(gas(&s), "from the shout on");
    // The team threw in the same moment.
    s.app.insert_resource(TeamSmoke(true));
    assert_eq!(s.siege(who, 3.0, 0.0), (vec![], None));
    assert!(!gas(&s));
}

#[test]
fn gas_drives_everybody_out_and_passes() {
    let mut s = Street::new(vec![]);
    let passer = s.person(Role::Civilian, 4.0, 0.0);
    let thrower = s.member("police", -30.0);
    s.drop(Thing::Gas, thrower, 1.5);
    s.run(6.0);
    let level = |s: &Street| s.app.world().resource::<Choked>().0;
    let health = s.health(s.player);
    assert!(level(&s) == 1.0 && (85.0..98.0).contains(&health), "{} {health}", level(&s));
    assert!(s.app.world().get::<Body>(passer).unwrap().at.z > 6.5, "the passer-by ran");
    assert_eq!(s.health(passer), 100.0);
    s.app.world_mut().get_mut::<Body>(s.player).unwrap().at.z = -15.0;
    s.run(4.0);
    assert_eq!(level(&s), 0.0);
    assert!(s.health(s.player) > health - 7.0);
}

#[test]
fn a_grenade_is_thrown_back() {
    let mut s = Street::new(vec![]);
    s.app.init_resource::<Prompt>();
    let foe = s.member("army", -30.0);
    s.drop(Thing::Grenade, foe, 1.2);
    s.run(1.0);
    assert_eq!(s.app.world().resource::<Prompt>().text, "E  THROW IT BACK");
    assert!(s.app.world().resource::<Incoming>().0[0].is_some());
    s.hold(&[Action::Interact]);
    s.run(0.02);
    assert!(s.app.world().resource::<Pressed>().down.is_empty(), "no door opens by the same key");
    s.hold(&[]);
    s.run(0.04);
    assert!(s.app.world().resource::<Incoming>().0[0].is_none(), "it is no danger to the player any more");
    let me = s.player;
    let blasts = s.watch(4.0, |b: &Blast| (b.by, b.at.z));
    assert!(matches!(blasts[..], [(Some(by), z)] if by == me && z > 8.0), "{blasts:?}");
}

#[test]
fn a_shot_sets_off_a_grenade_in_the_air() {
    let mut s = Street::new(vec![]);
    let foe = s.member("army", -30.0);
    s.hold(&[Action::Aim]);
    s.run(0.8);
    s.send(throw::Launch {
        thing: Thing::Grenade,
        at: Vec3::new(0.0, 1.8, 9.0),
        velocity: Vec3::Y * 0.2,
        by: foe,
        own: None,
        harm: 0.0,
        fuse: None,
        mark: None,
    });
    s.hold(&[Action::Aim, Action::Fire]);
    let me = s.player;
    let blasts = s.watch(0.4, |b: &Blast| (b.by, b.at.y));
    assert!(matches!(blasts[..], [(Some(by), y)] if by == me && y > 1.0), "{blasts:?}");
}

#[test]
fn who_runs_from_an_arrest_is_warned_and_stunned() {
    for stops in [false, true] {
        let mut s = Street::new(vec![]);
        s.wanted(1);
        let officer = s.person(Role::Officer, 6.0, std::f32::consts::PI);
        s.app.world_mut().entity_mut(officer).insert(Owner("police"));
        let run = |s: &mut Street, speed: f32| s.app.world_mut().get_mut::<Body>(s.player).unwrap().velocity = Vec3::X * speed;
        run(&mut s, 4.0);
        let warned = s.watch(1.6, |l: &Say| l.kind);
        assert_eq!(warned, [Spoken::Force]);
        assert_eq!(s.act(s.player), Act::Move, "not yet");
        if stops {
            run(&mut s, 0.0);
        }
        let shots = s.watch(2.8, |f: &Fired| f.by);
        let held = s.app.world().get::<Combatant>(officer).unwrap().arms.held().map(|c| c.weapon.id);
        assert_ne!(held, Some("taser"), "it is put away again");
        if stops {
            assert!(shots.is_empty() && s.act(s.player) == Act::Move);
        } else {
            assert!(shots.contains(&officer) && s.act(s.player) == Act::Limp, "{shots:?} {:?}", s.act(s.player));
        }
        assert_eq!(s.health(s.player), 100.0);
    }
}

#[test]
fn the_officer_with_the_stunner_speaks_the_warning() {
    let mut s = Street::new(vec![]);
    s.wanted(1);
    let officer = s.person(Role::Officer, 6.0, std::f32::consts::PI);
    s.app.world_mut().entity_mut(officer).insert(Owner("police"));
    s.app.world_mut().get_mut::<Body>(s.player).unwrap().velocity = Vec3::X * 4.0;
    assert_eq!(s.watch(1.6, |u: &Utter| (u.who, u.what)), [(officer, Cue::Stop)]);
}

#[test]
fn who_stays_out_of_reach_is_warned_and_stunned_down() {
    for comes_down in [false, true] {
        let mut s = Street::new(vec![]);
        s.wanted(2);
        let officer = s.person(Role::Officer, 4.5, std::f32::consts::PI);
        s.app.world_mut().entity_mut(officer).insert(Owner("police"));
        s.app.world_mut().get_mut::<Body>(s.player).unwrap().at.y = 1.96;
        assert!(s.watch(1.0, |l: &Say| l.kind).is_empty(), "standing there is not enough");
        s.app.insert_resource(OutOfReach(true));
        assert_eq!(s.watch(0.8, |l: &Say| l.kind), [Spoken::Force]);
        assert_eq!(s.act(s.player), Act::Move, "not yet");
        s.app.insert_resource(OutOfReach(!comes_down));
        let shots = s.watch(2.6, |f: &Fired| f.by);
        if comes_down {
            assert!(shots.is_empty() && s.act(s.player) == Act::Move);
        } else {
            assert_eq!((shots, s.act(s.player)), (vec![officer], Act::Limp));
            let slides = s.app.world().get::<Body>(s.player).unwrap().velocity;
            assert!(slides.z > 4.0, "towards the officer: {slides}");
        }
        assert_eq!(s.health(s.player), 100.0);
    }
}

#[test]
fn the_glass_sways_until_the_breath_is_held() {
    let mut s = Street::new(vec![]);
    s.arm("marksman", 5);
    s.hold(&[Action::Aim]);
    s.run(1.5);
    let through = |s: &Street| (s.app.world().resource::<Scope>().0.is_some(), s.app.world().resource::<Breathing>().0);
    let (seen, breath) = through(&s);
    assert!(seen && breath.is_some_and(|b| !b.held && b.left == 1.0), "{breath:?}");
    let way = |s: &mut Street| s.watch(1.0, |t: &TurnView| Vec2::new(t.yaw, t.pitch).length()).iter().sum::<f32>();
    let free = way(&mut s);
    s.hold(&[Action::Aim, Action::Run]);
    s.run(1.0);
    let still = way(&mut s);
    assert!(free > 0.0005 && still < free * 0.5, "{free} and {still}");
    assert!(through(&s).1.is_some_and(|b| b.held && b.left < 0.7));
    s.hold(&[]);
    s.run(0.1);
    assert_eq!(through(&s), (false, None));
}

impl Street {
    fn all<T: Component>(&mut self) -> usize {
        self.app.world_mut().query::<&T>().iter(self.app.world()).count()
    }
}

#[test]
fn a_change_of_hands_calls_the_throw_off() {
    for changes in [true, false] {
        let mut s = Street::new(vec![]);
        s.arm("smoke", 2);
        s.arm("grenade", 2);
        s.run(1.0);
        s.hold(&[Action::Fire]);
        s.run(0.1);
        if changes {
            s.app.world_mut().get_mut::<Combatant>(s.player).unwrap().arms.draw(Some("smoke"), 0.0);
        }
        let flew = s.watch(0.6, |l: &throw::Launch| l.thing);
        let left = |s: &Street, id: &str| {
            let me = s.app.world().get::<Combatant>(s.player).unwrap();
            me.arms.all().iter().find(|c| c.weapon.id == id).map(|c| c.rounds.loaded + c.rounds.spare)
        };
        if !changes {
            assert_eq!((flew, left(&s, "grenade")), (vec![Thing::Grenade], Some(1)));
            continue;
        }
        assert_eq!((flew, left(&s, "grenade"), left(&s, "smoke")), (vec![], Some(2), Some(2)));
        // The next press throws what is in the hand now.
        s.hold(&[Action::Fire]);
        assert_eq!(s.watch(0.6, |l: &throw::Launch| l.thing), [Thing::Smoke]);
        assert_eq!((left(&s, "grenade"), left(&s, "smoke")), (Some(2), Some(1)));
    }
}

#[test]
fn the_smoke_of_the_old_game_is_gone_in_the_loaded_one() {
    let mut s = Street::new(vec![]);
    let foe = s.member("police", -30.0);
    s.drop(Thing::Smoke, foe, 14.0);
    s.drop(Thing::Gas, foe, 20.0);
    s.run(3.0);
    s.drop(Thing::Bottle, foe, 26.0);
    s.drop(Thing::Grenade, foe, 32.0);
    s.run(0.8);
    let there =
        |s: &mut Street| (s.all::<wants::SmokeCloud>(), s.all::<wants::GasCloud>(), s.all::<wants::Burns>(), s.all::<wants::Flies>());
    assert_eq!(there(&mut s), (1, 1, 1, 1));
    s.send(Restored);
    s.run(0.04);
    assert_eq!(there(&mut s), (0, 0, 0, 0));
    assert!(s.watch(3.0, |b: &Blast| b.at).is_empty(), "nor does its grenade go off");
}

#[test]
fn a_flare_high_on_a_wall_does_not_light_the_street_below() {
    let wall = Obb::new(Vec3::new(0.0, 10.0, 10.0), Vec3::new(12.0, 20.0, 0.3), 0.0, 0.0, Kind::Solid);
    for (height, burns) in [(9.0, false), (0.8, true)] {
        let mut s = Street::new(vec![wall]);
        // At the foot of the wall, where the fire would be.
        s.app.world_mut().get_mut::<Body>(s.player).unwrap().at.z = 9.4;
        s.send(throw::Launch {
            thing: Thing::Ball,
            at: Vec3::new(0.0, height, 4.0),
            velocity: Vec3::Z * 46.0,
            by: s.player,
            own: None,
            harm: 0.0,
            fuse: None,
            mark: None,
        });
        let hurts = s.watch(2.0, |h: &Hurt| h.how);
        assert_eq!(hurts.contains(&Harm::Fire), burns, "{height} m up: {hurts:?}");
        assert_eq!(s.all::<wants::Flies>(), 1, "it still lies there and shines");
    }
}

#[test]
fn each_new_missile_takes_the_place_of_another_old_one() {
    let mut s = Street::new(vec![]);
    let by = s.player;
    let launch = |thing| throw::Launch {
        thing,
        at: Vec3::new(0.0, 60.0, 0.0),
        velocity: Vec3::ZERO,
        by,
        own: None,
        harm: 0.0,
        fuse: Some(30.0),
        mark: None,
    };
    for i in 0..14 {
        s.send(launch(if i < 3 { Thing::Smoke } else { Thing::Grenade }));
        s.run(0.02);
    }
    let there = |s: &mut Street| {
        let mut all = s.app.world_mut().query::<&wants::Flies>();
        [Thing::Smoke, Thing::Grenade, Thing::Flare].map(|t| all.iter(s.app.world()).filter(|f| f.0 == t).count())
    };
    assert_eq!(there(&mut s), [3, 11, 0]);
    for _ in 0..3 {
        s.send(launch(Thing::Flare));
    }
    s.run(0.02);
    assert_eq!(there(&mut s), [0, 11, 3], "the three oldest went");
    // More than may be there at all.
    for _ in 0..20 {
        s.send(launch(Thing::Smoke));
    }
    s.run(0.02);
    assert_eq!(there(&mut s), [14, 0, 0]);
}

#[test]
fn who_is_stunned_in_a_car_hangs_in_the_seat_until_it_wears_off() {
    let mut s = Street::new(vec![]);
    let (driver, other) = (s.person(Role::Civilian, 6.0, 0.0), s.person(Role::Civilian, 6.0, 0.0));
    s.car(Vec3::Z * 6.0, 0.0, &[(driver, 0), (other, 1)]);
    s.run(0.1);
    // Even one who has just put the hands up.
    *s.app.world_mut().get_mut::<Act>(driver).unwrap() = Act::HandsUp;
    let until = s.app.world().resource::<Clock>().seconds + 1.0;
    s.app.world_mut().get_mut::<Combatant>(driver).unwrap().sleep_until(until);
    s.run(0.1);
    assert_eq!((s.act(driver), s.act(other)), (Act::Limp, Act::Sit));
    s.run(0.8);
    assert_eq!(s.act(driver), Act::Limp);
    s.run(0.2);
    assert_eq!(s.act(driver), Act::Sit);
}

// ---- what a reading of it found -----------------------------------------------------------------------------------------

impl Street {
    /// Somebody of a gang who has just shouted and holds the bottle.
    fn shouted(&mut self) -> Entity {
        let who = self.member("hideouts", 12.0);
        let (said, flew) = self.siege(who, 8.8, 0.0);
        assert_eq!((said.len(), flew), (1, None));
        assert_eq!(self.app.world().get::<Combatant>(who).unwrap().arms.all().len(), 1);
        who
    }
    fn warnings(&mut self, seconds: f32) -> usize {
        self.watch(seconds, |l: &Say| l.kind).into_iter().filter(|k| *k == Spoken::Warning).count()
    }
}

#[test]
fn gas_and_fire_do_not_go_through_a_wall() {
    // A wall as high as a room, a low one, none.
    for (high, holds) in [(3.0, true), (0.7, false), (0.0, false)] {
        let wall = |z: f32| Obb::new(Vec3::new(0.0, high / 2.0, z), Vec3::new(12.0, high, 0.2), 0.0, 0.0, Kind::Solid);
        let walls = |z: f32| if high > 0.0 { vec![wall(z)] } else { vec![] };
        let mut s = Street::new(walls(1.5));
        let foe = s.member("police", -30.0);
        s.drop(Thing::Gas, foe, 3.0);
        s.run(5.0);
        assert_eq!(s.app.world().resource::<Choked>().0 == 0.0, holds, "gas, a wall of {high} m");
        assert_eq!(s.health(s.player) == 100.0, holds, "gas, a wall of {high} m");

        let mut s = Street::new(walls(0.45));
        let foe = s.member("hideouts", -30.0);
        s.drop(Thing::Bottle, foe, 0.8);
        s.run(2.0);
        assert_eq!(s.health(s.player) == 100.0, holds, "fire, a wall of {high} m");
    }
}

#[test]
fn a_throw_is_called_off_when_the_player_is_gone_or_another_game_comes() {
    for loads in [true, false] {
        let mut s = Street::new(vec![]);
        let who = s.shouted();
        if loads {
            s.send(Restored);
        } else {
            s.send(Hurt { who: s.player, by: None, amount: 500.0, how: Harm::Fall, at: Vec3::ZERO, push: Vec3::ZERO });
        }
        assert!(s.watch(3.0, |l: &throw::Launch| l.thing).is_empty(), "loads: {loads}");
        assert!(s.app.world().get::<Combatant>(who).unwrap().arms.all().is_empty(), "the bottle is not left in the hand");
        assert_eq!(*s.app.world().resource::<Incoming>(), Incoming::default());
    }
}

#[test]
fn a_game_loaded_from_the_pause_menu_calls_a_throw_off_too() {
    let mut s = Street::new(vec![]);
    let who = s.shouted();
    s.app.world_mut().resource_mut::<Pressed>().focus = Focus::Paused;
    s.send(Restored);
    s.run(0.1);
    s.app.world_mut().resource_mut::<Pressed>().focus = Focus::Game;
    assert!(s.watch(3.0, |l: &throw::Launch| l.thing).is_empty());
    assert!(s.app.world().get::<Combatant>(who).unwrap().arms.all().is_empty());
}

#[test]
fn nobody_throws_at_the_place_where_the_player_died() {
    let mut s = Street::new(vec![]);
    let who = s.member("hideouts", 12.0);
    assert_eq!(s.siege(who, 6.0, 0.0), (vec![], None));
    s.send(Hurt { who: s.player, by: None, amount: 500.0, how: Harm::Fall, at: Vec3::ZERO, push: Vec3::ZERO });
    assert_eq!(s.warnings(12.0), 0);
    assert!(s.app.world().get::<Dead>(s.player).is_none(), "back for long");
}

#[test]
fn who_is_pushed_away_or_falls_does_not_throw_from_the_old_place() {
    for dies in [true, false] {
        let mut s = Street::new(vec![]);
        let who = s.shouted();
        if dies {
            s.send(Hurt { who, by: None, amount: 500.0, how: Harm::Fall, at: Vec3::ZERO, push: Vec3::ZERO });
        } else {
            s.app.world_mut().get_mut::<Body>(who).unwrap().at.x += 3.0;
        }
        assert!(s.watch(2.0, |l: &throw::Launch| l.thing).is_empty(), "dies: {dies}");
        // Medics may bring them round.
        assert!(s.app.world().get::<Combatant>(who).unwrap().arms.all().is_empty(), "dies: {dies}");
    }
}

#[test]
fn a_shot_does_not_set_off_what_was_just_thrown_back() {
    let mut s = Street::new(vec![]);
    let foe = s.member("army", -30.0);
    s.drop(Thing::Grenade, foe, 1.2);
    s.run(1.0);
    s.hold(&[Action::Interact]);
    s.run(0.02);
    s.hold(&[]);
    s.run(0.36);
    let shoot = |s: &mut Street| {
        let mut flying = s.app.world_mut().query_filtered::<&Transform, With<wants::Flies>>();
        let at = flying.single(s.app.world()).unwrap().translation;
        s.send(Fired { by: s.player, from: at - Vec3::Z, to: at + Vec3::Z * 4.0, hit: None });
        s.watch(0.04, |b: &Blast| b.by)
    };
    assert!(shoot(&mut s).is_empty(), "it has just left the hand");
    s.run(0.36);
    assert_eq!(shoot(&mut s), [Some(s.player)], "farther away it is a target like any other");
}

#[test]
fn hands_that_are_up_pick_up_nothing() {
    for up in [true, false] {
        let mut s = Street::new(vec![]);
        let foe = s.member("army", -30.0);
        s.drop(Thing::Grenade, foe, 1.2);
        s.run(1.0);
        if up {
            *s.app.world_mut().get_mut::<Act>(s.player).unwrap() = Act::HandsUp;
        }
        s.hold(&[Action::Interact]);
        s.run(0.02);
        assert_eq!(s.app.world().resource::<Pressed>().down.contains(&Action::Interact), up, "the key is left for others");
    }
}

/// The crews of ambulances, fire engines and tow trucks, on foot and at the wheel. The driver of an ambulance could not be shot.
#[test]
fn a_service_crew_is_hurt_like_anybody_else() {
    for role in [Role::Medic, Role::Firefighter, Role::Civilian] {
        for seated in [false, true] {
            let mut s = Street::new(vec![]);
            let who = s.person(role, 10.0, 0.0);
            if seated {
                // The ambulance stands across, the driver on this side: where core has the hips of somebody in that seat.
                let (yaw, hips) = (std::f32::consts::FRAC_PI_2, Vec3::new(0.0, 1.02, 10.0));
                let at = hips.with_y(0.0) - crate::trace::forward(yaw) * 1.2 - crate::trace::left(yaw) * 0.5;
                let car = s.car(at, yaw, &[(who, 0)]);
                s.app.world_mut().get_mut::<Body>(car).unwrap().half = Vec3::new(1.1, 1.475, 3.15);
                s.app.world_mut().get_mut::<Body>(who).unwrap().at = hips;
            }
            s.hold(&[Action::Aim]);
            s.run(0.8);
            s.hold(&[Action::Aim, Action::Fire]);
            let crimes = s.crimes(0.6);
            assert!(s.health(who) < 100.0, "{role:?}, seated {seated}: not hurt");
            assert!(crimes.contains(&CrimeKind::Assault), "{role:?}, seated {seated}: {crimes:?}");
            s.send(Hurt { who, by: Some(s.player), amount: 200.0, how: Harm::Shot, at: Vec3::ZERO, push: Vec3::Z });
            let crimes = s.crimes(0.2);
            assert!(s.app.world().get::<Dead>(who).is_some() && crimes.contains(&CrimeKind::Murder), "{role:?}, seated {seated}");
        }
        // By hand, and by a car.
        let mut s = Street::new(vec![]);
        let who = s.person(role, 1.1, std::f32::consts::PI);
        s.hold(&[Action::Melee]);
        assert_eq!((s.crimes(0.6), s.health(who)), (vec![CrimeKind::Assault], 89.0), "{role:?}");
        let vehicle = Vehicle { seats: [Some(s.player), None, None, None], ..default() };
        let body = Body { velocity: Vec3::Z * 8.0, half: Vec3::new(0.9, 0.7, 2.1), ..default() };
        let car = s.app.world_mut().spawn((vehicle, body)).id();
        s.send(Struck { who, car, speed: 8.0, at: Vec3::ZERO });
        s.run(0.1);
        assert!(s.health(who) < 60.0 && s.act(who) == Act::Limp, "{role:?}: {}", s.health(who));
    }
}

#[test]
fn what_another_machine_keeps_loses_no_health_here_and_its_car_hurts_nobody() {
    let mut s = Street::new(vec![]);
    let afar = s.person(Role::Civilian, 12.0, 0.0);
    s.app.world_mut().entity_mut(afar).insert(Owner(AFAR));
    let by = Some(s.player);
    s.send(Hurt { who: afar, by, amount: 500.0, how: Harm::Shot, at: Vec3::ZERO, push: Vec3::Z });
    let crimes = s.crimes(0.2);
    // The blow is a crime here; the health is for its keeper to take.
    assert_eq!((s.health(afar), crimes), (100.0, vec![CrimeKind::Assault]));
    assert!(s.app.world().get::<Dead>(afar).is_none());

    // A car kept elsewhere says for itself whom it hits.
    let mine = s.person(Role::Civilian, 20.0, 0.0);
    let body = Body { velocity: Vec3::Z * 8.0, half: Vec3::new(0.9, 0.7, 2.1), ..default() };
    let car = s.app.world_mut().spawn((Vehicle::default(), body, Owner(AFAR))).id();
    s.send(Struck { who: mine, car, speed: 8.0, at: Vec3::ZERO });
    s.run(0.2);
    assert_eq!(s.health(mine), 100.0);
    // A car of this machine's reports its hit on a stand-in, to be sent to the keeper.
    let ours = s.app.world_mut().spawn((Vehicle::default(), body)).id();
    s.send(Struck { who: afar, car: ours, speed: 8.0, at: Vec3::ZERO });
    let hurt = s.watch(0.2, |h: &Hurt| h.who);
    assert!(hurt.contains(&afar), "{hurt:?}");

    // A friend who cannot be hurt is no victim.
    let friend = s.person(Role::Player, 30.0, 0.0);
    s.app.world_mut().entity_mut(friend).insert((Owner(AFAR), Shielded));
    s.send(Hurt { who: friend, by, amount: 20.0, how: Harm::Fist, at: Vec3::ZERO, push: Vec3::ZERO });
    assert!(s.crimes(0.2).is_empty());
}

/// From behind and unaware is how a takedown goes, which lays somebody down here and now: not a friend.
#[test]
fn a_friend_who_cannot_be_hurt_is_not_laid_down_from_behind() {
    for shielded in [true, false] {
        let mut s = Street::new(vec![]);
        let friend = s.person(Role::Player, 0.0, 1.0);
        s.app.world_mut().entity_mut(friend).insert(Owner(AFAR));
        if shielded {
            s.app.world_mut().entity_mut(friend).insert(Shielded);
        }
        s.run(0.5);
        s.hold(&[Action::Melee]);
        s.run(1.0);
        assert_ne!(s.act(friend), Act::Limp, "shielded {shielded}");
    }
}
