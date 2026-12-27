//! A list of things to buy: choose, confirm, done. Each purchase needs its own two presses, so holding or hammering the button
//! never buys twice by accident. What costs nothing and does no harm needs one.

use crate::money::dollars;

pub const NO_CASH: &str = "Can't afford";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub id: String,
    pub label: String,
    pub price: i64,
    /// The shop pays the player.
    pub payout: bool,
    /// Done at the first press.
    pub easy: bool,
    /// Shown while the row is chosen.
    pub note: String,
    pub refusal: Option<String>,
}
impl Row {
    pub fn new(id: impl Into<String>, label: impl Into<String>, price: i64) -> Row {
        Row { id: id.into(), label: label.into(), price, ..default() }
    }
    pub fn note(mut self, note: impl Into<String>) -> Row {
        self.note = note.into();
        self
    }
    pub fn easy(self) -> Row {
        Row { easy: true, ..self }
    }
    pub fn refused(mut self, why: Option<impl Into<String>>) -> Row {
        self.refusal = why.map(Into::into);
        self
    }
    /// Why it cannot be had now.
    pub fn why(&self, cash: i64) -> Option<String> {
        if self.refusal.is_some() {
            return self.refusal.clone();
        }
        (!self.payout && self.price > cash).then(|| NO_CASH.into())
    }
    pub fn price_text(&self) -> String {
        match (self.price, self.payout) {
            (0, _) => String::new(),
            (p, true) => format!("+{}", dollars(p)),
            (p, false) => dollars(p),
        }
    }
}
fn default<T: Default>() -> T {
    T::default()
}

const LEAVE: &str = "leave";

#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Nothing,
    Moved,
    /// Asks "sure?"; the next accept buys.
    Confirm,
    Refused,
    /// The host does the deal with this row, then calls [`Dialog::say`].
    Buy(String),
    Closed,
}

#[derive(Clone, Debug, Default)]
pub struct Dialog {
    pub title: String,
    rows: Vec<Row>,
    index: usize,
    confirming: bool,
    message: String,
}

impl Dialog {
    #[cfg(test)]
    pub fn row(&self, id: &str) -> Option<usize> {
        self.rows.iter().position(|r| r.id == id)
    }
    pub fn new(title: impl Into<String>, rows: Vec<Row>) -> Dialog {
        let mut d = Dialog { title: title.into(), ..default() };
        d.refresh(rows);
        d
    }

    /// New prices and refusals. The choice stays on the same row if it is still there.
    pub fn refresh(&mut self, mut rows: Vec<Row>) {
        rows.push(Row::new(LEAVE, "Leave", 0));
        let kept = self.rows.get(self.index).and_then(|old| rows.iter().position(|r| r.id == old.id));
        // The row under the player's finger is gone: he must not buy its neighbour.
        self.confirming &= kept.is_some_and(|i| rows[i].refusal.is_none() && rows[i].price == self.rows[self.index].price);
        self.index = kept.unwrap_or(0);
        self.rows = rows;
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }
    pub fn index(&self) -> usize {
        self.index
    }

    /// Points at a row with the mouse. Any confirmation was for the previous row.
    pub fn point(&mut self, index: usize) {
        if index < self.rows.len() && index != self.index {
            self.index = index;
            self.confirming = false;
            self.message.clear();
        }
    }

    pub fn step(&mut self, by: i32) -> Answer {
        if by == 0 {
            return Answer::Nothing;
        }
        // Going elsewhere is a no.
        self.confirming = false;
        self.index = (self.index as i32 + by).rem_euclid(self.rows.len() as i32) as usize;
        self.message.clear();
        Answer::Moved
    }

    pub fn accept(&mut self, cash: i64) -> Answer {
        let row = &self.rows[self.index];
        if row.id == LEAVE {
            return Answer::Closed;
        }
        if let Some(why) = row.why(cash) {
            self.confirming = false;
            self.message = why;
            return Answer::Refused;
        }
        self.message.clear();
        self.confirming = !self.confirming && !row.easy;
        if self.confirming { Answer::Confirm } else { Answer::Buy(row.id.clone()) }
    }

    pub fn back(&mut self) -> Answer {
        if self.confirming {
            self.confirming = false;
            return Answer::Moved;
        }
        Answer::Closed
    }

    /// The line under the rows after a deal or a refusal.
    pub fn say(&mut self, text: impl Into<String>) {
        self.message = text.into();
    }

    pub fn note(&self) -> String {
        let row = &self.rows[self.index];
        if self.confirming {
            let price = if row.price > 0 { format!(" for {}", dollars(row.price)) } else { String::new() };
            return format!("{}{price}? Press again", row.label);
        }
        if self.message.is_empty() { row.refusal.clone().unwrap_or(row.note.clone()) } else { self.message.clone() }
    }
}
