//! CHANGED for the Amiga, all of this: rules about somebody or something that is not there. The army has nothing to do while there
//! is no soldier, and a shop nothing while its menu is shut, but only whoever knows the rule can tell. So the program hands in a list of
//! such rules, each with what must be missing, and they are left out of a round while it is.
//!
//! A rule runs a few rounds more after the last of them has gone, to tidy up, and at once when there is one again. It also runs
//! whenever somebody wrote one of the messages it reads, so none is read too late.

use super::{watched::Sleep, Watched};
use crate::{archetype::ArchetypeId, component::ComponentId, world::World};
use alloc::vec::Vec;
use bevy_platform::sync::OnceLock;
use core::sync::atomic::{AtomicBool, Ordering};

/// A rule, and when it has nothing to do.
pub struct Idle {
    /// Its full name, with the module.
    pub rule: &'static str,
    /// Kinds of entities none of which may be there. A kind is a list of full names of components it has, or with a `!` before the
    /// name, has not.
    pub none: &'static [&'static [&'static str]],
    /// What else must be so.
    pub also: Option<fn(&World) -> bool>,
    /// So many rounds more it runs after that has come true, at least 3. Many for a rule that counts time or has clouds to blow away.
    pub more: u16,
}

/// So many are enough while there never was one, or only for a moment: at the start, or by a message to nobody.
const FIRST: u16 = 4;

static IDLE: OnceLock<&'static [Idle]> = OnceLock::new();
/// Which of them a schedule has.
static FOUND: [AtomicBool; 128] = [const { AtomicBool::new(false) }; 128];

/// Hands in the list. To be called once and before the first round.
pub fn idle(rules: &'static [Idle]) {
    assert!(rules.len() <= FOUND.len());
    let _ = IDLE.set(rules);
}

/// The names of rules and components in that list which this world does not know: they are misspelled, or never came up.
pub fn idle_unknown(world: &World) -> Vec<&'static str> {
    let rules = IDLE.get().copied().unwrap_or_default();
    let missing = rules.iter().enumerate().filter(|(i, _)| !FOUND[*i].load(Ordering::Relaxed)).map(|(_, r)| r.rule);
    let mut all: Vec<_> = missing.collect();
    let names = rules.iter().flat_map(|r| r.none).flat_map(|kind| kind.iter()).map(|n| n.trim_start_matches('!'));
    all.extend(names.filter(|n| named(world, n).is_none()));
    all.sort_unstable();
    all.dedup();
    all
}

fn named(world: &World, name: &str) -> Option<ComponentId> {
    world.components().iter_registered().find(|(_, c)| &*c.name() == name).map(|c| c.0)
}

/// A kind of entity and where such are.
struct Kind {
    names: &'static [&'static str],
    ids: Vec<Option<ComponentId>>,
    places: Vec<ArchetypeId>,
    /// So many archetypes were looked through.
    seen: usize,
}

impl Kind {
    /// Looks through the archetypes that are new. A component nobody ever asked for has no number yet, and then nothing has it.
    #[cold]
    #[inline(never)]
    fn catch_up(&mut self, world: &World) {
        for (id, name) in self.ids.iter_mut().zip(self.names) {
            if id.is_none() {
                *id = named(world, name.trim_start_matches('!'));
                if id.is_some() {
                    (self.seen, self.places) = (0, Vec::new());
                }
            }
        }
        let fits = |a: &crate::archetype::Archetype| {
            self.ids.iter().zip(self.names).all(|(id, name)| id.is_some_and(|id| a.contains(id)) != name.starts_with('!'))
        };
        let new = world.archetypes().iter().skip(self.seen).filter(|a| fits(a)).map(|a| a.id());
        self.places.extend(new);
        self.seen = world.archetypes().len();
    }
}

/// How one rule stands.
struct Gate {
    kinds: Vec<u16>,
    /// The messages it reads.
    reads: Vec<ComponentId>,
    /// Those it writes.
    writes: Vec<ComponentId>,
    also: Option<fn(&World) -> bool>,
    more: u16,
    /// So many rounds in a row there was nothing, or something, and so many more it runs after that.
    calm: u16,
    awake: u16,
    needs: u16,
    /// When its last round ended.
    at: u32,
}

/// The rules of a schedule that are in the list.
#[derive(Default)]
pub(crate) struct Gates {
    /// For each system its gate, from 1.
    of: Vec<u16>,
    all: Vec<Gate>,
    kinds: Vec<Kind>,
}

impl Gates {
    pub(crate) const fn new() -> Gates {
        Gates { of: Vec::new(), all: Vec::new(), kinds: Vec::new() }
    }
    pub(crate) fn clear(&mut self) {
        *self = Gates::new();
    }
    /// The next system of the schedule.
    pub(crate) fn push(&mut self, name: &str, watched: Option<&Watched>) {
        let rules = IDLE.get().copied().unwrap_or_default();
        let Some((i, rule)) = rules.iter().enumerate().find(|r| r.1.rule == name) else { return self.of.push(0) };
        FOUND[i].store(true, Ordering::Relaxed);
        let mut kinds = Vec::new();
        for &names in rule.none {
            let at = self.kinds.iter().position(|k| k.names == names).unwrap_or_else(|| {
                self.kinds.push(Kind { names, ids: names.iter().map(|_| None).collect(), places: Vec::new(), seen: 0 });
                self.kinds.len() - 1
            });
            kinds.push(at as u16);
        }
        let (reads, writes) = watched.map(Watched::lists).unwrap_or_default();
        let more = rule.more.max(3);
        self.all.push(Gate { kinds, reads, writes, also: rule.also, more, calm: 0, awake: 0, needs: FIRST, at: 0 });
        self.of.push(self.all.len() as u16);
    }

    /// Whether system number `i` is left out.
    #[inline]
    pub(crate) fn rests(&mut self, i: usize, world: &World) -> bool {
        self.of[i] != 0 && self.ask(i, world)
    }

    #[inline(never)]
    fn ask(&mut self, i: usize, world: &World) -> bool {
        let gate = &mut self.all[usize::from(self.of[i]) - 1];
        let mut nothing = gate.also.is_none_or(|also| also(world)) && !news(&gate.reads, world, gate.at);
        for &k in &gate.kinds {
            if !nothing {
                break;
            }
            let kind = &mut self.kinds[usize::from(k)];
            if kind.seen < world.archetypes().len() {
                kind.catch_up(world);
            }
            nothing = kind.places.iter().all(|&a| world.archetypes().get(a).is_none_or(|a| a.is_empty()));
        }
        if !nothing {
            (gate.calm, gate.awake) = (0, gate.awake.saturating_add(1));
            if gate.awake > FIRST {
                gate.needs = gate.more;
            }
            return false;
        }
        (gate.calm, gate.awake) = (gate.calm.saturating_add(1), 0);
        gate.calm > gate.needs && Sleep::chosen() == Sleep::Yes
    }

    /// System number `i` ran. Returns whether it wrote a message although it should have had nothing to do, by [`Sleep::Doubt`].
    #[inline]
    pub(crate) fn ran(&mut self, i: usize, world: &World) -> bool {
        self.of[i] != 0 && self.note(i, world)
    }

    #[inline(never)]
    fn note(&mut self, i: usize, world: &World) -> bool {
        let gate = &mut self.all[usize::from(self.of[i]) - 1];
        let doubt = Sleep::chosen() == Sleep::Doubt && gate.calm > gate.needs;
        let now = world.read_change_tick().get();
        // Its own round had the time before this one.
        let wrong = doubt && news(&gate.writes, world, now.wrapping_sub(1));
        gate.at = now;
        wrong
    }
}

/// Whether something was written to one of these since then.
fn news(lists: &[ComponentId], world: &World, since: u32) -> bool {
    lists.iter().any(|&id| {
        // SAFETY: nobody else has the world, and only the time is read
        let ticks = unsafe { world.as_unsafe_world_cell_readonly().find_resource(id) };
        // SAFETY: as above
        ticks.is_some_and(|(_, t)| unsafe { *t.changed.get() }.get().wrapping_sub(since) as i32 >= 0)
    })
}
