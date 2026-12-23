//! What each system holds: the bytes it keeps when Bevy makes it ready, the largest first.
use bevy::{
    ecs::{schedule::Schedules, system::System},
    measure::held,
    prelude::*,
};

pub fn weigh(app: &mut App) {
    app.finish();
    app.cleanup();
    let mut schedules = app.world_mut().remove_resource::<Schedules>().expect("an app has schedules");
    app.world_mut().insert_resource(Schedules::default());
    let mut all = Vec::new();
    for (label, schedule) in schedules.iter_mut() {
        let keys: Vec<_> = schedule.graph().systems.iter().map(|(key, ..)| key).collect();
        let before = held().0;
        let n = keys.len();
        for key in keys {
            let Some(s) = schedule.graph_mut().systems.get_mut(key) else { continue };
            let before = held().0;
            s.initialize(app.world_mut());
            all.push((held().0.saturating_sub(before), format!("{:?} {}", label, s.name())));
        }
        println!("weigh {label:?}: {n} systems keep {} KB", held().0.saturating_sub(before) / 1024);
    }
    all.sort_by_key(|a| std::cmp::Reverse(a.0));
    println!("weigh: {} systems keep {} KB", all.len(), all.iter().map(|a| a.0).sum::<usize>() / 1024);
    for (bytes, name) in all.iter().take(60) {
        println!("  {:6} KB {name}", bytes / 1024);
    }
    for (label, schedule) in schedules.iter_mut() {
        let a = held().0;
        let built = schedule.initialize(app.world_mut()).is_ok();
        let b = held().0;
        let (sets, edges, member) =
            (schedule.graph().system_sets.len(), schedule.graph().dependency().edge_count(), schedule.graph().hierarchy().edge_count());
        drop(std::mem::take(schedule.graph_mut()));
        let c = held().0;
        println!(
            "weigh {label:?}: put in order {built}: keeps {} KB, of it {} KB in the graph; {sets} sets, {edges} orders, {member} memberships",
            b.saturating_sub(a) / 1024,
            b.saturating_sub(c) / 1024
        );
    }
    app.world_mut().insert_resource(schedules);
}
