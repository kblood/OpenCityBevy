//! The quality that finds itself. It goes by the time each frame takes: some slow seconds in a row, and it is a step lower; a long
//! while with room to spare, and it is a step higher. Between slow and roomy lies a wide gap in which nothing happens, and a step
//! up that had to be taken back is not tried again soon, so that the picture does not go to and fro.

use crate::settings::QUALITIES;

/// The time of a frame at 60 a second, in milliseconds. A faster screen asks for no more than that.
pub const SMOOTH: f32 = 1000.0 / 60.0;
/// So much longer than wanted, on the average of a second, is slow; and less than so much longer is roomy.
const SLOW: f32 = 9.0;
const ROOMY: f32 = 4.0;
/// A single hitch counts no more than this, in milliseconds.
const HITCH: f32 = 100.0;
/// So many slow seconds in a row, and it is a step lower.
const DOWN: u32 = 5;
/// So many roomy ones, and it is a step higher: at first, and at most after steps that had to be taken back.
const UP: u32 = 40;
const UP_MOST: u32 = 1800;
/// How much longer it waits each time.
const REGRET: u32 = 4;
/// A step up is taken back when it is slow again within so many seconds.
const REGRETTED: f32 = 90.0;
/// Seconds after a step that do not count: things come and go, and shaders are made.
const REST: f32 = 8.0;

#[derive(Clone, Debug)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct Auto {
    /// This second: its milliseconds and its frames.
    time: f32,
    frames: u32,
    /// Seconds in a row.
    slow: u32,
    roomy: u32,
    /// Seconds that do not count yet.
    rest: f32,
    /// Seconds since the last step up.
    risen: f32,
    /// How many roomy seconds lead to each step.
    waits: [u32; QUALITIES.len()],
}
impl Default for Auto {
    fn default() -> Auto {
        Auto { time: 0.0, frames: 0, slow: 0, roomy: 0, rest: REST, risen: f32::INFINITY, waits: [UP; QUALITIES.len()] }
    }
}
impl Auto {
    /// One frame of play took `took` milliseconds where `wanted` were enough; `level` is the quality now. Gives the new one when it
    /// is time for a step.
    pub fn frame(&mut self, level: usize, took: f32, wanted: f32) -> Option<usize> {
        let took = took.clamp(0.0, HITCH);
        self.risen += took / 1000.0;
        if self.rest > 0.0 {
            self.rest -= took / 1000.0;
            return None;
        }
        self.time += took;
        self.frames += 1;
        if self.time < 1000.0 {
            return None;
        }
        let late = self.time / self.frames as f32 - wanted.max(SMOOTH);
        (self.time, self.frames) = (0.0, 0);
        self.slow = if late > SLOW { self.slow + 1 } else { 0 };
        self.roomy = if late < ROOMY { self.roomy + 1 } else { 0 };
        if self.slow >= DOWN && level > 0 {
            if self.risen < REGRETTED
                && let Some(wait) = self.waits.get_mut(level)
            {
                *wait = (*wait * REGRET).min(UP_MOST);
            }
            self.risen = f32::INFINITY;
            return Some(self.stepped(level - 1));
        }
        if self.waits.get(level + 1).is_some_and(|wait| self.roomy >= *wait) {
            self.risen = 0.0;
            return Some(self.stepped(level + 1));
        }
        None
    }

    fn stepped(&mut self, level: usize) -> usize {
        (self.slow, self.roomy, self.rest) = (0, 0, REST);
        level
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays so many seconds, with frames as long as the machine needs for each level, and tells when it was changed, and to what.
    fn play(auto: &mut Auto, level: &mut usize, seconds: f32, wanted: f32, took: impl Fn(usize) -> f32) -> Vec<(f32, usize)> {
        let (mut at, mut steps) = (0.0, vec![]);
        while at < seconds {
            let ms = took(*level);
            at += ms / 1000.0;
            if let Some(next) = auto.frame(*level, ms, wanted) {
                assert_eq!(next.abs_diff(*level), 1, "one step at a time");
                *level = next;
                steps.push((at, next));
            }
        }
        steps
    }

    #[test]
    fn a_slow_machine_goes_down_step_by_step_and_a_fast_one_up() {
        let (mut auto, mut level) = (Auto::default(), 2);
        let steps = play(&mut auto, &mut level, 60.0, SMOOTH, |_| 40.0);
        assert_eq!(steps.iter().map(|s| s.1).collect::<Vec<_>>(), [1, 0]);
        // Not in the first moments, and with a rest between the two.
        assert!((12.0..16.0).contains(&steps[0].0) && steps[1].0 - steps[0].0 > 12.0, "{steps:?}");
        let (mut auto, mut level) = (Auto::default(), 0);
        let steps = play(&mut auto, &mut level, 200.0, SMOOTH, |_| 8.0);
        assert_eq!(steps.iter().map(|s| s.1).collect::<Vec<_>>(), [1, 2]);
        assert!(steps[0].0 > 45.0 && steps[1].0 - steps[0].0 > 45.0, "{steps:?}");
    }

    #[test]
    fn between_slow_and_roomy_nothing_happens() {
        for level in 0..QUALITIES.len() {
            for ms in [SMOOTH + ROOMY + 0.5, 23.0, SMOOTH + SLOW - 0.5] {
                let (mut auto, mut now) = (Auto::default(), level);
                assert!(play(&mut auto, &mut now, 300.0, SMOOTH, |_| ms).is_empty(), "{ms} ms at {level}");
            }
        }
    }

    #[test]
    fn a_hitch_now_and_then_changes_nothing() {
        let (mut auto, mut slow) = (Auto::default(), 0);
        // Three slow seconds and two better ones, again and again; and seconds with one very long frame in them.
        for n in 0..12_000u32 {
            let ms = if n % 155 < 75 { 40.0 } else { 22.0 };
            slow += u32::from(auto.frame(1, ms, SMOOTH).is_some());
        }
        let mut auto = Auto::default();
        for n in 0..3_000u32 {
            slow += u32::from(auto.frame(1, if n % 50 == 0 { 700.0 } else { 21.0 }, SMOOTH).is_some());
        }
        assert_eq!(slow, 0);
    }

    #[test]
    fn it_does_not_go_to_and_fro() {
        // Fast in Low and too slow in Middle: with a screen that waits for each frame nothing tells beforehand.
        let (mut auto, mut level) = (Auto::default(), 1);
        let steps = play(&mut auto, &mut level, 3600.0, SMOOTH, |l| if l == 0 { SMOOTH } else { 33.4 });
        let ups: Vec<f32> = steps.iter().filter(|s| s.1 == 1).map(|s| s.0).collect();
        assert!((2..=4).contains(&ups.len()), "{ups:?}");
        assert!(ups.windows(3).all(|w| w[2] - w[1] > 2.0 * (w[1] - w[0])), "each time it waits longer: {ups:?}");
        assert_eq!(level, 0);
    }

    #[test]
    fn a_limit_of_30_frames_is_not_slow() {
        let (mut auto, mut level) = (Auto::default(), 1);
        assert!(play(&mut auto, &mut level, 30.0, 1000.0 / 30.0, |_| 33.4).is_empty());
        assert_eq!(play(&mut auto, &mut level, 60.0, 1000.0 / 30.0, |_| 33.4).len(), 1, "there is room for more");
        let steps = play(&mut Auto::default(), &mut level, 20.0, 1000.0 / 30.0, |_| 50.0);
        assert_eq!(steps.len(), 1);
    }
}
