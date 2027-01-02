//! Mr Dunstable, the tortoise of "Find Mr Dunstable": a zoo tortoise in the street, where the story has him. He is under the tree by
//! the bench while they are asked to find him. Once taken he is carried in the player's two arms, the carry the game already has for
//! a box, at walking pace, with the weapons put away. He is set down on the ground beside Agatha when the carry ends, and from then on
//! walks near her at his own pace, and does not follow the player. If the player is hurt, killed, falls or gets into a car, he is set
//! down on the ground where the arms were, and E picks him up again. He is never made or taken away in sight.

use crate::{look::Retro, stage::Stage};
use bevy::{camera::visibility::NoFrustumCulling, mesh::MeshTag, prelude::*};
use oc_citylife::wants::Posture;
use oc_combat::wants::HandsFull;
use oc_contract::*;
use oc_errands::people::PEOPLE;
use oc_figures::wants::Carries;
use oc_missions::wants as missions;
use oc_zoo::{
    batch::{Batch, Eye},
    plugin::{TAG, mesh_of},
    street::Street,
};

/// The mission that has him.
const MISSION: &str = "mr-dunstable";
/// The goals of that mission that have him under the tree: talk, look, and take.
const FINDING: std::ops::RangeInclusive<usize> = 0..=2;
/// The goal that carries him back to Agatha.
const CARRYING: usize = 3;
/// Under the tree by the bench, where the mission says he is.
const TREE: Vec2 = Vec2::new(2377.0, 12.6);
/// Beside Agatha, on the side away from the kerb.
const BESIDE: Vec3 = Vec3::new(-0.7, 0.0, 0.5);
/// In the arms: in front of the chest, and at the height of the chest.
const HAND_AHEAD: f32 = 0.35;
const HAND_UP: f32 = 1.0;
/// Within this of him, E is offered to pick him up again, as for the bag on the ground.
const REACH: f32 = 2.2;
/// A move this far between two frames is a car, a lift or a respawn, not walking.
const JUMP: f32 = 3.0;
/// The carry in the arms: a box of the tortoise's colour, the size of him.
const CARRY: Carries = Carries { size: Vec3::new(0.34, 0.16, 0.42), colour: 0x4d6b3a };
const PICK_UP: &str = "E  PICK HIM UP AGAIN";

/// Where he is, for the step of the story.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Under the tree, while the player is asked to find him.
    Tree,
    /// Carried, once found, on the way back to Agatha.
    Arms,
    /// Beside Agatha, at any other time.
    Beside,
}

/// The place for the mission's step, if any mission is on.
pub fn place_for(step: Option<(&str, usize)>) -> Place {
    match step {
        Some((MISSION, goal)) if FINDING.contains(&goal) => Place::Tree,
        Some((MISSION, CARRYING)) => Place::Arms,
        _ => Place::Beside,
    }
}

/// Where he is at the moment, as the player sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// Under the tree.
    Tree,
    /// In the player's arms.
    Hands,
    /// On the ground, where he was put down, and where E can pick him up.
    Ground(Vec3),
    /// Walking near Agatha.
    Beside,
}

/// What the world says this frame, for where he is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moment {
    /// The player still has the carry in their arms.
    pub carried: bool,
    /// The player was hurt, killed, got into a car, or moved out of the way: he is put down.
    pub upset: bool,
    /// E was pressed for him on the ground.
    pub picked: bool,
    /// The ground under the player's arms, where he would be put down: None when there is no player.
    pub spot: Option<Vec3>,
}

/// The next place for him. He is never lost: where there is nobody to put him down, he stays where he is.
pub fn next(hold: Hold, place: Place, m: Moment) -> Hold {
    match (hold, place) {
        (Hold::Tree, Place::Arms) => m.spot.map_or(hold, |_| Hold::Hands),
        (Hold::Hands, Place::Arms) if m.upset || !m.carried => m.spot.map_or(hold, Hold::Ground),
        (Hold::Ground(_), Place::Arms) if m.picked && m.spot.is_some() => Hold::Hands,
        // The carry is over: he is put down on the ground first, and then walks to Agatha from there.
        (Hold::Hands, Place::Beside) => m.spot.map_or(hold, Hold::Ground),
        (Hold::Tree | Hold::Ground(_), Place::Beside) => Hold::Beside,
        (Hold::Beside | Hold::Ground(_), Place::Tree) => Hold::Tree,
        _ => hold,
    }
}

/// Where he walks to, while he walks: the tree, or Agatha's side. Nowhere when there is nobody to walk to.
pub fn target(hold: Hold, agatha: Option<Vec3>, tree: Vec3) -> Option<Vec3> {
    match hold {
        Hold::Tree => Some(tree),
        Hold::Beside => agatha.map(|at| at + BESIDE),
        Hold::Hands | Hold::Ground(_) => None,
    }
}

/// The place of the arms, in front of the player's chest.
pub fn hands(at: Vec3, yaw: f32) -> Vec3 {
    let f = oc_zoo::ahead(yaw) * HAND_AHEAD;
    Vec3::new(at.x + f.x, at.y + HAND_UP, at.z + f.y)
}

/// Him, from the first frame with a town. The resource is there when the app is built: one put in later changes the order of everybody
/// (`LATE` in tests/same_run.rs).
#[derive(Resource, Default)]
struct Him(Option<Dunstable>);
struct Dunstable {
    street: Street,
    tree: Vec3,
    hold: Hold,
    /// Where the player stood the frame before, to see a jump.
    last: Option<Vec3>,
}

/// The picture of the street's tortoise, rebuilt each frame.
#[derive(Component)]
struct Shell;

pub struct DunstableJoin;
impl Plugin for DunstableJoin {
    fn build(&self, app: &mut App) {
        let ready = resource_exists::<Town>.and_then(resource_exists::<Prompt>);
        app.init_resource::<Him>();
        app.add_systems(Update, tend.in_set(Phase::Think).run_if(ready));
        app.add_systems(Update, clothe.run_if(resource_exists::<Stage>));
        app.add_systems(Update, seat_agatha.run_if(resource_exists::<Town>));
    }
}

/// His mesh wears the game's material, as the animals' mesh does (`zoo::clothe`). Without it Bevy does not draw him.
fn clothe(mut commands: Commands, stage: Res<Stage>, naked: Query<Entity, (With<Shell>, Without<MeshMaterial3d<Retro>>)>) {
    for e in &naked {
        commands.entity(e).try_insert(MeshMaterial3d(stage.retro.clone()));
    }
}

/// How near the player must be, with him in the arms, for Agatha to get up from the bench.
const NEAR: f32 = 12.0;

/// Agatha sits on her bench, unless he is carried and the player is near her: then she gets up to meet them.
pub fn seated(carried: bool, near: bool) -> bool {
    !(carried && near)
}

/// Sitting as the player sits on a bench (`sitting.rs`): hips on a seat of 0.48, feet on the floor.
fn seat_pose() -> Posture {
    Posture {
        stands: false,
        hips: Vec3::Y * 0.50,
        turn: Quat::IDENTITY,
        hands: None,
        feet: [Vec3::new(0.12, 0.0, 0.4), Vec3::new(-0.12, 0.0, 0.4)],
        lean: 0.02,
    }
}

/// While the mission is on, Agatha has a `Posture` that sits her on the bench, and it is taken away when she stands up.
/// Nothing is kept: a saved game that is loaded in the middle recomputes it from where the player and he are.
fn seat_agatha(
    mut commands: Commands,
    step: Res<missions::Step>,
    player: Query<(&Body, Has<Carries>), With<Player>>,
    people: Query<(Entity, &Person, &Body, Has<Posture>)>,
) {
    let seed = PEOPLE.iter().find(|p| p.id == "agatha").map(|p| p.seed);
    let Some((e, _, body, has)) = people.iter().find(|(_, p, ..)| Some(p.seed) == seed) else { return };
    let (near, carried) = match player.single() {
        Ok((me, carried)) => (me.at.xz().distance(body.at.xz()) < NEAR, carried),
        Err(_) => (false, false),
    };
    let sits = step.mission == MISSION && seated(carried, near);
    match (sits, has) {
        (true, false) => _ = commands.entity(e).try_insert(seat_pose()),
        (false, true) => _ = commands.entity(e).try_remove::<Posture>(),
        _ => {}
    }
}

fn tend(
    mut commands: Commands,
    town: Res<Town>,
    clock: Res<Clock>,
    view: Res<View>,
    step: Res<missions::Step>,
    people: Query<(&Person, &Body)>,
    player: Query<(Entity, &Body, Has<Carries>, Has<Seated>, Has<Dead>), With<Player>>,
    mut hurt: MessageReader<Hurt>,
    mut prompt: ResMut<Prompt>,
    mut pressed: ResMut<Pressed>,
    mut meshes: ResMut<Assets<Mesh>>,
    shell: Query<&Mesh3d, With<Shell>>,
    mut him: ResMut<Him>,
) {
    let Some(dunstable) = &mut him.0 else {
        let tree = Vec3::new(TREE.x, town.solids.ground(TREE, 0.6, 0.0), TREE.y);
        him.0 = Some(Dunstable { street: Street::new(tree, 0.0), tree, hold: Hold::Tree, last: None });
        commands.spawn((
            Shell,
            Mesh3d(meshes.add(mesh_of(Batch::default()))),
            MeshTag::new(TAG),
            NoFrustumCulling,
            Transform::IDENTITY,
            Visibility::Visible,
        ));
        return;
    };
    let ground = |p: Vec3| Vec3::new(p.x, town.solids.ground(p.xz(), 1.0, 0.0), p.z);
    let me = player.single().ok();
    let me_entity = me.map(|m| m.0);
    let feet = me.map(|m| m.1.at);
    let spot = me.map(|m| ground(hands(m.1.at, m.1.yaw)));
    let jumped = matches!((dunstable.last, feet), (Some(a), Some(b)) if a.distance(b) > JUMP);
    dunstable.last = feet;
    let hurt_now = me_entity.is_some_and(|e| hurt.read().any(|h| h.who == e));
    let upset = me.is_some_and(|m| m.3 || m.4) || hurt_now || jumped;
    let carried = me.is_some_and(|m| m.2);
    let place = place_for((!step.mission.is_empty()).then(|| (step.mission.as_str(), step.goal)));

    // E picks him up again, from the ground, in reach, while he is wanted in the arms.
    let mut picked = false;
    if let (Hold::Ground(at), Place::Arms, Some(feet)) = (dunstable.hold, place, feet)
        && feet.distance(at) <= REACH
        && pressed.focus == Focus::Game
    {
        prompt.offer(Prompt::URGENT, PICK_UP);
        picked = pressed.takes(Action::Interact, &prompt, PICK_UP);
    }

    let old = dunstable.hold;
    let new = next(old, place, Moment { carried, upset, picked, spot });
    if let Some(e) = me_entity {
        match (old, new) {
            (old, Hold::Hands) if old != Hold::Hands => {
                commands.entity(e).try_insert((CARRY, HandsFull));
            }
            (Hold::Hands, new) if new != Hold::Hands => {
                commands.entity(e).try_remove::<(Carries, HandsFull)>();
            }
            _ => {}
        }
    }
    dunstable.hold = new;

    let eye = Eye { at: view.eye, forward: view.forward, time: clock.seconds as f32 };
    let agatha_seed = PEOPLE.iter().find(|p| p.id == "agatha").map(|p| p.seed);
    let agatha = people.iter().find(|(p, _)| Some(p.seed) == agatha_seed).map(|(_, b)| b.at);
    match new {
        Hold::Hands => {
            if let Some((_, b, ..)) = me {
                dunstable.street.lift(hands(b.at, b.yaw), b.yaw);
            }
        }
        Hold::Ground(at) => dunstable.street.place(at),
        Hold::Tree | Hold::Beside => {
            if let Some(to) = target(new, agatha, dunstable.tree) {
                if to.distance(dunstable.street.look.at) > 2.0 && !dunstable.street.seen(&eye) {
                    dunstable.street.place(to);
                } else {
                    dunstable.street.walk(to, clock.dt);
                }
            }
        }
    }

    let mut out = Batch::default();
    dunstable.street.draw(&eye, &mut out);
    if let Ok(mesh) = shell.single() {
        _ = meshes.insert(&mesh.0, mesh_of(out));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use oc_missions::mission::{Mission, What};
    use std::f32::consts::FRAC_PI_2;
    use std::path::Path;

    fn agatha() -> u32 {
        PEOPLE.iter().find(|p| p.id == "agatha").map(|p| p.seed).unwrap()
    }

    /// A world with Agatha on her bench, the mission on, and the player where `me` says (`None`: nowhere near).
    fn bench(me: Option<(Vec3, bool)>) -> World {
        let mut world = World::new();
        world.insert_resource(missions::Step { mission: MISSION.into(), goal: 3, of: 5 });
        world.spawn((
            Person { role: Role::Story, seed: agatha() },
            Body { at: Vec3::new(2457.37, 0.16, 50.2), yaw: -FRAC_PI_2, ..default() },
        ));
        if let Some((at, carried)) = me {
            let mut player = world.spawn((Player, Body { at, ..default() }));
            if carried {
                player.insert(Carries { size: Vec3::splat(0.3), colour: 0 });
            }
        }
        world
    }

    #[test]
    fn she_sits_unless_he_is_carried_and_the_player_is_near() {
        assert!(seated(false, false));
        assert!(seated(false, true));
        assert!(seated(true, false));
        assert!(!seated(true, true));
    }

    #[test]
    fn agatha_sits_while_the_player_is_far_and_gets_up_when_the_player_comes_with_him() {
        // Far away, with him in the arms: she sits, and she is still sitting when the walk begins.
        let mut far = bench(Some((Vec3::new(2377.0, 0.16, 12.6), true)));
        far.run_system_once(seat_agatha).unwrap();
        let who = far.query::<(Entity, &Person)>().iter(&far).find(|(_, p)| p.seed == agatha()).unwrap().0;
        assert!(far.entity(who).contains::<Posture>());

        // Near her, with him in the arms: she gets up.
        let mut near = bench(Some((Vec3::new(2455.0, 0.16, 48.0), true)));
        near.run_system_once(seat_agatha).unwrap();
        let who = near.query::<(Entity, &Person)>().iter(&near).find(|(_, p)| p.seed == agatha()).unwrap().0;
        assert!(!near.entity(who).contains::<Posture>());
    }

    #[test]
    fn a_saved_game_in_the_middle_of_the_carry_gives_the_same_seat() {
        // Nothing of the seat is saved: the same situation after a load sits or stands her the same way.
        let mut loaded = bench(Some((Vec3::new(2455.0, 0.16, 48.0), true)));
        loaded.run_system_once(seat_agatha).unwrap();
        let who = loaded.query::<(Entity, &Person)>().iter(&loaded).find(|(_, p)| p.seed == agatha()).unwrap().0;
        assert!(!loaded.entity(who).contains::<Posture>());
    }

    #[test]
    fn his_mesh_wears_the_game_material_or_he_is_never_drawn() {
        // Without the material Bevy does not draw him at all: this is why he was never seen in the game.
        let mut world = World::new();
        world.insert_resource(Stage::default());
        let shell = world.spawn((Shell, Mesh3d(Handle::default()))).id();
        world.run_system_once(clothe).unwrap();
        assert!(world.entity(shell).contains::<MeshMaterial3d<Retro>>());
    }

    fn calm(carried: bool) -> Moment {
        Moment { carried, upset: false, picked: false, spot: Some(Vec3::new(1.0, 0.0, 2.0)) }
    }

    #[test]
    fn the_goals_of_the_story_are_the_ones_the_file_has() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/missions");
        let missions = Mission::read_all(&folder).unwrap();
        let (_, m) = missions.iter().find(|(id, _)| id.as_str() == MISSION).expect("the mission is there");
        assert!(matches!(&m.goals[2].what, What::Take { thing, .. } if thing.as_str() == "Mr Dunstable"), "goal 2 takes him");
        assert!(!matches!(&m.goals[CARRYING].what, What::Take { .. }), "goal 3 carries him back");
    }

    #[test]
    fn he_is_under_the_tree_until_he_is_taken_then_carried_then_beside_agatha() {
        for goal in 0..=2 {
            assert_eq!(place_for(Some((MISSION, goal))), Place::Tree, "goal {goal}");
        }
        assert_eq!(place_for(Some((MISSION, CARRYING))), Place::Arms);
        assert_eq!(place_for(Some((MISSION, 4))), Place::Beside);
        assert_eq!(place_for(Some(("another", 0))), Place::Beside);
        assert_eq!(place_for(None), Place::Beside);
    }

    #[test]
    fn taken_under_the_tree_he_goes_into_the_arms_and_stays_there_while_carried() {
        assert_eq!(next(Hold::Tree, Place::Arms, calm(false)), Hold::Hands);
        assert_eq!(next(Hold::Hands, Place::Arms, calm(true)), Hold::Hands);
    }

    #[test]
    fn hurt_killed_or_in_a_car_puts_him_down_where_the_arms_were() {
        let spot = Vec3::new(1.0, 0.0, 2.0);
        let hurt = Moment { carried: true, upset: true, picked: false, spot: Some(spot) };
        assert_eq!(next(Hold::Hands, Place::Arms, hurt), Hold::Ground(spot));
        // The carry is gone from the player: a lift, a den, or a car took it.
        assert_eq!(next(Hold::Hands, Place::Arms, calm(false)), Hold::Ground(spot));
    }

    #[test]
    fn picked_up_again_from_the_ground_in_reach_only_when_asked() {
        let at = Vec3::new(1.0, 0.0, 2.0);
        assert_eq!(next(Hold::Ground(at), Place::Arms, calm(false)), Hold::Ground(at), "not asked");
        let asked = Moment { picked: true, ..calm(false) };
        assert_eq!(next(Hold::Ground(at), Place::Arms, asked), Hold::Hands);
        let nobody = Moment { picked: true, spot: None, ..calm(false) };
        assert_eq!(next(Hold::Ground(at), Place::Arms, nobody), Hold::Ground(at), "no player, no pick up");
    }

    #[test]
    fn when_the_carry_ends_he_is_put_down_then_walks_to_agatha() {
        let spot = Vec3::new(1.0, 0.0, 2.0);
        let first = next(Hold::Hands, Place::Beside, calm(true));
        assert_eq!(first, Hold::Ground(spot), "put down where the arms are");
        assert_eq!(next(first, Place::Beside, calm(false)), Hold::Beside, "then walks beside her");
    }

    #[test]
    fn he_is_never_lost_while_there_is_nobody_to_put_him_down() {
        let at = Vec3::new(1.0, 0.0, 2.0);
        let nobody = Moment { carried: false, upset: true, picked: false, spot: None };
        assert_eq!(next(Hold::Hands, Place::Arms, nobody), Hold::Hands, "kept where he is");
        assert_eq!(next(Hold::Hands, Place::Beside, nobody), Hold::Hands, "kept where he is");
        assert_eq!(next(Hold::Ground(at), Place::Beside, nobody), Hold::Beside);
    }

    #[test]
    fn beside_agatha_or_nowhere_when_she_is_not_there() {
        let tree = Vec3::new(2377.0, 0.0, 12.6);
        assert_eq!(target(Hold::Beside, Some(Vec3::new(10.0, 0.0, 5.0)), tree), Some(Vec3::new(9.3, 0.0, 5.5)));
        assert_eq!(target(Hold::Beside, None, tree), None);
        assert_eq!(target(Hold::Tree, None, tree), Some(tree));
        assert_eq!(target(Hold::Hands, Some(Vec3::ZERO), tree), None, "in the arms he walks with nobody's say");
    }

    #[test]
    fn carried_he_is_in_front_of_the_chest_and_not_behind() {
        let at = Vec3::new(5.0, 0.0, 5.0);
        // Facing +z (yaw 0): the arms are in front, so +z.
        let h = hands(at, 0.0);
        assert!(h.z > at.z && (h.x - at.x).abs() < 1e-5 && h.y > 0.9, "{h:?}");
    }
}
