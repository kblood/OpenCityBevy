//! Contact with the part beyond the car's collision rectangle, and what comes off it.
//! The simulation owns the loose object even in a game without a renderer.

use super::piece::Piece;
use super::*;
use crate::collide::{self, World as Solids};
use oc_vehicles::damage::Breaks;
use oc_vehicles::wants::ChangeSolids;
use std::collections::BTreeMap;

/// Only permanent losses go into the save. An ajar door can be shut before the next drive.
/// Remember the same four masks while the garage has a car out of the street.
pub(super) fn keep(
    mut commands: Commands,
    mut kept: Local<BTreeMap<u32, [u8; 4]>>,
    mut parts: ResMut<SaveParts>,
    garage: Option<Res<Garaged>>,
    (mut saving, mut restored): (MessageReader<Saving>, MessageReader<Restored>),
    mut cars: Query<(Entity, Ref<Mine>, &mut Damage), Or<(Changed<Damage>, Added<Mine>)>>,
) {
    const KEY: &str = "bodywork/parts";
    let loaded = restored.read().count() > 0;
    if loaded {
        *kept = parts.0.get(KEY).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    }
    for (e, mine, mut d) in &mut cars {
        if (mine.is_added() || d.is_added())
            && let Some(&[loose, torn, trim, panes]) = kept.get(&mine.0)
        {
            d.breaks = Breaks { loose: loose & 127, torn: torn & 127, trim: trim & 15, panes: panes & 63 };
            d.glass = [panes & 1 != 0, panes & 2 != 0, panes & 20 != 0, panes & 40 != 0];
            d.version += 1;
            // These have already come off. Do not scatter them again when the car comes back.
            let gone = u16::from(d.breaks.torn) | (u16::from(d.breaks.trim) << SLOTS);
            commands.entity(e).try_insert(Panels::returned(gone));
        } else if !loaded {
            let Breaks { loose, torn, trim, panes } = d.breaks;
            if d.breaks == Breaks::default() {
                kept.remove(&mine.0);
            } else {
                kept.insert(mine.0, [loose, torn, trim, panes]);
            }
        }
    }
    if saving.read().count() > 0 {
        if let Some(garage) = garage {
            kept.retain(|id, _| garage.fleet.cars.iter().any(|car| car.id == *id));
        }
        parts.0.remove(KEY);
        if !kept.is_empty()
            && let Ok(v) = serde_json::to_value(&*kept)
        {
            parts.0.insert(KEY.into(), v);
        }
    }
}

fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}

/// Sweep three strips along the projecting edge. Against another car the strip moves
/// by the relative velocity, so an oncoming car can catch a stationary open door.
fn strips(hinge: Vec2, arm: Vec2, step: Vec2) -> [collide::Plan; 3] {
    let f = step.normalize_or(arm.normalize_or(Vec2::Y));
    let l = Vec2::new(f.y, -f.x);
    let half = Vec2::new(arm.dot(l).abs(), arm.dot(f).abs()) * 0.125 + Vec2::new(0.045, 0.045 + step.length() * 0.5);
    [0.375, 0.625, 0.875].map(|t| (hinge + arm * t - step * 0.5, l, f, half))
}

fn catches(world: &Solids, hinge: Vec2, arm: Vec2, step: Vec2, y: f32) -> bool {
    strips(hinge, arm, step).iter().any(|&(at, _, f, half)| world.rect_contact(at, f, half, y - 0.3, y + 0.35).is_some())
}

type DoorCar = (Entity, &'static Body, &'static Vehicle, &'static mut Panels, &'static mut Damage, Option<&'static Pedals>);

pub(super) fn catch(
    (clock, town, fleet, moves, shapes, view): (Res<Clock>, Res<Town>, Res<Fleet>, Res<core::Moves>, Res<Shapes>, Res<View>),
    players: Query<(), With<Player>>,
    mut cars: Query<DoorCar, Without<Lying>>,
    mut sounds: MessageWriter<PlaySound>,
    mut notices: MessageWriter<Notice>,
) {
    if clock.dt <= 0.0 {
        return;
    }
    for (id, body, vehicle, mut panels, mut damage, pedals) in &mut cars {
        if body.at.distance_squared(view.eye) > NEAR * NEAR {
            continue;
        }
        let Some(shape) = shapes.0.get(&vehicle.model) else { continue };
        let driving = vehicle.seats[0].is_some_and(|e| players.contains(e));
        let hurry = driving && pedals.is_some_and(|p| p.drive.abs() > 0.4);
        let velocity = flat(body.velocity);
        let turn = Quat::from_rotation_y(body.yaw);
        for (slot, door) in panels.all.iter_mut().take(4).enumerate() {
            if door.hold == Hold::Torn || door.angle < 0.1 {
                continue;
            }
            let Some(panel) = &shape.plan.panels[slot] else { continue };
            if hurry && slot < 2 && door.held <= 0.3 && door.hurry() {
                notices.write(Notice { text: "Door ajar · Stop to shut it".into(), big: false, answer: false });
            }
            let hinge = flat(body.at + turn * (panel.pivot - Vec3::Z * shape.middle));
            let arm = flat(turn * panel.turn(door.angle) * Vec3::Z * (2.0 * (panel.middle.z - panel.pivot.z)));
            let y = body.at.y + panel.middle.y;
            let mut impact = 0.0_f32;
            if velocity.length_squared() > 0.25 && catches(&town.solids, hinge, arm, velocity * clock.dt, y) {
                impact = velocity.length();
            }
            moves.sim.cars_near(hinge, 12.0, |other| {
                let c = &other.car;
                let m = &fleet.models[other.model];
                if other.entity == id || y < c.position.y || y > c.position.y + m.size[1] {
                    return;
                }
                let relative = velocity - c.velocity_at(hinge + arm);
                let plan = c.plan(m);
                if relative.length_squared() > 0.25
                    && strips(hinge, arm, relative * clock.dt).iter().any(|p| collide::rects(*p, plan).is_some())
                {
                    impact = impact.max(relative.length());
                }
            });
            if impact > 0.0 && door.struck(impact) {
                damage.rip(slot);
                let edge = hinge + arm;
                sounds.write(PlaySound { name: "metal_medium".into(), at: Some(Vec3::new(edge.x, y, edge.y)), volume: 0.9, pitch: 0.9 });
            }
        }
    }
}

#[derive(Component)]
#[component(storage = "SparseSet")]
pub(crate) struct Off {
    pub car: Entity,
    pub slot: usize,
    middle: Vec3,
    piece: Piece,
    size: Vec2,
    since: f64,
    unseen: f32,
}

impl Off {
    pub(crate) fn resting_door(&self) -> Option<Vec3> {
        (self.slot < 4 && self.piece.still).then_some(self.piece.at)
    }

    fn transform(&self) -> Transform {
        Transform::from_translation(self.piece.at - self.piece.turn * self.middle).with_rotation(self.piece.turn)
    }
}

type Shedding = (Entity, &'static Body, &'static Car, &'static Vehicle, &'static Damage, &'static mut Panels);

pub(super) fn scatter(
    mut commands: Commands,
    (clock, view, shapes): (Res<Clock>, Res<View>, Res<Shapes>),
    mut cars: Query<Shedding>,
    loose: Query<(), With<Off>>,
) {
    let mut count = loose.iter().count();
    for (car, body, c, vehicle, damage, mut panels) in &mut cars {
        let Some(shape) = shapes.0.get(&vehicle.model) else { continue };
        let mut gone = u16::from(damage.breaks.trim) << SLOTS;
        for (slot, panel) in panels.all.iter().enumerate() {
            if panel.hold == Hold::Torn {
                gone |= 1 << slot;
            }
        }
        let mut new = gone & !panels.gone;
        panels.gone = gone;
        if new == 0 || count >= LOOSE || body.at.distance_squared(view.eye) > NEAR * NEAR {
            continue;
        }
        while new != 0 && count < LOOSE {
            let slot = new.trailing_zeros() as usize;
            new &= new - 1;
            let (panel, angle, size) = if slot < SLOTS {
                let size = if slot < 4 { Vec2::new(1.05, 0.85) } else { Vec2::new(1.35, 0.9) };
                (&shape.plan.panels[slot], panels.all[slot].angle, size)
            } else {
                let size = if slot < SLOTS + 2 { Vec2::new(body.half.x * 1.65, 0.32) } else { Vec2::splat(0.18) };
                (&shape.plan.trim[slot - SLOTS], 0.0, size)
            };
            let Some(panel) = panel else { continue };
            let hinge = panel.turn(angle);
            let middle = panel.middle;
            let centre = panel.pivot + hinge * (middle - panel.pivot) - Vec3::Y * c.worn.drop;
            let at = c.position + c.rotation() * centre;
            let velocity = c.velocity_at(flat(at));
            let piece = Piece::new(at, c.rotation() * hinge, panel.inward, Vec3::new(velocity.x, c.fall, velocity.y), slot);
            let off = Off { car, slot, middle, piece, size, since: clock.seconds, unseen: 0.0 };
            commands.spawn((off.transform(), off, Visibility::Visible, Moves));
            count += 1;
        }
    }
}

pub(super) fn fly(
    mut commands: Commands,
    (clock, view, town, moves, fleet): (Res<Clock>, Res<View>, Res<Town>, Res<core::Moves>, Res<Fleet>),
    mut loose: Query<(Entity, &mut Off, &mut Transform)>,
    mut changes: MessageWriter<ChangeSolids>,
    mut restored: MessageReader<Restored>,
) {
    let reset = restored.read().count() > 0;
    for (e, mut off, mut at) in &mut loose {
        let key = solids::key("panel", e.index_u32() as usize);
        let to = off.piece.at - view.eye;
        let seen = to.length_squared() < 36.0 || to.dot(view.forward) > to.length() * 0.35;
        off.unseen = if seen { 0.0 } else { off.unseen + clock.dt };
        if reset || off.unseen > 1.5 && (clock.seconds > off.since + LIES || to.length_squared() > LOST * LOST) {
            if off.piece.still {
                changes.write(ChangeSolids::Remove { key });
            }
            commands.entity(e).try_despawn();
            continue;
        }
        if off.piece.still {
            let p = flat(off.piece.at);
            let mut kick = Vec2::ZERO;
            moves.sim.cars_near(p, 9.0, |a| {
                let c = &a.car;
                if c.velocity.length_squared() > kick.length_squared().max(1.0)
                    && (c.position.y - off.piece.at.y).abs() < 0.4
                    && crate::sim::gap(c, &fleet.models[a.model], p) < 0.15
                {
                    kick = c.velocity;
                }
            });
            if kick == Vec2::ZERO {
                continue;
            }
            changes.write(ChangeSolids::Remove { key });
            off.piece.kick(kick * 0.65);
        }
        off.piece.step(&town.solids, clock.dt);
        *at = off.transform();
        if off.piece.still {
            changes.write(ChangeSolids::Put { key, solid: off.piece.solid(off.size) });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_post_between_frames_catches_only_the_door_on_its_side() {
        let post = Obb::new(Vec3::new(1.04, 0.9, -1.6), Vec3::new(0.16, 1.8, 0.16), 0.0, 0.0, Kind::Solid);
        let world = Solids::from_boxes(vec![post]);
        let hinge = Vec2::new(0.835, 0.0);
        let arm = Vec2::new(0.25, -1.14);
        let step = Vec2::Y * 1.2;
        assert!(catches(&world, hinge, arm, step, 0.7));
        assert!(!catches(&world, hinge, arm, Vec2::ZERO, 0.7));
        assert!(!catches(&world, -hinge, arm, step, 0.7));
        assert!(!catches(&world, hinge, arm, step, 2.2));
        assert!(world.rect_contact(Vec2::ZERO, Vec2::Y, Vec2::new(0.92, 2.0), 0.32, 1.5).is_none());
    }

    #[test]
    fn a_passing_car_can_catch_a_stationary_door_and_a_wall_can_catch_it_in_reverse() {
        let hinge = Vec2::new(0.83, 0.0);
        let arm = Vec2::new(0.7, -0.9);
        let other = (Vec2::new(2.2, 1.8), Vec2::X, Vec2::Y, Vec2::new(0.9, 2.0));
        let hit = |step| strips(hinge, arm, step).iter().any(|p| collide::rects(*p, other).is_some());
        assert!(!hit(Vec2::ZERO) && hit(-Vec2::Y * 1.3));
        let wall = Obb::new(Vec3::new(1.6, 1.5, 0.1), Vec3::new(0.25, 3.0, 2.0), 0.0, 0.0, Kind::Solid);
        assert!(catches(&Solids::from_boxes(vec![wall]), hinge, arm, -Vec2::Y, 0.7));
    }
}
