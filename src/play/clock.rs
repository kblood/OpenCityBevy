//! How much all threads work and how fast the processor's clock runs while `frames` or `costs begin` measures. A small laptop slows down
//! when it gets warm or when the graphics card takes its share of the power, and then every part of the game takes twice as long at once:
//! that is no fault of any part.

use crate::long;
use oc_platform::time::Instant;
use std::{path::PathBuf, time::Duration};

/// So often it is looked at; a look costs some tens of microseconds.
const EVERY: Duration = Duration::from_millis(50);

#[derive(Default)]
pub struct Clock {
    cores: Vec<PathBuf>,
    /// Megahertz of the fastest core, a look each.
    fastest: Vec<f32>,
    last: Option<Instant>,
    held_back: [u64; 2],
    /// Milliseconds that all threads had worked when it began, and the frames since.
    worked: Option<f64>,
    frames: u32,
}

fn number(path: PathBuf) -> Option<u64> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

impl Clock {
    /// Only Linux tells it.
    pub fn begin(&mut self) {
        let all = std::fs::read_dir("/sys/devices/system/cpu").into_iter().flatten().flatten().map(|e| e.path());
        self.cores = all.filter(|core| core.join("cpufreq/scaling_cur_freq").exists()).collect();
        (self.fastest, self.last, self.held_back) = (Vec::new(), None, self.counted());
        (self.worked, self.frames) = (long::worked(), 0);
    }

    /// How often heat and how often the limit on power held the cores back since the machine was started.
    fn counted(&self) -> [u64; 2] {
        ["core_throttle_count", "core_power_limit_count"]
            .map(|what| self.cores.iter().filter_map(|core| number(core.join("thermal_throttle").join(what))).sum())
    }

    /// Once a frame.
    pub fn look(&mut self) {
        self.frames += 1;
        let now = Instant::now();
        if self.cores.is_empty() || self.last.is_some_and(|last| now.duration_since(last) < EVERY) {
            return;
        }
        self.last = Some(now);
        let each = self.cores.iter().filter_map(|core| number(core.join("cpufreq/scaling_cur_freq")));
        self.fastest.extend(each.max().map(|kilohertz| kilohertz as f32 / 1000.0));
    }

    pub fn stop(&mut self, name: &str) -> String {
        let work = long::worked().zip(self.worked).map_or(String::new(), |(now, before)| {
            format!("; all threads together worked {:.2} ms a frame", (now - before) / self.frames.max(1) as f64)
        });
        let after = self.counted();
        let most = self.cores.iter().filter_map(|core| number(core.join("cpufreq/cpuinfo_max_freq"))).max().unwrap_or(0) / 1000;
        let governor = self.cores.first().and_then(|core| std::fs::read_to_string(core.join("cpufreq/scaling_governor")).ok());
        let machine = format!("{} threads of {most} MHz, {}", self.cores.len(), governor.as_deref().unwrap_or("unknown").trim());
        let held_back = [0, 1].map(|i| after[i].saturating_sub(self.held_back[i]));
        tell(name, &machine, std::mem::take(&mut self.fastest), held_back) + &work
    }
}

fn tell(name: &str, machine: &str, mut fastest: Vec<f32>, [heat, power]: [u64; 2]) -> String {
    if fastest.is_empty() {
        return format!("CLOCK {name}: this system does not tell it");
    }
    fastest.sort_by(f32::total_cmp);
    let at = |part: f32| fastest[((fastest.len() - 1) as f32 * part) as usize];
    let mean = fastest.iter().sum::<f32>() / fastest.len() as f32;
    format!(
        "CLOCK {name}: {machine}; the fastest ran at {mean:.0} MHz on average, 5 of 100 looks {:.0} or less, half {:.0}, at least {:.0}; \
         held back {heat} times by heat, {power} by the limit on power",
        at(0.05),
        at(0.5),
        at(0.0)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_is_told_with_its_slow_moments() {
        assert_eq!(tell("street", "", Vec::new(), [0, 0]), "CLOCK street: this system does not tell it");
        let mut looks = vec![3000.0; 90];
        looks.extend([1500.0; 10]);
        assert_eq!(
            tell("street", "4 threads of 3100 MHz, powersave", looks, [0, 7]),
            "CLOCK street: 4 threads of 3100 MHz, powersave; the fastest ran at 2850 MHz on average, 5 of 100 looks 1500 or less, half 3000, \
             at least 1500; held back 0 times by heat, 7 by the limit on power"
        );
    }

    #[test]
    fn a_look_too_early_is_none() {
        let mut clock = Clock::default();
        clock.look();
        assert!(clock.last.is_none() && clock.frames == 1, "nothing to look at");
        clock.cores.push("no/such/core".into());
        clock.look();
        let first = clock.last;
        clock.look();
        assert!(first.is_some() && clock.last == first && clock.fastest.is_empty());
    }
}
