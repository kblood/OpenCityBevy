//! A traffic stop: the lamp and "Pull over!", a clear chance to do so, a short talk at the window, and a fine or only a warning.

/// What a driver did against the rules of the road, by a wide margin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    RedLight,
    Speeding,
    /// Along the street on its pavement.
    Pavement,
    WrongWay,
}

/// As far as the patrol follows and is taken for one that means the driver.
const NEAR: f32 = 70.0;
/// Slower than this somebody stands, and faster than the second they drive on.
const STANDS: f32 = 1.0;
const DRIVES: f32 = 4.0;
/// They have pulled over after so long at rest.
const RESTS: f32 = 0.8;
/// Of the time somebody drives on before the patrol's eyes: two more calls, then it is a chase.
const CALLS: (f32, f32) = (5.0, 10.0);
pub const CHANCE: f32 = 15.0;
/// Whoever drove off again after stopping has used up this much of it.
const USED: f32 = 8.0;
/// Out of sight for so long, somebody has got away; it is a chase if they have used up the chance as far as above.
const LOST: f32 = 10.0;
/// Whoever moves so far from where they stopped goes away, in a car or on foot.
const LEAVES: (f32, f32) = (10.0, 14.0);
/// If nobody gets to the window by then, they wave the driver on; and nobody rolls along before them for longer than this.
const WAITS: f32 = 45.0;
const ROLLS_FOR: f32 = 90.0;
/// How long the officer talks before it comes to the money.
const TALKS: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Behind the driver with the lamp on.
    Signal,
    /// The driver has stopped, and an officer walks up.
    Halt,
    Talk,
}

/// What the officers see of the driver.
#[derive(Clone, Copy, Debug, Default)]
pub struct Driver {
    pub speed: f32,
    /// From the patrol car.
    pub far: f32,
    pub seen: bool,
    /// In the car; otherwise they got out.
    pub drives: bool,
    /// From the place where they stopped.
    pub moved: f32,
    /// An officer is beside them.
    pub met: bool,
}

/// What comes of it, to say and to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    PullOver,
    Again,
    LastTime,
    /// The driver stopped and went on again.
    StayThere,
    Greet,
    /// The officer decides now: a fine, or a warning.
    Decide,
    /// The driver walked away: the fine comes by post.
    ByPost,
    WaveOn,
    /// They lost sight of the driver before that had a fair chance to stop.
    Lost,
    /// The driver had the chance and drove on.
    Fled,
}
impl Word {
    pub fn ends(self) -> bool {
        matches!(self, Word::Decide | Word::ByPost | Word::WaveOn | Word::Lost | Word::Fled)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Stop {
    pub fault: Fault,
    pub step: Step,
    /// In this step.
    time: f32,
    called: u8,
    /// How long the driver has driven on in spite of it.
    chance: f32,
    unseen: f32,
    rests: f32,
}
impl Stop {
    pub fn new(fault: Fault) -> Stop {
        Stop { fault, step: Step::Signal, time: 0.0, called: 0, chance: 0.0, unseen: 0.0, rests: 0.0 }
    }

    fn turn(&mut self, step: Step) {
        (self.step, self.time, self.rests, self.unseen) = (step, 0.0, 0.0, 0.0);
    }

    pub fn step(&mut self, d: &Driver, dt: f32) -> Option<Word> {
        self.time += dt;
        match self.step {
            Step::Signal => self.signal(d, dt),
            Step::Halt | Step::Talk if d.drives && d.moved > LEAVES.0 && d.speed > DRIVES => {
                self.turn(Step::Signal);
                (self.chance, self.called) = (self.chance.max(USED), 2);
                Some(Word::StayThere)
            }
            Step::Halt | Step::Talk if !d.drives && d.moved > LEAVES.1 => Some(Word::ByPost),
            Step::Halt if d.met => {
                self.turn(Step::Talk);
                Some(Word::Greet)
            }
            Step::Halt => (self.time > WAITS).then_some(Word::WaveOn),
            Step::Talk => (self.time >= TALKS).then_some(Word::Decide),
        }
    }

    fn signal(&mut self, d: &Driver, dt: f32) -> Option<Word> {
        if self.called == 0 {
            self.called = 1;
            return Some(Word::PullOver);
        }
        let near = d.seen && d.far < NEAR;
        self.unseen = if near { 0.0 } else { self.unseen + dt };
        if self.unseen > LOST {
            return Some(if self.chance >= USED { Word::Fled } else { Word::Lost });
        }
        self.rests = if d.speed < STANDS { self.rests + dt } else { 0.0 };
        // Whoever gets out has stopped as well.
        if near && (self.rests > RESTS || !d.drives) {
            self.turn(Step::Halt);
            return None;
        }
        if self.time > ROLLS_FOR {
            return Some(Word::Lost);
        }
        if near && d.speed > DRIVES {
            self.chance += dt;
        }
        // Somebody who only rolls has heard it and looks for a place.
        let word = match self.chance {
            c if c >= CHANCE => return Some(Word::Fled),
            c if c >= CALLS.1 => (3, Word::LastTime),
            c if c >= CALLS.0 => (2, Word::Again),
            _ => return None,
        };
        (self.called < word.0).then(|| {
            self.called = word.0;
            word.1
        })
    }
}

/// What it costs.
pub fn fine(fault: Fault) -> i64 {
    match fault {
        Fault::RedLight => 80,
        Fault::WrongWay => 100,
        Fault::Pavement => 120,
        Fault::Speeding => 150,
    }
}

/// What the officer says at the window.
pub fn greeting(fault: Fault) -> &'static str {
    match fault {
        Fault::RedLight => "Hello there. That light back there was red. It had been red for a while.",
        Fault::Speeding => "Do you know how fast that was? My colleague used a word I will not repeat.",
        Fault::Pavement => "The part with the people on it? That is the pavement. Cars go beside it.",
        Fault::WrongWay => "Everybody came towards you back there. Did you not wonder why?",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 0.1;
    /// All words of so many seconds with a driver who does the same all the time.
    fn run(stop: &mut Stop, d: Driver, seconds: f32) -> Vec<Word> {
        let mut words = vec![];
        for _ in 0..(seconds / DT).round() as u32 {
            words.extend(stop.step(&d, DT));
            if words.last().is_some_and(|w| w.ends()) {
                break;
            }
        }
        words
    }
    const GOES: Driver = Driver { speed: 14.0, far: 20.0, seen: true, drives: true, moved: 0.0, met: false };
    const STANDS_THERE: Driver = Driver { speed: 0.0, ..GOES };

    #[test]
    fn who_stops_is_talked_to_and_who_drives_on_is_chased_after_a_clear_chance() {
        let mut s = Stop::new(Fault::RedLight);
        assert_eq!(run(&mut s, GOES, 4.0), [Word::PullOver]);
        assert!(run(&mut s, STANDS_THERE, 2.0).is_empty() && s.step == Step::Halt);
        assert_eq!(run(&mut s, Driver { met: true, ..STANDS_THERE }, 6.0), [Word::Greet, Word::Decide]);
        let mut s = Stop::new(Fault::RedLight);
        assert_eq!(run(&mut s, GOES, CHANCE - 1.0), [Word::PullOver, Word::Again, Word::LastTime], "still a chance");
        assert_eq!(run(&mut s, GOES, 2.0), [Word::Fled]);
        // Rolling on slowly to a place at the side is no flight.
        let mut s = Stop::new(Fault::RedLight);
        assert_eq!(run(&mut s, Driver { speed: 3.0, ..GOES }, 60.0), [Word::PullOver]);
        assert_eq!(run(&mut s, Driver { speed: 3.0, ..GOES }, 60.0), [Word::Lost], "but not for ever");
    }

    #[test]
    fn whom_they_lose_early_is_let_go_and_whom_they_lose_late_is_not() {
        let gone = Driver { seen: false, far: 150.0, ..GOES };
        for (drives, end) in [(5.0, Word::Lost), (12.0, Word::Fled)] {
            let mut s = Stop::new(Fault::Speeding);
            run(&mut s, GOES, drives);
            assert_eq!(run(&mut s, gone, 12.0), [end], "after {drives} s");
        }
    }

    #[test]
    fn driving_off_while_the_officer_comes_leaves_a_shorter_chance() {
        let mut s = Stop::new(Fault::Pavement);
        run(&mut s, STANDS_THERE, 2.0);
        assert_eq!(s.step, Step::Halt);
        let off = Driver { moved: 15.0, ..GOES };
        assert_eq!(run(&mut s, off, 1.0), [Word::StayThere]);
        assert_eq!(run(&mut s, off, 10.0), [Word::LastTime, Word::Fled]);
        // On foot it costs only the fine.
        let mut s = Stop::new(Fault::Pavement);
        run(&mut s, STANDS_THERE, 2.0);
        assert_eq!(run(&mut s, Driver { drives: false, moved: 20.0, speed: 3.0, ..GOES }, 1.0), [Word::ByPost]);
    }

    #[test]
    fn nobody_waits_for_ever_for_an_officer_who_cannot_come() {
        let mut s = Stop::new(Fault::WrongWay);
        assert_eq!(run(&mut s, STANDS_THERE, WAITS + 5.0), [Word::PullOver, Word::WaveOn]);
    }
}
