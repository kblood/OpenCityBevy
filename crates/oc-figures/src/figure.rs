//! One person on the screen: legs from the gait, arms and back from the act, all blended, or a limp body.
//!
//! Every frame gives a [`Now`]; the figure keeps what lasts longer than a frame. It only looks at the world and never changes it.

use crate::{
    acts::{self, Clip, Doing, Key, poses},
    body, eyes,
    gait::{Gait, Ground},
    limp::{Bumper, Limp},
    looks::{Diver, Looks},
    pastime::{self, HELD, LIPS, Meal, On, PLATE, TABLE, TASTED, Thing},
    props::{Hold, Prop, duffel_shape, parcel, prop, unknown},
    rig::*,
    sculpt::{Batch, Shape},
    swim::{Afloat, Swim, Way},
};

use glam::{Affine3A, Mat3, Quat, Vec2, Vec3, Vec3Swizzles};
use oc_city::collide::World;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

mod cabin;
mod grip;
mod own;
/// On somebody who lies there and is lifted onto something: the picture goes from how they lie to flat on their back with the hips at
/// `hips`, `share` of the way. `turn` takes somebody who stands to how they lie then. **Anyone** writes it as often as it changes.
/// Kept here, not in `wants`, so the figure builds without the game feature; `wants` re-exports it.
#[cfg_attr(feature = "game", derive(bevy::ecs::component::Component))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lifted {
    pub hips: Vec3,
    pub turn: Quat,
    pub share: f32,
}

pub use cabin::{Cabin, LOCK, Wheel};

pub use grip::ROD;
pub use own::{EYE_IN_A_CAR, Own, RIM, WHEEL, WHEEL_LEANS, eye_over_the_hips};

/// How somebody is on their seat. The names are those of the boat files.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Perch {
    #[default]
    Sit,
    /// Knees apart round a saddle; leans into turns.
    Astride,
    Stand,
    /// Sits and pulls: the back goes with the hands.
    Row,
}

/// How high the hips are on a bench, for a body of size 1.
const BENCH: f32 = 0.50;

/// Where somebody sits, in the world.
#[derive(Clone, Copy, Debug)]
pub struct Seat {
    pub perch: Perch,
    pub hips: Vec3,
    pub turn: Quat,
    /// What the left and the right hand hold, or nothing: then they lie on the thighs.
    pub hands: Option<[Vec3; 2]>,
    /// Under the ankles.
    pub feet: [Vec3; 2],
    /// How far the back leans forward.
    pub lean: f32,
    /// How far the head is bowed.
    pub bows: f32,
}

/// How far somebody who sits bows their head by themselves.
fn nods(lean: f32) -> f32 {
    0.03 + 0.25 * lean.max(0.0)
}

impl Seat {
    /// In a car. `steer` is 1 for the wheel fully to the left, for the driver.
    pub fn car(hips: Vec3, turn: Quat, steer: Option<f32>) -> Seat {
        let to = |v: Vec3| hips + turn * v;
        let hands = steer.map(|steer| cabin::USUAL.hands(steer * LOCK).map(to));
        Seat { perch: Perch::Sit, hips, turn, hands, feet: SIDE.map(|s| to(Vec3::new(s * 0.12, -0.32, 0.52))), lean: -0.16, bows: 0.0 }
    }

    /// On a bench or a chair, with the feet on the ground at `at`.
    pub fn bench(at: Vec3, yaw: f32, size: f32) -> Seat {
        let turn = Quat::from_rotation_y(yaw);
        let to = |v: Vec3| at + turn * v * size;
        let feet = SIDE.map(|s| to(Vec3::new(s * 0.12, 0.0, 0.40)));
        Seat { perch: Perch::Sit, hips: to(Vec3::Y * BENCH), turn, hands: None, feet, lean: 0.02, bows: 0.0 }
    }

    /// Where the hips of this body are, and how it is turned. Those who stand stay upright while the boat rolls under them.
    pub fn root(&self, size: f32) -> Affine3A {
        if self.perch != Perch::Stand {
            return Affine3A::from_rotation_translation(self.turn, self.hips);
        }
        let up = (self.turn * Vec3::Y).lerp(Vec3::Y, 0.75).normalize_or(Vec3::Y);
        let hips = (self.feet[0] + self.feet[1]) / 2.0 + up * 0.895 * size;
        Affine3A::from_rotation_translation(facing(up, self.turn * Vec3::Z), hips)
    }
}

/// A box in both arms: its size from left to right, up and ahead, and its colour. **Core** puts it on whoever has the hideouts'
/// `Carries` with goods, as `Carries::default()`: that is the box they put down.
#[cfg_attr(feature = "game", derive(bevy::prelude::Component))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Carries {
    pub size: Vec3,
    /// `0xrrggbb`
    pub colour: u32,
}
/// Beside [`Carries`]: what is carried in both arms is a duffel bag, a rounded body with two ends and straps, and not a box.
#[cfg_attr(feature = "game", derive(bevy::prelude::Component))]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Duffel;
impl Default for Carries {
    fn default() -> Carries {
        Carries { size: Vec3::new(0.7, 0.6, 0.6), colour: 0xb58a4f }
    }
}

/// Where the hands are on a box, from its middle: over it, and near the body, for the elbows to go round the corners.
fn box_grip(size: Vec3) -> Vec3 {
    Vec3::new(0.0, 0.1 * size.y, (0.15 - size.z / 2.0).min(0.0))
}

/// Both hands on something that somebody else draws: a fishing rod, a ball, a golf club, the stick of a machine.
#[cfg_attr(feature = "game", derive(bevy::prelude::Component))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Holds {
    /// Where the left and the right palm are, from the feet: to the left, up and ahead, in metres.
    pub hands: [Vec3; 2],
    /// Closed round it, or flat against its sides.
    pub fists: bool,
    /// Bent over it, as with a golf club.
    pub bent: bool,
}

/// Whether there are hands for a load meanwhile. It comes before any pastime.
pub fn bears(doing: Doing) -> bool {
    doing.free() || matches!(doing, Doing::Talk | Doing::Flinch)
}

/// What both hands are full of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Load {
    Box(Carries),
    /// The same in both arms, but a duffel bag: see [`crate::wants::Duffel`].
    Bag(Carries),
    /// Somebody limp who is pulled along: their middle, and their hands as [`Limp::hands`] gives them.
    Body {
        middle: Vec3,
        hands: [Vec3; 2],
    },
    Thing(Holds),
}

/// What the world says about a person right now.
#[derive(Clone, Copy)]
pub struct Now<'a> {
    pub at: Vec3,
    pub yaw: f32,
    pub velocity: Vec3,
    pub doing: Doing,
    /// Weapon id, empty for bare hands.
    pub wields: &'a str,
    pub crouch: bool,
    /// Looking out of cover to the left (1) or the right (-1).
    pub lean: f32,
    pub seat: Option<Seat>,
    /// A gun held out of a car: where it is and the way it points, in the world.
    pub gun: Option<(Vec3, Vec3)>,
    pub water: Option<Afloat>,
    pub load: Option<Load>,
    /// For the limp: the hands that pull them, [`Figure::grips`] of whoever does it.
    pub pulled: Option<[Vec3; 2]>,
    /// The feet of the person a blow is for.
    pub target: Option<Vec3>,
    /// The picture is from their own eyes.
    pub own: Option<Own>,
    pub dt: f32,
    pub solids: &'a World,
    /// Cars near a limp body.
    pub cars: &'a [Bumper],
}

/// A value on a damped spring.
#[derive(Clone, Copy, Debug, Default)]
struct Spring {
    x: f32,
    v: f32,
}
impl Spring {
    fn step(&mut self, hertz: f32, damping: f32, dt: f32) {
        let w = TAU * hertz;
        let steps = (dt * 90.0).ceil().max(1.0);
        let dt = dt / steps;
        for _ in 0..steps as usize {
            self.v += (-self.x * w * w - 2.0 * damping * w * self.v) * dt;
            self.x += self.v * dt;
        }
    }
}

/// What carries a person. From one to another the legs go over with the rest of the body.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Place {
    #[default]
    Ground,
    Seat,
    Water,
    /// Out of the water, over an edge.
    Edge,
}

/// How the last pose goes over into the present one.
#[derive(Clone, Copy)]
struct Fade {
    from: Pose,
    /// The legs too: after sitting and lying. Otherwise the feet stay where they stand.
    legs: bool,
    t: f32,
    seconds: f32,
    /// How far the hips have to go, when that is a way: up into a saddle, or down from a seat. Then it is climbed.
    way: f32,
}
/// From so far off, in metres, somebody is seen to climb into a seat or out of it, and so fast.
const CLIMBS: [f32; 2] = [0.7, 4.5];
const CLIMB: f32 = 1.35;
/// Down one feels for the ground.
const DOWN: f32 = 1.05;
impl Fade {
    /// On the way to `to`: up first and then over, or out first and then down, with a leg going before the other.
    fn climbed(&self, to: &Pose) -> Pose {
        let part = (self.t / self.seconds).clamp(0.0, 1.0);
        let mut pose = self.from.mix(to, smooth(part));
        let rises = to.hips.y > self.from.hips.y;
        let (up, over) = if rises { (part * 1.5, (part - 0.15) / 0.85) } else { ((part - 0.3) / 0.7, part * 1.4) };
        pose.hips = self.from.hips.lerp(to.hips, smooth(over));
        pose.hips.y = self.from.hips.y + (to.hips.y - self.from.hips.y) * smooth(up);
        pose
    }
    fn treads(&self, pose: &mut Pose) {
        let part = (self.t / self.seconds).clamp(0.0, 1.0);
        let step = (PI * part).sin() * (TAU * part * (self.way / 0.9).round().max(1.0)).sin();
        for (leg, step) in LEG.into_iter().zip([step, -step]) {
            pose.turn[leg] *= Quat::from_rotation_x(-0.45 * step);
            pose.turn[leg + 1] *= Quat::from_rotation_x(0.7 * step.max(0.0));
        }
    }
}

/// Feet that a motion left away from where they stand, such as in a kick that was cut short, on their way back.
#[derive(Clone, Copy)]
struct Stray {
    /// In the world, from where the ankles belong; the turn is the foot's own.
    by: [Vec3; 2],
    turn: [Quat; 2],
    t: f32,
}
const STRAY_SECONDS: f32 = 0.24;

pub struct Figure {
    pub looks: Looks,
    pub frame: Frame,
    near: Shape,
    far: Shape,
    pub gait: Gait,
    swim: Swim,
    pub pose: Pose,
    root: Affine3A,
    pub bones: [Affine3A; BONES],
    doing: Doing,
    clip: &'static str,
    t: f32,
    fade: Option<Fade>,
    stray: Option<Stray>,
    pub limp: Option<Limp>,
    /// Others lift them.
    pub lifted: Option<Lifted>,
    /// Getting up: the clip, and how far the lying body was from where the person is.
    rising: Option<&'static str>,
    shift: Vec3,
    twist: f32,
    /// Thrown back by a hit: forward and to the left.
    flinch: [Spring; 2],
    recoil: Spring,
    /// How high the aim points; it follows the wanted one quickly but never leaps.
    aim_up: f32,
    /// The same for a gun out of a car, in the frame of the seat; and the hand that has the thing in it.
    aim_way: Vec3,
    armed: usize,
    crouch: f32,
    lean: f32,
    /// How they sit in the car they are in: worked out once.
    fits: Option<((Cabin, bool), cabin::Fit)>,
    lean_ahead: f32,
    lean_side: f32,
    last_yaw: f32,
    last_speed: f32,
    place: Place,
    /// A push that waits for the body to go limp.
    blow: Option<(Vec3, Vec3)>,
    grip: [f32; 2],
    tool: Option<(String, Prop)>,
    parcel: Option<(Carries, Shape)>,
    /// What the hands are at, and the things of it.
    busy: Doing,
    things: Vec<Thing>,
    /// Which way somebody looks who does not look where `Now::yaw` says: they pull a body, or have just let go of one.
    faces: Option<f32>,
    /// How far their hands are on the way down to the body, 0 to 1, and up with it, 1 to 2. It begins once they look at it.
    takes: f32,
    shown: bool,
    life: f32,
    floor: f32,
    /// A diver's tank and mask, over water and under it.
    gear: Option<[Shape; 2]>,
    wears: Diver,
    /// The picture is from their own eyes: how, and the near shape for it.
    own: Option<Own>,
    headless: Option<Shape>,
    /// What the hands of a seat are closed round when it is no steering wheel, in the world and to the thumb's end. Whoever puts them
    /// there says it; it counts from their own eyes only.
    pub rods: Option<[Vec3; 2]>,
    fists: Option<grip::Fists>,
    /// 0 with the gun at ease, 1 with the eye behind it; and the room it has.
    sights: f32,
    room: f32,
    leans_out: bool,
    /// The place they look at, and how long it waits before the head turns to it (counts down to 0).
    glance: Option<(Vec3, f32)>,
    /// How far the head has turned towards it so far, in radians from straight ahead.
    glance_yaw: f32,
}

/// The names of the blows, in the order the fists and the tools know them.
const PUNCHES: [&str; 7] = ["jab", "cross", "hook", "kick", "whip", "takedown", "subdue"];
const RISE_SECONDS: f32 = 0.95;
/// How fast somebody turns round to a body they pull, and back again, in radians a second.
const TURNS_ROUND: f32 = 5.0;
const REACH_SECONDS: f32 = 0.3;
/// How far a head turns to somebody, either way, in radians: a neck does not turn further than this.
const NECK_TURN: f32 = 1.25;
/// How fast the head follows the place it looks at, as a rate.
const GLANCE_RATE: f32 = 3.0;

/// The turn about the up axis that takes straight ahead (+z, as [`heading`] has it) to the direction from `from` to `at`,
/// as far as a neck can go. Seen from above, the turn is counter-clockwise for a positive angle.
fn glance_turn(at: Vec3, from: Vec3, yaw: f32) -> f32 {
    let d = at - from;
    wrap(d.x.atan2(d.z) - yaw).clamp(-NECK_TURN, NECK_TURN)
}

/// A turn whose z is `ahead` and whose y is as near to `up` as it can be.
fn pointing(ahead: Vec3, up: Vec3) -> Quat {
    let z = ahead.normalize_or(Vec3::Z);
    let x = up.cross(z).try_normalize().unwrap_or_else(|| z.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z))
}

/// The way a turned thing's front points on the ground.
fn heading(turn: &Quat) -> f32 {
    let ahead = *turn * Vec3::Z;
    ahead.x.atan2(ahead.z)
}

/// The fist closed round a barrel that points along `ahead`: fingers forward, thumb up.
fn gun_hand(ahead: Vec3, up: Vec3) -> Quat {
    pointing(ahead, up) * Quat::from_rotation_x(-FRAC_PI_2)
}

/// An arm that reaches: upper arm, forearm and hand in the person's frame.
struct Arm {
    upper: Quat,
    lower: Quat,
    hand: Quat,
}

impl Figure {
    pub fn new(looks: Looks, life: f32) -> Figure {
        let frame = body::frame(&looks);
        let pose = Pose::rest(&frame);
        Figure {
            near: body::near(&looks),
            far: body::far(&looks),
            looks,
            frame,
            gait: Gait::default(),
            swim: Swim::default(),
            pose,
            root: Affine3A::IDENTITY,
            bones: pose.place(&frame, &Affine3A::IDENTITY),
            doing: Doing::Move,
            clip: "stand",
            t: 0.0,
            fade: None,
            stray: None,
            limp: None,
            lifted: None,
            rising: None,
            shift: Vec3::ZERO,
            twist: 0.0,
            flinch: [Spring::default(); 2],
            recoil: Spring::default(),
            aim_up: 0.0,
            aim_way: Vec3::Z,
            armed: 1,
            crouch: 0.0,
            lean: 0.0,
            fits: None,
            lean_ahead: 0.0,
            lean_side: 0.0,
            last_yaw: 0.0,
            last_speed: 0.0,
            place: Place::Ground,
            blow: None,
            grip: [0.35; 2],
            tool: None,
            parcel: None,
            busy: Doing::Move,
            things: Vec::new(),
            faces: None,
            takes: 0.0,
            shown: false,
            life,
            floor: 0.0,
            gear: None,
            wears: Diver::default(),
            own: None,
            headless: None,
            rods: None,
            fists: None,
            sights: 0.0,
            room: f32::INFINITY,
            leans_out: false,
            glance: None,
            glance_yaw: 0.0,
        }
    }

    /// New clothes on the same body in the same pose.
    pub fn dress(&mut self, looks: Looks) {
        (self.near, self.far, self.frame, self.looks) = (body::near(&looks), body::far(&looks), body::frame(&looks), looks);
        self.gear = self.gear.take().map(|_| body::gear(&self.looks, self.wears));
        (self.headless, self.fists, self.fits) = (None, None, None);
    }

    /// Puts diving gear on, or takes it off.
    pub fn dives(&mut self, on: Diver) {
        if on == Diver::default() {
            self.gear = None;
        } else if on != self.wears || self.gear.is_none() {
            self.gear = Some(body::gear(&self.looks, on));
            self.wears = on;
        }
    }

    pub fn triangles(&self) -> [usize; 2] {
        [self.near.faces.len(), self.far.faces.len()]
    }

    /// A hit with this push (newton seconds) at a point in the world.
    pub fn hit(&mut self, push: Vec3, at: Vec3) {
        let blow = (push * 0.20).clamp_length_max(6.0);
        if let Some(limp) = &mut self.limp {
            limp.push(blow, at);
            return;
        }
        self.blow = Some((blow, at));
        let local = self.root.inverse().transform_vector3(push);
        let kick = local.normalize_or_zero() * (push.length() * 0.37).min(2.0) * 7.0;
        self.flinch[0].v += kick.z;
        self.flinch[1].v += kick.x;
    }

    /// The gun in the hand went off.
    pub fn fired(&mut self) {
        self.recoil.v = if self.tool.as_ref().is_some_and(|t| t.1.hold == Hold::Long) { 5.0 } else { 7.0 };
    }

    /// Look at this place in the world after `lag` seconds, so that listeners do not all turn at once. `None` looks ahead again.
    pub fn look_at(&mut self, at: Option<Vec3>, lag: f32) {
        // Somebody who keeps looking at the same place keeps the wait they have had; it is not begun again each frame.
        self.glance = match (at, self.glance) {
            (Some(p), Some((old, wait))) if old.distance_squared(p) < 1e-4 => Some((p, wait)),
            (Some(p), _) => Some((p, lag.max(0.0))),
            (None, _) => None,
        };
    }

    /// The head turns to the place it looks at, eased and only as far as a neck can turn. The body and the rest of the head stay as they are.
    fn turn_head(&mut self, pose: &mut Pose, n: &Now) {
        if let Some((_, wait)) = &mut self.glance {
            *wait = (*wait - n.dt).max(0.0);
        }
        let want = match self.glance {
            Some((at, wait)) if wait <= 0.0 => glance_turn(at, n.at, n.yaw),
            _ => 0.0,
        };
        self.glance_yaw += (want - self.glance_yaw) * (1.0 - (-n.dt * GLANCE_RATE).exp());
        pose.turn[HEAD] *= Quat::from_rotation_y(self.glance_yaw);
    }

    pub fn update(&mut self, n: &Now) {
        self.goes_on(n);
        if let Some(l) = self.lifted {
            // From how they lie now. What they do on the ground goes on under it.
            let mut pose = self.pose;
            let own = self.root.inverse();
            let from = self.root.transform_point3(pose.hips);
            let hips = from.lerp(l.hips, l.share) + Vec3::Y * 0.22 * (l.share * PI).sin();
            pose.hips = own.transform_point3(hips);
            pose.turn[HIPS] = pose.turn[HIPS].slerp(Quat::from_mat3a(&own.matrix3) * l.turn, l.share);
            pose.turn[HIPS + 1..].iter_mut().for_each(|t| *t = t.slerp(Quat::IDENTITY, l.share));
            self.bones = pose.place(&self.frame, &self.root);
        }
    }

    fn goes_on(&mut self, n: &Now) {
        self.life += n.dt;
        self.take_tool(n);
        self.see(n);
        if n.doing == Doing::Limp && n.seat.is_none() {
            self.fall(n);
            return;
        }
        if let Some(limp) = self.limp.take() {
            self.rise(&limp, n);
        }
        let place = match (n.seat, n.water) {
            (Some(_), _) => Place::Seat,
            (_, Some(w)) => {
                if matches!(w.way, Way::Climb { .. }) {
                    Place::Edge
                } else {
                    Place::Water
                }
            }
            _ => Place::Ground,
        };
        if !(n.doing.free() || n.doing == Doing::GetOut) || place != Place::Ground {
            self.rising = None;
        }
        if self.doing == Doing::Lie && n.doing.free() && place == Place::Ground {
            // Up again over the hands and knees, on the spot.
            (self.rising, self.t, self.twist, self.shift) = (Some("recover-front"), 0.0, 0.0, Vec3::ZERO);
        }
        let rise = self.rising.map_or(1.0, |_| smooth((self.t / RISE_SECONDS - 0.25) / 0.7));
        let at = n.at + self.shift * (1.0 - rise);
        let load = self.load(n);
        let ahead = if place == Place::Ground { self.face(n, load) } else { n.yaw };
        let ahead = self.own_heading(n, load).unwrap_or(ahead);
        let yaw = ahead + self.twist * (1.0 - rise);
        let root = match n.seat {
            Some(seat) => seat.root(self.frame.size),
            None => Affine3A::from_rotation_translation(Quat::from_rotation_y(yaw), at),
        };

        self.tune(n, ahead);
        let clip = self.choose(n);
        let most = if place == self.place { 2.5 } else { CLIMBS[1] };
        let far = !self.shown || self.root.translation.distance(root.translation) > most;
        let changed = clip.name != self.clip || !n.doing.same(self.doing) || place != self.place;
        if far || place != Place::Ground {
            self.stray = None;
        }
        let mut stray = None;
        if changed || far {
            if !far && self.clip.starts_with("recover") {
                self.keep_feet(n.solids);
            }
            let from = self.pose.moved(&self.root, &root);
            let legs = place != self.place || self.fade.is_some_and(|f| f.legs);
            let seconds = if clip.hit.is_some() || n.doing == Doing::Flinch {
                0.12
            } else if legs {
                0.32
            } else {
                0.20
            };
            if !(legs || far) {
                stray = Some(self.off_the_gait(LEG.map(|leg| self.bones[leg + 2])));
            }
            // Getting up has set its own.
            if self.rising.is_none() || self.fade.is_none() {
                // Whoever is on the way up or down goes on with it, whatever they begin to do meanwhile.
                let on = self.fade.filter(|f| f.way > 0.0 && place == self.place);
                let (way, seconds) = on.map_or((0.0, seconds), |f| (f.way, (f.seconds - f.t).max(0.2)));
                self.fade = (!far).then_some(Fade { from, legs, t: 0.0, seconds, way });
            }
            if self.rising.is_none() && (clip.name != self.clip || n.doing != self.doing) {
                self.t = match n.doing {
                    Doing::Talk => (self.life * 7.3).rem_euclid(3.0),
                    Doing::Film { .. } | Doing::Guitar if clip.again => (self.life * 7.3).rem_euclid(clip.seconds()),
                    // Whoever comes into sight has it open already.
                    Doing::Umbrella(_) if !self.shown => pastime::OPENS,
                    _ => 0.0,
                };
            }
        }
        let elsewhere = place != self.place;
        (self.doing, self.place) = (n.doing, place);
        self.clip = clip.name.as_str();
        self.t += n.dt;
        if self.rising.is_some() && self.t > RISE_SECONDS {
            self.rising = None;
        }
        self.root = root;

        let key = clip.at(if self.rising.is_some() { self.t / RISE_SECONDS } else { self.t });
        let warp = self.warp(n, clip);
        let mut pose = if let Some(seat) = &n.seat {
            self.sit(seat, n)
        } else if let Some(water) = &n.water {
            self.swim.step(&self.frame, water, (at, yaw, n.velocity), n.dt, self.flinch.map(|s| s.x))
        } else {
            let ground = Ground {
                at,
                yaw,
                dt: n.dt,
                crouch: self.crouch,
                hips: key.0[acts::PELVIS + 1],
                stance: [0, 1].map(|i| if clip.steps { clip.first().stance(i) } else { clip.last().stance(i) }),
                stride: self.looks.gait,
                jog: n.doing == Doing::Jog,
                solids: n.solids,
            };
            self.gait.step(&self.frame, &ground);
            self.stand(n, clip, &key, warp)
        };

        if let Some(fade) = &mut self.fade {
            let way = fade.from.hips.distance(pose.hips);
            if elsewhere && way > CLIMBS[0] {
                (fade.way, fade.seconds) = (way, (way / if fade.from.hips.y > pose.hips.y { DOWN } else { CLIMB }).max(0.6));
            }
            fade.t += n.dt;
            // Whoever climbs is on the way as a whole, after the feet have found where they will stand.
            if fade.way == 0.0 {
                pose = fade.from.mix(&pose, smooth(fade.t / fade.seconds));
            }
        }
        if place != Place::Water {
            self.swim.forget();
        }
        if place != Place::Ground {
            self.gait.forget();
            (self.faces, self.takes) = (None, 0.0);
        } else {
            let mut feet = self.ankles(clip, &key, warp);
            if let Some(were) = stray {
                let are = self.off_the_gait(feet.map(|(at, turn, _)| root * Affine3A::from_rotation_translation(turn, at)));
                self.stray = Some(Stray {
                    by: [0, 1].map(|i| were[i].0 - are[i].0),
                    turn: [0, 1].map(|i| (are[i].1.inverse() * were[i].1).normalize()),
                    t: 0.0,
                });
            }
            self.bring_back(&mut feet, n.dt);
            self.legs(&mut pose, feet);
            if let Some(fade) = self.fade.filter(|f| f.legs && f.way == 0.0) {
                for i in LEG[0]..BONES {
                    pose.turn[i] = fade.from.turn[i].slerp(pose.turn[i], smooth(fade.t / fade.seconds));
                }
            }
        }
        if let Some(fade) = self.fade.filter(|f| f.way > 0.0) {
            pose = fade.climbed(&pose);
            fade.treads(&mut pose);
        }
        self.fade = self.fade.filter(|f| f.t < f.seconds);
        self.turn_head(&mut pose, n);
        self.pose = pose;
        self.bones = pose.place(&self.frame, &root);
        self.close_hands(n.seat.as_ref());
        self.shown = true;
        self.floor = if place != Place::Ground { f32::NEG_INFINITY } else { n.solids.ground(at.xz(), at.y + 0.3, 0.05) };
        if self.blow.is_some() && self.flinch[0].x.abs() + self.flinch[1].x.abs() < 0.02 {
            self.blow = None;
        }
    }

    /// The motion that ends has moved the feet itself: the gait goes on from where they are.
    fn keep_feet(&mut self, solids: &World) {
        let feet = LEG.map(|leg| {
            let foot = &self.bones[leg + 2];
            let at = Vec3::from(foot.translation);
            (at.with_y(solids.ground(at.xz(), at.y + 0.1, 0.0)), heading(&Quat::from_mat3a(&foot.matrix3)))
        });
        self.gait.stand_on(feet);
    }

    // ---- lying ----------------------------------------------------------------------------------------------------------

    fn fall(&mut self, n: &Now) {
        if !self.shown {
            // First seen lying: fall from standing here, long ago.
            let root = Affine3A::from_rotation_translation(Quat::from_rotation_y(n.yaw), n.at);
            self.root = root;
            self.bones = Pose::rest(&self.frame).place(&self.frame, &root);
        }
        let surface = n.water.map(|w| w.surface);
        (self.faces, self.takes) = (None, 0.0);
        let limp = self.limp.get_or_insert_with(|| {
            let own = Vec3::new(self.gait.velocity.x, 0.0, self.gait.velocity.y);
            let velocity = if n.velocity.length_squared() > own.length_squared() || self.place != Place::Ground { n.velocity } else { own };
            // Whoever sets the body's speed has put the blow into it already.
            let (blow, at) = self.blow.unwrap_or_default();
            let blow = blow - blow.normalize_or_zero() * n.velocity.dot(blow.normalize_or_zero()).clamp(0.0, blow.length());
            Limp::new(&self.frame, &self.bones, velocity, blow, (blow != Vec3::ZERO).then_some(at))
        });
        limp.pull(n.pulled);
        if self.shown {
            limp.step(n.dt, n.solids, n.cars, surface);
        } else {
            for _ in 0..40 {
                limp.step(0.1, n.solids, &[], surface);
            }
        }
        if !limp.asleep || !self.shown {
            self.pose = limp.pose(&self.frame, &self.root);
            self.bones = self.pose.place(&self.frame, &self.root);
            let middle = limp.middle();
            self.floor = if surface.is_some() { f32::NEG_INFINITY } else { n.solids.ground(middle.xz(), middle.y + 0.1, 0.05) };
        }
        self.blow = None;
        (self.fade, self.stray) = (None, None);
        self.grip = [0.2; 2];
        self.shown = true;
        self.doing = Doing::Limp;
        self.gait.forget();
        self.swim.forget();
    }

    /// From the ground: over the hands and knees when lying on the front, by sitting up when on the back.
    fn rise(&mut self, limp: &Limp, n: &Now) {
        let front = limp.face_down();
        let along = limp.along() * if front { 1.0 } else { -1.0 };
        let lies = along.x.atan2(along.z);
        self.twist = wrap(lies - n.yaw);
        self.shift = (limp.middle() - n.at).with_y(0.0).clamp_length_max(2.4);
        let clip = if front { "recover-front" } else { "recover-back" };
        (self.rising, self.t, self.clip) = (Some(clip), 0.0, clip);
        let root = Affine3A::from_rotation_translation(Quat::from_rotation_y(lies), n.at + self.shift);
        self.pose = self.pose.moved(&self.root, &root);
        self.fade = Some(Fade { from: self.pose, legs: true, t: 0.0, seconds: 0.38, way: 0.0 });
        (self.root, self.doing) = (root, n.doing);
    }

    // ---- both hands full ------------------------------------------------------------------------------------------------

    /// The load, unless the hands are wanted for something else.
    fn load(&self, n: &Now) -> Option<Load> {
        n.load.filter(|_| bears(n.doing) && self.rising.is_none() && n.seat.is_none() && n.water.is_none())
    }

    /// Whoever pulls a body looks at it and walks backwards; they turn round to it, and back again, step by step.
    fn face(&mut self, n: &Now, load: Option<Load>) -> f32 {
        let from = self.faces.unwrap_or(n.yaw);
        let to = match load {
            Some(Load::Body { middle, .. }) if (middle - n.at).xz().length() < 0.3 => Some(from),
            Some(Load::Body { middle, .. }) => Some((middle.x - n.at.x).atan2(middle.z - n.at.z)),
            _ => None,
        };
        let left = wrap(to.unwrap_or(n.yaw) - from);
        let reaches = to.is_some() && (self.takes > 0.0 || left.abs() < 0.5);
        self.takes = if reaches { (self.takes + n.dt / REACH_SECONDS).min(2.0) } else { 0.0 };
        let by = left.clamp(-TURNS_ROUND * n.dt, TURNS_ROUND * n.dt);
        self.faces = (to.is_some() || by != left).then_some(from + by);
        self.faces.unwrap_or(n.yaw)
    }

    /// Where the hands of somebody who stands at `at` hold a body they pull, left and right, in the world, once they have it.
    pub fn grips(&self, at: Vec3) -> Option<[Vec3; 2]> {
        (self.takes >= 1.0).then(|| self.before(at))
    }

    fn before(&self, at: Vec3) -> [Vec3; 2] {
        let turn = Quat::from_rotation_y(self.faces.unwrap_or(self.last_yaw));
        SIDE.map(|x| at + turn * Vec3::new(0.14 * x, 0.74 - 0.20 * self.crouch, 0.43) * self.frame.size)
    }

    fn palm(&self, i: usize) -> Vec3 {
        self.bones[ARM[i] + 2].transform_point3(Vec3::NEG_Y * self.frame.palm)
    }

    /// From the wrist to the middle of what the hand closes round.
    fn grasp(&self, i: usize) -> f32 {
        self.frame.palm * (1.0 - 0.38 * self.grip[i])
    }

    fn fist(&self, i: usize) -> Vec3 {
        self.bones[ARM[i] + 2].transform_point3(Vec3::NEG_Y * self.grasp(i))
    }

    /// The box is where the hands are.
    fn parcel_place(&self, size: Vec3) -> Affine3A {
        let (l, r) = (self.palm(0), self.palm(1));
        let x = (l - r).normalize_or(Vec3::X);
        let z = x.cross(Vec3::Y).normalize_or(Vec3::Z);
        let turn = Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z));
        Affine3A::from_rotation_translation(turn, (l + r) / 2.0 - turn * box_grip(size))
    }

    // ---- pastimes -------------------------------------------------------------------------------------------------------

    /// What somebody does, once they have their hands free for it.
    fn at_hand(&self, n: &Now) -> Doing {
        let sits = matches!(n.doing, Doing::Eat { .. });
        let lies = self.limp.is_some() || self.rising.is_some();
        if lies || n.water.is_some() || n.seat.is_some() != sits || self.load(n).is_some() { Doing::Move } else { n.doing }
    }

    /// Where a thing is, in the world. Things in the hand stay upright however the hand is turned.
    fn thing_place(&self, on: On) -> Affine3A {
        let (own, s) = (Quat::from_mat3a(&self.root.matrix3), self.frame.size);
        let place = |turn: Quat, at: Vec3| Affine3A::from_scale_rotation_translation(Vec3::splat(s), turn, at);
        match on {
            On::Hands => {
                let (l, r) = (self.fist(0), self.fist(1));
                let x = (l - r).normalize_or(own * Vec3::X);
                let z = x.cross(Vec3::Y).normalize_or(own * Vec3::Z);
                place(Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z)), (l + r) / 2.0)
            }
            On::Hand(i, by) => {
                let turn = match self.busy {
                    Doing::Umbrella(_) => pastime::leaning(),
                    Doing::Eat { .. } if i == 0 => Meal::at(self.life).tips(),
                    _ => Quat::IDENTITY,
                };
                place(own * turn, self.fist(i) + own * by * s)
            }
            On::Shaft => self.thing_place(On::Hand(1, Vec3::ZERO)) * pastime::opening(self.t),
            On::Chest => self.bones[CHEST] * pastime::worn(&self.looks),
            On::Table => self.root * Affine3A::from_translation(PLATE + Vec3::Y * self.table()),
        }
    }

    /// The top of a table, over the hips of whoever sits at it.
    fn table(&self) -> f32 {
        TABLE - BENCH * self.frame.size
    }

    /// The arm with the drink (the left one) or the food, down on the table or the thigh or at the lips, in the frame of the seat.
    fn eats(&self, i: usize, shoulder: Vec3, lips: Vec3, table: bool, meal: &Meal) -> Arm {
        let (s, x) = (self.frame.size, SIDE[i]);
        let rest =
            if table { Vec3::new(0.13 * x * s, self.table() + [0.042, 0.055][i], 0.44) } else { Vec3::new(0.13 * x, 0.155, 0.27) * s };
        let palm = rest.lerp(lips + (TASTED[i] - HELD[i]) * s, [meal.sip, meal.bite][i]);
        // The hand is in line with the forearm: once more with the forearm as it came out.
        let pole = Vec3::new(0.7 * x, -0.9, -0.3);
        let mut way = palm - shoulder;
        for _ in 0..2 {
            let r = reach(shoulder, palm - way.normalize_or(Vec3::Z) * self.grasp(i), self.frame.upper, self.frame.fore, pole, 1.0);
            way = r.end - r.middle;
        }
        self.arm(i, shoulder, palm - way.normalize_or(Vec3::Z) * self.grasp(i), pole, 0.0)
    }

    // ---- choosing -------------------------------------------------------------------------------------------------------

    fn take_tool(&mut self, n: &Now) {
        let load = self.load(n);
        match load {
            Some(Load::Box(c) | Load::Bag(c)) if self.parcel.as_ref().is_none_or(|p| p.0 != c) => {
                let shape = if matches!(load, Some(Load::Bag(_))) { duffel_shape(c.size, c.colour) } else { parcel(c.size, c.colour) };
                self.parcel = Some((c, shape));
            }
            Some(Load::Box(_) | Load::Bag(_)) => {}
            _ => self.parcel = None,
        }
        let busy = self.at_hand(n);
        if busy != self.busy {
            (self.busy, self.things) = (busy, pastime::things(busy));
        }
        let id = match n.doing {
            _ if n.water.is_some() || load.is_some() => "",
            Doing::CallPhone => "phone",
            _ if n.gun.is_some() && !n.wields.is_empty() => n.wields,
            Doing::HandsUp | Doing::Kneel | Doing::Lie | Doing::Cuffed | Doing::Cower | Doing::Talk => "",
            Doing::Sit | Doing::GetIn | Doing::GetOut | Doing::Limp => "",
            Doing::Film { .. } | Doing::Umbrella(_) | Doing::Guitar | Doing::Eat { .. } | Doing::Jog => "",
            Doing::Snack | Doing::Take | Doing::Patch => "",
            _ if n.seat.is_some() && n.gun.is_none() => "",
            Doing::Aim(_) | Doing::Fire(_) | Doing::Reload if n.wields.is_empty() => "pistol",
            Doing::Swing(_) if n.wields.is_empty() => "baton",
            _ => n.wields,
        };
        if self.tool.as_ref().map_or("", |t| t.0.as_str()) != id {
            // Bare hands hold nothing: `prop("")` is None and must not become the grey box. A thing with no shape of its own is a box in the hand.
            self.tool = (!id.is_empty()).then(|| (id.to_owned(), prop(id).unwrap_or_else(unknown)));
        }
    }

    fn hold(&self) -> Option<Hold> {
        self.tool.as_ref().map(|t| t.1.hold)
    }

    fn choose(&self, n: &Now) -> &'static Clip {
        let hold = self.hold();
        let armed = |bare: &'static str, bar: &'static str, bat: &'static str| match hold {
            Some(Hold::Bat) => bat,
            Some(Hold::Bar) => bar,
            _ => bare,
        };
        poses().get(match n.doing {
            _ if n.water.is_some() => "stand",
            _ if let Some(load) = self.load(n) => match load {
                Load::Box(_) | Load::Bag(_) => "bear",
                Load::Body { .. } => "haul",
                Load::Thing(h) if h.bent => "putt",
                Load::Thing(_) => "bear",
            },
            _ if let Some(up) = self.rising.filter(|_| n.doing.free()) => up,
            Doing::Aim(_) | Doing::Fire(_) | Doing::Reload if n.seat.is_some() => "stand",
            Doing::Aim(_) | Doing::Fire(_) => {
                if hold == Some(Hold::Long) {
                    "aim-long"
                } else {
                    "aim"
                }
            }
            Doing::Reload => "reload",
            Doing::Punch(k) => PUNCHES[usize::from(k.min(6))],
            Doing::Swing(k) => match k {
                0 => armed("whip", "swing-bar", "swing-bat"),
                1 => armed("whip", "back-bar", "back-bat"),
                3 | 6 => PUNCHES[usize::from(k)],
                4 => "whip",
                _ => armed("whip", "over-bar", "over-bat"),
            },
            Doing::Block => armed("guard", "guard-bar", "guard-bat"),
            Doing::Flinch => "stagger",
            Doing::Cower => "cower",
            Doing::HandsUp => "hands-up",
            Doing::Kneel => "kneel-up",
            Doing::Lie => "lie",
            Doing::Cuffed => "cuffed",
            Doing::Talk => "talk",
            Doing::CallPhone => "phone",
            Doing::Cover => "hide",
            Doing::GetIn => "get-in",
            Doing::GetOut => "get-out",
            Doing::Film { both: true } => "film",
            Doing::Film { both: false } => "film-one",
            Doing::Umbrella(_) => "umbrella",
            Doing::Guitar => "guitar",
            Doing::Snack => "snack",
            Doing::Take => "take",
            Doing::Patch => "patch",
            Doing::Move if hold == Some(Hold::Long) => "carry",
            Doing::Move | Doing::Sit | Doing::Limp | Doing::Eat { .. } | Doing::Jog => "stand",
        })
    }

    /// Springs and slow values.
    fn tune(&mut self, n: &Now, ahead: f32) {
        let (dt, load, busy) = (n.dt, self.load(n), self.at_hand(n));
        for s in &mut self.flinch {
            s.step(2.6, 0.42, dt);
            s.x = s.x.clamp(-0.55, 0.55);
        }
        self.recoil.step(5.5, 0.62, dt);
        if let Some(up) = n.doing.aim() {
            self.aim_up += (up - self.aim_up) * if self.doing.aim().is_some() { ease(26.0, dt) } else { 1.0 };
        }
        if let Some(up) = self.own_up(n) {
            self.aim_up = up;
        }
        if let (Some((from, way)), Some(seat)) = (n.gun, n.seat) {
            let back = seat.turn.inverse();
            let way = back * way;
            let new = self.place != Place::Seat || self.doing.aim().is_none();
            self.aim_way = if new { way } else { self.aim_way.lerp(way, ease(26.0, dt)).normalize_or(way) };
            // Out of the window on the left with the left hand; on a bike the other hand steers.
            self.armed = usize::from((back * (from - seat.hips)).x < 0.2);
        } else if n.seat.is_none() {
            self.armed = 1;
        }
        self.crouch += (f32::from(u8::from(n.crouch)) - self.crouch) * ease(11.0, dt);
        self.lean += (n.lean.clamp(-1.0, 1.0) - self.lean) * ease(10.0, dt);
        if dt > 0.0 {
            // On a saddle they go with what they ride, and lean further.
            let (yaw, velocity, most) = match n.seat {
                Some(s) if self.place == Place::Seat && s.perch == Perch::Astride => {
                    (heading(&s.turn), (s.hips - Vec3::from(self.root.translation)).xz() / dt, 0.42)
                }
                Some(s) => (heading(&s.turn), Vec2::ZERO, 0.0),
                None => (ahead, self.gait.velocity, 0.22),
            };
            let speed = velocity.dot(Vec2::from_angle(FRAC_PI_2 - yaw));
            let push = ((speed - self.last_speed) / dt * 0.022).clamp(-0.20, 0.20);
            let turn = (wrap(yaw - self.last_yaw) / dt * speed * 0.018).clamp(-most, most);
            self.lean_ahead += (push - self.lean_ahead) * ease(7.0, dt);
            self.lean_side += (turn - self.lean_side) * ease(7.0, dt);
            (self.last_speed, self.last_yaw) = (speed, yaw);
        }
        let fist = poses().get(self.clip).hit.is_some() || self.clip.starts_with("guard");
        let holds = self.hold().is_some();
        let two = matches!(self.hold(), Some(Hold::Long | Hold::Bat));
        let round = |fists: bool| matches!(load, Some(Load::Thing(h)) if h.fists == fists);
        let flat = matches!(load, Some(Load::Box(_) | Load::Bag(_))) || round(false) || self.rising.is_some() || n.water.is_some();
        let open = flat || matches!(n.doing, Doing::HandsUp | Doing::Kneel | Doing::Lie | Doing::Cower | Doing::Talk);
        for (i, g) in self.grip.iter_mut().enumerate() {
            let grips = n.seat.is_some_and(|s| s.hands.is_some()) || matches!(load, Some(Load::Body { .. })) || round(true);
            let closed = fist || grips || busy.grips(i) || if i == self.armed { holds } else { two || holds && n.doing.aim().is_some() };
            *g += (if closed {
                1.0
            } else if open {
                0.0
            } else {
                0.35
            } - *g)
                * ease(18.0, dt);
        }
    }

    // ---- standing and walking -------------------------------------------------------------------------------------------

    fn stand(&self, n: &Now, clip: &Clip, key: &Key, warp: Vec3) -> Pose {
        let (f, g) = (&self.frame, &self.gait);
        let speed = g.velocity.length();
        let walk = smooth(speed / 1.3) * (1.0 - g.air);
        let (run, crouch) = (g.run * (1.0 - g.air), self.crouch);
        let jog = g.jog * run;
        let load = self.load(n);
        let own = self.holds_before_the_eye(n, load);
        let aim = (own || n.doing.aim().is_some()).then_some(self.aim_up);
        let calm = (1.0 - walk) * (1.0 - g.air);
        let breath = (self.life * 1.7).sin() * 0.010;
        // A look about now and then.
        let look = if aim.is_none() && clip.name == "stand" {
            ((self.life * 0.37).sin() + (self.life * 0.61 + 2.0).sin()) * 0.17 * calm
        } else {
            0.0
        };
        let sway = (self.life * 0.45).sin() * 0.012 * calm;

        let k = |at: usize| key.0[at];
        let [back, side] = self.flinch.map(|s| s.x);
        let stoop = self.looks.stoop;
        let fists = clip.hit.is_some() && !matches!(self.striker(clip), Striker::Foot);

        // Hips.
        let lean = 0.025 * walk + 0.17 * run - 0.11 * jog + self.lean_ahead;
        let flat = 1.15 * g.dive;
        let up = g.hips - self.root.translation.y;
        let hips = Vec3::new(k(0) * f.size + sway + self.lean * 0.15, up, (k(2) - 0.05 * crouch - 0.03 * run) * f.size) + warp * 0.35;
        let hip = Vec3::new(
            k(acts::HIP) + 0.6 * lean + 0.20 * crouch + 0.25 * back + flat,
            k(acts::HIP + 1) - g.swing * (0.11 + 0.10 * run - 0.05 * jog) * walk,
            k(acts::HIP + 2) + 0.5 * self.lean_side + 0.2 * side - g.swing * 0.02 * walk,
        );
        // Chest, against the hips when walking, but not under something that wants steady hands.
        let steady = aim.is_some() || load.is_some() || !self.things.is_empty();
        let aim_up = aim.unwrap_or(0.0);
        let chest = Vec3::new(
            k(acts::HIP) + k(acts::SPINE) + lean + 0.42 * crouch + back + 0.32 * stoop + breath - 0.42 * aim_up - 0.10 * g.air + flat,
            k(acts::HIP + 1)
                + k(acts::SPINE + 1)
                + g.swing * (0.10 + 0.16 * run - 0.08 * jog) * walk * if steady { 0.2 } else { 1.0 }
                + 0.3 * look,
            k(acts::HIP + 2) + k(acts::SPINE + 2) + self.lean_side + side + 0.34 * self.lean - 2.0 * sway,
        );
        let turn = |v: Vec3| turned(v.x, v.y, v.z);
        let mut whole = [Quat::IDENTITY; BONES];
        (whole[HIPS], whole[CHEST]) = (turn(hip), turn(chest));
        whole[SPINE] = whole[HIPS].slerp(whole[CHEST], 0.5);
        whole[HEAD] = turned(
            k(acts::HEAD) + 0.10 * lean + 0.10 * stoop - 0.35 * back - aim_up + 0.45 * g.dive,
            k(acts::HEAD + 1) + look,
            0.3 * self.lean_side - 0.4 * side + if self.hold() == Some(Hold::Long) && aim.is_some() { -0.14 } else { 0.0 },
        );
        let chest_at = |hips: Vec3, w: &[Quat; BONES]| hips + w[HIPS] * f.joint[SPINE] + w[SPINE] * f.joint[CHEST];
        let at = chest_at(hips, &whole);

        // The keys' hands belong to the keys' chest; they ride on the one that is really there.
        let mut written = whole;
        written[HIPS] = turn(key.v(acts::HIP));
        written[CHEST] = turn(key.v(acts::HIP) + key.v(acts::SPINE));
        written[SPINE] = written[HIPS].slerp(written[CHEST], 0.5);
        let from = chest_at(key.v(acts::PELVIS) * f.size, &written);
        let carry = whole[CHEST] * written[CHEST].inverse();
        let ride = |v: Vec3| at + carry * (v * f.size - from);

        let shoulder = |i: usize| at + whole[CHEST] * f.joint[ARM[i]];
        // The same arms as their owner sees them come with a share of their own.
        let mut shares = [0, 1].map(|i| k(acts::ARMS + i).clamp(0.0, 1.0));
        let arms = if own {
            let eye = at + whole[CHEST] * f.joint[HEAD] + whole[HEAD] * own::EYE * f.size;
            let [left, right] = self.own_arms(n, eye, [shoulder(0), shoulder(1)], walk, run);
            shares = [left.1, right.1];
            [left.0, right.0]
        } else if let Some(up) = aim {
            self.aim(up, &whole, at, [shoulder(0), shoulder(1)])
        } else if let Some(load) = load {
            let palms = match load {
                // Flat against its sides, and over the knees of somebody who crouches.
                Load::Box(Carries { size, .. }) | Load::Bag(Carries { size, .. }) => {
                    let grip = Vec3::new(0.0, 1.08 + 0.14 * self.crouch, 0.21) + (box_grip(size) + Vec3::Z * size.z / 2.0) / f.size;
                    SIDE.map(|x| ride(grip.with_x(x * (size.x / 2.0 / f.size + 0.03))))
                }
                Load::Body { hands, .. } => {
                    let (inverse, before) = (self.root.inverse(), self.before(n.at));
                    let down = smooth(1.0 - (self.takes - 1.0).abs());
                    [0, 1].map(|i| inverse.transform_point3(before[i].lerp(hands[i], down)))
                }
                Load::Thing(h) => h.hands,
            };
            [0, 1].map(|i| {
                // The hand lies along the side of a box or a ball, and in one line with the arm that pulls or holds on.
                let (elbow, way) = match load {
                    Load::Box(_) | Load::Bag(_) => (Vec3::new(1.0, -0.2, -0.3), Vec3::new(0.0, -0.3, 1.0)),
                    Load::Body { .. } => (Vec3::new(0.6, -0.4, -1.0), palms[i] - shoulder(i)),
                    Load::Thing(h) if h.fists => (Vec3::new(0.5, -1.0, -0.2), palms[i] - shoulder(i)),
                    Load::Thing(_) => (Vec3::new(0.8, -1.0, -0.2), Vec3::new(0.0, 0.6, 1.0)),
                };
                let way = way.normalize_or(Vec3::Z);
                let deep = if matches!(load, Load::Thing(_)) { self.grasp(i) } else { f.palm };
                let arm = self.arm(i, shoulder(i), palms[i] - way * deep, elbow * Vec3::new(SIDE[i], 1.0, 1.0), 0.0);
                Arm { hand: Quat::from_rotation_arc(arm.lower * Vec3::NEG_Y, way) * arm.lower, ..arm }
            })
        } else if self.busy == Doing::Guitar {
            let worn = pastime::worn(&self.looks);
            let way = |v: Vec3| (whole[CHEST] * worn.transform_vector3(v)).normalize();
            let touches = pastime::playing(self.life);
            [0, 1].map(|i| {
                let touch = touches[i];
                let fingers = way(touch.fingers);
                let wrist = at + whole[CHEST] * worn.transform_point3(touch.palm) - fingers * self.grasp(i);
                // The left elbow hangs, the right one is out over the edge.
                let elbow = whole[CHEST] * [Vec3::new(0.5, -1.0, 0.0), Vec3::new(-1.0, -0.1, 0.35)][i];
                Arm { hand: facing(-fingers, way(touch.thumb)), ..self.arm(i, shoulder(i), wrist, elbow, 0.0) }
            })
        } else {
            let mut goal = [0, 1].map(|i| ride(key.v(acts::HAND[i])) + if fists { warp * 0.65 } else { Vec3::ZERO });
            let pole = [0, 1].map(|i| carry * key.v(acts::ELBOW[i]));
            let tool = carry * key.v(acts::TOOL).normalize_or(Vec3::Z);
            let two = k(acts::TWO);
            let mut left_turn = None;
            if let Some((_, prop)) = &self.tool
                && two > 0.0
            {
                let there = if prop.hold.gun() {
                    goal[1] + pointing(tool, Vec3::Y) * prop.support - Vec3::Y * 0.03
                } else {
                    goal[1] + tool * k(acts::TWO + 1) * f.size
                };
                goal[0] = goal[0].lerp(there, two);
                left_turn = (!prop.hold.gun()).then_some(tool);
            }
            let right_turn = self.tool.is_some().then_some(tool);
            let gun = self.hold().is_some_and(Hold::gun);
            [0, 1].map(|i| {
                let mut arm = self.arm(i, shoulder(i), goal[i], pole[i], k(acts::TURN + i));
                match if i == 0 { left_turn } else { right_turn } {
                    Some(way) if gun && clip.hit.is_none() => arm.hand = gun_hand(way, Vec3::Y),
                    Some(way) if !gun && self.hold() != Some(Hold::Small) => arm.hand = pointing(way, arm.lower * Vec3::Y),
                    _ => {}
                }
                arm
            })
        };
        for (i, arm) in arms.into_iter().enumerate() {
            let swung = self.swing(i, walk, run, &whole[CHEST]);
            let share = shares[i];
            let mix = |a: Quat, b: Quat| if share >= 1.0 { b } else { a.slerp(b, share) };
            whole[ARM[i]] = mix(swung.upper, arm.upper);
            whole[ARM[i] + 1] = mix(swung.lower, arm.lower);
            whole[ARM[i] + 2] = mix(swung.hand, arm.hand);
        }
        Pose::from_whole(hips, &whole)
    }

    fn arm(&self, i: usize, shoulder: Vec3, goal: Vec3, pole: Vec3, turn: f32) -> Arm {
        let r = reach(shoulder, goal, self.frame.upper, self.frame.fore, pole, 1.0);
        let turn = -SIDE[i] * turn * FRAC_PI_2;
        Arm { upper: r.upper, lower: r.lower * Quat::from_rotation_y(turn * 0.5), hand: r.lower * Quat::from_rotation_y(turn) }
    }

    /// The arm of somebody who walks or runs: against the leg of its side.
    fn swing(&self, i: usize, walk: f32, run: f32, chest: &Quat) -> Arm {
        let (side, air, crouch) = (SIDE[i], self.gait.air, self.crouch);
        let (dive, hang) = (self.gait.dive, self.gait.hang);
        let ahead = -side * self.gait.swing;
        let holds = i == 1 && self.hold().is_some();
        // At ease the elbows stay bent and near the body, and the hands before it.
        let jog = self.gait.jog * run;
        let far = (0.04 + 0.36 * walk + 0.42 * run - 0.34 * jog) * if holds { 0.6 } else { 1.0 };
        let forward = far * ahead - 0.20 * run + 0.10 * jog + 0.25 * crouch + 0.30 * air * (1.0 - dive) + 0.04 + 2.4 * hang;
        let fold = 0.16 + 0.14 * walk + run * (1.25 + 0.30 * ahead) + jog * (0.15 - 0.20 * ahead) + 0.55 * crouch;
        let fold = fold + 0.5 * air * (1.0 - dive) + if holds { 0.25 } else { 0.0 };
        let out = side * (0.10 + 0.05 * self.looks.build + 0.06 * run - 0.03 * jog + 0.55 * air * (1.0 - hang) + 0.8 * dive);
        let upper = *chest
            * Quat::from_rotation_z(out)
            * Quat::from_rotation_x(-forward)
            * Quat::from_rotation_y(-side * (0.25 * run + 0.20 * jog));
        let lower = upper * Quat::from_rotation_z(side * 1.1 * dive) * Quat::from_rotation_x(-fold);
        Arm { upper, lower, hand: lower * Quat::from_rotation_y(-side * 0.2) }
    }

    /// Both arms behind a gun that points `up` radians over the level, in the person's frame.
    fn aim(&self, up: f32, whole: &[Quat; BONES], chest: Vec3, shoulder: [Vec3; 2]) -> [Arm; 2] {
        let f = &self.frame;
        let s = f.size;
        let kick = self.recoil.x;
        let Some((_, prop)) = &self.tool else { return [0, 1].map(|i| self.arm(i, shoulder[i], shoulder[i] - Vec3::Y, Vec3::NEG_Z, 0.0)) };
        let level = Quat::from_rotation_x(-(up + kick * if prop.hold == Hold::Long { 0.35 } else { 1.0 }));
        let (ahead, over) = (level * Vec3::Z, level * Vec3::Y);
        let palm = f.palm * 0.62;
        let grip = if prop.hold == Hold::Long {
            // The stock against the shoulder, the barrel under the eye.
            shoulder[1] + whole[CHEST] * Vec3::new(0.055, 0.015, 0.065) * s + ahead * (prop.stock - kick * 0.12) - over * 0.045
        } else {
            let eye = chest + whole[CHEST] * f.joint[HEAD] + whole[HEAD] * own::EYE * s;
            eye - Vec3::X * 0.035 * s + ahead * (0.37 * s - kick * 0.16) - over * 0.075
        };
        let gun = pointing(ahead, over);
        let mut right = self.arm(1, shoulder[1], grip - ahead * palm, Vec3::new(-0.75, -1.0, -0.1), 0.0);
        right.hand = gun_hand(ahead, over);
        let left = if prop.hold == Hold::Long {
            let there = grip + gun * prop.support - over * 0.035 - ahead * 0.055;
            self.arm(0, shoulder[0], there, Vec3::new(0.35, -1.0, 0.0), -0.9)
        } else {
            self.arm(0, shoulder[0], grip + Vec3::X * 0.055 - over * 0.045 - ahead * 0.045, Vec3::new(0.75, -1.0, -0.1), -0.3)
        };
        [left, right]
    }

    /// How much a blow has to reach further, or less far, to land on whom it is for.
    fn warp(&self, n: &Now, clip: &Clip) -> Vec3 {
        let (Some(hit), Some(target)) = (clip.hit, n.target) else { return Vec3::ZERO };
        let to = self.root.inverse().transform_point3(target);
        if to.z < 0.1 || to.xz().length() > 2.4 {
            return Vec3::ZERO;
        }
        let key = clip.at(hit);
        let lands = match self.striker(clip) {
            Striker::Fist(i) => key.v(acts::HAND[i]) + Vec3::Z * 0.07,
            Striker::Foot => key.v(acts::FOOT[1]) + Vec3::Z * 0.05,
            Striker::Tool(long) => key.v(acts::HAND[1]) + key.v(acts::TOOL).normalize_or_zero() * long * 0.75,
        } * self.frame.size;
        let away = to.with_y(0.0);
        // To the front of the body, not to its middle.
        let mut by = away - away.normalize_or_zero() * 0.13 - lands.with_y(0.0);
        by.y = to.y.clamp(-0.3, 0.3);
        let share = if self.t < hit { smooth(self.t / hit) } else { 1.0 - smooth((self.t - hit - 0.08) / 0.24) };
        by.clamp_length_max(0.36) * share
    }

    fn striker(&self, clip: &Clip) -> Striker {
        match clip.name.as_str() {
            "jab" | "hook" => Striker::Fist(0),
            "kick" => Striker::Foot,
            name if name.contains('-') => Striker::Tool(self.tool.as_ref().map_or(0.5, |t| t.1.tip.z)),
            _ => Striker::Fist(1),
        }
    }

    /// Where the blow of the running clip is now, in the world: the knuckles, the ball of the foot or the end of the tool.
    pub fn striking(&self) -> Option<Vec3> {
        let clip = poses().get(self.clip);
        clip.hit?;
        Some(match self.striker(clip) {
            Striker::Fist(i) => self.bones[ARM[i] + 2].transform_point3(Vec3::Y * -0.09 * self.frame.size),
            Striker::Foot => self.bones[LEG[1] + 2].transform_point3(Vec3::new(0.0, -0.06, 0.12) * self.frame.size),
            Striker::Tool(long) => self.tool_place().transform_point3(Vec3::Z * long * 0.75),
        })
    }

    /// Both ankles in the person's frame, the turn of the feet, and whether they stand.
    fn ankles(&self, clip: &Clip, key: &Key, warp: Vec3) -> [(Vec3, Quat, bool); 2] {
        let (f, g) = (&self.frame, &self.gait);
        let inverse = self.root.inverse();
        let around = Quat::from_mat3a(&inverse.matrix3);
        let calm = 1.0 - smooth(g.velocity.length() / 0.6);
        let mut feet = [0, 1].map(|i| {
            let (at, turn) = g.feet[i].ankle(f);
            // What the keys do with a foot on top of standing: up, tilted, and away from where it stands.
            let (now, first, foot) = (&key.0, &clip.first().0, acts::FOOT[i]);
            let mut by = Vec3::Y * (now[foot + 1] - 0.082);
            let mut yaw = 0.0;
            if clip.steps {
                by += Vec3::new(now[foot] - first[foot], 0.0, now[foot + 2] - first[foot + 2]);
                yaw = now[foot + 4] - first[foot + 4];
            }
            let turn = Quat::from_rotation_y(yaw * calm) * around * turn * Quat::from_rotation_x(now[foot + 3] * calm);
            (inverse.transform_point3(at) + by * f.size * calm, turn, g.feet[i].down && by.y < 0.1)
        });
        if clip.hit.is_some() && matches!(self.striker(clip), Striker::Foot) {
            feet[1].0 += warp * calm;
        }
        feet
    }

    /// How far feet are from where the gait has them, and how they are turned on it.
    fn off_the_gait(&self, feet: [Affine3A; 2]) -> [(Vec3, Quat); 2] {
        [0, 1].map(|i| {
            let (at, turn) = self.gait.feet[i].ankle(&self.frame);
            (Vec3::from(feet[i].translation) - at, turn.inverse() * Quat::from_mat3a(&feet[i].matrix3))
        })
    }

    /// Strayed feet take a small step back to where they belong.
    fn bring_back(&mut self, feet: &mut [(Vec3, Quat, bool); 2], dt: f32) {
        let Some(stray) = &mut self.stray else { return };
        stray.t += dt;
        let share = 1.0 - smooth(stray.t / STRAY_SECONDS);
        let around = Quat::from_mat3a(&self.root.matrix3).inverse();
        for (i, (at, turn, stands)) in feet.iter_mut().enumerate() {
            let far = stray.by[i].length();
            if far > 0.02 {
                *at += around * stray.by[i] * share + Vec3::Y * (0.25 * far).min(0.05) * (PI * share).sin();
                *stands = false;
            }
            *turn *= Quat::IDENTITY.slerp(stray.turn[i], share);
        }
        if stray.t >= STRAY_SECONDS {
            self.stray = None;
        }
    }

    /// Hips low enough for both feet, then the legs down to them.
    fn legs(&self, pose: &mut Pose, feet: [(Vec3, Quat, bool); 2]) {
        let f = &self.frame;
        let hips = pose.turn[HIPS];
        let long = (f.thigh + f.shin) * 0.9985;
        for (i, (ankle, _, stands)) in feet.iter().enumerate() {
            let joint = pose.hips + hips * f.joint[LEG[i]];
            let high = ankle.y + (long * long - (*ankle - joint).xz().length_squared()).max(0.0).sqrt();
            if *stands && joint.y > high {
                pose.hips.y -= joint.y - high;
            }
        }
        let ahead = heading(&hips);
        for (i, (ankle, foot, _)) in feet.into_iter().enumerate() {
            let joint = pose.hips + hips * f.joint[LEG[i]];
            let knee = ahead + 0.6 * wrap(heading(&foot) - ahead).clamp(-1.2, 1.2) + SIDE[i] * 0.10;
            let pole = Vec3::new(knee.sin(), 0.12, knee.cos());
            let r = reach(joint, ankle, f.thigh, f.shin, pole, -1.0);
            pose.turn[LEG[i]] = (hips.inverse() * r.upper).normalize();
            pose.turn[LEG[i] + 1] = (r.upper.inverse() * r.lower).normalize();
            pose.turn[LEG[i] + 2] = (r.lower.inverse() * foot).normalize();
        }
    }

    // ---- sitting --------------------------------------------------------------------------------------------------------

    /// In the seat's frame, with the hips at its origin.
    fn sit(&self, seat: &Seat, n: &Now) -> Pose {
        let f = &self.frame;
        let s = f.size;
        let inverse = self.root.inverse();
        let to = |v: Vec3| inverse.transform_point3(v);
        let limp = n.doing == Doing::Limp;
        let rows = seat.perch == Perch::Row;
        let holds = seat.hands.filter(|_| !limp).map(|hands| {
            hands.map(|h| {
                // Hands on the own thighs lie on top of them.
                let h = to(h);
                if seat.perch == Perch::Sit { h.with_y(h.y.max(0.11 * s)) } else { h }
            })
        });
        let mut whole = [Quat::IDENTITY; BONES];
        let breath = (self.life * 1.7).sin() * 0.008;
        let slump = if limp { 0.55 } else { 0.0 };
        let [back, side] = self.flinch.map(|s| s.x);
        // Rowers swing with the oars: ahead for the catch, and a little back at the end of the pull.
        let lean = match holds {
            Some([l, r]) if rows => (((l.z + r.z) / (2.0 * s) - 0.36) * 1.5).clamp(-0.30, 0.62),
            _ => seat.lean,
        };
        // Those who eat bend over the table a little, more for a bite, and put the head back for a drink.
        let meal = match n.doing {
            Doing::Eat { table } if holds.is_none() => Some((table, Meal::at(self.life))),
            _ => None,
        };
        let (bend, nod) = meal.map_or((0.0, 0.0), |(table, m)| {
            let bend = if table { 0.07 } else { 0.03 };
            (bend + 0.12 * m.bite - 0.04 * m.sip, 0.08 + 0.06 * m.bite - 0.34 * m.sip + 0.025 * m.chew)
        });
        let lean = lean + bend;
        let banks = if seat.perch == Perch::Astride { self.lean_side } else { 0.0 };
        whole[HIPS] = turned(lean * 0.7, 0.0, 0.4 * banks);
        whole[CHEST] = turned(lean + breath + slump + back, 0.0, side + 0.4 * slump + banks);
        whole[HEAD] = turned(if limp { 0.95 } else { nods(lean) + seat.bows + nod }, 0.6 * banks, 0.4 * slump + 0.3 * banks);

        let gun = n.gun.filter(|_| self.hold().is_some_and(Hold::gun)).map(|(from, _)| (to(from), self.aim_way));
        if let Some((from, way)) = gun
            && n.doing != Doing::Reload
        {
            // Out to the window, and the chest after the gun.
            let (turn, up) = (way.x.atan2(way.z), way.y.clamp(-1.0, 1.0).asin());
            let out = if from.x.abs() > 0.3 { -0.26 * from.x.signum() } else { 0.0 };
            let aside = Quat::from_rotation_z(out);
            whole[HIPS] = Quat::from_rotation_z(0.4 * out) * turned(lean * 0.7, 0.20 * turn, 0.0);
            // Those who lie back under a low roof stay there.
            let low = (lean + 0.16).min(0.0);
            whole[CHEST] = aside * turned(0.04 + low + back - 0.25 * up, (0.45 * turn).clamp(-0.95, 0.95), side);
            whole[HEAD] = aside.slerp(Quat::IDENTITY, 0.6) * turned(-up, (0.95 * turn).clamp(-1.75, 1.75), 0.0);
        }
        whole[SPINE] = whole[HIPS].slerp(whole[CHEST], 0.5);
        let chest = whole[HIPS] * f.joint[SPINE] + whole[SPINE] * f.joint[CHEST];
        let shoulder = [0, 1].map(|i| chest + whole[CHEST] * f.joint[ARM[i]]);
        let lips = chest + whole[CHEST] * f.joint[HEAD] + whole[HEAD] * LIPS * s;
        let mut hips = Vec3::ZERO;
        // From their own eyes the hands are where they see what they hold, and closed round it.
        let closed = self.own.zip(self.grasps(seat)).map(|(own, along)| {
            let eye = chest + whole[CHEST] * f.joint[HEAD] + whole[HEAD] * own::EYE * s;
            (to(own.eye) - eye, along.map(|way| inverse.transform_vector3(way)))
        });
        let mut arms = [0, 1].map(|i| {
            let x = SIDE[i];
            match holds {
                Some(grips) if let Some((off, along)) = closed => {
                    let wrist = self.wrist(i, grips[i] - off, along[i], shoulder[i]);
                    self.arm(i, shoulder[i], wrist, Vec3::new(0.55 * x, -1.0, -0.1), if rows { 1.0 } else { 0.6 })
                }
                // The wrist is behind what the hand holds.
                Some(grips) => {
                    let grip = grips[i];
                    let wrist = grip - (grip - shoulder[i]).normalize_or(Vec3::Z) * f.palm * 0.62;
                    self.arm(i, shoulder[i], wrist, Vec3::new(0.55 * x, -1.0, -0.1), if rows { 1.0 } else { 0.6 })
                }
                None if let Some((table, meal)) = &meal => self.eats(i, shoulder[i], lips, *table, meal),
                None if limp => self.arm(i, shoulder[i], shoulder[i] + Vec3::new(0.05 * x, -0.50, 0.10) * s, Vec3::new(x, 0.0, -1.0), 0.0),
                None => self.arm(i, shoulder[i], Vec3::new(0.13 * x, 0.125, 0.29) * s, Vec3::new(0.8 * x, -0.5, -0.5), 0.9),
            }
        });
        if let Some((from, way)) = gun {
            let i = self.armed;
            let x = SIDE[i];
            let (mut grip, mut way) = if n.doing == Doing::Reload {
                (chest + Vec3::new(0.05 * x, 0.02, 0.33) * s, Vec3::new(-0.35 * x, 0.55, 0.75).normalize())
            } else {
                // To the side and back the arm goes along the shot, but stays outside.
                let turn = way.x.atan2(way.z).abs();
                let window = from.x.abs() > 0.3;
                let mut along = shoulder[i] + way * 0.50 * s;
                if window {
                    along = Vec3::new(along.x.abs().max(from.x.abs()) * x, from.y + 0.2 * way.y, along.z.min(from.z));
                }
                let share = smooth((turn - 1.1) / 0.9);
                (from.lerp(along, share) - way * self.recoil.x * 0.10, way)
            };
            let long = (f.upper + f.fore) * 0.985;
            if n.doing != Doing::Reload {
                // Off the seat a little when the window is far.
                let miss = grip - way * f.palm * 0.62 - shoulder[i];
                hips = (miss - miss.clamp_length_max(long)).clamp_length_max(0.20 * s);
                way = Quat::from_axis_angle(Vec3::Y.cross(way).normalize_or(Vec3::X), -0.8 * self.recoil.x) * way;
            }
            grip -= hips;
            let mut arm = self.arm(i, shoulder[i], grip - way * f.palm * 0.62, Vec3::new(0.8 * x, -0.55, -0.5), 0.0);
            arm.hand = gun_hand(way, Vec3::Y);
            arms[i] = arm;
            let k = 1 - i;
            if n.doing == Doing::Reload {
                // The other hand brings the rounds up from below.
                let brings = Vec3::new(0.0, -0.10 - 0.09 * (self.t * 7.0).sin().abs(), -0.02) * s;
                arms[k] = self.arm(k, shoulder[k], grip + brings, Vec3::new(-0.8 * x, -1.0, -0.2), -0.6);
            } else if let Some(grips) = holds {
                let wheel = grips[k] - hips;
                let wrist = wheel - (wheel - shoulder[k]).normalize_or(Vec3::Z) * f.palm * 0.62;
                arms[k] = self.arm(k, shoulder[k], wrist, Vec3::new(-0.55 * x, -1.0, -0.1), 0.6);
            }
        }
        let floor = Quat::from_mat3a(&inverse.matrix3) * seat.turn;
        for (i, arm) in arms.into_iter().enumerate() {
            let x = SIDE[i];
            (whole[ARM[i]], whole[ARM[i] + 1], whole[ARM[i] + 2]) = (arm.upper, arm.lower, arm.hand);
            let joint = hips + whole[HIPS] * f.joint[LEG[i]];
            let ankle = to(seat.feet[i]) + floor * Vec3::Y * f.ankle;
            let knee = match seat.perch {
                Perch::Stand => Vec3::new(0.15 * x, 0.1, 1.0),
                Perch::Astride => Vec3::new(0.75 * x, 0.6, 0.9),
                _ => Vec3::new(0.18 * x, 1.0, 0.55),
            };
            let r = reach(joint, ankle, f.thigh, f.shin, knee, -1.0);
            (whole[LEG[i]], whole[LEG[i] + 1]) = (r.upper, r.lower);
            // Pedals and stretchers are steeper than the floor.
            let up = if rows {
                -0.5
            } else if seat.lean < -0.1 {
                -0.12
            } else {
                0.0
            };
            whole[LEG[i] + 2] = floor * turned(up, 0.12 * x, 0.0);
        }
        Pose::from_whole(hips, &whole)
    }

    // ---- drawing --------------------------------------------------------------------------------------------------------

    fn tool_place(&self) -> Affine3A {
        let hand = self.bones[ARM[self.armed] + 2];
        let palm = Vec3::NEG_Y * self.grasp(self.armed);
        let turn = if self.hold().is_some_and(Hold::gun) { Quat::from_rotation_x(FRAC_PI_2) } else { Quat::IDENTITY };
        hand * Affine3A::from_rotation_translation(turn, palm)
    }

    /// The end of the barrel in the world, for the flash.
    pub fn muzzle(&self) -> Option<Vec3> {
        let (_, prop) = self.tool.as_ref()?;
        prop.hold.gun().then(|| self.tool_place().transform_point3(prop.tip) + self.moved_to_the_eye())
    }

    /// Where a thing held in hand `i` is, in the world: the hand closed round its middle, as a tool is. It moves with the arm, the crouch and
    /// the fall, so whatever hangs from a hand goes with it.
    pub fn held_place(&self, i: usize) -> Affine3A {
        self.bones[ARM[i] + 2] * Affine3A::from_translation(Vec3::NEG_Y * self.grasp(i))
    }

    pub fn draw(&self, near: bool, out: &mut Batch) {
        let fists = self.own.and_then(|_| self.closed());
        let own = self.own.and(fists.as_ref().map(|f| f.0).or(self.headless.as_ref()));
        let shape = own.unwrap_or(if near { &self.near } else { &self.far });
        let first = out.positions.len();
        let mut skin: [Affine3A; BONES] = std::array::from_fn(|i| self.bones[i] * Affine3A::from_translation(-self.frame.rest[i]));
        if near {
            for (arm, g) in ARM.into_iter().zip(self.grip) {
                // A fist is a hand made shorter and thicker.
                let hand = arm + 2;
                let squeeze = Affine3A::from_scale(Vec3::new(1.0 + 0.30 * g, 1.0 - 0.38 * g, 1.0 + 0.10 * g));
                skin[hand] = self.bones[hand] * squeeze * Affine3A::from_translation(-self.frame.rest[hand]);
            }
        }
        out.skinned(shape, &skin);
        let lids = if self.limp.as_ref().is_some_and(Limp::faints) { 2.0 } else { eyes::lids(self.life) };
        eyes::corners(shape, lids).for_each(|(i, uv)| out.uvs[first + i] = uv);
        if near
            && own.is_none()
            && let Some(gear) = &self.gear
        {
            out.skinned(&gear[usize::from(self.swim.under())], &skin);
        }
        if near && let Some((_, prop)) = &self.tool {
            out.stiff(&prop.shape, &self.tool_place());
        }
        for thing in &self.things {
            let shape = if near { Some(&thing.near) } else { thing.far.as_ref() };
            if let Some(shape) = shape {
                out.stiff(shape, &self.thing_place(thing.on));
            }
        }
        if let Some((c, shape)) = &self.parcel {
            out.stiff(shape, &self.parcel_place(c.size));
        }
        if own.is_some() {
            let by = self.moved_to_the_eye();
            out.positions[first..].iter_mut().for_each(|p| *p = (Vec3::from(*p) + by).to_array());
        }
        // They are where what they hold is.
        for (fist, at) in fists.iter().flat_map(|f| &f.1) {
            out.stiff(fist, at);
        }
        if self.floor > f32::MIN {
            let (at, ahead, half) = match &self.limp {
                Some(limp) => (limp.middle(), limp.along().xz().normalize_or(Vec2::Y), Vec2::new(0.42, 0.85)),
                None => (Vec3::from(self.bones[HIPS].translation), Vec2::Y, Vec2::splat(0.475)),
            };
            let high = (at.y - self.floor - 1.0).max(0.0);
            out.blob(at.with_y(self.floor + 0.028), ahead, half * self.frame.size / (1.0 + 0.6 * high));
        }
    }
}

enum Striker {
    Fist(usize),
    Foot,
    Tool(f32),
}

#[cfg(test)]
mod glance_tests {
    use super::*;

    #[test]
    fn the_head_turns_towards_the_place_it_looks_at_and_no_further_than_a_neck() {
        let from = Vec3::new(2.0, 1.6, -3.0);
        // Facing south (yaw 0 looks along +z): a place to the east (+x) is a turn of +90 degrees.
        let east = Vec3::new(5.0, 1.6, -3.0);
        // Ninety degrees is more than a neck turns: the head stops at the limit, on the right side.
        let turn = glance_turn(east, from, 0.0);
        assert!((turn - NECK_TURN).abs() < 1e-6, "{turn}");
        let ahead = Quat::from_rotation_y(turn) * Vec3::Z;
        assert!(ahead.x > 0.9 && ahead.z > 0.0, "{ahead:?}");
        // A place a little way round is reached in full.
        let near = glance_turn(from + Vec3::new(0.5, 0.0, 0.5), from, 0.0);
        assert!(near > 0.0 && near < NECK_TURN, "{near}");
        // Straight behind is more than a neck turns: it stops at the limit.
        let behind = glance_turn(Vec3::new(2.0, 1.6, -9.0), from, 0.0);
        assert!(behind.abs() <= NECK_TURN + 1e-6, "{behind}");
        // Facing east already (yaw = 90 degrees), the same place is straight ahead.
        assert!(glance_turn(east, from, FRAC_PI_2).abs() < 1e-3);
    }
}

#[cfg(test)]
mod hands_tests {
    use super::*;
    use crate::looks::{Kind, Looks};
    use oc_city::collide::World;

    fn hold(figure: &mut Figure, solids: &World, wields: &str) {
        figure.update(&Now {
            at: Vec3::ZERO,
            yaw: 0.0,
            velocity: Vec3::ZERO,
            doing: Doing::Move,
            wields,
            crouch: false,
            lean: 0.0,
            seat: None,
            gun: None,
            water: None,
            load: None,
            pulled: None,
            target: None,
            own: None,
            dt: 1.0 / 60.0,
            solids,
            cars: &[],
        });
    }

    #[test]
    fn empty_hands_after_a_thrown_bottle_hold_nothing_and_not_a_grey_box() {
        let solids = World::default();
        let mut figure = Figure::new(Looks::new(Kind::Civilian, 3), 3.0);
        hold(&mut figure, &solids, "firebottle");
        assert!(figure.tool.is_some(), "the bottle is in the hand");
        hold(&mut figure, &solids, "");
        assert!(figure.tool.is_none(), "bare hands must not hold the unknown box, got {:?}", figure.tool.as_ref().map(|t| &t.0));
        hold(&mut figure, &solids, "pistol");
        assert!(figure.tool.is_some(), "a new weapon is in the hand again");
    }

    fn stand(figure: &mut Figure, solids: &World, crouch: bool) {
        for _ in 0..40 {
            figure.update(&Now {
                at: Vec3::ZERO,
                yaw: 0.0,
                velocity: Vec3::ZERO,
                doing: Doing::Move,
                wields: "",
                crouch,
                lean: 0.0,
                seat: None,
                gun: None,
                water: None,
                load: None,
                pulled: None,
                target: None,
                own: None,
                dt: 1.0 / 60.0,
                solids,
                cars: &[],
            });
        }
    }

    #[test]
    fn a_torch_in_the_left_hand_goes_down_when_they_crouch() {
        let solids = World::default();
        let mut figure = Figure::new(Looks::new(Kind::Civilian, 3), 3.0);
        stand(&mut figure, &solids, false);
        let up = figure.held_place(0).translation;
        assert!((0.5..1.2).contains(&up.y), "held at the height of a hanging hand: {up}");
        stand(&mut figure, &solids, true);
        let down = figure.held_place(0).translation;
        assert!(up.y - down.y > 0.15, "crouching, the hand with the torch goes down: {up} -> {down}");
    }
}
