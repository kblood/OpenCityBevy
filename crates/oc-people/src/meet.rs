//! Who is beside the player to talk to, to overhear or to walk behind; and what a talk makes them do.

use crate::{
    crowd::Crowd,
    mind::{Doing, Id, Mind, Player},
    streets::Streets,
    temper::Sort,
};
use glam::Vec2;

/// One of the crowd, as others need to know them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Met {
    pub id: Id,
    pub sort: Sort,
    pub nerve: f32,
    pub seed: u32,
}
impl Met {
    fn of(m: &Mind) -> Met {
        Met { id: m.id, sort: m.sort, nerve: m.nerve, seed: m.seed }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Nearby {
    /// Stands or walks right before the player, with time for a word.
    pub facing: Option<Met>,
    /// Stands and speaks to the player.
    pub listens: Option<Id>,
    /// The nearest two who talk with each other.
    pub pair: Option<(Met, Met)>,
    /// Whom the player walks behind.
    pub ahead: Option<Met>,
}

/// What a talk with the player leads to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    /// Stands and looks at the player for so many seconds.
    Listen(f32),
    Leave,
    StepBack,
    Flee,
    ComeAt,
}

/// How near one stands to talk, how far a talk of others is heard, and how close behind somebody is too close.
const TALKS: f32 = 1.9;
const HEARS: f32 = 6.0;
const BEHIND: (f32, f32) = (1.2, 5.5);
const LEVEL: f32 = 1.5;

/// Keeps the nearest.
fn nearer<T>(best: &mut Option<(f32, T)>, distance: f32, what: T) {
    if best.as_ref().is_none_or(|b| distance < b.0) {
        *best = Some((distance, what));
    }
}

impl Crowd {
    /// Looks at everybody once. `way` is where the player looks.
    pub fn nearby(&self, p: &Player, way: Vec2, streets: &Streets) -> Nearby {
        let mut found = Nearby::default();
        if !p.on_foot {
            return found;
        }
        let (mut facing, mut pair, mut ahead) = (None, None, None);
        for m in &self.minds {
            let to = m.at - p.at;
            let far = to.length();
            if far > HEARS || (m.y - p.y).abs() > LEVEL {
                continue;
            }
            match m.doing {
                Doing::Speak(id) if id == p.id => found.listens = Some(m.id),
                Doing::Talk(with) => {
                    // Each pair once, and always the same of them first.
                    if let Some(other) = self.get(with).filter(|o| o.doing == Doing::Talk(m.id) && (m.seed, m.id) < (o.seed, o.id)) {
                        nearer(&mut pair, far, (Met::of(m), Met::of(other)));
                    }
                }
                Doing::Walk => {
                    let goes = m.velocity.normalize_or_zero();
                    let before = far > BEHIND.0 && far < BEHIND.1 && goes.dot(to) > 0.85 * far;
                    if before && m.velocity.length() > 0.6 && p.velocity.dot(goes) > 0.6 {
                        nearer(&mut ahead, far, Met::of(m));
                    }
                }
                _ => {}
            }
            let has_time = match m.doing {
                Doing::Walk | Doing::Idle | Doing::Phone | Doing::Talk(_) => true,
                Doing::Band { place, .. } => place > 0,
                Doing::Speak(id) => id == p.id,
                _ => false,
            };
            if has_time && far < TALKS && way.dot(to) > 0.5 * far && !m.jogs && m.call.is_none() && !m.on_crossing(streets) {
                nearer(&mut facing, far, Met::of(m));
            }
        }
        (found.facing, found.pair, found.ahead) = (facing.map(|f| f.1), pair.map(|f| f.1), ahead.map(|f| f.1));
        found
    }

    /// Does what a talk with the player has led to, unless they have something better to do by now.
    pub fn treat(&mut self, now: f64, streets: &Streets, hero: (Id, Vec2), who: Id, how: How) {
        let Some(m) = self.get_mut(who).filter(|m| !m.dead() && (m.doing.at_ease() || matches!(m.doing, Doing::Speak(_)))) else {
            return;
        };
        match how {
            How::Listen(_) if m.on_crossing(streets) => {}
            How::Listen(seconds) => m.start(Doing::Speak(hero.0), now, seconds),
            How::Leave => m.start(Doing::Walk, now, 0.0),
            How::StepBack => m.start(Doing::BackOff(hero.1), now, 1.6),
            How::Flee => m.flee(hero.1, streets, now),
            How::ComeAt => m.start(Doing::Fight(hero.0), now, 9.0),
        }
    }
}
