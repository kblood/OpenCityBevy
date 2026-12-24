//! Riding a motorbike or a bicycle, one fixed step at a time: our two-wheel kit in the ground plane.
//!
//! The bike balances by steering. A wish to lean left first turns the bars a little to the right (countersteer), the tyres push
//! the wheels out from under the rider, and the lean settles where the turn holds it up. Load moves between the wheels under
//! throttle and brakes, so a hard launch lifts the front and hard braking the rear. A slide, too much lean, a looped wheelie or
//! a wall throws the rider ([`Bike::fall`]), and the bike lies down and scrapes to a stop.
//! [`aids`] stands between all-or-nothing keys and the tyres, as a practised rider would.
//!
//! A bicycle has [`Legs`] instead of an engine: a steady push, a sprint that lasts until the rider is out of breath, gears that keep
//! the cranks at a comfortable pace, and a hop. A kerb that it does not hop takes some of its speed.

use crate::bikes::{BikeSpec, Legs};
use crate::{G, forward, left, smooth};
use glam::{EulerRot, Quat, Vec2, Vec3};
use oc_city::collide::{Plan, World};
use std::f32::consts::{FRAC_PI_2, TAU};

const GRIP: f32 = 1.22;
const CAMBER: f32 = 0.14;
const LOWSIDE_SECONDS: f32 = 0.21;
/// A wall takes the speed over several steps: what was lost adds up over this time.
const HIT_MEMORY: f32 = 0.05;
const GROUND_STEER: f32 = 0.56;
/// How fast arms turn the bars, at walking pace and balancing, rad/s.
const BAR_RATE: [f32; 2] = [3.5, 12.0];
const BAR_EASE: f32 = 16.0;
const LEAN_KEY_RATE: f32 = 1.7;
const WHEELIE: f32 = 0.30;
const STOPPIE: f32 = 0.15;
/// Speed lost at once that throws the rider, head on.
pub const THROW: f32 = 6.0;
/// The same on a bicycle.
pub const SPILL: f32 = 4.0;
/// How fast a bicycle hops up, m/s: a third of a metre high, half a second long.
const HOP: f32 = 2.6;
/// What a kerb leaves of the speed of a bicycle that rides into it, and how high the front wheel must climb at once for that.
const JOLT: f32 = 0.8;
const KERB: f32 = 0.12;
/// The cranks go no slower and no faster than this before the next gear, rad/s: 57 and 95 turns a minute.
const CADENCE: [f32; 2] = [6.0, 9.9];
/// A rider out of breath sprints again from here on, and until then pushes less.
const RESTED: f32 = 0.3;
const SPENT: f32 = 0.75;
/// Kerbs lower than this pass under.
const CLEARANCE: f32 = 0.32;
const WHEEL_INERTIA: f32 = 0.55;

/// What the rider holds.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ride {
    pub throttle: f32,
    /// Front and rear brake.
    pub brakes: [f32; 2],
    /// 1 leans left.
    pub lean: f32,
    /// Paddle back with the feet.
    pub back: bool,
}
impl Ride {
    /// From a car's pedals: `drive` 1 to -1, `steer` 1 for left. Below walking pace a held brake walks the bike back; the
    /// handbrake is the rear brake.
    pub fn from_pedals(drive: f32, steer: f32, handbrake: bool, speed: f32) -> Ride {
        let brake = (-drive).clamp(0.0, 1.0);
        let back = brake > 0.0 && speed < 0.3;
        let rear = if handbrake { 1.0 } else { 0.0 };
        Ride {
            throttle: drive.clamp(0.0, 1.0),
            brakes: if back { [0.0, rear] } else { [brake, brake.max(rear)] },
            lean: steer.clamp(-1.0, 1.0),
            back,
        }
    }
}

/// Why the rider came off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fall {
    /// Ran into something.
    Hit,
    /// The tyres slid away under the lean.
    Slid,
    /// Leaned too far.
    Leaned,
    /// Went over the back or the front wheel.
    Flipped,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "game", derive(bevy::prelude::Component))]
pub struct Bike {
    /// The ground under the middle of the wheelbase.
    pub at: Vec3,
    pub yaw: f32,
    /// World velocity in the ground plane (x, z).
    pub velocity: Vec2,
    pub yaw_rate: f32,
    /// Positive to the left.
    pub lean: f32,
    /// Positive nose up, over the slope of the ground.
    pub pitch: f32,
    /// The bars, positive to the left, for drawing.
    pub steer: f32,
    /// Rolled angle of the front and the rear wheel.
    pub turn: [f32; 2],
    pub gear: usize,
    pub rpm: f32,
    pub braking: bool,
    /// One foot on the ground.
    pub foot_down: bool,
    /// Sideways slip of the rear tyre, rad.
    pub slip: f32,
    pub fall: Option<Fall>,
    /// Speed lost in the hardest hit of the last step.
    pub impact: f32,
    /// The rider of a bicycle wants to sprint, and to hop: whoever steers writes it. A hop is done once.
    pub sprint: bool,
    pub hop: bool,
    /// Turn of the cranks, 0 with the left pedal at the bottom; and whether the rider pushes them round.
    pub crank: f32,
    pub pedalling: bool,
    /// What is left for a sprint, from 1 to 0, and whether all of it is gone and has to come back first.
    pub breath: f32,
    pub spent: bool,
    slope: f32,
    drop: f32,
    lean_rate: f32,
    lean_wish: f32,
    pitch_rate: f32,
    bars: f32,
    tread: [f32; 2],
    load: [f32; 2],
    skid: [f32; 2],
    ahead: f32,
    sliding: f32,
    lost: f32,
    shift: f32,
    /// How much speed lost at once throws this rider, and seconds until the next kerb may jolt them.
    sits: f32,
    jolt: f32,
}

/// Where the rider's body goes, in the world.
#[derive(Clone, Copy, Debug)]
pub struct Rider {
    pub seat: Vec3,
    pub turn: Quat,
    /// Left, right.
    pub hands: [Vec3; 2],
    pub feet: [Vec3; 2],
    /// How far the back bends forward.
    pub torso_lean: f32,
}

struct Tyre {
    ahead: Vec2,
    side: Vec2,
    along: f32,
    lateral: f32,
    angle: f32,
}

impl Bike {
    pub fn new(at: Vec3, yaw: f32) -> Bike {
        Bike {
            at,
            yaw,
            velocity: Vec2::ZERO,
            yaw_rate: 0.0,
            lean: FOOT_LEAN,
            pitch: 0.0,
            steer: 0.0,
            turn: [0.0; 2],
            gear: 1,
            rpm: 0.0,
            braking: false,
            foot_down: true,
            slip: 0.0,
            fall: None,
            impact: 0.0,
            sprint: false,
            hop: false,
            crank: FRAC_PI_2,
            pedalling: false,
            breath: 1.0,
            spent: false,
            slope: 0.0,
            drop: 0.0,
            lean_rate: 0.0,
            lean_wish: 0.0,
            pitch_rate: 0.0,
            bars: 0.0,
            tread: [0.0; 2],
            load: [1000.0; 2],
            skid: [0.0; 2],
            ahead: 0.0,
            sliding: 0.0,
            lost: 0.0,
            shift: 0.0,
            sits: THROW,
            jolt: 0.0,
        }
    }

    /// Puts a bike in motion, for example one that traffic was riding.
    pub fn rolling(at: Vec3, yaw: f32, speed: f32) -> Bike {
        let mut bike = Bike::new(at, yaw);
        bike.velocity = forward(yaw) * speed;
        bike.tread = [speed; 2];
        if speed.abs() > 0.13 {
            (bike.lean, bike.foot_down) = (0.0, false);
        }
        bike
    }

    /// The lean the keys have asked for so far. It follows them at its own pace, and sinks to nothing without them.
    pub fn asked(&self) -> f32 {
        self.lean_wish
    }

    pub fn speed(&self) -> f32 {
        self.velocity.dot(forward(self.yaw))
    }

    /// Picks a fallen bike up again: call it when somebody gets on.
    pub fn pick_up(&mut self) {
        *self = Bike { breath: self.breath, spent: self.spent, ..Bike::new(self.at, self.yaw) };
    }

    /// Nobody holds it: it falls over where it is.
    pub fn lay_down(&mut self) {
        self.throw(Fall::Leaned);
    }

    /// It stands on its stand or lies on its side, and nothing moves any more.
    pub fn still(&self) -> bool {
        let settled = if self.fall.is_some() {
            self.lean.abs() > DOWN_LEAN - 0.02
        } else {
            self.foot_down && (self.lean - FOOT_LEAN).abs() < 0.02 && self.pitch == 0.0
        };
        settled && self.velocity.length() < 0.05 && self.yaw_rate.abs() < 0.05 && self.drop == 0.0
    }

    /// Somebody else moves it, for example along a lane: leans it into its turns and rolls the wheels.
    pub fn follow(&mut self, spec: &BikeSpec, at: Vec3, yaw: f32, velocity: Vec2, yaw_rate: f32, dt: f32) {
        (self.at, self.yaw, self.velocity, self.yaw_rate) = (at, yaw, velocity, yaw_rate);
        let speed = self.speed();
        self.foot_down = speed.abs() < 0.13;
        let held = (yaw_rate * speed / G).atan().clamp(-spec.max_lean, spec.max_lean);
        let lean = if self.foot_down { FOOT_LEAN } else { held };
        self.lean += (lean - self.lean) * (6.0 * dt).min(1.0);
        let steer = if speed > 1.0 { (yaw_rate * spec.wheelbase / speed).atan() } else { 0.0 };
        self.steer += (steer.clamp(-0.5, 0.5) - self.steer) * (8.0 * dt).min(1.0);
        for (turn, radius) in self.turn.iter_mut().zip(spec.radius) {
            *turn = (*turn + speed / radius * dt) % TAU;
        }
        if let Some(legs) = &spec.legs {
            // They let the pedals stand when they slow down.
            self.pedalling = speed > 0.3 && speed > self.tread[0] - 0.8 * dt;
            self.wind(spec, legs, speed, dt);
        }
        self.tread = [speed; 2];
        (self.pitch, self.fall, self.impact) = (0.0, None, 0.0);
    }

    /// The whole step: riding, walls and ground. `grip` is 1 on dry asphalt.
    pub fn step(&mut self, spec: &BikeSpec, ride: Ride, grip: f32, world: &World, dt: f32) {
        self.impact = 0.0;
        self.sits = if spec.legs.is_some() { SPILL } else { THROW };
        self.drive(spec, aids(spec, ride, self, grip), grip, dt);
        self.collide(spec, world);
        let hops = std::mem::take(&mut self.hop) && spec.legs.is_some();
        if hops && self.fall.is_none() && self.drop == 0.0 && self.speed() > 0.8 {
            self.drop = HOP;
        }
        self.settle(spec, world, dt);
    }

    /// Riding without walls or ground heights, and without [`aids`].
    pub fn drive(&mut self, spec: &BikeSpec, ride: Ride, grip: f32, dt: f32) {
        self.lost *= (-dt / HIT_MEMORY).exp();
        if self.fall.is_some() {
            return self.scrape(dt);
        }
        let (f, l) = (forward(self.yaw), left(self.yaw));
        let mass = spec.all_up();
        let weight = mass * G;
        let (front_arm, rear_arm) = (spec.wheelbase / 2.0 - spec.centre.z, spec.wheelbase / 2.0 + spec.centre.z);
        let span = spec.wheelbase;
        let vx = self.velocity.dot(f);
        let speed = self.velocity.length();
        let airborne = self.drop < -1.5 || spec.legs.is_some() && self.drop != 0.0;
        let throttle = ride.throttle.clamp(0.0, 1.0);
        let brakes = ride.brakes.map(|b| b.clamp(0.0, 1.0));
        let back = ride.back && speed <= 1.25 && vx < 0.15 && throttle == 0.0;
        self.foot_down = speed < 0.13 && !back && throttle == 0.0;
        self.braking = brakes[0].max(brakes[1]) > 0.05;

        // Below walking pace the keys turn the bars; above it they ask for lean.
        let balancing = smooth(1.6, 2.4, vx.max(0.0));
        let wish = ride.lean.clamp(-1.0, 1.0);
        let most = LEAN_KEY_RATE * dt;
        self.lean_wish += (wish * spec.max_lean * balancing - self.lean_wish).clamp(-most, most);
        let target = if self.foot_down { FOOT_LEAN } else { self.lean_wish };

        // Loads on the wheels. The rider moves forward under brakes, and back as hard as the bike pulls.
        let pull = throttle * (spec.peak_power / (mass * 195.0)).min(1.0);
        let shift = 0.17 * brakes[0] - 0.18 * pull;
        let height = spec.centre.y + 0.09 * pull.max(brakes[0]);
        let transfer = (weight * shift - mass * self.ahead * height) / span;
        let mut front_load = (weight * rear_arm / span + transfer).clamp(0.0, weight) * (1.0 - smooth(0.001, 0.018, self.pitch));
        let mut rear_load = (weight - front_load) * (1.0 - smooth(0.001, 0.018, -self.pitch));
        front_load = weight - rear_load;
        if airborne {
            (front_load, rear_load) = (0.0, 0.0);
        }
        self.load = [front_load, rear_load];

        // How hard must the tyres push sideways for the lean to go where it should?
        let stiff = mass * G * 5.2 * grip.clamp(0.22, 1.4);
        let travel_left = if speed > 0.2 && vx > 0.0 { Vec2::new(self.velocity.y, -self.velocity.x) / speed } else { l };
        let want = (G * self.lean.sin() + height * (36.0 * (self.lean - target) + 11.6 * self.lean_rate)) / self.lean.cos().max(0.3);
        let want = want.clamp(-G * 1.65, G * 1.65);
        let front_v = self.velocity + l * (self.yaw_rate * front_arm);
        let rear_v = self.velocity - l * (self.yaw_rate * rear_arm);
        let tyre = |ahead: Vec2, v: Vec2, load: f32, lean: f32| {
            let side = Vec2::new(ahead.y, -ahead.x);
            let (along, across) = (v.dot(ahead), v.dot(side));
            let angle = across.atan2(along.abs() + 0.6 + 1.9 * balancing);
            let lateral = if load > 0.0 { -stiff * angle + CAMBER * load * lean * balancing } else { 0.0 };
            Tyre { ahead, side, along, lateral, angle }
        };
        let rear = tyre(f, rear_v, rear_load, self.lean);
        let rear_limit = GRIP * grip * rear_load;
        let front_limit = GRIP * grip * front_load;
        let rear_side = rear.lateral.clamp(-rear_limit, rear_limit);
        let front_want = (mass * want - rear_side * rear.side.dot(travel_left)) / travel_left.dot(l).max(0.65);
        let mut road = wish * GROUND_STEER;
        if balancing > 0.0 && !airborne {
            let (side, along) = (front_v.dot(l), front_v.dot(f).max(0.2));
            let slip = ((CAMBER * front_load * self.lean - front_want) / stiff).clamp(-1.4, 1.4);
            let angle = (slip.tan() * (along + 2.5) / along.hypot(side)).clamp(-0.75, 0.75).asin();
            road += (side.atan2(along) - angle - road) * balancing;
        }
        if self.foot_down {
            road = 0.0;
        }
        let road = road.clamp(-GROUND_STEER, GROUND_STEER);
        let ease = 1.0 - (-dt * BAR_EASE).exp();
        let rate = (BAR_RATE[0] + (BAR_RATE[1] - BAR_RATE[0]) * balancing) * dt;
        self.bars += ((road - self.bars) * (ease + (1.0 - ease) * balancing)).clamp(-rate, rate);
        self.steer = (self.bars.tan() / spec.rake.cos()).atan();
        let front = tyre(f * self.bars.cos() + l * self.bars.sin(), front_v, front_load, self.lean);
        self.slip = rear.angle;

        // Engine and brakes, let go before the bike goes over a wheel.
        let mut motor = match &spec.legs {
            Some(legs) => self.pedal(spec, legs, throttle, vx, dt),
            None => self.engine(spec, throttle, vx, dt),
        };
        if back {
            motor = -mass * (5.0 * (vx + 1.2)).clamp(0.0, 2.6);
        }
        let soon = self.pitch + self.pitch_rate * 0.095;
        if motor > 0.0 {
            motor *= 1.0 - smooth(WHEELIE * 0.24, WHEELIE * 0.85, soon);
        }
        let front_brake = brakes[0] * mass * spec.brakes[0] * (1.0 - smooth(STOPPIE * 0.25, STOPPIE * 0.82, -soon));
        let mut rear_brake = brakes[1] * mass * spec.brakes[1];
        if motor < 0.0 && !back {
            // Engine braking can stop the wheel, never turn it back; the clutch slips before the tyre does.
            rear_brake -= motor * (1.5 + self.skid[1] / 0.1).clamp(0.0, 1.0);
            motor = 0.0;
        }

        let rolling = weight * spec.rolling / 2.0;
        let force_f = self.wheel(0, &front, front_limit, 0.0, front_brake, rolling, spec, dt);
        let force_r = self.wheel(1, &rear, rear_limit, motor, rear_brake, rolling, spec, dt);
        let drag = self.velocity * (-0.5 * 1.225 * spec.drag_area * speed);
        let tyres = force_f + force_r;
        let ax = tyres.dot(f) / mass;
        self.ahead += (ax - self.ahead) * (dt * 30.0).min(1.0);
        let ay = tyres.dot(travel_left) / mass;

        // With the front wheel light the rider holds the bike up with their weight.
        let hold = balancing * smooth(0.03, 0.25, front_load / (weight * rear_arm / span));
        self.balance(hold, wish, ay, height, dt);
        self.tip(ax, height, shift, [front_arm, rear_arm], !airborne, dt);

        let room = |limit: f32, force: Vec2, t: &Tyre| (limit * limit - force.dot(t.ahead).powi(2)).max(0.0).sqrt();
        let need = (G * self.lean.tan() * mass).abs();
        let have = room(front_limit, force_f, &front) + room(rear_limit, force_r, &rear);
        let asking = target.abs() + 0.02 >= self.lean.abs() || self.lean_rate * self.lean > 0.0;
        let clipped = front.lateral.abs() > front_limit || rear.lateral.abs() > rear_limit;
        let slips = front.angle.abs().max(rear.angle.abs()) > 0.16;
        let over = !airborne && balancing > 0.8 && self.lean.abs() > 0.16 && asking && (need > have * 1.02 || (clipped && slips));
        self.sliding = if over { self.sliding + dt } else { (self.sliding - 2.0 * dt).max(0.0) };

        // Move. The body turns about its centre of mass.
        let centre = Vec2::new(self.at.x, self.at.z) + f * spec.centre.z;
        self.velocity += (tyres + drag) / mass * dt;
        self.yaw_rate += (front_arm * force_f.dot(l) - rear_arm * force_r.dot(l)) / (mass * span * span * 0.22) * dt;
        self.yaw += self.yaw_rate * dt;
        let ground = centre + self.velocity * dt - forward(self.yaw) * spec.centre.z;
        (self.at.x, self.at.z) = (ground.x, ground.y);

        let sideways = speed > 3.0 && vx.abs() < speed * 0.64;
        if self.sliding >= LOWSIDE_SECONDS || sideways {
            self.throw(Fall::Slid);
        } else if self.lean.abs() > spec.max_lean + 0.14 {
            self.throw(Fall::Leaned);
        } else if self.pitch > WHEELIE + 0.13 || self.pitch < -STOPPIE - 0.13 {
            self.throw(Fall::Flipped);
        }
    }

    fn throw(&mut self, why: Fall) {
        self.fall.get_or_insert(why);
        self.foot_down = false;
    }

    /// Something took `lost` m/s off the bike along the unit vector `way`. Call it for a car or a knocked-over lamp too.
    pub fn hit(&mut self, lost: f32, way: Vec2) {
        self.impact = self.impact.max(lost);
        self.lost += lost * (0.65 + 0.35 * way.dot(forward(self.yaw)).abs().min(1.0));
        if self.lost > self.sits {
            self.throw(Fall::Hit);
        }
    }

    /// Wheel force at the back tyre for the throttle, less engine braking. Shifts by itself.
    fn engine(&mut self, spec: &BikeSpec, throttle: f32, vx: f32, dt: f32) -> f32 {
        let last = spec.primary * spec.last;
        let launch = spec.peak_torque_rpm * 0.9;
        let up = spec.redline_rpm * 0.975;
        let down = (spec.peak_torque_rpm + spec.idle_rpm) / 2.0;
        let wheel_rpm = vx.max(0.0) / spec.radius[1] * 60.0 / TAU;
        let rpm_in = |gear: usize| wheel_rpm * last * spec.ratios[gear - 1];
        let gear = self.gear;
        let now = rpm_in(gear);
        if gear < spec.ratios.len() {
            let next = rpm_in(gear + 1);
            let better = next >= down && torque(spec, next) * spec.ratios[gear] >= torque(spec, now) * spec.ratios[gear - 1];
            if now > up || better {
                self.gear += 1;
            }
        }
        if self.gear == gear && now < down && gear > 1 {
            self.gear -= 1;
        }
        if self.gear != gear {
            self.shift = 0.10;
        }
        let ratio = spec.ratios[self.gear - 1] * last;
        let coupled = wheel_rpm * ratio;
        self.rpm = coupled.max(spec.idle_rpm + (launch - spec.idle_rpm) * throttle).min(spec.redline_rpm);
        let mut force = throttle * torque(spec, self.rpm) * ratio * spec.efficiency / spec.radius[1];
        // The slipping clutch spends some of it at launch.
        force *= 0.58 + 0.42 * (coupled / launch).clamp(0.0, 1.0);
        if coupled > spec.idle_rpm {
            let drag = (1.0 - throttle) * spec.peak_torque * 0.14 * ((coupled - spec.idle_rpm) / 1800.0).clamp(0.0, 1.0);
            force -= drag * ratio / spec.radius[1];
        }
        if self.shift > 0.0 {
            force *= 0.18 + 0.82 * (1.0 - self.shift / 0.10);
            self.shift -= dt;
        }
        force
    }

    /// Force at the back tyre for the pedals. A sprint takes breath, everything easier gives it back.
    fn pedal(&mut self, spec: &BikeSpec, legs: &Legs, throttle: f32, vx: f32, dt: f32) -> f32 {
        self.pedalling = throttle > 0.02;
        let sprints = self.sprints();
        self.breath += dt
            * match (sprints, self.pedalling) {
                (true, _) => -1.0 / legs.breath,
                (_, true) => 0.5 / legs.rest,
                _ => 1.0 / legs.rest,
            };
        self.breath = self.breath.clamp(0.0, 1.0);
        self.spent = self.breath <= 0.0 || self.spent && self.breath < RESTED;
        self.wind(spec, legs, vx, dt);
        throttle * self.push(spec, legs, vx, sprints)
    }

    /// Sprints now, and not only wants to.
    pub fn sprints(&self) -> bool {
        self.sprint && self.pedalling && !self.spent
    }

    /// The push of the back tyre at a speed, newtons. Whoever starts stands on the pedals.
    fn push(&self, spec: &BikeSpec, legs: &Legs, speed: f32, sprints: bool) -> f32 {
        let watts = if sprints { legs.sprint } else { legs.cruise * if self.spent { SPENT } else { 1.0 } };
        let start = 1.0 + 2.0 * (1.0 - speed / 6.5).clamp(0.0, 1.0);
        (watts * start * spec.efficiency / speed.max(0.5)).min(legs.push)
    }

    /// Changes gear and turns the cranks with the wheel while they are pushed.
    fn wind(&mut self, spec: &BikeSpec, legs: &Legs, vx: f32, dt: f32) {
        self.gear = self.gear.min(legs.gears.len());
        let rate = |gear: usize| vx.max(0.0) / spec.radius[1] / legs.gears[gear - 1];
        if rate(self.gear) > CADENCE[1] && self.gear < legs.gears.len() {
            self.gear += 1;
        } else if rate(self.gear) < CADENCE[0] && self.gear > 1 {
            self.gear -= 1;
        }
        let rate = if self.pedalling { rate(self.gear) } else { 0.0 };
        self.rpm = rate * 60.0 / TAU;
        self.crank = (self.crank + rate * dt) % TAU;
    }

    /// The middle of the left and of the right pedal, in the bike's own frame.
    pub fn pedals(&self, legs: &Legs) -> [Vec3; 2] {
        let (sin, cos) = self.crank.sin_cos();
        [1.0, -1.0].map(|side| legs.crank + Vec3::new(legs.pedal, -legs.arm * cos, -legs.arm * sin) * side)
    }

    /// What full throttle gives in this gear at a speed, and what the engine takes away without any, both in m/s².
    fn pulls(&self, spec: &BikeSpec, speed: f32) -> (f32, f32) {
        if let Some(legs) = &spec.legs {
            return (self.push(spec, legs, speed, self.sprints()) / spec.all_up(), 0.0);
        }
        let ratio = spec.ratios[self.gear - 1] * spec.primary * spec.last;
        let share = ratio / spec.radius[1] / spec.all_up();
        let coupled = speed.max(0.0) / spec.radius[1] * 60.0 / TAU * ratio;
        let launch = spec.peak_torque_rpm * 0.9;
        let clutch = 0.58 + 0.42 * (coupled / launch).clamp(0.0, 1.0);
        let full = torque(spec, coupled.clamp(launch, spec.redline_rpm)) * spec.efficiency * clutch;
        let drag = spec.peak_torque * 0.14 * ((coupled - spec.idle_rpm) / 1800.0).clamp(0.0, 1.0);
        (full * share, drag * share)
    }

    /// Spins one wheel and returns its tyre's force on the bike.
    fn wheel(&mut self, i: usize, t: &Tyre, limit: f32, motor: f32, brake: f32, rolling: f32, spec: &BikeSpec, dt: f32) -> Vec2 {
        let heavy = WHEEL_INERTIA / (spec.radius[i] * spec.radius[i]);
        let was = self.tread[i];
        let mut force = Vec2::ZERO;
        if limit > 0.0 {
            let slow = t.along.abs().max(3.0);
            let stiff = spec.all_up() * 80.0 / slow;
            let rolling = rolling * (t.along * 4.0).clamp(-1.0, 1.0);
            let free = was + (motor - rolling) * dt / heavy;
            let k = stiff * dt / heavy;
            let unlocked = (free + k * t.along) / (1.0 + k);
            let braking = unlocked.signum() * brake.min(unlocked.abs() * (heavy / dt + stiff));
            let aim = (free + (stiff * t.along - braking) * dt / heavy) / (1.0 + k);
            let along = stiff * (aim - t.along);
            let share = (limit / along.hypot(t.lateral).max(1e-6)).min(1.0);
            let next = free - (along * share + braking) * dt / heavy;
            let slip = (t.along.abs() * 0.6).max(6.0);
            self.tread[i] = next.clamp(t.along - slip, t.along + slip);
            if brake > motor.abs() && self.tread[i] * if was != 0.0 { was } else { t.along } < 0.0 {
                self.tread[i] = 0.0; // a brake only ever stops its wheel
            }
            self.skid[i] = (self.tread[i] - t.along) / slow;
            force = (t.ahead * along + t.side * t.lateral) * share;
        } else {
            let spin = was + motor * dt / heavy;
            self.tread[i] = spin.signum() * (spin.abs() - brake * dt / heavy).max(0.0);
            self.skid[i] = 0.0;
        }
        self.turn[i] = (self.turn[i] + self.tread[i] / spec.radius[i] * dt) % TAU;
        force
    }

    fn balance(&mut self, hold: f32, wish: f32, ay: f32, height: f32, dt: f32) {
        self.lean_rate += if self.foot_down {
            100.0 * (FOOT_LEAN - self.lean) - 20.0 * self.lean_rate
        } else {
            let free = (G * self.lean.sin() - ay * self.lean.cos()) / height - 0.38 * self.lean_rate;
            let held = 36.0 * (wish * 0.10 - self.lean) - 12.0 * self.lean_rate;
            held + (free - held) * hold
        } * dt;
        self.lean += self.lean_rate * dt;
    }

    /// Wheelies and stoppies: the bike turns about the wheel that stays down.
    fn tip(&mut self, ax: f32, height: f32, shift: f32, arms: [f32; 2], on_ground: bool, dt: f32) {
        let way = if self.pitch != 0.0 { self.pitch.signum() } else { ax.signum() };
        let arm = if way > 0.0 { arms[1] + shift } else { arms[0] - shift };
        let (sin, cos) = self.pitch.abs().sin_cos();
        let moment = if on_ground { way * ax * (height * cos + arm * sin) - G * (arm * cos - height * sin) } else { 0.0 };
        let rate = self.pitch_rate * way;
        let rate = rate + (moment / (arm * arm + height * height) - 7.5 * rate) * dt;
        let next = self.pitch.abs() + rate * dt;
        (self.pitch, self.pitch_rate) = if next > 0.0 { (way * next, way * rate) } else { (0.0, 0.0) };
    }

    /// On its side: it lies down and slides to a stop.
    fn scrape(&mut self, dt: f32) {
        let side = if self.lean >= 0.0 { 1.0 } else { -1.0 };
        let down = side * DOWN_LEAN;
        self.lean_rate += (60.0 * (down - self.lean) - 13.0 * self.lean_rate) * dt;
        self.lean = (self.lean + self.lean_rate * dt).clamp(-DOWN_LEAN, DOWN_LEAN);
        self.pitch *= (-6.0 * dt).exp();
        self.bars *= (-3.0 * dt).exp();
        self.steer = self.bars;
        let speed = self.velocity.length();
        self.velocity *= if speed > 0.0 { (speed - 0.6 * G * dt).max(0.0) / speed } else { 0.0 };
        self.yaw_rate *= (-1.8 * dt).exp();
        if speed < 0.1 {
            self.yaw_rate = 0.0;
        }
        self.yaw += self.yaw_rate * dt;
        self.at.x += self.velocity.x * dt;
        self.at.z += self.velocity.y * dt;
        (self.tread, self.foot_down, self.braking, self.rpm, self.gear) = ([0.0; 2], false, false, 0.0, 1);
    }

    pub fn plan(&self, spec: &BikeSpec) -> Plan {
        let wide = if self.fall.is_some() { 0.45 } else { 0.28 };
        (Vec2::new(self.at.x, self.at.z), left(self.yaw), forward(self.yaw), Vec2::new(wide, spec.size[2] / 2.0))
    }

    /// Keeps the bike out of the walls; a hard one throws the rider.
    pub fn collide(&mut self, spec: &BikeSpec, world: &World) {
        for _ in 0..3 {
            let (centre, _, f, half) = self.plan(spec);
            let Some(c) = world.rect_contact(centre, f, half, self.at.y + CLEARANCE, self.at.y + 1.0) else { break };
            self.at.x += c.normal.x * (c.depth + 1e-3);
            self.at.z += c.normal.y * (c.depth + 1e-3);
            let into = -self.velocity.dot(c.normal);
            if into <= 0.0 {
                continue;
            }
            self.velocity += c.normal * into * 1.05;
            // The bars turn it along the wall rather than stopping it there.
            let arm = c.point - centre;
            let twist = (arm.y * c.normal.x - arm.x * c.normal.y) * into / (spec.wheelbase * spec.wheelbase * 0.22);
            self.yaw_rate = (self.yaw_rate + twist * 0.35).clamp(-4.0, 4.0);
            self.hit(into, c.normal);
        }
        let p = Vec2::new(self.at.x, self.at.z);
        let kept = world.keep_wheels(p, spec.size[2] / 2.0);
        if kept != p {
            let out = (kept - p).normalize_or_zero();
            self.velocity -= out * self.velocity.dot(out).min(0.0);
            (self.at.x, self.at.z) = (kept.x, kept.y);
        }
    }

    /// Throws it up, off a ramp for example, on top of what it already falls or climbs with, in m/s.
    pub fn lift(&mut self, up: f32) {
        self.drop += up;
    }

    /// Stands the wheels on the ground, or lets the bike fall to it.
    pub fn settle(&mut self, spec: &BikeSpec, world: &World, dt: f32) {
        let f = forward(self.yaw);
        let p = Vec2::new(self.at.x, self.at.z);
        let half = spec.wheelbase / 2.0;
        // Fast on a steep ramp the front wheel is well above the middle, which follows a moment later.
        let reach = self.at.y + CLEARANCE + self.slope.max(0.0) * (half + self.velocity.length() / 28.0);
        let (front, rear) = (world.ground(p + f * half, reach, 0.0), world.ground(p - f * half, reach, 0.0));
        let ground = (front + rear) / 2.0;
        if self.at.y > ground + 0.12 || self.drop != 0.0 {
            let bears = if spec.legs.is_some() { 6.5 } else { 7.5 };
            self.drop -= G * dt;
            self.at.y += self.drop * dt;
            if self.at.y <= ground {
                if self.drop < -bears {
                    self.throw(Fall::Hit);
                }
                (self.at.y, self.drop) = (ground, 0.0);
            }
        } else {
            self.jolt = (self.jolt - dt).max(0.0);
            let climbs = front - rear > KERB && self.slope.abs() < 0.05;
            if climbs && self.jolt == 0.0 && spec.legs.is_some() && self.speed() > 2.0 {
                (self.velocity, self.jolt) = (self.velocity * JOLT, 0.5);
            }
            let ease = 1.0 - (-28.0 * dt).exp();
            self.at.y += (ground - self.at.y) * ease;
            self.slope += (((front - rear) / spec.wheelbase).atan() - self.slope) * ease;
        }
    }

    /// The bike's rotation, slope, wheelie and lean together.
    pub fn turned(&self) -> Quat {
        Quat::from_euler(EulerRot::YXZ, self.yaw, -(self.pitch + self.slope), -self.lean)
    }

    /// Turns a point of the bike's own frame into the world. It pitches about the wheel that is down.
    pub fn point(&self, spec: &BikeSpec, p: Vec3) -> Vec3 {
        let pivot = Vec3::Z * if self.pitch > 0.0 { -spec.wheelbase / 2.0 } else { spec.wheelbase / 2.0 };
        let flat = Quat::from_rotation_y(self.yaw);
        let crown = Vec3::Y * (spec.tyre[0] + spec.tyre[1]) * 0.28 * (1.0 - self.lean.cos());
        self.at + crown + flat * pivot + self.turned() * (p - pivot)
    }

    pub fn rider(&self, spec: &BikeSpec) -> Rider {
        let bars = Quat::from_rotation_y(self.steer);
        let hand = |side: f32| {
            let grip = spec.grip * Vec3::new(side, 1.0, 1.0);
            self.point(spec, spec.steer_top + bars * (grip - spec.steer_top))
        };
        // The ball of the foot is on the pedal, the ankle behind it.
        let [left, right] = match &spec.legs {
            Some(legs) => self.pedals(legs).map(|p| p + Vec3::new(0.0, 0.015, -0.08)),
            None => [spec.peg, spec.peg * Vec3::new(-1.0, 1.0, 1.0)],
        };
        Rider {
            seat: self.point(spec, spec.seat),
            turn: self.turned(),
            hands: [hand(1.0), hand(-1.0)],
            feet: [if self.foot_down { spec.foot_down } else { left }, right].map(|p| self.point(spec, p)),
            torso_lean: spec.torso_lean + if self.sprints() { 0.14 } else { 0.0 },
        }
    }
}

/// The bike leans on the left foot when it stands.
const FOOT_LEAN: f32 = 0.06;
const DOWN_LEAN: f32 = 1.38;

/// Engine torque from idle to redline, shaped by the peak torque and the peak power.
fn torque(spec: &BikeSpec, rpm: f32) -> f32 {
    let at_power = spec.peak_power * 60.0 / TAU / spec.peak_power_rpm;
    let curve = [
        (spec.idle_rpm, spec.peak_torque * 0.42),
        ((spec.idle_rpm + spec.peak_torque_rpm) / 2.0, spec.peak_torque * 0.77),
        (spec.peak_torque_rpm, spec.peak_torque),
        (spec.peak_power_rpm, at_power),
        (spec.redline_rpm * 0.975, at_power * 0.88),
        (spec.redline_rpm, 0.0),
    ];
    let rpm = rpm.max(spec.idle_rpm);
    for pair in curve.windows(2) {
        let ((low, start), (high, end)) = (pair[0], pair[1]);
        if rpm <= high {
            return start + (end - start) * (rpm - low) / (high - low);
        }
    }
    0.0
}

/// The largest lean the aids ask for at a speed: by the tyres, and at low speed by the tightest turn.
pub fn lean_cap(spec: &BikeSpec, speed: f32, grip: f32) -> f32 {
    let v = (speed - 0.3).max(0.0);
    spec.max_lean.min((0.63 * GRIP * grip).atan()).min((v * v / (G * 5.0)).atan())
}

/// What a practised rider does without thinking: never leans past the grip, brakes and opens the throttle in a turn only as far
/// as the tyres have left, and lets go of a wheel that locks.
pub fn aids(spec: &BikeSpec, mut ride: Ride, bike: &Bike, grip: f32) -> Ride {
    if bike.fall.is_some() {
        return ride;
    }
    let v = bike.speed().max(0.0);
    let lean = bike.lean.abs();
    let moving = ((v - 1.6) / 0.8).clamp(0.0, 1.0);
    let cap = lean_cap(spec, v, grip);
    let decel = |r: &Ride| r.brakes[0] * spec.brakes[0] + r.brakes[1] * spec.brakes[1];
    let asked = ride.lean.clamp(-1.0, 1.0) * spec.max_lean;
    let most = cap * (1.0 - 0.25 * (decel(&ride) / 3.0).min(1.0));
    // The wish leads the lean a little only: the tyre that starts a roll also has to stop it.
    let target = asked.clamp(-most, most).clamp((bike.lean - 0.25).min(0.0), (bike.lean + 0.25).max(0.0));
    ride.lean = (asked + (target - asked) * moving) / spec.max_lean;

    let (front_arm, rear_arm) = (spec.wheelbase / 2.0 - spec.centre.z, spec.wheelbase / 2.0 + spec.centre.z);
    if decel(&ride) > 0.0 {
        let hold = lean.min(1.2).tan() / (0.85 * GRIP * grip.max(0.1));
        let allowed = G * (front_arm - 0.17) / (spec.centre.y + 0.09) * (0.9 - hold).max(0.1);
        let steps = (2.0 - bike.slip.abs() / 0.06).clamp(0.0, 1.0);
        let share = (allowed / decel(&ride)).min(1.0) * (1.0 + (steps - 1.0) * moving);
        for (i, part) in [rear_arm / spec.wheelbase, front_arm / spec.wheelbase].into_iter().enumerate() {
            let limit = GRIP * grip * bike.load[i].max(0.0);
            let lateral = lean.min(1.2).tan() * part * spec.all_up() * G;
            let room = (limit * limit - lateral * lateral).max(0.0).sqrt();
            let release = (2.0 + bike.skid[i] / 0.12).clamp(0.0, 1.0);
            ride.brakes[i] = (ride.brakes[i] * share).min(0.8 * room / (spec.all_up() * spec.brakes[i])) * release;
        }
    }
    let turning = lean.max(target.abs());
    let leaned = ((turning - 0.05) / 0.07).clamp(0.0, 1.0) * moving;
    if leaned <= 0.0 {
        return ride;
    }
    let limit = GRIP * grip * G;
    let lateral = G * turning.min(1.2).tan();
    let room = (limit * limit - lateral * lateral).max(0.0).sqrt();
    let brake = decel(&ride);
    if brake > 0.0 {
        let allowed = (0.55 * room).min((25.0 * (cap * 0.95 - lean)).max(0.0));
        let scale = 1.0 + ((allowed / brake).min(1.0) - 1.0) * leaned;
        ride.brakes = ride.brakes.map(|b| b * scale);
    }
    if ride.throttle > 0.0 {
        let allowed = (0.4 * room).min(0.2 * G * rear_arm / spec.centre.y);
        // As much gas as really gives that, or a rider who tugs left and right would never get faster.
        let (full, drag) = bike.pulls(spec, v);
        ride.throttle *= 1.0 + (((allowed + drag) / (full + drag).max(0.1)).min(1.0) - 1.0) * leaned;
    }
    ride
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::STEP;
    use crate::bikes::{BICYCLES, BIKES};
    use oc_city::collide::{Kind, Obb};

    fn run(bike: &mut Bike, spec: &BikeSpec, world: &World, seconds: f32, ride: impl Fn(&Bike) -> Ride) {
        for _ in 0..(seconds / STEP) as usize {
            let ride = ride(bike);
            bike.step(spec, ride, 1.0, world, STEP);
        }
    }
    fn keys(drive: f32, steer: f32) -> impl Fn(&Bike) -> Ride {
        move |b| Ride::from_pedals(drive, steer, false, b.speed())
    }

    #[test]
    fn stands_on_a_foot_pulls_away_straight_and_stops() {
        let world = World::default();
        for spec in &BIKES {
            let mut b = Bike::new(Vec3::ZERO, 0.0);
            run(&mut b, spec, &world, 1.0, keys(0.0, 0.0));
            assert!(b.foot_down && b.velocity.length() < 0.01 && (b.lean - 0.06).abs() < 0.01, "{}: {b:?}", spec.id);
            run(&mut b, spec, &world, 8.0, keys(1.0, 0.0));
            assert!(b.fall.is_none(), "{}: {:?}", spec.id, b.fall);
            assert!(b.speed() > 17.0 && b.speed() < 62.0, "{}: {}", spec.id, b.speed());
            assert!(b.at.x.abs() < 1.5 && b.lean.abs() < 0.02, "{}: {} lean {}", spec.id, b.at, b.lean);
            let (from, speed) = (b.at.z, b.speed());
            run(&mut b, spec, &world, speed / 6.0 + 1.0, |b| {
                Ride::from_pedals(if b.speed() > 0.3 { -1.0 } else { 0.0 }, 0.0, false, b.speed())
            });
            assert!(b.fall.is_none() && b.speed() < 0.4, "{}: {} {:?}", spec.id, b.speed(), b.fall);
            assert!(b.at.z - from < speed * speed / 9.0, "{}: {} m from {speed}", spec.id, b.at.z - from);
        }
    }

    #[test]
    fn a_left_lean_starts_with_the_bars_to_the_right() {
        let world = World::default();
        for spec in &BIKES {
            let mut b = Bike::rolling(Vec3::ZERO, 0.0, 14.0);
            run(&mut b, spec, &world, 0.12, keys(0.2, 1.0));
            assert!(b.steer < -0.002, "{}: no countersteer, {}", spec.id, b.steer);
            run(&mut b, spec, &world, 1.5, keys(0.2, 1.0));
            assert!(b.lean > 0.25 && b.yaw > 0.2 && b.at.x > 0.5 && b.steer > 0.0, "{}: {b:?}", spec.id);
            run(&mut b, spec, &world, 1.5, keys(0.2, 0.0));
            assert!(b.lean.abs() < 0.05 && b.yaw_rate.abs() < 0.06, "{}: {b:?}", spec.id);
        }
    }

    #[test]
    fn held_keys_never_slide_it_out() {
        let world = World::default();
        for spec in &BIKES {
            for (speed, drive) in [(5.0, 1.0), (12.0, 1.0), (12.0, -1.0), (22.0, 1.0), (22.0, -1.0), (30.0, 0.0)] {
                let mut b = Bike::rolling(Vec3::ZERO, 0.0, speed);
                for part in 0..6 {
                    let steer = if part % 2 == 0 { 1.0 } else { -1.0 };
                    run(&mut b, spec, &world, 0.9, keys(drive, steer));
                }
                assert!(b.fall.is_none(), "{} at {speed} with {drive}: {:?}", spec.id, b.fall);
            }
        }
    }

    #[test]
    fn it_picks_up_speed_between_left_and_right() {
        for (spec, least) in BIKES.iter().zip([10.0, 8.0]) {
            let mut b = Bike::rolling(Vec3::ZERO, 0.0, 5.0);
            for part in 0..6 {
                run(&mut b, spec, &World::default(), 0.9, keys(1.0, if part % 2 == 0 { 1.0 } else { -1.0 }));
            }
            assert!(b.fall.is_none() && b.speed() > least, "{}: {} {:?}", spec.id, b.speed(), b.fall);
        }
    }

    #[test]
    fn full_throttle_lifts_the_front_wheel_and_the_rider_stays_on() {
        let world = World::default();
        let spec = &BIKES[0];
        let mut b = Bike::new(Vec3::ZERO, 0.0);
        let mut most = 0.0f32;
        for _ in 0..240 {
            run(&mut b, spec, &world, STEP * 1.5, keys(1.0, 0.0));
            most = most.max(b.pitch);
        }
        assert!(most > 0.02 && most < WHEELIE && b.fall.is_none(), "{most} {:?}", b.fall);
    }

    #[test]
    fn a_wall_throws_the_rider_at_speed_only() {
        let wall = World::from_boxes(vec![Obb::new(Vec3::new(0.0, 2.0, 20.0), Vec3::new(40.0, 4.0, 0.4), 0.0, 0.0, Kind::Solid)]);
        for (speed, falls) in [(4.0, false), (14.0, true)] {
            let mut b = Bike::rolling(Vec3::ZERO, 0.0, speed);
            run(&mut b, &BIKES[0], &wall, 6.0, keys(0.3, 0.0));
            // The slow one opens up before it gets there, so hold it back.
            if !falls {
                b = Bike::rolling(Vec3::new(0.0, 0.0, 16.0), 0.0, speed);
                run(&mut b, &BIKES[0], &wall, 2.0, keys(0.0, 0.0));
            }
            assert_eq!(b.fall.is_some(), falls, "{speed}");
            assert!(b.at.z < 19.0, "{}", b.at.z);
        }
    }

    #[test]
    fn a_thrown_bike_lies_down_slides_and_can_be_picked_up() {
        let mut b = Bike::rolling(Vec3::ZERO, 0.0, 15.0);
        b.hit(8.0, Vec2::Y);
        assert_eq!(b.fall, Some(Fall::Hit));
        run(&mut b, &BIKES[0], &World::default(), 5.0, keys(1.0, 0.0));
        assert!(b.lean.abs() > 1.2 && b.velocity.length() < 0.01 && b.at.z > 10.0 && b.at.z < 30.0, "{b:?}");
        b.pick_up();
        assert!(b.fall.is_none() && b.foot_down);

        let mut b = Bike::rolling(Vec3::ZERO, 0.0, 15.0);
        for _ in 0..4 {
            b.hit(2.0, Vec2::Y);
        }
        assert!(b.fall.is_some());
        let mut b = Bike::rolling(Vec3::ZERO, 0.0, 15.0);
        for _ in 0..4 {
            b.hit(2.0, Vec2::Y);
            run(&mut b, &BIKES[0], &World::default(), 0.3, keys(0.3, 0.0));
        }
        assert!(b.fall.is_none());
    }

    #[test]
    fn hard_lean_on_a_slippery_road_slides_out_without_the_aids() {
        let spec = &BIKES[0];
        let mut b = Bike::rolling(Vec3::ZERO, 0.0, 16.0);
        for _ in 0..(3.0 / STEP) as usize {
            b.drive(spec, Ride { lean: 1.0, throttle: 0.4, ..Default::default() }, 0.4, STEP);
        }
        assert!(matches!(b.fall, Some(Fall::Slid | Fall::Leaned)), "{:?} lean {}", b.fall, b.lean);
        // With them it holds even there.
        let mut b = Bike::rolling(Vec3::ZERO, 0.0, 16.0);
        for _ in 0..(3.0 / STEP) as usize {
            b.step(spec, Ride { lean: 1.0, throttle: 0.4, ..Default::default() }, 0.4, &World::default(), STEP);
        }
        assert!(b.fall.is_none(), "{:?}", b.fall);
    }

    #[test]
    fn feet_walk_it_back_slowly() {
        let mut b = Bike::new(Vec3::ZERO, 0.0);
        run(&mut b, &BIKES[0], &World::default(), 3.0, keys(-1.0, 0.0));
        assert!(b.at.z < -1.5 && b.speed() > -1.4 && b.fall.is_none(), "{} {}", b.at.z, b.speed());
    }

    #[test]
    fn a_kerb_lifts_it_and_a_long_drop_throws_the_rider() {
        let kerb = World::from_boxes(vec![Obb::new(Vec3::new(0.0, 0.08, 30.0), Vec3::new(40.0, 0.16, 30.0), 0.0, 0.0, Kind::Floor)]);
        let mut b = Bike::rolling(Vec3::ZERO, 0.0, 8.0);
        run(&mut b, &BIKES[0], &kerb, 3.0, keys(0.3, 0.0));
        assert!((b.at.y - 0.16).abs() < 0.03 && b.fall.is_none(), "{} {:?}", b.at, b.fall);
        let mut b = Bike::rolling(Vec3::new(0.0, 6.0, 0.0), 0.0, 8.0);
        run(&mut b, &BIKES[0], &World::default(), 3.0, keys(0.0, 0.0));
        assert_eq!(b.fall, Some(Fall::Hit));
        assert_eq!(b.at.y, 0.0);
    }

    #[test]
    fn the_rider_leans_with_the_bike_and_puts_a_foot_down() {
        let spec = &BIKES[0];
        let mut b = Bike::new(Vec3::new(3.0, 0.0, 4.0), 0.0);
        let still = b.rider(spec);
        assert!(still.feet[0].y < 0.05 && still.feet[1].y > 0.2, "{still:?}");
        // +x is left.
        assert!(still.hands[0].x > still.hands[1].x);
        (b.lean, b.foot_down) = (0.5, false);
        let r = b.rider(spec);
        assert!(r.seat.x > 3.3 && r.seat.y < 0.75 && r.feet[0].y < r.feet[1].y, "{r:?}");
    }

    #[test]
    fn somebody_pedals_sprints_and_runs_out_of_breath() {
        let world = World::default();
        for spec in &BICYCLES {
            let mut b = Bike::new(Vec3::ZERO, 0.0);
            run(&mut b, spec, &world, 15.0, keys(1.0, 0.0));
            let easy = b.speed();
            assert!(easy > 5.5 && easy < 10.0 && b.gear > 1 && b.breath == 1.0, "{}: {easy}", spec.id);
            b.sprint = true;
            run(&mut b, spec, &world, 12.0, keys(1.0, 0.0));
            assert!(b.sprints() && b.speed() > easy + 1.5 && b.breath < 0.5, "{}: {} from {easy}", spec.id, b.speed());
            let mut seconds = 0;
            while !b.spent && seconds < 20 {
                run(&mut b, spec, &world, 1.0, keys(1.0, 0.0));
                seconds += 1;
            }
            let top = b.speed();
            run(&mut b, spec, &world, 5.0, keys(1.0, 0.0));
            assert!(b.spent && !b.sprints() && b.speed() < top - 0.4, "{}: {} after {top}", spec.id, b.speed());
            // Getting off and on does not help, resting does.
            b.pick_up();
            assert!(b.spent && b.breath < RESTED);
            run(&mut b, spec, &world, 10.0, keys(0.0, 0.0));
            assert!(!b.spent && b.breath > RESTED && b.fall.is_none(), "{}: {}", spec.id, b.breath);
        }
    }

    #[test]
    fn a_bicycle_weaves_and_brakes_on_held_keys() {
        let world = World::default();
        for spec in &BICYCLES {
            for (speed, drive) in [(4.0, 1.0), (7.0, 1.0), (7.0, -1.0), (12.0, 1.0), (12.0, -1.0)] {
                let mut b = Bike::rolling(Vec3::ZERO, 0.0, speed);
                b.sprint = true;
                for part in 0..6 {
                    run(&mut b, spec, &world, 0.9, keys(drive, if part % 2 == 0 { 1.0 } else { -1.0 }));
                }
                assert!(b.fall.is_none(), "{} at {speed} with {drive}: {:?}", spec.id, b.fall);
            }
        }
    }

    #[test]
    fn feet_cranks_and_wheels_go_round_together() {
        let spec = &BICYCLES[0];
        let legs = spec.legs.as_ref().unwrap();
        let mut b = Bike::rolling(Vec3::ZERO, 0.0, 6.0);
        let (mut cranks, mut wheels, mut was) = (0.0, 0.0, (b.crank, b.turn[1]));
        for _ in 0..180 {
            b.step(spec, keys(1.0, 0.0)(&b), 1.0, &World::default(), STEP);
            cranks += (b.crank - was.0).rem_euclid(TAU);
            wheels += (b.turn[1] - was.1).rem_euclid(TAU);
            was = (b.crank, b.turn[1]);
            // One foot is down when the other is up.
            let r = b.rider(spec);
            let middle = b.point(spec, legs.crank + Vec3::new(0.0, 0.015, -0.08));
            assert!((r.feet[0] + r.feet[1]).distance(middle * 2.0) < 1e-3 && (r.feet[0].distance(r.feet[1]) - 0.46).abs() < 0.01, "{r:?}");
        }
        let turns = wheels / cranks;
        assert!(cranks > TAU && turns > legs.gears[0] - 0.01 && turns < legs.gears[3] + 0.01, "{cranks} {turns}");
        // Without the feet they stand while the wheels roll on.
        let still = b.crank;
        run(&mut b, spec, &World::default(), 1.0, keys(0.0, 0.0));
        assert!(b.crank == still && !b.pedalling && b.speed() > 4.0);
        // So too when the traffic moves it.
        let mut led = Bike::rolling(Vec3::ZERO, 0.0, 5.0);
        led.follow(spec, Vec3::ZERO, 0.0, Vec2::Y * 5.0, 0.0, STEP);
        let on = led.crank;
        assert!(on != Bike::new(Vec3::ZERO, 0.0).crank);
        led.follow(spec, Vec3::ZERO, 0.0, Vec2::Y * 4.9, 0.0, STEP);
        assert_eq!(led.crank, on);
    }

    #[test]
    fn a_hop_carries_a_bicycle_over_the_kerb() {
        let kerb = World::from_boxes(vec![Obb::new(Vec3::new(0.0, 0.08, 30.0), Vec3::new(40.0, 0.16, 30.0), 0.0, 0.0, Kind::Floor)]);
        for spec in &BICYCLES {
            let [rides, hops] = [f32::MAX, 13.6].map(|place| {
                let mut b = Bike::rolling(Vec3::ZERO, 0.0, 6.0);
                let (mut asked, mut top) = (false, 0.0f32);
                for _ in 0..480 {
                    b.hop = !asked && b.at.z > place;
                    asked |= b.hop;
                    b.step(spec, keys(0.5, 0.0)(&b), 1.0, &kerb, STEP);
                    top = top.max(b.at.y);
                }
                assert!((b.at.y - 0.16).abs() < 0.03 && b.fall.is_none(), "{}: {} {:?}", spec.id, b.at, b.fall);
                (b.speed(), top)
            });
            assert!(rides.1 < 0.2 && hops.1 > 0.28 && hops.0 > rides.0 + 0.3, "{}: {rides:?} {hops:?}", spec.id);
        }
    }

    #[test]
    fn a_bicycle_throws_its_rider_sooner() {
        let wall = World::from_boxes(vec![Obb::new(Vec3::new(0.0, 2.0, 8.0), Vec3::new(40.0, 4.0, 0.4), 0.0, 0.0, Kind::Solid)]);
        for (speed, falls) in [(3.0, false), (7.0, true)] {
            let mut b = Bike::rolling(Vec3::ZERO, 0.0, speed);
            run(&mut b, &BICYCLES[0], &wall, 4.0, keys(0.0, 0.0));
            assert_eq!(b.fall.is_some(), falls, "{speed}");
            assert!(b.at.z < 7.5, "{}", b.at.z);
        }
    }
}
