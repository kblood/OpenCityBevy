//! A patrol that itself sees the player drive against the rules stops them. How a stop goes is in [`crate::stops`]; here are the
//! people, the car and the words.

use super::{Cop, Duty, Out, Police, Unit};
use crate::{
    flat,
    roads::Path,
    stops::{Driver, Step, Stop, Word, fine, greeting},
    wants::{BrokeRule, Fault, NoStops},
};
use bevy::prelude::*;
use oc_contract::{Body, Clock, Cue, Dice, Goal, Hint, Pay, Say, Spoken, Wallet};

/// Seconds from the end of one stop until the next may begin.
const PAUSE: (f32, f32) = (180.0, 300.0);
/// How often the first time is only a warning.
const MERCY: f32 = 0.5;
/// Nobody goes so far in one frame: the player was set down somewhere else.
const JUMP: f32 = 15.0;

#[derive(Clone, Copy, Debug)]
struct Running {
    unit: Entity,
    stop: Stop,
    /// Where the driver stopped, and where they were in the last frame.
    place: Vec2,
    last: Vec2,
}

#[derive(Clone, Copy, Debug)]
pub struct Stops {
    now: Option<Running>,
    /// Not before then.
    pub next: f64,
    /// How often an officer had their say.
    pub done: u32,
    dice: Dice,
    /// An officer is with the driver; written by `officers::act` each frame.
    pub met: bool,
}
impl Default for Stops {
    fn default() -> Stops {
        Stops { now: None, next: 0.0, done: 0, dice: Dice(0x5709), met: false }
    }
}
impl Stops {
    /// Where the driver stands whom an officer is going to talk to.
    pub fn halted(&self) -> Option<Vec2> {
        self.now.filter(|r| r.stop.step != Step::Signal).map(|r| r.place)
    }
    fn over(&mut self, now: f64) {
        self.now = None;
        self.next = now + self.dice.between(PAUSE.0, PAUSE.1) as f64;
    }
}

/// The crew gets in again and drives on.
fn on_patrol(unit: &mut Unit, now: f64) {
    (unit.duty, unit.out, unit.since) = (Duty::Patrol, false, now);
    afresh(unit);
}
/// It looks for a new way at once.
fn afresh(unit: &mut Unit) {
    unit.go.set(Path::default());
    (unit.park, unit.planned_at) = (None, 0.0);
}

pub fn stops(
    clock: Res<Clock>,
    (goal, off, wallet): (Option<Res<Goal>>, Res<NoStops>, Option<Res<Wallet>>),
    mut broke: MessageReader<BrokeRule>,
    mut police: ResMut<Police>,
    mut out: Out,
    mut units: Query<(Entity, &Body, &mut Unit)>,
    cops: Query<&Cop>,
    mut pay: MessageWriter<Pay>,
    mut hint: MessageWriter<Hint>,
) {
    // Also when nobody asks, or an old one would count later.
    let broke = broke.read().last().copied();
    if clock.dt <= 0.0 {
        return;
    }
    let p = &mut *police;
    let now = clock.seconds;
    let met = std::mem::take(&mut p.stops.met);
    let Some((at, velocity, car, dead)) = p.mark.as_ref().map(|m| (m.at, m.velocity, m.car, m.dead)) else { return };
    let here = flat(at);
    let hunted = p.level.stars() > 0;
    let caught = dead || p.busted.is_some() || p.arrest.is_some() || now < p.quiet_until;
    let ordinary = !hunted && !caught && !off.0 && goal.is_none_or(|g| g.text.is_empty());

    let Some(mut run) = p.stops.now else {
        let Some(broke) = broke.filter(|b| ordinary && now >= p.stops.next && car == Some(b.car)) else { return };
        let aboard = |id: Entity, unit: &Unit| unit.crew.iter().any(|c| p.person(*c).is_some_and(|f| !f.dead && f.car == Some(id)));
        let sees = |id: Entity, unit: &Unit| unit.duty == Duty::Patrol && !unit.out && unit.eye.sees && aboard(id, unit);
        let there = units.iter().filter(|(id, _, unit)| sees(*id, unit)).map(|(id, body, _)| (id, flat(body.at).distance(here)));
        let Some((id, _)) = there.min_by(|a, b| a.1.total_cmp(&b.1)) else { return };
        let Ok((.., mut unit)) = units.get_mut(id) else { return };
        (unit.duty, unit.since) = (Duty::Stop, now);
        afresh(&mut unit);
        p.stops.now = Some(Running { unit: id, stop: Stop::new(broke.fault), place: here, last: here });
        return;
    };

    let Some((_, body, mut unit)) = units.get_mut(run.unit).ok().filter(|u| u.2.duty == Duty::Stop) else {
        // Their car was stolen, wrecked or taken away.
        p.stops.over(now);
        return;
    };
    if hunted {
        // Something worse came in between.
        (unit.duty, unit.since) = (Duty::Respond, now);
        p.force.sent(now);
        p.stops.over(now);
        return;
    }
    if !ordinary || run.last.distance(here) > JUMP {
        on_patrol(&mut unit, now);
        p.stops.over(now);
        return;
    }
    run.last = here;
    // They look round for the one they mean.
    unit.eye.hear(now);
    let seen = unit.eye.sees || unit.crew.iter().any(|c| cops.get(*c).is_ok_and(|c| c.eye.sees));
    let (far, moved) = (flat(body.at).distance(here), run.place.distance(here));
    let driver = Driver { speed: velocity.length(), far, seen, drives: car.is_some(), moved, met };
    let before = run.stop.step;
    let word = run.stop.step(&driver, clock.dt);
    if before == Step::Signal && run.stop.step == Step::Halt {
        run.place = here;
    }
    p.stops.now = Some(run);

    let Some(word) = word else { return };
    let fault = run.stop.fault;
    let mut loud = |text: &str| {
        out.say.write(Say { who: "Patrol".into(), text: text.into(), seconds: 3.0, kind: Spoken::Warning });
        out.voice(run.unit, Cue::Stop);
    };
    match word {
        Word::PullOver => {
            loud("Police! Pull over, please!");
            let text = "Stop at the side. Whoever drives on is chased.";
            hint.write(Hint { id: "traffic_stop".into(), title: "Pull over".into(), text: text.into() });
        }
        Word::Again => loud("You in the car in front: to the side, please!"),
        Word::LastTime => loud("For the last time: stop the car!"),
        Word::StayThere => {
            loud("Hey! We were not done. Stop the car!");
            (unit.out, unit.since) = (false, now);
            afresh(&mut unit);
        }
        Word::Greet => talk(&mut out, greeting(fault)),
        Word::Decide | Word::ByPost => {
            let post = word == Word::ByPost;
            let costs = fine(fault).min(wallet.map_or(0, |w| w.funds())).max(0);
            let mercy = p.stops.done == 0 && !post && fault != Fault::Pavement && p.stops.dice.unit() < MERCY;
            if costs == 0 || mercy {
                talk(&mut out, "Let us leave it at a warning this time. Drive carefully.");
            } else {
                pay.write(Pay { amount: -costs, why: "Traffic fine".into() });
                let text: String =
                    if post { "Then the fine comes by post!".into() } else { format!("That makes ${costs}. Drive carefully.") };
                talk(&mut out, &text);
            }
            p.stops.done += 1;
        }
        Word::WaveOn => talk(&mut out, "Never mind, drive on. Carefully!"),
        Word::Lost => out.radio("Let that driver go. All units, back to the round."),
        Word::Fled => {
            out.radio("A driver will not stop for a patrol. Unit in pursuit.");
            p.level.at_least(1, at, now);
            (unit.duty, unit.since) = (Duty::Respond, now);
            p.force.sent(now);
        }
    }
    if word.ends() {
        if word != Word::Fled {
            on_patrol(&mut unit, now);
        }
        p.stops.over(now);
    }
}

/// What the officer at the window says.
fn talk(out: &mut Out, text: &str) {
    out.say.write(Say { who: "Officer".into(), text: text.into(), seconds: 4.0, kind: Spoken::Warning });
}
