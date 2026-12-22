//! A finished mission once more. The game is laid aside before and put back afterwards, so nothing of it counts: no money, no word of
//! the story, no scratch on a car. See [`Memory`].

use super::{
    Desk,
    stage::{Hero, Stage},
    story, sweep,
};
use crate::{
    phone::Phone,
    wants::{Memory, SetTruce, SetWanted},
};
use bevy::prelude::*;
use oc_contract::*;

/// The missions that end the story, and where: as long as they are played again it has not ended yet.
const LAST: [&str; 2] = ["the-ledger", "fine-print"];
const TOWER: &str = "sawgrass-tower";
/// The game is laid aside within a few frames, or not at all.
const ASKS: f64 = 2.0;
/// For the player to be set down at the start.
const SET_DOWN: f64 = 0.6;
/// After it is passed.
const ENJOYS: f64 = 5.0;
/// The player may have to get out of a car first, or up from the ground.
const GIVES_UP: f64 = 10.0;

pub struct Replay {
    pub id: String,
    step: Step,
    /// Since when it is at this step.
    since: f64,
    won: bool,
    /// What the map showed before.
    tracked: Option<String>,
    /// Where the player stood, in case the game does not come back.
    home: (Vec3, f32),
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// The game is being laid aside.
    Asking,
    /// The player is brought to the start.
    Moving,
    Playing,
    /// Passed, given up or left.
    Over,
    /// The game was asked back, last at this time.
    Back(f64),
}

impl Replay {
    fn go(&mut self, step: Step, now: f64) {
        (self.step, self.since) = (step, now);
    }
    /// Whether a game that is loaded now is the one that was laid aside.
    pub fn comes_back(&self) -> bool {
        matches!(self.step, Step::Back(_))
    }
}

/// Chosen on the phone.
pub fn start(desk: &mut Desk, st: &mut Stage, hero: &Hero, id: String) {
    if desk.is_busy() || hero.car.is_some() || !desk.done.contains_key(&id) {
        return;
    }
    st.memory.write(Memory::Keep);
    let at = Vec3::new(hero.at().x, st.height(hero.id), hero.at().y);
    let (home, tracked) = ((at, hero.pose.yaw), desk.tracked.clone());
    desk.replay = Some(Replay { id, step: Step::Asking, since: st.now(), won: false, tracked, home });
}

pub fn think(desk: &mut Desk, st: &mut Stage, hero: &Hero) {
    let Some(mut r) = desk.replay.take() else {
        // Nobody will ask for it any more, and nothing is saved as long as it is there.
        if st.kept.0 {
            st.memory.write(Memory::Drop);
        }
        return;
    };
    let now = st.now();
    let waited = now - r.since;
    match r.step {
        Step::Asking if st.kept.0 => {
            let Some(at) = desk.missions.get(&r.id).and_then(|m| m.start.at(&desk.map)) else {
                st.memory.write(Memory::Drop);
                return;
            };
            sweep(desk, st);
            if LAST.contains(&r.id.as_str()) {
                st.set_truce.write(SetTruce { hideout: TOWER.into(), on: false });
            }
            let at = st.ground(at);
            st.heat.write(SetWanted { stars: 0, at });
            st.teleport.write(Teleport { who: hero.id, at, yaw: 0.0 });
            r.go(Step::Moving, now);
        }
        Step::Asking if waited > ASKS => {
            st.memory.write(Memory::Drop);
            st.answer("Not now. Try again in a moment.", false);
            return;
        }
        Step::Moving if waited > SET_DOWN => {
            r.go(Step::Playing, now);
            if let Some(mission) = desk.missions.get(&r.id).cloned() {
                story::begin(desk, st, mission);
            }
        }
        Step::Playing if desk.story.is_none() => r.go(Step::Over, now),
        Step::Over => {
            let film = st.filming.as_ref().is_some_and(|f| f.on);
            let rest = if r.won { ENJOYS } else { 0.0 };
            if waited > rest && !hero.dead && !film {
                st.memory.write(Memory::Back);
                r.go(Step::Back(now), now);
            }
        }
        Step::Back(_) if waited > GIVES_UP => {
            // It does not come. Then at least the place is right.
            st.memory.write(Memory::Drop);
            st.teleport.write(Teleport { who: hero.id, at: r.home.0, yaw: r.home.1 });
            desk.tracked = r.tracked;
            return;
        }
        Step::Back(asked) if now - asked > 2.0 => {
            st.memory.write(Memory::Back);
            r.step = Step::Back(now);
        }
        _ => {}
    }
    desk.replay = Some(r);
}

/// The player has had enough of it, whatever they are at.
pub fn leave(desk: &mut Desk, st: &mut Stage) {
    let Some(mut r) = desk.replay.take() else { return };
    if let Some(mut story) = desk.story.take() {
        if story.close(st) {
            st.ended.write(MissionEnded { id: r.id.clone(), won: false });
        }
        story::leave(desk, st);
    }
    match r.step {
        // Nothing has happened yet.
        Step::Asking => {
            st.memory.write(Memory::Drop);
            return;
        }
        Step::Back(_) => {}
        _ => {
            r.won = false;
            r.go(Step::Over, st.now());
        }
    }
    desk.replay = Some(r);
}

/// It is passed once more. Everything that a mission leaves behind is left out.
pub fn won(story: &story::Story, desk: &mut Desk, st: &mut Stage) {
    let run = &story.run;
    let m = &run.mission;
    st.tell(format!("{} - passed again, for the fun of it", m.name), true);
    st.play("mission_passed");
    story::leave(desk, st);
    st.ended.write(MissionEnded { id: m.id.clone(), won: true });
    st.film(m, &story::end(run));
    if let Some(r) = &mut desk.replay {
        r.won = true;
    }
}

/// The end of the story is played again, and so it is open.
pub fn reopens(desk: &Desk) -> bool {
    desk.replay.as_ref().is_some_and(|r| LAST.contains(&r.id.as_str()) && r.step != Step::Asking)
}

/// The game is back: the phone is the same as before, with its messages, and the map shows what it showed.
pub fn settle(desk: &mut Desk, st: &mut Stage, phone: Phone, r: Replay) {
    (desk.phone, desk.tracked) = (phone, r.tracked);
    st.tell("You are back where you were.", false);
}
