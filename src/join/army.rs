//! The army in the joined game: its turrets and its helicopter are drawn here, and what it offers goes to the systems that want it.
//! The vehicles themselves are cars like all others, the depot is built in [`super::solids`] and [`super::shapes`], and its closed
//! lanes are joined with those of the police in [`super::talk`].

use super::copter::Part;
use crate::{
    car::Model,
    core::Between,
    look::*,
    stage::{CarParts, Drawn, Sheer},
};
use bevy::{camera::primitives::Aabb, mesh::MeshTag, prelude::*};
use oc_air::shape::{BLURRED, haze};
use oc_army::{
    facts::Kind,
    wants::{self as army, ArmyVehicle, Gunship, SmokeCloud, Soldier},
};
use oc_contract::{Body, Clock, Phase, Seated};
use oc_vehicles::{blast, wants as vehicles};
use std::path::Path;
use {
    oc_figures::wants as figures,
    oc_hideouts::wants as hideouts,
    oc_missions::wants as missions,
    oc_police::wants as police,
    oc_sound::wants::{Hum, Wields},
};

/// It leans about the middle of the cabin, this high over the skids.
const CABIN: f32 = 1.6;
/// Radians a second of a rotor at full speed.
const SPIN: f32 = 34.0;
/// What a blast at its skin does to a helicopter that stands 700.
const BLAST: f32 = 400.0;
/// Burnt out.
const SOOT: u32 = 0x2e_2c2a;

pub struct ArmyJoin;
impl Plugin for ArmyJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (stars, spotted, fronts, blasts, shots, shoves, smokes, uniforms, inside, hums, depot).in_set(Between::Begin),
        )
        .add_systems(Update, ((mount, turn).chain(), fly).in_set(Phase::Show).run_if(resource_exists::<Kit>));
    }
}

// ---- to the others ------------------------------------------------------------------------------------------------------

fn stars(mut asked: MessageReader<army::SetStars>, mut set: MessageWriter<police::SetStars>) {
    set.write_batch(asked.read().map(|s| police::SetStars { stars: s.stars }));
}

/// A mission may want the depot quiet or the player a guest there, and hears of its alarm.
fn depot(
    told: Res<missions::DepotRules>,
    mut rules: ResMut<army::DepotRules>,
    mut news: MessageReader<army::DepotEvent>,
    mut alarm: MessageWriter<missions::DepotAlarm>,
) {
    rules.set_if_neq(army::DepotRules { quiet: told.quiet, guests: told.guests });
    alarm.write_batch(news.read().filter(|n| **n == army::DepotEvent::Alarm).map(|_| missions::DepotAlarm));
}

/// What a soldier sees, the police know.
fn spotted(mut ours: MessageReader<army::Spotted>, mut theirs: MessageWriter<police::Spotted>) {
    theirs.write_batch(ours.read().map(|_| police::Spotted));
}

fn fronts(ours: Res<army::ArmyFront>, mut theirs: ResMut<police::ArmyFront>) {
    if ours.is_changed() {
        theirs.0.clone_from(&ours.0);
    }
}

/// Their explosions, and what any explosion does to their helicopter. How much armour helps is up to the vehicles.
fn blasts(
    mut asked: MessageReader<army::Blast>,
    mut all: ParamSet<(MessageWriter<vehicles::Blast>, MessageReader<vehicles::Blast>)>,
    ships: Query<(Entity, &Body), With<Gunship>>,
    mut hit: MessageWriter<army::HitAircraft>,
) {
    for b in all.p1().read() {
        for (craft, body) in &ships {
            let strength = blast::strength(b.at.distance(body.at + Vec3::Y * CABIN) - 1.5, b.size);
            if strength > 0.0 {
                hit.write(army::HitAircraft { craft, by: b.by, amount: strength * BLAST });
            }
        }
    }
    all.p0().write_batch(asked.read().map(|b| vehicles::Blast { at: b.at, by: b.by, size: b.size }));
}

fn shots(mut shot: MessageReader<army::ShotCar>, mut hit: MessageWriter<vehicles::HitCar>) {
    hit.write_batch(shot.read().map(|s| vehicles::HitCar { car: s.car, by: s.by, amount: s.amount, at: s.at, way: s.way }));
}

/// What their vehicles push out of their way.
fn shoves(mut asked: MessageReader<army::Shove>, mut out: MessageWriter<vehicles::Shove>) {
    out.write_batch(asked.read().map(|s| vehicles::Shove { who: s.car, change: s.change, spin: 0.0 }));
}

/// Neither the police nor the gangs see through their smoke, the soldiers not through that of the police, and nobody through what
/// comes out of a can.
fn smokes(
    clouds: Query<(&Body, &SmokeCloud)>,
    cans: Query<(&Body, &oc_combat::wants::SmokeCloud)>,
    team: Res<police::TeamSmoke>,
    mut cops: ResMut<police::Smokes>,
    mut gangs: ResMut<hideouts::Smokes>,
    mut troops: ResMut<army::Smokes>,
) {
    let theirs = clouds.iter().map(|(b, c)| (b.at + Vec3::Y, c.size));
    let thrown: Vec<(Vec3, f32)> = cans.iter().map(|(b, c)| (b.at + Vec3::Y, c.size)).collect();
    let now: Vec<(Vec3, f32)> = theirs.chain(thrown.iter().copied()).collect();
    if !troops.0.iter().eq(thrown.iter().chain(&team.0)) {
        troops.0 = [&thrown[..], &team.0].concat();
    }
    if cops.0 != now {
        cops.0.clone_from(&now);
        gangs.0 = now;
    }
}

/// Soldiers wear their field dress instead of an officer's clothes.
fn uniforms(mut commands: Commands, soldiers: Query<(Entity, &Soldier), Changed<Soldier>>) {
    for (e, Soldier { uniform: u }) in &soldiers {
        commands.entity(e).try_insert(figures::FieldDress {
            helmet: u.helmet,
            helmet_band: u.helmet_band,
            vest: u.vest,
            shirt: u.shirt,
            trousers: u.trousers,
            trim: u.trim,
            boots: u.boots,
            soles: u.soles,
            pack: u.pack,
            goggles: u.goggles,
        });
    }
}

/// Nobody sees who sits in closed armour; from the truck they look out.
fn inside(
    mut commands: Commands,
    people: Query<(Entity, Option<&Seated>, Has<figures::Inside>), Or<(Changed<Seated>, With<figures::Inside>)>>,
    vehicles: Query<&ArmyVehicle>,
) {
    for (who, sits, hidden) in &people {
        let closed = sits.and_then(|s| vehicles.get(s.car).ok()).is_some_and(|v| v.kind != Kind::Truck);
        match (closed, hidden) {
            (true, false) => _ = commands.entity(who).try_insert(figures::Inside),
            (false, true) => _ = commands.entity(who).try_remove::<figures::Inside>(),
            _ => {}
        }
    }
}

/// The helicopter hums as fast and as loud as its rotor turns, and its gun is a heavy one.
fn hums(mut commands: Commands, mut ships: Query<(Entity, &Gunship, Option<&mut Hum>), Changed<Gunship>>) {
    for (e, ship, hum) in &mut ships {
        let (volume, pitch) = (ship.rotor, 0.35 + 0.55 * ship.rotor);
        match hum {
            Some(_) if ship.rotor <= 0.05 => _ = commands.entity(e).try_remove::<Hum>(),
            Some(mut hum) => (hum.volume, hum.pitch) = (volume, pitch),
            None if ship.rotor > 0.05 => _ = commands.entity(e).try_insert((Hum { sound: "rotor", volume, pitch }, Wields("heavy"))),
            None => {}
        }
    }
}

// ---- the picture --------------------------------------------------------------------------------------------------------

/// The parts that turn on army vehicles, ready to be put on one: turret and gun, by the fleet's order.
#[derive(Resource)]
pub struct Kit {
    guns: Vec<(Kind, [(Drawn, Vec3); 2])>,
    /// The helicopter's parts: about what each turns, and whether it is [`Sheer`].
    ship: Vec<(Drawn, Vec3, Vec3, Turns, bool)>,
}
/// How a part of the helicopter moves.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
enum Turns {
    Never,
    Gun,
    /// The blades, and what one sees of them at full speed.
    Blades,
    Blur,
    Tail,
}
#[derive(Component, Clone, Copy)]
struct ShipPart {
    pivot: Vec3,
    axis: Vec3,
    turns: Turns,
}
/// On a vehicle with a turret.
#[derive(Component)]
struct Mounted {
    turret: Entity,
    gun: Entity,
}
#[derive(Component)]
struct Mount;

/// `ship_skin` is the helicopter's place in the texture array, that of a vehicle is its place in the fleet.
pub fn read(assets: &Path, fleet: &[Model], ship_skin: usize, mut add: impl FnMut((Mesh, Aabb)) -> Drawn) -> Result<Kit, String> {
    let folder = assets.join("army");
    let mut guns = Vec::new();
    for kind in [Kind::Scout, Kind::Tracked] {
        let id = kind.facts().id;
        let skin = fleet.iter().position(|m| m.id == id).ok_or(format!("no {id} in the fleet"))?;
        let parts = Part::read(&folder.join(format!("{id}.json")))?;
        let find = |name: &str| parts.iter().find(|p| p.name == name).ok_or(format!("{id} has no {name}"));
        let mut one = |p: &Part| (add(p.mesh(skin)), Vec3::from(p.pivot));
        guns.push((kind, [one(find("turret")?), one(find("gun")?)]));
    }
    let parts = Part::read(&folder.join("army_heli.json"))?;
    let ship = parts.iter().map(|p| {
        let turns = match p.name.as_str() {
            "gun" => Turns::Gun,
            "main_rotor" => Turns::Blades,
            "tail_rotor" => Turns::Tail,
            "rotor_blur" => Turns::Blur,
            _ => Turns::Never,
        };
        (add(p.mesh(ship_skin)), Vec3::from(p.pivot), Vec3::from(p.axis), turns, p.is_sheer())
    });
    let ship = ship.collect();
    Ok(Kit { guns, ship })
}

/// New vehicles get their turret; it hangs on the body and leans with it.
fn mount(mut commands: Commands, kit: Res<Kit>, new: Query<(Entity, &ArmyVehicle, &CarParts), Without<Mounted>>) {
    for (car, vehicle, parts) in &new {
        let Some((_, [turret, gun])) = kit.guns.iter().find(|g| g.0 == vehicle.kind) else { continue };
        let mut put = |(drawn, _): &(Drawn, Vec3), at: Vec3, on: Entity| {
            let place = Transform::from_translation(at);
            commands.spawn((drawn.clone(), MeshTag::new(TAG_TINT), Mount, place, Visibility::Inherited, ChildOf(on))).id()
        };
        let base = put(turret, turret.1, parts.body);
        let gun = put(gun, gun.1 - turret.1, base);
        commands.entity(car).try_insert(Mounted { turret: base, gun });
    }
}

fn turn(
    cars: Query<(&ArmyVehicle, &Mounted, &CarParts)>,
    bodies: Query<&MeshTag, Without<Mount>>,
    mut mounts: Query<(&mut Transform, &mut MeshTag), With<Mount>>,
) {
    for (vehicle, on, parts) in &cars {
        let tag = bodies.get(parts.body).ok();
        // Up is a turn against the left axis.
        let turns = [(on.turret, Quat::from_rotation_y(vehicle.yaw)), (on.gun, Quat::from_rotation_x(-vehicle.pitch))];
        for (part, turn) in turns {
            let Ok((mut at, mut own)) = mounts.get_mut(part) else { continue };
            if at.rotation != turn {
                at.rotation = turn;
            }
            if let Some(tag) = tag {
                // Paint and soot of the body.
                own.set_if_neq(tag.clone());
            }
        }
    }
}

/// Dresses a new helicopter, moves it, and turns its rotors and its gun.
fn fly(
    mut commands: Commands,
    clock: Res<Clock>,
    kit: Res<Kit>,
    mut angle: Local<f32>,
    new: Query<Entity, Added<Gunship>>,
    mut ships: Query<(&Body, &Gunship, &Children, &mut Transform)>,
    mut parts: Query<(&ShipPart, &mut Transform, &mut Visibility, &mut MeshTag), Without<Gunship>>,
) {
    for e in &new {
        commands.entity(e).try_insert((Transform::IDENTITY, Visibility::Visible)).with_children(|c| {
            for (drawn, pivot, axis, turns, sheer) in &kit.ship {
                let part = ShipPart { pivot: *pivot, axis: *axis, turns: *turns };
                let at = Transform::from_translation(*pivot);
                let mut spawned = c.spawn((drawn.clone(), MeshTag::new(TAG_TINT), at, Visibility::Inherited, part));
                if *sheer {
                    spawned.insert(Sheer);
                }
            }
        });
    }
    for (body, ship, children, mut at) in &mut ships {
        *angle = (*angle + clock.dt * SPIN * ship.rotor) % std::f32::consts::TAU;
        at.set_if_neq(stands(body, ship));
        let tag = MeshTag::new(TAG_TINT | if ship.wreck { SOOT } else { oc_army::facts::PAINT });
        for child in children.iter() {
            let Ok((part, mut own, mut visible, mut old)) = parts.get_mut(child) else { continue };
            old.set_if_neq(if part.turns == Turns::Blur { MeshTag::new(TAG_TINT | haze(ship.rotor)) } else { tag.clone() });
            let hides = match part.turns {
                Turns::Blades => ship.rotor > BLURRED.1,
                Turns::Blur => ship.rotor <= BLURRED.0,
                _ => false,
            };
            visible.set_if_neq(if hides { Visibility::Hidden } else { Visibility::Inherited });
            let turn = match part.turns {
                Turns::Never => continue,
                Turns::Gun => Quat::from_rotation_y(ship.gun_yaw) * Quat::from_rotation_x(-ship.gun_pitch),
                _ => Quat::from_axis_angle(part.axis, *angle),
            };
            own.set_if_neq(Transform::from_translation(part.pivot).with_rotation(turn));
        }
    }
}

/// `Body` is at the feet of the skids; nose down and leaning to the left are positive.
fn stands(body: &Body, ship: &Gunship) -> Transform {
    let turn = Quat::from_rotation_y(body.yaw) * Quat::from_rotation_x(ship.nose) * Quat::from_rotation_z(-ship.bank);
    Transform::from_translation(body.at + Vec3::Y * CABIN - turn * Vec3::Y * CABIN).with_rotation(turn)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{ARMY, car_file};

    #[test]
    fn the_models_are_there_and_agree_with_the_rules() {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
        let fleet: Vec<Model> = ARMY.iter().map(|id| Model::read(&car_file(&assets, id, "json")).unwrap()).collect();
        let blank = || (Mesh3d::default(), MeshMaterial3d::default(), Aabb::default(), bevy::camera::visibility::NoAutoAabb);
        let mut meshes = 0;
        let kit = read(&assets, &fleet, 0, |(mesh, bounds)| {
            assert!(mesh.count_vertices() > 0);
            // About its own pivot: nothing hangs far below it, as it did when the pivot was taken off twice.
            assert!(bounds.center.y - bounds.half_extents.y > -1.0, "{bounds:?}");
            meshes += 1;
            blank()
        });
        let kit = kit.unwrap();
        assert_eq!((meshes, kit.ship.len()), (10, 6));
        // One sees through its glass and its turning blades, and through nothing else.
        assert_eq!(kit.ship.iter().filter(|part| part.4).count(), 2);
        for (kind, [turret, gun]) in &kit.guns {
            let facts = kind.facts().turret.unwrap();
            assert_eq!((turret.1, gun.1), (facts.turret, facts.gun));
        }
        for (model, kind) in fleet.iter().zip([Kind::Truck, Kind::Scout, Kind::Tracked]) {
            let theirs = oc_vehicles::facts::of(&model.id);
            let ours = kind.facts();
            assert_eq!((theirs.id, theirs.armour, theirs.price), (ours.id, ours.armour, ours.price));
            assert_eq!(theirs.seats[..], ours.seats[..], "{}", ours.id);
            // Everybody sits inside, hips where the model has a seat.
            for seat in 0..4 {
                let at = crate::doors::seat_place(model, seat);
                assert!((at.y - ours.seats[seat as usize].y).abs() < 1e-3 && at.x.abs() < model.size[0] / 2.0);
            }
        }
    }

    #[test]
    fn a_helicopter_that_leans_left_has_its_left_side_low() {
        let ship = Gunship { nose: 0.2, bank: 0.3, ..default() };
        let at = stands(&Body::default(), &ship);
        assert!(at.transform_point(Vec3::new(1.0, CABIN, 0.0)).y < CABIN && at.transform_point(Vec3::new(0.0, CABIN, 3.0)).y < CABIN);
    }
}
