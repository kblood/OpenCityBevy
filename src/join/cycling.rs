//! Joins the bicycles: the hoops and signs of the stands are built by whoever builds such things, and whoever rides sees how much
//! breath is left and is told once what the keys do.

use crate::core::Between;
use bevy::prelude::*;
use oc_contract::*;
use oc_cycling::wants::*;
use oc_economy::{buildings, wants as economy};
use oc_hud::wants::{Bar, Bars};
use oc_vehicles::bike::Bike;

pub struct CyclingJoin;
impl Plugin for CyclingJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, boxes.in_set(Between::Answer)).add_systems(Update, (breath, lesson).in_set(Phase::Show));
    }
}

fn boxes(mut asked: MessageReader<Blocks>, mut build: MessageWriter<economy::Blocks>) {
    let one = |b: &Block| buildings::Block { centre: b.centre, size: b.size, yaw: b.yaw, colour: b.colour, solid: b.solid };
    build.write_batch(asked.read().map(|b| economy::Blocks { key: b.key.clone(), blocks: b.blocks.iter().map(one).collect() }));
}

/// A bar while the player on a bicycle has not all their breath: red from the moment it is gone until they can sprint again.
fn breath(player: Query<&Seated, With<Player>>, bikes: Query<(&Vehicle, &Bike)>, mut bars: ResMut<Bars>) {
    const KEY: &str = "bicycle";
    let rides = player.single().ok().and_then(|s| bikes.get(s.car).ok());
    match rides.filter(|(v, b)| v.pedalled() && b.breath < 0.99) {
        Some((_, b)) => _ = bars.0.insert(KEY, Bar { text: "BREATH".into(), fill: b.breath, good: !b.spent }),
        None if bars.0.contains_key(KEY) => _ = bars.0.remove(KEY),
        None => {}
    }
}

fn lesson(mut got_in: MessageReader<GotIn>, player: Query<(), With<Player>>, vehicles: Query<&Vehicle>, mut hint: MessageWriter<Hint>) {
    let on = |g: &&GotIn| player.contains(g.who) && vehicles.get(g.car).is_ok_and(Vehicle::pedalled);
    if got_in.read().filter(on).count() > 0 {
        let text = "{sprint} sprints while your breath lasts. {handbrake} hops kerbs.";
        hint.write(Hint { id: "bicycle".into(), title: "On a bicycle".into(), text: text.into() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        collide::{Kind, Obb, World},
        export::City,
        game::BICYCLES,
    };
    use oc_cycling::stands::{HALF, SLOTS, STANDS, blocks, filled};
    use std::path::Path;

    #[test]
    fn the_stands_are_on_free_pavement_with_a_lamp() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/imported/city-export");
        if !folder.join("layout.json").exists() {
            println!("skipped: the city is not there");
            return;
        }
        let city = City::read(&folder).unwrap();
        let world = World::from_city(&city);
        for s in &STANDS {
            let (middle, ahead) = (Vec2::from(s.at), s.point(0.0, 1.0) - Vec2::from(s.at));
            let y = world.ground(middle, 1.0, 0.0);
            let level = [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)].map(|(a, b)| {
                let p = s.point(a * HALF.x, b * HALF.y);
                world.ground(p, y + 0.6, 0.0)
            });
            assert!(level.iter().all(|g| (g - y).abs() < 0.03), "{}: {y} and {level:?}", s.id);
            assert!(world.rect_contact(middle, ahead, HALF, y + 0.1, y + 2.5).is_none(), "{}: something stands there", s.id);
            // One wheels out of it to the front or the back.
            let out = [1.0, -1.0].map(|way| world.rect_contact(s.point(0.0, way * 2.0), ahead, Vec2::new(2.0, 0.9), y + 0.2, y + 1.8));
            assert!(out.iter().any(Option::is_none), "{}: no way out", s.id);
            let lamps = city.tiles.iter().flat_map(|t| &t.lamps).map(|l| Vec2::new(l.x, l.z).distance(middle));
            let lamp = lamps.fold(f32::MAX, f32::min);
            assert!(lamp < 14.0, "{}: the nearest lamp is {lamp} m away", s.id);
        }
    }

    #[test]
    fn a_bicycle_stands_beside_its_hoop_and_not_in_it() {
        for (i, s) in STANDS.iter().enumerate() {
            let solids = blocks(s, 0.0).into_iter().filter(|b| b.solid);
            let world = World::from_boxes(solids.map(|b| Obb::new(b.centre, b.size, b.yaw, 0.0, Kind::Solid)).collect());
            for (slot, b) in filled(i, 3).into_iter().enumerate() {
                let Some(b) = b else { continue };
                assert!(BICYCLES.contains(&b.model), "{}", b.model);
                let size = oc_vehicles::bikes::find(b.model).unwrap().size;
                let (at, half) = (s.point(SLOTS[slot], 0.0), Vec2::new(size[0], size[2]) / 2.0);
                assert!(world.rect_contact(at, Vec2::Y, half, 0.1, 1.2).is_none(), "{} {slot}", s.id);
                // The place where one gets on is free as well.
                let beside = s.point(SLOTS[slot] + size[0] / 2.0 + 0.39, 0.0);
                assert!(world.rect_contact(beside, Vec2::Y, Vec2::splat(0.3), 0.1, 1.2).is_none(), "{} {slot}: no room to get on", s.id);
            }
        }
    }

    #[test]
    fn the_bar_shows_the_breath_of_a_cyclist_only() {
        let mut app = App::new();
        app.init_resource::<Bars>().add_systems(Update, breath);
        let mut ride = |model: &str, breath: f32, spent: bool| {
            let vehicle = Vehicle { model: model.into(), ..default() };
            let mut bike = Bike::new(Vec3::ZERO, 0.0);
            (bike.breath, bike.spent) = (breath, spent);
            app.world_mut().spawn((vehicle, bike)).id()
        };
        let bikes = [("tallow_city", 0.4, false), ("tallow_sprint", 0.1, true), ("tallow_city", 1.0, false), ("bobbin_city", 0.4, false)];
        let bikes = bikes.map(|(m, b, s)| ride(m, b, s));
        let me = app.world_mut().spawn(Player).id();
        for (car, shown) in bikes.into_iter().zip([Some((0.4, true)), Some((0.1, false)), None, None]) {
            app.world_mut().entity_mut(me).insert(Seated { car, seat: 0 });
            app.update();
            let bar = app.world().resource::<Bars>().0.get("bicycle").map(|b| (b.fill, b.good));
            assert_eq!(bar, shown);
        }
    }
}
