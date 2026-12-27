//! What becomes of somebody the police deal with who is not the player: one course from the first word to the end, for muggers, car
//! thieves, fights, drivers and passers-by alike. It only ever goes forward, and every stage has a time limit.

use crate::crimes::Offence;

/// What somebody did, as far as it matters to the officers.
/// The worse, the further down.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Deed {
    /// Crossed at red, dropped something, or only looks like somebody else.
    Small,
    /// Drove badly.
    Driving,
    Damage,
    Assault,
    Theft,
    Robbery,
    /// Shot, or killed somebody.
    Weapon,
}
pub const DEEDS: [Deed; 7] = [Deed::Small, Deed::Driving, Deed::Damage, Deed::Assault, Deed::Theft, Deed::Robbery, Deed::Weapon];
impl Deed {
    pub fn of(what: Offence) -> Deed {
        match what {
            Offence::Damage | Offence::HitAndRun => Deed::Damage,
            Offence::Assault => Deed::Assault,
            Offence::CarTheft | Offence::CycleTheft | Offence::CarJacking | Offence::Burglary | Offence::Shoplifting => Deed::Theft,
            Offence::Robbery => Deed::Robbery,
            _ => Deed::Weapon,
        }
    }
    /// Officers run after them, and the hands go up.
    pub fn crime(self) -> bool {
        !matches!(self, Deed::Small | Deed::Driving)
    }
    /// They may have a gun: on the knees, and the second officer aims.
    pub fn armed(self) -> bool {
        matches!(self, Deed::Robbery | Deed::Weapon)
    }
}

/// What they do when they are told to stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Complies,
    Argues,
    Runs,
    Fights,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Warning,
    Fine,
    /// It was the wrong person.
    LetGo,
    Arrest,
}

/// Of a hundred: who complies, argues, runs and fights.
pub fn answers(deed: Deed) -> [u32; 4] {
    match deed {
        Deed::Small => [75, 22, 3, 0],
        Deed::Driving => [70, 30, 0, 0],
        Deed::Damage => [65, 25, 10, 0],
        Deed::Assault => [60, 30, 10, 0],
        Deed::Theft => [60, 15, 25, 0],
        Deed::Robbery => [50, 10, 25, 15],
        Deed::Weapon => [55, 5, 10, 30],
    }
}
/// Of a hundred: warned, fined, let go and arrested. An officer who `saw` a crime does not take the wrong person for it.
pub fn outcomes(deed: Deed, saw: bool) -> [u32; 4] {
    match deed {
        Deed::Small => [45, 30, 25, 0],
        Deed::Driving => [40, 55, 0, 5],
        Deed::Damage => [20, 60, 0, 20],
        Deed::Assault => [40, 40, 0, 20],
        _ if saw => [0, 0, 0, 100],
        _ => [0, 0, 10, 90],
    }
}
/// Of a hundred who run from officers on foot so many are caught.
pub const CAUGHT: u32 = 75;

/// Which of four chances that is, for `luck` from 0 to 1.
fn pick(chances: [u32; 4], luck: f32) -> usize {
    let mut left = luck.clamp(0.0, 0.9999) * chances.iter().sum::<u32>() as f32;
    for (i, c) in chances.into_iter().enumerate() {
        if left < c as f32 {
            return i;
        }
        left -= c as f32;
    }
    chances.iter().rposition(|c| *c > 0).unwrap_or(0)
}
pub fn answer(deed: Deed, luck: f32) -> Answer {
    [Answer::Complies, Answer::Argues, Answer::Runs, Answer::Fights][pick(answers(deed), luck)]
}
/// Whoever ran or fought gets no friendly word any more.
pub fn outcome(deed: Deed, saw: bool, answer: Answer, luck: f32) -> Outcome {
    match answer {
        Answer::Runs if !deed.crime() => Outcome::Fine,
        Answer::Runs | Answer::Fights => Outcome::Arrest,
        _ => [Outcome::Warning, Outcome::Fine, Outcome::LetGo, Outcome::Arrest][pick(outcomes(deed, saw), luck)],
    }
}

/// Without any car the officers walk somebody like that to the station however far it is. Others they let go with a letter then.
pub fn brought_in(deed: Deed, answer: Answer) -> bool {
    matches!(deed, Deed::Theft | Deed::Robbery | Deed::Weapon) || matches!(answer, Answer::Runs | Answer::Fights)
}

/// With less than the first share of their health somebody in handcuffs needs a medic, and with less than the second they go with the
/// ambulance.
pub const HURT: f32 = 0.5;
pub const BADLY: f32 = 0.25;

/// Where a case stands. A case never goes back to an earlier stage, but for the way to a second car, and on foot when none comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// An officer walks up to them.
    Approach,
    /// The first words.
    Order,
    Argue,
    /// They run, and the officers after them.
    Flight,
    /// They shoot, and so do the officers.
    Fight,
    /// The hands are up, until an officer is there.
    Yield,
    Talk,
    /// The officer writes the slip.
    Write,
    Cuffs,
    /// Somebody who is hurt is down on a knee, and an ambulance is on its way to them.
    Medics,
    /// Medics are at work on them.
    Treated,
    /// No ambulance came: an officer looks after them.
    Aid,
    /// To the car, or to the station when no car is to be had, with a hand on the arm.
    Led,
    /// Into the back seat.
    Loads,
    /// Beside an officer, until another car comes.
    Waits,
    /// In the back of the car that takes them away.
    Rides,
}
impl Stage {
    /// Seconds after which it goes on in any case.
    pub fn limit(self) -> f64 {
        match self {
            Stage::Approach => 14.0,
            Stage::Order => 1.3,
            Stage::Argue => 5.0,
            Stage::Flight => 13.0,
            Stage::Fight => 8.0,
            Stage::Yield => 9.0,
            Stage::Talk => 4.5,
            Stage::Write => 6.0,
            Stage::Cuffs => 3.0,
            Stage::Medics => 90.0,
            // Up to 30 to fetch a stretcher and lift them, and 52 when something holds the medics up.
            Stage::Treated => 60.0,
            Stage::Aid => 5.0,
            // Since they last came any nearer: a long walk may take longer.
            Stage::Led => 35.0,
            Stage::Loads => 12.0,
            Stage::Waits => 90.0,
            // The dispatcher ends it: the car is taken away once nobody sees it.
            Stage::Rides => f64::INFINITY,
        }
    }
    /// In handcuffs.
    pub fn custody(self) -> bool {
        let hurt = matches!(self, Stage::Medics | Stage::Treated | Stage::Aid);
        hurt || matches!(self, Stage::Led | Stage::Loads | Stage::Waits | Stage::Rides)
    }
    /// The officers cannot turn away from them for a moment, nor the car from somebody who gets in.
    pub fn hot(self) -> bool {
        matches!(self, Stage::Order | Stage::Flight | Stage::Fight | Stage::Yield | Stage::Cuffs | Stage::Loads)
    }
}

/// Words of the officers and of the others, by the seed of the case.
pub fn reason(deed: Deed, outcome: Outcome, n: usize) -> &'static str {
    let lines: &[&str] = match (deed, outcome) {
        (Deed::Small, Outcome::LetGo) => {
            &["We are looking for somebody who looks like you.", "Somebody pointed you out to us. A quick check."]
        }
        (Deed::Small, _) => &["You crossed at red back there.", "You dropped your rubbish back there.", "You climbed over that barrier."],
        (Deed::Driving, _) => &["Do you know how fast that was?", "That light was red.", "Your rear light is out."],
        (Deed::Damage, _) => &["That was not yours to break."],
        (Deed::Assault, _) => &["Calm down. Who began it?", "Hands off each other. What happened here?"],
        _ => &["Do not move. Who are you?"],
    };
    lines[n % lines.len()]
}
pub fn excuse(deed: Deed, n: usize) -> &'static str {
    let lines: &[&str] = match deed {
        Deed::Small => &["Everybody does it here!", "I was in a hurry!", "You must mean somebody else."],
        Deed::Driving => &["I only kept up with the others!", "It was still yellow!", "I am late for work!"],
        Deed::Damage => &["It was broken before!", "I will pay for it!"],
        Deed::Assault => &["But he started it!", "It was only a push!"],
        _ => &["You have got the wrong one!", "I have not done anything!", "I only found it!"],
    };
    lines[n % lines.len()]
}
/// How it ends for somebody who walks off, and what they say to it.
pub fn verdict(outcome: Outcome, n: usize) -> (&'static str, &'static str) {
    let lines: &[(&str, &str)] = match outcome {
        Outcome::Warning => {
            &[("Leave it at that. Not again, please.", "Understood."), ("This time it is only a warning.", "It will not happen again.")]
        }
        Outcome::Fine => {
            &[("That makes $60. Here is your slip.", "Sixty dollars!"), ("$40, payable within the month.", "That is robbery!")]
        }
        _ => &[
            ("You are not the one we look for. Sorry.", "I told you so."),
            ("That is in order. Have a good day.", "Next time look first!"),
        ],
    };
    lines[n % lines.len()]
}
pub fn custody_words(n: usize) -> (&'static str, &'static str) {
    let lines =
        [("You are under arrest. Come along.", "All right, all right!"), ("Hands behind your back. You come with us.", "Not so tight!")];
    lines[n % lines.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chances_make_a_hundred_and_every_outcome_fits_the_deed() {
        for deed in DEEDS {
            for chances in [answers(deed), outcomes(deed, true), outcomes(deed, false)] {
                assert_eq!(chances.iter().sum::<u32>(), 100, "{deed:?}");
            }
            // As often as the table says, luck by luck.
            let mut seen = [0; 4];
            for i in 0..100 {
                let luck = (i as f32 + 0.5) / 100.0;
                seen[outcome(deed, false, Answer::Complies, luck) as usize] += 1;
                assert!(deed.armed() || answer(deed, luck) != Answer::Fights, "{deed:?} without a weapon");
            }
            assert_eq!(seen, outcomes(deed, false), "{deed:?}");
        }
        assert_eq!(outcomes(Deed::Small, true)[3], 0, "nobody is arrested for a small thing");
        assert_eq!(outcome(Deed::Robbery, false, Answer::Runs, 0.0), Outcome::Arrest);
        assert_eq!(outcome(Deed::Small, false, Answer::Runs, 0.99), Outcome::Fine);
        assert!(answer(Deed::Robbery, 1.0) == Answer::Fights && answer(Deed::Small, 1.0) == Answer::Runs);
    }

    #[test]
    fn whoever_did_worse_or_ran_or_fought_is_brought_in_however_far_it_is() {
        for deed in DEEDS {
            // As the outcomes have it: of the worse ones hardly anybody is let go.
            assert_eq!(brought_in(deed, Answer::Complies), outcomes(deed, true)[3] == 100, "{deed:?}");
            assert!(brought_in(deed, Answer::Runs) && brought_in(deed, Answer::Fights), "{deed:?}");
            assert_eq!(brought_in(deed, Answer::Argues), brought_in(deed, Answer::Complies), "{deed:?}");
        }
    }

    #[test]
    fn a_case_without_a_second_car_or_an_ambulance_is_over_within_ninety_seconds() {
        use Stage::*;
        let sum = |stages: &[Stage]| stages.iter().map(|s| s.limit()).sum::<f64>();
        for way in [
            &[Order, Argue, Yield, Cuffs, Aid, Led, Loads][..],
            &[Order, Flight, Yield, Cuffs, Aid, Led, Loads],
            &[Order, Fight, Yield, Cuffs, Aid, Led, Loads],
        ] {
            assert!(sum(way) < 90.0, "{way:?}: {}", sum(way));
        }
        assert!(sum(&[Approach, Order, Argue, Yield, Talk, Write]) < 60.0);
    }

    #[test]
    fn everybody_has_words() {
        for deed in DEEDS {
            for n in 0..7 {
                assert!(!excuse(deed, n).is_empty());
                for o in [Outcome::Warning, Outcome::Fine, Outcome::LetGo, Outcome::Arrest] {
                    assert!(!reason(deed, o, n).is_empty() && !verdict(o, n).0.is_empty() && !custody_words(n).1.is_empty());
                }
            }
        }
    }
}
