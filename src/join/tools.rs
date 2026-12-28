//! What whoever works at a lock, a safe or a box has in their hands: seen from outside, between the hands that [`super::theft`] sets.

use super::shapes::dress;
use crate::{
    look::*,
    stage::{Drawn, Stage},
};
use bevy::{
    camera::{primitives::Aabb, visibility::NoFrustumCulling},
    mesh::MeshTag,
    prelude::*,
};
use oc_contract::{Body, Phase, Player};
use oc_figures::wants as figures;
use oc_theft::{
    kit::Tool,
    wants::{Gear, Place, Working},
};
use std::collections::HashMap;

pub struct ToolsJoin;
impl Plugin for ToolsJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, show.in_set(Phase::Show).run_if(resource_exists::<Stage>));
    }
}

#[derive(Component)]
struct InHands(Entity, Gear);
/// Somebody else than the player who works with this, between the hands they hold out for it.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub struct Uses(pub Gear);

pub fn gear(w: &Working) -> Option<Gear> {
    w.gear.or(match (w.place, w.tool) {
        (Some(Place::Door), Some(Tool::Bar)) => Some(Gear::Bar),
        (Some(Place::Door), Some(Tool::Pick)) => Some(Gear::Pick),
        (Some(Place::Door), Some(Tool::Reader)) => Some(Gear::Reader),
        _ => None,
    })
}

/// Where the hands hold it, left and right, before somebody whose hands are never quite still.
pub fn grip(gear: Gear, stir: f32) -> figures::Holds {
    let (left, right) = match gear {
        // One hand over the other: it goes down between the pane and the door.
        Gear::Bar => (Vec3::new(0.03, 1.12 + stir, 0.42), Vec3::new(-0.02, 1.3 + 2.0 * stir, 0.4)),
        Gear::Reader => (Vec3::new(0.1, 1.1, 0.36), Vec3::new(-0.1, 1.1 + 0.3 * stir, 0.36)),
        Gear::Pick => (Vec3::new(0.09, 1.0, 0.42), Vec3::new(-0.05, 0.98 + stir, 0.42)),
        Gear::Cutters => (Vec3::new(0.03, 1.16, 0.4), Vec3::new(-0.05, 1.14 + stir, 0.38)),
        Gear::Drill => (Vec3::new(0.03, 0.8, 0.44), Vec3::new(-0.05, 0.82 + 0.5 * stir, 0.26)),
    };
    figures::Holds { hands: [left, right], fists: gear != Gear::Reader, bent: matches!(gear, Gear::Pick | Gear::Drill) }
}

/// Where a thing is from the feet of who holds it.
fn middle(gear: Gear, hands: [Vec3; 2]) -> Vec3 {
    if gear == Gear::Reader { (hands[0] + hands[1]) / 2.0 } else { hands[1] }
}

fn show(
    mut commands: Commands,
    (working, stage): (Res<Working>, Res<Stage>),
    mut meshes: ResMut<Assets<Mesh>>,
    people: Query<(Entity, &Body, &figures::Holds, Has<Player>, Option<&Uses>), (Without<figures::Unseen>, Or<(With<Player>, With<Uses>)>)>,
    mut held: Query<(Entity, &InHands, &mut Transform)>,
    mut known: Local<HashMap<Gear, Drawn>>,
) {
    let mut wants: Vec<_> = people
        .iter()
        .filter_map(|(who, body, holds, mine, uses)| {
            let gear = if mine { gear(&working)? } else { uses?.0 };
            let turn = Quat::from_rotation_y(body.yaw);
            Some((who, gear, Transform::from_translation(body.at + turn * middle(gear, holds.hands)).with_rotation(turn)))
        })
        .collect();
    for (e, has, mut at) in &mut held {
        match wants.iter().position(|w| (w.0, w.1) == (has.0, has.1)) {
            Some(i) => _ = at.set_if_neq(wants.swap_remove(i).2),
            None => commands.entity(e).despawn(),
        }
    }
    for (who, gear, at) in wants {
        let drawn = known.entry(gear).or_insert_with(|| dress(&stage, &mut meshes, shape(gear))).clone();
        commands.spawn((InHands(who, gear), at, drawn, NoFrustumCulling, MeshTag::new(TAG_TINT | 0xff_ffff)));
    }
}

/// From the right hand; the reader from its middle. Everything is a little too thick, or it would be thinner than a dot.
fn shape(gear: Gear) -> (Mesh, Aabb) {
    let mut out = Builder::default();
    let mut block = |at: [f32; 3], size: [f32; 3], hex: u32| out.block(Vec3::from(at), Vec3::from(size), Paint::new(hex, Layer::Plain));
    const STEEL: u32 = 0xb8bcc0;
    const DARK: u32 = 0x2a2c30;
    match gear {
        Gear::Bar => {
            block([0.0, -0.2, 0.0], [0.045, 0.66, 0.014], STEEL);
            block([0.0, 0.07, 0.0], [0.055, 0.14, 0.024], 0xb83a2a);
            block([0.03, -0.52, 0.0], [0.03, 0.03, 0.014], STEEL);
        }
        Gear::Pick => {
            block([0.0, 0.0, 0.02], [0.02, 0.028, 0.1], 0x3a6ab0);
            block([0.0, 0.005, 0.12], [0.01, 0.012, 0.12], STEEL);
            block([0.0, 0.016, 0.176], [0.01, 0.014, 0.012], STEEL);
            // The left hand turns with the other one.
            block([0.12, 0.02, 0.08], [0.012, 0.012, 0.14], STEEL);
        }
        Gear::Reader => {
            block([0.0, 0.0, 0.03], [0.17, 0.035, 0.13], DARK);
            block([0.0, 0.02, 0.045], [0.12, 0.006, 0.06], 0x54d890);
            block([-0.04, 0.02, -0.01], [0.022, 0.008, 0.018], 0xd8d8d0);
            block([0.0, 0.02, -0.01], [0.022, 0.008, 0.018], 0xd8d8d0);
            block([0.04, 0.02, -0.01], [0.022, 0.008, 0.018], 0xd04a34);
            block([0.07, 0.01, 0.15], [0.012, 0.012, 0.12], STEEL);
        }
        Gear::Cutters => {
            for side in [-1.0, 1.0] {
                block([side * 0.02, 0.0, 0.02], [0.018, 0.026, 0.14], 0xc8402c);
                block([side * 0.012, 0.0, 0.12], [0.02, 0.022, 0.07], STEEL);
            }
            block([0.0, 0.0, 0.09], [0.034, 0.03, 0.022], DARK);
        }
        Gear::Drill => {
            block([0.0, -0.05, 0.0], [0.045, 0.13, 0.05], DARK);
            block([0.0, -0.12, 0.01], [0.07, 0.045, 0.1], DARK);
            block([0.0, 0.05, 0.06], [0.075, 0.085, 0.22], 0xe0a020);
            block([0.0, 0.05, 0.19], [0.045, 0.045, 0.05], DARK);
            block([0.0, 0.05, 0.28], [0.016, 0.016, 0.14], STEEL);
        }
    }
    out.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tool_is_as_long_as_an_arm_at_most_and_the_hands_are_on_it() {
        for gear in Gear::ALL {
            let (_, bounds) = shape(gear);
            assert!(bounds.half_extents.max_element() < 0.35 && bounds.half_extents.max_element() > 0.05, "{gear:?}");
            let hands = grip(gear, 0.0).hands;
            let on = Vec3::from(bounds.center) + middle(gear, hands);
            for hand in hands {
                let past = (hand - on).abs() - Vec3::from(bounds.half_extents);
                assert!(past.max_element() < 0.08, "{gear:?}: {past}");
            }
        }
    }

    #[test]
    fn a_fist_holds_nothing_and_at_the_wheel_nothing_is_seen() {
        let at = |place, tool| gear(&Working { place, tool, ..default() });
        assert_eq!(at(Some(Place::Door), Some(Tool::Bar)), Some(Gear::Bar));
        assert_eq!(at(Some(Place::Door), Some(Tool::Blow)), None);
        assert_eq!(at(Some(Place::Wheel), Some(Tool::Pick)), None);
        assert_eq!(gear(&Working { gear: Some(Gear::Drill), ..default() }), Some(Gear::Drill));
    }
}
