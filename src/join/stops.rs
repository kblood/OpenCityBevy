//! Traffic stops: traffic sees how the player drives, the police see whether a patrol was there. And while the player is in
//! their hands, the rivals of the missions keep off.

use crate::core::Between;
use bevy::prelude::*;
use oc_contract::*;
use oc_hud::wants::Settings;
use oc_missions::wants::{self as missions, Occupied};
use oc_police::wants as police;
use oc_traffic::{plugin::Traffic, wants as traffic};

pub struct StopsJoin;
impl Plugin for StopsJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (faults, spared, lines, caught).in_set(Between::Begin));
    }
}

fn faults(mut broke: MessageReader<traffic::BrokeRule>, mut tell: MessageWriter<police::BrokeRule>) {
    for b in broke.read() {
        let fault = match b.fault {
            traffic::Fault::RedLight => police::Fault::RedLight,
            traffic::Fault::Speeding => police::Fault::Speeding,
            traffic::Fault::Pavement => police::Fault::Pavement,
            traffic::Fault::WrongWay => police::Fault::WrongWay,
        };
        tell.write(police::BrokeRule { car: b.car, fault });
    }
}

/// What patrols and the cars of the missions see of the traffic lights, four times a second.
fn lines(
    traffic: Option<Res<Traffic>>,
    clock: Res<Clock>,
    mut patrols: ResMut<police::StopLines>,
    mut story: ResMut<missions::StopLines>,
    mut next: Local<f64>,
) {
    let Some(traffic) = traffic else { return };
    // After loading another game the clock may be behind.
    if (*next - 0.25..*next).contains(&clock.seconds) {
        return;
    }
    *next = clock.seconds + 0.25;
    patrols.0.clear();
    story.0.clear();
    for (at, way, [green, left]) in traffic.street.stop_lines() {
        patrols.0.push(police::StopLine { at, way, green });
        story.0.push(missions::StopLine { at, way, green, left });
    }
}

/// Whom no patrol stops: a player who has switched it off, works against the clock, or drives something with a siren.
fn spared(
    settings: Option<Res<Settings>>,
    occupied: Res<Occupied>,
    me: Query<&Seated, With<Player>>,
    cars: Query<&Vehicle>,
    mut spared: ResMut<police::NoStops>,
) {
    let model = me.iter().find_map(|s| cars.get(s.car).ok()).map(|v| v.model.as_str());
    let siren = model.and_then(oc_vehicles::facts::find).is_some_and(|f| f.siren());
    let off = settings.is_some_and(|s| !s.traffic_stops);
    spared.set_if_neq(police::NoStops(off || occupied.works || siren));
}

/// What the player had in their hand while their hands are up, and whether they have drawn something since.
#[derive(Default)]
struct HandsUp {
    weapon: Option<String>,
    drew: bool,
}

/// Whether the player has given up or an officer has hold of them. The police end it at once for whoever walks off, aims or fires. A
/// weapon that is only drawn they let pass; for the rivals of the missions it ends there too.
fn caught(
    police: Option<Res<police::PlayerHeld>>,
    hand: Option<Res<Held>>,
    mut hands: Local<HandsUp>,
    mut story: ResMut<missions::Caught>,
) {
    let police = police.map_or(police::PlayerHeld::default(), |p| *p);
    if !police.hands_up {
        *hands = HandsUp::default();
    } else if let Some(hand) = hand
        && hands.weapon.as_ref() != Some(&hand.weapon)
    {
        // What they gave up with does not count.
        hands.drew |= hands.weapon.is_some() && hand.harms();
        hands.weapon = Some(hand.weapon.clone());
    }
    story.set_if_neq(missions::Caught(police.by.is_some() || police.hands_up && !hands.drew));
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_traffic::{graph::Graph, signals::Demand};
    use serde_json::json;

    #[test]
    fn work_a_siren_and_the_setting_spare_the_player_and_a_fault_reaches_the_police() {
        let mut app = App::new();
        app.init_resource::<Settings>().init_resource::<Occupied>().init_resource::<police::NoStops>();
        app.add_message::<traffic::BrokeRule>().add_message::<police::BrokeRule>().add_systems(Update, (faults, spared));
        let car = app.world_mut().spawn(Vehicle { model: "mote_hatch".into(), ..Vehicle::default() }).id();
        app.world_mut().spawn((Player, Seated { car, seat: 0 }));
        let spared = |app: &mut App| {
            app.update();
            app.world().resource::<police::NoStops>().0
        };
        assert!(!spared(&mut app));
        app.world_mut().get_mut::<Vehicle>(car).unwrap().model = "police_saloon".into();
        assert!(spared(&mut app), "in a police car");
        app.world_mut().get_mut::<Vehicle>(car).unwrap().model = "mote_hatch".into();
        app.world_mut().resource_mut::<Occupied>().works = true;
        assert!(spared(&mut app), "in a race");
        app.world_mut().resource_mut::<Occupied>().works = false;
        app.world_mut().resource_mut::<Settings>().traffic_stops = false;
        assert!(spared(&mut app), "switched off");

        app.world_mut().write_message(traffic::BrokeRule { car, fault: traffic::Fault::WrongWay });
        app.update();
        let told: Vec<_> = app.world_mut().resource_mut::<Messages<police::BrokeRule>>().drain().map(|b| (b.car, b.fault)).collect();
        assert_eq!(told, [(car, police::Fault::WrongWay)]);
    }

    #[test]
    fn the_missions_know_when_the_player_gives_up_is_held_and_draws() {
        let mut app = App::new();
        app.init_resource::<missions::Caught>().add_systems(Update, caught);
        let officer = app.world_mut().spawn_empty().id();
        let mut told = |by: Option<Entity>, hands_up: bool, weapon: &str| {
            app.insert_resource(police::PlayerHeld { by, hands_up });
            app.insert_resource(Held { weapon: weapon.into(), ..Held::default() }).update();
            app.world().resource::<missions::Caught>().0
        };
        assert!(!told(None, false, ""));
        assert!(told(None, true, ""), "hands up");
        assert!(told(Some(officer), true, "") && told(Some(officer), false, ""), "an officer has hold of them");
        assert!(!told(None, false, ""), "they broke free, or ran");

        // With a pistol in the hand, and it is put away.
        assert!(told(None, true, "pistol") && told(None, true, "") && told(None, true, "smoke"));
        // Drawn again: no pause from the chase, not even when it is gone again, until an officer has hold of them.
        assert!(!told(None, true, "pistol") && !told(None, true, ""));
        assert!(told(Some(officer), true, ""));
        assert!(!told(None, false, "") && told(None, true, ""), "they give up another time");
    }

    #[test]
    fn patrols_and_the_cars_of_the_missions_see_what_the_lights_show() {
        // A street along z with lights, where one side waits for an arrow to turn left, and one along x that is a one-way street.
        let lane = |id: &str, limit: f32, line: [[f32; 2]; 2]| {
            let (from, to) = (format!("{id}0"), format!("{id}1"));
            json!({ "id": id, "kind": "lane", "from": from, "to": to, "path": line, "speedLimit": limit })
        };
        let over = |a: &str, b: &str, turn: &str| {
            let (from, to) = (format!("{a}1"), format!("{b}0"));
            json!({ "id": format!("{a}>{b}"), "kind": "connector", "from": from, "to": to, "turn": turn, "speedLimit": 11.0 })
        };
        let graph = json!({
            "lanes": [
                lane("a", 11.0, [[0.0, -60.0], [0.0, -10.0]]), lane("out", 11.0, [[0.0, 10.0], [0.0, 60.0]]),
                lane("b", 17.9, [[4.0, 60.0], [4.0, 10.0]]),
                lane("c", 11.0, [[-60.0, 0.0], [-10.0, 0.0]]), lane("on", 11.0, [[10.0, 0.0], [60.0, 0.0]]),
                over("a", "out", "straight"), over("a", "on", "left"), over("b", "on", "right"), over("c", "on", "straight"),
                over("out", "a", "straight"), over("on", "c", "straight")
            ],
            "intersections": [
                { "id": "lights", "x": 0.0, "z": 0.0, "incoming": ["a", "b", "c"], "mode": "signal" },
                { "id": "far", "x": 200.0, "z": 200.0, "incoming": ["out", "on"], "mode": "yield" }
            ]
        });
        let traffic = Traffic::new(Graph::read(&graph.to_string()).unwrap(), &[], 7);
        let busy = vec![Demand { ahead: [true; 4], left: [true; 4], ..Demand::default() }; traffic.street.graph.clusters.len()];
        let mut app = App::new();
        app.init_resource::<Clock>().init_resource::<police::StopLines>().init_resource::<missions::StopLines>();
        app.add_systems(Update, lines).insert_resource(traffic);
        // What the lane with the arrow has shown.
        let mut seen = std::collections::BTreeSet::new();
        for n in 0..400 {
            let world = app.world_mut();
            world.resource_mut::<Traffic>().street.lights.step(0.25, &busy);
            // Another game is loaded, in which it is earlier.
            let mut clock = world.resource_mut::<Clock>();
            clock.seconds = if n == 200 { 1.0 } else { clock.seconds + 0.25 };
            app.update();
            let world = app.world();
            let now: Vec<_> = world.resource::<Traffic>().street.stop_lines().collect();
            let story: Vec<_> = world.resource::<missions::StopLines>().0.iter().map(|l| (l.at, l.way, [l.green, l.left])).collect();
            assert_eq!(story, now, "step {n}");
            let patrols = world.resource::<police::StopLines>().0.iter().map(|l| (l.at, l.way, l.green));
            assert!(patrols.eq(now.iter().map(|l| (l.0, l.1, l.2[0]))), "step {n}");
            assert_eq!(now.len(), 3);
            seen.extend(now.iter().filter(|l| l.0.distance(Vec2::new(0.0, -10.0)) < 0.1).map(|l| l.2));
        }
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), [[false, false], [false, true], [true, false]]);
    }
}
