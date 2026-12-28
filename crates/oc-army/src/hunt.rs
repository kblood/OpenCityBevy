//! The plan of one hunt: who comes when, how many there ever are, and when it is over.

use crate::facts::Kind;

/// The army comes at this many stars, and leaves with fewer.
pub const STARS: u8 = 5;
/// Seconds at five stars before the warning.
const HOLD: f32 = 3.0;
/// Fewer stars for this long end the hunt.
const BELOW: f32 = 4.0;
/// Nobody has seen the player for this long: lost.
pub const LOST: f32 = 45.0;
/// After this long on the way home whoever is left no longer counts.
const HOME: f32 = 120.0;
/// Seconds between two hunts, and the stars must have dropped in between.
const PAUSE: f64 = 90.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Task {
    /// Drive to the player.
    Chase,
    /// Stand across a main road ahead of the player.
    Block,
    /// The helicopter.
    Fly,
}

/// What sets out together. `after` counts the seconds that the hunt has been pressed home, not the time spent searching.
#[derive(Clone, Copy, Debug)]
pub struct Group {
    pub after: f32,
    pub task: Task,
    /// Each vehicle and its whole crew.
    pub vehicles: &'static [(Kind, u8)],
    /// What the radio says.
    pub words: &'static str,
}

pub const WARNING: &str =
    "We interrupt this programme: the Coastal Reserve has been called into the city. Stay indoors and keep off the main roads.";

pub const PLAN: [Group; 7] = [
    Group { after: 8.0, task: Task::Chase, vehicles: &[(Kind::Truck, 4), (Kind::Truck, 4)], words: "Army trucks have left the depot." },
    Group { after: 20.0, task: Task::Fly, vehicles: &[(Kind::Heli, 0)], words: "An army helicopter is in the air over the city." },
    Group { after: 35.0, task: Task::Block, vehicles: &[(Kind::Truck, 2), (Kind::Truck, 2)], words: "Soldiers are closing a road." },
    Group { after: 55.0, task: Task::Chase, vehicles: &[(Kind::Tracked, 2)], words: "A tank is moving through the streets. Get inside." },
    Group { after: 80.0, task: Task::Chase, vehicles: &[(Kind::Scout, 3)], words: "An armoured car is on its way in." },
    Group { after: 120.0, task: Task::Chase, vehicles: &[(Kind::Truck, 4)], words: "The last platoon has left the depot." },
    Group { after: 165.0, task: Task::Chase, vehicles: &[(Kind::Tracked, 2)], words: "A second tank has left the depot." },
];

/// The most vehicles, the helicopter among them, and soldiers that one hunt can ever have.
pub const fn total() -> (u32, u32) {
    let (mut vehicles, mut soldiers, mut i) = (0, 0, 0);
    while i < PLAN.len() {
        let mut k = 0;
        while k < PLAN[i].vehicles.len() {
            vehicles += 1;
            soldiers += PLAN[i].vehicles[k].1 as u32;
            k += 1;
        }
        i += 1;
    }
    (vehicles, soldiers)
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Quiet,
    /// They come, or are here.
    On,
    /// They break off.
    Home,
    /// It has ended; the next needs a pause and fewer stars first.
    Over,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    FewerStars,
    Lost,
}

/// What changes this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Warn,
    /// This group should set out; asked again each frame until [`Hunt::sent`] is called.
    Send(usize),
    Withdraw(Why),
    /// The player was found again while they were leaving.
    Return,
    End,
}

#[derive(Clone, Debug, Default)]
pub struct Hunt {
    pub stage: Stage,
    /// Seconds pressed home.
    pub pressed: f32,
    next: usize,
    at_five: f32,
    below: f32,
    leaving: f32,
    ended: f64,
    dropped: bool,
    /// It was called off; nobody turns round, although the stars may take a moment to go.
    off: bool,
    /// Ever sent in this hunt. They only grow.
    pub vehicles: u32,
    pub soldiers: u32,
}
impl Hunt {
    pub fn on(&self) -> bool {
        self.stage == Stage::On
    }
    pub fn active(&self) -> bool {
        matches!(self.stage, Stage::On | Stage::Home)
    }

    /// `unseen` is how long ago anybody saw the player; `left` how many vehicles and soldiers of the hunt are still about.
    pub fn step(&mut self, now: f64, dt: f32, stars: u8, unseen: f32, left: u32) -> Option<Order> {
        let five = stars >= STARS;
        self.at_five = if five { self.at_five + dt } else { 0.0 };
        self.below = if five { 0.0 } else { self.below + dt };
        match self.stage {
            Stage::Quiet => (self.at_five >= HOLD).then(|| {
                *self = Hunt { stage: Stage::On, ..Hunt::default() };
                Order::Warn
            }),
            Stage::On => {
                let why = if self.below >= BELOW {
                    Why::FewerStars
                } else if unseen >= LOST {
                    Why::Lost
                } else {
                    // While they only search, no more are called.
                    self.pressed += if unseen < 12.0 && five { dt } else { 0.0 };
                    return PLAN.get(self.next).filter(|g| self.pressed >= g.after).map(|_| Order::Send(self.next));
                };
                (self.stage, self.leaving) = (Stage::Home, 0.0);
                Some(Order::Withdraw(why))
            }
            Stage::Home => {
                self.leaving += dt;
                if left == 0 || self.leaving > HOME {
                    (self.stage, self.ended, self.dropped) = (Stage::Over, now, !five);
                    return Some(Order::End);
                }
                // Whoever has not left yet turns round. Nobody new comes for it: the plan goes on where it was.
                (five && !self.off && unseen < 0.5 && self.leaving < HOME / 2.0).then(|| {
                    self.stage = Stage::On;
                    Order::Return
                })
            }
            Stage::Over => {
                self.dropped |= !five;
                if self.dropped && now - self.ended > PAUSE {
                    self.stage = Stage::Quiet;
                    self.at_five = 0.0;
                }
                None
            }
        }
    }

    /// A vehicle of the plan was made, with so many soldiers.
    pub fn count(&mut self, soldiers: u8) {
        self.vehicles += 1;
        self.soldiers += soldiers as u32;
    }
    /// The whole group is on its way, or could not come: it is not asked for again.
    pub fn sent(&mut self) {
        self.next += 1;
    }
    /// The player died, was arrested or a save was loaded.
    pub fn stop(&mut self, now: f64) {
        if self.active() {
            (self.stage, self.leaving, self.ended, self.off) = (Stage::Home, 0.0, now, true);
        }
        self.at_five = 0.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays a hunt and does what it orders. Returns everything sent, and when it ended.
    fn play(stars: impl Fn(f64) -> u8, unseen: impl Fn(f64) -> f32, left: impl Fn(f64, u32) -> u32, seconds: f64) -> (u32, u32, Vec<f64>) {
        let (mut h, dt) = (Hunt::default(), 0.1);
        let (mut vehicles, mut soldiers, mut ends) = (0, 0, vec![]);
        for i in 0..(seconds / dt) as u32 {
            let now = i as f64 * dt;
            match h.step(now, dt as f32, stars(now), unseen(now), left(now, h.vehicles)) {
                Some(Order::Send(g)) => {
                    for (_, crew) in PLAN[g].vehicles {
                        h.count(*crew);
                        (vehicles, soldiers) = (vehicles + 1, soldiers + *crew as u32);
                    }
                    h.sent();
                }
                Some(Order::End) => ends.push(now),
                _ => {}
            }
            assert!(h.vehicles <= total().0 && h.soldiers <= total().1);
        }
        (vehicles, soldiers, ends)
    }

    #[test]
    fn an_hour_of_five_stars_never_brings_more_than_the_total() {
        // All of them are shot as they come, and the player hides and shows up again and again.
        let hide = |t: f64| if t % 100.0 < 60.0 { 0.0 } else { (t % 100.0 - 60.0) as f32 };
        let (vehicles, soldiers, _) = play(|_| 5, hide, |_, _| 0, 3600.0);
        assert_eq!((vehicles, soldiers), total());
        assert_eq!(total(), (9, 23));
        // A warning comes first, and a tank soon enough to be met.
        assert!(PLAN[0].after > 5.0 && PLAN[3].after < 60.0 && PLAN.windows(2).all(|w| w[0].after < w[1].after));
    }

    #[test]
    fn a_hunt_ends_when_the_stars_drop_or_the_player_is_lost() {
        let (few, _, ends) = play(|t| if t < 60.0 { 5 } else { 4 }, |_| 0.0, |t, n| if t > 90.0 { 0 } else { n }, 300.0);
        assert_eq!((few, ends.len()), (6, 1));
        assert!((89.0..95.0).contains(&ends[0]));
        let lost = |t: f64| (t - 60.0).max(0.0) as f32;
        let (_, _, ends) = play(|_| 5, lost, |_, n| n, 1500.0);
        // They leave even if somebody cannot get away, and five stars that never drop bring no second hunt.
        assert_eq!(ends.len(), 1);
        assert!(ends[0] < 60.0 + LOST as f64 + HOME as f64 + 2.0);
        // An arrest is known before the stars go.
        let mut h = Hunt::default();
        for i in 0..100 {
            h.step(i as f64, 1.0, 5, 0.0, 1);
        }
        h.stop(100.0);
        assert!((101..110).all(|i| h.step(i as f64, 1.0, 5, 0.0, 1).is_none()) && !h.on());
        // A new crime after a quiet while does.
        let (n, _, ends) = play(|t| if t % 400.0 < 60.0 { 5 } else { 0 }, |_| 0.0, |_, _| 0, 1100.0);
        assert_eq!((n, ends.len()), (3 * 4, 3));
    }
}
