//! The last vehicles the player took wait where they were left: cars, boats and aircraft together. The big map shows them, and the
//! saved game keeps them. Their own cars are the economy's, their own boats the water's.

use bevy::prelude::*;
use oc_contract::*;
use oc_economy::plugin::Mine;
use serde::{Deserialize, Serialize};

/// So many wait. The oldest is forgotten when another one is taken.
pub const WAIT: usize = 4;
const KEY: &str = "lately";
/// Updates in which somebody must have made the vehicle that was asked for.
const MADE_BY: u8 = 60;

struct One {
    car: Entity,
    /// How long it is asked for, and in which shape it is to come.
    asked: Option<(u8, f32)>,
}
/// The last vehicles the player took, the newest last.
#[derive(Resource, Default)]
pub struct Lately(Vec<One>);
impl Lately {
    pub fn cars(&self) -> impl Iterator<Item = Entity> + '_ {
        self.0.iter().map(|o| o.car)
    }
}

#[derive(Serialize, Deserialize)]
struct Saved {
    model: String,
    paint: u32,
    at: Vec3,
    yaw: f32,
    shape: f32,
    #[serde(default)]
    kind: Kind,
}
#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
enum Kind {
    #[default]
    Car,
    Boat,
    Aircraft,
}
impl Kind {
    fn of(off: Option<&OffRoad>) -> Option<Kind> {
        match off {
            None => Some(Kind::Car),
            Some(OffRoad::Boat) => Some(Kind::Boat),
            Some(OffRoad::Aircraft) => Some(Kind::Aircraft),
            // The stable knows the horses.
            Some(_) => None,
        }
    }
}

pub struct LatelyJoin;
impl Plugin for LatelyJoin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Lately>()
            .add_systems(Update, (restore, take, marks, save).chain().in_set(crate::core::Between::Begin).run_if(resource_exists::<Town>));
    }
}

type Seen = (&'static Vehicle, &'static Owner, Option<&'static OffRoad>, Has<Mine>);

/// Whether nobody else has a say in it: no mission, no line of buses, no dealer. A boat of the player's own is the water's.
fn free((v, owner, off, mine): (&Vehicle, &Owner, Option<&OffRoad>, bool)) -> bool {
    let own_boat = off == Some(&OffRoad::Boat) && v.keeper == Keeper::Player;
    let theirs = !matches!(owner.0, "core" | "water" | "air");
    !mine && !own_boat && !theirs && v.keeper != Keeper::Story && v.shape > 0.0 && Kind::of(off).is_some()
}

/// Who takes the wheel has it from then on.
fn take(
    mut commands: Commands,
    mut lately: ResMut<Lately>,
    me: Query<&Seated, With<Player>>,
    mut cars: Query<(&mut Vehicle, &Owner, Option<&OffRoad>, Has<Mine>)>,
) {
    lately.0.retain_mut(|one| {
        let Ok((mut v, owner, off, mine)) = cars.get_mut(one.car) else {
            // Not made yet, or gone.
            let waits = one.asked.as_mut().is_some_and(|(n, _)| {
                *n += 1;
                *n < MADE_BY
            });
            if !waits {
                commands.entity(one.car).try_despawn();
            }
            return waits;
        };
        if let Some((_, shape)) = one.asked.take() {
            v.shape = shape;
        }
        let stays = free((&v, owner, off, mine));
        if !stays {
            commands.entity(one.car).try_remove::<Spared>();
        }
        stays
    });
    let Some(car) = me.iter().next().filter(|s| s.seat == 0).map(|s| s.car) else { return };
    if lately.0.last().is_some_and(|o| o.car == car) || !cars.get(car).is_ok_and(free) {
        return;
    }
    lately.0.retain(|o| o.car != car);
    lately.0.push(One { car, asked: None });
    commands.entity(car).try_insert(Spared);
    if lately.0.len() > WAIT {
        let old = lately.0.remove(0);
        commands.entity(old.car).try_remove::<Spared>();
    }
}

/// The one they sit in needs no mark.
fn marks(lately: Res<Lately>, me: Query<&Seated, With<Player>>, bodies: Query<&Body, With<Vehicle>>, mut blips: ResMut<Blips>) {
    let sits = me.iter().next().map(|s| s.car);
    for i in 0..WAIT {
        let one = lately.0.get(i).filter(|o| Some(o.car) != sits).and_then(|o| bodies.get(o.car).ok());
        let key = format!("{KEY}/{i}");
        match one {
            Some(b) => {
                if blips.0.get(&key).is_none_or(|old| old.at != b.at) {
                    blips.0.insert(key, Blip { at: b.at, icon: BlipIcon::Car, far: false });
                }
            }
            None if blips.0.contains_key(&key) => drop(blips.0.remove(&key)),
            None => {}
        }
    }
}

/// What the mark `key` stands for.
pub fn marked(key: &str, lately: &Lately) -> Option<Entity> {
    let i: usize = key.strip_prefix(KEY)?.strip_prefix('/')?.parse().ok()?;
    lately.0.get(i).map(|o| o.car)
}

fn save(mut asked: MessageReader<Saving>, lately: Res<Lately>, cars: Query<(&Body, Seen)>, mut parts: ResMut<SaveParts>) {
    if asked.read().count() == 0 {
        return;
    }
    let one = |car: Entity| {
        let (body, (v, _, off, _)) = cars.get(car).ok()?;
        Some(Saved { model: v.model.clone(), paint: v.paint, at: body.at, yaw: body.yaw, shape: v.shape, kind: Kind::of(off)? })
    };
    let list: Vec<Saved> = lately.cars().filter_map(one).collect();
    match serde_json::to_value(list) {
        Ok(v) => drop(parts.0.insert(KEY.into(), v)),
        Err(e) => error!("{KEY}: not saved: {e}"),
    }
}

/// A new game, or a save from before, has no part: then none waits.
fn restore(
    mut told: MessageReader<Restored>,
    parts: Res<SaveParts>,
    mut lately: ResMut<Lately>,
    cars: Query<&Vehicle>,
    mut commands: Commands,
    mut make: MessageWriter<MakeCar>,
) {
    if told.read().count() == 0 {
        return;
    }
    for old in lately.0.drain(..) {
        if cars.get(old.car).is_ok_and(|v| v.seats.iter().any(Option::is_some)) {
            commands.entity(old.car).try_remove::<Spared>();
        } else {
            commands.entity(old.car).try_despawn();
        }
    }
    let list = parts.0.get(KEY).map_or(Ok(Vec::new()), Vec::<Saved>::deserialize).unwrap_or_else(|e| {
        warn!("{KEY}: its part of the save is not readable: {e}");
        Vec::new()
    });
    for s in list.into_iter().filter(|s| s.at.is_finite() && s.yaw.is_finite()).take(WAIT) {
        let (owner, keeper, motion) = match s.kind {
            Kind::Car => ("core", Keeper::Player, Motion::Still),
            Kind::Boat => ("water", Keeper::Nobody, Motion::Guided),
            Kind::Aircraft => ("air", Keeper::Player, Motion::Guided),
        };
        let entity = commands.spawn(Spared).id();
        make.write(MakeCar { entity, owner, model: s.model, paint: s.paint, keeper, at: s.at, yaw: s.yaw, motion });
        lately.0.push(One { car: entity, asked: Some((0, s.shape.clamp(0.3, 1.0))) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> (App, Entity) {
        let mut app = App::new();
        app.init_resource::<Lately>().init_resource::<Blips>().init_resource::<SaveParts>();
        app.add_message::<Saving>().add_message::<Restored>().add_message::<MakeCar>();
        app.add_systems(Update, (restore, take, marks, save).chain());
        let me = app.world_mut().spawn(Player).id();
        (app, me)
    }
    fn car(app: &mut App, x: f32) -> Entity {
        let v = Vehicle { model: "mote_hatch".into(), shape: 0.8, ..default() };
        app.world_mut().spawn((v, Body { at: Vec3::new(x, 0.0, 0.0), ..default() }, Owner("core"))).id()
    }
    fn drive(app: &mut App, me: Entity, car: Entity) {
        app.world_mut().entity_mut(me).insert(Seated { car, seat: 0 });
        app.update();
        app.world_mut().entity_mut(me).remove::<Seated>();
        app.update();
    }

    #[test]
    fn the_last_four_wait_and_the_oldest_is_forgotten() {
        let (mut app, me) = world();
        let cars: Vec<Entity> = (0..5).map(|i| car(&mut app, i as f32 * 10.0)).collect();
        cars.iter().for_each(|c| drive(&mut app, me, *c));
        assert_eq!(app.world().resource::<Lately>().cars().collect::<Vec<_>>(), cars[1..]);
        let kept: Vec<bool> = cars.iter().map(|c| app.world().entity(*c).contains::<Spared>()).collect();
        assert_eq!(kept, [false, true, true, true, true]);
        assert_eq!(app.world().resource::<Blips>().0.len(), WAIT);
        // Taken again, it is the newest.
        drive(&mut app, me, cars[1]);
        assert_eq!(app.world().resource::<Lately>().cars().last(), Some(cars[1]));
        // One that is his, or a mission's, is not among them.
        app.world_mut().entity_mut(cars[2]).insert(Mine(1));
        app.world_mut().get_mut::<Vehicle>(cars[3]).unwrap().keeper = Keeper::Story;
        app.update();
        assert_eq!(app.world().resource::<Lately>().cars().collect::<Vec<_>>(), [cars[4], cars[1]]);
        assert!(!app.world().entity(cars[2]).contains::<Spared>());
    }

    #[test]
    fn a_saved_game_brings_them_back_where_they_stood() {
        let (mut app, me) = world();
        let one = car(&mut app, 30.0);
        drive(&mut app, me, one);
        app.world_mut().write_message(Saving);
        app.update();
        app.world_mut().write_message(Restored);
        app.update();
        assert!(app.world().get_entity(one).is_err(), "the one from before the loading is gone");
        let made: Vec<MakeCar> = app.world_mut().resource_mut::<Messages<MakeCar>>().drain().collect();
        assert_eq!(made.len(), 1);
        assert_eq!((made[0].at.x, made[0].model.as_str(), made[0].owner), (30.0, "mote_hatch", "core"));
        assert!(app.world().entity(made[0].entity).contains::<Spared>());
        app.world_mut().entity_mut(made[0].entity).insert((Vehicle { shape: 1.0, ..default() }, Body::default(), Owner("core")));
        app.update();
        assert_eq!(app.world().get::<Vehicle>(made[0].entity).unwrap().shape, 0.8);
        // A new game has none.
        app.world_mut().resource_mut::<SaveParts>().0.clear();
        app.world_mut().write_message(Restored);
        app.update();
        assert_eq!(app.world().resource::<Lately>().cars().count(), 0);
        assert!(app.world().resource::<Blips>().0.is_empty());
    }
}
