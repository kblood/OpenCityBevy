//! Missions and hideouts: what a mission asks of a hideout, and what happened there. Each side has its own copy of the messages.

use bevy::prelude::*;
use oc_combat::wants::HandsFull;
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
    mut to_reserve: MessageWriter<hideouts::Reserve>,
    mut to_unreserve: MessageWriter<hideouts::Unreserve>,
    mut to_place: MessageWriter<hideouts::PlaceThing>,
    mut to_alarm: MessageWriter<hideouts::SetAlarm>,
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
    let moved = known.0.len() != places.0.len() || known.0.iter().zip(&places.0).any(|(k, p)| k.0 != p.id || k.1 != p.heart);
    if moved {
        known.0 = places.0.iter().map(|p| (p.id.to_string(), p.heart)).collect();
    }
}
