//! A mission's thing in a hideout of `oc-hideouts`. When nobody answers, the mission's own stand-ins guard it.

use super::flat;
use super::{
    Heard,
    cast::{Job, Troupe},
    stage::Stage,
};
use crate::{
    mission::{Guards, What},
    run::{Run, Thing},
    wants::{Happened, PlaceThing, Reserve, SetAlarm, SetTruce, Unreserve},
};

const KEY: &str = "thing";

#[derive(Default)]
pub struct Den {
    /// The hideout that is ours.
    id: Option<String>,
    taken: bool,
    alarm: bool,
}

/// The hideout, and the thing in it if there is one.
fn wish(run: &Run) -> Option<(&str, Option<&str>)> {
    let taken = run.mission.goals.iter().find_map(|g| match &g.what {
        What::Take { thing, hideout: Some(id), .. } => Some((id.as_str(), Some(thing.as_str()))),
        _ => None,
    });
    taken.or(run.mission.hideout.as_deref().map(|id| (id, None)))
}

impl Den {
    /// Asks for the hideout that the mission wants, at its start and for each new try.
    pub fn ask(&mut self, run: &Run, st: &mut Stage) {
        let Some((hideout, _)) = wish(run).filter(|_| !st.hideouts.0.is_empty()) else { return };
        (self.taken, self.alarm) = (false, false);
        st.reserve.write(Reserve { by: run.mission.id.clone(), hideout: hideout.into(), fresh: true });
        if let Some(id) = &self.id {
            // A new try also starts quiet when the player is still inside and the hideout cannot be made fresh.
            st.set_alarm.write(SetAlarm { hideout: id.clone(), on: false });
            self.place(run, st);
            self.tell(run, st);
        }
    }

    /// Tells the guards what the present goal wants of them.
    pub fn tell(&self, run: &Run, st: &mut Stage) {
        let Some(hideout) = self.id.clone() else { return };
        match run.guards() {
            Some(Guards::Truce) => _ = st.set_truce.write(SetTruce { hideout, on: true }),
            Some(Guards::Alarm) => _ = st.set_alarm.write(SetAlarm { hideout, on: true }),
            None => {}
        }
    }

    /// Nothing is put there any more once the player has it: that would be a second one.
    fn place(&self, run: &Run, st: &mut Stage) {
        let wanted =
            run.mission.goals[run.goal..].iter().any(|g| matches!(g.what, What::Take { hideout: Some(_), .. })) || run.goal < usize::MAX;
        if let (Some(id), Some((_, Some(thing))), true) = (&self.id, wish(run), wanted) {
            st.place.write(PlaceThing { by: run.mission.id.clone(), hideout: id.clone(), key: KEY.into(), name: thing.into() });
        }
    }

    pub(super) fn hear(&mut self, run: &mut Run, troupe: &mut Troupe, heard: &Heard, st: &mut Stage) {
        self.alarm = false;
        // Nothing is made fresh while the player is inside, as at the start of a mission that goes on from another.
        for r in heard.reserved.iter().filter(|r| self.id.is_none() && r.by == run.mission.id && r.refused == "inside") {
            st.reserve.write(Reserve { by: r.by.clone(), hideout: r.hideout.clone(), fresh: false });
        }
        if self.id.is_none()
            && let Some(r) = heard.reserved.iter().find(|r| r.by == run.mission.id && r.refused.is_empty())
        {
            self.id = Some(r.hideout.clone());
            run.hideout = true;
            for (id, _) in run.mission.people.iter().filter(|(_, p)| p.stand_in) {
                troupe.dismiss_one(Job::Story, id, st.now());
            }
            self.place(run, st);
            self.tell(run, st);
        }
        for news in heard.hideouts.iter().filter(|n| self.id.as_ref() == Some(&n.hideout)) {
            match &news.what {
                Happened::Alarm => self.alarm = true,
                Happened::ThingTaken { key } => self.taken |= key == KEY,
            }
        }
    }

    pub fn alarm(&self) -> bool {
        self.alarm
    }
    /// The thing of the present goal, when it lies in a hideout that is ours.
    pub fn thing(&self, run: &Run, st: &Stage) -> Option<Thing> {
        let What::Take { hideout: Some(_), .. } = &run.now().what else { return None };
        let id = self.id.as_ref()?;
        let (_, heart) = st.hideouts.0.iter().find(|(h, _)| h == id)?;
        Some(Thing { at: flat(*heart), taken: self.taken })
    }

    /// The mission is over.
    pub fn leave(&mut self, run: &Run, st: &mut Stage) {
        if self.id.take().is_some() {
            st.unreserve.write(Unreserve { by: run.mission.id.clone() });
        }
    }
}
