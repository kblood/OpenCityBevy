#[cfg(feature = "std")]
use core::panic::AssertUnwindSafe;

use alloc::vec::Vec;
use fixedbitset::FixedBitSet;

#[cfg(feature = "trace")]
use alloc::string::ToString as _;
#[cfg(feature = "trace")]
use tracing::info_span;

#[cfg(feature = "std")]
use crate::{error::BevyError, system::BoxedSystem};
use crate::{
    error::{ErrorContext, ErrorHandler},
    schedule::{
        is_apply_deferred, BoxedCondition, ConditionWithAccess, SystemExecutor, SystemSchedule,
    },
    system::{Gates, RunSystemError, ScheduleSystem, Sleepers, Watched},
    world::World,
};

#[cfg(feature = "hotpatching")]
use crate::{change_detection::DetectChanges, HotPatchChanges};

use super::__rust_begin_short_backtrace;

/// Runs the schedule using a single thread.
///
/// Useful if you're dealing with a single-threaded environment, saving your threads for
/// other things, or just trying minimize overhead.
#[derive(Default)]
pub struct SingleThreadedExecutor {
    /// System sets whose conditions have been evaluated.
    evaluated_sets: FixedBitSet,
    /// Systems that have run or been skipped.
    completed_systems: FixedBitSet,
    /// Systems that have run but have not had their buffers applied.
    unapplied_systems: FixedBitSet,
    /// For every system where its sets with conditions end in `sets`; they begin where those of the system before end.
    ends: Vec<usize>,
    sets: Vec<usize>,
    /// Systems with something to put off at all.
    deferring: FixedBitSet,
    /// The systems that only apply what others put off. Asking each system what it is would run code of each.
    applying: FixedBitSet,
    /// CHANGED for the Amiga: the systems that are left out while there is nothing for them to do.
    sleepers: Sleepers,
    /// CHANGED for the Amiga: and those that are left out while what they are about is not there.
    gates: Gates,
    /// CHANGED for the Amiga: where its systems begin in the list of times.
    #[cfg(feature = "std")]
    first: usize,
    /// Setting when true applies deferred system buffers after all systems have run
    apply_final_deferred: bool,
}

impl SystemExecutor for SingleThreadedExecutor {
    fn init(&mut self, schedule: &SystemSchedule) {
        // pre-allocate space
        let sys_count = schedule.system_ids.len();
        let set_count = schedule.set_ids.len();
        self.evaluated_sets = FixedBitSet::with_capacity(set_count);
        self.completed_systems = FixedBitSet::with_capacity(sys_count);
        self.unapplied_systems = FixedBitSet::with_capacity(sys_count);
        self.ends.clear();
        self.sets.clear();
        for sets in &schedule.sets_with_conditions_of_systems {
            self.sets.extend(sets.ones());
            self.ends.push(self.sets.len());
        }
        self.sets.shrink_to_fit();
        self.deferring = FixedBitSet::with_capacity(sys_count);
        self.applying = FixedBitSet::with_capacity(sys_count);
        self.sleepers.clear();
        self.gates.clear();
        #[cfg(feature = "std")]
        {
            self.first = crate::schedule::slow::enter(schedule.systems.iter().map(|s| &s.system));
        }
        for (i, system) in schedule.systems.iter().enumerate() {
            let watched = system.system.watched();
            self.gates.push(&system.system.name(), watched.as_ref());
            self.sleepers.push(watched.filter(Watched::complete).filter(|_| !system.system.has_deferred()));
            self.applying.set(i, is_apply_deferred(&*system.system));
            self.deferring.set(i, system.system.has_deferred());
        }
    }

    fn run(
        &mut self,
        schedule: &mut SystemSchedule,
        world: &mut World,
        _skip_systems: Option<&FixedBitSet>,
        error_handler: ErrorHandler,
    ) {
        // If stepping is enabled, make sure we skip those systems that should
        // not be run.
        #[cfg(feature = "bevy_debug_stepping")]
        if let Some(skipped_systems) = _skip_systems {
            // mark skipped systems as completed
            self.completed_systems |= skipped_systems;
        }

        #[cfg(feature = "hotpatching")]
        let hotpatch_tick = world
            .get_resource_ref::<HotPatchChanges>()
            .map(|r| r.last_changed())
            .unwrap_or_default();

        let mut begin = 0;
        for system_index in 0..schedule.systems.len() {
            let system = &mut schedule.systems[system_index].system;
            // CHANGED for the Amiga: notes what runs while a round takes long.
            #[cfg(feature = "std")]
            crate::schedule::slow::step(system);
            #[cfg(feature = "std")]
            let mut timer = crate::schedule::slow::timer(self.first + system_index);

            #[cfg(feature = "trace")]
            let name = system.name();
            #[cfg(feature = "trace")]
            let should_run_span = info_span!("check_conditions", name = name.to_string()).entered();

            let mut should_run = !self.completed_systems.contains(system_index);
            let end = self.ends[system_index];
            for &set_idx in &self.sets[core::mem::replace(&mut begin, end)..end] {
                if self.evaluated_sets.contains(set_idx) {
                    continue;
                }

                // evaluate system set's conditions
                let set_conditions_met = evaluate_and_fold_conditions(
                    &mut schedule.set_conditions[set_idx],
                    world,
                    error_handler,
                    system,
                    true,
                );

                if !set_conditions_met {
                    self.completed_systems
                        .union_with(&schedule.systems_in_sets_with_conditions[set_idx]);
                }

                should_run &= set_conditions_met;
                self.evaluated_sets.insert(set_idx);
            }

            // evaluate system's conditions
            let system_conditions_met = evaluate_and_fold_conditions(
                &mut schedule.system_conditions[system_index],
                world,
                error_handler,
                system,
                false,
            );

            should_run &= system_conditions_met;

            #[cfg(feature = "trace")]
            should_run_span.exit();

            #[cfg(feature = "hotpatching")]
            if hotpatch_tick.is_newer_than(system.get_last_run(), world.change_tick()) {
                system.refresh_hotpatch();
            }

            // system has either been skipped or will run
            self.completed_systems.insert(system_index);

            if !should_run {
                continue;
            }

            if self.applying.contains(system_index) {
                #[cfg(feature = "std")]
                {
                    timer.1 = true;
                }
                self.apply_deferred(schedule, world, error_handler);
                continue;
            }

            if self.gates.rests(system_index, world) {
                continue;
            }

            #[cfg(feature = "std")]
            {
                timer.1 = true;
            }

            let f = |system: &mut ScheduleSystem, world: &mut World| {
                let result = __rust_begin_short_backtrace::run_without_applying_deferred(system, world);
                let well = result.is_ok();
                if let Err(RunSystemError::Failed(err)) = result {
                    error_handler(
                        err,
                        ErrorContext::System {
                            name: system.name(),
                            last_run: system.get_last_run(),
                        },
                    );
                }
                well
            };
            let run = |world: &mut World| {
                #[cfg(feature = "std")]
                {
                    let mut well = false;
                    handle_unwind(|system| well = f(system, world), system, error_handler, "System panicked");
                    well
                }
                #[cfg(not(feature = "std"))]
                f(system, world)
            };
            if self.sleepers.run(system_index, world, run) {
                #[cfg(feature = "std")]
                std::eprintln!("would have slept, but did something: {}", system.name());
            }

            if self.gates.ran(system_index, world) {
                #[cfg(feature = "std")]
                std::eprintln!("should have had nothing to do, but said something: {}", system.name());
            }

            if self.deferring.contains(system_index) {
                self.unapplied_systems.insert(system_index);
            }
        }

        if self.apply_final_deferred {
            self.apply_deferred(schedule, world, error_handler);
        }
        self.evaluated_sets.clear();
        self.completed_systems.clear();
    }

    fn set_apply_final_deferred(&mut self, apply_final_deferred: bool) {
        self.apply_final_deferred = apply_final_deferred;
    }
}

impl SingleThreadedExecutor {
    /// Creates a new single-threaded executor for use in a [`Schedule`].
    ///
    /// [`Schedule`]: crate::schedule::Schedule
    pub const fn new() -> Self {
        Self {
            evaluated_sets: FixedBitSet::new(),
            completed_systems: FixedBitSet::new(),
            unapplied_systems: FixedBitSet::new(),
            ends: Vec::new(),
            sets: Vec::new(),
            deferring: FixedBitSet::new(),
            applying: FixedBitSet::new(),
            sleepers: Sleepers::new(),
            gates: Gates::new(),
            #[cfg(feature = "std")]
            first: 0,
            apply_final_deferred: true,
        }
    }

    fn apply_deferred(
        &mut self,
        schedule: &mut SystemSchedule,
        world: &mut World,
        error_handler: ErrorHandler,
    ) {
        for system_index in self.unapplied_systems.ones() {
            let system = &mut schedule.systems[system_index].system;
            #[cfg(not(feature = "std"))]
            {
                system.apply_deferred(world);
                let _ = error_handler;
            }

            #[cfg(feature = "std")]
            {
                handle_unwind(
                    |system| system.apply_deferred(world),
                    system,
                    error_handler,
                    "Encountered a panic while applying system buffers",
                );
            }
        }

        self.unapplied_systems.clear();
    }
}

fn evaluate_and_fold_conditions(
    conditions: &mut [ConditionWithAccess],
    world: &mut World,
    error_handler: ErrorHandler,
    for_system: &ScheduleSystem,
    on_set: bool,
) -> bool {
    #[cfg(feature = "hotpatching")]
    let hotpatch_tick = world
        .get_resource_ref::<HotPatchChanges>()
        .map(|r| r.last_changed())
        .unwrap_or_default();

    #[expect(
        clippy::unnecessary_fold,
        reason = "Short-circuiting here would prevent conditions from mutating their own state as needed."
    )]
    conditions
        .iter_mut()
        .map(|ConditionWithAccess { condition, .. }| {
            #[cfg(feature = "hotpatching")]
            if hotpatch_tick.is_newer_than(condition.get_last_run(), world.change_tick()) {
                condition.refresh_hotpatch();
            }
            let f = |condition: &mut BoxedCondition| {
                __rust_begin_short_backtrace::readonly_run(&mut **condition, world).unwrap_or_else(
                    |err| {
                        if let RunSystemError::Failed(err) = err {
                            error_handler(
                                err,
                                ErrorContext::RunCondition {
                                    name: condition.name(),
                                    last_run: condition.get_last_run(),
                                    system: for_system.name(),
                                    on_set,
                                },
                            );
                        };
                        false
                    },
                )
            };
            #[cfg(not(feature = "std"))]
            let result = {
                let mut f = f;
                f(condition)
            };
            #[cfg(feature = "std")]
            let result =
                handle_unwind_in_run_condition(f, condition, for_system, on_set, error_handler);
            result
        })
        .fold(true, |acc, res| acc && res)
}

/// Handle a potential panic by invoking the error handler
#[cfg(feature = "std")]
fn handle_unwind(
    f: impl FnOnce(&mut BoxedSystem),
    system: &mut BoxedSystem,
    error_handler: ErrorHandler,
    error_message: &str,
) {
    let potential_unwind = std::panic::catch_unwind(AssertUnwindSafe(|| f(system)));
    if let Err(payload) = potential_unwind {
        __rust_begin_short_backtrace::error_handler(
            error_handler,
            BevyError::panic(error_message, payload),
            ErrorContext::System {
                name: system.name(),
                last_run: system.get_last_run(),
            },
        );
    }
}

/// Handle a potential panic by invoking the error handler
#[cfg(feature = "std")]
fn handle_unwind_in_run_condition(
    f: impl FnOnce(&mut BoxedCondition) -> bool,
    condition: &mut BoxedCondition,
    for_system: &ScheduleSystem,
    on_set: bool,
    error_handler: ErrorHandler,
) -> bool {
    let potential_unwind = std::panic::catch_unwind(AssertUnwindSafe(|| f(condition)));
    match potential_unwind {
        Ok(r) => r,
        Err(payload) => {
            let err = BevyError::panic("Encountered panic", payload);
            __rust_begin_short_backtrace::error_handler(
                error_handler,
                err,
                ErrorContext::RunCondition {
                    name: condition.name(),
                    last_run: condition.get_last_run(),
                    system: for_system.name(),
                    on_set,
                },
            );
            false
        }
    }
}
