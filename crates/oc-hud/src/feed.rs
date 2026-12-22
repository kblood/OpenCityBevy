//! What waits its turn on the screen: notices, spoken lines and the change in cash. Also the repeat of a held menu key.

use crate::view::{LineShown, Money, NoticeShown, dollars};
use std::collections::VecDeque;

const SMALL: f32 = 3.0;
const BIG: f32 = 4.0;
/// While others wait, a notice makes room after this long.
const BUSY: f32 = 1.6;
const WAITING: usize = 4;
const LINES: usize = 6;
/// A longer line is said in parts, so that it fits under the picture.
const LONG: usize = 84;
const CHANGE: f32 = 2.5;

#[derive(Clone, Debug, Default)]
pub struct Feed {
    notices: VecDeque<NoticeShown>,
    /// How long the first notice and the first line have been up.
    notice_for: f32,
    lines: VecDeque<(LineShown, f32)>,
    line_for: f32,
    cash: Option<i64>,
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

    pub fn say(&mut self, who: &str, text: &str, seconds: f32) {
        // Without a length of its own a line stays as long as it takes to read.
        let seconds = if seconds > 0.0 { seconds } else { 1.5 + text.chars().count() as f32 * 0.055 };
        let text = text.trim();
        if self.lines.len() >= LINES || text.is_empty() {
            return;
        }
        let all = text.chars().count() as f32;
        for part in parts(text) {
            let share = part.chars().count() as f32 / all;
            self.lines.push_back((LineShown { who: who.trim().into(), text: part }, seconds * share));
        }
    }

    pub fn cash(&mut self, now: i64) {
        if let Some(old) = self.cash.replace(now).filter(|old| *old != now) {
            self.change = if self.change_left > 0.0 { self.change } else { 0 } + now - old;
            self.change_left = CHANGE;
        }
    }

    pub fn step(&mut self, dt: f32) {
        if let Some(first) = self.notices.front() {
            self.notice_for += dt;
            let most = if first.big { BIG } else { SMALL };
            if self.notice_for >= if self.notices.len() > 1 { most.min(BUSY + first.big as u8 as f32) } else { most } {
                self.notices.pop_front();
                self.notice_for = 0.0;
            }
        }
        if let Some((_, seconds)) = self.lines.front() {
            self.line_for += dt;
            if self.line_for >= *seconds {
                self.lines.pop_front();
                self.line_for = 0.0;
            }
        }
        self.change_left = (self.change_left - dt).max(0.0);
    }

    pub fn first_notice(&self) -> NoticeShown {
        self.notices.front().cloned().unwrap_or_default()
    }
    pub fn first_line(&self) -> LineShown {
        self.lines.front().map(|l| l.0.clone()).unwrap_or_default()
    }
    pub fn money(&self) -> Money {
        let Some(cash) = self.cash else { return Money::default() };
        let change = match self.change {
            _ if self.change_left <= 0.0 => String::new(),
            0 => String::new(),
            n if n > 0 => format!("+{}", dollars(n)),
            n => dollars(n),
        };
        Money { cash: dollars(cash), change, gain: self.change > 0 }
    }
}

/// Parts of about the same length, each at most [`LONG`] characters unless one word is longer. A part ends with a sentence where
/// one ends near its end.
fn parts(text: &str) -> Vec<String> {
    let mut left = text.chars().count();
    let mut out = vec![String::new()];
    let mut want = left.div_ceil(left.div_ceil(LONG).max(1));
    for word in text.split_whitespace() {
        let last = out.last_mut().unwrap();
        let (have, more) = (last.chars().count(), word.chars().count());
        let sentence = last.ends_with(['.', '!', '?']) && have * 3 > want * 2 && left <= LONG;
        if have > 0 && (have + 1 + more > LONG || have >= want || sentence) {
            out.push(word.into());
            want = LONG;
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
