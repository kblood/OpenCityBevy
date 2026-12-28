//! The phone's page of people: whom the player knows, what they still ask for, what was done, and whom one can ring.

use crate::{
    life::{Standing, next_quest, refuses, standing},
    people::{PEOPLE, Person},
    talk::Facts,
};

/// The list, or one of them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Page {
    pub of: Option<&'static Person>,
    pub chosen: usize,
}
impl PartialEq for Person {
    fn eq(&self, other: &Person) -> bool {
        self.id == other.id
    }
}
impl std::fmt::Debug for Person {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.id)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub text: String,
    pub right: String,
    pub note: String,
    pub greyed: bool,
    pub does: Press,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Nothing,
    Open(&'static Person),
    /// Puts the map's mark where they are now.
    Mark(&'static Person),
    Ring(&'static Person),
}

fn row(text: impl Into<String>, right: impl Into<String>, note: impl Into<String>, does: Press) -> Row {
    Row { text: text.into(), right: right.into(), note: note.into(), greyed: false, does }
}

pub fn known(facts: &Facts) -> impl Iterator<Item = &'static Person> {
    let ledger = facts.ledger;
    PEOPLE.iter().copied().filter(move |p| ledger.get(p.id).known())
}

fn state(p: &'static Person, facts: &Facts) -> String {
    let life = facts.ledger.get(p.id);
    match standing(p, facts.ledger, facts.quests) {
        Standing::Gone => "gone".into(),
        Standing::Done => "friend".into(),
        _ if life.is_away(facts.now) => "in hospital".into(),
        _ if !life.met => "not met".into(),
        Standing::Open(n) => format!("{n} of {}", p.quests.iter().filter(|q| !q.is_extra()).count()),
    }
}

/// How somebody's quest went, or why there is nothing to say.
fn ends(p: &'static Person, facts: &Facts) -> Vec<Row> {
    let next = next_quest(p, facts.ledger, facts.quests);
    let gone = facts.ledger.get(p.id).gone;
    let of = |q: &'static crate::people::Quest| {
        let end = q.ends.iter().find(|e| facts.quests.done.contains(e.0));
        match end {
            Some((_, end)) if facts.quests.done.contains(q.id) => Some(row(q.name, "done", *end, Press::Nothing)),
            _ if gone => None,
            _ if next.is_some_and(|n| n.id == q.id) => {
                Some(row(q.name, "open", format!("{} will tell you more.", p.first()), Press::Mark(p)))
            }
            _ => None,
        }
    };
    p.quests.iter().filter_map(of).collect()
}

impl Page {
    pub fn title(&self) -> &'static str {
        self.of.map_or("People", |p| p.name)
    }

    pub fn rows(&self, facts: &Facts, hour: f32) -> Vec<Row> {
        let Some(p) = self.of else {
            let mut all: Vec<Row> = known(facts).map(|p| row(p.name, state(p, facts), p.about, Press::Open(p))).collect();
            if all.is_empty() {
                let note = "People who live here stand about like everybody else. Those with a small light over them have something on their mind.";
                all.push(Row { greyed: true, ..row("Nobody yet", "", note, Press::Nothing) });
            }
            return all;
        };
        let life = facts.ledger.get(p.id);
        let mut all = Vec::new();
        if life.gone {
            all.push(row("Not there any more", "", p.gone, Press::Nothing));
        } else if life.is_away(facts.now) {
            all.push(row("In hospital", "", format!("{} had an accident, and is back in a day or two.", p.first()), Press::Nothing));
        } else {
            let now = p.spot(hour, &facts.quests.done).words;
            all.push(row("Show on the map", "", format!("At this hour: {now}."), Press::Mark(p)));
            if p.favour.by_phone() && p.is_done(&facts.quests.done) {
                let no = refuses(p, facts.ledger, facts.quests, facts.now).flatten();
                let note = no.unwrap_or(p.favour.text());
                all.push(Row { greyed: no.is_some(), ..row(format!("Ring {}", p.first()), "", note, Press::Ring(p)) });
            }
        }
        all.extend(ends(p, facts));
        if p.is_done(&facts.quests.done) && !life.gone && !p.favour.by_phone() {
            all.push(row("Thanks", "", format!("{}.", p.favour.text()), Press::Nothing));
        }
        all
    }

    /// The row on the phone's own first page: how many, and a word.
    pub fn front(facts: &Facts) -> (String, String) {
        let open = known(facts).filter(|p| facts.ledger.get(p.id).met && next_quest(p, facts.ledger, facts.quests).is_some()).count();
        let right = if open > 0 { format!("{open} open") } else { String::new() };
        (right, "Whom you know, what they ask for, and where they are.".into())
    }
}
