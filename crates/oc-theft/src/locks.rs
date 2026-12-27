//! What guards a car. The model says how well, and every car of it is guarded alike; one that was left open is an exception that
//! can be seen at the door.

use crate::Dice;

/// 0 none, 1 a plain lock, 2 an alarm as well, 3 a coded key, an alarm and a tracker, 4 the same, reinforced.
pub fn grade(model: &str) -> u8 {
    match model {
        "wisp_scooter" | "drover_chopper" => 0,
        m if m.starts_with("tallow_") => 0,
        "mote_hatch" | "bobbin_city" | "pip_commuter" => 1,
        "skarv_gt" | "merrow_sedan" | "sirel_sport" => 3,
        m if m.contains("police") || m.contains("patrol") || m.contains("army") => 4,
        _ => 2,
    }
}

/// Seconds from the first start of a stolen car until its tracker wakes, and between two reports of it.
pub fn wakes(grade: u8) -> f64 {
    if grade >= 4 { 15.0 } else { 30.0 }
}
pub const REPORTS: f64 = 10.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Tracker {
    #[default]
    None,
    Asleep,
    /// Its first report comes at this time.
    Wakes(f64),
    /// It has told where the car is; the next time is this.
    Awake(f64),
}
impl Tracker {
    pub fn fitted(self) -> bool {
        self != Tracker::None
    }
    /// The engine runs, and nobody has turned a key.
    pub fn stir(&mut self, grade: u8, now: f64) {
        if *self == Tracker::Asleep {
            *self = Tracker::Wakes(now + wakes(grade));
        }
    }
    /// Whether it reports now.
    pub fn reports(&mut self, now: f64) -> bool {
        match *self {
            Tracker::Wakes(at) | Tracker::Awake(at) if now >= at => {
                *self = Tracker::Awake(now + REPORTS);
                true
            }
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Guard {
    pub grade: u8,
    pub locked: bool,
    /// Fitted, and not yet set off.
    pub alarm: bool,
    /// Its key is in it.
    pub key: bool,
    /// A window is broken: only the slow and loud way starts a coded one now.
    pub broken: bool,
    /// Clicks at this door that gave nothing.
    pub slips: u8,
    pub tracker: Tracker,
}
impl Guard {
    /// The one of a car that nobody has touched. `open`: its driver did not lock it.
    pub fn of(model: &str, seed: u32, open: bool) -> Guard {
        let (grade, mut dice) = (grade(model), Dice(seed ^ 0x10c4));
        let forgot = dice.share();
        Guard {
            grade,
            locked: grade > 0 && !open,
            alarm: grade >= 2,
            // Whoever leaves a plain car open leaves the key in every second one.
            key: grade == 0 || open && grade <= 2 && forgot < 0.5,
            broken: false,
            slips: 0,
            tracker: if grade >= 3 { Tracker::Asleep } else { Tracker::None },
        }
    }
    /// What one sees at the door.
    pub fn tells(&self) -> String {
        let lock = match (self.locked, self.grade) {
            (false, _) if self.key => "Open · key in it",
            (false, _) => "Open",
            (_, 0 | 1) => "Plain lock",
            (_, 2) => "Lock",
            (_, 3) => "Coded lock",
            _ => "Reinforced lock",
        };
        let alarm = if self.alarm { " · alarm" } else { "" };
        let tracker = if self.tracker.fitted() { " · maybe tracked" } else { "" };
        format!("{lock}{alarm}{tracker}")
    }
    /// A tool clicked and gave nothing. Whether that wakes the alarm: the second time it does.
    pub fn slip(&mut self) -> bool {
        self.slips = self.slips.saturating_add(1);
        self.slips >= 2 && std::mem::take(&mut self.alarm)
    }
    /// The window goes. Whether that wakes the alarm.
    pub fn smash(&mut self) -> bool {
        (self.broken, self.locked) = (true, false);
        std::mem::take(&mut self.alarm)
    }
    /// How many signs the board at the wheel shows; 0 for one that starts at once.
    pub fn signs(&self, reader: bool) -> usize {
        let all: usize = match self.grade {
            _ if self.key => 0,
            0 => 0,
            1 => 2,
            2 => 3,
            _ => 4,
        };
        all.saturating_sub(usize::from(reader && self.grade >= 2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_car_is_guarded_as_its_model_says_and_always_the_same_way() {
        let plain = Guard::of("mote_hatch", 7, false);
        assert_eq!(plain, Guard::of("mote_hatch", 7, false));
        assert!(plain.locked && !plain.alarm && !plain.tracker.fitted() && plain.tells() == "Plain lock");
        assert_eq!(Guard::of("linden_saloon", 7, false).tells(), "Lock · alarm");
        assert_eq!(Guard::of("skarv_gt", 7, false).tells(), "Coded lock · alarm · maybe tracked");
        assert_eq!(Guard::of("wisp_scooter", 7, false).signs(false), 0, "a bike starts as before");
        // An open dear one still has all but the lock.
        let open = Guard::of("skarv_gt", 7, true);
        assert!(!open.locked && !open.key && open.alarm && open.tracker.fitted());
        let keys = (0..1000).filter(|s| Guard::of("bobbin_city", *s, true).key).count();
        assert!((430..570).contains(&keys), "{keys}");
    }

    #[test]
    fn the_second_slip_or_the_first_stone_wakes_the_alarm_and_it_wakes_once() {
        let mut g = Guard::of("linden_saloon", 1, false);
        assert!(!g.slip() && g.slip() && !g.slip() && !g.smash() && !g.locked);
        assert!(Guard::of("linden_saloon", 1, false).smash());
        assert!(!Guard::of("mote_hatch", 1, false).smash(), "it has none");
    }

    #[test]
    fn a_tracker_wakes_after_the_start_and_then_reports_every_ten_seconds() {
        let mut t = Tracker::Asleep;
        assert!(!t.reports(1e6), "nobody drives it");
        t.stir(3, 100.0);
        t.stir(3, 120.0);
        let told: Vec<i32> = (100..165).filter(|s| t.reports(*s as f64)).collect();
        assert_eq!(told, [130, 140, 150, 160]);
        let mut none = Tracker::None;
        none.stir(4, 0.0);
        assert!(!none.reports(99.0));
    }
}
