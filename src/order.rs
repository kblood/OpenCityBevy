//! The same order of systems in every run. Bevy leaves two systems without a stated order to whichever thread is free first. When one
//! of them writes what the other reads, a message is heard now in one run and a frame later in the next, and from there the two games
//! go apart. Here such pairs get an order, always the same. They could not run at the same time anyway; all others still can.

use bevy::{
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

/// A trial. Bevy looks for the archetypes of a query in a hash map by their number, and so the order in which a query hands out what
/// it finds hangs on how many archetypes there were before: one resource more, and all of it changes. With as many as this before
/// the game begins, the numbers of its own ones are always the same.
const BEFORE: usize = 4096;

#[derive(Component)]
#[component(storage = "SparseSet")]
struct Pad<const N: usize>;

fn toggle<const N: usize>(who: &mut EntityWorldMut) {
    if who.contains::<Pad<N>>() {
        who.remove::<Pad<N>>();
    } else {
        who.insert(Pad::<N>);
    }
}

pub fn pad(world: &mut World) {
    let had = world.archetypes().len();
    let all = [
        toggle::<0>,
        toggle::<1>,
        toggle::<2>,
        toggle::<3>,
        toggle::<4>,
        toggle::<5>,
        toggle::<6>,
        toggle::<7>,
        toggle::<8>,
        toggle::<9>,
        toggle::<10>,
        toggle::<11>,
        toggle::<12>,
    ];
    let who = world.spawn_empty().id();
    // One of them on or off at a time, and never twice the same ones together: one archetype more each time.
    let mut n = 1usize;
    while world.archetypes().len() < BEFORE {
        all[n.trailing_zeros() as usize](&mut world.entity_mut(who));
        n += 1;
    }
    world.despawn(who);
    info!("PAD {had} archetypes before the game, now {}", world.archetypes().len());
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
    fn handed_out(more: usize, padded: bool) -> Vec<u32> {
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
        if padded {
            pad(&mut world);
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
    fn trial_a_resource_more_changes_what_a_query_hands_out_first() {
        let orders: Vec<_> = (0..=6).map(|n| handed_out(n, false)).collect();
        println!("ORDERS {orders:?}");
        assert!(orders.iter().any(|o| *o != orders[0]), "{orders:?}");
    }

    #[test]
    fn trial_with_as_many_archetypes_before_the_game_it_does_not() {
        let orders: Vec<_> = (0..=6).map(|n| handed_out(n, true)).collect();
        println!("ORDERS {orders:?}");
        assert!(orders.iter().all(|o| *o == orders[0]), "{orders:?}");
    }
}
