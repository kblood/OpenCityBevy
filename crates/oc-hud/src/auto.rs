//! Automatic picture quality. The caller supplies active frame time and work measurements, in milliseconds.
//!
//! Where the graphics card is the limit, a plainer picture helps, and the quality goes down a step at a time. Where the processor is
//! the limit, or nobody can tell, it may help: Low has fewer people and cars. So Low is tried, and kept only if frames get clearly
//! shorter.

use crate::settings::QUALITIES;

/// Target up to 60 frames a second on an uncapped display.
pub const SMOOTH: f32 = 1000.0 / 60.0;
const SETTLE: f32 = 8_000.0;
const RESUME: f32 = 2_000.0;
/// People and cars leave only where nobody sees them, so what Low brings shows late.
const EMPTIES: f32 = 25_000.0;
/// Windows of a second each.
const DOWN: u8 = 5;
const FIRST_UP: u8 = 12;
const UP: u8 = 40;
/// So long the load has to be gone before the one way back up from a Low that had been tried and kept: the card needs no more than
/// this part of the budget, and the processor no more than this or than so much of what it needed before Low. A processor with little
/// to do slows its clock down, so the same work takes longer there; never more than this part of the budget all the same. It is a try,
/// and the other rules take it back if they have to. A single busy window costs so many calm ones, not all of them.
const LATE_UP: u8 = 120;
const CALM: f32 = 0.7;
const GONE: f32 = 0.6;
const NEARLY: f32 = 0.85;
const BUSY: u8 = 10;
/// So many windows before a trial are compared with as many after it, by their medians.
const LONG: usize = 15;
/// A trial of Low is kept if frames get shorter by this part. The same street twice differs by up to 6 % on a slow computer. Low brings
/// 14 to 20 % where all of the load shrinks with the people and cars, and 6 to 9 % where most of it does not.
const GAIN: f32 = 0.12;
/// A step down for the card is taken back if it brings less than this and the processor is the limit then.
const WORTH: f32 = 0.05;
/// In parts of the budget: frames that long are fine; these are too slow; and these also if nobody can tell what the card does (a
/// display with 50 pictures a second is no slow computer).
const FINE: f32 = 1.05;
const TOO_SLOW: f32 = 1.1;
const TOO_SLOW_UNSEEN: f32 = 1.3;
/// After a step that brought nothing: frames have to be so much longer than then before Low is tried again, and the card has to take
/// so much longer than the processor before the quality goes down for it.
const HEAVIER: f32 = 1.4;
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
    work: f32,
    cpu: f32,
    gpu: f32,
    uncertain: u32,
}

/// Windows in a row: what a frame took in each of the last ones, and the work in all of them.
#[derive(Clone, Copy, Debug, Default)]
struct Stretch {
    windows: usize,
    frames: [f32; LONG],
    cpu: f32,
    gpu: f32,
}
impl Stretch {
    fn add(&mut self, window: &Window) {
        self.frames[self.windows % LONG] = window.elapsed / window.frames as f32;
        self.windows += 1;
        self.cpu += window.cpu / window.frames as f32;
        self.gpu += window.gpu / window.frames as f32;
    }

    fn median(&self) -> f32 {
        let mut frames = self.frames;
        let frames = &mut frames[..self.windows.min(LONG)];
        frames.sort_by(f32::total_cmp);
        frames.get(frames.len() / 2).copied().unwrap_or(0.0)
    }

    /// What the processor needed for a frame.
    fn mean_cpu(&self) -> f32 {
        self.cpu / self.windows.max(1) as f32
    }
}

/// A step down that still has to show what it is good for.
#[derive(Clone, Copy, Debug)]
struct Trial {
    /// It was made for the card, which it nearly always helps.
    card: bool,
    from: usize,
    ceiling: usize,
    /// What a frame took before it, and what the processor needed for one.
    before: f32,
    cpu: f32,
    since: Stretch,
}
impl Trial {
    fn is_useless(&self, budget: f32) -> bool {
        let after = self.since.median();
        let gain = if self.card { WORTH } else { GAIN };
        after > budget * FINE && after > self.before * (1.0 - gain) && !(self.card && self.since.gpu >= self.since.cpu)
    }
}

/// The decision uses only its previous state, the current tier and the supplied measurements.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct Auto {
    window: Window,
    /// Windows in a row in which the card was the limit, and in which frames were too slow for whatever reason.
    card: Stretch,
    slow: Stretch,
    roomy: u8,
    calm: u8,
    settle: f32,
    ceiling: usize,
    first: bool,
    trial: Option<Trial>,
    /// What a frame took before the last step that was taken back.
    refused: Option<f32>,
    /// The ceiling from before Low was tried and kept and what the processor needed then, as long as the way back is open; and whether
    /// it has been taken.
    back: Option<(usize, f32)>,
    been_back: bool,
}

impl Default for Auto {
    fn default() -> Self {
        Self {
            window: Window::default(),
            card: Stretch::default(),
            slow: Stretch::default(),
            roomy: 0,
            calm: 0,
            settle: SETTLE,
            ceiling: QUALITIES.len() - 1,
            first: true,
            trial: None,
            refused: None,
            back: None,
            been_back: false,
        }
    }
}

impl Auto {
    /// Discard evidence across a period in which changes are disallowed.
    pub fn suspend(&mut self) {
        self.window = Window::default();
        (self.card, self.slow, self.roomy, self.calm) = (Stretch::default(), Stretch::default(), 0, 0);
        if let Some(trial) = &mut self.trial {
            trial.since = Stretch::default();
        }
        self.settle = self.settle.max(RESUME);
    }

    /// Whether the present tier is Low only to see if that helps.
    pub fn is_trying(&self) -> bool {
        self.trial.is_some_and(|t| !t.card)
    }

    /// Advance the decision by one active frame. Only an increase requires `may_raise`.
    /// Returns the new state and a tier only when it should change.
    pub fn frame(mut self, level: usize, sample: Sample, budget: f32, may_raise: bool) -> (Self, Option<usize>) {
        if !sample.elapsed.is_finite() || sample.elapsed <= 0.0 || !sample.cpu.is_finite() {
            return (self, None);
        }
        if !may_raise {
            (self.roomy, self.calm) = (0, 0);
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
        self.window.cpu += sample.cpu.clamp(0.0, 100.0);
        self.window.gpu += gpu.unwrap_or(0.0).min(100.0);
        self.window.uncertain += u32::from(gpu.is_none() && sample.elapsed > budget * 1.15);
        if self.window.elapsed < 1000.0 {
            return (self, None);
        }
        self.decide(level, budget, may_raise)
    }

    /// At the end of a window.
    fn decide(mut self, level: usize, budget: f32, may_raise: bool) -> (Self, Option<usize>) {
        let window = std::mem::take(&mut self.window);
        let load = window.work / (budget * window.frames as f32);
        let frame = window.elapsed / (budget * window.frames as f32);
        let limit = if self.refused.is_some() { window.cpu * CLEARLY } else { window.cpu };
        let is_card = load >= 0.9 && window.gpu >= limit;
        let is_slow = frame > TOO_SLOW && (load >= 0.9 || window.gpu <= 0.0 && frame > TOO_SLOW_UNSEEN);
        for (stretch, goes_on) in [(&mut self.card, is_card), (&mut self.slow, is_slow)] {
            if goes_on {
                stretch.add(&window);
            } else {
                *stretch = Stretch::default();
            }
        }
        let is_steady = may_raise && window.uncertain <= window.frames / 10;
        self.roomy = if is_steady && load <= 0.58 { self.roomy.saturating_add(1) } else { 0 };
        let is_gone = self.back.is_some_and(|(_, cpu)| {
            let frames = window.frames as f32;
            window.gpu <= budget * CALM * frames && window.cpu <= (cpu * GONE).clamp(budget * CALM, budget * NEARLY) * frames
        });
        self.calm = if is_steady && is_gone { self.calm.saturating_add(1) } else { self.calm.saturating_sub(BUSY) };

        if self.card.windows >= usize::from(DOWN) && level > 0 {
            let before = self.card.median();
            let (cpu, since) = (self.card.mean_cpu(), Stretch::default());
            let trial = Trial { card: true, from: level, ceiling: self.ceiling, before, cpu, since };
            // A tier that has proved too costly stays out of reach for this Automatic session.
            self.ceiling = level - 1;
            let trial = self.refused.is_none().then_some(trial);
            return self.step(level - 1, trial);
        }
        if let Some(mut trial) = self.trial.take() {
            trial.since.add(&window);
            if trial.since.windows < LONG {
                self.trial = Some(trial);
            } else if !trial.is_useless(budget) {
                if !trial.card && !self.been_back {
                    self.back = Some((trial.ceiling, trial.cpu));
                }
            } else if may_raise {
                (self.refused, self.ceiling) = (Some(trial.before), trial.ceiling);
                return self.step(trial.from, None);
            } else {
                trial.since = Stretch::default();
                self.trial = Some(trial);
            }
            return (self, None);
        }
        let before = self.slow.median();
        if self.slow.windows >= LONG && level > 0 && self.refused.is_none_or(|then| before >= then * HEAVIER) {
            let (cpu, since) = (self.slow.mean_cpu(), Stretch::default());
            let trial = Trial { card: false, from: level, ceiling: self.ceiling, before, cpu, since };
            self.ceiling = 0;
            let (mut after, next) = self.step(0, Some(trial));
            after.settle = EMPTIES;
            return (after, next);
        }
        let up = if self.first { FIRST_UP } else { UP };
        if self.roomy >= up && level < self.ceiling {
            return self.step(level + 1, None);
        }
        if self.calm >= LATE_UP
            && let Some((ceiling, _)) = self.back.take_if(|(ceiling, _)| level < *ceiling)
        {
            (self.ceiling, self.been_back) = (ceiling, true);
            return self.step(level + 1, None);
        }
        (self, None)
    }

    fn step(mut self, next: usize, trial: Option<Trial>) -> (Self, Option<usize>) {
        (self.card, self.slow, self.roomy, self.calm) = (Stretch::default(), Stretch::default(), 0, 0);
        (self.settle, self.first, self.trial) = (SETTLE, false, trial);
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
        assert_eq!(tiers(&steps), [1, 0]);
        assert_eq!(tier, 0);
        assert!((steps[1].0 - steps[0].0) as f32 * 33.0 > SETTLE);
    }

    /// The rule for the card as it was before anything was tried: five windows down, twelve and then forty up.
    #[test]
    fn where_the_card_is_the_limit_every_step_is_as_it_always_was() {
        for seed in 0..12 {
            // The load of a tier changes every half minute.
            let gpu = |n: usize, tier: usize| [0.5, 0.8, 1.0][tier] * (6.0 + (jumble(seed * 977 + n / 1800) % 20) as f32);
            let sample = |n: usize, tier: usize| work(gpu(n, tier).max(SMOOTH), gpu(n, tier) * 0.7, gpu(n, tier));
            let (mut tier, mut ceiling, mut first, mut expected) = (1, 2, true, vec![]);
            let (mut settle, mut window, mut slow, mut roomy) = (SETTLE, (0.0, 0, 0.0), 0, 0);
            for n in 0..40_000 {
                let s = sample(n, tier);
                if settle > 0.0 {
                    settle -= s.elapsed;
                    continue;
                }
                window = (window.0 + s.elapsed, window.1 + 1, window.2 + s.gpu.unwrap().min(SMOOTH * 2.0));
                if window.0 < 1000.0 {
                    continue;
                }
                let load = window.2 / (SMOOTH * window.1 as f32);
                window = (0.0, 0, 0.0);
                (slow, roomy) = (if load >= 0.9 { slow + 1 } else { 0 }, if load <= 0.58 { roomy + 1 } else { 0 });
                if slow >= 5 && tier > 0 {
                    ceiling = tier - 1;
                    tier -= 1;
                } else if roomy >= if first { 12 } else { 40 } && tier < ceiling {
                    tier += 1;
                } else {
                    continue;
                }
                expected.push((n, tier));
                (slow, roomy, settle, first) = (0, 0, SETTLE, false);
            }
            assert_eq!(run(Auto::default(), 1, SMOOTH, (40_000, true), sample).2, expected, "seed {seed}");
        }
    }

    fn tiers(steps: &[(usize, usize)]) -> Vec<usize> {
        steps.iter().map(|s| s.1).collect()
    }

    fn jumble(n: usize) -> usize {
        let n = (n as u64 ^ 0x9e37_79b9).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        (n ^ (n >> 29)) as usize
    }

    /// A computer whose processor is the limit: what a frame takes at Low, Middle and High.
    fn processor(frame: [f32; 3]) -> impl Fn(usize, usize) -> Sample + Copy {
        move |_, tier| work(frame[tier], frame[tier] - 1.0, [5.0, 7.0, 8.0][tier])
    }

    #[test]
    fn a_slow_processor_keeps_low_if_that_helps_clearly() {
        for from in [1, 2] {
            let (_, tier, steps) = run(Auto::default(), from, SMOOTH, (60_000, true), processor([20.0, 23.5, 25.0]));
            assert_eq!((tier, tiers(&steps)), (0, vec![0]), "from {from}");
        }
    }

    #[test]
    fn a_trial_waits_until_the_city_is_emptier() {
        // Twenty seconds after the step the frames are as long as they will be at Low.
        let later = |n: usize, tier: usize| {
            let frame = if tier > 0 { 23.0 } else { 23.0 - 4.5 * ((n as f32 - 1000.0) / 1000.0).clamp(0.0, 1.0) };
            work(frame, frame - 1.0, 8.0)
        };
        assert_eq!(tiers(&run(Auto::default(), 2, SMOOTH, (30_000, true), later).2), [0]);
    }

    #[test]
    fn a_trial_that_brought_little_is_taken_back_and_not_repeated() {
        let (state, tier, steps) = run(Auto::default(), 2, SMOOTH, (60_000, true), processor([22.4, 23.6, 23.8]));
        assert_eq!((tier, tiers(&steps)), (2, vec![0, 2]));
        assert!(!state.is_trying());
        let (state, tier, steps) = run(state, tier, SMOOTH, (30_000, true), processor([28.0, 29.0, 30.0]));
        assert_eq!((tier, steps.len()), (2, 0), "not much more than before");
        let (_, _, steps) = run(state, tier, SMOOTH, (30_000, true), processor([34.0, 35.0, 36.0]));
        assert_eq!(tiers(&steps), [0, 2], "another load gets another trial");
    }

    #[test]
    fn a_few_bad_seconds_do_not_decide_a_trial() {
        let hitches = |every: usize| {
            move |n: usize, _: usize| if (n / 40).is_multiple_of(every) { work(60.0, 59.0, 8.0) } else { work(24.0, 23.0, 8.0) }
        };
        assert_eq!(tiers(&run(Auto::default(), 2, SMOOTH, (6000, true), hitches(10)).2), [0, 2]);
    }

    #[test]
    fn a_trial_ends_in_a_mission_only_if_it_helped() {
        let little = processor([22.4, 23.6, 23.8]);
        let (state, tier, steps) = run(Auto::default(), 2, SMOOTH, (6000, false), little);
        assert_eq!((tier, tiers(&steps), state.is_trying()), (0, vec![0], true));
        assert_eq!(run(state, tier, SMOOTH, (1500, true), little).1, 2, "after it the old quality is back");
        let (state, tier, _) = run(Auto::default(), 2, SMOOTH, (6000, false), processor([20.0, 23.5, 25.0]));
        assert_eq!((tier, state.is_trying()), (0, false));
    }

    #[test]
    fn without_a_view_of_the_card_low_is_tried_and_judged_by_the_frames() {
        let unseen = |frame: [f32; 3]| move |_: usize, tier: usize| Sample { elapsed: frame[tier], cpu: 6.0, gpu: None };
        assert_eq!(tiers(&run(Auto::default(), 2, SMOOTH, (4000, true), unseen([17.0, 25.0, 33.0])).2), [0]);
        assert_eq!(tiers(&run(Auto::default(), 2, SMOOTH, (60_000, true), unseen([33.3; 3])).2), [0, 2], "a display with 30 a second");
        assert!(run(Auto::default(), 2, SMOOTH, (60_000, true), unseen([20.0; 3])).2.is_empty(), "a display with 50 a second");
        // With a view of the card such a display is no reason for anything.
        assert!(run(Auto::default(), 2, SMOOTH, (60_000, true), |_, _| work(33.3, 6.0, 7.0)).2.is_empty());
    }

    #[test]
    fn a_fast_computer_comes_back_once_from_a_load_that_passed() {
        let load = |until: usize| move |n: usize, _: usize| if n < until { work(26.0, 25.0, 4.0) } else { work(17.0, 4.0, 4.0) };
        let (state, tier, steps) = run(Auto::default(), 2, SMOOTH, (20_000, true), load(1300));
        assert_eq!((tier, tiers(&steps)), (2, vec![0, 1, 2]));
        assert!((steps[1].0 - steps[0].0) as f32 * 17.0 > 120_000.0, "not before it has been quiet for long");
        let (_, tier, steps) = run(state, tier, SMOOTH, (60_000, true), load(1000));
        assert_eq!((tier, tiers(&steps)), (0, vec![0]), "a second time it stays");
    }

    #[test]
    fn a_busy_second_now_and_then_does_not_hold_the_way_back_up() {
        let load = |pause: usize| {
            move |n: usize, _: usize| match n {
                0..1300 => work(26.0, 25.0, 4.0),
                _ if n % pause < 120 => work(17.0, 15.5, 4.0),
                _ => work(17.0, 11.0, 4.0),
            }
        };
        assert_eq!(tiers(&run(Auto::default(), 2, SMOOTH, (90_000, true), load(1800)).2), [0, 1], "one in half a minute");
        assert_eq!(tiers(&run(Auto::default(), 2, SMOOTH, (30_000, true), load(420)).2), [0], "one in seven seconds");
    }

    #[test]
    fn a_processor_that_slows_its_clock_down_is_seen_to_be_idle_again() {
        // An Intel HD 620 at 60 frames a second: work of 8 ms takes 10 to 14 there. The load before took 22.
        let load = |idle: f32| {
            move |n: usize, tier: usize| {
                let gpu = [9.5, 14.5, 16.2][tier];
                if n < 3000 { work([17.5, 21.0, 22.9][tier], [16.8, 20.0, 21.9][tier], gpu) } else { work(16.7, idle, gpu) }
            }
        };
        assert_eq!(tiers(&run(Auto::default(), 2, SMOOTH, (30_000, true), load(12.5)).2), [0, 1]);
        assert_eq!(tiers(&run(Auto::default(), 2, SMOOTH, (30_000, true), load(14.5)).2), [0], "still at work");
    }

    #[test]
    fn a_slow_card_gets_its_middle_back_after_a_load_that_passed() {
        // An Intel HD 620: at Low its card is busy for 60 % of the budget, which is not enough room for an ordinary step up.
        let load = |until: usize, middle: f32| {
            move |n: usize, tier: usize| {
                let gpu = [10.0, middle, 16.5][tier];
                if n < until { work([20.0, 24.0, 24.0][tier], [19.0, 23.0, 23.0][tier], gpu) } else { work(gpu + 1.0, 8.0, gpu) }
            }
        };
        assert_eq!(tiers(&run(Auto::default(), 1, SMOOTH, (60_000, true), load(3000, 14.5)).2), [0, 1]);
        assert_eq!(tiers(&run(Auto::default(), 1, SMOOTH, (90_000, true), load(3000, 15.5)).2), [0, 1, 0], "too much for it, once");
    }

    #[test]
    fn a_step_for_the_card_is_taken_back_only_where_the_processor_is_the_limit() {
        // The card is a little slower than the processor at High, and then a frame lasts as long as the processor's work.
        let near = |_, tier| if tier == 2 { work(21.0, 20.0, 20.5) } else { work(20.5, 20.0, 12.0) };
        let (state, tier, steps) = run(Auto::default(), 2, SMOOTH, (60_000, true), near);
        assert_eq!((tier, tiers(&steps)), (2, vec![1, 2]));
        // Later the card is clearly the limit, and that step stays.
        let (state, tier, _) = run(state, tier, SMOOTH, (2000, true), |_, tier| work(30.0, 12.0, [10.0, 14.0, 30.0][tier]));
        assert_eq!(tier, 1);
        assert!(run(state, tier, SMOOTH, (60_000, true), near).2.is_empty());
        // Shorter frames, and frames as long as before at the display's rate.
        for (elapsed, cpu, gpu) in [([17.0, 17.3, 30.0], 15.8, [10.0, 14.0, 30.0]), ([16.7; 3], 15.8, [9.0, 12.0, 16.0])] {
            let (_, tier, steps) = run(Auto::default(), 2, SMOOTH, (30_000, true), |_, tier| work(elapsed[tier], cpu, gpu[tier]));
            assert_eq!((tier, steps.len()), (1, 1), "{steps:?}");
        }
    }

    #[test]
    fn whatever_the_load_does_the_quality_does_not_swing() {
        for seed in 0..8 {
            let sample = |n: usize, tier: usize| {
                let roll = jumble(seed * 7919 + n / 2500);
                let (cpu, gpu) = (3.0 + (roll % 35) as f32, 3.0 + (roll / 64 % 25) as f32);
                let (cpu, gpu) = (cpu * [0.85, 0.95, 1.0][tier], gpu * [0.6, 0.85, 1.0][tier]);
                work(cpu.max(gpu).max(SMOOTH) + 0.5, cpu, gpu)
            };
            let (_, _, steps) = run(Auto::default(), 1, SMOOTH, (100_000, true), sample);
            assert!(steps.len() <= 7, "seed {seed}: {} steps in half an hour", steps.len());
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
        assert!(state.card.windows >= 4);
        state.suspend();
        let (_, tier, steps) = run(state, 1, SMOOTH, (160, true), |_, _| work(33.0, 4.0, 24.0));
        assert!(steps.is_empty());
        assert_eq!(tier, 1);
    }
}
