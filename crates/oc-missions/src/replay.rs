//! The finished missions, sorted for the phone: the four acts of the story, the side stories, and what the people of the city asked.

use crate::mission::Mission;
use std::collections::BTreeMap;

/// The main story, act by act, in the order in which it is told.
pub const ACTS: [(&str, &[&str]); 4] = [
    (
        "Act 1 - Final Notice",
        &[
            "final-notice",
            "loose-pages",
            "light-fingers",
            "standing-guard",
            "glass-invoice",
            "office-hours",
            "courtesy-call",
            "last-address",
            "night-manifest",
            "quiet-exit",
        ],
    ),
    (
        "Act 2 - Working Capital",
        &[
            "high-water",
            "breathing-room",
            "open-house",
            "ground-school",
            "customer-survey",
            "shallow-end",
            "office-supplies",
            "cleaning-rota",
            "heavy-goods",
            "getaway-arithmetic",
            "quay-credit-job",
            "paid-in-full",
        ],
    ),
    ("Act 3 - Default", &["penmanship", "low-season", "interview-room", "stewardship", "guest-list", "the-regatta", "dead-air"]),
    ("Act 4 - Foreclosure", &["reserve-duty", "completion-day", "the-ledger", "fine-print"]),
];
pub const SIDE: &str = "Side stories";
pub const PEOPLE: &str = "People of the city";

/// Those that are finished and can be played again, by act. An act without any is left out, and so is what is offered again and
/// again anyway.
pub fn finished<'a>(all: &'a BTreeMap<String, Mission>, done: &BTreeMap<String, u32>) -> Vec<(&'static str, Vec<&'a Mission>)> {
    let ready = |m: &&Mission| done.contains_key(&m.id) && !m.again;
    let acts = ACTS.iter().map(|(name, ids)| (*name, ids.iter().filter_map(|id| all.get(*id)).filter(ready).collect()));
    let told = |id: &str| ACTS.iter().any(|(_, ids)| ids.contains(&id));
    let rest = |people: bool| all.values().filter(ready).filter(move |m| !told(&m.id) && m.asked_by.is_some() == people).collect();
    acts.chain([(SIDE, rest(false)), (PEOPLE, rest(true))]).filter(|(_, list): &(_, Vec<_>)| !list.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn all() -> BTreeMap<String, Mission> {
        Mission::read_all(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/missions")).expect("mission files")
    }

    #[test]
    fn the_acts_tell_the_story_in_its_order() {
        let all = all();
        let mut told: Vec<&str> = Vec::new();
        for id in ACTS.iter().flat_map(|(_, ids)| ids.iter().copied()) {
            let m = all.get(id).unwrap_or_else(|| panic!("no mission {id}"));
            assert!(!told.contains(&id), "{id} twice");
            assert!(m.side.is_none() && m.asked_by.is_none() && !m.again, "{id} is not of the story");
            for after in &m.after {
                let one = |a: &str| told.contains(&a.split('/').next().unwrap_or(a));
                assert!(after.split('|').any(one), "{id} is told before {after}");
            }
            told.push(id);
        }
    }

    #[test]
    fn everything_finished_is_listed_once_and_nothing_else() {
        let all = all();
        assert!(finished(&all, &BTreeMap::new()).is_empty());
        let done = all.keys().map(|id| (id.clone(), 1)).collect();
        let acts = finished(&all, &done);
        let names: Vec<&str> = acts.iter().map(|(name, _)| *name).collect();
        assert_eq!((names.len(), names[0], names[4], names[5]), (6, ACTS[0].0, SIDE, PEOPLE));
        let mut ids: Vec<&String> = acts.iter().flat_map(|(_, list)| list).map(|m| &m.id).collect();
        ids.sort();
        assert_eq!(ids, all.values().filter(|m| !m.again).map(|m| &m.id).collect::<Vec<_>>());
        // An act shows only what is finished; what was chosen in a mission is none.
        let done = [("high-water", 1), ("loose-pages", 2), ("fine-print/burn", 1)].map(|(id, n)| (id.to_string(), n)).into();
        let some: Vec<_> = finished(&all, &done).into_iter().map(|(name, list)| (name, list.len(), list[0].id.as_str())).collect();
        assert_eq!(some, [(ACTS[0].0, 1, "loose-pages"), (ACTS[1].0, 1, "high-water")]);
    }
}
