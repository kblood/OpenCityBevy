//! What the player can do here: the ticket, the card for photographs, the feeding round, and bringing back those that got out.

use crate::{
    Luck,
    kind::Kind,
    layout::*,
    wants::{News, Senses},
};
use glam::Vec2;

pub const PRICE: i64 = 14;
/// A bag of fried dough, and how much good it does.
pub const SNACK: i64 = 6;
pub const FILLS: f32 = 20.0;
/// So many kinds fill the card.
pub const CARD: u32 = 10;
const PICTURE: i64 = 5;
const FULL_CARD: i64 = 100;
/// The feeding round: pens, dollars for each, seconds in which there is something on top, and that.
pub const STOPS: usize = 4;
pub const TIP: i64 = 45;
const IN_TIME: f32 = 300.0;
const BONUS: i64 = 60;
/// Those that got out: dollars for each, and for the last; and how long the keepers wait before they do it themselves.
pub const EACH: i64 = 60;
pub const ALL_HOME: i64 = 120;
const PATIENCE: f32 = 660.0;
/// What each further round of a day pays, in percent. After the last one there is none until tomorrow.
const PARTS: [i64; 4] = [100, 75, 50, 25];

/// The pens on a round, in the order one walks past them.
const ALONG: [usize; 9] = [OSTRICHES, KANGAROOS, BEARS, FLAMINGOS, TORTOISES, RHINOS, TIGER, GORILLAS, MONKEYS];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Round {
    pub pens: [usize; STOPS],
    /// How many have their food.
    pub done: usize,
    /// Seconds since it began.
    pub time: f32,
    /// What it pays, in percent, and the day it began.
    part: i64,
    day: u32,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loose {
    pub all: usize,
    pub home: usize,
    /// How many of those the player brought.
    pub brought: usize,
    pub time: f32,
}

/// All that is saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kept {
    pub season: bool,
    pub card: u32,
    /// Days: of the ticket, on which the player may not come in, on which some got out.
    pub ticket: Option<u32>,
    pub barred: Option<u32>,
    pub fled: Option<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct Tasks {
    /// The day the ticket is for.
    ticket: Option<u32>,
    /// The day on which nobody sells the player anything.
    barred: Option<u32>,
    /// For the full card, and saved.
    pub season: bool,
    /// One bit for each kind on the card.
    card: u32,
    pub round: Option<Round>,
    /// A day, and how many rounds were paid on it.
    rounds: (u32, usize),
    /// A bucket for those that got out.
    lure: bool,
    pub loose: Option<Loose>,
    /// The last day on which some got out.
    pub fled: Option<u32>,
}

impl Tasks {
    /// As after loading a game.
    pub fn with(k: Kept) -> Tasks {
        Tasks { season: k.season, card: k.card, ticket: k.ticket, barred: k.barred, fled: k.fled, ..Tasks::default() }
    }
    pub fn kept(&self) -> Kept {
        Kept { season: self.season, card: self.card, ticket: self.ticket, barred: self.barred, fled: self.fled }
    }
    /// What a round pays now, in percent.
    pub fn part(&self, day: u32) -> Option<i64> {
        PARTS.get(if self.rounds.0 == day { self.rounds.1 } else { 0 }).copied()
    }
    /// The turnstile lets the player through.
    pub fn admitted(&self, day: u32) -> bool {
        !self.is_barred(day) && (self.season || self.ticket == Some(day))
    }
    pub fn is_barred(&self, day: u32) -> bool {
        self.barred == Some(day)
    }
    pub fn bucket(&self) -> bool {
        self.round.is_some() || self.lure && self.loose.is_some()
    }
    /// Where the round goes next.
    pub fn stop(&self) -> Option<Vec2> {
        self.round.map(|r| PENS[r.pens[r.done]].server())
    }

    pub fn buys(&mut self, s: &Senses, news: &mut Vec<News>) {
        let Some(h) = s.hero else { return };
        if self.is_barred(s.day) {
            return news.push(News::Reply("NOT TODAY. THE ANIMALS HAVE ASKED US.".into()));
        }
        if h.funds < PRICE {
            return news.push(News::Reply(format!("A TICKET IS ${PRICE}. THE HEDGE IS FREE, BUT WE NEVER SAID SO.")));
        }
        self.ticket = Some(s.day);
        news.push(News::Pay { amount: -PRICE, why: "Zoo ticket" });
        news.push(News::Sound { name: "cash", at: h.at, volume: 0.6, pitch: 1.0 });
        let card = CARD - self.card.count_ones().min(CARD);
        news.push(News::Reply(if self.season || card == 0 {
            "VALID UNTIL MIDNIGHT. SO IS THE TIGER.".into()
        } else {
            format!("VALID TODAY. PHOTOGRAPH {card} DIFFERENT ANIMALS AND WE GIVE YOU A SEASON TICKET.")
        }));
    }

    pub fn eats(&mut self, s: &Senses, news: &mut Vec<News>) {
        let Some(h) = s.hero else { return };
        if h.funds < SNACK {
            return news.push(News::Reply(format!("FRIED DOUGH IS ${SNACK}. LOOKING IS FREE.")));
        }
        news.push(News::Pay { amount: -SNACK, why: "Fried dough at the zoo" });
        news.push(News::Heal(FILLS));
        news.push(News::Sound { name: "cash", at: h.at, volume: 0.5, pitch: 1.1 });
        news.push(News::Reply("FRIED DOUGH. THE SPARROWS ARE WATCHING.".into()));
    }

    /// The player took a picture, with this animal in it.
    pub fn snaps(&mut self, kind: Kind, s: &Senses, news: &mut Vec<News>) {
        let bit = 1 << kind as u32;
        if self.season || self.card & bit != 0 || self.is_barred(s.day) {
            return;
        }
        self.card |= bit;
        let n = self.card.count_ones();
        if n < CARD {
            news.push(News::Pay { amount: PICTURE, why: "Picture for the zoo's calendar" });
            news.push(News::Reply(format!("PHOTO CARD: {}  {n}/{CARD}", kind.name().to_uppercase())));
        } else {
            self.season = true;
            news.push(News::Pay { amount: FULL_CARD, why: "The zoo's photo card is full" });
            news.push(News::Big("SEASON TICKET".into()));
            news.push(News::Reply(format!("{CARD} ANIMALS, NONE OF THEM YOUR THUMB. THE ZOO IS YOURS UNTIL FURTHER NOTICE.")));
        }
    }

    pub fn sets_out(&mut self, day: u32, luck: &mut Luck, news: &mut Vec<News>) {
        let Some(part) = self.part(day) else { return };
        let first = luck.below(ALONG.len());
        let pens = std::array::from_fn(|i| ALONG[(first + i) % ALONG.len()]);
        self.round = Some(Round { pens, done: 0, time: 0.0, part, day });
        let (first, tip) = (PENS[pens[0]].name, TIP * part / 100);
        news.push(News::Reply(format!("FEEDING ROUND: FIRST THE {first}. ${tip} EACH, MORE IF YOU ARE QUICK.")));
    }
    /// Tips the food out where it belongs; which pen that is.
    pub fn tips_out(&mut self, news: &mut Vec<News>) -> Option<usize> {
        let r = self.round.as_mut()?;
        let pen = r.pens[r.done];
        r.done += 1;
        if r.done == 1 {
            // From the first bucket on it counts.
            self.rounds = (r.day, if self.rounds.0 == r.day { self.rounds.1 + 1 } else { 1 });
        }
        news.push(News::Pay { amount: TIP * r.part / 100, why: "Feeding round at the zoo" });
        if r.done < STOPS {
            news.push(News::Reply(format!("NEXT: {}", PENS[r.pens[r.done]].name)));
        } else if r.time < IN_TIME {
            news.push(News::Pay { amount: BONUS * r.part / 100, why: "Quick feeding round" });
            news.push(News::Reply("ROUND DONE, AND IN TIME. THE HIPPO WOULD CLAP IF IT COULD.".into()));
            self.round = None;
        } else {
            news.push(News::Reply("ROUND DONE. NOBODY WENT HUNGRY, SOME WENT GRUMPY.".into()));
            self.round = None;
        }
        Some(pen)
    }

    pub fn opens(&mut self, day: u32, all: usize, news: &mut Vec<News>) {
        self.loose = Some(Loose { all, home: 0, brought: 0, time: 0.0 });
        (self.fled, self.round, self.lure) = (Some(day), None, false);
        news.push(News::Big("THE GATES ARE OPEN".into()));
        news.push(News::Tell(format!("{all} ANIMALS ARE OUT. LEAD THEM HOME WITH A BUCKET, YOUR HORN OR A SLOW CAR. NOBODY GETS HURT.")));
        news.push(News::Radio(
            "Tamarind Zoo reports that some of its residents have gone for a walk. If a zebra asks you for directions, the answer is north.",
        ));
    }
    pub fn takes_lure(&mut self, news: &mut Vec<News>) {
        self.lure = true;
        news.push(News::Reply("GO NEAR THEM, THEN WALK. THEY FOLLOW THE BUCKET, NOT YOU.".into()));
    }
    /// One is back in its pen. The zoo pays whoever `brought` it, but nobody who is not welcome today.
    pub fn comes_home(&mut self, kind: Kind, brought: bool, day: u32, news: &mut Vec<News>) {
        let thanks = brought && !self.is_barred(day);
        let Some(l) = &mut self.loose else { return };
        l.home += 1;
        if thanks {
            l.brought += 1;
            news.push(News::Pay { amount: EACH, why: "Brought an animal home" });
        }
        if l.home < l.all {
            let how = if thanks { "IS HOME." } else { "RAN HOME BY ITSELF. NOBODY PAYS FOR THAT." };
            news.push(News::Tell(format!("THE {} {how} {} TO GO.", kind.name().to_uppercase(), l.all - l.home)));
        } else {
            // For all of them, or a part of it.
            let bonus = ALL_HOME * l.brought as i64 / l.all.max(1) as i64;
            if bonus > 0 && self.barred != Some(day) {
                news.push(News::Pay { amount: bonus, why: "The zoo is complete" });
            }
            news.push(News::Big("ALL HOME".into()));
            news.push(News::Tell("THE ZOO IS COMPLETE. THEY HAVE COUNTED THE PENGUINS TWICE.".into()));
            news.push(News::Radio("Tamarind Zoo is complete again. The penguins say they had been meaning to come back anyway."));
            self.loose = None;
        }
    }

    /// Hurting an animal ends the day here.
    pub fn harms(&mut self, day: u32, news: &mut Vec<News>) {
        if !self.is_barred(day) {
            news.push(News::Tell("THAT WAS YOUR TICKET. THE ZOO DOES NOT WANT TO SEE YOU TODAY.".into()));
        }
        (self.barred, self.round, self.lure) = (Some(day), None, false);
    }

    /// Time passes. True when the keepers fetch those that are still out.
    pub fn tick(&mut self, s: &Senses, dt: f32, news: &mut Vec<News>) -> bool {
        if let Some(r) = &mut self.round {
            r.time += dt;
            // Buckets stay here.
            if s.hero.is_some_and(|h| away(crate::flat(h.at)) > 30.0) {
                self.round = None;
                news.push(News::Tell("YOU LEFT THE BUCKET AT THE GATE. THE ROUND GOES TO SOMEBODY ELSE.".into()));
            }
        }
        let Some(l) = &mut self.loose else { return false };
        l.time += dt;
        if l.time < PATIENCE {
            return false;
        }
        (self.loose, self.lure) = (None, false);
        news.push(News::Tell("THE KEEPERS FETCHED THE REST. THEY WOULD RATHER NOT SAY HOW.".into()));
        true
    }
    /// The player has gone away.
    pub fn leave(&mut self, news: &mut Vec<News>) {
        if self.loose.is_some() {
            news.push(News::Tell("YOU ARE FAR FROM THE ZOO. ITS KEEPERS BRING THE REST HOME.".into()));
        }
        (self.loose, self.round, self.lure) = (None, None, false);
    }
}
