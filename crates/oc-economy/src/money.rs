//! The wallet: whole dollars, never below zero.

pub const STARTING_CASH: i64 = 350;
pub const MOST: i64 = 999_999_999;

/// The cash after a payment. A bill larger than the cash takes what there is.
pub fn pay(cash: i64, amount: i64) -> i64 {
    cash.clamp(0, MOST).saturating_add(amount).clamp(0, MOST)
}

/// Takes the price only when all of it is there.
pub fn spend(cash: &mut i64, price: i64) -> bool {
    let enough = price >= 0 && *cash >= price;
    if enough {
        *cash -= price;
    }
    enough
}

/// "$1,250".
pub fn dollars(amount: i64) -> String {
    let digits = amount.unsigned_abs().to_string();
    let mut out = String::from(if amount < 0 { "-$" } else { "$" });
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}
