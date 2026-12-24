//! How somebody sits in a car: upright where there is room, and otherwise first with the back of the seat further down, then lower,
//! and at last with the head bowed. Nobody is made smaller, no head goes through a roof, and the hands of a driver are on the wheel.

use super::*;

/// A steering wheel, from the hips and in the frame of the seat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    pub middle: Vec3,
    /// How far the hands are from its middle.
    pub rim: f32,
    /// How far its top leans away from the driver; 0 is upright.
    pub leans: f32,
    /// Where the hands are on it, from its top to both sides.
    pub hold: f32,
}

/// The wheel of most cars. Its column gives way to short arms.
pub(super) const USUAL: Wheel = Wheel { middle: Vec3::new(0.0, 0.29, 0.40), rim: RIM, leans: WHEEL_LEANS, hold: 1.15 };
/// How far a wheel is turned at full lock, radians.
pub const LOCK: f32 = 1.2;

impl Wheel {
    /// Where the left and the right hand are while it is turned so far to the left.
    pub fn hands(&self, turned: f32) -> [Vec3; 2] {
        let up = Quat::from_rotation_x(self.leans) * Vec3::Y;
        SIDE.map(|side| {
            let a = side * self.hold + turned;
            self.middle + (Vec3::X * a.sin() + up * a.cos()) * self.rim
        })
    }

    /// How far the hands go along with a wheel that is turned so far: at first all the way, and then it runs through them. So no arm
    /// lies across the dials or before the road for whoever sits there.
    pub fn follows(turned: f32) -> f32 {
        const MOST: f32 = 0.50;
        MOST * (turned / MOST).tanh()
    }

    /// Which way the rim goes in the left and the right hand, towards the thumb.
    pub fn along(&self, turned: f32) -> [Vec3; 2] {
        let up = Quat::from_rotation_x(self.leans) * Vec3::Y;
        SIDE.map(|side| {
            let a = side * self.hold + turned;
            (up * a.sin() - Vec3::X * a.cos()) * side
        })
    }
}

/// The room round a seat in a car, from the hips it was made for and in its frame. On whoever sits there; **core** writes it.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Component))]
pub struct Cabin {
    /// How high the roof is, from [`Cabin::AHEAD`] of the hips backwards, each a [`Cabin::STEP`] further.
    pub roof: [f32; Cabin::ROWS],
    /// The height of the floor, below 0.
    pub floor: f32,
    /// The wheel that the car has in its own shape: it is where it is, and the driver moves up to it.
    pub wheel: Option<Wheel>,
    /// How far the back of the seat goes down, radians.
    pub back: f32,
}

impl Cabin {
    pub const ROWS: usize = 10;
    pub const AHEAD: f32 = 0.3;
    pub const STEP: f32 = 0.1;
    /// The roof where there is none.
    pub const SKY: f32 = 3.0;

    /// The height of the roof so far ahead of the hips.
    fn over(&self, z: f32) -> f32 {
        let at = ((Cabin::AHEAD - z) / Cabin::STEP).clamp(0.0, Cabin::ROWS as f32 - 1.001);
        let (a, b) = (self.roof[at as usize], self.roof[at as usize + 1]);
        a + (b - a) * at.fract()
    }
}

/// How somebody fits in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Fit {
    lean: f32,
    /// Below the usual place, and ahead of it.
    sinks: f32,
    ahead: f32,
    bows: f32,
}

const UPRIGHT: f32 = 0.16;
/// So far most like to lean back before they sit lower.
const EASY: f32 = 0.36;
/// Between the highest hair and the roof.
const AIR: f32 = 0.015;

impl Fit {
    fn back(lean: f32, sinks: f32, bows: f32) -> Fit {
        Fit { lean: -lean, sinks, ahead: 0.0, bows }
    }

    /// Every way to sit in there, the best first.
    fn ways(cabin: &Cabin) -> Vec<Fit> {
        let most = cabin.back.max(EASY);
        // With all of the body over the floor, and at the very lowest.
        let low = (-cabin.floor - 0.10).clamp(0.0, 0.30);
        let deep = (-cabin.floor - 0.03).clamp(low, 0.30);
        let steps = |from: i32, to: i32| (from..=to).map(|i| i as f32);
        let bowed = |n: f32, sinks: f32| [most, EASY, UPRIGHT, -0.05, -0.25].map(|lean| Fit::back(lean, sinks, 0.1 * n));
        let mut all: Vec<Fit> = steps(0, 4).map(|i| Fit::back(UPRIGHT + 0.05 * i, 0.0, 0.0)).collect();
        all.extend(steps(1, 6).map(|k| Fit::back(EASY, low * k / 6.0, 0.0)));
        all.extend(steps(1, 5).map(|i| Fit::back((EASY + 0.05 * i).min(most), low, 0.0)));
        all.extend(steps(1, 2).flat_map(|n| bowed(n, low)));
        all.extend(steps(1, 3).map(|k| Fit::back(most, low + (deep - low) * k / 3.0, 0.0)));
        all.extend(steps(1, 7).flat_map(|n| bowed(n, deep)));
        all
    }
}

impl Seat {
    /// With the floor so far under the hips: in a low car the legs lie ahead.
    fn over_floor(self, under: f32) -> Seat {
        const HIGH: f32 = 0.32;
        let down = (under - 0.02).clamp(0.02, HIGH);
        let far = 0.61 + 0.12 * (1.0 - down / HIGH);
        let ahead = (far * far - down * down).sqrt();
        Seat { feet: SIDE.map(|s| self.hips + self.turn * Vec3::new(s * 0.12, -down, ahead)), ..self }
    }
}

impl Figure {
    /// In a car with this much room; `hips` is the usual place on the seat. `turned` is how far the wheel is turned to the left, for
    /// the driver. Whoever sees it from their `own` eye has that where the camera is, and the wheel where they see it.
    pub fn in_cabin(&mut self, hips: Vec3, turn: Quat, turned: Option<f32>, cabin: &Cabin, own: Option<&Own>) -> Seat {
        if let Some(own) = own {
            let seat = Seat::own_car(own, self.frame.size);
            return seat.over_floor((turn.inverse() * (seat.hips - hips)).y - cabin.floor);
        }
        let wheel = cabin.wheel.filter(|_| turned.is_some());
        let key = (*cabin, turned.is_some());
        let fit = match self.fits {
            Some((old, fit)) if old == key => fit,
            _ => self.fit(cabin, turned.is_some()),
        };
        self.fits = Some((key, fit));
        let off = Vec3::new(0.0, -fit.sinks, fit.ahead);
        let hands = turned.map(|turned| {
            let hands = match wheel {
                // Held at its sides, where no hand goes over the top, and the lower one stays over the thigh.
                Some(wheel) => wheel.hands(if wheel.hold > 1.5 { 0.4 } else { 1.0 } * turned),
                None => {
                    let (chest, leant) = self.leant(fit.lean);
                    let chest = off + chest + leant * self.frame.joint[ARM[0]].with_x(0.0);
                    // At full lock one hand is that much further away.
                    let most = (self.arm_length().powi(2) - 2.0 * RIM * RIM).sqrt() - 0.04;
                    Wheel { middle: chest + (USUAL.middle - chest).clamp_length_max(most), ..USUAL }.hands(turned)
                }
            };
            hands.map(|h| hips + turn * h)
        });
        let seat = Seat { perch: Perch::Sit, hips: hips + turn * off, turn, hands, feet: [hips; 2], lean: fit.lean, bows: fit.bows };
        seat.over_floor(-cabin.floor - fit.sinks)
    }

    /// The middle of the head of somebody in a car, from the usual place of the hips on the seat and in its frame: as they lean back
    /// there and sit lower under a low roof.
    pub fn head_over_the_seat(&self) -> Vec3 {
        let off = self.fits.as_ref().map_or(Vec3::ZERO, |(_, fit)| Vec3::new(0.0, -fit.sinks, fit.ahead));
        off + self.root.inverse().transform_point3(self.bones[HEAD].transform_point3(Vec3::new(0.0, 0.16, 0.01) * self.frame.size))
    }

    /// From the shoulder to the middle of the fist, not quite straight.
    fn arm_length(&self) -> f32 {
        0.985 * (self.frame.upper + self.frame.fore + 0.62 * self.frame.palm)
    }

    /// Where the chest is from the hips and how it is turned, as in [`Figure::sit`].
    fn leant(&self, lean: f32) -> (Vec3, Quat) {
        let bone = |share: f32, joint: usize| Quat::from_rotation_x(share * lean) * self.frame.joint[joint];
        (bone(0.7, SPINE) + bone(0.85, CHEST), Quat::from_rotation_x(lean))
    }

    fn fit(&self, cabin: &Cabin, drives: bool) -> Fit {
        let f = &self.frame;
        if let Some(wheel) = cabin.wheel.filter(|_| drives) {
            // Up to the wheel, which stays where it is.
            let hands = wheel.hands(0.0);
            let up = |i: f32| Fit { ahead: 0.03 * i, ..Fit::back(UPRIGHT - 0.05 * i, 0.0, 0.0) };
            let reaches = |fit: &Fit| {
                let (chest, turn) = self.leant(fit.lean);
                let far = |i: usize| (chest + turn * f.joint[ARM[i]] + Vec3::Z * fit.ahead).distance(hands[i]);
                far(0).max(far(1)) < self.arm_length() - 0.02
            };
            return (0..10).map(|i| up(i as f32)).find(reaches).unwrap_or(up(10.0));
        }
        // Everything on the head, from its joint: hair and hat too.
        let on_head = |v: &&crate::sculpt::Vert| {
            let bone = if v.skin.w < 0.5 { v.skin.a } else { v.skin.b };
            usize::from(bone) == HEAD && v.at.y > f.rest[HEAD].y + 0.1 * f.size
        };
        let head: Vec<Vec3> = self.near.verts.iter().filter(on_head).map(|v| Vec3::from(v.at) - f.rest[HEAD]).collect();
        let room = |fit: &Fit| {
            let (chest, turn) = self.leant(fit.lean);
            let joint = chest + turn * f.joint[HEAD] - Vec3::Y * fit.sinks;
            let nod = Quat::from_rotation_x(nods(fit.lean) + fit.bows);
            let gap = |v: &Vec3| {
                let at = joint + nod * *v;
                cabin.over(at.z) - at.y
            };
            head.iter().map(gap).fold(f32::MAX, f32::min)
        };
        let ways = Fit::ways(cabin);
        let best = || ways.iter().copied().max_by(|a, b| room(a).total_cmp(&room(b)));
        ways.iter().copied().find(|way| room(way) >= AIR).or_else(best).unwrap_or(ways[0])
    }
}
