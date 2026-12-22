//! How aircraft fly, roll and float: an arcade simulation in fixed steps.
//!
//! The sticks ask for attitudes, not for forces: let go and the machine levels itself, a helicopter comes to a hover and holds its
//! height, a plane flies on straight. Forces are honest enough that speed, weight, wind and stalls matter.

use crate::{
    GRAVITY,
    land::Land,
    spec::{Kind, Spec},
};
use glam::{EulerRot, Quat, Vec2, Vec3, Vec3Swizzles};

/// What the pilot does. All from -1 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    /// 1 pushes the nose down: a helicopter flies forward, a plane dives.
    pub nose: f32,
    /// 1 leans left.
    pub bank: f32,
    /// 1 turns left: pedals, rudder, and the wheels on the ground.
    pub yaw: f32,
    /// Helicopter: climb or sink, 0 holds the height. Plane: moves the throttle lever; pulling it at idle on the ground brakes.
    pub lift: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Wheels, skids or floats.
    Gear,
    Hull,
    Rotor,
}

/// Something touched too hard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub part: Part,
    /// Metres a second into the obstacle.
    pub speed: f32,
    pub at: Vec3,
}

/// Legs and floats take this much without harm, m/s.
pub const SOFT_LANDING: f32 = 4.0;
/// A helicopter leans this far with the stick at its end.
pub(crate) const LEAN: Vec2 = Vec2::new(0.3, 0.45);
/// The angle at which a wing stalls, and the angle at which it stops lifting, radians.
const STALL_ANGLE: f32 = 0.26;
const NO_LIFT: f32 = -0.06;
/// The rotor's greatest pull at full turns, in weights.
const ROTOR_PULL: f32 = 1.55;
/// How hard the wind pushes the side of a helicopter, 1/s.
const SIDE_WIND: f32 = 0.12;
/// How far the legs give under the weight, metres.
const GIVE: f32 = 0.06;

/// One aircraft in motion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Craft {
    /// The model's origin: between the wheels.
    pub at: Vec3,
    pub turn: Quat,
    /// Of the centre of mass.
    pub velocity: Vec3,
    /// Radians a second about the own axes: nose down, left turn, right side down.
    pub spin: Vec3,
    /// Plane: the throttle lever, 0 to 1. Helicopter: how hard the rotor pulls, in weights.
    pub lever: f32,
    /// How fast rotor or propeller turns, 0 to 1.
    pub rotor: f32,
    /// Somebody keeps the engine running.
    pub engine: bool,
    /// What the engine can still give, 0 to 1. Set by whoever counts the damage.
    pub power: f32,
    /// The state of the rotor blades, 0 to 1. At 0 they are gone.
    pub blades: f32,
    pub flaps: f32,
    pub stalled: bool,
    /// On wheels, skids or floats.
    pub touching: bool,
    /// On the water.
    pub afloat: bool,
    /// Seconds in the water without floats.
    pub soaked: f32,
    /// The last sticks, for the drawn rudders.
    pub sticks: Controls,
    /// Until the blades can be hurt again.
    pub(crate) spare: f32,
}

fn clamp1(v: f32) -> f32 {
    v.clamp(-1.0, 1.0)
}

/// Lift by the angle of attack, 1 just before the stall.
fn wing(angle: f32) -> f32 {
    let n = (angle - NO_LIFT) / (STALL_ANGLE - NO_LIFT);
    if n > 1.0 {
        let over = angle - STALL_ANGLE;
        (1.0 - over * 2.8).max(0.62 * (1.0 - over / 1.35)).max(0.0)
    } else if n < -0.75 {
        (-0.75 - (n + 0.75) * 0.5).min(0.0)
    } else {
        n
    }
}

impl Spec {
    /// The drag of a helicopter at a speed, m/s²: at top speed as much as the greatest lean pulls.
    fn heli_drag(&self, v: f32) -> f32 {
        let r = v / self.top_speed;
        GRAVITY * LEAN.x.tan() * (0.35 * r + 0.65 * r * r)
    }
    /// The sticks, forward and to the left, that keep a helicopter moving through the air like this. `air` is along its nose and to
    /// its left.
    pub fn hold(&self, air: Vec2) -> Vec2 {
        let drag = air * (self.heli_drag(air.length()) / air.length().max(0.01)) + Vec2::Y * air.y * SIDE_WIND;
        Vec2::new((drag.x / GRAVITY).atan() / LEAN.x, (drag.y / GRAVITY).atan() / LEAN.y)
    }
    /// The push of a plane's propeller at rest, m/s²: enough for its climb.
    pub fn thrust(&self) -> f32 {
        let v = 1.4 * self.stall();
        (self.climb * GRAVITY / v + 0.7) / (1.0 - 0.45 * v / self.top_speed)
    }
    fn plane_drag(&self) -> f32 {
        let top = self.top_speed;
        ((0.55 * self.thrust() - 0.6 * (self.stall() / top).powi(2)) / (top * top)).max(1.0e-4)
    }
}

impl Craft {
    /// Parked, with everything off.
    pub fn new(at: Vec3, yaw: f32) -> Craft {
        Craft {
            at,
            turn: Quat::from_rotation_y(yaw),
            velocity: Vec3::ZERO,
            spin: Vec3::ZERO,
            lever: 0.0,
            rotor: 0.0,
            engine: false,
            power: 1.0,
            blades: 1.0,
            flaps: 0.0,
            stalled: false,
            touching: true,
            afloat: false,
            soaked: 0.0,
            sticks: Controls::default(),
            spare: 0.0,
        }
    }

    /// Already flying, for the police and for tests.
    pub fn flying(spec: &Spec, at: Vec3, yaw: f32, speed: f32) -> Craft {
        let mut c = Craft::new(at, yaw);
        c.velocity = c.turn * Vec3::Z * speed;
        (c.engine, c.rotor, c.touching) = (true, 1.0, false);
        c.lever = if spec.is_heli() { 1.0 } else { 0.7 };
        c
    }

    pub fn nose(&self) -> Vec3 {
        self.turn * Vec3::Z
    }
    pub fn left(&self) -> Vec3 {
        self.turn * Vec3::X
    }
    pub fn up(&self) -> Vec3 {
        self.turn * Vec3::Y
    }
    pub fn yaw(&self) -> f32 {
        // Straight up or down the belly tells the way.
        let n = self.nose();
        let n = if n.y.abs() < 0.98 { n } else { self.up() * -n.y.signum() };
        n.x.atan2(n.z)
    }
    /// How far the nose is under the horizon, and how far the right side is down.
    pub fn attitude(&self) -> (f32, f32) {
        let (n, l, u) = (self.nose(), self.left(), self.up());
        ((-n.y).clamp(-1.0, 1.0).asin(), l.y.atan2(u.y))
    }
    pub fn speed(&self) -> f32 {
        self.velocity.length()
    }
    /// Metres between the wheels and the floor.
    pub fn height(&self, land: &Land) -> f32 {
        self.at.y - land.floor(self.at.xz(), self.at.y + 1.0).height
    }
    /// The stall speed with the flaps as they are.
    pub fn stall_speed(&self, spec: &Spec) -> f32 {
        spec.stall() * (1.0 - 0.15 * self.flaps)
    }
    /// The horn sounds: too slow to stay up for long.
    pub fn stall_warning(&self, spec: &Spec) -> bool {
        !spec.is_heli() && !self.touching && (self.stalled || self.speed() < self.stall_speed(spec) * 1.12)
    }
    /// Lying on its side or its back.
    pub fn toppled(&self) -> bool {
        self.up().y < 0.55 && self.speed() < 2.0
    }

    /// One fixed step. Returns what it ran into.
    pub fn step(&mut self, spec: &Spec, sticks: Controls, land: &Land, dt: f32) -> Vec<Hit> {
        let before = *self;
        self.sticks = Controls { nose: clamp1(sticks.nose), bank: clamp1(sticks.bank), yaw: clamp1(sticks.yaw), lift: clamp1(sticks.lift) };
        self.spare = (self.spare - dt).max(0.0);
        self.turn_blades(spec, dt);
        let height = self.height(land);
        let wind = Vec3::new(land.wind.x, 0.0, land.wind.y) * (height / 12.0).clamp(0.0, 1.0);
        let air = self.velocity - wind;
        let (mut push, want, grip) =
            if spec.is_heli() { self.rotor_forces(spec, air, height, dt) } else { self.wing_forces(spec, air, height, dt) };
        push += land.push_back(self.at, self.speed()) - Vec3::Y * GRAVITY;
        self.velocity += push * dt;
        let round = Quat::from_rotation_y(land.turn_back(self.at, self.velocity.xz()) * dt);
        (self.velocity, self.turn) = (round * self.velocity, round * self.turn);
        self.spin += (want - self.spin) * (Vec3::splat(6.0) * grip * dt).min(Vec3::ONE);

        let mut hits = Vec::new();
        self.legs(spec, land, dt, &mut hits);
        self.swim(spec, land, dt);
        if self.at.y < land.top(self.at.xz(), spec.reach()) + spec.size.y + 0.5 {
            self.bump(spec, land, &mut hits);
        }

        self.spin = self.spin.clamp_length_max(5.0);
        self.velocity = self.velocity.clamp_length_max(90.0);
        // It turns about its centre of mass, not about its wheels.
        let heart = Vec3::Y * spec.heart();
        let mut middle = self.at + self.turn * heart + self.velocity * dt;
        let (low, high) = crate::land::SOFT;
        let edge = Vec2::splat(crate::land::RIM * 1.5);
        let kept = middle.xz().clamp(low - edge, high + edge);
        (middle.x, middle.z) = (kept.x, kept.y);
        self.turn = (self.turn * Quat::from_scaled_axis(self.spin * dt)).normalize();
        self.at = middle - self.turn * heart;
        if !(self.at.is_finite() && self.velocity.is_finite() && self.turn.is_finite() && self.spin.is_finite()) {
            *self = Craft { velocity: Vec3::ZERO, spin: Vec3::ZERO, ..before };
        }
        hits
    }

    fn turn_blades(&mut self, spec: &Spec, dt: f32) {
        let drives = self.engine && self.power > 0.05 && self.soaked < 0.5 && self.blades > 0.0;
        if drives {
            self.rotor = (self.rotor + dt / if spec.is_heli() { 4.0 } else { 1.2 }).min(1.0);
        } else if spec.is_heli() && !self.touching && self.blades > 0.0 {
            // Falling air keeps the rotor turning; pulling at it uses the turns up.
            let fed = 0.016 * (-self.velocity.y).max(0.0) - 0.02 - 0.1 * self.lever;
            self.rotor = (self.rotor + fed * dt).clamp(0.0, 1.0);
        } else {
            self.rotor = (self.rotor - dt / 6.0).max(0.0);
        }
        if self.blades <= 0.0 {
            self.rotor = 0.0;
        }
    }

    /// The push of rotor and air, the spin the sticks ask for, and how well it obeys.
    fn rotor_forces(&mut self, spec: &Spec, air: Vec3, height: f32, dt: f32) -> (Vec3, Vec3, f32) {
        let s = self.sticks;
        let (nose, left, up) = (self.nose(), self.left(), self.up());
        let (along, aside) = (air.dot(nose), air.dot(left));
        let drives = self.engine && self.power > 0.05;

        // Rotor: it pulls as much as the wished climb needs. Close to the ground it sinks gently whatever the pilot does.
        let sink = (1.2 + 0.4 * height.max(0.0)).min(if drives { spec.climb * 1.1 } else { 9.0 });
        let climb = match s.lift {
            l if !drives => -sink * (1.0 - l.max(0.0)),
            l if l < 0.0 => l * sink,
            l => l * spec.climb,
        };
        let cushion = 1.0 + 0.12 * (1.0 - height / spec.rotor_radius.unwrap_or(4.0)).clamp(0.0, 1.0);
        let most =
            ROTOR_PULL * self.rotor * self.rotor * cushion * self.blades.sqrt() * if drives { 0.35 + 0.65 * self.power } else { 1.0 };
        let mut need = (GRAVITY + (climb - self.velocity.y) * 2.5) / GRAVITY / up.y.max(0.45);
        if self.touching && s.lift <= 0.0 || up.y < 0.1 {
            need = 0.0;
        }
        self.lever += (need.clamp(0.0, most) - self.lever) * (7.0 * dt).min(1.0);
        self.lever = self.lever.min(most);

        // Sticks: with nobody at them the machine leans against its drift over the ground until it hangs still.
        let over = self.velocity;
        let (dip, roll) = self.attitude();
        let mut lean = Vec2::new(s.nose * LEAN.x, -s.bank * LEAN.y);
        let rolling = (along / 14.0).clamp(0.0, 1.0);
        if s.nose.abs() < 0.05 {
            lean.x -= (over.dot(nose) * 0.045).clamp(-0.17, 0.17);
        }
        if s.bank.abs() < 0.05 {
            // At speed the tail keeps it straight; leaning against the wind would only turn it round.
            lean.y += (over.dot(left) * 0.05).clamp(-0.2, 0.2) * (1.0 - rolling);
        }
        let turn = -GRAVITY * roll.clamp(-1.0, 1.0).tan() / along.max(8.0) * rolling + aside / along.abs().max(12.0) * 1.5 * rolling;
        let want = Vec3::new(
            ((lean.x - dip) * 3.4).clamp(-1.3, 1.3),
            s.yaw * 1.6 / (1.0 + along.abs() / 30.0) + turn,
            ((lean.y - roll) * 3.6).clamp(-1.8, 1.8),
        );
        let grip = (self.rotor * self.rotor).min(1.0) * self.blades.sqrt() * if self.touching { 0.15 } else { 1.0 };

        let v = air.length();
        let drag = if v > 0.01 { -air / v * spec.heli_drag(v) } else { Vec3::ZERO };
        // The side of the hull stands in the wind.
        let push = up * self.lever * GRAVITY + drag - left * aside * SIDE_WIND;
        (push, want, grip)
    }

    fn wing_forces(&mut self, spec: &Spec, air: Vec3, height: f32, dt: f32) -> (Vec3, Vec3, f32) {
        let s = self.sticks;
        let (nose, left, up) = (self.nose(), self.left(), self.up());
        let (along, aside, v) = (air.dot(nose), air.dot(left), air.length().max(0.01));

        self.lever = (self.lever + s.lift * 0.6 * dt).clamp(0.0, 1.0);
        let slow = v < spec.stall() * 1.6;
        self.flaps = (self.flaps + if slow { 0.5 } else { -0.4 } * dt).clamp(0.0, 1.0);
        let stall = self.stall_speed(spec);

        let angle = if v > 1.0 { (-air.dot(up)).atan2(along) } else { 0.0 };
        self.stalled = !self.touching && angle > STALL_ANGLE;
        let load = (wing(angle) * (v / stall).powi(2)).clamp(-3.0, 5.0);
        let way = air / v;
        let lift = way.cross(left).normalize_or_zero() * load * GRAVITY;
        let thrust = spec.thrust() * self.lever * self.rotor * self.rotor * self.power * (1.0 - 0.45 * along.max(0.0) / spec.top_speed);
        let mut drag = spec.plane_drag() * v * v * (1.0 + 0.5 * self.flaps) + 0.6 * load * load * (stall / v.max(stall * 0.5)).powi(2);
        if self.stalled {
            drag += 2.5 * (v / stall).powi(2).min(2.0);
        }
        let push = lift + nose * thrust - way * drag.min(25.0) - left * aside * (0.05 * v).min(12.0);

        // Pitch: the stick asks for weight on the wings, and the tail finds the angle that gives it.
        let (_, roll) = self.attitude();
        let pull = -s.nose;
        let path = (self.velocity.y / v.max(3.0)).clamp(-1.0, 1.0).asin();
        let mut weight = if roll.abs() < 1.25 { (1.0 / roll.cos()).min(2.2) } else { 1.0 };
        if pull.abs() < 0.05 {
            // Hands off: level at half throttle, a gentle glide at idle, a gentle climb at full.
            let aim = if self.lever < 0.5 { -0.1 * (1.0 - self.lever * 2.0) } else { 0.12 * (self.lever - 0.5) };
            weight += ((aim - path) * 2.2).clamp(-0.6, 0.6);
        } else {
            weight += pull * if pull > 0.0 { 1.8 } else { 1.4 };
        }
        if height < 5.0 && self.velocity.y < -1.5 && !self.touching {
            // The ground's cushion helps with the flare.
            weight += (-self.velocity.y - 1.5) * 0.25;
        }
        let q = (v / stall).powi(2).max(0.05);
        // Only a stick at its end takes the wing past its limit.
        let most = if pull > 0.9 { STALL_ANGLE * 1.45 } else { STALL_ANGLE * 0.82 };
        let mut goal = (NO_LIFT + weight / q * (STALL_ANGLE - NO_LIFT)).clamp(-0.2, most);
        if self.touching && pull <= 0.05 {
            goal = 0.0;
        }
        // The slower the air, the less the tail can do.
        let hold = if self.touching { 1.0 } else { (v / stall).powi(2).min(1.0) };
        let mut rise = (goal - angle) * 4.0 * hold + GRAVITY * (load - path.cos() * roll.cos()) / v.max(8.0);
        let mut wing_drop = 0.0;
        if self.stalled {
            // The nose falls by itself, the slower the more.
            rise -= 0.5 + 0.9 * (1.0 - v / stall).max(0.0);
            wing_drop = 0.35;
        }

        // Roll: a leaning angle for the tame ones, a rolling speed for the stunt plane.
        let wild = spec.id == "swift_stunt";
        let mut rolling = if s.bank.abs() < 0.05 {
            (-roll * 1.3).clamp(-0.8, 0.8)
        } else if wild {
            -s.bank * 2.6
        } else {
            ((-s.bank * 1.05 - roll) * 3.0).clamp(-1.5, 1.5)
        };
        rolling += wing_drop;

        let mut yawing = aside / v.max(8.0) * 3.0 - GRAVITY * roll.sin() * up.y.abs() / v.max(8.0) + s.yaw * 0.5;
        let mut grip = (v / stall).powi(2).clamp(0.12, 1.0);
        if self.touching {
            let steer = clamp1(s.yaw + s.bank);
            let along = self.velocity.dot(nose);
            let floats = if self.afloat { 0.25 * self.lever } else { 0.0 };
            yawing = steer * ((along.abs() * 0.3).min(0.8) / (1.0 + along.abs() / 14.0) + floats) * if along < -0.2 { -1.0 } else { 1.0 };
            // The legs keep it level while it is slow.
            (rise, rolling) = (rise * grip * f32::from(pull > 0.05), -roll * grip * 2.0);
            grip = 1.0;
            // Pitch and roll belong to the legs until the wings carry.
            let own = ((v / stall - 0.75) * 4.0).clamp(0.0, 1.0);
            return (push, Vec3::new(lerp(self.spin.x, -rise, own), yawing, lerp(self.spin.z, rolling, own)), grip);
        }
        (push, Vec3::new((-rise).clamp(-1.7, 1.7), yawing.clamp(-1.6, 1.6), rolling), grip)
    }

    /// Wheels, skids and floats: springs under the hull, and what the ground does to the speed.
    fn legs(&mut self, spec: &Spec, land: &Land, dt: f32, hits: &mut Vec<Hit>) {
        let n = spec.gear.len() as f32;
        let floats = spec.kind == Kind::Seaplane;
        let heart = Vec3::Y * spec.heart();
        let middle = self.at + self.turn * heart;
        let gyration = spec.gyration();
        let was = self.touching;
        let (mut push, mut twist, mut deepest) = (Vec3::ZERO, Vec3::ZERO, 0.0f32);
        let (mut touches, mut wet) = (0, 0);
        let mut worst: Option<(f32, Vec3)> = None;
        for g in &spec.gear {
            let arm = *g - heart;
            let p = middle + self.turn * arm;
            let floor = land.floor(p.xz(), p.y + 1.0);
            if floor.water && !floats {
                continue;
            }
            let deep = floor.height - p.y;
            if deep <= 0.0 {
                continue;
            }
            touches += 1;
            wet += i32::from(floor.water);
            let sinking = (self.velocity + self.turn * self.spin.cross(arm)).y;
            // At rest the legs give a little, and floats lie as deep as they are drawn.
            let give = if floor.water { (-g.y).max(0.15) } else { GIVE };
            let stiff = GRAVITY / (n * give);
            let damp = 1.5 * (GRAVITY / give).sqrt() / n;
            let up = (stiff * deep - damp * sinking).clamp(0.0, 14.0 * GRAVITY / n);
            push.y += up;
            twist += arm.cross(self.turn.inverse() * Vec3::Y * up) / gyration;
            if !floor.water {
                deepest = deepest.max(deep);
            }
            if !was && -sinking > SOFT_LANDING && worst.is_none_or(|w| -sinking > w.0) {
                worst = Some((-sinking, p));
            }
        }
        if let Some((speed, at)) = worst {
            hits.push(Hit { part: Part::Gear, speed, at });
        }
        self.touching = touches > 0;
        self.afloat = wet > 0;
        if touches == 0 {
            return;
        }
        self.velocity += push * dt;
        self.spin += twist * dt;
        if deepest > 0.3 {
            self.at.y += deepest - 0.3;
            self.velocity.y = self.velocity.y.max(0.0);
        }

        // Along and across the ground. The weight that is still on the legs rubs.
        let weight = (push.y / GRAVITY).clamp(0.0, 1.5);
        let nose = flat_way(self.nose());
        let side = Vec3::new(nose.z, 0.0, -nose.x);
        let (along, aside) = (self.velocity.dot(nose), self.velocity.dot(side));
        let idle = self.lever <= 0.01;
        let (roll, slide) = if self.afloat {
            // Water holds a slow hull and lets a fast one skim over it.
            (0.25 * along.abs().min(4.0) + 0.012 * along * along / (1.0 + along.abs() * 0.12), 2.0 + aside.abs() * 1.5)
        } else if spec.is_heli() || floats {
            (GRAVITY * 0.7, GRAVITY * 0.8)
        } else if self.sticks.lift < 0.0 && idle || !self.engine {
            (GRAVITY * 0.55, GRAVITY * 0.9)
        } else {
            (GRAVITY * 0.02, GRAVITY * 0.9)
        };
        let slower = |v: f32, by: f32| v - v.clamp(-by * weight * dt, by * weight * dt);
        let mut along_now = slower(along, roll);
        // Ground crew nobody sees: at a stand the brake pushes a plane back, so that it never sticks at a wall.
        if !spec.is_heli() && self.engine && idle && self.sticks.lift < -0.5 && along < 0.4 {
            along_now = (along - 1.2 * dt).max(-1.6);
        }
        self.velocity += nose * (along_now - along) + side * (slower(aside, slide) - aside);
        if spec.is_heli() || !self.engine {
            self.spin.y -= self.spin.y * (4.0 * weight * dt).min(1.0);
        }
    }

    /// Without floats the water takes it.
    fn swim(&mut self, spec: &Spec, land: &Land, dt: f32) {
        let floor = land.floor(self.at.xz(), self.at.y + 3.0);
        let deep = floor.height - self.at.y;
        if !floor.water || spec.kind == Kind::Seaplane && deep < spec.size.y * 0.3 || deep <= 0.0 {
            return;
        }
        self.soaked += dt;
        let under = (deep / (spec.size.y * 0.4)).clamp(0.0, 1.0);
        // It lies on the water for a while, then it goes down.
        let floats = if self.soaked < 8.0 { 1.25 } else { 0.93 };
        self.velocity.y += GRAVITY * under * floats * dt;
        self.velocity -= self.velocity * (2.2 * under * dt).min(1.0);
        self.spin -= self.spin * (2.5 * under * dt).min(1.0);
        if self.at.y < floor.height - 9.0 {
            (self.velocity, self.spin) = (Vec3::ZERO, Vec3::ZERO);
            self.at.y = floor.height - 9.0;
        }
    }

    /// The hull and the rotor against walls and roofs.
    fn bump(&mut self, spec: &Spec, land: &Land, hits: &mut Vec<Hit>) {
        let heart = Vec3::Y * spec.heart();
        let mut worst: Option<Hit> = None;
        let mut out = Vec3::ZERO;
        let blades = spec.rotor_radius.filter(|_| self.rotor > 0.25).unwrap_or(0.0);
        let rotor = (0..8).filter(|_| blades > 0.0).map(|i| {
            let way = Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4) * blades * 0.92;
            (Part::Rotor, Vec3::new(way.x, spec.size.y, way.y))
        });
        for (part, own) in spec.corners().map(|c| (Part::Hull, c)).chain(rotor) {
            let arm = own - heart;
            let middle = self.at + self.turn * heart;
            let p = middle + self.turn * arm;
            let floor = land.floor(p.xz(), p.y + 0.6);
            let (normal, depth) = if !floor.water && floor.height > p.y {
                (Vec3::Y, floor.height - p.y)
            } else {
                let (free, way) = land.solids.slide(p.xz(), 0.1, p.y - 0.05, p.y + 0.05);
                let Some(way) = way else { continue };
                (Vec3::new(way.x, 0.0, way.y).normalize_or(Vec3::Y), free.distance(p.xz()))
            };
            if depth > out.length() {
                out = normal * depth.min(0.6);
            }
            let moving = self.velocity + self.turn * self.spin.cross(arm);
            let into = -moving.dot(normal);
            if part == Part::Rotor {
                if self.spare <= 0.0 {
                    (self.spare, self.blades) = (0.5, (self.blades - 0.3 - into.max(0.0) * 0.03).max(0.0));
                    hits.push(Hit { part, speed: into.max(3.0), at: p });
                }
                if into > -2.0 {
                    self.velocity += normal * (into + 2.0);
                }
                continue;
            }
            if into <= 0.0 {
                continue;
            }
            let local = self.turn.inverse() * normal;
            let lever = arm.cross(local) / spec.gyration();
            let blow = 1.1 * into / (1.0 + arm.cross(local).dot(lever));
            self.velocity += normal * blow;
            self.spin += lever * blow;
            let scrape = moving + normal * into;
            self.velocity -= scrape.clamp_length_max((0.3 * blow).min(scrape.length()));
            if worst.is_none_or(|w| into > w.speed) {
                worst = Some(Hit { part, speed: into, at: p });
            }
        }
        self.at += out;
        hits.extend(worst);
    }

    /// The turn for a figure or a drawing that only knows yaw, dip and roll.
    pub fn angles(&self) -> (f32, f32, f32) {
        self.turn.to_euler(EulerRot::YXZ)
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn flat_way(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z).normalize_or(Vec3::Z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{STEP, spec::IDS};
    use oc_city::collide::{Kind as Solid, Obb, World};

    const CALM: Vec2 = Vec2::ZERO;

    /// Flies for some seconds and hands every step to `look`.
    fn go(c: &mut Craft, spec: &Spec, land: &Land, seconds: f32, mut sticks: impl FnMut(&Craft) -> Controls) -> Vec<Hit> {
        let mut hits = Vec::new();
        for _ in 0..(seconds / STEP) as usize {
            let s = sticks(c);
            hits.extend(c.step(spec, s, land, STEP));
        }
        hits
    }

    fn started(at: Vec3) -> Craft {
        Craft { engine: true, ..Craft::new(at, 0.0) }
    }

    #[test]
    fn a_helicopter_takes_off_hovers_and_lands() {
        let world = World::default();
        let land = Land { solids: &world, wind: Vec2::new(4.0, 2.0) };
        for id in ["kestrel_heli", "osprey_heli"] {
            let spec = Spec::built_in(id);
            let mut c = started(Vec3::ZERO);
            go(&mut c, &spec, &land, 1.5, |_| Controls { lift: 1.0, ..Default::default() });
            assert!(c.at.y < 0.3, "{id} must first spin up: {c:?}");
            go(&mut c, &spec, &land, 7.0, |_| Controls { lift: 1.0, ..Default::default() });
            assert!(c.at.y > 15.0, "{id} climbs: {c:?}");
            go(&mut c, &spec, &land, 3.0, |_| Controls::default());
            let high = c.at;
            go(&mut c, &spec, &land, 8.0, |_| Controls::default());
            // The wind may carry it a little, but it keeps its height and hangs level.
            assert!((c.at.y - high.y).abs() < 1.0 && c.speed() < 1.5 && c.up().y > 0.98, "{id} hovers: {high} {c:?}");
            go(&mut c, &spec, &land, 15.0, |_| Controls { nose: 1.0, ..Default::default() });
            assert!(c.velocity.xz().dot(c.nose().xz().normalize()) > spec.cruise, "{id} flies forward: {c:?}");
            go(&mut c, &spec, &land, 20.0, |_| Controls::default());
            assert!(c.speed() < 2.5, "{id} stops by itself: {c:?}");
            let hits = go(&mut c, &spec, &land, 40.0, |_| Controls { lift: -1.0, ..Default::default() });
            assert!(c.touching && hits.is_empty() && c.speed() < 0.2 && c.at.y.abs() < 0.2, "{id} lands softly: {hits:?} {c:?}");
        }
    }

    /// The pilot of a take-off: full throttle, and pull when it is fast enough.
    fn depart(c: &Craft, spec: &Spec) -> Controls {
        let pull = c.speed() > c.stall_speed(spec) * 1.1 && c.attitude().0 > -0.2;
        Controls { lift: 1.0, nose: if pull { -0.45 } else { 0.0 }, ..Default::default() }
    }

    #[test]
    fn every_plane_leaves_the_short_runway_and_flies_on_by_itself() {
        let world = World::default();
        for id in IDS {
            let spec = Spec::built_in(id);
            if spec.is_heli() {
                continue;
            }
            let on_sea = spec.kind == Kind::Seaplane;
            // Room for a fast one to fly on for a while.
            let from = Vec3::new(if on_sea { 700.0 } else { 0.0 }, if on_sea { crate::land::SEA } else { 0.0 }, -1250.0);
            for wind in [CALM, Vec2::new(5.0, 0.0)] {
                let land = Land { solids: &world, wind };
                let mut c = started(from);
                let mut off = None;
                go(&mut c, &spec, &land, 25.0, |c| {
                    if off.is_none() && !c.touching && c.height(&land) > 2.0 {
                        off = Some(c.at.distance(from));
                    }
                    if c.at.y < from.y + 40.0 { depart(c, &spec) } else { Controls::default() }
                });
                let run = off.unwrap_or(f32::MAX);
                assert!((15.0..260.0).contains(&run), "{id} needs {run} m: {c:?}");
                c.lever = 0.6;
                go(&mut c, &spec, &land, 10.0, |_| Controls::default());
                let y = c.at.y;
                go(&mut c, &spec, &land, 10.0, |_| Controls::default());
                assert!((c.at.y - y).abs() < 14.0 && c.up().y > 0.95 && !c.stalled, "{id} keeps level: {y} {c:?}");
                assert!(c.speed() > spec.stall() * 1.2 && c.speed() < spec.top_speed * 1.1, "{id} speed: {c:?}");
            }
        }
    }

    #[test]
    fn a_wing_stalls_when_it_is_held_up_and_recovers_when_let_go() {
        let world = World::default();
        let land = Land { solids: &world, wind: CALM };
        for id in ["plover_plane", "courier_twin", "drift_ultralight", "swift_stunt"] {
            let spec = Spec::built_in(id);
            let mut c = Craft::flying(&spec, Vec3::Y * 220.0, 0.0, spec.cruise);
            let mut stalled = 0;
            go(&mut c, &spec, &land, 14.0, |c| {
                stalled += i32::from(c.stalled);
                Controls { nose: -1.0, lift: -1.0, ..Default::default() }
            });
            assert!(stalled > 120, "{id} never stalled: {c:?}");
            go(&mut c, &spec, &land, 7.0, |_| Controls { lift: 1.0, ..Default::default() });
            assert!(!c.stalled && c.up().y > 0.8 && c.velocity.y > -4.0 && c.at.y > 20.0, "{id} recovers: {c:?}");
        }
    }

    #[test]
    fn a_plane_turns_tight_and_lands_on_the_runway() {
        let world = World::default();
        let land = Land { solids: &world, wind: CALM };
        for id in ["plover_plane", "courier_twin", "drift_ultralight", "swift_stunt"] {
            let spec = Spec::built_in(id);
            let mut c = Craft::flying(&spec, Vec3::Y * 60.0, 0.0, spec.cruise);
            // Lean one way for a few seconds: the way it flies turns with the nose, to the left.
            let lean = if id == "swift_stunt" { 0.35 } else { 1.0 };
            go(&mut c, &spec, &land, 3.0, |c| Controls { bank: if c.attitude().1 > -0.9 { lean } else { 0.0 }, ..Default::default() });
            assert!(c.yaw() > 0.5 && c.velocity.x > 5.0, "{id} turns left: {c:?}");
            // Down with the throttle back, gently.
            let mut c = Craft::flying(&spec, Vec3::Y * 12.0, 0.0, spec.stall() * 1.35);
            c.lever = 0.0;
            let hits = go(&mut c, &spec, &land, 45.0, |c| Controls {
                lift: if c.touching { -1.0 } else { 0.0 },
                nose: if c.at.y < 3.0 && !c.touching { -0.2 } else { 0.0 },
                ..Default::default()
            });
            assert!(hits.is_empty(), "{id} lands softly: {hits:?} {c:?}");
            assert!(c.touching && c.speed() < 2.0 && c.up().y > 0.95 && c.at.z < 400.0, "{id} stops: {c:?}");
        }
    }

    #[test]
    fn a_dead_engine_is_not_the_end() {
        let world = World::default();
        let land = Land { solids: &world, wind: CALM };
        let spec = Spec::built_in("kestrel_heli");
        let mut c = Craft::flying(&spec, Vec3::Y * 90.0, 0.0, 10.0);
        c.power = 0.0;
        let hits = go(&mut c, &spec, &land, 30.0, |_| Controls::default());
        assert!(c.touching && hits.iter().all(|h| h.speed < 6.0), "the rotor carries it down: {hits:?} {c:?}");
        // Without blades it falls, and that is a hard hit.
        let mut c = Craft::flying(&spec, Vec3::Y * 90.0, 0.0, 10.0);
        c.blades = 0.0;
        let hits = go(&mut c, &spec, &land, 12.0, |_| Controls { lift: 1.0, ..Default::default() });
        assert!(hits.iter().any(|h| h.speed > 20.0), "{hits:?}");
    }

    #[test]
    fn roofs_carry_and_walls_stop() {
        let roof = Obb::new(Vec3::new(0.0, 6.0, 0.0), Vec3::new(20.0, 12.0, 20.0), 0.0, 0.0, Solid::Solid);
        let world = World::from_boxes(vec![roof]);
        let land = Land { solids: &world, wind: CALM };
        let spec = Spec::built_in("kestrel_heli");
        let mut c = Craft::flying(&spec, Vec3::new(0.0, 17.0, 0.0), 0.0, 0.0);
        let hits = go(&mut c, &spec, &land, 10.0, |_| Controls { lift: -1.0, ..Default::default() });
        assert!(c.touching && (c.at.y - 12.0).abs() < 0.2 && hits.is_empty(), "{hits:?} {c:?}");
        // Into the wall at speed: it hits, loses blades and does not come through.
        let mut c = Craft::flying(&spec, Vec3::new(0.0, 6.0, -60.0), 0.0, 25.0);
        let hits = go(&mut c, &spec, &land, 6.0, |_| Controls { nose: 1.0, ..Default::default() });
        assert!(hits.iter().any(|h| h.part == Part::Rotor) && c.blades < 0.8, "{hits:?}");
        assert!(c.at.z < -9.0, "{c:?}");
    }

    #[test]
    fn floats_lie_still_and_sail_and_others_sink() {
        let world = World::default();
        let land = Land { solids: &world, wind: Vec2::new(3.0, 0.0) };
        let spec = Spec::built_in("pelican_seaplane");
        let sea = Vec3::new(700.0, crate::land::SEA, 0.0);
        let mut c = started(sea);
        go(&mut c, &spec, &land, 6.0, |_| Controls::default());
        assert!(c.afloat && (c.at.y - sea.y).abs() < 0.15 && c.up().y > 0.99, "{c:?}");
        // Some throttle sails it like a boat, and it answers the rudder.
        go(&mut c, &spec, &land, 8.0, |c| Controls { lift: if c.lever < 0.3 { 1.0 } else { 0.0 }, bank: 1.0, ..Default::default() });
        assert!(c.afloat && c.speed() > 1.0 && c.speed() < 13.0 && c.yaw().abs() > 0.4, "{c:?}");
        let heli = Spec::built_in("kestrel_heli");
        let mut c = started(sea);
        go(&mut c, &heli, &land, 5.0, |_| Controls::default());
        assert!(c.at.y > sea.y - heli.size.y, "it lies on the water first: {c:?}");
        go(&mut c, &heli, &land, 30.0, |_| Controls { lift: 1.0, ..Default::default() });
        assert!(c.at.y < sea.y - 4.0 && c.rotor < 0.1, "then it sinks: {c:?}");
    }

    #[test]
    fn wild_sticks_never_break_the_numbers() {
        let boxes = (0..30).map(|i| {
            let at = Vec3::new((i % 6) as f32 * 40.0 - 100.0, 8.0, (i / 6) as f32 * 40.0 - 80.0);
            Obb::new(at, Vec3::new(14.0, 16.0, 14.0), i as f32 * 0.3, 0.0, Solid::Solid)
        });
        let world = World::from_boxes(boxes.collect());
        let land = Land { solids: &world, wind: Vec2::new(-9.0, 6.0) };
        let mut dice = 7u32;
        let mut chance = move || {
            dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (dice >> 16) as f32 / 32768.0 - 1.0
        };
        for id in IDS {
            let spec = Spec::built_in(id);
            let mut c = Craft::flying(&spec, Vec3::new(-20.0, 30.0, -60.0), 1.0, 20.0);
            let mut s = Controls::default();
            for i in 0..(40.0 / STEP) as usize {
                if i % 40 == 0 {
                    s = Controls { nose: chance() * 2.0, bank: chance() * 2.0, yaw: chance() * 2.0, lift: chance() * 2.0 };
                }
                c.step(&spec, s, &land, STEP);
                assert!(c.at.is_finite() && c.turn.is_normalized() && c.speed() <= 90.1, "{id} {i}: {c:?}");
                assert!(c.at.y > -14.0 && c.at.y < 500.0, "{id} {i}: {c:?}");
            }
        }
    }
}
