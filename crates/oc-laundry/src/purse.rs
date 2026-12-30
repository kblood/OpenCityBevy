//! The dirty purse, and what dirty money may buy. Clean money (wages, the account, the cash machines) is not here.

use crate::{Laundry, Refusal};

/// What the player might pay for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    Food,
    Weapons,
    Clothes,
    Ride,
    Bribe,
    Hospital,
    Repairs,
    KeyMoney,
    House,
    BusinessForSale,
    DealerCar,
    BoatOrPlane,
    Account,
}

/// The one table of what dirty money may buy: the use, whether it may, and the words the game says when it may not.
pub const USES: [(Use, bool, &str); 13] = [
    (Use::Food, true, "Food, first aid and water: the shops and stalls do not ask."),
    (Use::Weapons, true, "Weapons and ammunition at the gun shop."),
    (Use::Clothes, true, "Clothes and a haircut."),
    (Use::Ride, true, "Taxis and buses."),
    (Use::Bribe, true, "Bribes. Officers take any money."),
    (Use::Hospital, true, "Hospital and bail, from what is in your pocket."),
    (Use::Repairs, true, "Repairs and paint at the workshop."),
    (Use::KeyMoney, true, "Key money for a criminal place."),
    (Use::House, false, "Not with that. The estate wants clean money."),
    (Use::BusinessForSale, false, "Not with that. A business needs the account."),
    (Use::DealerCar, false, "The dealer wants clean money for a car."),
    (Use::BoatOrPlane, false, "The broker wants clean money for a boat or a plane."),
    (Use::Account, false, "Not with that. The machine does not take it."),
];

/// Whether dirty money may buy this.
pub fn may(use_: Use) -> bool {
    USES.iter().any(|(u, ok, _)| *u == use_ && *ok)
}

impl Laundry {
    /// Pays from the dirty purse for something on the table. Refused for what it may not buy, and when there is not enough.
    pub fn spend_dirty(&mut self, use_: Use, amount: i64) -> Result<(), Refusal> {
        if !may(use_) {
            return Err(Refusal::NotWithDirty(use_));
        }
        if amount <= 0 {
            return Ok(());
        }
        if self.dirty < amount {
            return Err(Refusal::Short { need: amount, have: self.dirty });
        }
        self.dirty -= amount;
        self.books.spent += amount;
        Ok(())
    }
}
