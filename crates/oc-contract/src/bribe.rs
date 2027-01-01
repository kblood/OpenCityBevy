//! Who has been asked for money by an officer, shared by the rules for paying one on the spot (`oc-laundry`) and in handcuffs
//! (`oc-police`). The odds and the purse (dirty first) are the laundry's (`oc_laundry::police`).

use bevy_ecs::prelude::Resource;

/// Who has said no to money on which game day. Such an officer is not asked again that day, by either way of paying (on the spot,
/// or in handcuffs). A payment is not kept here: the laundry keeps those for its own rules.
#[derive(Resource, Default, Debug, Clone, PartialEq, Eq)]
pub struct Asked(pub Vec<(u64, u32)>);

impl Asked {
    pub fn today(&self, officer: u64, day: u32) -> bool {
        self.0.contains(&(officer, day))
    }
    pub fn record(&mut self, officer: u64, day: u32) {
        if !self.today(officer, day) {
            self.0.push((officer, day));
        }
        // Yesterday is kept for the one who asks past midnight; older days are no longer asked about.
        self.0.retain(|(_, d)| *d + 1 >= day);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_officer_asked_today_is_asked_no_more_that_day() {
        let mut asked = Asked::default();
        assert!(!asked.today(7, 3));
        asked.record(7, 3);
        asked.record(7, 3);
        assert!(asked.today(7, 3));
        assert!(!asked.today(7, 4), "the next day it may be asked");
        assert_eq!(asked.0.len(), 1);
        asked.record(7, 9);
        assert!(!asked.today(7, 3), "old days are dropped");
    }
}
