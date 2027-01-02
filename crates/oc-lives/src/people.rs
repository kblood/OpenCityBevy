//! Who resident number `n` is. Every value is a stateless hash of the number and the city's seed, so the same number gives the same
//! person on every machine and every run. The sort is the one `oc-people` gives the same number in the street.

use crate::world::{Kind, Lives, PER_UNIT};
use oc_people::temper::{Sort, hash};

const FIRST: [&str; 16] =
    ["Ada", "Bram", "Cora", "Dev", "Elin", "Farid", "Greta", "Hollis", "Ines", "Jory", "Kit", "Lena", "Mateo", "Nell", "Otto", "Pia"];
const LAST: [&str; 16] = [
    "Abbott", "Brisk", "Carrow", "Dunmore", "Ellery", "Fenwick", "Gale", "Harrow", "Ives", "Jessop", "Kestle", "Lowther", "Marsh",
    "Nicholls", "Orme", "Pryce",
];

/// Salts for the hashes below: each thing about a person has its own.
pub(crate) mod salt {
    pub const SIZE: u32 = 1;
    pub const FIRST: u32 = 2;
    pub const LAST: u32 = 3;
    pub const AGE: u32 = 4;
    pub const JOB: u32 = 5;
    pub const JOB_PICK: u32 = 6;
    pub const HABITS: u32 = 7;
    pub const FRIEND_HOME: u32 = 8;
    pub const FRIEND_UNIT: u32 = 9;
    pub const FRIEND_HOUSE: u32 = 10;
    pub const FRIEND_MEMBER: u32 = 11;
    pub const FRIENDS: u32 = 12;
    pub const WEEKEND: u32 = 14;
    pub const LOOK: u32 = 13;
    pub const SHIFT: u32 = 15;
    pub const ARRIVE: u32 = 16;
    pub const ORDER: u32 = 100;
}

/// A hash of the number, the city seed and a salt: the one source of every choice about a person.
pub fn roll(seed: u32, number: u32, salt: u32) -> u32 {
    hash(hash(number ^ seed.rotate_left(11)) ^ hash(salt ^ 0x5BD1_E995).rotate_left(5))
}

/// The same as [`roll`], as a number from 0 to 1.
pub fn unit(seed: u32, number: u32, salt: u32) -> f32 {
    roll(seed, number, salt) as f32 / u32::MAX as f32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Young,
    Adult,
    Senior,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shift {
    /// Starts at eight or nine in the morning and works eight hours.
    Day,
    /// Starts at two or three in the afternoon and works eight hours.
    Evening,
    /// Starts at ten at night and works until six in the morning.
    Night,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Job {
    /// The place they work: a shop, an office, a garage, a hospital.
    pub place: u32,
    pub shift: Shift,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Habit {
    /// A run before the day starts, in a park or on a square.
    Jogs,
    /// Pops out for a paper before work.
    Paper,
    /// Goes for a coffee at lunch or in the evening.
    Coffee,
    /// Sits outdoors on a free day.
    Parks,
    /// Does the shopping on a free day.
    Shops,
}

const HABITS: [Habit; 5] = [Habit::Jogs, Habit::Paper, Habit::Coffee, Habit::Parks, Habit::Shops];

#[derive(Clone, Debug, PartialEq)]
pub struct Resident {
    pub number: u32,
    pub name: String,
    pub age: u32,
    pub group: Group,
    pub sort: Sort,
    /// The household: numbers `4 * household` to `4 * household + 3`, of which the first few are here.
    pub household: u32,
    pub home: u32,
    pub job: Option<Job>,
    pub habits: Vec<Habit>,
    /// Two or three numbers of people in the next-door homes.
    pub friends: Vec<u32>,
}

impl Lives {
    /// Whether the number is one of the people who live in the city: a household has one to four of its four numbers.
    pub fn member(&self, number: u32) -> bool {
        number % 4 < household_size(self.seed, number / 4)
    }

    /// Every resident there is, in number order.
    pub fn residents(&self) -> impl Iterator<Item = u32> + '_ {
        (0..self.households() * 4).filter(|&n| self.member(n))
    }

    /// Who resident `number` is. Any number gives someone; [`Lives::member`] says whether they are one of the city's people.
    pub fn resident(&self, number: u32) -> Resident {
        let seed = self.seed;
        let household = number / 4;
        let unit = household as usize % self.units.len().max(1);
        let home = self.units.get(unit).copied().unwrap_or(0);
        let sort = Sort::of(number);
        let age = match sort {
            Sort::Student => 16 + roll(seed, number, salt::AGE) % 10,
            _ => 18 + roll(seed, number, salt::AGE) % 66,
        };
        let group = match age {
            0..30 => Group::Young,
            30..60 => Group::Adult,
            _ => Group::Senior,
        };
        let name = format!(
            "{} {}",
            FIRST[(roll(seed, number, salt::FIRST) % FIRST.len() as u32) as usize],
            LAST[(roll(seed, number, salt::LAST) % LAST.len() as u32) as usize]
        );
        let job = self.job_of(number, home, sort, group);
        let habits = habits_of(seed, number);
        let friends = self.friends_of(number, home);
        Resident { number, name, age, group, sort, household, home, job, habits, friends }
    }

    fn job_of(&self, number: u32, home: u32, sort: Sort, group: Group) -> Option<Job> {
        if group == Group::Senior {
            return None;
        }
        let r = unit(self.seed, number, salt::JOB);
        let shift = match sort {
            Sort::Commuter if r < 0.8 => Shift::Day,
            Sort::Commuter => Shift::Evening,
            Sort::Student if r < 0.7 => Shift::Evening,
            Sort::Regular if r < 0.5 => Shift::Day,
            Sort::Regular if r < 0.65 => Shift::Night,
            _ => return None,
        };
        let lists = &self.lists[home as usize];
        let pool = if shift == Shift::Night { &lists.night } else { &lists.work };
        if pool.is_empty() {
            return None;
        }
        let pick = roll(self.seed, number, salt::JOB_PICK) as usize % pool.len();
        Some(Job { place: pool[pick], shift })
    }

    fn friends_of(&self, number: u32, home: u32) -> Vec<u32> {
        let seed = self.seed;
        let homes = &self.lists[home as usize].homes;
        if homes.is_empty() {
            return Vec::new();
        }
        let count = 2 + roll(seed, number, salt::FRIENDS) % 2;
        let mut out: Vec<u32> = Vec::new();
        for k in 0..count {
            let neighbour = homes[roll(seed, number, salt::FRIEND_HOME + 16 * k) as usize % homes.len()];
            let units = self.places[neighbour as usize].units.max(1) as u32;
            let unit = self.unit_start[neighbour as usize] + roll(seed, number, salt::FRIEND_UNIT + 16 * k) % units;
            let house = unit + self.units.len() as u32 * (roll(seed, number, salt::FRIEND_HOUSE + 16 * k) % PER_UNIT);
            let member = roll(seed, number, salt::FRIEND_MEMBER + 16 * k) % household_size(seed, house);
            let friend = house * 4 + member;
            if friend != number && !out.contains(&friend) {
                out.push(friend);
            }
        }
        out
    }

    /// The home place of a household.
    pub fn home_of(&self, household: u32) -> u32 {
        self.units.get(household as usize % self.units.len().max(1)).copied().unwrap_or(0)
    }

    /// Whether a resident is a sort that is out with a job on the day: they keep their job on weekdays, and on weekend days half of
    /// them (and always the night shifts that started the day before) by a hash of the week.
    pub fn works(&self, r: &Resident, day: u32) -> bool {
        let Some(_) = r.job else { return false };
        if day % 7 < 5 {
            return true;
        }
        roll(self.seed, r.number, salt::WEEKEND + 1000 * (day / 7)).is_multiple_of(2)
    }

    /// The kind of place a resident's home and job are, for tests and the debug line.
    pub fn kind_of(&self, place: u32) -> Kind {
        self.places[place as usize].kind
    }
}

/// How many of a household's four numbers are here: one to four.
pub fn household_size(seed: u32, household: u32) -> u32 {
    1 + roll(seed, household, salt::SIZE) % 4
}

fn habits_of(seed: u32, number: u32) -> Vec<Habit> {
    let mut order = [0usize, 1, 2, 3, 4];
    for i in (1..5).rev() {
        let j = roll(seed, number, salt::ORDER + i as u32) as usize % (i + 1);
        order.swap(i, j);
    }
    let count = 2 + (roll(seed, number, salt::HABITS) % 2) as usize;
    order[..count].iter().map(|&i| HABITS[i]).collect()
}
