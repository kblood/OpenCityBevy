//! The police on the bay: their boats go where they want them.

use crate::core::Between;
use bevy::prelude::*;
use oc_police::wants::Course;
use oc_water::wants::Sail;

pub struct BayJoin;
impl Plugin for BayJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, courses.in_set(Between::Begin));
    }
}

fn courses(
    mut commands: Commands,
    mut boats: Query<(Entity, &Course, Option<&mut Sail>), Changed<Course>>,
    mut done: RemovedComponents<Course>,
) {
    for (boat, c, sail) in &mut boats {
        let new = Sail { to: c.to, pace: c.pace, stop: c.stop };
        match sail {
            Some(mut sail) => _ = sail.set_if_neq(new),
            None => _ = commands.entity(boat).try_insert(new),
        }
    }
    for boat in done.read() {
        if let Ok(mut boat) = commands.get_entity(boat) {
            boat.try_remove::<Sail>();
        }
    }
}
