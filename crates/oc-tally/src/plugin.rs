//! Counts from the contract's facts. One player, a handful of messages and three numbers a frame.

use crate::{By, Tally};
use bevy::prelude::*;
use oc_contract::*;
use serde::Deserialize;

const KEY: &str = "tally";
/// Frames after loading in which the wallet and the stars are set and not earned.
const SETTLE: u8 = 4;

pub struct TallyPlugin;
impl Plugin for TallyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Tally>()
            .add_systems(Update, count.in_set(Phase::React).run_if(resource_exists::<Town>))
            // Saving also happens while the game is paused.
            .add_systems(Update, remember.in_set(Phase::Show));
    }
}

/// What the last frame knew.
#[derive(Default)]
struct Last {
    cash: i64,
    stars: u8,
    settle: u8,
    /// Seconds in which the stars go because the player was caught or died.
    caught: f32,
}

fn count(
    clock: Res<Clock>,
    (wallet, wanted): (Res<Wallet>, Res<Wanted>),
    player: Query<(Entity, &Body, Option<&Seated>, Has<Dead>), With<Player>>,
    vehicles: Query<(&Vehicle, Option<&OffRoad>)>,
    people: Query<(), With<Person>>,
    mut tally: ResMut<Tally>,
    mut last: Local<Option<Last>>,
    (mut got_in, mut fired, mut setbacks, mut ended, mut restored): (
        MessageReader<GotIn>,
        MessageReader<Fired>,
        MessageReader<Setback>,
        MessageReader<MissionEnded>,
        MessageReader<Restored>,
    ),
) {
    // Paying into the bank is neither earning nor spending.
    let money = wallet.funds();
    let last = last.get_or_insert(Last { settle: SETTLE, ..Last::default() });
    if restored.read().count() > 0 {
        last.settle = SETTLE;
    }
    let Ok((me, body, seated, dead)) = player.single() else { return };
    if clock.dt > 0.0 && !dead {
        let by = match seated.and_then(|s| Some((s, vehicles.get(s.car).ok()?.1))) {
            // On four feet, but on foot.
            None | Some((_, Some(OffRoad::Horse))) => By::Foot,
            Some((_, Some(OffRoad::Boat))) => By::Boat,
            Some((_, Some(OffRoad::Aircraft))) => By::Air,
            Some((s, None)) if s.seat == 0 => By::Wheels,
            _ => By::Lift,
        };
        tally.moved(by, Vec2::new(body.velocity.x, body.velocity.z).length(), clock.dt);
    }
    // Somebody else's car, not one's own from the garage.
    let others = |car: Entity| vehicles.get(car).is_ok_and(|v| v.1.is_none() && matches!(v.0.keeper, Keeper::Civilian | Keeper::Police));
    tally.cars_taken += got_in.read().filter(|g| g.who == me && g.seat == 0 && others(g.car)).count() as u32;
    for f in fired.read().filter(|f| f.by == me) {
        tally.shots += 1;
        tally.hits += f.hit.is_some_and(|h| people.contains(h)) as u32;
    }
    for s in setbacks.read() {
        last.caught = 5.0;
        *(if s.arrested { &mut tally.arrests } else { &mut tally.deaths }) += 1;
    }
    for e in ended.read().filter(|_| last.settle == 0) {
        *(if e.won { &mut tally.jobs_won } else { &mut tally.jobs_lost }) += 1;
    }
    if last.settle > 0 {
        last.settle -= 1;
    } else {
        if money != last.cash {
            tally.money(money - last.cash);
        }
        tally.stars(last.stars, wanted.stars, dead || last.caught > 0.0);
    }
    last.caught = (last.caught - clock.dt).max(0.0);
    (last.cash, last.stars) = (money, wanted.stars);
}

fn remember(
    mut saving: MessageReader<Saving>,
    mut restored: MessageReader<Restored>,
    mut parts: ResMut<SaveParts>,
    mut tally: ResMut<Tally>,
) {
    if saving.read().count() > 0 {
        match serde_json::to_value(&*tally) {
            Ok(v) => drop(parts.0.insert(KEY.into(), v)),
            Err(e) => error!("tally: not saved: {e}"),
        }
    }
    if restored.read().count() > 0 {
        // A new game has no such part, and an unreadable one is not worth a stop.
        *tally = parts.0.get(KEY).and_then(|v| Tally::deserialize(v).ok()).unwrap_or_default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn game() -> (App, Entity) {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_plugins(TallyPlugin);
        app.configure_sets(Update, (Phase::React, Phase::Show).chain());
        app.add_message::<GotIn>().add_message::<Fired>().add_message::<Setback>().add_message::<MissionEnded>();
        app.add_message::<Saving>().add_message::<Restored>();
        app.init_resource::<Wallet>().init_resource::<Wanted>().init_resource::<SaveParts>();
        app.insert_resource(Clock { dt: 0.1, ..Clock::default() });
        app.insert_resource(Town {
            city: Arc::new(oc_city::export::City::default()),
            solids: Arc::new(oc_city::collide::World::from_boxes(vec![])),
            folder: "none".into(),
        });
        let me = app.world_mut().spawn((Player, Body { velocity: Vec3::new(3.0, -9.0, 4.0), ..Body::default() })).id();
        (app, me)
    }
    fn frames(app: &mut App, n: usize) {
        (0..n).for_each(|_| app.update());
    }

    #[test]
    fn what_goes_to_the_bank_is_neither_earned_nor_spent() {
        let (mut app, _) = game();
        app.insert_resource(Wallet { cash: 500, account: 100, ..default() });
        frames(&mut app, 10);
        app.insert_resource(Wallet { cash: 50, account: 550, ..default() });
        frames(&mut app, 2);
        app.insert_resource(Wallet { cash: 70, account: 550, ..default() });
        frames(&mut app, 2);
        let t = app.world().resource::<Tally>();
        assert_eq!((t.earned, t.spent), (20, 0));
        // What a shop takes from the account is spent like cash.
        app.insert_resource(Wallet { cash: 0, account: 500, ..default() });
        frames(&mut app, 2);
        assert_eq!(app.world().resource::<Tally>().spent, 120);
    }

    #[test]
    fn a_night_out_is_counted_saved_and_read_again() {
        let (mut app, me) = game();
        app.world_mut().resource_mut::<Wallet>().cash = 500;
        frames(&mut app, 10);
        let t = app.world().resource::<Tally>().clone();
        assert!((t.way[By::Foot as usize] - 5.0).abs() < 0.01, "{t:?}");
        assert_eq!(t.earned, 0, "what one starts with is not earned");

        let car = app.world_mut().spawn(Vehicle { keeper: Keeper::Civilian, ..Vehicle::default() }).id();
        app.world_mut().entity_mut(me).insert(Seated { car, seat: 0 });
        app.world_mut().write_message(GotIn { who: me, car, seat: 0, pulled_out: None });
        app.world_mut().write_message(GotIn { who: car, car, seat: 0, pulled_out: None });
        app.world_mut().write_message(MissionEnded { id: "one".into(), won: true });
        app.world_mut().resource_mut::<Wallet>().cash = 650;
        app.world_mut().resource_mut::<Wanted>().stars = 2;
        frames(&mut app, 2);
        app.world_mut().resource_mut::<Wanted>().stars = 0;
        app.world_mut().resource_mut::<Wallet>().cash = 600;
        frames(&mut app, 2);
        let t = app.world().resource::<Tally>().clone();
        assert_eq!((t.cars_taken, t.jobs_won, t.earned, t.spent, t.most_stars, t.escapes), (1, 1, 150, 50, 2, 1));
        assert!((t.way[By::Wheels as usize] - 2.0).abs() < 0.01 && t.fastest == 5.0, "{t:?}");

        app.world_mut().write_message(Saving);
        frames(&mut app, 1);
        app.world_mut().write_message(Setback { arrested: true });
        frames(&mut app, 3);
        assert_eq!(app.world().resource::<Tally>().arrests, 1);
        app.world_mut().resource_mut::<Wallet>().cash = 9000;
        app.world_mut().write_message(Restored);
        frames(&mut app, 3);
        let t = app.world().resource::<Tally>().clone();
        assert_eq!((t.arrests, t.cars_taken, t.earned), (0, 1, 150), "as it was saved");
        app.world_mut().resource_mut::<SaveParts>().0.clear();
        app.world_mut().write_message(Restored);
        frames(&mut app, 1);
        assert_eq!(app.world().resource::<Tally>().cars_taken, 0, "a new game");
    }
}
