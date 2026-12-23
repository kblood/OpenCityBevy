//! CHANGED for the Amiga: new. Which systems were running while a round of the game took very long, kept in memory until
//! somebody asks. A round has many hundred systems and reading the clock is slow there, so it is read at every 64th of
//! them, and what took long is told as "from this system to before that one".

use crate::system::ScheduleSystem;
use alloc::{format, string::String, vec::Vec};
use bevy_utils::prelude::DebugName;
use core::{
    mem::take,
    sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed},
    time::Duration,
};
use std::{sync::Mutex, time::Instant};

/// Systems from one look at the clock to the next.
const STRETCH: u32 = 64;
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

/// What one system took since `count`, in nanoseconds, without the systems that ran inside it.
struct Row {
    name: DebugName,
    ran: u32,
    took: u64,
    most: u64,
    /// The rounds it was left out of, by its conditions or because there was nothing to do, and what finding that out took.
    out: u32,
    out_took: u64,
}

/// Whether every system is timed: two looks at the clock for each, so only for measuring.
static TIMED: AtomicBool = AtomicBool::new(false);
static ROWS: Mutex<(Vec<Row>, u64)> = Mutex::new((Vec::new(), 0));

/// Enters the systems of a schedule in the list, and tells where they begin in it.
pub(super) fn enter<'a>(systems: impl Iterator<Item = &'a ScheduleSystem>) -> usize {
    let Ok(mut rows) = ROWS.lock() else { return 0 };
    let first = rows.0.len();
    rows.0.extend(systems.map(|s| Row { name: s.name(), ran: 0, took: 0, most: 0, out: 0, out_took: 0 }));
    first
}

/// Times one system from here to where it is dropped.
pub(super) struct Timer(Option<(usize, Instant, u64)>, pub(super) bool);

#[inline]
pub(super) fn timer(row: usize) -> Timer {
    Timer(if TIMED.load(Relaxed) { started(row) } else { None }, false)
}

#[cold]
#[inline(never)]
fn started(row: usize) -> Option<(usize, Instant, u64)> {
    let inside = take(&mut ROWS.lock().ok()?.1);
    Some((row, Instant::now(), inside))
}

impl Drop for Timer {
    #[inline]
    fn drop(&mut self) {
        if let Some(from) = self.0.take() {
            ended(from, self.1);
        }
    }
}

#[cold]
#[inline(never)]
fn ended((row, since, before): (usize, Instant, u64), ran: bool) {
    let all = since.elapsed().as_nanos() as u64;
    let Ok(mut rows) = ROWS.lock() else { return };
    let own = all.saturating_sub(rows.1);
    // For the system around this one, all of it is somebody else's.
    rows.1 = before + all;
    if let Some(r) = rows.0.get_mut(row) {
        if ran {
            r.ran += 1;
            r.took += own;
            r.most = r.most.max(own);
        } else {
            r.out += 1;
            r.out_took += own;
        }
    }
}

/// Times every system from now on.
pub fn count() {
    if let Ok(mut rows) = ROWS.lock() {
        rows.0.iter_mut().for_each(|r| *r = Row { name: r.name.clone(), ran: 0, took: 0, most: 0, out: 0, out_took: 0 });
    }
    TIMED.store(true, Relaxed);
}

/// The times since `count`, the largest first, and stops timing. `None` if nobody asked for them.
pub fn times() -> Option<String> {
    if !TIMED.swap(false, Relaxed) {
        return None;
    }
    let began = Instant::now();
    (0..1000).for_each(|_| drop(core::hint::black_box(started(0))));
    let look = began.elapsed().as_nanos() / 1000;
    let mut rows = take(&mut ROWS.lock().ok()?.0);
    rows.retain(|r| r.ran + r.out > 0);
    rows.sort_by_key(|r| core::cmp::Reverse(r.took + r.out_took));
    let mut text =
        format!("times of the systems; one look at the clock takes {look} ns\nran, ms in all, most us, left out, ms in all, name\n");
    for r in rows {
        let ms = |n: u64| n as f64 / 1e6;
        text += &format!("{} {:.2} {} {} {:.2} {}\n", r.ran, ms(r.took), r.most / 1000, r.out, ms(r.out_took), r.name);
    }
    Some(text)
}
