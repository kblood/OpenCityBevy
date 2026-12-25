//! Who runs the systems. Bevy hands every system of a frame to a pool of threads. Most of the game's are over in a few microseconds, less
//! than it takes to wake a thread that runs them. So the game runs them all on one thread, and the drawing side on another: that is
//! half the work for the processor, and quicker on large computers too (docs/COSTS.md, "A slow processor").

use bevy::{
    ecs::schedule::{Schedules, SingleThreadedExecutor},
    prelude::*,
    render::{ExtractSchedule, RenderApp},
};

/// One after the other on the thread the world is on, in the order they would have begun in. What a system itself spreads over the
/// threads, as Bevy does with places and with what is in sight, it still spreads.
pub struct OneByOnePlugin {
    /// The drawing side too, but for Apple's systems: there it must ask the first thread for its window, and only Bevy's own way does.
    pub drawing: bool,
}

impl OneByOnePlugin {
    /// What `--one-by-one` asks for: `off` is Bevy's way, `one` only the game's side, and otherwise it is both.
    pub fn asked(how: Option<&str>) -> Option<Self> {
        let drawing = how != Some("one");
        (how != Some("off")).then_some(Self { drawing })
    }
}

impl Plugin for OneByOnePlugin {
    fn build(&self, _: &mut App) {}

    /// Only now all schedules are there.
    fn finish(&self, app: &mut App) {
        one_by_one(app.world_mut());
        if self.drawing
            && !cfg!(target_vendor = "apple")
            && let Some(render) = app.get_sub_app_mut(RenderApp)
        {
            one_by_one(render.world_mut());
            // What is copied to the drawing side is put in place there, when the game goes on already. A new executor does not know that.
            render.edit_schedule(ExtractSchedule, |s| {
                s.set_apply_final_deferred(false);
            });
        }
    }
}

fn one_by_one(world: &mut World) {
    for (_, schedule) in world.resource_mut::<Schedules>().iter_mut() {
        schedule.set_executor(SingleThreadedExecutor::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread::{self, ThreadId};

    #[derive(Resource, Default)]
    struct Ran(Vec<(u32, ThreadId)>);
    #[derive(Component)]
    struct Thing;

    #[test]
    fn both_sides_run_one_by_one_unless_it_is_asked_otherwise() {
        let drawing = |how| OneByOnePlugin::asked(how).map(|p| p.drawing);
        assert_eq!([None, Some("all"), Some("one"), Some("off")].map(drawing), [Some(true), Some(true), Some(false), None]);
    }

    #[test]
    fn all_systems_run_on_one_thread_and_find_what_the_ones_before_have_made() {
        let mut app = App::new();
        app.init_resource::<Ran>().add_plugins(OneByOnePlugin { drawing: true });
        // Added after the plugin, as the rest of a game may be.
        app.add_systems(
            Update,
            (
                |mut commands: Commands, mut ran: ResMut<Ran>| {
                    commands.spawn(Thing);
                    ran.0.push((1, thread::current().id()));
                },
                |things: Query<&Thing>, mut ran: ResMut<Ran>| ran.0.push((1 + things.iter().count() as u32, thread::current().id())),
            )
                .chain(),
        );
        app.finish();
        app.cleanup();
        app.update();
        let here = thread::current().id();
        assert_eq!(app.world().resource::<Ran>().0, [(1, here), (2, here)]);
    }
}
