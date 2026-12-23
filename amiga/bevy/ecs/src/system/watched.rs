//! CHANGED for the Amiga, all of this: a system that only passes resources and messages on has nothing to do in most rounds, but
//! to run it for that costs an Amiga more than the check here. An Amiga with Emu68 pays most of all for every different piece of
//! code in a round, and such systems are a third of all.
//!
//! What a system does depends on its parameters alone. If all of them are resources, and in its last round none of them was new to
//! it and it changed none, then it will do the same, which is nothing, until one of them changes. So it is left out until then.
//!
//! Two things a system could do that nobody sees here: look at the world outside (the time of day, a device, a file), or change
//! something without marking the resource, behind a lock or by `bypass_change_detection`. For the first, a system takes a
//! [`Local`](super::Local), which says that anything can make a difference. The second is for [`restless`]. [`Sleep::Doubt`] looks for
//! systems that did neither.

use crate::{change_detection::Tick, component::ComponentId, world::unsafe_world_cell::UnsafeWorldCell, world::World};
use alloc::vec::Vec;
use bevy_platform::sync::OnceLock;
use core::sync::atomic::{AtomicU8, Ordering};

static RESTLESS: OnceLock<&'static [&'static str]> = OnceLock::new();

/// Names of resources that change without a mark, or how these names begin: whoever takes one of them never sleeps. To be called once
/// and before the systems are added. Those of the engine itself need not be named.
pub fn restless(names: &'static [&'static str]) {
    let _ = RESTLESS.set(names);
}

/// The resources by which a system may do something else than before.
pub struct Watched {
    resources: Vec<(ComponentId, bool)>,
    /// The messages the system reads.
    lists: Vec<ComponentId>,
    anything: bool,
}

impl Watched {
    /// What `tell` names.
    pub(crate) fn by(tell: impl FnOnce(&mut Watched)) -> Watched {
        let mut all = Watched { resources: Vec::new(), lists: Vec::new(), anything: false };
        tell(&mut all);
        all
    }
    /// That is all of it. A system that takes nothing at all must have its reasons.
    pub(crate) fn complete(&self) -> bool {
        !self.anything && !self.resources.is_empty()
    }
    /// The messages the system reads and those it only writes.
    pub(crate) fn lists(&self) -> (Vec<ComponentId>, Vec<ComponentId>) {
        (self.lists.clone(), self.resources.iter().filter(|r| !r.1).map(|r| r.0).collect())
    }
    /// Anything can make a difference, or nobody knows.
    pub fn anything(&mut self) {
        self.anything = true;
    }
    /// The system reads this resource or writes it.
    pub fn resource(&mut self, id: ComponentId, name: &str) {
        let engine = ["bevy_asset::", "bevy_input::", "bevy_state::", "bevy_ecs::message::messages::Messages<"];
        let named = RESTLESS.get().copied().unwrap_or_default();
        self.anything |= engine.iter().chain(named).any(|n| name.starts_with(n));
        self.resources.push((id, true));
        if name.starts_with(engine[3]) {
            self.lists.push(id);
        }
    }
    /// The system reads these messages.
    pub fn messages(&mut self, id: ComponentId) {
        self.resources.push((id, true));
        self.lists.push(id);
    }
    /// The system writes these messages and cannot read them: those of others make no difference.
    pub fn words(&mut self, id: ComponentId) {
        self.resources.push((id, false));
    }
}

/// What to do with a system that would do nothing.
#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sleep {
    /// Leave it out.
    Yes,
    /// Run it all the same.
    No,
    /// Run it, and say so on the console if it did something.
    Doubt,
}

static SLEEP: AtomicU8 = AtomicU8::new(Sleep::Yes as u8);

impl Sleep {
    /// Chooses for the whole program.
    pub fn choose(self) {
        SLEEP.store(self as u8, Ordering::Relaxed);
    }
    pub(super) fn chosen() -> Sleep {
        match SLEEP.load(Ordering::Relaxed) {
            0 => Sleep::Yes,
            1 => Sleep::No,
            _ => Sleep::Doubt,
        }
    }
}

/// The systems of a schedule that can be left out, by their number in it.
#[derive(Default)]
pub(crate) struct Sleepers {
    all: Vec<Sleeper>,
    resources: Vec<(ComponentId, bool)>,
}

#[derive(Clone, Copy, Default)]
struct Sleeper {
    /// Where its resources lie in the list of all.
    first: u16,
    /// None: it is never left out.
    count: u8,
    /// So many rounds in a row it saw nothing new and did nothing, and so many are needed before it is left out. Messages stay for two
    /// rounds, and only after that does a system surely find what it will find from then on.
    calm: u8,
    need: u8,
    /// So many of its resources were there in its last round, and when that ended.
    there: u8,
    at: u32,
}

/// What a sleeper's resources say.
struct Look {
    there: u8,
    new: bool,
    /// One is new, be it only a message that others wrote.
    touched: bool,
}

impl Sleepers {
    pub(crate) const fn new() -> Sleepers {
        Sleepers { all: Vec::new(), resources: Vec::new() }
    }
    pub(crate) fn clear(&mut self) {
        self.all.clear();
        self.resources.clear();
    }
    /// The next system of the schedule.
    pub(crate) fn push(&mut self, watched: Option<Watched>) {
        let mut sleeper = Sleeper::default();
        if let Some(w) = watched
            && w.resources.len() < 200
            && self.resources.len() < 60_000
        {
            let need = if w.lists.is_empty() { 1 } else { 3 };
            sleeper = Sleeper { first: self.resources.len() as u16, count: w.resources.len() as u8, need, ..sleeper };
            self.resources.extend(w.resources);
        }
        self.all.push(sleeper);
    }

    fn look(&self, s: Sleeper, world: UnsafeWorldCell, since: u32) -> Look {
        let mut look = Look { there: 0, new: false, touched: false };
        let first = usize::from(s.first);
        for &(id, reads) in &self.resources[first..first + usize::from(s.count)] {
            // SAFETY: the executor has the whole world while no system runs
            let Some((_, ticks)) = (unsafe { world.find_resource(id) }) else { continue };
            look.there += 1;
            // SAFETY: as here
            let changed = unsafe { *ticks.changed.get() }.get();
            if changed.wrapping_sub(since) as i32 >= 0 {
                look.touched = true;
                look.new |= reads;
            }
        }
        look
    }

    /// Runs system number `i` by `run`, which says whether that went well, if there is something to do for it. Returns whether it did
    /// something against all expectation, by [`Sleep::Doubt`].
    #[inline]
    pub(crate) fn run(&mut self, i: usize, world: &mut World, run: impl FnOnce(&mut World) -> bool) -> bool {
        let s = self.all[i];
        if s.count == 0 {
            run(world);
            return false;
        }
        let Some(round) = self.before(s, world) else { return false };
        let well = run(world);
        self.after(i, world, round, well)
    }

    /// `None` if it sleeps on, else whether nothing was new, how many of its resources are there, and the time.
    #[inline(never)]
    fn before(&self, s: Sleeper, world: &mut World) -> Option<(bool, u8, Tick)> {
        let look = self.look(s, world.as_unsafe_world_cell(), s.at);
        let still = !look.new && look.there == s.there;
        if still && s.calm >= s.need && Sleep::chosen() == Sleep::Yes {
            return None;
        }
        Some((still, look.there, world.change_tick()))
    }

    #[inline(never)]
    fn after(&mut self, i: usize, world: &mut World, before: (bool, u8, Tick), well: bool) -> bool {
        let (still, there, began) = before;
        let s = self.all[i];
        // Its own round has a time that nothing before it has, unless something was written straight into the world just before.
        let calm = still && well && !self.look(s, world.as_unsafe_world_cell(), began.get()).touched;
        let wrong = still && !calm && s.calm >= s.need && Sleep::chosen() == Sleep::Doubt;
        let s = &mut self.all[i];
        s.calm = if calm { s.calm.saturating_add(1) } else { 0 };
        s.there = there;
        s.at = world.change_tick().get();
        wrong
    }
}
