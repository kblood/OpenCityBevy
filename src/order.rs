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
}
