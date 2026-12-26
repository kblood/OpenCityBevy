//! Automatic picture quality. The caller supplies active frame time and work measurements, in milliseconds.

use crate::settings::QUALITIES;

/// Target up to 60 frames a second on an uncapped display.
pub const SMOOTH: f32 = 1000.0 / 60.0;
const SETTLE: f32 = 8_000.0;
const RESUME: f32 = 2_000.0;
const DOWN: u8 = 5;
const FIRST_UP: u8 = 12;
const UP: u8 = 40;
/// A step down has to bring at least this part of a frame's time to be worth its picture.
const WORTH: f32 = 0.05;
/// The card is clearly the limit when it takes this many times as long as the processor.
const CLEARLY: f32 = 1.25;

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    /// Time between frames, including waits. Used as a clock and to check headroom without GPU timings.
    pub elapsed: f32,
    /// CPU work, excluding pacing and presentation.
    pub cpu: f32,
    /// GPU work from timestamp queries, when available.
    pub gpu: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Window {
    elapsed: f32,
    frames: u32,
    cpu: f32,
    gpu: f32,
    work: f32,
    uncertain: u32,
}

/// Milliseconds a frame, summed over some windows.
#[derive(Clone, Copy, Debug, Default)]
struct Sum {
    windows: u8,
    elapsed: f32,
    cpu: f32,
    gpu: f32,
}
impl Sum {
    fn add(&mut self, window: &Window) {
        let each = 1.0 / window.frames.max(1) as f32;
        self.windows = self.windows.saturating_add(1);
        self.elapsed += window.elapsed * each;
        self.cpu += window.cpu * each;
        self.gpu += window.gpu * each;
    }

    fn frame(&self) -> f32 {
        self.elapsed / f32::from(self.windows.max(1))
    }
}

/// A step down that still has to show what it is good for.
#[derive(Clone, Copy, Debug)]
struct Trial {
    /// What a frame took before it.
    before: f32,
    since: Sum,
}

/// The decision uses only its previous state, the current tier and the supplied measurements.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct Auto {
    window: Window,
    /// The windows in a row in which the card was too slow.
    slow: Sum,
    roomy: u8,
    settle: f32,
    ceiling: usize,
    first: bool,
    trial: Option<Trial>,
    /// A step down was taken back. That happens once: what comes after it stays.
    returned: bool,
}

impl Default for Auto {
    fn default() -> Self {
        Self {
            window: Window::default(),
            slow: Sum::default(),
            roomy: 0,
            settle: SETTLE,
            ceiling: QUALITIES.len() - 1,
            first: true,
            trial: None,
            returned: false,
        }
    }
}

impl Auto {
    /// Discard evidence across a period in which changes are disallowed.
    pub fn suspend(&mut self) {
        self.window = Window::default();
        (self.slow, self.roomy) = (Sum::default(), 0);
        if let Some(trial) = &mut self.trial {
            trial.since = Sum::default();
        }
        self.settle = self.settle.max(RESUME);
    }

    /// Advance the decision by one active frame. Only an increase requires `may_raise`.
    ///
    /// The picture gets plainer only where the card is the limit: it is what a plainer picture relieves. Where the processor takes
    /// longer than the card, a step down costs looks and brings nothing. One that brought nothing after all is taken back.
    /// Returns the new state and a tier only when it should change.
    pub fn frame(mut self, level: usize, sample: Sample, budget: f32, may_raise: bool) -> (Self, Option<usize>) {
        if !sample.elapsed.is_finite() || sample.elapsed <= 0.0 || !sample.cpu.is_finite() {
            return (self, None);
        }
        if !may_raise {
            self.roomy = 0;
        }
        let elapsed = sample.elapsed.min(100.0);
        if self.settle > 0.0 {
            self.settle -= elapsed;
            return (self, None);
        }
        let budget = budget.max(SMOOTH);
        let gpu = sample.gpu.filter(|ms| ms.is_finite() && *ms > 0.0);
        let work = sample.cpu.max(gpu.unwrap_or(0.0)).clamp(0.0, budget * 2.0);
        self.window.cpu += sample.cpu.clamp(0.0, 100.0);
        self.window.gpu += gpu.unwrap_or(0.0).min(100.0);
        self.window.elapsed += elapsed;
        self.window.frames += 1;
        self.window.work += work;
        self.window.uncertain += u32::from(gpu.is_none() && sample.elapsed > budget * 1.15);
        if self.window.elapsed < 1000.0 {
            return (self, None);
        }
        let window = std::mem::take(&mut self.window);
        let load = window.work / (budget * window.frames as f32);
        // Once a step down was taken back, only a card that is clearly the limit gets another one.
        let limit = if self.returned { window.cpu * CLEARLY } else { window.cpu };
        if load >= 0.9 && window.gpu >= limit {
            self.slow.add(&window);
        } else {
            self.slow = Sum::default();
        }
        self.roomy = if may_raise && load <= 0.58 && window.uncertain <= window.frames / 10 { self.roomy.saturating_add(1) } else { 0 };

        if let Some(trial) = &mut self.trial {
            trial.since.add(&window);
            if trial.since.windows >= DOWN {
                let (before, since) = (trial.before, trial.since);
                // With a frame inside its budget, or with the card still the longer of the two, the step was right.
                let useless = since.frame() > budget * 1.05 && since.frame() > before * (1.0 - WORTH) && since.cpu > since.gpu;
                if !useless {
                    self.trial = None;
                } else if may_raise {
                    self.ceiling = level + 1;
                    self.returned = true;
                    return self.step(level + 1);
                } else {
                    trial.since = Sum::default();
                }
            }
        }

        let up = if self.first { FIRST_UP } else { UP };
        if self.slow.windows >= DOWN && level > 0 {
            // A tier that has proved too costly stays out of reach for this Automatic session.
            self.ceiling = level - 1;
            let trial = Trial { before: self.slow.frame(), since: Sum::default() };
            let (mut after, next) = self.step(level - 1);
            after.trial = (!after.returned).then_some(trial);
            (after, next)
        } else if self.roomy >= up && level < self.ceiling {
            self.step(level + 1)
        } else {
            (self, None)
        }
    }

    fn step(mut self, next: usize) -> (Self, Option<usize>) {
        (self.slow, self.roomy, self.settle, self.first, self.trial) = (Sum::default(), 0, SETTLE, false, None);
        (self, Some(next))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(
        mut state: Auto,
        mut tier: usize,
        budget: f32,
        (frames, may_raise): (usize, bool),
        sample: impl Fn(usize, usize) -> Sample,
    ) -> (Auto, usize, Vec<(usize, usize)>) {
        let mut steps = Vec::new();
        for n in 0..frames {
            let (after, step) = state.frame(tier, sample(n, tier), budget, may_raise);
            state = after;
            if let Some(step) = step {
                tier = step;
                steps.push((n, tier));
            }
        }
        (state, tier, steps)
    }

    fn work(elapsed: f32, cpu: f32, gpu: f32) -> Sample {
        Sample { elapsed, cpu, gpu: Some(gpu) }
    }

    #[test]
    fn fast_and_slow_machines_choose_high_and_low() {
        let (_, tier, steps) = run(Auto::default(), 1, SMOOTH, (1800, true), |_, _| work(17.0, 4.0, 7.0));
        assert_eq!(tier, 2);
        assert!(steps[0].0 > 1000);
        let (_, tier, steps) = run(Auto::default(), 2, SMOOTH, (1800, true), |_, _| work(33.0, 3.0, 20.0));
        assert_eq!(steps.iter().map(|s| s.1).collect::<Vec<_>>(), [1, 0]);
        assert_eq!(tier, 0);
        assert!((steps[1].0 - steps[0].0) as f32 * 33.0 > SETTLE);
    }

    #[test]
    fn a_slow_processor_keeps_its_picture() {
        for (cpu, gpu) in [(20.0, Some(3.0)), (20.0, Some(15.5)), (20.0, Some(19.0)), (20.0, None), (60.0, Some(40.0))] {
            for tier in 0..QUALITIES.len() {
                let (_, _, steps) = run(Auto::default(), tier, SMOOTH, (4000, true), |_, _| Sample { elapsed: cpu + 4.0, cpu, gpu });
                assert!(steps.is_empty(), "{cpu} and {gpu:?} at {tier}: {steps:?}");
            }
        }
    }

    /// The card is a little slower than the processor at High, and a step down leaves the frame as long as the processor's work.
    #[test]
    fn a_step_down_that_brought_nothing_is_taken_back_once() {
        let near = |_, tier| if tier == 2 { work(21.0, 20.0, 20.5) } else { work(20.5, 20.0, 12.0) };
        let (state, tier, steps) = run(Auto::default(), 2, SMOOTH, (60_000, true), near);
        assert_eq!(steps.iter().map(|s| s.1).collect::<Vec<_>>(), [1, 2], "and then it stays");
        // Later the card is clearly the limit. That step is the last word, whatever comes after it.
        let (state, tier, steps) = run(state, tier, SMOOTH, (2000, true), |_, tier| work(30.0, 12.0, [10.0, 14.0, 30.0][tier]));
        assert_eq!((tier, steps.len()), (1, 1));
        assert!(run(state, tier, SMOOTH, (60_000, true), near).2.is_empty());
    }

    #[test]
    fn a_step_down_is_not_taken_back_in_a_mission_but_after_it() {
        let near = |_, tier| if tier == 2 { work(21.0, 20.0, 20.5) } else { work(20.5, 20.0, 12.0) };
        let (state, tier, steps) = run(Auto::default(), 2, SMOOTH, (3000, false), near);
        assert_eq!((tier, steps.len()), (1, 1));
        assert_eq!(run(state, tier, SMOOTH, (600, true), near).1, 2);
    }

    #[test]
    fn a_step_down_that_helped_the_card_stays() {
        // Shorter frames; frames as long as before at the display's rate; and a card that is still the limit.
        for (elapsed, cpu, gpu) in [([20.0, 22.0, 30.0], 19.0, [10.0, 14.0, 30.0]), ([16.7; 3], 15.8, [9.0, 12.0, 16.0])] {
            let (_, tier, steps) = run(Auto::default(), 2, SMOOTH, (30_000, true), |_, tier| work(elapsed[tier], cpu, gpu[tier]));
            assert_eq!((tier, steps.len()), (1, 1), "{steps:?}");
        }
        let (_, tier, _) = run(Auto::default(), 2, SMOOTH, (30_000, true), |_, _| work(33.0, 16.0, 30.0));
        assert_eq!(tier, 0);
    }

    #[test]
    fn work_near_the_middle_of_the_budget_keeps_each_tier() {
        for tier in 0..QUALITIES.len() {
            assert!(run(Auto::default(), tier, SMOOTH, (6000, true), |_, _| work(17.0, 11.0, 14.0)).2.is_empty());
        }
    }

    #[test]
    fn a_single_hitch_does_not_change_the_tier() {
        let (_, tier, steps) =
            run(Auto::default(), 1, SMOOTH, (6000, true), |n, _| if n == 800 { work(900.0, 900.0, 900.0) } else { work(17.0, 12.0, 13.0) });
        assert!(steps.is_empty());
        assert_eq!(tier, 1);
    }

    #[test]
    fn failed_promotion_stays_reversed_even_with_room_on_the_lower_tier() {
        let (_, tier, steps) =
            run(Auto::default(), 1, SMOOTH, (36_000, true), |_, tier| if tier == 2 { work(33.0, 5.0, 23.0) } else { work(17.0, 5.0, 6.0) });
        assert_eq!(steps.iter().map(|s| s.1).collect::<Vec<_>>(), [2, 1]);
        assert_eq!(tier, 1);
    }

    #[test]
    fn equal_cadence_can_hide_either_fast_or_slow_work_at_a_cap() {
        for budget in [SMOOTH, 1000.0 / 30.0] {
            let (_, fast, _) = run(Auto::default(), 1, budget, (2400, true), |_, _| work(budget, 3.0, budget * 0.5));
            let (_, full, _) = run(Auto::default(), 1, budget, (2400, true), |_, _| work(budget, 3.0, budget * 0.96));
            assert_eq!((fast, full), (2, 0), "{budget} ms");
        }
    }

    #[test]
    fn cpu_only_can_measure_headroom_under_a_cap_but_waits_on_unclear_cadence() {
        let sample = |elapsed| Sample { elapsed, cpu: 5.0, gpu: None };
        assert_eq!(run(Auto::default(), 1, SMOOTH, (2400, true), |_, _| sample(17.0)).1, 2);
        assert_eq!(run(Auto::default(), 1, SMOOTH, (2400, true), |_, _| sample(33.4)).1, 1);
        assert_eq!(run(Auto::default(), 1, 1000.0 / 30.0, (2400, true), |_, _| sample(33.4)).1, 2);
    }

    #[test]
    fn a_mission_allows_relief_but_defers_increases() {
        let fast = |_, _| work(17.0, 4.0, 7.0);
        let slow = |_, _| work(33.0, 4.0, 23.0);
        let (state, tier, steps) = run(Auto::default(), 1, SMOOTH, (3000, false), fast);
        assert!(steps.is_empty());
        assert_eq!(tier, 1);
        assert!(run(state, tier, SMOOTH, (10, true), fast).2.is_empty(), "a fresh stretch of headroom is needed");
        assert_eq!(run(state, tier, SMOOTH, (1800, true), fast).1, 2);
        assert_eq!(run(Auto::default(), 2, SMOOTH, (1800, false), slow).1, 0);
    }

    #[test]
    fn interruptions_drop_the_streak_and_allow_time_to_settle() {
        let (mut state, _, _) = run(Auto::default(), 1, SMOOTH, (380, true), |_, _| work(33.0, 4.0, 24.0));
        assert!(state.slow.windows >= 4);
        state.suspend();
        let (_, tier, steps) = run(state, 1, SMOOTH, (160, true), |_, _| work(33.0, 4.0, 24.0));
        assert!(steps.is_empty());
        assert_eq!(tier, 1);
    }
}
