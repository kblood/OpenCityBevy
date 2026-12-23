//! The player from their own eyes: no head in the way, the gun or the fists before the eye, and the whole body moved so that its eye
//! is where the camera is. Bobbing and bending then move the body in the picture, and never the picture.

use super::*;

/// The eye from the joint of the head, for a body of size 1.
pub(super) const EYE: Vec3 = Vec3::new(0.0, 0.165, 0.09);
/// The eye from the hips of somebody who sits in a car, for a body of size 1.
pub const EYE_IN_A_CAR: Vec3 = Vec3::new(0.0, 0.721, 0.013);
/// The usual middle of the wheel from the driver's eye. It stands higher than seen from outside, or the driver would not see their hands.
pub const WHEEL: Vec3 = Vec3::new(0.0, -0.31, 0.42);
/// How far the hands are from its middle, and how far its top leans away from the driver.
pub const RIM: f32 = 0.17;
pub const WHEEL_LEANS: f32 = 0.3;

/// The eye from the hips of whoever sits or stands and leans ahead so far, for a body of size 1 that keeps still: `Figure::sit` without
/// its breath. It is the eye of [`Figure::eye_from_the_seat`] before there is a figure to ask.
pub fn eye_over_the_hips(lean: f32) -> Vec3 {
    let leant = |share: f32, up: f32| Quat::from_rotation_x(share * lean) * Vec3::new(0.0, up, 0.0);
    leant(0.7, 0.10) + leant(0.85, 0.15) + leant(1.0, 0.315) + Quat::from_rotation_x(nods(lean)) * EYE
}

/// From whose eyes the picture is, and how much room there is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Own {
    /// The camera, in the world.
    pub eye: Vec3,
    /// On foot which way it looks: z ahead, y up, x to the left. In a seat how that is turned.
    pub look: Quat,
    /// How far it is to the next wall, for what is in the hands.
    pub room: f32,
    /// At the wheel of a car: its middle from the eye, in the frame of the seat, and how far it is turned to the left.
    pub wheel: Option<(Vec3, f32)>,
}

impl Seat {
    /// In a car, seen from the eye of whoever sits there: that is where `own` says, whatever their size.
    pub fn own_car(own: &Own, size: f32) -> Seat {
        let hands = own
            .wheel
            .map(|(middle, turned)| Wheel { middle, ..cabin::USUAL }.hands(Wheel::follows(turned)).map(|h| own.eye + own.look * h));
        Seat { hands, ..Seat::car(own.eye - own.look * (EYE_IN_A_CAR * size), own.look, None) }
    }
}

impl Figure {
    /// The eye in the world, as the body has it.
    pub fn eye(&self) -> Vec3 {
        self.bones[HEAD].transform_point3(EYE * self.frame.size)
    }

    /// The same from the hips of the seat, in its frame.
    pub fn eye_from_the_seat(&self) -> Vec3 {
        self.root.inverse().transform_point3(self.eye())
    }

    /// The body goes this way to have its eye in the camera. Not with a gun out of a car: that is held where the window is.
    pub(super) fn moved_to_the_eye(&self) -> Vec3 {
        self.own.filter(|_| !self.leans_out).map_or(Vec3::ZERO, |own| own.eye - self.eye())
    }

    /// Takes over what this frame says; the shape without a head is made once.
    pub(super) fn see(&mut self, n: &Now) {
        self.own = n.own.filter(|_| n.doing != Doing::Limp);
        self.leans_out = n.gun.is_some();
        let Some(own) = self.own else {
            (self.sights, self.room) = (0.0, f32::INFINITY);
            return;
        };
        if self.headless.is_none() {
            self.headless = Some(self.near.without(HEAD));
        }
        self.sights += (f32::from(u8::from(n.doing.aim().is_some())) - self.sights) * ease(16.0, n.dt);
        let room = own.room.min(2.0);
        // Away from a wall at once, and out again without haste.
        self.room = if room < self.room { room } else { self.room + (room - self.room) * ease(9.0, n.dt) };
    }

    /// Which way the body stands while its owner looks out of it: exactly along the look, or the gun would trail behind the eye.
    pub(super) fn own_heading(&self, n: &Now, load: Option<Load>) -> Option<f32> {
        let own = self.own.filter(|_| n.seat.is_none() && !matches!(load, Some(Load::Body { .. })))?;
        Some(heading(&own.look))
    }

    /// How far up they look, for the back and the arms, unless an act has its own way with both.
    pub(super) fn own_up(&self, n: &Now) -> Option<f32> {
        let own = self.own.filter(|_| n.seat.is_none())?;
        Some((own.look * Vec3::Z).y.clamp(-1.0, 1.0).asin())
    }

    pub(super) fn holds_before_the_eye(&self, n: &Now, load: Option<Load>) -> bool {
        self.own.is_some()
            && load.is_none()
            && self.things.is_empty()
            && self.rising.is_none()
            && matches!(n.doing, Doing::Move | Doing::Aim(_) | Doing::Fire(_) | Doing::Reload)
    }

    /// Both arms as their owner sees them, and how much of that there is; the rest is the arm of somebody who walks.
    /// `eye` and `shoulder` are in the person's frame, like the arms.
    pub(super) fn own_arms(&self, n: &Now, eye: Vec3, shoulder: [Vec3; 2], walk: f32, run: f32) -> [(Arm, f32); 2] {
        let s = self.frame.size;
        let view = Quat::from_rotation_x(-self.aim_up);
        let to = |v: Vec3| eye + view * (v * s);
        let step = self.gait.swing * walk;
        let ease_off = 1.0 - 0.85 * self.sights;
        let sway = Vec3::new(step * 0.012, -0.010 * step.abs() - 0.02 * self.gait.air, 0.0) * ease_off;
        // The fists of somebody who runs come up into the lower corners of the picture.
        let fist = |i: usize| {
            let (x, ahead) = (SIDE[i], -SIDE[i] * self.gait.swing);
            let goal = to(Vec3::new(0.21 * x, -0.23 + 0.05 * ahead, 0.34 + 0.09 * ahead));
            (self.arm(i, shoulder[i], goal, Vec3::new(0.7 * x, -1.0, -0.3), 0.0), run)
        };
        let Some((_, prop)) = &self.tool else { return [fist(0), fist(1)] };
        let palm = self.frame.palm * 0.62;
        let room = self.room / s;
        let long = prop.tip.z / s;
        if !prop.hold.gun() {
            let grip = Vec3::new(-0.17, -0.19, 0.38 + 0.03 * step) + sway;
            // Upright before a wall.
            let ahead = ((room - grip.z - 0.05) / long.max(0.05)).clamp(0.03, 0.6);
            let way = view * Vec3::new(0.10, 0.75, ahead).normalize();
            let mut right = self.arm(1, shoulder[1], to(grip) - view * Vec3::Z * palm, Vec3::new(-0.8, -1.0, -0.2), 0.0);
            if prop.hold == Hold::Small {
                return [fist(0), (right, 1.0)];
            }
            right.hand = pointing(way, right.lower * Vec3::Y);
            if prop.hold == Hold::Bar {
                return [fist(0), (right, 1.0)];
            }
            let mut left = self.arm(0, shoulder[0], to(grip) - way * 0.11 * s - view * Vec3::Z * palm, Vec3::new(0.6, -1.0, -0.2), 0.0);
            left.hand = pointing(way, left.lower * Vec3::Y);
            return [(left, 1.0), (right, 1.0)];
        }

        let two = prop.hold == Hold::Long;
        // The eye looks just over whatever is highest on the gun.
        let top = prop.shape.verts.iter().fold(0.0, |top, v| v.at.y.max(top)) / s + 0.012;
        let (ready, aimed) = if two {
            (Vec3::new(-0.13, -0.19, 0.30), Vec3::new(-0.045, -top, 0.29))
        } else {
            (Vec3::new(-0.12, -0.17, 0.41), Vec3::new(-0.035, -top, 0.37))
        };
        let loads = n.doing == Doing::Reload;
        let mut grip = if loads { Vec3::new(-0.09, -0.15, 0.37) } else { ready.lerp(aimed, self.sights) } + sway;
        let calm = 1.0 - self.sights;
        let mut up = if loads { 0.50 } else { (0.03 + 0.22 * run) * calm };
        let inward = if loads { 0.35 } else { (0.07 + 0.42 * run) * calm };
        let kick = self.recoil.x;
        grip.z -= kick * if two { 0.12 } else { 0.16 };
        up += kick * if two { 0.35 } else { 1.0 };
        // Before a wall the gun comes back to the body first, and then the barrel goes up.
        let miss = (grip.z + long + 0.05 - room).max(0.0);
        let back = miss.min(0.13);
        grip.z -= back;
        let over = (1.0 - (miss - back) / long.max(0.05)).clamp(0.08, 1.0).acos();
        grip += Vec3::new(-0.03, -0.03, 0.0) * over;
        up = (up + over).min(1.5);

        let turn = view * Quat::from_rotation_y(inward) * Quat::from_rotation_x(-up);
        let (ahead, over) = (turn * Vec3::Z, turn * Vec3::Y);
        let at = to(grip);
        let mut right = self.arm(1, shoulder[1], at - ahead * palm, Vec3::new(-0.75, -1.0, -0.1), 0.0);
        right.hand = gun_hand(ahead, over);
        let left = if loads {
            // The other hand brings the rounds up from below.
            let brings = over * (0.10 + 0.10 * (self.t * 7.0).sin().abs()) * s;
            self.arm(0, shoulder[0], at - brings - ahead * 0.02, Vec3::new(0.8, -1.0, -0.2), -0.6)
        } else if two {
            self.arm(0, shoulder[0], at + turn * prop.support - over * 0.035 - ahead * 0.055, Vec3::new(0.35, -1.0, 0.0), -0.9)
        } else {
            self.arm(0, shoulder[0], at + turn * Vec3::X * 0.055 - over * 0.045 - ahead * 0.045, Vec3::new(0.75, -1.0, -0.1), -0.3)
        };
        [(left, 1.0), (right, 1.0)]
    }
}
