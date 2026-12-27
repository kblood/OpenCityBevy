//! What the workshop fitted that burns and shines while one drives: the boost, its flames and its gauge, and the light under the car.

use crate::core::{self, Between};
use bevy::prelude::*;
use oc_contract::*;
use oc_hideouts::wants as hideouts;
use oc_hud::wants::BoostGauge;
use oc_sky::wants::Light;
use oc_workshop::{
    shape::mouths,
    wants::{Trying, Tuned},
};

/// It fills itself in so many times the seconds it burns.
const FILLS: f32 = 9.0;
/// Once empty it starts again from here.
const STARTS: f32 = 0.2;
/// Seconds between two flames, and between two hisses.
const FLAME: f32 = 0.05;
const HISS: f32 = 0.45;
/// Cars farther away light no road, and only so many of the nearest do: the shader has few lamps.
const GLOWS: f32 = 60.0;
const MOST: usize = 3;
/// How far their light reaches.
const REACH: f32 = 3.6;

pub struct BoostJoin;
impl Plugin for BoostJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, burn.before(core::move_all).in_set(Between::Drive)).add_systems(Update, (gauge, glow).in_set(Phase::Show));
    }
}

/// The bottle in a car, from the first time its player steps on it.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Boost {
    /// 0 to 1.
    pub left: f32,
    /// Times the engine's force now.
    pub force: f32,
    /// It was burnt empty and waits until some is back.
    spent: bool,
    flame: f32,
    hiss: f32,
}
impl Default for Boost {
    fn default() -> Boost {
        Boost { left: 1.0, force: 1.0, spent: false, flame: 0.0, hiss: 0.0 }
    }
}
impl Boost {
    /// `lasts` and `force` as the workshop has them, and whether the player wants it.
    fn step(&mut self, (lasts, force): (f32, f32), wants: bool, dt: f32) {
        self.spent &= self.left < STARTS;
        let on = wants && !self.spent && self.left > 0.0;
        self.force = if on { force } else { 1.0 };
        let change = if on { -1.0 } else { 1.0 / FILLS } * dt / lasts;
        self.left = (self.left + change).clamp(0.0, 1.0);
        self.spent |= self.left <= 0.0;
    }
}

fn burn(
    mut commands: Commands,
    (clock, pressed): (Res<Clock>, Res<Pressed>),
    player: Query<&Seated, (With<Player>, Without<Dead>)>,
    mut cars: Query<(Entity, &Body, &Vehicle, &Pedals, &Tuned, Option<&mut Boost>)>,
    (mut effects, mut sounds): (MessageWriter<Effect>, MessageWriter<PlaySound>),
) {
    let driven = player.single().ok().filter(|s| s.seat == 0).map(|s| s.car);
    for (car, body, vehicle, pedals, tuned, boost) in &mut cars {
        let Some(kind) = tuned.0.boost() else {
            if boost.is_some() {
                commands.entity(car).try_remove::<Boost>();
            }
            continue;
        };
        let Some(mut boost) = boost else {
            if driven == Some(car) {
                commands.entity(car).try_insert(Boost::default());
            }
            continue;
        };
        let wants =
            driven == Some(car) && pressed.focus == Focus::Game && pressed.is(Action::Run) && pedals.drive > 0.1 && vehicle.shape > 0.0;
        if !wants && boost.left >= 1.0 && boost.force == 1.0 {
            continue;
        }
        boost.step(kind, wants, clock.dt);
        if boost.force == 1.0 {
            (boost.flame, boost.hiss) = (0.0, 0.0);
            continue;
        }
        let turn = Quat::from_rotation_y(body.yaw);
        boost.flame -= clock.dt;
        if boost.flame <= 0.0 {
            boost.flame = FLAME;
            for mouth in mouths(body.half, &tuned.0) {
                let at = body.at + turn * mouth;
                effects.write(Effect { kind: Fx::Flame, at, way: body.velocity * 0.85 - turn * Vec3::Z * 3.0, size: 0.16 });
            }
        }
        boost.hiss -= clock.dt;
        if boost.hiss <= 0.0 {
            boost.hiss = HISS;
            sounds.write(PlaySound { name: "spray".into(), at: Some(body.at), volume: 1.0, pitch: 0.55 });
        }
    }
}

/// In steps, so that the HUD draws it seldom.
fn gauge(player: Query<&Seated, With<Player>>, cars: Query<&Boost>, mut shown: ResMut<BoostGauge>) {
    let boost = player.single().ok().filter(|s| s.seat == 0).and_then(|s| cars.get(s.car).ok());
    shown.set_if_neq(BoostGauge(boost.map(|b| (b.left * 50.0).ceil() / 50.0)));
}

type Lit = (&'static Body, &'static Vehicle, Option<&'static Tuned>, Option<&'static Trying>);

/// By night the light under the nearest cars that have one is on the road. It stands at the front of the list of lamps: the end belongs to
/// the city's.
fn glow(
    (view, light): (Res<View>, Res<Light>),
    cars: Query<Lit, Or<(With<Tuned>, With<Trying>)>>,
    mut all: ResMut<hideouts::Lamps>,
    mut put: Local<Vec<hideouts::Lamp>>,
) {
    let mut near: Vec<(f32, hideouts::Lamp)> = Vec::new();
    if light.look.night > 0.2 {
        for (body, vehicle, tuned, trying) in &cars {
            let Some(colour) = trying.map(|t| &t.tune).or(tuned.map(|t| &t.0)).and_then(|t| t.glow_colour()) else { continue };
            let far = body.at.distance(view.eye);
            if far < GLOWS && vehicle.shape > 0.0 && (vehicle.lights || vehicle.seats[0].is_some()) {
                near.push((far, hideouts::Lamp { at: body.at + Vec3::Y * 0.12, reach: REACH, colour }));
            }
        }
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        near.truncate(MOST);
    }
    if near.is_empty() && put.is_empty() {
        return;
    }
    let ours = std::mem::take(&mut *put);
    all.0.retain(|l| !ours.contains(l));
    put.extend(near.into_iter().map(|n| n.1));
    all.0.splice(..0, put.iter().copied());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_burns_empty_waits_and_fills_itself() {
        let mut b = Boost::default();
        let kind = (2.0, 1.6);
        let run = |b: &mut Boost, wants: bool, seconds: f32| (0..(seconds * 60.0) as usize).for_each(|_| b.step(kind, wants, 1.0 / 60.0));
        run(&mut b, true, 1.0);
        assert!((b.left - 0.5).abs() < 0.02 && b.force == 1.6, "{b:?}");
        run(&mut b, true, 1.2);
        assert_eq!(b.force, 1.0, "nothing is left");
        assert!(b.left < STARTS);
        // Whoever keeps the key down gets it in gulps and not in a stutter.
        run(&mut b, true, 1.0);
        assert_eq!(b.force, 1.0);
        run(&mut b, false, 2.0 * FILLS);
        assert_eq!(b.left, 1.0);
    }
}
