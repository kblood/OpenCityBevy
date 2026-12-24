//! What drivers do when something happens to them. Rolls are from 0 to 1.

/// Somebody points a gun at the car, or shoots right beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fright {
    /// Stops and holds the hands up.
    HandsUp,
    /// Stops, gets out and runs.
    BailOut,
    FloorIt,
}
pub fn at_gun(roll: f32) -> Fright {
    if roll < 0.45 {
        Fright::HandsUp
    } else if roll < 0.8 {
        Fright::BailOut
    } else {
        Fright::FloorIt
    }
}

/// The car was hit, stands again and could drive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterCrash {
    /// Gets out, shakes a fist at the player, gets back in.
    Angry,
    /// Honks and drives back to the lane.
    DriveOn,
    /// Leaves the car and runs.
    RunAway,
}
/// `speed`: how hard the hit was. Only the player makes them angry; a hard hit scares, and nobody leaves a car for a small bump.
pub fn after_crash(roll: f32, speed: f32, by_player: bool) -> AfterCrash {
    let scared = ((speed - 6.0) * 0.06).clamp(0.0, 0.6);
    if roll < scared {
        AfterCrash::RunAway
    } else if by_player && roll < scared + (1.0 - scared) / 2.0 {
        AfterCrash::Angry
    } else {
        AfterCrash::DriveOn
    }
}

/// How worn a car is by its crashes, 0 to 1.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wear(pub f32);
impl Wear {
    /// A hit changed the car's speed by so much. Up to 4 m/s does no harm.
    pub fn hit(&mut self, change: f32) {
        self.0 = (self.0 + (change - 4.0).max(0.0).powi(2) * 0.0024).min(1.0);
    }
    /// It does not drive any more.
    pub fn wreck(&self) -> bool {
        self.0 >= 0.45
    }
}

/// Is a car that was let go at rest? Call it every step.
#[derive(Clone, Copy, Debug, Default)]
pub struct Rest {
    still: f32,
    age: f32,
}
impl Rest {
    pub fn step(&mut self, dt: f32, speed: f32) -> bool {
        self.age += dt;
        self.still = if speed < 0.3 { self.still + dt } else { 0.0 };
        self.still >= 0.4 || (self.age > 10.0 && speed < 1.0)
    }
}

/// Somebody behind the car blows the horn at it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Honked {
    /// Gets on with it.
    MovesOn,
    /// Says through the window what they think of it.
    Shouts,
    HonksBack,
    Shrugs,
}
pub fn honked_at(roll: f32, at_light: bool) -> Honked {
    // Nobody drives through a red light for a horn.
    let [moves, shouts, honks] = if at_light { [0.0, 0.45, 0.75] } else { [0.5, 0.7, 0.85] };
    if roll < moves {
        Honked::MovesOn
    } else if roll < shouts {
        Honked::Shouts
    } else if roll < honks {
        Honked::HonksBack
    } else {
        Honked::Shrugs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_horn_moves_some_drivers_but_none_at_a_red_light() {
        use Honked::*;
        assert_eq!([0.2, 0.6, 0.8, 0.95].map(|r| honked_at(r, false)), [MovesOn, Shouts, HonksBack, Shrugs]);
        assert_eq!([0.0, 0.6, 0.8].map(|r| honked_at(r, true)), [Shouts, HonksBack, Shrugs]);
    }

    #[test]
    fn drivers_differ_and_only_hard_hits_wreck() {
        assert_eq!([0.1, 0.6, 0.9].map(at_gun), [Fright::HandsUp, Fright::BailOut, Fright::FloorIt]);
        assert_eq!(after_crash(0.2, 5.0, true), AfterCrash::Angry);
        assert_eq!(after_crash(0.2, 5.0, false), AfterCrash::DriveOn);
        assert_eq!(after_crash(0.2, 12.0, true), AfterCrash::RunAway);
        assert_eq!([true, false].map(|p| after_crash(0.0, 6.0, p)), [AfterCrash::Angry, AfterCrash::DriveOn]);
        let mut wear = Wear::default();
        (0..20).for_each(|_| wear.hit(4.0));
        assert!(!wear.wreck());
        wear.hit(18.0);
        assert!(wear.wreck());
    }
}
