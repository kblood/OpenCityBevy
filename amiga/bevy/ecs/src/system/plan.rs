//! CHANGED for the Amiga, all of this: the parameters of a system are collected by one piece of code for all systems.
//!
//! In Bevy every system has a copy of its own of the code that looks its parameters up, a third of all code that runs in a round. An
//! Amiga with Emu68 pays for every different piece of code. So here a system has a list, made once, of what goes where, and [`enter`]
//! follows it. What the list has no word for is still done by [`SystemParam::get_param`].

use super::{SystemMeta, SystemParam, SystemParamValidationError};
use crate::{
    archetype::ArchetypeGeneration,
    change_detection::{ComponentTicksMut, ComponentTicksRef, Tick},
    component::ComponentId,
    entity::{Entities, EntityAllocator},
    query::{take_new_archetypes, QueryData, QueryFilter, QueryState},
    world::{unsafe_world_cell::UnsafeWorldCell, WorldId},
};
use alloc::vec::Vec;
use core::{
    ptr::NonNull,
    sync::atomic::{AtomicBool, Ordering},
};

/// Somewhere in the program is a query within a query. Then each must be asked itself, so that it tells the inner one of news.
pub(crate) static NESTED: AtomicBool = AtomicBool::new(false);

/// The error if it is not there.
type Missing = fn() -> SystemParamValidationError;
type Refresh = unsafe fn(*mut u8, UnsafeWorldCell);
type Fetch = unsafe fn(*mut u8, &SystemMeta, UnsafeWorldCell, Tick, *mut u8) -> Result<(), SystemParamValidationError>;

#[derive(Clone, Copy)]
enum How {
    Read(Missing),
    Write(Missing),
    MaybeRead,
    MaybeWrite,
    /// A reference to the state itself.
    Own,
    Query(Refresh),
    Entities,
    Allocator,
    Other(Fetch),
}

#[derive(Clone, Copy)]
struct Step {
    how: How,
    /// Where its state lies in the system, and where it belongs among the parameters, in bytes.
    state: u32,
    item: u32,
}

/// What a system takes, in order.
pub struct Plan {
    steps: Vec<Step>,
}

/// `Res` of any resource. It has the same fields in the same order, and both are `repr(C)`.
#[repr(C)]
pub(super) struct AnyRes<'w> {
    value: NonNull<u8>,
    ticks: ComponentTicksRef<'w>,
}

/// `ResMut` of any resource, as above.
#[repr(C)]
pub(super) struct AnyResMut<'w> {
    value: NonNull<u8>,
    ticks: ComponentTicksMut<'w>,
}

/// `Query` of anything, as above.
#[repr(C)]
struct AnyQuery<'w> {
    world: UnsafeWorldCell<'w>,
    state: *mut u8,
    last_run: Tick,
    this_run: Tick,
}

/// How a `QueryState` of anything begins, as above.
#[repr(C)]
struct AnyQueryState {
    world_id: WorldId,
    archetype_generation: ArchetypeGeneration,
}

impl Plan {
    fn add(&mut self, how: How, state: usize, item: usize) {
        self.steps.push(Step { how, state: state as u32, item: item as u32 });
    }
    /// A `Res<T>` by its `ComponentId`.
    pub(crate) fn read(&mut self, missing: Missing, state: usize, item: usize) {
        self.add(How::Read(missing), state, item);
    }
    /// A `ResMut<T>` by its `ComponentId`.
    pub(crate) fn write(&mut self, missing: Missing, state: usize, item: usize) {
        self.add(How::Write(missing), state, item);
    }
    /// An `Option<Res<T>>`.
    pub(super) fn maybe_read(&mut self, state: usize, item: usize) {
        self.add(How::MaybeRead, state, item);
    }
    /// An `Option<ResMut<T>>`.
    pub(super) fn maybe_write(&mut self, state: usize, item: usize) {
        self.add(How::MaybeWrite, state, item);
    }
    /// Nothing but a mutable reference to the state, which has a size known to the compiler.
    pub(crate) fn own(&mut self, state: usize, item: usize) {
        self.add(How::Own, state, item);
    }
    /// A `Query<D, F>`.
    pub(super) fn query<D: QueryData + 'static, F: QueryFilter + 'static>(&mut self, state: usize, item: usize) {
        /// # Safety
        /// It is the state of this query, of this world, and nobody else has it.
        unsafe fn refresh<D: QueryData + 'static, F: QueryFilter + 'static>(state: *mut u8, world: UnsafeWorldCell) {
            unsafe { &mut *state.cast::<QueryState<D, F>>() }.update_archetypes_unsafe_world_cell(world);
        }
        self.add(How::Query(refresh::<D, F>), state, item);
    }
    pub(super) fn entities(&mut self, item: usize) {
        self.add(How::Entities, 0, item);
    }
    pub(super) fn allocator(&mut self, item: usize) {
        self.add(How::Allocator, 0, item);
    }
    /// Any other parameter, by its own `get_param`.
    pub fn other<P: SystemParam>(&mut self, state: usize, item: usize) {
        /// # Safety
        /// As for `get_param`, with room for the parameter at `item`.
        unsafe fn fetch<P: SystemParam>(
            state: *mut u8,
            meta: &SystemMeta,
            world: UnsafeWorldCell,
            tick: Tick,
            item: *mut u8,
        ) -> Result<(), SystemParamValidationError> {
            unsafe {
                let it = P::get_param(&mut *state.cast::<P::State>(), meta, world, tick)?;
                item.cast::<P::Item<'_, '_>>().write(it);
            }
            Ok(())
        }
        self.add(How::Other(fetch::<P>), state, item);
    }
}

/// What all function systems have in common. It is the first thing in each of them, so that the shared code needs one address.
pub(super) struct Common {
    pub(super) meta: SystemMeta,
    /// Used to take a different change ticking approach for exclusive systems;
    /// external users should use [`SystemAccess::is_exclusive`](super::SystemAccess::is_exclusive) via
    /// [`System::initialize`](super::System::initialize) instead.
    pub(super) is_exclusive: bool,
    /// The parameters, and the world the system was made ready for. None before that.
    plan: Option<(WorldId, Plan)>,
    /// While it runs: its tick, and what the world's was.
    tick: Tick,
    before: Tick,
}

impl Common {
    pub(super) fn new(meta: SystemMeta) -> Self {
        Common { meta, is_exclusive: false, plan: None, tick: Tick::new(0), before: Tick::new(0) }
    }
    /// To be called when the state is there: it lies `state` bytes after the beginning of this.
    pub(super) fn plan<P: SystemParam>(&mut self, world: WorldId, state: usize) {
        let mut plan = Plan { steps: Vec::new() };
        P::plan(&mut plan, state, 0);
        plan.steps.shrink_to_fit();
        self.plan = Some((world, plan));
    }
}

/// What every system does before it runs. Fills in its parameters.
///
/// # Safety
/// - `system` is the address of a whole system that begins with its [`Common`], and nobody else has it.
/// - `params` has room for the parameters that were planned.
/// - The system may access the world as it said in `initialize`.
#[inline(never)]
pub(super) unsafe fn enter(
    system: *mut Common,
    world: UnsafeWorldCell,
    params: *mut u8,
) -> Result<(), SystemParamValidationError> {
    // SAFETY: nobody else has it
    let common = unsafe { &mut *system };
    let Some((world_id, plan)) = &common.plan else {
        panic!("System's state was not found. Did you forget to initialize this system before running it?");
    };
    assert_eq!(*world_id, world.id(), "Encountered a mismatched World. A System cannot be used with Worlds other than the one it was initialized with.");
    if common.is_exclusive {
        // SAFETY: an exclusive system has sole access to the world.
        let world = unsafe { world.world_mut() };
        common.tick = world.change_tick();
        common.before = world.last_change_tick();
        world.last_change_tick = common.meta.last_run;
    } else {
        common.tick = world.increment_change_tick();
    }
    let (tick, last_run) = (common.tick, common.meta.last_run);
    for step in &plan.steps {
        // SAFETY: the offsets were made for this system. Each state is only given to its own parameter. Every kind of step writes what has
        // the size and the fields of its parameter.
        unsafe {
            let state = system.cast::<u8>().add(step.state as usize);
            let item = params.add(step.item as usize);
            match step.how {
                How::Read(_) | How::MaybeRead => {
                    let found = world.find_resource(*state.cast::<ComponentId>()).map(|(value, ticks)| AnyRes {
                        value: value.into(),
                        ticks: ComponentTicksRef::from_tick_cells(ticks, last_run, tick),
                    });
                    match (found, step.how) {
                        (Some(found), _) => item.cast::<AnyRes>().write(found),
                        (None, How::Read(missing)) => {
                            give_back(common, world);
                            return Err(missing());
                        }
                        (None, _) => item.cast::<Option<AnyRes>>().write(None),
                    }
                }
                How::Write(_) | How::MaybeWrite => {
                    let found = world.find_resource(*state.cast::<ComponentId>()).map(|(value, ticks)| {
                        let mut ticks = ComponentTicksMut::from_tick_cells(ticks, last_run, tick);
                        ticks.summary_tick = None;
                        AnyResMut { value: value.into(), ticks }
                    });
                    match (found, step.how) {
                        (Some(found), _) => item.cast::<AnyResMut>().write(found),
                        (None, How::Write(missing)) => {
                            give_back(common, world);
                            return Err(missing());
                        }
                        (None, _) => item.cast::<Option<AnyResMut>>().write(None),
                    }
                }
                How::Own => item.cast::<*mut u8>().write(state),
                How::Query(refresh) => {
                    if (*state.cast::<AnyQueryState>()).archetype_generation != world.archetypes().generation() {
                        if NESTED.load(Ordering::Relaxed) {
                            refresh(state, world);
                        } else {
                            take_new_archetypes(state.cast(), world);
                        }
                    }
                    item.cast::<AnyQuery>().write(AnyQuery { world, state, last_run, this_run: tick });
                }
                How::Entities => item.cast::<&Entities>().write(world.entities()),
                How::Allocator => item.cast::<&EntityAllocator>().write(world.entity_allocator()),
                How::Other(fetch) => {
                    if let Err(error) = fetch(state, &common.meta, world, tick, item) {
                        give_back(common, world);
                        return Err(error);
                    }
                }
            }
        }
    }
    Ok(())
}

/// The world gets its tick back.
fn give_back(common: &Common, world: UnsafeWorldCell) {
    if common.is_exclusive {
        // SAFETY: an exclusive system has sole access to the world, and none of its parameters is in use any more.
        unsafe { world.world_mut() }.last_change_tick = common.before;
    }
}

/// What every system does after it ran.
///
/// # Safety
/// After [`enter`] with the same system and world; its parameters are gone.
#[inline(never)]
pub(super) unsafe fn leave(system: *mut Common, world: UnsafeWorldCell) {
    // SAFETY: nobody else has it
    let common = unsafe { &mut *system };
    common.meta.last_run = common.tick;
    if common.is_exclusive {
        // SAFETY: The system has exclusive access to the world.
        let all = unsafe { world.world_mut() };
        all.flush();
        common.meta.last_run = all.increment_change_tick();
        give_back(common, world);
    }
}
