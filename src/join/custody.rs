//! What shows, and what others do, when the police deal with somebody who is not the player: a hand on the arm, a pad, a car that
//! waits, the way on in peace, stolen money that comes back, and medics for whoever is hurt.

use crate::core::Between;
use bevy::prelude::*;
use oc_contract::{Notice, Pay};
use {
    oc_figures::figure,
    oc_people::wants as people,
    oc_police::wants as police,
    oc_rescue::wants as rescue,
    oc_traffic::wants::{self as traffic, WaitThere},
};

pub struct CustodyJoin;
impl Plugin for CustodyJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (halts, strolls, signs, returns, leads, writes, patients, medics).in_set(Between::Answer));
    }
}

/// The left palm on the upper arm of whoever walks beside them, the right one by the belt.
const LEADS: figure::Holds = figure::Holds { hands: [Vec3::new(0.38, 1.12, 0.17), Vec3::new(-0.27, 0.90, 0.08)], fists: true, bent: false };
const PAD: figure::Carries = figure::Carries { size: Vec3::new(0.15, 0.02, 0.21), colour: 0xe9e6dc };

fn halts(mut asked: MessageReader<police::HoldCar>, mut wait: MessageWriter<WaitThere>) {
    wait.write_batch(asked.read().map(|h| WaitThere { car: h.car, seconds: h.seconds, hazards: false }));
}

fn strolls(mut free: MessageReader<police::WalkOn>, mut stroll: MessageWriter<people::StrollOn>) {
    stroll.write_batch(free.read().map(|w| people::StrollOn { who: w.who }));
}

/// Officers cross by the lights the cars obey.
fn signs(signals: Res<traffic::Signals>, mut show: ResMut<police::WalkSigns>) {
    for j in &signals.junctions {
        let walk = j.walk.map(|w| w == traffic::WalkLamp::Walk);
        if show.0.get(&j.id) != Some(&walk) {
            show.0.insert(j.id.clone(), walk);
        }
    }
}

/// Nothing is said of a mugger who has none of the player's money.
fn returns(
    mut commands: Commands,
    mut arrested: MessageReader<police::Arrested>,
    loot: Query<&people::StolenCash>,
    mut pay: MessageWriter<Pay>,
    mut notice: MessageWriter<Notice>,
) {
    for a in arrested.read() {
        let Ok(&people::StolenCash(amount)) = loot.get(a.who) else { continue };
        pay.write(Pay { amount, why: "Stolen cash returned".into() });
        notice.write(Notice { text: format!("The police caught your mugger: ${amount} is back."), big: false, answer: false });
        commands.entity(a.who).try_remove::<people::StolenCash>();
    }
}

fn leads(mut commands: Commands, new: Query<Entity, Added<police::Leads>>, mut over: RemovedComponents<police::Leads>) {
    for e in over.read() {
        if let Ok(mut e) = commands.get_entity(e) {
            e.try_remove::<figure::Holds>();
        }
    }
    for e in &new {
        commands.entity(e).try_insert(LEADS);
    }
}

fn writes(mut commands: Commands, new: Query<Entity, Added<police::Writes>>, mut over: RemovedComponents<police::Writes>) {
    for e in over.read() {
        if let Ok(mut e) = commands.get_entity(e) {
            e.try_remove::<figure::Carries>();
        }
    }
    for e in &new {
        commands.entity(e).try_insert(PAD);
    }
}

fn patients(
    mut commands: Commands,
    new: Query<(Entity, &police::NeedsMedic), Added<police::NeedsMedic>>,
    mut over: RemovedComponents<police::NeedsMedic>,
) {
    for e in over.read() {
        if let Ok(mut e) = commands.get_entity(e) {
            e.try_remove::<rescue::Patient>();
        }
    }
    for (e, needs) in &new {
        commands.entity(e).try_insert(rescue::Patient { badly: needs.badly });
    }
}

fn medics(mut told: MessageReader<rescue::Cared>, mut tell: MessageWriter<police::Medics>) {
    let what = |a| match a {
        rescue::Aid::Begun => police::Aid::Begun,
        rescue::Aid::Patched => police::Aid::Patched,
        rescue::Aid::Taken => police::Aid::Taken,
        rescue::Aid::NoWay => police::Aid::NoWay,
    };
    tell.write_batch(told.read().map(|c| police::Medics { who: c.who, what: what(c.what) }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cash_comes_back_once_and_only_what_was_the_players() {
        let mut app = App::new();
        app.add_message::<police::Arrested>().add_message::<Pay>().add_message::<Notice>().add_systems(Update, returns);
        let by = app.world_mut().spawn_empty().id();
        let [mugger, other] = [0, 1].map(|_| app.world_mut().spawn_empty().id());
        app.world_mut().entity_mut(mugger).insert(people::StolenCash(70));
        let paid = |app: &mut App, who| {
            app.world_mut().write_message(police::Arrested { who, by });
            app.update();
            let all = app.world_mut().resource_mut::<Messages<Pay>>().drain().map(|p| p.amount).collect::<Vec<_>>();
            (all, app.world_mut().resource_mut::<Messages<Notice>>().drain().count())
        };
        assert_eq!(paid(&mut app, other), (vec![], 0));
        assert_eq!(paid(&mut app, mugger), (vec![70], 1));
        assert_eq!(paid(&mut app, mugger), (vec![], 0));
    }

    #[test]
    fn the_hand_and_the_pad_go_as_they_came_and_the_driver_waits() {
        let mut app = App::new();
        app.add_message::<police::HoldCar>().add_message::<WaitThere>().add_systems(Update, (halts, leads, writes));
        let cop = app.world_mut().spawn(police::Leads).id();
        let has = |app: &App| (app.world().get::<figure::Holds>(cop).is_some(), app.world().get::<figure::Carries>(cop).is_some());
        app.update();
        assert_eq!(has(&app), (true, false));
        app.world_mut().entity_mut(cop).remove::<police::Leads>().insert(police::Writes);
        app.update();
        assert_eq!(has(&app), (false, true));
        app.world_mut().entity_mut(cop).remove::<police::Writes>();
        app.world_mut().write_message(police::HoldCar { car: cop, seconds: 2.5 });
        app.update();
        assert_eq!(has(&app), (false, false));
        assert_eq!(app.world_mut().resource_mut::<Messages<WaitThere>>().drain().map(|w| w.seconds).collect::<Vec<_>>(), [2.5]);
    }

    #[test]
    fn the_medics_hear_of_the_hurt_and_the_police_of_the_medics() {
        let mut app = App::new();
        app.add_message::<rescue::Cared>().add_message::<police::Medics>().add_systems(Update, (patients, medics));
        let who = app.world_mut().spawn(police::NeedsMedic { badly: true }).id();
        app.world_mut().write_message(rescue::Cared { who, what: rescue::Aid::NoWay });
        app.update();
        assert!(app.world().get::<rescue::Patient>(who).is_some_and(|p| p.badly));
        let told: Vec<_> = app.world_mut().resource_mut::<Messages<police::Medics>>().drain().map(|m| (m.who, m.what)).collect();
        assert_eq!(told, [(who, police::Aid::NoWay)]);
        app.world_mut().entity_mut(who).remove::<police::NeedsMedic>();
        app.update();
        assert!(app.world().get::<rescue::Patient>(who).is_none());
    }
}
