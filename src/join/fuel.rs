//! Joins the fuel: its setting, whose car is whose, the gauge and the bar in the HUD, the can in the player's arms, and the blasts
//! and flames that pass between pumps, cars and bottles.

use crate::core::Between;
use bevy::prelude::*;
use oc_combat::wants::{Burns, HandsFull};
use oc_contract::*;
use oc_economy::{
    buildings,
    plugin::{Garaged, Mine},
    wants as economy,
};
use oc_figures::wants::Carries;
use oc_fuel::{stations, wants::*};
use oc_hud::wants::{Bar, Bars, FuelGauge, Settings};
use oc_vehicles::{damage::Damage, wants as vehicles};

pub struct FuelJoin;
impl Plugin for FuelJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (setting, own, booms, flames).in_set(Between::Begin))
            .add_systems(Update, (boxes, blasts, ails, mend).in_set(Between::Answer))
            .add_systems(Update, (gauge, bar, can).in_set(Phase::Show));
    }
}

fn setting(settings: Option<Res<Settings>>, mut uses: ResMut<Uses>) {
    if let Some(s) = settings {
        uses.set_if_neq(Uses(s.fuel));
    }
}

/// Which cars are the player's, by the numbers they have in the economy.
fn own(
    mut commands: Commands,
    garaged: Option<Res<Garaged>>,
    mut fleet: ResMut<Fleet>,
    cars: Query<(Entity, &Mine), Changed<Mine>>,
    mut sold: RemovedComponents<Mine>,
) {
    if let Some(g) = garaged.filter(|g| g.is_changed())
        && !g.fleet.cars.iter().map(|c| c.id).eq(fleet.0.iter().copied())
    {
        fleet.0 = g.fleet.cars.iter().map(|c| c.id).collect();
    }
    for e in sold.read() {
        if let Ok(mut e) = commands.get_entity(e) {
            e.try_remove::<Own>();
        }
    }
    for (e, mine) in &cars {
        commands.entity(e).try_insert(Own(mine.0));
    }
}

/// Every blast there is, and burning ground.
fn booms(mut all: MessageReader<vehicles::Blast>, mut heard: MessageWriter<Boom>) {
    heard.write_batch(all.read().map(|b| Boom { at: b.at, by: b.by, size: b.size }));
}
fn flames(new: Query<&Body, Added<Burns>>, mut heard: MessageWriter<Flames>) {
    heard.write_batch(new.iter().map(|b| Flames(b.at)));
}
fn blasts(mut asked: MessageReader<Blast>, mut all: MessageWriter<vehicles::Blast>) {
    all.write_batch(asked.read().map(|b| vehicles::Blast { at: b.at, by: b.by, size: b.size }));
}

fn boxes(mut asked: MessageReader<Blocks>, mut build: MessageWriter<economy::Blocks>) {
    let one = |b: &Block| buildings::Block { centre: b.centre, size: b.size, yaw: b.yaw, colour: b.colour, solid: b.solid };
    build.write_batch(asked.read().map(|b| economy::Blocks { key: b.key.clone(), blocks: b.blocks.iter().map(one).collect() }));
}

/// In steps, so that the HUD draws it seldom.
fn gauge(tank: Res<Gauge>, mut shown: ResMut<FuelGauge>) {
    shown.set_if_neq(FuelGauge(tank.0.map(|f| (f * 100.0).ceil() / 100.0)));
}

fn bar(pouring: Res<Pouring>, fixing: Res<Fixing>, mut bars: ResMut<Bars>) {
    const KEY: &str = "fuel";
    match pouring.0.map(|f| ("POURING", f)).or(fixing.0.map(|f| ("FIXING THE CAR", f))) {
        Some((text, fill)) => _ = bars.0.insert(KEY, Bar { text: text.into(), fill, good: true }),
        None if bars.0.contains_key(KEY) => _ = bars.0.remove(KEY),
        None => {}
    }
}

type Hurt = (Entity, &'static Damage, Option<&'static Ails>);
fn ails(mut commands: Commands, cars: Query<Hurt, Changed<Damage>>) {
    for (e, d, old) in &cars {
        let new = Ails { engine: d.engine, flats: d.tyres.flats() as u8 };
        if old.copied().unwrap_or_default() != new {
            commands.entity(e).try_insert(new);
        }
    }
}
fn mend(mut asked: MessageReader<Mend>, mut cars: Query<&mut Damage>) {
    for m in asked.read() {
        if let Ok(mut d) = cars.get_mut(m.0) {
            d.mend();
        }
    }
}

/// In both arms, as long as these hold nothing else.
fn can(
    mut commands: Commands,
    (can, held): (Res<Can>, Res<Held>),
    player: Query<(Entity, Has<Carries>, Has<HandsFull>), With<Player>>,
    mut shown: Local<bool>,
) {
    let Ok((me, carries, full)) = player.single() else { return };
    if full {
        // Whatever is in the arms now is somebody else's to put away.
        *shown = false;
        return;
    }
    let show = can.0 && held.weapon.is_empty();
    if show && !*shown && !carries {
        commands.entity(me).try_insert(Carries { size: stations::CAN, colour: stations::RED });
        *shown = true;
    } else if !show && *shown {
        commands.entity(me).try_remove::<Carries>();
        *shown = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        collide::{Kind, Obb, World},
        export::City,
    };
    use oc_fuel::{
        stations::{HALF, MIDDLE, PUMPS, STATIONS, rack},
        tank,
    };
    use std::path::Path;

    #[test]
    fn pumps_are_where_the_city_has_them_and_cars_pass_the_racks() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/imported/city-export");
        if !folder.join("layout.json").exists() {
            println!("skipped: the city is not there");
            return;
        }
        let mut world = World::from_city(&City::read(&folder).unwrap());
        for s in &STATIONS {
            for i in 0..PUMPS.len() {
                let (p, low, high) = (s.pump(i), MIDDLE - 0.2, MIDDLE + 0.2);
                let touches = |size: Vec2| world.rect_contact(p, Vec2::Y, size, low, high).is_some();
                assert!(touches(Vec2::splat(0.05)), "{} has no pump {i}", s.name);
                // The shot from the side ends on it.
                let from = Vec3::new(p.x, MIDDLE, p.y + 1.5);
                let off = world.sweep(from, Vec3::NEG_Z, 3.0, 0.01);
                assert!((off - (1.5 - HALF.z)).abs() < 0.05, "{} pump {i}: {off}", s.name);
                assert!(stations::struck(from + Vec3::NEG_Z * off).is_some());
            }
        }
        let boxes = STATIONS.iter().flat_map(rack).filter(|b| b.solid);
        world.add(boxes.map(|b| Obb::new(b.centre, b.size, b.yaw, 0.0, Kind::Solid)));
        for s in &STATIONS {
            for x in [1.6, 7.0, 13.0, 18.4] {
                for z in [5.2, 7.9, 10.6] {
                    let hit = world.rect_contact(s.point(x, z), Vec2::Y, Vec2::new(0.95, 2.3), 0.45, 1.5);
                    assert!(hit.is_none(), "{}: no lane at {x}, {z}", s.name);
                }
            }
        }
    }

    #[test]
    fn every_model_with_an_engine_has_its_own_tank() {
        let same = tank::of("nobody knows this one");
        let ids = crate::game::CARS.iter().chain(&crate::game::BIKES).chain(&crate::game::ARMY).chain(&crate::game::TRANSIT);
        for id in ids {
            assert!(tank::of(id) != same, "{id} has the tank of an ordinary car");
        }
    }

    #[test]
    fn the_can_is_in_the_arms_while_they_are_free() {
        let mut app = App::new();
        app.insert_resource(Can(true)).init_resource::<Held>().add_systems(Update, can);
        let me = app.world_mut().spawn(Player).id();
        let carries = |app: &mut App| {
            app.update();
            app.world().get::<Carries>(me).copied()
        };
        assert_eq!(carries(&mut app).map(|c| c.colour), Some(stations::RED));
        app.world_mut().resource_mut::<Held>().weapon = "pistol".into();
        assert_eq!(carries(&mut app), None);
        app.world_mut().resource_mut::<Held>().weapon.clear();
        assert!(carries(&mut app).is_some());
        // A box from a hideout takes its place, and is not taken away with the can.
        app.world_mut().entity_mut(me).insert((HandsFull, Carries::default()));
        app.insert_resource(Can(false));
        assert_eq!(carries(&mut app), Some(Carries::default()));
        app.world_mut().entity_mut(me).remove::<(HandsFull, Carries)>();
        assert_eq!(carries(&mut app), None);
    }
}
