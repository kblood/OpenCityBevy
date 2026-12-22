//! The streets that the groups hold: their ground goes on the player's maps, and the work they give is the goal while no mission has
//! one.

use crate::core::Between;
use bevy::prelude::*;
use oc_contract::Goal;
use oc_hideouts::wants::{Grounds, Work};
use oc_hud::wants::{MapGround, MapGrounds};
use oc_missions::wants::{Ring, Rings};

/// The ring on the ground where the work is done.
const RING: u32 = 0xe8c24a;

pub struct TurfJoin;
impl Plugin for TurfJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (grounds, goal).in_set(Between::Answer));
    }
}

fn grounds(theirs: Res<Grounds>, mut map: ResMut<MapGrounds>) {
    if theirs.is_changed() {
        map.0 = theirs
            .0
            .iter()
            .map(|g| {
                let [_, r, green, b] = g.colour.to_be_bytes();
                MapGround { name: format!("{}: {}", g.name, g.group), at: Vec2::new(g.at.x, g.at.z), radius: g.radius, ink: [r, green, b] }
            })
            .collect();
    }
}

/// As the work on the farm.
fn goal(work: Res<Work>, mut goal: ResMut<Goal>, mut rings: ResMut<Rings>) {
    let Some(aim) = work.0.as_ref().filter(|_| goal.text.is_empty()) else { return };
    *goal = Goal { text: aim.text.clone(), seconds_left: Some(aim.left), count: None };
    rings.0.push(Ring { at: aim.at, radius: 1.6, colour: RING });
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_hideouts::wants::{Aim, Ground};

    #[test]
    fn the_map_has_their_ground_and_a_mission_goes_before_their_work() {
        let mut app = App::new();
        app.add_plugins(TurfJoin).init_resource::<MapGrounds>().init_resource::<Goal>().init_resource::<Rings>();
        let ground = Ground { name: "Quay Corner", group: "The Tide", at: Vec3::new(5.0, 0.0, -7.0), radius: 50.0, colour: 0x102030 };
        let aim = Aim { text: "Bring it".into(), left: 9.0, at: Vec3::X };
        app.insert_resource(Grounds(vec![ground])).insert_resource(Work(Some(aim)));
        app.update();
        let map = &app.world().resource::<MapGrounds>().0;
        assert_eq!((map[0].name.as_str(), map[0].at, map[0].ink), ("Quay Corner: The Tide", Vec2::new(5.0, -7.0), [0x10, 0x20, 0x30]));
        let goal = app.world().resource::<Goal>();
        assert_eq!((goal.text.as_str(), goal.seconds_left), ("Bring it", Some(9.0)));
        assert_eq!(app.world().resource::<Rings>().0.len(), 1);
        app.insert_resource(Goal { text: "Find Ada".into(), ..default() });
        app.update();
        assert!(app.world().resource::<Goal>().text == "Find Ada" && app.world().resource::<Rings>().0.len() == 1);
    }
}
