//! The same order of systems in every run. Bevy leaves two systems without a stated order to whichever thread is free first. When one
//! of them writes what the other reads, a message is heard now in one run and a frame later in the next, and from there the two games
//! go apart. Here such pairs get an order, always the same. They could not run at the same time anyway; all others still can.
//!
//! And the same order of cars and people in every query, however many resources there are: see [`FILLED`].

use bevy::{
    app::MainScheduleOrder,
    ecs::resource::IsResource,
    ecs::schedule::{
        FlattenedDependencies, NodeId, ScheduleBuildError, ScheduleBuildPass, ScheduleGraph, ScheduleLabel, SystemKey, SystemSetKey,
        graph::DiGraph,
    },
    platform::{collections::HashMap, hash::FixedHasher},
    prelude::*,
};
use indexmap::IndexSet;

/// Orders all pairs of systems that touch the same data and have no order yet. Run conditions are not looked at.
#[derive(Debug)]
struct InOrder;

impl ScheduleBuildPass for InOrder {
    type EdgeOptions = ();
    fn add_dependency(&mut self, _: NodeId, _: NodeId, _: Option<&()>) {}
    fn collapse_set(
        &mut self,
        _: SystemSetKey,
        _: &IndexSet<SystemKey, FixedHasher>,
        _: &DiGraph<NodeId>,
    ) -> impl Iterator<Item = (NodeId, NodeId)> {
        std::iter::empty()
    }

    /// Runs after Bevy's own pass has put in the places where commands are carried out: those need an order with the others too.
    fn build(
        &mut self,
        world: &mut World,
        graph: &mut ScheduleGraph,
        mut flat: FlattenedDependencies<'_>,
    ) -> Result<(), ScheduleBuildError> {
        // Only then is known what those new ones touch: everything.
        graph.initialize(world);
        let known = flat.analyze().map_err(ScheduleBuildError::FlatDependencySort)?;
        let pairs = graph.systems.get_conflicting_systems(&known, &default(), &default(), &default()).0;
        let all = flat.toposort().map_err(ScheduleBuildError::FlatDependencySort)?;
        let place: HashMap<SystemKey, usize> = all.iter().enumerate().map(|(i, key)| (*key, i)).collect();
        for (a, b, _) in pairs {
            // Always along one order that fits all that was asked for, so no circle can come of it.
            let (first, then) = if place[&a] < place[&b] { (a, b) } else { (b, a) };
            flat.add_edge(first, then);
        }
        Ok(())
    }
}

/// From now on, also for systems that are added later.
pub fn keep(app: &mut App) {
    for label in [PreStartup.intern(), Startup.intern(), Update.intern()] {
        app.edit_schedule(label, |schedule| {
            schedule.add_build_pass(InOrder);
        });
    }
}

/// So many archetypes are there before the game starts. Bevy keeps those of a query in a hash map by their number, so the order in
/// which a query hands out its groups of cars and people hangs on how many archetypes were made before them. Each resource is one:
/// with one more or less, whoever comes first is another one, and every run of the game another run. Filled up to a fixed number,
/// the game's own archetypes have the same numbers whatever resources there are.
///
/// It has to be more than the game has by itself: about 725 without a window, at the end of 2026. The filling up takes 7 ms and 5 MB.
/// To raise it changes every run once: do it on purpose, with nothing else that moves traffic. What first comes after the start, such
/// as a resource of a mission, still moves those that come after it: put resources in when the app is built. `tests/same_run.rs`
/// counts the others, see [`late`].
pub const FILLED: usize = 4096;

/// How many archetypes there were before the filling up.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct Before(pub usize);

/// One on or off at a time, and never twice the same ones together, is one archetype more each time.
#[derive(Component)]
#[component(storage = "SparseSet")]
struct Pad<const N: usize>;

const PADS: usize = 13;
const _: () = assert!(FILLED < 1 << PADS, "more of them need more kinds of pads");

macro_rules! for_all_pads {
    ($what:ident) => {
        [
            $what::<0>,
            $what::<1>,
            $what::<2>,
            $what::<3>,
            $what::<4>,
            $what::<5>,
            $what::<6>,
            $what::<7>,
            $what::<8>,
            $what::<9>,
            $what::<10>,
            $what::<11>,
            $what::<12>,
        ]
    };
}

/// Every archetype has a table as long as the highest number of a component in it, and of a bundle that went in or out. Called
/// first of all, before Bevy's plugins, the pads get low numbers, and those tables stay short.
pub fn small_pads(app: &mut App) {
    fn all<const N: usize>(world: &mut World) {
        world.register_bundle::<Pad<N>>();
    }
    let world = app.world_mut();
    let all: [fn(&mut World); PADS] = for_all_pads!(all);
    for register in all {
        register(world);
    }
}

fn toggle<const N: usize>(who: &mut EntityWorldMut) {
    if who.contains::<Pad<N>>() {
        who.remove::<Pad<N>>();
    } else {
        who.insert(Pad::<N>);
    }
}

/// Makes archetypes until there are `to`. Returns how many there were, or what to do when there were too many already.
fn fill(world: &mut World, to: usize) -> Result<usize, String> {
    let had = world.archetypes().len();
    if had > to {
        return Err(format!(
            "{had} archetypes before the game, and only {to} are planned for: raise FILLED in src/order.rs well above that. All runs \
             change once by it."
        ));
    }
    let toggles: [fn(&mut EntityWorldMut); PADS] = for_all_pads!(toggle);
    let who = world.spawn_empty().id();
    let mut n = 1usize;
    while world.archetypes().len() < to {
        toggles[n.trailing_zeros() as usize](&mut world.entity_mut(who));
        n += 1;
    }
    world.despawn(who);
    Ok(had)
}

#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct Filling;

/// Before everything else that runs, and after everything that is put in when the app is built.
pub fn fill_up(app: &mut App) {
    app.init_resource::<Before>().add_systems(Filling, |world: &mut World| {
        let had = world.archetypes().len();
        world.resource_mut::<Before>().0 = had;
        match fill(world, FILLED) {
            Ok(had) => info!("{had} archetypes before the game, filled up to {FILLED}"),
            Err(text) => error!("{text}"),
        }
    });
    app.world_mut().resource_mut::<MainScheduleOrder>().startup_labels.insert(0, Filling.intern());
}

/// How many resources came only after the filling up. The city and what is read from it have to.
pub fn late(world: &World) -> usize {
    let Some(resource) = world.components().component_id::<IsResource>() else { return 0 };
    world.archetypes().iter().filter(|a| a.id().index() >= FILLED && a.contains(resource)).count()
}

/// The names of the components of each resource that came only after the filling up, one resource per item.
pub fn late_names(world: &World) -> Vec<String> {
    let Some(resource) = world.components().component_id::<IsResource>() else { return Vec::new() };
    world
        .archetypes()
        .iter()
        .filter(|a| a.id().index() >= FILLED && a.contains(resource))
        .map(|a| {
            a.components()
                .iter()
                .map(|&id| world.components().get_info(id).map_or(format!("{id:?}"), |i| format!("{:?}", i.name())))
                .collect::<Vec<_>>()
                .join(" + ")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::schedule::Schedules;

    #[derive(Message)]
    struct News;
    #[derive(Resource, Default)]
    struct Heard(Vec<u32>);

    /// Someone tells, someone else hears and notes it, and a third notes something too; nobody says who is first.
    /// How many pairs of them are left like that.
    fn unordered(kept: bool) -> usize {
        let mut app = App::new();
        app.add_message::<News>().init_resource::<Heard>();
        if kept {
            keep(&mut app);
        }
        app.add_systems(Update, |mut news: MessageWriter<News>| {
            news.write(News);
        });
        app.add_systems(Update, |mut news: MessageReader<News>, mut heard: ResMut<Heard>| heard.0.push(news.read().count() as u32));
        app.add_systems(Update, |mut heard: ResMut<Heard>| heard.0.push(7));
        app.update();
        app.world().resource::<Schedules>().get(Update).unwrap().graph().conflicting_systems().0.len()
    }

    #[test]
    fn whoever_touches_the_same_has_an_order() {
        assert!(unordered(false) > 0);
        assert_eq!(unordered(true), 0);
    }
    #[derive(Resource)]
    struct More<const N: usize>;
    #[derive(Component)]
    struct Car(u32);
    #[derive(Component)]
    struct Kind<const N: usize>;

    /// In which order a query hands out six cars of six kinds, after so many resources.
    fn handed_out(more: usize, filled: bool) -> Vec<u32> {
        let mut world = World::new();
        let all: [fn(&mut World); 6] = [
            |w| w.insert_resource(More::<0>),
            |w| w.insert_resource(More::<1>),
            |w| w.insert_resource(More::<2>),
            |w| w.insert_resource(More::<3>),
            |w| w.insert_resource(More::<4>),
            |w| w.insert_resource(More::<5>),
        ];
        all.iter().take(more).for_each(|insert| insert(&mut world));
        if filled {
            fill(&mut world, FILLED).unwrap();
            assert_eq!(world.archetypes().len(), FILLED);
        }
        let mut cars = world.query::<&Car>();
        world.spawn((Car(0), Kind::<0>));
        world.spawn((Car(1), Kind::<1>));
        world.spawn((Car(2), Kind::<2>));
        world.spawn((Car(3), Kind::<3>));
        world.spawn((Car(4), Kind::<4>));
        world.spawn((Car(5), Kind::<5>));
        cars.iter(&world).map(|c| c.0).collect()
    }

    #[test]
    fn a_resource_more_does_not_change_who_comes_first() {
        let orders = |filled| (0..=6).map(|n| handed_out(n, filled)).collect::<Vec<_>>();
        let (as_bevy_does, ours) = (orders(false), orders(true));
        assert!(ours.iter().all(|o| *o == ours[0]), "{ours:?}");
        assert!(as_bevy_does.iter().any(|o| *o != as_bevy_does[0]), "Bevy keeps the order by itself now: the filling up can go");
    }

    #[test]
    fn too_many_archetypes_say_which_number_to_raise() {
        let mut world = World::new();
        let had = world.archetypes().len();
        assert_eq!(fill(&mut world, had + 3), Ok(had));
        assert_eq!(fill(&mut world, had + 3), Ok(had + 3), "just enough");
        let text = fill(&mut world, had + 2).unwrap_err();
        assert!(text.contains("raise FILLED in src/order.rs"), "{text}");
    }

    /// Whatever starts with the app comes after it.
    #[test]
    fn the_filling_up_is_first() {
        let mut app = App::new();
        fill_up(&mut app);
        app.add_systems(PreStartup, |all: &bevy::ecs::archetype::Archetypes| assert!(all.len() >= FILLED));
        app.update();
        let before = app.world().resource::<Before>().0;
        assert!(before > 0 && before < FILLED, "{before}");
        assert_eq!(late(app.world()), 0);
        app.insert_resource(More::<0>);
        assert_eq!(late(app.world()), 1);
    }
}
