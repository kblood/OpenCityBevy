//! CHANGED for the Amiga: new. Which systems were running while a round of the game took very long, kept in memory until
//! somebody asks. A round has many hundred systems and reading the clock is slow there, so it is read at every sixteenth of
//! them, and what took long is told as "from this system to before that one".

use crate::system::ScheduleSystem;
use alloc::vec::Vec;
use bevy_utils::prelude::DebugName;
use core::{
    mem::take,
    sync::atomic::{AtomicU32, Ordering::Relaxed},
    time::Duration,
};
use std::{sync::Mutex, time::Instant};

/// Systems from one look at the clock to the next.
const STRETCH: u32 = 16;
/// The longest stretches of a round that are kept, and from what length on one counts as long.
const KEPT: usize = 4;
const LONG: Duration = Duration::from_millis(20);

/// What is known of one round.
#[derive(Default)]
pub struct Round {
    /// The longest first: how long, the system it began with, and the one before which it ended.
    pub longest: Vec<(Duration, DebugName, DebugName)>,
    /// Stretches of 20 ms and more, and how many there were. One long one means one slow system; many mean a slow machine.
    pub long: u32,
    /// All stretches.
    pub all: u32,
    /// The files opened.
    pub files: Vec<&'static str>,
}

static SYSTEMS: AtomicU32 = AtomicU32::new(0);
static LOOKED: Mutex<Option<(Instant, DebugName)>> = Mutex::new(None);
static ROUND: Mutex<Round> = Mutex::new(Round { longest: Vec::new(), long: 0, all: 0, files: Vec::new() });

/// Before every system, whether it then runs or not. Only one thread runs systems.
#[inline]
pub(super) fn step(system: &ScheduleSystem) {
    let n = SYSTEMS.load(Relaxed).wrapping_add(1);
    SYSTEMS.store(n, Relaxed);
    if n % STRETCH == 0 {
        look(system.name());
    }
}

#[cold]
#[inline(never)]
fn look(name: DebugName) {
    let now = Instant::now();
    let (Ok(mut looked), Ok(mut round)) = (LOOKED.lock(), ROUND.lock()) else { return };
    round.all += 1;
    if let Some((since, first)) = looked.replace((now, name.clone())) {
        let took = now - since;
        if took >= LONG {
            round.long += 1;
            let at = round.longest.partition_point(|l| l.0 >= took);
            if at < KEPT {
                round.longest.insert(at, (took, first, name));
                round.longest.truncate(KEPT);
            }
        }
    }
}

/// Notes that a file is opened now.
pub fn file(name: &'static str) {
    if let Ok(mut round) = ROUND.lock() {
        round.files.push(name);
    }
}

/// What was noted since the last call. The stretch that runs now ends here: else what a round does last would count to the next one.
pub fn round() -> Round {
    look(DebugName::borrowed("the end of the round"));
    ROUND.lock().map(|mut r| take(&mut *r)).unwrap_or_default()
}
