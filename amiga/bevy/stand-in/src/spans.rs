//! With the feature `spans`: how long every system took, by the clock on the wall and by the processor's own count for this
//! thread. Where the two differ, the machine did something else. Only Windows is asked for that count; elsewhere both are the clock.
use std::{
    collections::BTreeMap,
    fmt::Debug,
    sync::{Mutex, OnceLock},
    time::Instant,
};
use tracing::{
    self, Event, Metadata, Subscriber,
    field::{Field, Visit},
    span::{Attributes, Id, Record},
};

static BEGAN: OnceLock<Instant> = OnceLock::new();

/// Nanoseconds since `begin`.
#[cfg(not(windows))]
pub fn cycles() -> u64 {
    BEGAN.get().map_or(0, |b| b.elapsed().as_nanos() as u64)
}

/// Processor cycles this thread has had, the system's own work for it included. They run at the pace of `rdtsc`.
#[cfg(windows)]
pub fn cycles() -> u64 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> *mut std::ffi::c_void;
        fn QueryThreadCycleTime(thread: *mut std::ffi::c_void, cycles: *mut u64) -> i32;
    }
    let mut n = 0;
    unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut n) };
    n
}

/// Seconds on the wall and cycles.
type Took = (f64, u64);

struct Open {
    span: u64,
    began: (Instant, u64),
    /// What spans inside this one took.
    inner: Took,
    /// Bytes held when it began, and what spans inside kept.
    held: usize,
    most: usize,
    kept: isize,
}
#[derive(Default)]
struct Book {
    names: Vec<String>,
    open: Vec<Open>,
    /// Since `take`, without what lies inside.
    took: BTreeMap<u64, Took>,
    /// Since the start: the bytes a span kept, without what lies inside, and how far above its beginning the most ever held rose in it.
    kept: BTreeMap<u64, (isize, usize)>,
}
static BOOK: Mutex<Book> = Mutex::new(Book { names: Vec::new(), open: Vec::new(), took: BTreeMap::new(), kept: BTreeMap::new() });

struct Name(String);
impl Visit for Name {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        if field.name() == "name" {
            self.0 = format!("{} {value:?}", self.0);
        }
    }
}

struct Spans;
impl Subscriber for Spans {
    fn enabled(&self, m: &Metadata<'_>) -> bool {
        m.is_span() && ["system", "system_commands", "schedule"].contains(&m.name())
    }
    fn new_span(&self, a: &Attributes<'_>) -> Id {
        let mut name = Name(a.metadata().name().into());
        a.record(&mut name);
        let mut book = BOOK.lock().unwrap();
        // Schedules make theirs anew every time.
        let at = book.names.iter().position(|n| *n == name.0).unwrap_or_else(|| {
            book.names.push(name.0);
            book.names.len() - 1
        });
        Id::from_u64(at as u64 + 1)
    }
    fn record(&self, _: &Id, _: &Record<'_>) {}
    fn record_follows_from(&self, _: &Id, _: &Id) {}
    fn event(&self, _: &Event<'_>) {}
    fn enter(&self, id: &Id) {
        let (held, most) = crate::measure::held();
        BOOK.lock().unwrap().open.push(Open {
            span: id.into_u64(),
            began: (Instant::now(), cycles()),
            inner: (0.0, 0),
            held,
            most,
            kept: 0,
        });
    }
    fn exit(&self, _: &Id) {
        let mut book = BOOK.lock().unwrap();
        let Some(o) = book.open.pop() else { return };
        let whole = (o.began.0.elapsed().as_secs_f64(), cycles() - o.began.1);
        let took = book.took.entry(o.span).or_default();
        *took = (took.0 + whole.0 - o.inner.0, took.1 + whole.1 - o.inner.1);
        let (held, most) = crate::measure::held();
        let kept = held as isize - o.held as isize;
        let sum = book.kept.entry(o.span).or_default();
        *sum = (sum.0 + kept - o.kept, sum.1.max(if most > o.most { most - o.held } else { 0 }));
        if let Some(outer) = book.open.last_mut() {
            outer.kept += kept;
            outer.inner = (outer.inner.0 + whole.0, outer.inner.1 + whole.1);
        }
    }
}

/// Before the app is made: the game's own log then finds the place taken and stays silent.
pub fn begin() {
    tracing::subscriber::set_global_default(Spans).expect("nobody listens yet");
    BEGAN.get_or_init(Instant::now);
}
/// Whether this run is measured.
pub fn on() -> bool {
    BEGAN.get().is_some()
}

/// What every system and schedule took since the last call.
pub fn take() -> Vec<(String, f64, u64)> {
    let mut book = BOOK.lock().unwrap();
    let took = std::mem::take(&mut book.took);
    took.into_iter().map(|(id, (s, c))| (book.names[id as usize - 1].clone(), s, c)).collect()
}

/// Every system's and schedule's bytes kept since the start, and how far the most ever held rose above what was held as it began.
pub fn kept() -> Vec<(String, isize, usize)> {
    let book = BOOK.lock().unwrap();
    book.kept.iter().map(|(id, (kept, most))| (book.names[*id as usize - 1].clone(), *kept, *most)).collect()
}
