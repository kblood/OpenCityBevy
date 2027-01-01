//! Money for a tired officer, giving up out of a car, and what giving up is worth.

use crate::{
    crimes::Offence,
    deals, flat,
    plugin::{Cop, Out, Police, boats::Aboard, officers::ALONE, talk},
    wanted::OFFICER_CALL,
    wants::{Lenient, PlayerHeld},
};
use bevy::prelude::*;
use oc_contract::{Action, Asked, Body, Clock, Dead, Focus, GetOut, Pastime, Pay, Pressed, Prompt, Seated, Wallet};

/// Somebody who films this near would show it to everybody.
const FILMED: f32 = 20.0;
/// An officer this near takes a driver who gives up.
const GIVES_UP: f32 = 14.0;
/// After the deal nobody says or does anything for so long.
const AWAY: f64 = 6.0;

#[derive(Default)]
pub struct Deal {
    /// One offer in a hunt.
    refused: bool,
    /// Since when they are in handcuffs, and whether giving up counts. It holds until they are at the station, also when the stars go
    /// out before that.
    cuffed: Option<(f64, bool)>,
    /// The player gets out of the car to give up, at the latest then.
    leaves: Option<f64>,
}
impl Deal {
    pub fn stand_down(&mut self) {
        *self = Deal { cuffed: self.cuffed, ..Deal::default() };
    }
    /// They are at the station, or in another game.
    pub fn over(&mut self) {
        self.cuffed = None;
    }
}

pub fn deals(
    clock: Res<Clock>,
    pressed: Option<Res<Pressed>>,
    prompt: Option<ResMut<Prompt>>,
    mut wallet: Option<ResMut<Wallet>>,
    asked: Option<ResMut<Asked>>,
    mut police: ResMut<Police>,
    mut held: ResMut<PlayerHeld>,
    mut lenient: ResMut<Lenient>,
    mut pay: MessageWriter<Pay>,
    mut out: Out,
    cops: Query<(Entity, &Body, &Cop), (Without<Dead>, Without<Seated>, Without<Aboard>)>,
    films: Query<(&Body, &Pastime), Without<Cop>>,
) {
    let p = &mut *police;
    let now = clock.seconds;
    let mild = deals::lenient(p.surrender, p.hostile);
    let deal = &mut p.tactics.deal;
    if let Some(since) = p.busted
        && deal.cuffed.is_none_or(|c| c.0 != since)
    {
        deal.cuffed = Some((since, mild));
    }
    // Nobody took them to the station: another time counts for itself.
    deal.cuffed = deal.cuffed.filter(|c| p.busted.is_some() || (0.0..ALONE).contains(&(now - c.0)));
    lenient.set_if_neq(Lenient(deal.cuffed.is_some_and(|c| c.1)));
    if p.busted.is_some() {
        return;
    }
    let Some(mark) = p.mark.as_ref().filter(|m| !m.dead) else { return };
    if p.level.stars() == 0 || now < p.quiet_until {
        return;
    }
    let playing = pressed.filter(|k| k.focus == Focus::Game);
    let sees = |c: &(Entity, &Body, &Cop)| c.2.eye.sees && now >= c.2.down_until;
    if mark.car.is_some() {
        let near = cops.iter().any(|c| sees(&c) && c.1.at.distance(mark.at) < GIVES_UP);
        if near && !p.talk.goes_on(now) && mark.drives() && mark.velocity.length() < 1.2 {
            if let Some(mut prompt) = prompt {
                prompt.offer(talk::GIVE_UP, "E  GET OUT AND GIVE UP");
            }
            if playing.is_some_and(|k| k.now(Action::Interact)) && p.talk.gives_up(now) {
                p.tactics.deal.leaves = Some(now + 3.0);
                out.get_out.write(GetOut { who: mark.who, dive: false });
            }
        }
        return;
    }
    if let Some(until) = p.tactics.deal.leaves.take()
        && now < until
    {
        p.surrender = true;
    }
    if p.level.stars() > 1 || p.hostile || p.tactics.deal.refused || mark.armed || p.tactics.dog.holds() {
        return;
    }
    // Its line would stand before the skip.
    if p.arrest.is_none() && !p.surrender && p.talk.goes_on(now) {
        return;
    }
    let place = flat(mark.at);
    let nearest = cops.iter().filter(sees).map(|c| (flat(c.1.at).distance(place), c)).filter(|c| c.0 < deals::TALKS);
    let Some((_, (who, body, cop))) = nearest.min_by(|a, b| a.0.total_cmp(&b.0)) else { return };
    let price = deals::price(cop.number);
    let stars = u32::from(p.level.stars());
    // One who has said no today is not asked again, by this way or the one on the spot.
    if !deals::tired(cop.number, clock.hour) || asked.as_ref().is_some_and(|a| a.today(who.to_bits(), clock.day)) {
        return;
    }
    if wallet.as_ref().is_none_or(|w| w.funds() + w.dirty.max(0) < price) {
        return;
    }
    let others = cops.iter().any(|c| c.2.unit != cop.unit && c.1.at.distance(body.at) < deals::SEEN);
    let filmed = films.iter().any(|f| matches!(f.1, Pastime::Film { .. }) && f.0.at.distance(mark.at) < FILMED);
    if others || filmed {
        return;
    }
    let (rank, line) = match &p.arrest {
        Some(a) if !p.surrender => {
            let free = (a.struggle.free * 100.0).min(99.0);
            (91, format!("PRESS E FAST TO BREAK FREE  {free:.0} %     R  OFFER ${price}"))
        }
        _ if p.surrender => (91, format!("R  OFFER ${price}")),
        _ => (talk::OR_PAY, format!("E  GIVE UP     R  OFFER ${price}")),
    };
    // It costs money, so only whoever has read it pays.
    let told = prompt.is_none_or(|mut prompt| {
        prompt.offer(rank, line.as_str());
        prompt.read(&line)
    });
    if !told || !playing.is_some_and(|k| k.now(Action::Reload)) {
        return;
    }
    if deals::takes(p.dice.unit(), stars) {
        // Dirty money pays first, as on the spot; the rest is paid from the pocket or the account.
        let (dirty, clean) = oc_laundry::police::split(price, wallet.as_ref().map_or(0, |w| w.dirty));
        if let Some(w) = wallet.as_mut() {
            w.dirty -= dirty;
        }
        if clean > 0 {
            pay.write(Pay { amount: -clean, why: "A quiet word".into() });
        }
        out.shout("I never saw you. Go.");
        out.noise("coins", body.at + Vec3::Y);
        p.stand_down();
        p.quiet_until = now + AWAY;
        held.set_if_neq(PlayerHeld::default());
    } else {
        out.shout("Are you trying to buy me?");
        let (at, suspect) = (mark.at, mark.suspect());
        p.tactics.deal.refused = true;
        if let Some(mut a) = asked {
            a.record(who.to_bits(), clock.day);
        }
        let act = p.level.commit(Offence::Resisting, now);
        p.level.call(who.to_bits(), act, Offence::Resisting, at, now, OFFICER_CALL, true, &suspect);
    }
}
