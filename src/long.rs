//! One line in the log for every frame that takes longer than [`LONG`]: which part of the frame it was, and what was made, loaded,
//! saved or told in it. In every run that draws, the player's own included.
//!
//! It looks like this, with numbers made up:
//! `LONG FRAME 153 ms at 51.8: first 140.1, think 3.2; the processor worked 4 ms; 1 line told; 2 meshes new, 0 changed`
//!
//! The parts, in their order: `first` (the clock; a script's own steps), `engine` (keys, loaded files), `input` to `show` (the
//! contract's phases; `react` begins with `Contact`), `place` (Bevy's work on places and pictures), `last`, and `between`: the hand
//! over to the drawing side and the wait for it. A frame's wait for its turn ([`Pace`]) is no part of it. The processor's time is that
//! of all threads together, on Windows in steps of 16 ms: much less than the frame means that the game waited, for a disk, the card or
//! its turn on a busy machine.
//!
//! An ordinary frame pays for a dozen looks at the clock and one question to the system. What each single system took would cost
//! a tenth of a millisecond a frame, so it is told only where a script measures the `costs` ([`Timetable`]).

use crate::{core::Between, game::Loader, smoke::Pace, timetable::Timetable, warm::Shaders};
use bevy::{
    app::MainScheduleOrder,
    ecs::{
        schedule::{ScheduleLabel, SingleThreadedExecutor},
        system::SystemParam,
    },
    prelude::*,
    render::view::screenshot::Screenshot,
};
use oc_contract::{Clock, Phase, Saving};
use oc_platform::time::Instant;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Milliseconds. Nobody misses a frame that takes three times as long as the others.
pub const LONG: f32 = 50.0;
/// So many lines in one run. A machine on which every frame is long tells no more with a thousand.
const MOST: usize = 30;
/// So many parts, files and systems in a line, and the milliseconds a part or a system has to have.
const NAMES: usize = 4;
const WORTH: f32 = 1.0;

static TOLD: AtomicUsize = AtomicUsize::new(0);
/// For whoever writes a line into the log or beside it: where the output goes to a busy disk, the frame waits for it.
pub fn told() {
    TOLD.fetch_add(1, Relaxed);
}

/// Milliseconds that the threads of the program have worked together since it began, where the system tells.
pub fn worked() -> Option<f64> {
    Used::now().map(|used| used.ms)
}

/// What the whole program has had of the machine since it began.
#[derive(Clone, Copy, Debug, Default)]
struct Used {
    /// Milliseconds of all threads together.
    ms: f64,
    /// Pieces of its memory or its files that had to be read from the disk first. Only Linux tells this and the next.
    pages: i64,
    /// How often others took the place of one of its threads.
    aside: i64,
}
impl Used {
    #[cfg(all(target_os = "linux", target_pointer_width = "64"))]
    fn now() -> Option<Used> {
        // `struct rusage`: seconds and microseconds of the program and of the system in its name, then fourteen numbers. Some C
        // libraries keep room for more behind them.
        const ROOM: usize = 48;
        unsafe extern "C" {
            fn getrusage(who: i32, usage: *mut [i64; ROOM]) -> i32;
        }
        const ITSELF: i32 = 0;
        let mut all = [0; ROOM];
        // SAFETY: the call writes one `struct rusage`, which is shorter than the room behind the pointer, and keeps nothing.
        let failed = unsafe { getrusage(ITSELF, &mut all) } != 0;
        let ms = (all[0] + all[2]) as f64 * 1e3 + (all[1] + all[3]) as f64 / 1e3;
        (!failed).then_some(Used { ms, pages: all[9], aside: all[17] })
    }
    #[cfg(windows)]
    fn now() -> Option<Used> {
        use std::ffi::c_void;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetCurrentProcess() -> *mut c_void;
            fn GetProcessTimes(process: *mut c_void, began: *mut u64, ended: *mut u64, system: *mut u64, own: *mut u64) -> i32;
        }
        let [mut began, mut ended, mut system, mut own] = [0; 4];
        // SAFETY: the handle always stands for this process and is not to be closed; the call writes four times of 64 bits.
        let done = unsafe { GetProcessTimes(GetCurrentProcess(), &mut began, &mut ended, &mut system, &mut own) } != 0;
        // In steps of 100 nanoseconds.
        done.then_some(Used { ms: (system + own) as f64 / 1e4, pages: 0, aside: 0 })
    }
    #[cfg(not(any(windows, all(target_os = "linux", target_pointer_width = "64"))))]
    fn now() -> Option<Used> {
        None
    }

    fn since(self, before: Used) -> String {
        let more = |n: i64, what: &str| if n > 0 { format!(", {n} {what}") } else { String::new() };
        let (pages, aside) = (self.pages - before.pages, self.aside - before.aside);
        let more = more(pages, "pages from the disk") + &more(aside, "times set aside for others");
        format!("the processor worked {:.0} ms{more}", self.ms - before.ms)
    }
}

/// The frame that goes on now.
#[derive(Resource)]
struct Frame {
    begun: Instant,
    at: Instant,
    parts: Vec<(&'static str, f32)>,
    /// As it began: what the machine had given, the lines told and the shaders asked for.
    before: (Option<Used>, usize, usize),
    /// The city was there when it began. Loading takes the frames it wants.
    open: bool,
    long: Vec<String>,
}
impl Default for Frame {
    fn default() -> Self {
        let now = Instant::now();
        Frame { begun: now, at: now, parts: Vec::new(), before: default(), open: false, long: Vec::new() }
    }
}
impl Frame {
    /// This part of it is over.
    fn mark(&mut self, part: &'static str) {
        let now = Instant::now();
        self.parts.push((part, (now - self.at).as_secs_f32() * 1000.0));
        self.at = now;
    }

    /// Milliseconds of all its parts, when so many of them were only the wait for its turn, at its end.
    fn took(&mut self, waited: f32) -> f32 {
        if let Some(last) = self.parts.iter_mut().find(|p| p.0 == "last") {
            last.1 = (last.1 - waited).max(0.0);
        }
        self.parts.iter().map(|p| p.1).sum()
    }

    fn dearest(&self) -> String {
        dearest(self.parts.iter().map(|(name, ms)| (name.to_string(), *ms)).collect())
    }
}

/// The longest of them, those worth a word.
fn dearest(mut all: Vec<(String, f32)>) -> String {
    all.retain(|a| a.1 >= WORTH);
    all.sort_by(|a, b| b.1.total_cmp(&a.1));
    let all: Vec<String> = all.iter().take(NAMES).map(|(name, ms)| format!("{name} {ms:.1}")).collect();
    all.join(", ")
}

/// What came in this frame. The messages are only passed over in an ordinary one.
#[derive(SystemParam)]
struct Made<'w, 's> {
    meshes: MessageReader<'w, 's, AssetEvent<Mesh>>,
    images: MessageReader<'w, 's, AssetEvent<Image>>,
    sounds: MessageReader<'w, 's, AssetEvent<AudioSource>>,
    saves: MessageReader<'w, 's, Saving>,
    files: Option<Res<'w, AssetServer>>,
    shots: Query<'w, 's, (), With<Screenshot>>,
}
impl Made<'_, '_> {
    fn pass(&mut self) {
        self.meshes.clear();
        self.images.clear();
        self.sounds.clear();
        self.saves.clear();
    }

    fn tell(&mut self) -> Vec<String> {
        let files = self.files.as_deref();
        let all = [
            (self.saves.read().count() > 0).then(|| "the game was saved".to_string()),
            (!self.shots.is_empty()).then(|| "a picture was taken".to_string()),
            came("meshes", &mut self.meshes, files),
            came("images", &mut self.images, files),
            came("sounds", &mut self.sounds, files),
        ];
        all.into_iter().flatten().collect()
    }
}
fn came<A: Asset>(what: &str, from: &mut MessageReader<AssetEvent<A>>, files: Option<&AssetServer>) -> Option<String> {
    let (mut new, mut changed, mut names) = (0, 0, Vec::new());
    for event in from.read() {
        match event {
            AssetEvent::Added { id } => {
                new += 1;
                if names.len() < NAMES
                    && let Some(path) = files.and_then(|f| f.get_path(*id))
                {
                    names.push(path.to_string());
                }
            }
            AssetEvent::Modified { .. } => changed += 1,
            _ => {}
        }
    }
    let names = if names.is_empty() { String::new() } else { format!(" ({})", names.join(", ")) };
    (new + changed > 0).then(|| format!("{new} {what} new{names}, {changed} changed"))
}

/// Between two frames: tells of the one that is over, if it was long, and begins the next.
fn turn(
    mut frame: ResMut<Frame>,
    (loader, pace, clock): (Option<Res<Loader>>, Option<Res<Pace>>, Option<Res<Clock>>),
    (shaders, table): (Option<Res<Shaders>>, Option<Res<Timetable>>),
    mut made: Made,
) {
    frame.mark("between");
    let open = loader.is_none_or(|l| l.done);
    let open = std::mem::replace(&mut frame.open, open) && open;
    let ms = frame.took(pace.map_or(0.0, |p| p.waited.as_secs_f32() * 1000.0));
    let asked = || shaders.as_ref().map_or(0, |s| s.wanted());
    if open && ms > LONG && frame.long.len() < MOST {
        let (used, lines, shaders) = frame.before;
        let several = |n: usize, one: &str, more: &str| (n > 0).then(|| format!("{n} {}", if n == 1 { one } else { more }));
        let systems = table.as_deref().map_or_else(Vec::new, |t| t.longest(frame.begun));
        let systems = dearest(systems.into_iter().map(|(name, number, ms)| (format!("{name} {number}:"), ms)).collect());
        let mut all: Vec<String> = [
            Some(frame.dearest()),
            Used::now().zip(used).map(|(now, before)| now.since(before)),
            (!systems.is_empty()).then(|| format!("systems {systems}")),
            several(TOLD.load(Relaxed).saturating_sub(lines), "line told", "lines told"),
            several(asked().saturating_sub(shaders), "shader wanted", "shaders wanted"),
        ]
        .into_iter()
        .flatten()
        .collect();
        all.extend(made.tell());
        let line = format!("{ms:.0} ms at {:.1}: {}", clock.map_or(0.0, |c| c.seconds), all.join("; "));
        info!("LONG FRAME {line}");
        frame.long.push(line);
        if frame.long.len() == MOST {
            info!("no more long frames are told");
        }
    }
    made.pass();
    frame.parts.clear();
    frame.before = (Used::now(), TOLD.load(Relaxed), asked());
    frame.begun = Instant::now();
    frame.at = frame.begun;
}

fn mark(part: &'static str) -> impl FnMut(ResMut<Frame>) {
    move |mut frame: ResMut<Frame>| frame.mark(part)
}

/// Bevy's schedules follow each other; this one stands between two of them.
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct Border(&'static str);

pub struct LongPlugin;
impl Plugin for LongPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Frame>().add_systems(Border("between"), turn).add_systems(
            Update,
            (
                mark("input").after(Phase::Input).before(Between::Begin),
                mark("think").after(Phase::Think).before(Between::Answer),
                mark("answer").after(Between::Answer).before(Phase::Move),
                mark("move").after(Phase::Move).before(Between::Drive),
                mark("drive").after(Between::Drive).before(Phase::Contact),
                mark("react").after(Phase::React).before(Phase::Show),
            ),
        );
        for part in ["first", "engine", "show", "place", "last"] {
            app.add_systems(Border(part), mark(part));
        }
        for part in ["between", "first", "engine", "show", "place", "last"] {
            // One small system each: other threads would only cost time.
            app.edit_schedule(Border(part), |s| {
                s.set_executor(SingleThreadedExecutor::new());
            });
        }
        let mut order = app.world_mut().resource_mut::<MainScheduleOrder>();
        order.insert_before(First, Border("between"));
        order.insert_after(First, Border("first"));
        order.insert_before(Update, Border("engine"));
        order.insert_after(Update, Border("show"));
        order.insert_after(PostUpdate, Border("place"));
        order.insert_after(Last, Border("last"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[derive(Resource, Default)]
    struct Busy(bool);

    fn work(busy: Res<Busy>, mut meshes: MessageWriter<AssetEvent<Mesh>>, mut saves: MessageWriter<Saving>) {
        if busy.0 {
            std::thread::sleep(Duration::from_millis(LONG as u64 + 10));
            meshes.write_batch([AssetEvent::Added { id: default() }, AssetEvent::Modified { id: default() }]);
            saves.write(Saving);
            told();
        }
    }
    fn long(app: &App) -> &[String] {
        &app.world().resource::<Frame>().long
    }

    #[test]
    fn a_long_frame_is_told_with_its_part_and_with_what_was_made_in_it() {
        let mut app = App::new();
        app.add_message::<AssetEvent<Mesh>>().add_message::<AssetEvent<Image>>().add_message::<AssetEvent<AudioSource>>();
        app.add_message::<Saving>().init_resource::<Busy>().insert_resource(Clock { seconds: 12.0, ..default() }).configure_sets(
            Update,
            (
                Phase::Input,
                Between::Begin,
                Phase::Think,
                Between::Answer,
                Phase::Move,
                Between::Drive,
                Phase::Contact,
                Phase::React,
                Phase::Show,
            )
                .chain(),
        );
        app.add_plugins(LongPlugin).add_systems(Update, work.in_set(Phase::Think));
        // Whether a frame was long is told as the next one begins.
        for busy in [false, true, false, false] {
            app.world_mut().resource_mut::<Busy>().0 = busy;
            app.update();
        }
        // A loaded machine may have made others long as well.
        let mine: Vec<&String> = long(&app).iter().filter(|l| l.contains("think ")).collect();
        assert_eq!(mine.len(), 1, "{:?}", long(&app));
        for part in [" ms at 12.0: ", " told", "the game was saved", "1 meshes new, 1 changed"] {
            assert!(mine[0].contains(part), "{part} in {}", mine[0]);
        }
        assert!(!mine[0].contains("picture") && !mine[0].contains("images"), "{}", mine[0]);
    }

    #[test]
    fn the_wait_for_its_turn_is_no_part_of_a_frame() {
        let mut frame = Frame { parts: vec![("think", 3.0), ("last", 62.0), ("between", 1.5)], ..default() };
        assert_eq!((frame.took(60.0), frame.dearest().as_str()), (6.5, "think 3.0, last 2.0, between 1.5"));
        // Others ran beside the wait and were done first.
        assert_eq!(frame.took(60.0), 4.5);
    }

    #[cfg(any(windows, all(target_os = "linux", target_pointer_width = "64")))]
    #[test]
    fn the_processors_time_grows_while_it_works() {
        let (begun, before) = (Instant::now(), Used::now().unwrap());
        while Used::now().unwrap().ms - before.ms < 20.0 {
            assert!(begun.elapsed() < Duration::from_secs(2), "{before:?} {:?}", Used::now());
            std::hint::black_box((0..10_000).sum::<u64>());
        }
        assert!(Used::now().unwrap().since(before).starts_with("the processor worked "));
    }
}
