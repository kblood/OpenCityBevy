//! Where the time of a frame goes, crate by crate, for the headless report. Every system of a plugin is wrapped in two looks at the
//! clock when the game is put together, so a new crate has its row without doing anything: some 200 systems cost about 20
//! microseconds of a frame of 1700. Runs with a window do not have it; a script played
//! with pictures has it when it asks for `costs`.

use bevy::{
    ecs::{
        change_detection::{CheckChangeTicks, Tick},
        schedule::{ApplyDeferred, InternedScheduleLabel, InternedSystemSet, ScheduleLabel, Schedules, SystemKey, SystemWithAccess},
        system::{RunSystemError, SystemAccess, SystemIn, SystemStateFlags},
        world::{DeferredWorld, unsafe_world_cell::UnsafeWorldCell},
    },
    prelude::*,
    render::RenderApp,
    utils::prelude::DebugName,
};
use oc_platform::time::Instant;
use serde_json::{Value, json};
use std::{
    any::TypeId,
    collections::HashSet,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
};

/// What one crate has used of the frame until now.
#[derive(Default)]
struct Used {
    nanos: AtomicU64,
    /// The longest single run in nanoseconds, and in the low 16 bits which of the crate's systems it was.
    longest: AtomicU64,
}
impl Used {
    fn add(&self, since: Instant, system: u16) -> u64 {
        let nanos = since.elapsed().as_nanos() as u64;
        self.nanos.fetch_add(nanos, Relaxed);
        self.longest.fetch_max(nanos << 16 | system as u64, Relaxed);
        nanos
    }
}

struct Row {
    name: String,
    used: Arc<Used>,
    systems: u16,
    /// Its systems, in the order they were added in.
    each: Vec<Each>,
    /// Milliseconds, one per frame.
    frames: Vec<f32>,
    /// The worst frame: milliseconds, game second, the longest single run in it and whose.
    worst: (f32, f64, f32, u16),
}

/// One system.
struct Each {
    /// Empty unless the program was built with Bevy's feature `debug`.
    name: String,
    /// Nanoseconds in this frame.
    now: Arc<AtomicU64>,
    /// In all frames that count.
    all: u64,
    /// In its worst frame, and the game second of that.
    most: (u64, f64),
}

/// One of the slowest frames: milliseconds, game second, and what each row used.
type Slow = (f32, f64, Vec<f32>);
const SLOWEST: usize = 5;
/// So many systems of a crate are told one by one.
const DEAREST: usize = 6;

#[derive(Resource, Default)]
pub struct Timetable {
    rows: Vec<Row>,
    /// Systems that belong to a row already.
    known: HashSet<(InternedScheduleLabel, SystemKey)>,
    since: Option<Instant>,
    /// Milliseconds from the end of one frame to the end of the next.
    whole: Vec<f32>,
    slowest: Vec<Slow>,
}

/// Gives all systems that no row has yet to this one. Does nothing without a [`Timetable`].
pub fn claim(app: &mut App, name: &str) {
    if !app.world().contains_resource::<Timetable>() {
        return;
    }
    app.world_mut().resource_scope(|world, mut table: Mut<Timetable>| {
        let labels = [First.intern(), PreUpdate.intern(), Update.intern(), PostUpdate.intern(), Last.intern()];
        table.take(&mut world.resource_mut::<Schedules>(), &labels, name);
    });
}

/// How the rows of the drawing side begin. Its work goes on beside that of the game.
pub const DRAWING: &str = "drawing ";

/// The same for the drawing side, a row for each of its schedules. For when all plugins are finished: some add their systems last.
/// The system that starts a schedule has the time of all that is in it as well.
pub fn claim_drawing(app: &mut App) {
    let Some(mut table) = app.world_mut().remove_resource::<Timetable>() else { return };
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        let mut schedules = render.world_mut().resource_mut::<Schedules>();
        let mut labels: Vec<_> = schedules.iter().map(|(_, s)| (format!("{DRAWING}{:?}", s.label()), s.label())).collect();
        labels.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, label) in labels {
            table.take(&mut schedules, &[label], &name);
        }
    }
    app.insert_resource(table);
}

impl Timetable {
    fn take(&mut self, schedules: &mut Schedules, labels: &[InternedScheduleLabel], name: &str) {
        let Timetable { rows, known, .. } = self;
        let mut found = Vec::new();
        for label in labels {
            let Some(schedule) = schedules.get_mut(*label) else { continue };
            let keys: Vec<SystemKey> = schedule.graph().systems.iter().map(|(key, ..)| key).collect();
            found.extend(keys.into_iter().map(|key| (*label, key)).filter(|s| known.insert(*s)));
        }
        if found.is_empty() {
            return;
        }
        let place = rows.iter().position(|r| r.name == name).unwrap_or_else(|| {
            rows.push(Row {
                name: name.into(),
                used: default(),
                systems: 0,
                each: Vec::new(),
                frames: Vec::new(),
                worst: (0.0, 0.0, 0.0, 0),
            });
            rows.len() - 1
        });
        let row = &mut rows[place];
        for (label, key) in found {
            let Some(slot) = schedules.get_mut(label).and_then(|s| s.graph_mut().systems.get_mut(key)) else { continue };
            // Something has to lie there while the system is put into its wrapper.
            let inner = std::mem::replace(slot, SystemWithAccess::new(Box::new(ApplyDeferred)));
            row.systems += 1;
            let own = Arc::<AtomicU64>::default();
            let name = if cfg!(feature = "names") { inner.name().to_string() } else { String::new() };
            row.each.push(Each { name, now: own.clone(), all: 0, most: (0, 0.0) });
            *slot = SystemWithAccess::new(Box::new(Timed { inner, used: row.used.clone(), own, number: row.systems }));
        }
    }
}

/// `oc_police::plugin::PolicePlugin` is `police`, `JoinPlugin { .. }` is `join`.
pub fn row_name(plugin: &str) -> String {
    let first = plugin.split(|c: char| !c.is_alphanumeric() && c != '_').find(|s| !s.is_empty()).unwrap_or(plugin);
    first.strip_prefix("oc_").unwrap_or(first.strip_suffix("Plugin").unwrap_or(first)).to_lowercase()
}

fn round(v: f32) -> f64 {
    (v as f64 * 1000.0).round() / 1000.0
}

/// To a tenth of a microsecond.
fn fine(v: f32) -> f64 {
    (v as f64 * 10000.0).round() / 10000.0
}

/// Average, 95 and 99 of 100, and the most.
pub fn spread(mut took: Vec<f32>) -> Value {
    took.sort_by(f32::total_cmp);
    let at = |q: f32| took.get((took.len().saturating_sub(1) as f32 * q) as usize).copied().map(round);
    let average = round(took.iter().sum::<f32>() / took.len().max(1) as f32);
    json!({ "average": average, "p95": at(0.95), "p99": at(0.99), "max": at(1.0) })
}

impl Timetable {
    /// Ends a frame. One that does not count, such as those of loading, is forgotten.
    pub fn close(&mut self, seconds: f64, counts: bool) {
        let now = Instant::now();
        let whole = self.since.replace(now).map(|s| now.duration_since(s).as_secs_f32() * 1000.0);
        let mut used = Vec::new();
        // Only a frame among the slowest is written down row by row.
        let slow = whole.filter(|w| counts && (self.slowest.len() < SLOWEST || self.slowest.iter().any(|s| s.0 < *w)));
        for row in &mut self.rows {
            let ms = row.used.nanos.swap(0, Relaxed) as f32 / 1e6;
            let longest = row.used.longest.swap(0, Relaxed);
            let counts = counts && whole.is_some();
            for each in &mut row.each {
                let nanos = each.now.swap(0, Relaxed);
                if counts {
                    each.all += nanos;
                    if nanos > each.most.0 {
                        each.most = (nanos, seconds);
                    }
                }
            }
            if !counts {
                continue;
            }
            row.frames.push(ms);
            if ms > row.worst.0 {
                row.worst = (ms, seconds, (longest >> 16) as f32 / 1e6, longest as u16);
            }
            if slow.is_some() {
                used.push(ms);
            }
        }
        if let Some(whole) = whole.filter(|_| counts) {
            self.whole.push(whole);
        }
        if let Some(slow) = slow {
            self.slowest.push((slow, seconds, used));
            self.slowest.sort_by(|a, b| b.0.total_cmp(&a.0));
            self.slowest.truncate(SLOWEST);
        }
    }

    /// What every system took in the frame that `began` then: its name or its crate, its number there and the milliseconds. Nothing when no frame
    /// was closed since, for then it would be more than that frame's.
    pub fn longest(&self, began: Instant) -> Vec<(&str, usize, f32)> {
        if self.since.is_none_or(|s| s < began) {
            return Vec::new();
        }
        let mut all = Vec::new();
        for row in &self.rows {
            let each = row.each.iter().enumerate();
            all.extend(each.map(|(i, each)| {
                let name = if each.name.is_empty() { &row.name } else { &each.name };
                (name.as_str(), i + 1, each.now.load(Relaxed) as f32 / 1e6)
            }));
        }
        all
    }

    /// `ms` of a row is the work of all its systems on all threads. A frame in which many rows were slow at once, or that took much
    /// longer than its rows together, was held up by the machine and not by a system.
    /// Whatever it tells is forgotten afterwards: the next report is of the frames from now on.
    pub fn report(&mut self) -> Value {
        let systems = self.systems();
        let mut rows: Vec<&mut Row> = self.rows.iter_mut().collect();
        let sum = |r: &Row| r.frames.iter().sum::<f32>();
        rows.sort_by(|a, b| sum(b).total_cmp(&sum(a)));
        let table: Vec<Value> = rows
            .into_iter()
            .map(|r| {
                let (ms, seconds, longest, number) = std::mem::take(&mut r.worst);
                // The average of its dearest systems, by the same numbers as `ofSystem`: they count in the order they were added in.
                let frames = r.frames.len().max(1) as f32;
                let each = r.each.iter_mut().map(|each| std::mem::take(&mut each.all) as f32 / 1e6 / frames);
                let mut each: Vec<(usize, f32)> = each.enumerate().map(|(i, ms)| (i + 1, ms)).collect();
                each.sort_by(|a, b| b.1.total_cmp(&a.1));
                let each: Vec<Value> = each.iter().take(DEAREST).map(|(number, ms)| json!([number, round(*ms)])).collect();
                json!({
                    "crate": r.name, "systems": r.systems, "ms": spread(std::mem::take(&mut r.frames)), "each": each,
                    "worst": { "ms": round(ms), "seconds": round(seconds as f32), "longestRun": round(longest), "ofSystem": number },
                })
            })
            .collect();
        let slowest: Vec<Value> = (self.slowest.iter())
            .map(|(ms, seconds, used)| {
                let mut most: Vec<(&str, f32)> = self.rows.iter().map(|r| r.name.as_str()).zip(used.iter().copied()).collect();
                most.sort_by(|a, b| b.1.total_cmp(&a.1));
                let most: Vec<Value> = most.iter().take(4).map(|(name, ms)| json!([name, round(*ms)])).collect();
                json!({ "ms": round(*ms), "seconds": round(*seconds as f32), "rowsTogether": round(used.iter().sum()), "most": most })
            })
            .collect();
        self.slowest.clear();
        json!({ "frameMs": spread(std::mem::take(&mut self.whole)), "rows": table, "systems": systems, "slowestFrames": slowest })
    }

    /// Every system that took any time, the dearest first: its crate, its number there, its average, its worst frame and when, and its
    /// name if it has one.
    fn systems(&mut self) -> Vec<Value> {
        let mut all = Vec::new();
        for row in &mut self.rows {
            let frames = row.frames.len().max(1) as f32;
            for (i, each) in row.each.iter_mut().enumerate() {
                let (most, seconds) = std::mem::take(&mut each.most);
                if most > 0 {
                    all.push((row.name.as_str(), i + 1, each.all as f32 / 1e6 / frames, most as f32 / 1e6, seconds, each.name.as_str()));
                }
            }
        }
        all.sort_by(|a, b| b.2.total_cmp(&a.2));
        let told = all.into_iter().map(|(row, i, average, most, at, name)| {
            let mut told = json!([row, i, fine(average), round(most), round(at as f32)]);
            if let (Some(told), false) = (told.as_array_mut(), name.is_empty()) {
                told.push(name.into());
            }
            told
        });
        told.collect()
    }
}

/// A system that looks at the clock before and after. In everything else it is the system inside.
struct Timed {
    inner: SystemWithAccess,
    used: Arc<Used>,
    own: Arc<AtomicU64>,
    number: u16,
}
impl Timed {
    fn add(&self, since: Instant) {
        self.own.fetch_add(self.used.add(since, self.number), Relaxed);
    }
}

impl System for Timed {
    type In = ();
    type Out = ();

    fn name(&self) -> DebugName {
        self.inner.name()
    }
    fn system_type(&self) -> TypeId {
        self.inner.system_type()
    }
    fn flags(&self) -> SystemStateFlags {
        self.inner.flags()
    }
    unsafe fn run_unsafe(&mut self, input: SystemIn<'_, Self>, world: UnsafeWorldCell) -> Result<(), RunSystemError> {
        let since = Instant::now();
        // SAFETY: the caller promises for this system what the same system inside asks for: its access and its flags are ours.
        let done = unsafe { self.inner.run_unsafe(input, world) };
        self.add(since);
        done
    }
    fn apply_deferred(&mut self, world: &mut World) {
        if self.inner.has_deferred() {
            let since = Instant::now();
            self.inner.apply_deferred(world);
            self.add(since);
        }
    }
    fn queue_deferred(&mut self, world: DeferredWorld) {
        self.inner.queue_deferred(world);
    }
    fn initialize(&mut self, world: &mut World) -> SystemAccess {
        self.inner.initialize(world)
    }
    fn check_change_tick(&mut self, check: CheckChangeTicks) {
        self.inner.check_change_tick(check);
    }
    fn default_system_sets(&self) -> Vec<InternedSystemSet> {
        self.inner.default_system_sets()
    }
    fn get_last_run(&self) -> Tick {
        self.inner.get_last_run()
    }
    fn set_last_run(&mut self, last_run: Tick) {
        self.inner.set_last_run(last_run);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[derive(Resource, Default)]
    struct Log(Vec<&'static str>);
    #[derive(Component)]
    struct Thing;

    #[test]
    fn wrapped_systems_run_as_before_and_their_time_is_found() {
        let mut app = App::new();
        app.init_resource::<Log>().init_resource::<Timetable>();
        // An empty app has systems of its own already.
        claim(&mut app, "bevy");
        app.add_systems(
            Update,
            (
                |mut commands: Commands, mut log: ResMut<Log>| {
                    commands.spawn(Thing);
                    log.0.push("spawn");
                },
                // What the first one spawned is there: its commands are applied between the two.
                |things: Query<&Thing>, mut log: ResMut<Log>| log.0.push(if things.is_empty() { "nothing" } else { "seen" }),
                (|mut log: ResMut<Log>| log.0.push("never")).run_if(|| false),
            )
                .chain(),
        );
        claim(&mut app, "quick");
        app.add_systems(Update, |world: &mut World| {
            std::thread::sleep(Duration::from_millis(4));
            world.resource_mut::<Log>().0.push("slept");
        });
        claim(&mut app, "slow");
        claim(&mut app, "empty");
        app.world_mut().resource_mut::<Timetable>().close(0.0, false);
        for i in 1..=3 {
            app.update();
            app.world_mut().resource_mut::<Timetable>().close(i as f64, i > 1);
        }
        let log = &app.world().resource::<Log>().0;
        assert_eq!(log.iter().filter(|l| ["spawn", "seen"].contains(l)).copied().collect::<Vec<_>>(), ["spawn", "seen"].repeat(3));
        assert_eq!((log.iter().filter(|l| **l == "slept").count(), log.len()), (3, 9));
        let report = app.world_mut().resource_mut::<Timetable>().report();
        let rows = report["rows"].as_array().unwrap();
        assert!(rows[0]["crate"] == "slow" && rows[0]["systems"] == 1, "the dearest comes first: {report:#}");
        assert!(rows.iter().any(|r| r["crate"] == "quick" && r["systems"] == 3), "{report:#}");
        assert!(!rows.iter().any(|r| r["crate"] == "empty"), "{report:#}");
        assert!(rows[0]["ms"]["average"].as_f64().unwrap() >= 3.9 && rows[0]["worst"]["ofSystem"] == 1, "{report:#}");
        // Each system by itself: the only one of a crate has used all of it.
        let (slow, quick) = (&rows[0], rows.iter().find(|r| r["crate"] == "quick").unwrap());
        assert!(slow["each"][0][0] == 1 && quick["each"].as_array().unwrap().len() == 3, "{report:#}");
        let off = slow["each"][0][1].as_f64().unwrap() - slow["ms"]["average"].as_f64().unwrap();
        assert!(off.abs() < 0.005, "{report:#}");
        let slowest = report["slowestFrames"].as_array().unwrap();
        assert!(slowest.len() == 2 && slowest[0]["most"][0][0] == "slow", "{report:#}");
        // All of them in one list, with the worst frame of each.
        let dearest = &report["systems"][0];
        assert!(dearest[0] == "slow" && dearest[1] == 1, "{report:#}");
        // The worst is told to a thousandth, the average finer: of frames that all took as long it may look the longer one.
        assert!(dearest[3].as_f64().unwrap() > dearest[2].as_f64().unwrap() - 0.001 && dearest[4].as_f64().unwrap() >= 2.0, "{report:#}");
        // The next report begins anew, the worst included.
        app.world_mut().resource_mut::<Timetable>().close(9.0, true);
        let report = app.world_mut().resource_mut::<Timetable>().report();
        let slow = report["rows"].as_array().unwrap().iter().find(|r| r["crate"] == "slow").unwrap();
        assert!(slow["worst"]["ms"] == 0.0 && report["slowestFrames"].as_array().unwrap().len() == 1, "{report:#}");
        assert!(!report["systems"].as_array().unwrap().iter().any(|s| s[0] == "slow"), "{report:#}");
    }

    #[test]
    fn what_a_system_took_of_this_frame_is_known_only_when_the_one_before_was_closed() {
        let mut app = App::new();
        app.init_resource::<Timetable>();
        claim(&mut app, "bevy");
        app.add_systems(Update, |_: &mut World| std::thread::sleep(Duration::from_millis(4)));
        claim(&mut app, "slow");
        let began = Instant::now();
        app.update();
        assert!(app.world().resource::<Timetable>().longest(began).is_empty());
        app.world_mut().resource_mut::<Timetable>().close(0.0, false);
        app.update();
        let table = app.world().resource::<Timetable>();
        // The clock of a busy machine may wake a sleeper a little early.
        let all = table.longest(began);
        assert!(all.iter().any(|s| s.1 == 1 && s.2 >= 3.0), "{all:?}");
        assert!(table.longest(Instant::now()).is_empty());
    }

    #[test]
    fn a_plugin_names_its_row() {
        assert_eq!(row_name("oc_police::plugin::PolicePlugin"), "police");
        assert_eq!(row_name("oc_water :: plugin :: WaterPlugin { assets: self.assets.clone() }"), "water");
        assert_eq!(row_name("JoinPlugin { saves: Store::usual() }"), "join");
    }
}
