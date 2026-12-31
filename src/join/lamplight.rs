//! The light in the air round the city's street lamps: one mesh for all lamps in a square of the ground, which the card blends where the
//! picture may cost that ([`Sheer`]). The posts are things of the street like bins and benches, in [`super::shapes`].

use super::solids::Hidden;
use crate::{
    citymesh,
    stage::{Sheer, Stage},
};
use bevy::{camera::primitives::Aabb, camera::visibility::NoAutoAabb, mesh::MeshTag, prelude::*};
use oc_contract::{Town, View};
use oc_sky::wants::{Light, Picture};
use std::collections::BTreeMap;

/// The side of a square. The whole city has sixteen, with ninety lamps at most, and each is drawn at once.
const SIDE: f32 = 320.0;
/// A lamp shines through a little more than the fog; the shader ends its light over this way, from the fog's end on.
const BEYOND: f32 = 70.0;

/// All lamps in one square.
#[derive(Component)]
pub struct Square {
    /// Where each stands, as [`Hidden`] has it, and its bulb.
    lamps: Vec<(IVec2, Vec3)>,
    /// Those that lie broken.
    out: Vec<IVec2>,
    middle: Vec2,
    /// From the middle to the farthest one.
    reach: f32,
}
impl Square {
    fn of(lamps: Vec<(IVec2, Vec3)>) -> Square {
        let flat = || lamps.iter().map(|l| l.1.xz());
        let (low, high) = flat().fold((Vec2::MAX, Vec2::MIN), |(l, h), p| (l.min(p), h.max(p)));
        let middle = (low + high) / 2.0;
        let reach = flat().map(|p| p.distance(middle)).fold(0.0, f32::max);
        Square { lamps, out: Vec::new(), middle, reach }
    }
    /// The bulbs that shine.
    fn lit(&self) -> Vec<Vec3> {
        self.lamps.iter().filter(|l| !self.out.contains(&l.0)).map(|l| l.1).collect()
    }
    fn is_near(&self, eye: Vec3, fog: f32) -> bool {
        self.out.len() < self.lamps.len() && self.middle.distance(eye.xz()) < self.reach + fog + BEYOND
    }
}

/// Once: every lamp of the city goes into its square.
pub fn hang(mut commands: Commands, town: Res<Town>, stage: Res<Stage>, mut meshes: ResMut<Assets<Mesh>>, mut done: Local<bool>) {
    if std::mem::replace(&mut *done, true) {
        return;
    }
    let mut squares = BTreeMap::<(i32, i32), Vec<(IVec2, Vec3)>>::new();
    for l in town.city.tiles.iter().flat_map(|t| &t.lamps) {
        let square = ((l.x / SIDE).floor() as i32, (l.z / SIDE).floor() as i32);
        squares.entry(square).or_default().push((Hidden::key(Vec2::new(l.x, l.z)), l.bulb.into()));
    }
    for lamps in squares.into_values() {
        let square = Square::of(lamps);
        let (mesh, bounds) = citymesh::lamp_light(&square.lit());
        let looks = (Mesh3d(meshes.add(mesh)), MeshMaterial3d(stage.retro.clone()), bounds, NoAutoAabb, MeshTag::new(0));
        commands.spawn((looks, Sheer, square, Transform::IDENTITY, Visibility::Hidden));
    }
}

/// A lamp that lies in the road shines no more, and does again when it has been put up. Only the square it stands in is made anew.
pub fn go_out(
    hidden: Res<Hidden>,
    blackout: Option<Res<crate::hacking::Blackout>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut squares: Query<(&mut Square, &mut Mesh3d, &mut Aabb)>,
) {
    for (mut square, mut drawn, mut bounds) in &mut squares {
        // A lamp is out when it lies in the road, or when a hacker has put out its block.
        let out: Vec<IVec2> = square
            .lamps
            .iter()
            .filter(|l| hidden.has(l.0) || blackout.as_deref().is_some_and(|b| crate::hacking::dark(b, l.1.xz())))
            .map(|l| l.0)
            .collect();
        if out == square.out {
            continue;
        }
        square.out = out;
        let lit = square.lit();
        if !lit.is_empty() {
            let (mesh, all) = citymesh::lamp_light(&lit);
            (drawn.0, *bounds) = (meshes.add(mesh), all);
        }
    }
}

/// Low quality has no light in the air, and by day nobody sees it.
pub fn shine((view, light, picture): (Res<View>, Res<Light>, Res<Picture>), mut squares: Query<(&Square, &mut Visibility)>) {
    let on = picture.quality > 0 && light.look.lamps > 0.0;
    let fog = picture.haze(&light.look, view.eye).1;
    for (square, mut visible) in &mut squares {
        let seen = on && square.is_near(view.eye, fog);
        visible.set_if_neq(if seen { Visibility::Visible } else { Visibility::Hidden });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    fn square(places: &[(f32, f32)]) -> Square {
        Square::of(places.iter().map(|&(x, z)| (Hidden::key(Vec2::new(x, z)), Vec3::new(x, 5.3, z + 1.0))).collect())
    }

    #[test]
    fn a_broken_lamp_takes_its_light_with_it_and_only_its_own_square_is_made_anew() {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Hidden>();
        let all = [square(&[(10.0, 20.0), (40.0, 20.0)]), square(&[(500.0, 20.0)])];
        let ids = all.map(|s| {
            let (mesh, bounds) = citymesh::lamp_light(&s.lit());
            let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
            world.spawn((s, Mesh3d(mesh), bounds)).id()
        });
        let of = |world: &World| ids.map(|e| (world.get::<Mesh3d>(e).unwrap().0.id(), world.get::<Aabb>(e).unwrap().half_extents.x));
        let near = |world: &World| ids.map(|e| world.get::<Square>(e).unwrap().is_near(Vec3::new(100.0, 2.0, 0.0), 420.0));
        let before = of(&world);
        // The solid that breaks stands where the post does, give or take a hand's breadth; a bin near by is no lamp.
        world.resource_mut::<Hidden>().0.extend([IVec2::new(1010, 1990), IVec2::new(4100, 2000)]);
        world.run_system_once(go_out).unwrap();
        let after = of(&world);
        assert!(after[0].0 != before[0].0 && after[0].1 < before[0].1 - 10.0 && after[1] == before[1]);
        assert_eq!(near(&world), [true; 2]);
        // Nothing left to draw in one of them, and then everything stands again.
        world.resource_mut::<Hidden>().0.insert(IVec2::new(50000, 2000));
        world.run_system_once(go_out).unwrap();
        assert_eq!(near(&world), [true, false]);
        world.resource_mut::<Hidden>().0.clear();
        world.run_system_once(go_out).unwrap();
        assert_eq!((near(&world), of(&world).map(|s| s.1)), ([true; 2], before.map(|s| s.1)));
    }

    /// The meshes are gone a little beyond the fog, and the light has to end before that.
    #[test]
    fn the_shader_ends_the_light_where_the_squares_do() {
        let shader = include_str!("../../assets/sky/retro.wesl");
        assert!(shader.contains(&format!("(1.0 - smoothstep(look.fog.w, look.fog.w + {BEYOND:?}, distance))")));
    }

    #[test]
    fn light_in_the_air_is_drawn_at_night_as_far_as_it_shines_and_never_in_low() {
        let mut world = World::new();
        world.init_resource::<View>();
        world.init_resource::<Light>();
        let ids = [10.0, 700.0].map(|x| world.spawn((square(&[(x, 0.0), (x + 60.0, 0.0)]), Visibility::Hidden)).id());
        let mut seen = |quality: u8, hour: f32| {
            world.resource_mut::<Light>().look = oc_sky::look::look(hour, &oc_sky::look::Air::default());
            world.insert_resource(Picture { quality, ..default() });
            world.run_system_once(shine).unwrap();
            ids.map(|e| *world.get::<Visibility>(e).unwrap() == Visibility::Visible)
        };
        assert_eq!(seen(2, 23.0), [true, false]);
        assert_eq!(seen(1, 23.0), [true, false]);
        assert_eq!(seen(0, 23.0), [false; 2]);
        assert_eq!(seen(2, 12.0), [false; 2]);
    }

    /// `docs/LOOK.md` says what it costs, and that hangs on these numbers.
    #[test]
    fn the_city_has_few_squares_with_all_its_lamps() {
        let folder = oc_city::export::folder();
        let Ok(city) = oc_city::export::City::read(&folder) else {
            eprintln!("SKIPPED: no {}", folder.display());
            return;
        };
        let mut squares = BTreeMap::<(i32, i32), usize>::new();
        for l in city.tiles.iter().flat_map(|t| &t.lamps) {
            *squares.entry(((l.x / SIDE).floor() as i32, (l.z / SIDE).floor() as i32)).or_default() += 1;
        }
        let most = squares.values().max().copied().unwrap_or(0);
        assert!(squares.len() <= 30 && most <= 120, "{} squares, {most} lamps in one", squares.len());
    }
}
