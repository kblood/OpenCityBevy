//! A talk with one of them, as a menu: what they say, what one can answer, and what comes of it.

use crate::{
    life::{Ledger, Quests, next_quest, refuses},
    people::{Favour, Person, Quest, find},
};

/// More letters than this do not fit under a menu.
pub const NOTE: usize = 170;

/// How things stand.
#[derive(Clone, Copy)]
pub struct Facts<'a> {
    pub ledger: &'a Ledger,
    pub quests: &'a Quests,
    /// Hours since the game began.
    pub now: f64,
}

/// One row of the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Quest,
    HowAreYou,
    WhoElse,
    Favour,
    Sorry,
    Bye,
    // ---- the page of an offer
    Yes,
    NotNow,
    // ---- where to
    Place(usize),
}

/// What comes of an answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Come {
    Stays,
    /// It is over, with a last word.
    Bye,
    /// This mission is to begin with them.
    Begins(&'static str),
    /// They told of somebody.
    Tells(&'static Person),
    /// They do it now; with the place that was chosen.
    Does(Favour, Option<usize>),
    /// The player said sorry.
    Sorry,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Page {
    #[default]
    Main,
    Offer,
    Where,
}

pub struct Talk {
    pub who: &'static Person,
    page: Page,
    pub chosen: usize,
    /// What they say.
    pub note: String,
    /// How many answers and names they have given.
    turns: [usize; 2],
}

/// What they say when a talk begins.
pub fn hello(who: &Person, facts: &Facts) -> &'static str {
    let life = facts.ledger.get(who.id);
    if life.is_cold(facts.now) {
        return who.hello[0];
    }
    let latest = who.after.iter().rev().find(|(what, _)| facts.quests.done.contains(*what));
    match latest {
        Some((_, line)) => line,
        None => who.hello[if life.opinion(facts.now) >= crate::life::WARM { 2 } else { 1 }],
    }
}

impl Talk {
    /// `turn` is any number that differs from talk to talk: they do not begin with the same story every time.
    pub fn new(who: &'static Person, facts: &Facts, turn: usize) -> Talk {
        Talk { who, page: Page::Main, chosen: 0, note: hello(who, facts).into(), turns: [turn; 2] }
    }

    fn quest(&self, facts: &Facts) -> Option<&'static Quest> {
        next_quest(self.who, facts.ledger, facts.quests)
    }

    pub fn rows(&self, facts: &Facts) -> Vec<Ask> {
        match self.page {
            Page::Offer => vec![Ask::Yes, Ask::NotNow],
            Page::Where => {
                let n = if let Favour::Ride(places) = self.who.favour { places.len() } else { 0 };
                (0..n).map(Ask::Place).chain([Ask::NotNow]).collect()
            }
            Page::Main if facts.ledger.get(self.who.id).is_cold(facts.now) => vec![Ask::Sorry, Ask::Bye],
            Page::Main => {
                let asks = self.quest(facts).map(|_| Ask::Quest);
                let favour = (refuses(self.who, facts.ledger, facts.quests, facts.now) != Some(None)).then_some(Ask::Favour);
                asks.into_iter().chain([Ask::HowAreYou, Ask::WhoElse]).chain(favour).chain([Ask::Bye]).collect()
            }
        }
    }

    /// A row's words, what stands at its right, and whether it cannot be had.
    pub fn text(&self, ask: Ask, facts: &Facts) -> (&'static str, &'static str, bool) {
        match ask {
            Ask::Quest if facts.quests.busy => ("Can I help you with something?", "after your job", true),
            Ask::Quest if self.quest(facts).is_some_and(|q| facts.ledger.get(self.who.id).tried == q.id) => {
                ("Shall we try that again?", "", false)
            }
            Ask::Quest => ("Can I help you with something?", "", false),
            Ask::HowAreYou => ("How are you?", "", false),
            Ask::WhoElse => ("Who else should I know?", "", false),
            Ask::Favour => {
                let no = refuses(self.who, facts.ledger, facts.quests, facts.now).is_some();
                (self.who.favour_lines[0], if no { "not now" } else { "" }, no)
            }
            Ask::Sorry => ("I'm sorry.", "", false),
            Ask::Bye => ("Goodbye.", "", false),
            Ask::Yes => ("I'll do it.", "", false),
            Ask::NotNow => ("Not now.", "", false),
            Ask::Place(n) => (if let Favour::Ride(places) = self.who.favour { places[n].0 } else { "" }, "", false),
        }
    }

    /// Up or down the list.
    pub fn step(&mut self, down: bool, facts: &Facts) {
        let n = self.rows(facts).len();
        self.chosen = (self.chosen + if down { 1 } else { n - 1 }) % n;
    }

    fn back(&mut self) -> Come {
        (self.page, self.chosen) = (Page::Main, 0);
        self.note = "All right. Another time.".into();
        Come::Stays
    }
    /// The key that leaves a page.
    pub fn leave(&mut self) -> Come {
        if self.page == Page::Main { Come::Bye } else { self.back() }
    }

    /// Takes the chosen row.
    pub fn take(&mut self, facts: &Facts) -> Come {
        let rows = self.rows(facts);
        let ask = rows[self.chosen.min(rows.len() - 1)];
        match ask {
            Ask::Quest => {
                let Some(q) = self.quest(facts) else { return Come::Stays };
                if facts.quests.busy {
                    self.note = "You have something on already. One thing at a time, or both go wrong.".into();
                    return Come::Stays;
                }
                (self.page, self.chosen, self.note) = (Page::Offer, 0, q.offer.into());
                Come::Stays
            }
            Ask::HowAreYou => {
                self.note = self.who.how[self.turns[0] % self.who.how.len()].into();
                self.turns[0] += 1;
                Come::Stays
            }
            Ask::WhoElse => self.tells(facts),
            Ask::Favour => match refuses(self.who, facts.ledger, facts.quests, facts.now) {
                Some(why) => {
                    self.note = why.unwrap_or_default().into();
                    Come::Stays
                }
                None if matches!(self.who.favour, Favour::Ride(_)) => {
                    (self.page, self.chosen, self.note) = (Page::Where, 0, self.who.favour_lines[1].into());
                    Come::Stays
                }
                None => {
                    self.note = self.who.favour_lines[1].into();
                    Come::Does(self.who.favour, None)
                }
            },
            Ask::Place(n) => Come::Does(self.who.favour, Some(n)),
            Ask::Sorry => {
                self.note = "Hm. We'll see. Words are cheap, and I'm still counting.".into();
                Come::Sorry
            }
            Ask::Bye => Come::Bye,
            Ask::Yes => self.quest(facts).map_or(Come::Stays, |q| Come::Begins(q.id)),
            Ask::NotNow => self.back(),
        }
    }

    /// First of those whom the player does not know.
    fn tells(&mut self, facts: &Facts) -> Come {
        let life = |id: &str| facts.ledger.get(id);
        let fresh = self.who.knows.iter().find(|(id, _)| !life(id).known() && !life(id).gone);
        let any = &self.who.knows[self.turns[1] % self.who.knows.len()];
        self.turns[1] += 1;
        let (id, line) = fresh.unwrap_or(any);
        let Some(p) = find(id) else { return Come::Stays };
        if life(id).gone {
            self.note = p.gone.into();
            return Come::Stays;
        }
        self.note = (*line).into();
        Come::Tells(p)
    }
}
