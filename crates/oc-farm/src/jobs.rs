//! The people of the farm and what they pay for: the work, its goals, its money and the words that go with it.

use crate::{
    beast::Luck,
    places::{AGDA, LOWELL, NESTS, PIM, PLOUGH_FIELD},
};
use glam::{Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Agda,
    Pim,
    Lowell,
}
impl Who {
    pub const ALL: [Who; 3] = [Who::Agda, Who::Pim, Who::Lowell];
    pub fn name(self) -> &'static str {
        ["Agda Sorrel", "Pim", "Lowell"][self as usize]
    }
    pub fn stands(self) -> (Vec3, f32) {
        [AGDA, PIM, LOWELL][self as usize]
    }
    /// The work that this one has.
    pub fn jobs(self) -> &'static [Job] {
        match self {
            Who::Agda => &[Job::Stray, Job::Eggs],
            Who::Pim => &[Job::Milk, Job::Field],
            Who::Lowell => &[Job::Sheep],
        }
    }
    /// When there is nothing to do.
    fn chat(self) -> &'static [&'static str] {
        match self {
            Who::Agda => &[
                "Nothing for you now. Come back in a few hours, something will have got out.",
                "My grandmother named the farm. She also named the bull. Both were mistakes.",
                "The eggs are laid when they are laid. I do not run a factory.",
                "There is feed in the green bin by the barn. Take a bucket and you will never be lonely.",
            ],
            Who::Pim => &[
                "Van's empty and the field is done. I am as surprised as you are.",
                "The tractor is not locked. It is not fast enough to steal.",
                "Do not lean on the bull's fence. He takes it as a question.",
            ],
            Who::Lowell => &[
                "They are where they should be. Do not look at them, they notice.",
                "The dog does the work. I hold the whistle.",
                "Nine sheep. I have counted them every night for years. I sleep very well.",
            ],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    Sheep,
    Stray,
    Eggs,
    Milk,
    Field,
}
impl Job {
    pub const ALL: [Job; 5] = [Job::Sheep, Job::Stray, Job::Eggs, Job::Milk, Job::Field];
    pub fn who(self) -> Who {
        match self {
            Job::Sheep => Who::Lowell,
            Job::Stray | Job::Eggs => Who::Agda,
            Job::Milk | Job::Field => Who::Pim,
        }
    }
    /// As it stands in the prompt, and in the wallet.
    pub fn name(self) -> &'static str {
        ["THE SHEEP", "THE STRAY COW", "THE EGGS", "THE MILK ROUND", "THE FIELD"][self as usize]
    }
    /// What it brings without the extras.
    pub fn pays(self) -> i64 {
        [55, 40, 36, 95, 60][self as usize]
    }
    /// What is added for being quick, and how quick.
    pub fn quick(self) -> Option<(i64, f32)> {
        match self {
            Job::Sheep => Some((15, 80.0)),
            Job::Field => Some((15, 130.0)),
            _ => None,
        }
    }
    /// Seconds there are for it.
    pub fn time(self) -> Option<f32> {
        [Some(150.0), None, None, Some(480.0), Some(240.0)][self as usize]
    }
    /// How it is offered, and what is said when somebody takes it.
    fn words(self) -> [&'static str; 2] {
        match self {
            Job::Sheep => [
                "The vet comes, and nine sheep have heard about it. They must be in the pen.",
                "Stand by the pen, not in the door. E sends the dog: he brings them to you. Do not run at them.",
            ],
            Job::Stray => [
                "Number six is on the road again. She likes the lamps. Will you fetch her?",
                "Here is a bucket. She will follow it into the yard. So will anybody else with four legs.",
            ],
            Job::Eggs => [
                "Eight nests, and the hens tell nobody where. You have good knees. Will you look?",
                "Most are in the run. Some hens prefer the barn, the shed and the sty. Do not ask me why.",
            ],
            Job::Milk => [
                "Milk for three doors in town, and my back says no. Can you drive a van gently?",
                "It is the van beside me. Every hard knock is a churn, and a churn is six dollars.",
            ],
            Job::Field => [
                "The far field wants harrowing. The tractor knows the way, it only needs somebody to blame.",
                "It is under the roof by the pond. Drive over the marked piece until it is all dark.",
            ],
        }
    }
}

/// The doors in town that wait for milk: what they are called, and where the van stops.
pub const DOORS: [(&str, Vec3); 3] = [
    ("THE CAFE", Vec3::new(-24.16, 0.0, -305.5)),
    ("MARROW DINER", Vec3::new(100.97, 0.0, 136.0)),
    ("SLICE CELLAR", Vec3::new(45.97, 0.0, 136.0)),
];
pub const DOOR_REACH: f32 = 11.0;
/// Each hard knock on the round, and how many are counted.
const CHURN: i64 = 6;
const CHURNS: u32 = 7;

/// The piece that is to be harrowed: squares of so many metres.
pub const SQUARE: f32 = 4.0;
pub const PIECE: [u32; 2] = [6, 10];
/// So many of its sixty squares are enough.
pub const ENOUGH: u32 = 54;

/// Work that is taken.
#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub job: Job,
    pub spent: f32,
    /// Eggs that are found, doors that have their milk, or squares that are done.
    pub done: u64,
    pub knocks: u32,
    /// The corner of the piece of field.
    pub corner: Vec2,
    /// The van was driven.
    pub under_way: bool,
}
impl Task {
    pub fn left(&self) -> Option<f32> {
        self.job.time().map(|t| (t - self.spent).max(0.0))
    }
    /// What it brings as it stands.
    pub fn worth(&self) -> i64 {
        let quick = self.job.quick().filter(|q| self.spent < q.1).map_or(0, |q| q.0);
        self.job.pays() + quick - CHURN * i64::from(self.knocks.min(CHURNS))
    }
    /// The square a place lies in.
    pub fn square(&self, p: Vec2) -> Option<u32> {
        let on = (p - self.corner) / SQUARE;
        let within = on.cmpge(Vec2::ZERO).all() && on.x < PIECE[0] as f32 && on.y < PIECE[1] as f32;
        within.then_some(on.y as u32 * PIECE[0] + on.x as u32)
    }
}

/// What there is to do now, who has it, and what is behind.
#[derive(Clone, Debug)]
pub struct Work {
    pub task: Option<Task>,
    /// Somebody has just said what there is, and waits for an answer until then.
    pub offer: Option<(Job, f64)>,
    /// The hour, counted from the first day, from which each is there again.
    pub again: [f64; 5],
    /// What it needs is not at the farm: the van, the tractor.
    pub missing: [bool; 5],
    /// How often each was done.
    pub count: [u32; 5],
    /// Until when nobody here talks about work, in seconds.
    pub angry: f64,
    said: [usize; 3],
    luck: Luck,
    /// The field as it was left: where, and which squares are dark.
    pub harrowed: Option<(Vec2, u64)>,
}

/// So many hours until the same work is there again, and until the hens have laid.
pub const HOURS: f64 = 6.0;
const EGG_HOURS: f64 = 20.0;
/// How long an offer holds.
const HOLDS: f64 = 9.0;

/// When it is now.
#[derive(Clone, Copy, Debug)]
pub struct When {
    /// Seconds of the game, and hours from the first day on.
    pub seconds: f64,
    pub hours: f64,
}

impl Work {
    pub fn new(seed: u64) -> Work {
        Work {
            task: None,
            offer: None,
            again: [0.0; 5],
            missing: [false; 5],
            count: [0; 5],
            angry: -1.0,
            said: [0; 3],
            luck: Luck(seed),
            harrowed: None,
        }
    }
    pub fn on(&self, job: Job) -> Option<&Task> {
        self.task.as_ref().filter(|t| t.job == job)
    }

    /// Somebody is spoken to: what they say. `busy` is why nobody can take work now.
    pub fn talk(&mut self, who: Who, now: When, busy: Option<&'static str>) -> &'static str {
        if now.seconds < self.angry {
            return match who {
                Who::Agda => "I saw what you did to that animal. We are not talking.",
                Who::Pim => "You hit something that weighs less than a car. Go away for a bit.",
                Who::Lowell => "The dog does not like you now. He is a good judge.",
            };
        }
        if self.task.as_ref().is_some_and(|t| t.job.who() == who) {
            return "Changed your mind? No harm done. Nobody here expected much.";
        }
        if self.task.is_some() {
            return "Finish what you are doing first. We all did, once.";
        }
        if let Some(why) = busy {
            return why;
        }
        // The next one of what they have that can be done now, after the one they offered last.
        let jobs = who.jobs();
        let last = self.offer.filter(|o| o.0.who() == who).and_then(|o| jobs.iter().position(|j| *j == o.0));
        let from = last.map_or(0, |i| i + 1);
        let due = |j: &Job| now.hours >= self.again[*j as usize];
        let next = (0..jobs.len()).map(|i| jobs[(from + i) % jobs.len()]).find(|j| due(j) && !self.missing[*j as usize]);
        if let Some(job) = next {
            self.offer = Some((job, now.seconds + HOLDS));
            return job.words()[0];
        }
        if jobs.iter().any(due) {
            return "There is work, but what it needs has gone for a drive. Ask again when it stands here.";
        }
        let said = &mut self.said[who as usize];
        *said += 1;
        who.chat()[(*said - 1) % who.chat().len()]
    }

    /// The offer of this one that still holds.
    pub fn offered(&self, who: Who, now: When) -> Option<Job> {
        let holds = |o: &(Job, f64)| o.0.who() == who && now.seconds < o.1 && !self.missing[o.0 as usize];
        self.offer.filter(|o| holds(o) && self.task.is_none()).map(|o| o.0)
    }

    /// Takes what is offered. What is said then.
    pub fn take(&mut self, job: Job) -> &'static str {
        self.offer = None;
        // One of three pieces of the field.
        let part = (self.luck.unit() * 3.0) as u32;
        let corner = PLOUGH_FIELD.0 + Vec2::new(18.0, 16.0 + 42.0 * part as f32);
        self.task = Some(Task { job, spent: 0.0, done: 0, knocks: 0, corner, under_way: false });
        if job == Job::Field {
            self.harrowed = None;
        }
        job.words()[1]
    }

    /// It is over. What was earned, if it was done.
    pub fn end(&mut self, won: bool, now: When) -> Option<i64> {
        let task = self.task.take()?;
        let i = task.job as usize;
        if task.job == Job::Field {
            self.harrowed = Some((task.corner, task.done));
        }
        let wait = if task.job == Job::Eggs { EGG_HOURS } else { HOURS };
        self.again[i] = now.hours + if won { wait } else { 1.0 };
        if !won {
            return None;
        }
        self.count[i] = self.count[i].saturating_add(1);
        Some(task.worth())
    }
}

/// The nests that still have an egg.
pub fn eggs(task: &Task) -> impl Iterator<Item = (usize, Vec3)> {
    let done = task.done;
    NESTS.iter().copied().enumerate().filter(move |(i, _)| (done >> i) & 1 == 0)
}
