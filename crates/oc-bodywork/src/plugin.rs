//! Joins the rules to the game through `oc-contract` and [`wants`](crate::wants).
//!
//! It costs next to nothing: panels are looked at only on cars where one is not shut, rescues only for cars that lie, and the
//! search for a boot is one distance for each car.

mod boots;
mod crew;
#[cfg(test)]
mod tests;

use crate::{BONNET, BOOT, BOOT_RIGHT, SLOTS, swing, wants::*};
use bevy::prelude::*;
use oc_contract::*;

/// Our name in [`Owner`] and [`Release`]: overturned cars of the traffic and those who help, until the car stands again.
pub const OWNER: &str = "bodywork";
/// Above getting in and out, which has its own key.
const RANK: u8 = 22;

pub struct BodyworkPlugin;
impl Plugin for BodyworkPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<OpenPanel>().add_message::<Heave>().add_message::<Upright>().add_message::<Catch>().add_message::<Haul>();
        app.init_resource::<Shapes>().init_resource::<Fleet>().init_resource::<Boxes>().init_resource::<KeptClear>();
        app.init_resource::<Busy>().init_resource::<boots::Boots>().init_resource::<crew::Shocks>();
        let hands = (crew::push, boots::hands).chain().in_set(AtCar);
        app.configure_sets(Update, AtCar.after(Phase::Input).before(Phase::Think));
        app.add_systems(Update, (hands, crew::crew.in_set(Phase::Think)).chain().run_if(resource_exists::<Town>));
        app.add_systems(Update, crew::stand.after(Phase::Think).before(Phase::Move));
        app.add_systems(Update, (crew::shocks, panels, boots::keep, shown).chain().in_set(Phase::React).run_if(resource_exists::<Town>));
    }
}

/// What the player's hands do.
#[derive(Resource, Default)]
struct Busy {
    /// Pushes this car, looking that way.
    push: Option<(Entity, f32)>,
    /// The boot of this car is open.
    open: Option<Entity>,
    /// We offered something in this frame, and it was what the player read at the end of the last one.
    offered: bool,
    hinted: bool,
}
impl Busy {
    /// Nobody else does anything for this press of the key.
    fn uses(pressed: &mut Pressed) {
        pressed.just.retain(|a| *a != Action::Interact);
    }
}

/// E does only what the player was told it does.
fn shown(prompt: Res<Prompt>, mut busy: ResMut<Busy>) {
    busy.hinted = busy.offered && prompt.rank == RANK;
}

/// The same for a car as long as it is there.
fn seed(car: Entity, vehicle: &Vehicle) -> u64 {
    (car.index_u32() ^ vehicle.paint) as u64
}

/// A place beside a car: x to its left, y along it, from its middle.
fn local(car: &Body, p: Vec3) -> Vec2 {
    let ((s, c), d) = (car.yaw.sin_cos(), p - car.at);
    Vec2::new(d.x * c - d.z * s, d.x * s + d.z * c)
}
fn world(car: &Body, p: Vec2) -> Vec3 {
    let (s, c) = car.yaw.sin_cos();
    car.at + Vec3::new(p.x * c + p.y * s, 0.0, p.y * c - p.x * s)
}

fn sound(name: &str, at: Vec3, volume: f32) -> PlaySound {
    PlaySound { name: name.into(), at: Some(at), volume, pitch: 1.0 }
}

/// Doors, bonnets and boots move.
fn panels(
    mut commands: Commands,
    clock: Res<Clock>,
    shapes: Res<Shapes>,
    mut asked: MessageReader<OpenPanel>,
    vehicles: Query<&Vehicle>,
    bruised: Query<(Entity, &Vehicle, &Bruises, Option<&Hinges>), Changed<Bruises>>,
    mut healed: RemovedComponents<Bruises>,
    mut cars: Query<(Entity, &Body, &mut Panels, Has<Bruises>)>,
    mut sounds: MessageWriter<PlaySound>,
) {
    let mut fresh: Vec<(Entity, Panels)> = Vec::new();
    let mut edit = |cars: &mut Query<(Entity, &Body, &mut Panels, Has<Bruises>)>, car: Entity, change: &dyn Fn(&mut swing::Swings)| {
        if let Ok((_, _, mut p, _)) = cars.get_mut(car) {
            return change(&mut p.all);
        }
        let i = fresh.iter().position(|f| f.0 == car).unwrap_or_else(|| {
            fresh.push((car, Panels::default()));
            fresh.len() - 1
        });
        change(&mut fresh[i].1.all);
    };
    let has = |vehicle: &Vehicle, slot: usize| shapes.0.get(&vehicle.model).is_some_and(|s| s.plan.panels[slot].is_some());
    for m in asked.read() {
        if m.slot < SLOTS && vehicles.get(m.car).is_ok_and(|v| has(v, m.slot)) {
            edit(&mut cars, m.car, &|all| all[m.slot].held = all[m.slot].held.max(m.seconds));
        }
    }
    for car in healed.read() {
        if let Ok((_, _, mut p, _)) = cars.get_mut(car) {
            p.all.iter_mut().filter(|s| s.hold != swing::Hold::Shut).for_each(|s| *s = swing::Swing::default());
            p.gone = 0;
        }
    }
    for (car, vehicle, wear, hinges) in &bruised {
        if !(0..SLOTS).any(|i| has(vehicle, i)) {
            continue;
        }
        let hinges = hinges.copied().unwrap_or_default();
        edit(&mut cars, car, &|all| {
            for (slot, panel) in all.iter_mut().enumerate().filter(|(i, _)| has(vehicle, *i)) {
                let bit = 1 << slot;
                let hit = if hinges.torn & bit != 0 {
                    swing::Hold::Torn
                } else if hinges.loose & bit != 0 {
                    swing::Hold::Loose
                } else if slot < BONNET && (hinges.torn | hinges.loose) & (0b0101 << (slot % 2)) != 0 {
                    // The other door took this hit. Do not apply it a second time as general side wear.
                    swing::Hold::Shut
                } else {
                    swing::hold(slot, &wear.0, seed(car, vehicle))
                };
                panel.hold = panel.hold.max(hit);
            }
        });
    }
    if clock.dt > 0.0 {
        for (car, body, mut p, bruised) in &mut cars {
            let gains = ((body.velocity - p.speed) / clock.dt).clamp_length_max(20.0);
            p.speed = body.velocity;
            let (s, c) = body.yaw.sin_cos();
            let (ahead, left) = (Vec3::new(s, 0.0, c), Vec3::new(c, 0.0, -s));
            let ride = swing::Ride { speed: body.velocity.dot(ahead), along: gains.dot(ahead), left: gains.dot(left) };
            for (slot, panel) in p.all.iter_mut().enumerate() {
                // Doors are heard when somebody gets in or out.
                if panel.step(slot, ride, clock.seconds, clock.dt) && slot >= BONNET {
                    sounds.write(sound("boot", body.at + Vec3::Y, 0.7));
                }
            }
            if !bruised && p.all.iter().all(swing::Swing::whole) {
                commands.entity(car).try_remove::<Panels>();
            }
        }
    }
    for (car, p) in fresh {
        commands.entity(car).try_insert(p);
    }
}
