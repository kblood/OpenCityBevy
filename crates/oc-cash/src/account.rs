//! What a machine does with money. Whole dollars.

/// The amounts on its keys, for taking out and for paying in.
pub const AMOUNTS: [i64; 2] = [100, 500];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Take(i64),
    TakeAll,
    Pay(i64),
    PayAll,
    Leave,
}
pub const CHOICES: [Choice; 7] = [
    Choice::Take(AMOUNTS[0]),
    Choice::Take(AMOUNTS[1]),
    Choice::TakeAll,
    Choice::Pay(AMOUNTS[0]),
    Choice::Pay(AMOUNTS[1]),
    Choice::PayAll,
    Choice::Leave,
];

impl Choice {
    /// What goes from the account to the pocket, less than nothing the other way; `None` when there is not so much.
    pub fn moves(self, cash: i64, savings: i64) -> Option<i64> {
        let out = match self {
            Choice::Take(n) => n,
            Choice::TakeAll => savings,
            Choice::Pay(n) => -n,
            Choice::PayAll => -cash,
            Choice::Leave => return Some(0),
        };
        (out != 0 && out <= savings && -out <= cash).then_some(out)
    }
    pub fn text(self) -> String {
        match self {
            Choice::Take(n) => format!("Take out ${n}"),
            Choice::TakeAll => "Take out everything".into(),
            Choice::Pay(n) => format!("Pay in ${n}"),
            Choice::PayAll => "Pay in everything".into(),
            Choice::Leave => "Take the card and go".into(),
        }
    }
}

/// `$12,345`
pub fn dollars(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::from(if n < 0 { "-$" } else { "$" });
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}
