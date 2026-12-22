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
