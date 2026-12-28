//! The player is dead or cuffed: the screen goes dark, and they come back at a hospital or outside the police station.

use super::*;
use crate::downed::{Trip, bill, wake_at};

/// So long at most the police need to get somebody aboard, and so long it has been light then.
const HAULED: f32 = 9.0;
const ABOARD: f64 = 0.8;

/// The trip the player is on, if any.
#[derive(Resource, Default)]
pub struct Away(Option<Trip>);
impl Away {
    /// Out of the player's hands: not yet at the other end.
    pub fn is_away(&self) -> bool {
        self.0.is_some_and(|t| !t.moved)
    }
}

pub fn travel(
    mut commands: Commands,
    clock: Res<Clock>,
    mut away: ResMut<Away>,
    mut black: ResMut<Blackout>,
    wallet: Option<Res<Wallet>>,
    (mut cuffed, mut restored): (MessageReader<Cuffed>, MessageReader<Restored>),
    lenient: Res<crate::wants::Lenient>,
    mut folk: Folk,
    mut get_out: MessageWriter<GetOut>,
    mut teleport: MessageWriter<Teleport>,
    mut pay: MessageWriter<Pay>,
    (mut setback, mut notice): (MessageWriter<Setback>, MessageWriter<Notice>),
    mut hauled: Local<f32>,
) {
    let now = clock.seconds;
    let Some(mut p) = folk.iter_mut().find(|p| p.player) else { return };
    let cuffed = cuffed.read().filter(|c| c.who == p.id).count() > 0;
    if restored.read().count() > 0 && p.dead.is_none() && away.0.take().is_some() {
        // Another game: nobody was arrested there. What it holds is read by `loot::save`.
        let arms = std::mem::take(&mut p.fight.arms);
        *p.fight = Combatant { arms, ..Combatant::default() };
        *p.act = Act::Move;
        black.set_if_neq(Blackout::default());
        return;
    }
    if away.0.is_none() && (p.dead.is_some() || cuffed) {
        away.0 = Some(Trip { arrested: p.dead.is_none(), since: now, moved: false });
        *hauled = 0.0;
        p.fight.drop_everything(now);
        if p.dead.is_none() {
            // Cuffed with nothing in the hand; the weapons themselves are gone when the screen is dark.
            p.fight.arms.draw(None, now);
            p.fight.stowed = None;
        }
        if p.seated.is_some() {
            get_out.write(GetOut { who: p.id, dive: false });
        }
    }
    let Some(trip) = &mut away.0 else { return };
    // Out of the water into a boat it takes longer: it stays light until they are aboard.
    if trip.arrested && !trip.moved && *hauled < HAULED && p.motion.as_deref() == Some(&Motion::Guided) {
        *hauled += clock.dt;
        trip.since = trip.since.max(now - ABOARD);
    }
    if trip.move_now(now) {
        trip.moved = true;
        let (at, yaw) = wake_at(trip.arrested, p.body.at);
        teleport.write(Teleport { who: p.id, at, yaw });
        if trip.arrested {
            if !lenient.0 {
                let kept = p.fight.arms.all().iter().filter(|c| c.bought).count();
                let gone = p.fight.arms.seize();
                if gone > 0 && kept > 0 {
                    notice.write(Notice { text: "The police kept what you had not paid for".into(), big: false, answer: false });
                }
            }
        } else {
            commands.entity(p.id).remove::<Dead>();
        }
        p.health.now = p.health.full;
        p.body.velocity = Vec3::ZERO;
        *p.act = Act::Move;
        let arms = std::mem::take(&mut p.fight.arms);
        *p.fight = Combatant { arms, ..Combatant::default() };
        let amount = bill(trip.arrested, wallet.map_or(0, |w| w.cash)) / if trip.arrested && lenient.0 { 2 } else { 1 };
        if amount > 0 {
            pay.write(Pay { amount: -amount, why: if trip.arrested { "Bail" } else { "Hospital" }.into() });
        }
        setback.write(Setback { arrested: trip.arrested });
    }
    let text = if trip.arrested { "BUSTED" } else { "DOWN" };
    black.set_if_neq(Blackout { dark: trip.dark(now), text });
    if trip.over(now) {
        away.0 = None;
        black.set_if_neq(Blackout::default());
    }
}
