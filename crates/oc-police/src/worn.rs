//! What the player wears that is not clothes: a hat, sunglasses, a mask and a vest. They are put on and taken off in the ring, in about
//! a second and a half each, without a wardrobe. What a witness can see of them is what the police description is made of; what is
//! covered cannot be seen, what is changed out of sight no longer fits, and what is changed while a witness looks, the witness tells
//! both ways.

/// One of the things worn besides clothes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    Hat,
    Glasses,
    Mask,
    Vest,
}

/// What is on the player now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Extras {
    pub hat: bool,
    pub glasses: bool,
    pub mask: bool,
    pub vest: bool,
}

/// Seconds to put one of them on or take it off.
pub const CHANGE: f32 = 1.5;

impl Extras {
    pub fn worn(&self, piece: Piece) -> bool {
        match piece {
            Piece::Hat => self.hat,
            Piece::Glasses => self.glasses,
            Piece::Mask => self.mask,
            Piece::Vest => self.vest,
        }
    }

    /// The same, with this piece on or off.
    pub fn with(self, piece: Piece, on: bool) -> Extras {
        let mut next = self;
        match piece {
            Piece::Hat => next.hat = on,
            Piece::Glasses => next.glasses = on,
            Piece::Mask => next.mask = on,
            Piece::Vest => next.vest = on,
        }
        next
    }

    /// The same, with this piece the other way round.
    pub fn toggled(self, piece: Piece) -> Extras {
        self.with(piece, !self.worn(piece))
    }

    /// The pieces that are on, in a fixed order.
    pub fn on(&self) -> Vec<Piece> {
        [Piece::Hat, Piece::Glasses, Piece::Mask, Piece::Vest].into_iter().filter(|&p| self.worn(p)).collect()
    }
}

/// A mask in the street draws looks and suspicion; during a robbery it is the sensible thing.
pub fn mask_noticed(worn: Extras, robbery: bool) -> bool {
    worn.mask && !robbery
}

/// Whether a witness can see the face: a mask covers it, sunglasses hide the eyes and so it is not clear.
pub fn face_clear(worn: Extras) -> bool {
    !worn.mask && !worn.glasses
}

/// What a witness who looks at the player sees of the extras: everything worn, since nothing here is under anything else.
pub fn seen(worn: Extras) -> Vec<Piece> {
    worn.on()
}

/// Whether a description taken from `told` still fits the player as they are now: every piece that was told is still worn.
/// A piece taken off out of sight no longer fits; a piece put on does not spoil the description.
pub fn still_fits(told: Extras, now: Extras) -> bool {
    told.on().into_iter().all(|p| now.worn(p))
}

/// Changed while a witness looks: the witness tells both, the one before and the one after. None when nobody looks or nothing changed.
pub fn told_both_ways(before: Extras, after: Extras, witness_looking: bool) -> Option<(Extras, Extras)> {
    (witness_looking && before != after).then_some((before, after))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_goes_on_and_off_the_other_pieces_stay() {
        let none = Extras::default();
        let hat = none.toggled(Piece::Hat);
        assert!(hat.hat && !hat.glasses);
        let both = hat.toggled(Piece::Glasses);
        assert_eq!(both.on(), vec![Piece::Hat, Piece::Glasses]);
        assert_eq!(both.toggled(Piece::Hat).on(), vec![Piece::Glasses]);
        assert_eq!(none.with(Piece::Vest, true).with(Piece::Vest, false), none);
    }

    #[test]
    fn a_mask_is_noticed_in_the_street_but_not_in_a_robbery() {
        let masked = Extras::default().with(Piece::Mask, true);
        assert!(mask_noticed(masked, false));
        assert!(!mask_noticed(masked, true));
        assert!(!mask_noticed(Extras::default(), false));
    }

    #[test]
    fn a_mask_or_glasses_take_the_face_away_and_a_hat_does_not() {
        assert!(face_clear(Extras::default().with(Piece::Hat, true)));
        assert!(!face_clear(Extras::default().with(Piece::Glasses, true)));
        assert!(!face_clear(Extras::default().with(Piece::Mask, true)));
    }

    #[test]
    fn a_piece_taken_off_out_of_sight_no_longer_fits_the_description() {
        let told = Extras { vest: true, hat: true, ..Extras::default() };
        assert!(still_fits(told, told));
        assert!(still_fits(told, Extras { glasses: true, ..told }), "putting something on does not spoil it");
        assert!(!still_fits(told, Extras { vest: false, ..told }), "the vest is gone");
    }

    #[test]
    fn a_change_while_a_witness_looks_is_told_both_ways() {
        let before = Extras::default();
        let after = before.with(Piece::Hat, true);
        assert_eq!(told_both_ways(before, after, true), Some((before, after)));
        assert_eq!(told_both_ways(before, after, false), None, "nobody looks: nothing is told");
        assert_eq!(told_both_ways(before, before, true), None, "nothing changed");
    }

    #[test]
    fn a_witness_sees_everything_worn() {
        let all = Extras { hat: true, glasses: true, mask: true, vest: true };
        assert_eq!(seen(all), vec![Piece::Hat, Piece::Glasses, Piece::Mask, Piece::Vest]);
        assert!(seen(Extras::default()).is_empty());
    }
}
