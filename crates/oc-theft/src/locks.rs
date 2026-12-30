//! What guards a car. The model says how well, and every car of it is guarded alike; one that was left open is an exception that
//! can be seen at the door.

use crate::{
    Dice,
    kit::{Kit, Tool},
};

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

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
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

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Guard {
    pub grade: u8,
    pub locked: bool,
    /// Fitted, and not yet set off.
    pub alarm: bool,
    /// Its key is in it.
    pub key: bool,
    /// A window is broken: only the slow and loud way starts a coded one now.
    pub broken: bool,
    /// The player has had a hand on its door, and knows.
    pub tried: bool,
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
            tried: false,
            tracker: if grade >= 3 { Tracker::Asleep } else { Tracker::None },
        }
    }
    /// Somebody sits at the wheel and has locked themselves in: no tool gets past them, only a blow.
    pub fn bolted(model: &str) -> Guard {
        Guard { alarm: false, key: true, tracker: Tracker::None, ..Guard::of(model, 0, false) }
    }
    /// Whether somebody is in it.
    pub fn held(&self) -> bool {
        self.key && self.locked
    }
    /// What one sees at the door.
    pub fn tells(&self) -> String {
        let lock = match (self.locked, self.grade) {
            (false, _) if self.key => "Open · key in it",
            (false, _) => "Open",
            _ if self.held() => "Locked from inside",
            (_, 0 | 1) => "Plain lock",
            (_, 2) => "Lock",
            (_, 3) => "Coded lock",
            _ => "Reinforced lock",
        };
        let alarm = if self.alarm { " · alarm" } else { "" };
        let tracker = if self.tracker.fitted() { " · maybe tracked" } else { "" };
        format!("{lock}{alarm}{tracker}")
    }
    /// The same in few words, once the handle was pulled: as long as the box beside the car is wide.
    pub fn locked_how(&self) -> String {
        let lock = match self.grade {
            _ if self.held() => "from inside",
            0 | 1 => "plain",
            2 => "common",
            3 => "coded",
            _ => "reinforced",
        };
        let alarm = if self.alarm { " · alarm" } else { "" };
        let tracker = if self.tracker.fitted() { " · tracker" } else { "" };
        format!("LOCKED · {lock}{alarm}{tracker}")
    }
    /// The window goes. Whether that wakes the alarm.
    pub fn smash(&mut self) -> bool {
        (self.broken, self.locked) = (true, false);
        std::mem::take(&mut self.alarm)
    }
    /// The tool that opens it best of those the thief has. The bar is good enough for a plain lock and wakes an alarm.
    pub fn best(&self, kit: &Kit) -> Option<Tool> {
        let order: &[Tool] = match self.grade {
            _ if self.held() => &[],
            0 | 1 => &[Tool::Bar, Tool::Pick],
            2 => &[Tool::Pick, Tool::Bar],
            _ => &[Tool::Reader],
        };
        order.iter().copied().find(|t| kit.has(*t))
    }
    /// Whether this tool wakes the alarm.
    pub fn hears(&self, tool: Tool) -> bool {
        self.alarm && tool == Tool::Bar
    }
    /// Seconds of work at the door with this tool.
    pub fn door(&self, tool: Tool) -> f32 {
        match (tool, self.grade) {
            (Tool::Reader, 4..) => 12.0,
            (Tool::Pick, 2..) | (Tool::Reader, _) => 8.0,
            (Tool::Pick, _) => 6.0,
            _ => 5.0,
        }
    }
    /// Seconds of work at the wheel until it runs, 0 for one that starts at once, and whether everybody hears it.
    pub fn start(&self, reader: bool) -> (f32, bool) {
        match self.grade {
            _ if self.key => (0.0, false),
            0 => (0.0, false),
            1 => (4.0, false),
            2 => (6.0, false),
            3 if reader => (7.0, false),
            3 => (14.0, true),
            _ if reader => (10.0, false),
            _ => (20.0, true),
        }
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
        assert_eq!(Guard::of("wisp_scooter", 7, false).start(false).0, 0.0, "a bike starts as before");
        // An open dear one still has all but the lock.
        let open = Guard::of("skarv_gt", 7, true);
        assert!(!open.locked && !open.key && open.alarm && open.tracker.fitted());
        let keys = (0..1000).filter(|s| Guard::of("bobbin_city", *s, true).key).count();
        assert!((430..570).contains(&keys), "{keys}");
    }

    #[test]
    fn a_stone_wakes_the_alarm_and_it_wakes_once() {
        let mut g = Guard::of("linden_saloon", 1, false);
        assert!(g.smash() && !g.smash() && !g.locked);
        assert!(!Guard::of("mote_hatch", 1, false).smash(), "it has none");
    }

    #[test]
    fn each_lock_has_its_tool_and_takes_its_time() {
        let all = Kit { bar: true, picks: 3, reader: true, ..Kit::default() };
        let bar = Kit { bar: true, ..Kit::default() };
        let of = |m: &str| Guard::of(m, 1, false);
        let [plain, alarm, coded, police] = ["mote_hatch", "linden_saloon", "skarv_gt", "police_sedan"].map(of);
        assert_eq!([plain, alarm, coded, police].map(|g| g.best(&all)), [Tool::Bar, Tool::Pick, Tool::Reader, Tool::Reader].map(Some));
        assert_eq!([plain, alarm, coded].map(|g| g.best(&bar)), [Some(Tool::Bar), Some(Tool::Bar), None]);
        assert!(!plain.hears(Tool::Bar) && alarm.hears(Tool::Bar) && !alarm.hears(Tool::Pick));
        assert!([plain, alarm, coded, police].iter().all(|g| g.locked_how().chars().count() <= 38));
        // The better it is guarded the longer it takes, and never less than some seconds.
        let whole = |g: Guard| g.door(g.best(&all).unwrap()) + g.start(true).0;
        let took = [plain, alarm, coded, police].map(whole);
        assert!(took[0] >= 8.0 && took.is_sorted(), "{took:?}");
        assert!(coded.start(false).1 && coded.start(false).0 > coded.start(true).0, "without the reader it is slow and loud");
        let held = Guard::bolted("skarv_gt");
        assert!(held.held() && held.best(&all).is_none() && held.start(false).0 == 0.0 && held.tells() == "Locked from inside");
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
