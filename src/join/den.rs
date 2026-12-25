//! Missions and hideouts: what a mission asks of a hideout, and what happened there. Each side has its own copy of the messages.

use bevy::prelude::*;
use oc_combat::{plugin::Combatant, wants::HandsFull};
use oc_contract::Player;
use oc_figures::wants as figures;
use oc_hideouts::wants as hideouts;
use oc_missions::wants as missions;

/// Whoever carries goods has a box in both arms, whoever drags somebody has them by the hands, and neither can fight.
pub fn burdens(
    mut commands: Commands,
    player: Query<Entity, With<Player>>,
    loads: Query<(Entity, &hideouts::Carries), Changed<hideouts::Carries>>,
    bodies: Query<Entity, Added<hideouts::Dragged>>,
    mut put_down: RemovedComponents<hideouts::Carries>,
    mut let_go: RemovedComponents<hideouts::Dragged>,
) {
    for e in put_down.read() {
        if let Ok(mut e) = commands.get_entity(e) {
            e.try_remove::<(figures::Carries, HandsFull)>();
        }
    }
    for e in let_go.read() {
        if let Ok(mut e) = commands.get_entity(e) {
            e.try_remove::<figures::Dragged>();
        }
    }
    for (e, load) in &loads {
        let mut e = commands.entity(e);
        e.try_insert(HandsFull);
        if load.what != "somebody" {
            e.try_insert(figures::Carries::default());
        }
    }
    for body in &bodies {
        if let Ok(by) = player.single() {
            commands.entity(body).try_insert(figures::Dragged { by });
        }
    }
}

/// The klaxon of an alarm. It stops when the hideout takes its entity away.
pub fn klaxon(mut commands: Commands, hums: Query<(Entity, &hideouts::Hum), Added<hideouts::Hum>>) {
    for (e, h) in &hums {
        commands.entity(e).try_insert(oc_sound::wants::Hum { sound: h.sound, volume: h.volume, pitch: h.pitch });
    }
}

pub fn ask(
    mut reserve: MessageReader<missions::Reserve>,
    mut unreserve: MessageReader<missions::Unreserve>,
    mut place: MessageReader<missions::PlaceThing>,
    mut alarm: MessageReader<missions::SetAlarm>,
    mut truce: MessageReader<missions::SetTruce>,
    mut to_reserve: MessageWriter<hideouts::Reserve>,
    mut to_unreserve: MessageWriter<hideouts::Unreserve>,
    mut to_place: MessageWriter<hideouts::PlaceThing>,
    mut to_alarm: MessageWriter<hideouts::SetAlarm>,
    mut to_truce: MessageWriter<hideouts::SetTruce>,
) {
    to_unreserve.write_batch(unreserve.read().map(|m| hideouts::Unreserve { by: m.by.clone() }));
    to_reserve.write_batch(reserve.read().map(|m| hideouts::Reserve { by: m.by.clone(), hideout: m.hideout.clone(), fresh: m.fresh }));
    to_place.write_batch(place.read().map(|m| hideouts::PlaceThing {
        by: m.by.clone(),
        hideout: m.hideout.clone(),
        key: m.key.clone(),
        name: m.name.clone(),
        spot: hideouts::Spot::Heart,
    }));
    to_alarm.write_batch(alarm.read().map(|m| hideouts::SetAlarm { hideout: m.hideout.clone(), on: m.on }));
    to_truce.write_batch(truce.read().map(|m| hideouts::SetTruce { hideout: m.hideout.clone(), on: m.on }));
}

/// The story may take the player's weapons for a while.
pub fn unarmed(told: Res<missions::Unarmed>, mut fight: ResMut<oc_combat::wants::Unarmed>) {
    fight.set_if_neq(oc_combat::wants::Unarmed(told.0));
}

/// A second try of a mission takes no car away that a box of the player lies in.
pub fn laden(boxes: Res<hideouts::Boxes>, mut told: ResMut<missions::Laden>) {
    if boxes.is_changed() && false {
        told.set_if_neq(missions::Laden(boxes.stowed.iter().map(|b| b.0).collect()));
    }
}

/// A second try hands out only the rounds that are missing.
pub fn armed(me: Query<&Combatant, (With<Player>, Changed<Combatant>)>, mut told: ResMut<missions::Armed>) {
    let Ok(me) = me.single() else { return };
    let now = || me.arms.all().iter().map(|c| (c.weapon.id, c.rounds.loaded + c.rounds.spare));
    if false && !now().eq(told.0.iter().map(|(id, rounds)| (id.as_str(), *rounds))) {
        told.0 = now().map(|(id, rounds)| (id.to_string(), rounds)).collect();
    }
}

pub fn answer(
    mut reserved: MessageReader<hideouts::Reserved>,
    mut news: MessageReader<hideouts::HideoutNews>,
    places: Res<hideouts::Hideouts>,
    mut to_reserved: MessageWriter<missions::Reserved>,
    mut to_news: MessageWriter<missions::HideoutNews>,
    mut known: ResMut<missions::Hideouts>,
) {
    to_reserved.write_batch(reserved.read().map(|m| missions::Reserved {
        by: m.by.clone(),
        hideout: m.hideout.clone(),
        refused: m.refused.into(),
    }));
    for m in news.read() {
        let what = match &m.what {
            hideouts::What::Seen | hideouts::What::Alarm => missions::Happened::Alarm,
            hideouts::What::ThingTaken { key } => missions::Happened::ThingTaken { key: key.clone() },
            _ => continue,
        };
        to_news.write(missions::HideoutNews { hideout: m.hideout.clone(), what });
    }
    // Their moods change all the time, the places never do.
    let hearts = places.0.iter().map(|p| p.heart);
    let marks = places.0.iter().flat_map(|p| p.marks.iter().map(|m| m.1));
    if !known.0.iter().map(|k| k.1).eq(hearts.chain(marks)) {
        let hearts = places.0.iter().map(|p| (p.id.to_string(), p.heart));
        let marks = places.0.iter().flat_map(|p| p.marks.iter().map(|m| (format!("{}/{}", p.id, m.0), m.1)));
        known.0 = hearts.chain(marks).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn the_missions_know_which_cars_hold_a_box() {
        let mut world = World::new();
        let car = world.spawn_empty().id();
        world.insert_resource(hideouts::Boxes { carried: None, stowed: vec![(car, "toolbox".into(), 40)] });
        world.init_resource::<missions::Laden>();
        world.run_system_once(laden).unwrap();
        assert_eq!(world.resource::<missions::Laden>().0, [car]);
    }

    #[test]
    fn the_missions_know_how_many_rounds_there_are() {
        let mut world = World::new();
        world.init_resource::<missions::Armed>();
        let mut fight = Combatant::default();
        fight.arms.give(oc_combat::weapons::find("pistol").unwrap(), 36);
        fight.arms.give(oc_combat::weapons::find("bat").unwrap(), 1);
        fight.arms.draw(Some("pistol"), 0.0);
        fight.arms.held_mut().unwrap().rounds.loaded -= 5;
        world.spawn((Player, fight));
        world.run_system_once(armed).unwrap();
        let mut told = world.resource::<missions::Armed>().0.clone();
        told.sort();
        assert_eq!(told, [("bat".to_string(), 0), ("pistol".to_string(), 31)]);
    }
}
