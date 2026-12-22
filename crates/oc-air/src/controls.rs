//! From keys and pad to sticks. Keys are pressed or not, so they move the sticks with a little time.

use crate::flight::{Controls, Craft};
use crate::spec::Spec;
use glam::Vec2;

/// What the player holds, whatever the device. All from -1 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Resource))]
pub struct Sticks {
    /// x to the right, y away from the player: WASD or the left stick.
    pub main: Vec2,
    /// 1 to the right: Q and E, or the shoulder buttons.
    pub turn: f32,
    /// 1 is up or more power: Space and Shift, or the triggers.
    pub power: f32,
    /// The main stick is a real one: no ramp.
    pub fine: bool,
}

/// Remembers the sticks between the frames.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hands {
    now: Controls,
    /// How long the stick has been pulled to its end.
    pulled: f32,
    /// W was the throttle on the ground, and stays it until it is let go.
    rolling: bool,
}

impl Hands {
    pub fn steer(&mut self, s: Sticks, craft: &Craft, spec: &Spec, dt: f32) -> Controls {
        let mut want = Controls { nose: s.main.y, bank: -s.main.x, yaw: -s.turn, lift: s.power };
        if !spec.is_heli() {
            let fast = craft.speed() > craft.stall_speed(spec) * 0.7;
            if craft.touching {
                // On the ground it drives like a car: W goes, S stops, and pulls once it is fast enough.
                self.rolling = s.main.y > 0.1;
                if self.rolling || s.main.y < -0.1 && !fast {
                    (want.lift, want.nose) = (s.main.y, 0.0);
                }
                want.nose = want.nose.max(-0.45);
            } else if self.rolling {
                if s.main.y > 0.1 {
                    want.nose = 0.0;
                } else {
                    self.rolling = false;
                }
            }
            // Only who really holds on to the stick at some speed gets all of it.
            let brisk = craft.speed() > craft.stall_speed(spec) * 1.3;
            self.pulled = if want.nose < -0.9 && brisk { self.pulled + dt } else { 0.0 };
            if !s.fine && self.pulled < 1.6 {
                want.nose = want.nose.max(-0.8);
            }
            // A key is all or nothing, so it neither stands the machine on its tail nor drags it below its slowest speed.
            if !s.fine && !craft.touching && want.nose < 0.0 && !(brisk && spec.id == "swift_stunt") {
                let steep = -craft.attitude().0;
                let speed = (craft.speed() / craft.stall_speed(spec) - 1.0) / 0.35;
                want.nose *= speed.clamp(0.35, 1.0) * ((0.42 - steep) / 0.2).clamp(-1.0, 1.0);
            }
        }
        let rate = if s.fine { 14.0 } else { 5.0 };
        let near = |now: &mut f32, to: f32, rate: f32| *now += (to - *now).clamp(-rate * dt, rate * dt);
        near(&mut self.now.nose, want.nose, rate);
        near(&mut self.now.bank, want.bank, rate);
        near(&mut self.now.yaw, want.yaw, rate);
        near(&mut self.now.lift, want.lift, rate * 1.4);
        self.now
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{STEP, land::Land};
    use glam::Vec3;
    use oc_city::collide::World;

    /// S held down for ever climbs as well as it can, and never ends on the tail.
    #[test]
    fn a_held_key_does_not_stand_a_plane_on_its_tail() {
        let world = World::default();
        let land = Land { solids: &world, wind: Vec2::ZERO };
        for id in ["plover_plane", "drift_ultralight", "courier_twin", "pelican_seaplane"] {
            let spec = Spec::built_in(id);
            let mut c = Craft::flying(&spec, Vec3::Y * 60.0, 0.0, spec.cruise);
            c.lever = 1.0;
            let mut hands = Hands::default();
            for _ in 0..(20.0 / STEP) as usize {
                let s = Sticks { main: Vec2::new(0.0, -1.0), ..Default::default() };
                let controls = hands.steer(s, &c, &spec, STEP);
                c.step(&spec, controls, &land, STEP);
                assert!(c.attitude().0 > -0.75 && c.speed() > spec.stall() * 0.7, "{id}: {:?} {c:?}", c.attitude());
            }
            assert!(c.at.y > 65.0, "{id}: {c:?}");
        }
    }

    /// Somebody who has never flown: W until it is fast, then S for a moment, then nothing.
    #[test]
    fn keys_alone_take_a_plane_off() {
        let world = World::default();
        let land = Land { solids: &world, wind: Vec2::ZERO };
        for id in ["plover_plane", "drift_ultralight", "courier_twin"] {
            let spec = Spec::built_in(id);
            let mut c = Craft { engine: true, ..Craft::new(Vec3::ZERO, 0.0) };
            let mut hands = Hands::default();
            let mut highest = 0.0f32;
            for i in 0..(30.0 / STEP) as usize {
                let t = i as f32 * STEP;
                let y = if c.touching && c.speed() < spec.stall() * 1.15 && t < 15.0 {
                    1.0
                } else if c.at.y < 15.0 {
                    -1.0
                } else {
                    0.0
                };
                let s = Sticks { main: Vec2::new(0.0, y), ..Default::default() };
                let controls = hands.steer(s, &c, &spec, STEP);
                let hits = c.step(&spec, controls, &land, STEP);
                assert!(hits.is_empty(), "{id} at {t:.1}: {hits:?} {c:?}");
                highest = highest.max(c.at.y);
            }
            assert!(highest > 15.0 && !c.touching, "{id}: {highest} {c:?}");
        }
    }
}
