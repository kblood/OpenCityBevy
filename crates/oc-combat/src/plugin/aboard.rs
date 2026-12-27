//! Guns in cars: the player's keys in a seat, and what the others see of it. The shots themselves are in `shots`.

use super::*;
use crate::{
    aim,
    driveby::{Seat, Shake},
    trace::{Scene, forward},
    wants::CarAim,
    weapons::Weapon,
};
use oc_contract::Action;

/// The seat somebody sits in, and the car around it.
#[derive(Clone, Copy)]
pub struct Aboard {
    pub car: Entity,
    pub seat: Seat,
    pub velocity: Vec3,
}

/// `body` is the one of the person: core keeps it at the hips.
pub fn aboard(seated: Option<&Seated>, body: &Body, cars: &Cars) -> Option<Aboard> {
    let seated = seated?;
    let (_, car, ..) = cars.get(seated.car).ok()?;
    let along = (body.at - car.at).dot(forward(car.yaw)).clamp(-car.half.z, car.half.z);
    let seat = Seat { at: car.at, yaw: car.yaw, half: car.half, seat: seated.seat, along };
    Some(Aboard { car: seated.car, seat, velocity: car.velocity })
}

/// Whom and what a shot by `id` passes: the shooter, the own car and everybody in it.
pub fn own(id: Entity, car: Option<Entity>, people: &[Someone<Entity>]) -> Vec<Entity> {
    let mates = people.iter().filter(|p| car.is_some() && p.car == car).map(|p| p.id);
    [id].into_iter().chain(car).chain(mates).collect()
}

impl Combatant {
    /// In and out of a car, once a frame: only a one-handed gun stays in the hand, and none when both hands are full. What does not
    /// fit waits, and comes back by itself.
    pub(super) fn sit(&mut self, seated: bool, laden: bool, now: f64) {
        if self.sits != seated {
            self.sits = seated;
            self.drop_everything(now);
            self.shake = Shake::default();
        }
        let fits = |w: &Weapon| !laden && (!seated || w.one_handed());
        if let Some(held) = self.arms.held().map(|c| c.weapon).filter(|w| !fits(w)) {
            self.stowed = Some(held.id);
            self.arms.draw(None, now);
        } else if let Some(id) = self.stowed.filter(|id| self.arms.all().iter().all(|c| c.weapon.id != *id || fits(c.weapon))) {
            self.stowed = None;
            if self.arms.held().is_none() {
                self.arms.draw(Some(id), now);
            }
        }
    }
}

/// The player's gun in a seat. The keys that drive are core's.
pub fn player(
    p: &mut OneItem,
    ride: &Aboard,
    scene: &Scene<Entity>,
    clock: &Clock,
    keys: &Pressed,
    view: &View,
    help: aim::Help,
    out: &mut Out,
) {
    let (now, dt) = (clock.seconds, clock.dt);
    let playing = keys.focus == Focus::Game;
    let (held, fresh) = (|a: Action| playing && keys.is(a), |a: Action| playing && keys.now(a));
    let (id, at) = (p.id, p.body.at);
    let f = &mut *p.fight;

    let before = f.arms.held().map(|c| c.weapon.id);
    if fresh(Action::NextWeapon) {
        f.arms.step_among(1, now, Weapon::one_handed);
    } else if fresh(Action::LastWeapon) {
        f.arms.step_among(-1, now, Weapon::one_handed);
    } else if (fresh(Action::Aim) || fresh(Action::Fire)) && before.is_none() {
        f.arms.draw_gun_among(now, Weapon::one_handed);
    }
    let drew = f.arms.held().map(|c| c.weapon.id) != before;
    if drew {
        (f.raised, f.press_until) = (0.0, 0.0);
        out.sound("weapon_draw", at, 0.5);
    }
    let Some(gun) = f.arms.gun() else {
        f.raised = 0.0;
        return;
    };
    // There is not always a key for it in a car, so an empty gun is loaded by itself.
    if let Some(c) = f.arms.held_mut()
        && (fresh(Action::Reload) || c.rounds.loaded == 0)
        && c.rounds.reload(gun, now)
    {
        out.sound("reload_out", at, 0.6);
    }

    let aiming = held(Action::Aim);
    // The press that takes the gun out does not fire it as well.
    if fresh(Action::Fire) && !drew {
        f.press_until = now + 0.5;
    }
    if held(Action::Fire) {
        f.raise_until = now + 0.8;
    }
    // Looking where the arm cannot go, they take the gun in.
    let way = ride.seat.aim(view.forward.normalize_or(forward(ride.seat.yaw)));
    f.aim_at = way.map(|w| ride.seat.muzzle() + w * 30.0);
    let up = way.is_some() && (aiming || now < f.raise_until);
    f.raised = (f.raised + if up { dt / gun.raise.max(0.22) } else { -dt / 0.3 }).clamp(0.0, 1.0);
    let pressed = now < f.press_until;
    if way.is_some() && f.raised >= 0.5 && now >= f.arms.ready_at && (pressed || held(Action::Fire)) {
        f.trigger = Some(pressed);
    }
    if aiming && way.is_some() && help.pull > 0.0 {
        let chests = super::orders::targets(scene, &own(id, Some(ride.car), scene.people), view.eye, gun.range);
        let (yaw, pitch) = aim::pull(view.eye, view.forward, gun.range, help, &chests, dt);
        if yaw != 0.0 || pitch != 0.0 {
            out.turn.write(TurnView { yaw, pitch });
        }
    }
    f.show_gun(id, at, scene.people, now, out);
}

type Gunner = (Entity, &'static Body, &'static Combatant, Option<&'static Seated>, Option<&'static mut CarAim>);

/// Writes [`CarAim`] on everybody whose gun is out of the window.
pub fn show(mut commands: Commands, cars: Cars, mut folk: Query<Gunner, With<Person>>) {
    for (id, body, f, seated, old) in &mut folk {
        let aim = f.aim_at.filter(|_| f.raised > 0.1).zip(aboard(seated, body, &cars)).map(|(at, ride)| {
            let from = ride.seat.muzzle();
            CarAim { from, way: (at - from).normalize_or(forward(ride.seat.yaw)) }
        });
        match (old, aim) {
            (Some(mut old), Some(new)) => _ = old.set_if_neq(new),
            (None, Some(new)) => _ = commands.entity(id).try_insert(new),
            (Some(_), None) => _ = commands.entity(id).try_remove::<CarAim>(),
            (None, None) => {}
        }
    }
}
