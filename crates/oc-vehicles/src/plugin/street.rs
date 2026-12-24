//! Street furniture that breaks, and its loose parts.

use super::*;
use crate::{
    blast,
    smash::{Change, Hit, Kind, Mover, Street},
    wants::Debris,
};
use oc_city::collide::{self, Plan};
use std::collections::BTreeMap;

/// Vehicles further from the player than this meet the street's solids only.
const NEAR: f32 = 200.0;
const PERSON: f32 = 80.0;

#[derive(Resource)]
pub(super) struct Things {
    street: Street,
    /// Things from here on are not part of the city's own solids.
    added: usize,
    /// In order, for they are taken away in it, and who is spawned next gets their numbers.
    drawn: BTreeMap<usize, Entity>,
    drip: f32,
}

/// Keys of our solids: added things and loose parts.
fn own_key(i: usize) -> u64 {
    1 << 40 | i as u64
}
fn part_key(i: usize) -> u64 {
    2 << 40 | i as u64
}

pub(super) fn open(mut commands: Commands, town: Res<Town>) {
    let street = Street::from_city(&town.city);
    commands.insert_resource(Things { added: street.props.len(), street, drawn: BTreeMap::new(), drip: 0.0 });
}

pub(super) fn add(mut things: ResMut<Things>, mut new: MessageReader<AddBreakable>, mut solids: MessageWriter<ChangeSolids>) {
    for n in new.read() {
        let i = things.street.add(n.kind, n.at, n.yaw);
        solids.write(ChangeSolids::Put { key: own_key(i), solid: things.street.props[i].solid() });
    }
}

impl Things {
    fn hide(&self, i: usize, solids: &mut MessageWriter<ChangeSolids>) {
        let prop = &self.street.props[i];
        solids.write(ChangeSolids::Hide { at: flat(prop.at), kind: prop.kind });
        if i >= self.added {
            solids.write(ChangeSolids::Remove { key: own_key(i) });
        }
    }
    fn tell(&self, change: Change, solids: &mut MessageWriter<ChangeSolids>) {
        match change {
            Change::Rests(i, solid) => solids.write(ChangeSolids::Put { key: part_key(i), solid }),
            Change::Moves(i) => solids.write(ChangeSolids::Remove { key: part_key(i) }),
            Change::Stands(i) => {
                let prop = &self.street.props[i];
                if i >= self.added {
                    solids.write(ChangeSolids::Put { key: own_key(i), solid: prop.solid() });
                }
                solids.write(ChangeSolids::Show { at: flat(prop.at), kind: prop.kind })
            }
        };
    }
    /// An explosion takes down what stands close.
    pub(super) fn blast(&mut self, b: &Blast, solids: &mut MessageWriter<ChangeSolids>) {
        let near: Vec<usize> = self.street.near(flat(b.at), blast::REACH * b.size).collect();
        for i in near {
            let away = flat(self.street.props[i].at) - flat(b.at);
            let f = blast::strength(away.length(), b.size);
            if f >= blast::BREAKS {
                self.hide(i, solids);
                self.street.smash(i, away, 4.0 + 10.0 * f);
            }
        }
    }
}

type Movers<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static Body, &'static Vehicle, &'static Motion, Option<&'static Pedals>, &'static mut Damage, &'static mut Track),
>;

/// Breaks what a vehicle is about to run into, so that it does not stop dead at it.
pub(super) fn smash(
    clock: Res<Clock>,
    mut things: ResMut<Things>,
    mut cars: Movers,
    player: Query<(&Body, Option<&Seated>), With<Player>>,
    mut solids: MessageWriter<ChangeSolids>,
    mut out: Out,
) {
    let (Ok((hero, seated)), true) = (player.single(), clock.dt > 0.0) else { return };
    let things = &mut *things;
    let mut changes = Vec::new();
    for (id, body, car, motion, pedals, mut damage, mut track) in &mut cars {
        let velocity = flat(body.velocity);
        let push = pedals.map_or(0.0, |p| p.drive).clamp(-1.0, 1.0);
        let pushing = if push.abs() > 0.3 && car.seats[0].is_some() { crate::forward(body.yaw) * push.signum() } else { Vec2::ZERO };
        let still = velocity.length_squared() < 0.04 && pushing == Vec2::ZERO;
        // Traffic on its lane passes what stands beside it, but a part that lies in its way it pushes on.
        let guided = *motion == Motion::Guided && !things.street.broken.is_empty();
        if still || !(guided || *motion == Motion::Free) || body.at.distance(hero.at) > NEAR {
            continue;
        }
        let facts = facts::of(&car.model);
        let mover = Mover::vehicle(facts, body.at, body.yaw, velocity, pushing);
        if guided {
            things.street.bump(&mover, clock.dt, &mut changes);
            continue;
        }
        let hits = things.street.hits(&mover, clock.dt);
        let mut lost = 0.0;
        for hit in &hits {
            things.hide(hit.prop, &mut solids);
            things.street.smash(hit.prop, hit.way, hit.speed);
            noise(hit, &mut out);
        }
        let bumps = things.street.bump(&mover, clock.dt, &mut changes);
        for hit in hits.iter().chain(&bumps) {
            lost += hit.cost.speed;
            if hit.cost.dent > 1.2 || hit.cost.damage > 0.0 {
                let local = inside(body, hit.at.with_y(body.at.y + 0.55));
                let half = facts.half();
                let at = Vec3::new(local.x.clamp(-half.x, half.x), local.y, local.z.clamp(facts.z[0], facts.z[1]));
                let way = (Quat::from_rotation_y(-body.yaw) * Vec3::new(-hit.way.x, 0.0, -hit.way.y)).normalize_or(Vec3::NEG_Z);
                damage.crash(facts, at, way, hit.cost.dent.min(4.0));
                damage.health = (damage.health - hit.cost.damage).max(0.05_f32.min(damage.health));
            }
        }
        if let Some(way) = velocity.try_normalize()
            && lost > 0.0
        {
            let change = -way * lost.min(velocity.length() * 0.8);
            out.shove.write(Shove { who: id, change: Vec3::new(change.x, 0.0, change.y), spin: 0.0 });
            track.by = car.seats[0].or(track.by);
        }
    }
    // Somebody who runs into a bin sends it flying.
    if seated.is_none() {
        let half = Vec2::splat(0.28);
        let plan: Plan = (flat(hero.at), Vec2::X, Vec2::Y, half);
        let mover = Mover {
            plan,
            height: [hero.at.y, hero.at.y + 2.0 * hero.half.y],
            velocity: flat(hero.velocity),
            mass: PERSON,
            person: true,
            pushing: Vec2::ZERO,
        };
        for hit in things.street.hits(&mover, clock.dt) {
            things.hide(hit.prop, &mut solids);
            things.street.smash(hit.prop, hit.way, hit.speed);
            noise(&hit, &mut out);
        }
        things.street.bump(&mover, clock.dt, &mut changes);
    }
    for change in changes {
        things.tell(change, &mut solids);
    }
}

fn noise(hit: &Hit, out: &mut Out) {
    let gain = (hit.speed / 15.0).clamp(0.3, 1.0);
    let (name, pitch) = match hit.kind {
        Kind::Lamp | Kind::Sign => ("metal_medium", 1.2),
        Kind::Hydrant => ("metal_medium", 0.9),
        Kind::Bin => ("metal_light", 1.0),
        Kind::Bench | Kind::Fence | Kind::Tree => ("metal_light", 0.55),
    };
    out.sound(name, hit.at, gain, pitch);
    out.effect(Fx::Dust, hit.at + Vec3::Y * 0.3, Vec3::Y, 0.8);
    if hit.kind == Kind::Lamp {
        out.effect(Fx::Spark, hit.at + Vec3::Y * 0.5, Vec3::Y, 1.2);
    }
    if hit.kind == Kind::Hydrant {
        out.sound("water", hit.at, 0.8, 1.0);
    }
}

/// Moves loose parts and lets broken things stand again out of sight.
pub(super) fn live(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    view: Option<Res<View>>,
    player: Query<&Body, With<Player>>,
    cars: Query<(&Body, &Vehicle)>,
    mut things: ResMut<Things>,
    mut places: Query<&mut Transform, With<Debris>>,
    mut solids: MessageWriter<ChangeSolids>,
    mut out: Out,
) {
    if things.street.broken.is_empty() && things.drawn.is_empty() || clock.dt <= 0.0 {
        return;
    }
    let (Some(view), Ok(player)) = (view, player.single()) else { return };
    let things = &mut *things;
    let mut changes = Vec::new();
    let taken = |plan: Plan| {
        cars.iter().any(|(body, car)| {
            let near = flat(body.at).distance_squared(plan.0) < 15.0 * 15.0;
            near && collide::rects(facts::of(&car.model).plan(body.at, body.yaw), plan).is_some()
        })
    };
    things.street.step(&town.solids, clock.dt, player.at, |at| seen(&view, at), taken, &mut changes);
    for change in changes {
        things.tell(change, &mut solids);
    }
    things.drip -= clock.dt;
    let drip = things.drip <= 0.0;
    if drip {
        things.drip = 0.1;
    }
    let mut now = BTreeMap::new();
    for b in &things.street.broken {
        let home = things.street.props[b.prop].at;
        if drip && b.jet > 0.0 && view.eye.distance(home) < 90.0 {
            // The last seconds are a weak bubble.
            let strength = (b.jet / 4.0).min(1.0);
            out.effect(Fx::Splash, home + Vec3::Y * 0.2, Vec3::Y * 9.0 * strength, 1.6 * strength);
        }
        let Some(piece) = &b.piece else { continue };
        let place = Transform::from_translation(piece.at).with_rotation(piece.turn);
        let known = things.drawn.remove(&b.prop);
        let entity = match known {
            Some(e) => {
                if let Ok(mut t) = places.get_mut(e) {
                    t.set_if_neq(place);
                }
                e
            }
            None => commands.spawn((Debris { kind: piece.kind }, place, Owner(VEHICLES))).id(),
        };
        now.insert(b.prop, entity);
    }
    for gone in things.drawn.values() {
        commands.entity(*gone).despawn();
    }
    things.drawn = now;
}
