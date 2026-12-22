//! Joins the alligators: the moving water, who swims, the player's leg while one of them has it, and the phone's camera.

use crate::core::Between;
use bevy::prelude::*;
use oc_camera::{
    pose::ahead as looks,
    wants::{Lens, Take, Wildlife},
};
use oc_contract::{Body, Phase, Player};
use oc_gators::{
    mind::REACH,
    plugin::Gators,
    wants::{Gripped, InWater, Snapped, Swell},
};
use oc_water::{plugin::Water, swim::Swimmer, water::Sea};
use std::sync::Arc;

pub struct GatorsJoin;
impl Plugin for GatorsJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (water, pictures).in_set(Between::Begin))
            .add_systems(Update, holds_on.after(Water::Moves).in_set(Phase::Move));
    }
}

fn water(sea: Option<Res<Sea>>, mut swell: ResMut<Swell>, mut wet: ResMut<InWater>, me: Query<Has<Swimmer>, With<Player>>) {
    if let Some(sea) = sea {
        let sea = *sea;
        swell.0 = Some(Arc::new(move |p| sea.surface(p).map_or(-100.0, |s| s.height)));
    }
    wet.set_if_neq(InWater(me.single().unwrap_or(false)));
}

/// Whoever is held gets half a metre away, and no farther.
fn holds_on(gripped: Res<Gripped>, mut me: Query<&mut Body, With<Player>>) {
    let (Some(at), Ok(mut body)) = (gripped.0, me.single_mut()) else { return };
    let off = Vec2::new(body.at.x - at.x, body.at.z - at.z);
    // Taken to another place meanwhile: to a station, to a hospital, or into another game.
    if off.length() > REACH {
        return;
    }
    let back = off - off.clamp_length_max(0.5);
    if back != Vec2::ZERO {
        (body.at.x, body.at.z) = (body.at.x - back.x, body.at.z - back.y);
    }
}

/// What the camera knows by name, and that a picture is taken. Photo mode, in which the world stands still, does not count.
fn pictures(
    gators: Res<Gators>,
    lens: Res<Lens>,
    mut wild: ResMut<Wildlife>,
    mut takes: MessageReader<Take>,
    mut snapped: MessageWriter<Snapped>,
) {
    if takes.read().count() > 0
        && let Some(at) = lens.0.filter(|at| at.hour.is_none())
    {
        snapped.write(Snapped { eye: at.eye, forward: looks(at.yaw, at.pitch), fov: at.fov });
    }
    let ours = |name: &str| name.contains("alligator") || name.contains("crocodile") || name.contains("Landlord");
    if gators.pack.all.is_empty() && !wild.0.iter().any(|w| ours(&w.0)) {
        return;
    }
    wild.0.retain(|w| !ours(&w.0));
    wild.0.extend(gators.pack.seen().take(8).map(|(name, at)| (name.to_string(), at)));
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_beasts::{
        STEP,
        luck::{flat, lift},
    };
    use oc_city::{
        collide::World,
        outland::{DECK, ROAD, ROAD_HALF, TRACK, TRACK_HALF, nearest_on},
    };
    use oc_gators::{
        mind::{Does, Gator, strikes},
        pack::{Models, Pack},
        places::{BERTH, DENS, FIRST, Kind, MAUD, Part, SITES, boards, dry_spot, lets_go, nest},
        wants::{Hero, Senses, Told},
    };

    fn still(p: Vec2) -> f32 {
        oc_water::water::still(p).unwrap_or(-100.0)
    }
    /// The ground, the piers, the trunks and the houses out there as the game has them.
    fn world() -> World {
        let mut world = World::from_boxes(oc_water::wants::solids().into_iter().chain(oc_wilds::places::solids()).collect());
        world.shore = Some(oc_water::wants::SHORE);
        world
    }
    fn senses(solids: &World, eye: Vec3, hero: Option<Hero>) -> Senses<'_> {
        Senses { solids, water: &still, eye, hero, movers: &[], flames: &[], day: 1, hour: 14.0, rain: 0.0, cloud: 0.0 }
    }

    #[test]
    fn all_have_a_home_out_there_and_none_lies_on_a_road_or_at_somebodys_feet() {
        let world = world();
        let s = senses(&world, Vec3::ZERO, None);
        for (i, d) in DENS.iter().enumerate() {
            let home = d.home(&s).unwrap_or_else(|| panic!("den {i} has no home"));
            let bank = flat(home.bank);
            assert!(nearest_on(&ROAD, bank).distance(bank) > ROAD_HALF + 3.0, "den {i} lies on the road");
            assert!(nearest_on(&TRACK, bank).distance(bank) > TRACK_HALF + 3.0, "den {i} lies on the track");
            for l in &oc_wilds::people::LOCALS {
                assert!(flat(l.at).distance(bank) > 25.0, "den {i} lies at {}'s", l.name);
            }
            assert!(d.part != Part::Mother || nest(&home, &world).y > home.level + 0.2, "the nest is wet");
        }
        let all = boards(&world);
        assert_eq!(all.len(), 7);
        for b in all.iter().map(|b| flat(b.at)) {
            assert!(nearest_on(&ROAD, b).distance(b) > ROAD_HALF + 1.0 && nearest_on(&TRACK, b).distance(b) > TRACK_HALF + 1.0, "{b}");
        }
        assert!((world.ground(flat(MAUD), DECK + 0.4, 0.0) - DECK).abs() < 0.01);
        let boat = world.rect_contact(BERTH, Vec2::Y, Vec2::new(1.2, 2.6), -1.9, -0.6);
        assert!(boat.is_none() && lets_go(&world, lift(BERTH, 0.0)), "{boat:?}");
        // The motel's yard is the city's.
        assert!([0, 2].iter().all(|i| dry_spot(&world, SITES[*i].at, 0.55, SITES[*i].reach).is_some()));
    }

    #[test]
    fn after_a_run_they_find_home_between_the_real_trunks() {
        let world = world();
        let models = Models::default();
        for (i, d) in DENS.iter().enumerate().filter(|(_, d)| d.kind == Kind::Alligator && d.length > 1.8) {
            for side in [-1.2, 0.0, 1.2] {
                let mut pack = Pack::new(3);
                let id = FIRST + i as u32;
                let eye = lift(d.land + Vec2::Y * 45.0, 3.0);
                pack.step(&models, &senses(&world, eye, None), &mut Told::default(), STEP);
                let home = pack.get(id).unwrap_or_else(|| panic!("den {i} is empty")).home;
                let new = Gator::new(id, d.kind, d.part, d.length, home, false, &mut pack.luck);
                *pack.get_mut(id).unwrap() = new;
                // Somebody stands within its reach, behind it, and then runs that way.
                let way = Vec2::from_angle(side).rotate((flat(home.bank) - home.water).normalize());
                let (mut p, mut ran, mut back) = (flat(home.bank) + way * (strikes(d.length, d.part) - 0.3), false, false);
                for _ in 0..(90.0 / STEP) as usize {
                    let does = pack.get(id).unwrap().does;
                    if does == Does::Lunges {
                        ran = true;
                        p = world.slide(p + way * 6.5 * STEP, 0.35, -1.0, 0.8).0;
                    }
                    let at = lift(p, world.ground(p, 1.0, 0.0));
                    let hero = Hero { at, yaw: 0.0, on_foot: true, swims: false, busy: false, cuffed: false };
                    let hero = (!ran || does == Does::Lunges).then_some(hero);
                    pack.step(&models, &senses(&world, eye, hero), &mut Told::default(), STEP);
                    back = ran && pack.get(id).unwrap().in_water();
                    if back {
                        break;
                    }
                }
                let g = pack.get(id).unwrap();
                assert!(ran && back, "den {i}, side {side}: ran {ran}, back {back}, {:?} at {}", g.does, g.beast.at);
            }
        }
    }

    #[test]
    fn the_leg_is_held_at_its_place_but_nobody_is_drawn_across_the_city() {
        let mut app = App::new();
        app.insert_resource(Gripped(Some(Vec3::new(10.0, -3.0, 10.0)))).add_systems(Update, holds_on);
        let me = app.world_mut().spawn((Player, Body { at: Vec3::new(12.0, -3.0, 10.0), ..default() })).id();
        app.update();
        assert!((app.world().get::<Body>(me).unwrap().at.x - 10.5).abs() < 1e-4);
        let far = Vec3::new(300.0, 0.0, 10.0);
        app.world_mut().get_mut::<Body>(me).unwrap().at = far;
        app.update();
        assert_eq!(app.world().get::<Body>(me).unwrap().at, far);
    }
}
