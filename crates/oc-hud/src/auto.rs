//! Automatic picture quality. The caller supplies active frame time and work measurements, in milliseconds.

use crate::settings::QUALITIES;

/// Target up to 60 frames a second on an uncapped display.
pub const SMOOTH: f32 = 1000.0 / 60.0;
const SETTLE: f32 = 8_000.0;
const RESUME: f32 = 2_000.0;
const DOWN: u8 = 5;
const FIRST_UP: u8 = 12;
const UP: u8 = 40;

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
    work: f32,
    uncertain: u32,
}

/// The decision uses only its previous state, the current tier and the supplied measurements.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct Auto {
    window: Window,
    slow: u8,
    roomy: u8,
    settle: f32,
    ceiling: usize,
    first: bool,
}

impl Default for Auto {
    fn default() -> Self {
        Self { window: Window::default(), slow: 0, roomy: 0, settle: SETTLE, ceiling: QUALITIES.len() - 1, first: true }
    }
}

impl Auto {
    /// Discard evidence across a period in which changes are disallowed.
    pub fn suspend(&mut self) {
        self.window = Window::default();
        (self.slow, self.roomy) = (0, 0);
        self.settle = self.settle.max(RESUME);
    }

    /// Advance the decision by one active frame. Only an increase requires `may_raise`.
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
        self.window.elapsed += elapsed;
        self.window.frames += 1;
        self.window.work += work;
        self.window.uncertain += u32::from(gpu.is_none() && sample.elapsed > budget * 1.15);
        if self.window.elapsed < 1000.0 {
            return (self, None);
        }
        let window = std::mem::take(&mut self.window);
        let load = window.work / (budget * window.frames as f32);
        self.slow = if load >= 0.9 { self.slow.saturating_add(1) } else { 0 };
        self.roomy = if may_raise && load <= 0.58 && window.uncertain <= window.frames / 10 { self.roomy.saturating_add(1) } else { 0 };

        let up = if self.first { FIRST_UP } else { UP };
        let next = if self.slow >= DOWN && level > 0 {
            // A tier that has proved too costly stays out of reach for this Automatic session.
            self.ceiling = level - 1;
            level - 1
        } else if self.roomy >= up && level < self.ceiling {
            level + 1
        } else {
            return (self, None);
        };
        (self.slow, self.roomy, self.settle, self.first) = (0, 0, SETTLE, false);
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
        for (cpu, gpu) in [(20.0, 3.0), (3.0, 20.0)] {
            let (_, tier, steps) = run(Auto::default(), 2, SMOOTH, (1800, true), |_, _| work(33.0, cpu, gpu));
            assert_eq!(steps.iter().map(|s| s.1).collect::<Vec<_>>(), [1, 0]);
            assert_eq!(tier, 0);
            assert!((steps[1].0 - steps[0].0) as f32 * 33.0 > SETTLE);
        }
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
        assert!(state.slow >= 4);
        state.suspend();
        let (_, tier, steps) = run(state, 1, SMOOTH, (160, true), |_, _| work(33.0, 4.0, 24.0));
        assert!(steps.is_empty());
        assert_eq!(tier, 1);
    }
}
