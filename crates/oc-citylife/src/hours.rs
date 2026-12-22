//! When a place is open: by the hour, the day of the week and the rain. Day 0 of a game is a Monday.

pub const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
pub const FRIDAY: u32 = 4;
pub const SATURDAY: u32 = 5;

pub fn weekday(day: u32) -> u32 {
    day % 7
}

/// One number out of many, always the same for the same ones.
pub fn hash(parts: &[u64]) -> u64 {
    parts.iter().fold(0x51_7cc1_b727_220a, |h, p| {
        // SplitMix64's last steps.
        let mut z = (h ^ p).wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    })
}
/// From 0 up to, but not including, 1.
pub fn share(parts: &[u64]) -> f32 {
    (hash(parts) >> 40) as f32 / (1u32 << 24) as f32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Days {
    Every,
    /// Monday to Friday.
    Work,
    /// One day of the week, 0 to 6.
    Only(u32),
    /// Every Saturday, and now and then between.
    Fireworks,
}
impl Days {
    pub fn on(self, day: u32) -> bool {
        match self {
            Days::Every => true,
            Days::Work => weekday(day) < SATURDAY,
            Days::Only(which) => weekday(day) == which,
            Days::Fireworks => weekday(day) == SATURDAY || hash(&[77, day as u64]) % 10 < 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct When {
    pub days: Days,
    pub from: f32,
    /// Lower than `from` when it goes on after midnight.
    pub to: f32,
}
impl When {
    pub const fn new(days: Days, from: f32, to: f32) -> When {
        When { days, from, to }
    }

    pub fn open(&self, day: u32, hour: f32) -> bool {
        if self.from < self.to {
            return self.days.on(day) && (self.from..self.to).contains(&hour);
        }
        // What began last night belongs to yesterday.
        hour >= self.from && self.days.on(day) || hour < self.to && day > 0 && self.days.on(day - 1)
    }

    /// Hours until it opens, 0 while it is open. `None` when it does not open within a week.
    pub fn until(&self, day: u32, hour: f32) -> Option<f32> {
        if self.open(day, hour) {
            return Some(0.0);
        }
        (0..8).filter(|d| self.days.on(day + d)).map(|d| d as f32 * 24.0 + self.from - hour).find(|wait| *wait >= 0.0)
    }
}

/// Rain empties the open places. They fill again only when it has nearly stopped, so that a shower does not send everybody to and fro.
pub fn wet(was: bool, rain: f32) -> bool {
    rain > if was { 0.1 } else { 0.25 }
}

/// Lamps burn.
pub fn dark(hour: f32) -> bool {
    !(6.5..18.5).contains(&hour)
}
