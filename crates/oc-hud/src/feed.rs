//! What waits its turn on the screen: notices, spoken lines and the change in cash. Also the repeat of a held menu key.

use crate::{
    canvas::wrap,
    view::{LineShown, Money, NoticeShown, dollars},
};
use std::{cmp::Ordering, collections::VecDeque};

const SMALL: f32 = 3.0;
const BIG: f32 = 4.0;
/// While others wait, a notice makes room after this long.
const BUSY: f32 = 1.6;
const WAITING: usize = 4;
/// Lines at once, with the one that is shown. Those of a mission may be more.
const LINES: usize = 6;
/// A line of the street that has waited this long is not said any more.
const LATE: f32 = 4.0;
/// A line of the street that is shown gives way to a warning after this long.
const YIELDS: f32 = 1.0;
/// And everything but a mission gives way this soon to the last word before force.
const AT_ONCE: f32 = 0.4;
/// A longer line is said in parts, so that it fits under the picture.
const LONG: usize = 84;
const CHANGE: f32 = 2.5;

/// What becomes of a line that waits. The first is the most important.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    /// Never dropped.
    Mission,
    /// The last word before force.
    Force,
    Warning,
    Street,
}

#[derive(Clone, Debug)]
struct Line {
    who: String,
    parts: Vec<String>,
    seconds: f32,
    rank: Rank,
    waited: f32,
}

#[derive(Clone, Debug, Default)]
pub struct Feed {
    notices: VecDeque<NoticeShown>,
    /// How long the first notice and the first line have been up.
    notice_for: f32,
    /// Answers put up since the last step.
    answers: usize,
    lines: VecDeque<Line>,
    line_for: f32,
    /// How wide a spoken line can be in the present picture, in dots, and of how many rows.
    room: Option<(i32, usize)>,
    cash: Option<i64>,
    dirty: i64,
    change: i64,
    change_left: f32,
}

impl Feed {
    /// Big ones go before the small ones that wait; one that is already there is not repeated.
    pub fn notice(&mut self, text: &str, big: bool) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        if let Some(i) = self.notices.iter().position(|n| n.text == text) {
            if i == 0 {
                self.notice_for = 0.0;
            }
            return;
        }
        let at =
            if big { self.notices.iter().skip(1).position(|n| !n.big).map_or(self.notices.len(), |i| i + 1) } else { self.notices.len() };
        self.notices.insert(at, NoticeShown { text: text.into(), big });
        if self.notices.len() > WAITING {
            // The oldest small one that waits is the least worth.
            let drop = (1..self.notices.len()).find(|i| !self.notices[*i].big).unwrap_or(1);
            self.notices.remove(drop);
        }
    }

    /// Takes the place of the notice that is up; those that wait stay in line. Several of one moment follow each other.
    pub fn answer(&mut self, text: &str, big: bool) {
        let text = text.trim();
        let up = self.answers.min(self.notices.len());
        if text.is_empty() || self.notices.iter().take(up).any(|n| n.text == text) {
            return;
        }
        if up == 0 {
            // A big one that nobody can have read yet comes again after a small one.
            if let Some(old) = self.notices.pop_front().filter(|n| n.big && !big && self.notice_for < BUSY) {
                self.notices.push_front(old);
            }
            self.notice_for = 0.0;
        }
        self.notices.retain(|n| n.text != text);
        self.notices.insert(up, NoticeShown { text: text.into(), big });
        self.notices.truncate(WAITING);
        self.answers = up + 1;
    }

    /// Takes back what is not true any more.
    pub fn forget(&mut self, text: &str) {
        if let Some(i) = self.notices.iter().position(|n| n.text == text.trim()) {
            self.notices.remove(i);
            if i == 0 {
                self.notice_for = 0.0;
            }
        }
    }

    /// Where spoken lines are shown: they come in parts that fit there.
    pub fn room(&mut self, wide: i32, rows: usize) {
        self.room = Some((wide, rows));
    }

    /// Mission lines go before warnings, warnings before the street, and equals in the order they came. Whoever is about to use
    /// force is heard before all other warnings.
    pub fn say(&mut self, who: &str, text: &str, seconds: f32, rank: Rank) {
        let (who, text) = (who.trim(), text.trim());
        if text.is_empty() {
            return;
        }
        // Without a length of its own a line stays as long as it takes to read.
        let seconds = if seconds > 0.0 { seconds } else { reading(text) };
        let line = Line { who: who.into(), parts: fitting(who, text, self.room), seconds, rank, waited: 0.0 };
        // Only the last order of somebody counts, or a shouting policeman would fall ever further behind. But what they say before
        // they use force is not lost to an everyday order.
        let order = |r: Rank| matches!(r, Rank::Force | Rank::Warning);
        if order(rank)
            && let Some(i) = (1..self.lines.len()).find(|i| order(self.lines[*i].rank) && self.lines[*i].who == line.who)
        {
            let old = self.lines[i].rank;
            if old == rank {
                self.lines[i] = line;
                return;
            }
            if old < rank {
                return;
            }
            self.lines.remove(i);
        }
        let at = (1..self.lines.len()).find(|i| self.lines[*i].rank > rank).unwrap_or(self.lines.len());
        self.lines.insert(at, line);
        if self.lines.len() > LINES {
            let value = |i: &usize| (self.lines[*i].rank, self.lines[*i].waited);
            let others = (1..self.lines.len()).filter(|i| *i != at && self.lines[*i].rank != Rank::Mission);
            if let Some(oldest) = others.max_by(|a, b| value(a).partial_cmp(&value(b)).unwrap_or(Ordering::Equal)) {
                self.lines.remove(oldest);
            }
        }
    }

    /// Time that passes while a menu hides the lines: nobody wants to read afterwards what the street said meanwhile.
    pub fn hidden(&mut self, dt: f32) {
        self.answers = 0;
        self.lines.iter_mut().for_each(|l| l.waited += dt);
        let keep = |l: &Line| l.rank == Rank::Mission || l.waited <= LATE;
        if !self.lines.front().is_some_and(keep) {
            self.line_for = 0.0;
        }
        self.lines.retain(keep);
    }

    pub fn dirty(&mut self, now: i64) {
        self.dirty = now;
    }

    pub fn cash(&mut self, now: i64) {
        if let Some(old) = self.cash.replace(now).filter(|old| *old != now) {
            self.change = if self.change_left > 0.0 { self.change } else { 0 } + now - old;
            self.change_left = CHANGE;
        }
    }

    pub fn step(&mut self, dt: f32) {
        self.answers = 0;
        if let Some(first) = self.notices.front() {
            self.notice_for += dt;
            let most = if first.big { BIG } else { SMALL };
            if self.notice_for >= if self.notices.len() > 1 { most.min(BUSY + first.big as u8 as f32) } else { most } {
                self.notices.pop_front();
                self.notice_for = 0.0;
            }
        }
        self.lines.iter_mut().skip(1).for_each(|l| l.waited += dt);
        let mut first = true;
        self.lines.retain(|l| std::mem::take(&mut first) || l.rank == Rank::Mission || l.waited <= LATE);
        if let Some(line) = self.lines.front() {
            self.line_for += dt;
            let next = self.lines.iter().skip(1).map(|l| l.rank).filter(|r| *r != Rank::Mission).min();
            let most = match (line.rank, next) {
                (Rank::Warning | Rank::Street, Some(Rank::Force)) => AT_ONCE,
                (Rank::Street, Some(Rank::Warning)) => YIELDS,
                _ => f32::INFINITY,
            };
            if self.line_for >= line.seconds.min(most) {
                self.lines.pop_front();
                self.line_for = 0.0;
                // What is heard began when it was sent, so a late line of the radio ends with the voice, if it can be read by then.
                if let Some(next) = self.lines.front_mut().filter(|l| l.rank != Rank::Mission) {
                    let least = reading(&next.parts.join(" ")).min(next.seconds);
                    next.seconds = (next.seconds - next.waited).max(least);
                    next.waited = 0.0;
                }
            }
        }
        self.change_left = (self.change_left - dt).max(0.0);
    }

    pub fn first_notice(&self) -> NoticeShown {
        self.notices.front().cloned().unwrap_or_default()
    }
    pub fn first_line(&self) -> LineShown {
        let Some(line) = self.lines.front() else { return LineShown::default() };
        // Every part has its share of the time.
        let all: usize = line.parts.iter().map(|p| p.chars().count()).sum();
        let (now, mut end) = (self.line_for / line.seconds * all as f32, 0.0);
        let part = line.parts.iter().find(|p| {
            end += p.chars().count() as f32;
            now < end
        });
        LineShown { who: line.who.clone(), text: part.or(line.parts.last()).cloned().unwrap_or_default() }
    }
    pub fn money(&self) -> Money {
        let Some(cash) = self.cash else { return Money::default() };
        let change = match self.change {
            _ if self.change_left <= 0.0 => String::new(),
            0 => String::new(),
            n if n > 0 => format!("+{}", dollars(n)),
            n => dollars(n),
        };
        let dirty = if self.dirty > 0 { dollars(self.dirty) } else { String::new() };
        Money { cash: dollars(cash), dirty, change, gain: self.change > 0 }
    }
}

fn reading(text: &str) -> f32 {
    1.5 + text.chars().count() as f32 * 0.055
}

/// Parts that all fit with the speaker's name before them: shorter ones where the picture is small.
fn fitting(who: &str, text: &str, room: Option<(i32, usize)>) -> Vec<String> {
    let Some((wide, rows)) = room else { return parts(text, LONG) };
    let name = if who.is_empty() { String::new() } else { format!("{who}: ") };
    let fits = |p: &Vec<String>| p.iter().all(|p| wrap(&format!("{name}{p}"), wide).len() <= rows);
    [LONG, 76, 68, 60, 52].into_iter().map(|long| parts(text, long)).find(fits).unwrap_or_else(|| parts(text, 44))
}

/// Parts of about the same length, each at most `long` characters unless one word is longer. A part ends with a sentence where
/// one ends near its end.
fn parts(text: &str, long: usize) -> Vec<String> {
    let mut left = text.chars().count();
    let mut out = vec![String::new()];
    let mut want = left.div_ceil(left.div_ceil(long).max(1));
    for word in text.split_whitespace() {
        let last = out.last_mut().unwrap();
        let (have, more) = (last.chars().count(), word.chars().count());
        let sentence = last.ends_with(['.', '!', '?']) && have * 3 > want * 2 && left <= long;
        if have > 0 && (have + 1 + more > long || have >= want || sentence) {
            out.push(word.into());
            want = long;
        } else {
            if have > 0 {
                last.push(' ');
            }
            last.push_str(word);
        }
        left = left.saturating_sub(more + 1);
    }
    out
}

/// A held key counts again after a while, then quickly.
#[derive(Clone, Copy, Debug, Default)]
pub struct Repeat {
    held: Option<&'static str>,
    left: f32,
}
impl Repeat {
    /// `down` is the held key that may repeat, if any. True when it counts this frame.
    pub fn step(&mut self, down: Option<&'static str>, dt: f32) -> bool {
        if down != self.held {
            (self.held, self.left) = (down, 0.4);
            return down.is_some();
        }
        self.left -= dt;
        if down.is_none() || self.left > 0.0 {
            return false;
        }
        self.left = 0.09;
        true
    }
}
