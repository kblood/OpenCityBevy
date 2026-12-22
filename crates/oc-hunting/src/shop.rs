//! What lies on the lodge's counter.

use crate::{
    hunt::{Hunting, LOANS, kilo},
    kinds::GAME,
    law::{FEE, LASTS},
    lodge::{COUNTER, YARD},
    tasks::{self, First, Job, TRUST, glade},
    wants::{News, See, Told, Who},
};

pub const CALL: i64 = 35;
pub const FEED: i64 = 6;
pub const MOST_FEED: u32 = 5;
/// Bolts and long rounds: how many, and what they cost.
const BOLTS: (u32, i64) = (5, 15);
const ROUNDS: (u32, i64) = (10, 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Licence,
    Sell,
    /// By the place in [`LOANS`].
    Borrow(usize),
    GiveBack(usize),
    Buy(usize),
    Bolts,
    Rounds,
    Call,
    Feed,
    Work(Job),
    Stag,
    Board,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub row: Row,
    pub text: String,
    pub right: String,
    /// It cannot be had now; the note says why.
    pub greyed: bool,
    pub note: String,
}

/// What the lodge calls what it lends, by the place in [`LOANS`].
pub fn name(i: usize) -> &'static str {
    ["crossbow", "scoped rifle"][i]
}

impl Hunting {
    /// All rows as they are now.
    pub fn counter(&self, s: &See) -> Vec<Line> {
        let now = s.now();
        let mut all = Vec::new();
        let mut line = |row: Row, text: &str, right: String, greyed: bool, note: String| {
            all.push(Line { row, text: text.into(), right, greyed, note });
        };
        let price = |cost: i64| (format!("${cost}"), s.cash < cost);

        let lying = self.bag.at(COUNTER, YARD, s.cars);
        if !lying.is_empty() {
            let sum: i64 = lying.iter().map(|c| c.worth()).sum();
            let text = if lying.len() == 1 { format!("Sell the {}", lying[0].game.name) } else { format!("Sell all {}", lying.len()) };
            let kilos = lying.iter().map(|c| c.kilos).sum::<f32>();
            line(Row::Sell, &text, format!("+${sum}"), false, format!("{}. One clean shot pays best.", kilo(kilos)));
        }
        let (right, poor) = price(FEE);
        let mut law = self.law;
        let limits = GAME.map(|g| format!("{} {}", g.limit, g.name)).join(", ");
        if self.law.banned(now) {
            line(Row::Licence, "Hunting licence", "Not you".into(), true, "You shot at something protected. Three days.".into());
        } else if !self.licensed(s) {
            line(Row::Licence, "Hunting licence, a week", right, poor, format!("A day: {limits}. All else is protected."));
        } else if law.renew(now) {
            let left = (self.law.until - now).ceil();
            line(Row::Licence, "One more week", right, poor, format!("Yours is good for {left:.0} more days."));
        }
        for (i, (id, a_day, new)) in LOANS.into_iter().enumerate() {
            let lent = self.kit.lent[i].is_some();
            let what = name(i);
            if lent {
                line(
                    Row::GiveBack(i),
                    &format!("Hand back the {what}"),
                    format!("${a_day} a day"),
                    false,
                    format!("Today is paid. If you lose it, it costs you ${new}."),
                );
                continue;
            }
            if s.has(id) {
                continue;
            }
            let note = [
                "Quiet, one bolt, good for 45 metres. Creep up to them.",
                "Reaches 200 metres, and everybody hears it. The sprint key holds your breath.",
            ][i];
            let (right, poor) = price(a_day);
            line(Row::Borrow(i), &format!("Borrow the {what}"), format!("{right} a day"), poor || s.arms.is_none(), note.into());
            let (right, poor) = price(new);
            line(Row::Buy(i), &format!("Buy a {what}"), right, poor, note.into());
        }
        if s.has("crossbow") {
            let (right, poor) = price(BOLTS.1);
            line(Row::Bolts, "Five bolts", right, poor, "The quiver holds five, and one is on the string.".into());
        }
        if s.has("marksman") {
            let (right, poor) = price(ROUNDS.1);
            line(Row::Rounds, "10 long rounds", right, poor, "For the scoped rifle.".into());
        }
        if !self.kit.call {
            let (right, poor) = price(CALL);
            line(
                Row::Call,
                "Deer and boar call",
                right,
                poor,
                "The blocking key calls, with a hunting weapon in hand. Not too often.".into(),
            );
        }
        let (right, poor) = price(FEED);
        let full = self.kit.feed >= MOST_FEED;
        let note = if full {
            "You rattle already.".into()
        } else {
            format!("The blocking key puts it out while you crouch. You have {}.", self.kit.feed)
        };
        line(Row::Feed, "A bag of maize", right, poor || full, note);

        if self.tasks.first == First::Done {
            let work = [
                (Job::Boar, "Work: boar in the fields", tasks::BOAR_PAYS, "One big boar eats the farm's last field, from five to eight."),
                (
                    Job::Poacher,
                    "Work: catch a poacher",
                    tasks::POACHER_PAYS,
                    "Nights from nine, near one of the hides. Creep, then take them by the collar.",
                ),
            ];
            for (job, text, pays, note) in work {
                let on = self.tasks.on == Some(job);
                let trusted = self.records.sold >= TRUST[job as usize];
                let right = if on { "On your map".into() } else { format!("+${pays}") };
                // The boar needs a licence, and the one before it must be off everybody's hands.
                let (barred, lies) = (job == Job::Boar && !self.licensed(s), job == Job::Boar && self.boar_lies());
                let note = if !trusted {
                    "Bring me some game first."
                } else if barred {
                    "Not without a licence. The boar can wait."
                } else if lies && !on {
                    "First bring me the last one. You still have it somewhere."
                } else {
                    note
                };
                let offered = self.tasks.offers(job, self.records.sold, now);
                if on || offered || !trusted {
                    line(Row::Work(job), text, right, !offered || barred || lies, note.into());
                }
            }
        }
        if self.tasks.tales(self.records.sold) {
            let note = match glade(s.day) {
                Some((_, place)) => format!("Seen {place}, they say, early today. It comes back at dusk."),
                None => "Nobody has seen it today. Ask tomorrow.".into(),
            };
            line(Row::Stag, "What of the old stag?", format!("+${}", tasks::STAG_PAYS), false, note);
        }
        line(Row::Board, "The board of records", String::new(), false, self.board());
        all
    }

    /// Does what a row says. False when it cannot be had.
    pub fn choose(&mut self, row: Row, s: &See, told: &mut Told) -> bool {
        let Some(line) = self.counter(s).into_iter().find(|l| l.row == row) else { return false };
        if line.greyed {
            told.reply(line.note);
            return false;
        }
        match row {
            Row::Licence => {
                if !self.law.renew(s.now()) {
                    return false;
                }
                told.pay(-FEE, "Hunting licence");
                told.reply(format!("Licence for {LASTS:.0} days. Deer, boar, rabbit and alligator. Nothing else."));
                if self.tasks.first == First::Unasked {
                    self.tasks.first = First::Weapon;
                }
            }
            Row::Sell => _ = self.sell(s, told),
            Row::Borrow(i) => {
                let (id, a_day, _) = LOANS[i];
                self.kit.lent[i] = Some(s.now() + 1.0);
                told.pay(-a_day, "Lent by the lodge");
                told.add(News::Give { weapon: id, rounds: [6, 10][i] });
                told.reply(format!("The {} is yours until you hand it back.", name(i)));
            }
            Row::GiveBack(i) => {
                self.kit.lent[i] = None;
                told.add(News::TakeBack(LOANS[i].0));
                told.speak(Who::Hunter, "Not a scratch. Well, not a new one.");
            }
            Row::Buy(i) => {
                let (id, _, new) = LOANS[i];
                told.pay(-new, ["Crossbow", "Scoped rifle"][i]);
                told.add(News::Give { weapon: id, rounds: [6, 10][i] });
            }
            Row::Bolts | Row::Rounds => {
                let ((n, cost), weapon) = if row == Row::Bolts { (BOLTS, "crossbow") } else { (ROUNDS, "marksman") };
                told.pay(-cost, "Ammunition");
                told.add(News::Give { weapon, rounds: n });
            }
            Row::Call => {
                self.kit.call = true;
                told.pay(-CALL, "Deer and boar call");
                told.reply("{block} calls deer. Read a boar's tracks first, and it calls boar.");
            }
            Row::Feed => {
                self.kit.feed += 1;
                told.pay(-FEED, "Maize");
            }
            Row::Work(job) => {
                self.tasks.on = Some(job);
                told.reply(match job {
                    Job::Boar => "The field is on your map. Between five in the evening and eight in the morning.",
                    Job::Poacher => "The place is on your map. After nine, on foot, and quietly.",
                });
            }
            Row::Stag => told.reply(line.note),
            Row::Board => told.reply(self.board()),
        }
        true
    }
}
