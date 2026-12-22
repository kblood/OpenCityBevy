//! One person on the screen: legs from the gait, arms and back from the act, all blended, or a limp body.
//!
//! Every frame gives a [`Now`]; the figure keeps what lasts longer than a frame. It only looks at the world and never changes it.

use crate::{
    acts::{self, Clip, Doing, Key, poses},
    body,
    gait::{Gait, Ground},
    limp::{Bumper, Limp},
    looks::Looks,
    props::{Hold, Prop, prop},
    rig::*,
    sculpt::{Batch, Shape},
};
use glam::{Affine3A, Mat3, Quat, Vec2, Vec3, Vec3Swizzles};
use oc_city::collide::World;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Where somebody sits, in the world.
#[derive(Clone, Copy, Debug)]
pub struct Seat {
    pub hips: Vec3,
    pub turn: Quat,
    /// What the hands hold, or nothing: then they lie on the thighs.
    pub hands: Option<[Vec3; 2]>,
    /// Under the ankles.
    pub feet: [Vec3; 2],
    /// How far the back leans forward.
    pub lean: f32,
}

impl Seat {
    /// In a car. `steer` is 1 for the wheel fully to the left, for the driver.
    pub fn car(hips: Vec3, turn: Quat, steer: Option<f32>) -> Seat {
        let to = |v: Vec3| hips + turn * v;
        let hands = steer.map(|steer| {
            let rim = |side: f32| {
                let a = side * 1.15 - steer * 1.2;
                let up = Quat::from_rotation_x(-0.5) * Vec3::Y;
                to(Vec3::new(0.0, 0.29, 0.40) + (Vec3::X * a.sin() + up * a.cos()) * 0.17)
            };
            [rim(1.0), rim(-1.0)]
        });
        Seat { hips, turn, hands, feet: SIDE.map(|s| to(Vec3::new(s * 0.12, -0.32, 0.52))), lean: -0.16 }
    }

    /// On a bench or a chair, with the feet on the ground at `at`.
    pub fn bench(at: Vec3, yaw: f32, size: f32) -> Seat {
        let turn = Quat::from_rotation_y(yaw);
        let to = |v: Vec3| at + turn * v * size;
        Seat { hips: to(Vec3::new(0.0, 0.50, 0.0)), turn, hands: None, feet: SIDE.map(|s| to(Vec3::new(s * 0.12, 0.0, 0.40))), lean: 0.02 }
    }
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
    /// The feet of the person a blow is for.
    pub target: Option<Vec3>,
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

/// How the last pose goes over into the present one.
#[derive(Clone, Copy)]
struct Fade {
    from: Pose,
    /// The legs too: after sitting and lying. Otherwise the feet stay where they stand.
    legs: bool,
    t: f32,
    seconds: f32,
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
    pub pose: Pose,
    root: Affine3A,
    pub bones: [Affine3A; BONES],
    doing: Doing,
    clip: &'static str,
    t: f32,
    fade: Option<Fade>,
    stray: Option<Stray>,
    pub limp: Option<Limp>,
    /// Getting up: the clip, and how far the lying body was from where the person is.
    rising: Option<&'static str>,
    shift: Vec3,
    twist: f32,
    /// Thrown back by a hit: forward and to the left.
    flinch: [Spring; 2],
    recoil: Spring,
    /// How high the aim points; it follows the wanted one quickly but never leaps.
    aim_up: f32,
    crouch: f32,
    lean: f32,
    lean_ahead: f32,
    lean_side: f32,
    last_yaw: f32,
    last_speed: f32,
    seated: bool,
    /// A push that waits for the body to go limp.
    blow: Option<(Vec3, Vec3)>,
    grip: [f32; 2],
    tool: Option<(String, Prop)>,
    shown: bool,
    life: f32,
    floor: f32,
}

/// The names of the blows, in the order the fists and the tools know them.
const PUNCHES: [&str; 7] = ["jab", "cross", "hook", "kick", "whip", "takedown", "subdue"];
const RISE_SECONDS: f32 = 0.95;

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
            pose,
            root: Affine3A::IDENTITY,
            bones: pose.place(&frame, &Affine3A::IDENTITY),
            doing: Doing::Move,
            clip: "stand",
            t: 0.0,
            fade: None,
            stray: None,
            limp: None,
            rising: None,
            shift: Vec3::ZERO,
            twist: 0.0,
            flinch: [Spring::default(); 2],
            recoil: Spring::default(),
            aim_up: 0.0,
            crouch: 0.0,
            lean: 0.0,
            lean_ahead: 0.0,
            lean_side: 0.0,
            last_yaw: 0.0,
            last_speed: 0.0,
            seated: false,
            blow: None,
            grip: [0.35; 2],
            tool: None,
            shown: false,
            life,
            floor: 0.0,
        }
    }

    /// New clothes on the same body in the same pose.
    pub fn dress(&mut self, looks: Looks) {
        (self.near, self.far, self.frame, self.looks) = (body::near(&looks), body::far(&looks), body::frame(&looks), looks);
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

    pub fn update(&mut self, n: &Now) {
        self.life += n.dt;
        self.take_tool(n);
        if n.doing == Doing::Limp && n.seat.is_none() {
            self.fall(n);
            return;
        }
        if let Some(limp) = self.limp.take() {
            self.rise(&limp, n);
        }
        if !matches!(n.doing, Doing::Move | Doing::GetOut) || n.seat.is_some() {
            self.rising = None;
        }
        let rise = self.rising.map_or(1.0, |_| smooth((self.t / RISE_SECONDS - 0.25) / 0.7));
        let at = n.at + self.shift * (1.0 - rise);
        let yaw = n.yaw + self.twist * (1.0 - rise);
        let root = match n.seat {
            Some(seat) => Affine3A::from_rotation_translation(seat.turn, seat.hips),
            None => Affine3A::from_rotation_translation(Quat::from_rotation_y(yaw), at),
        };

        self.tune(n);
        let clip = self.choose(n);
        let sat = n.seat.is_some();
        let far = !self.shown || self.root.translation.distance(root.translation) > 2.5;
        let changed = clip.name != self.clip || !n.doing.same(self.doing) || sat != self.seated;
        if far || sat {
            self.stray = None;
        }
        let mut stray = None;
        if changed || far {
            if !far && self.clip.starts_with("recover") {
                self.keep_feet(n.solids);
            }
            let from = self.pose.moved(&self.root, &root);
            let legs = sat != self.seated || self.fade.is_some_and(|f| f.legs);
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
                self.fade = (!far).then_some(Fade { from, legs, t: 0.0, seconds });
            }
            if clip.name != self.clip || n.doing != self.doing {
                self.t = if n.doing == Doing::Talk { (self.life * 7.3).rem_euclid(3.0) } else { 0.0 };
            }
        }
        (self.doing, self.seated) = (n.doing, sat);
        self.clip = clip.name.as_str();
        self.t += n.dt;
        if self.rising.is_some() && self.t > RISE_SECONDS {
            self.rising = None;
        }
        self.root = root;

        let key = clip.at(if self.rising.is_some() { self.t / RISE_SECONDS } else { self.t });
        let warp = self.warp(n, clip);
        let mut pose = if let Some(seat) = &n.seat {
            self.gait.forget();
            self.sit(seat, n.doing == Doing::Limp)
        } else {
            let ground = Ground {
                at,
                yaw,
                dt: n.dt,
                crouch: self.crouch,
                hips: key.0[acts::PELVIS + 1],
                stance: [0, 1].map(|i| if clip.steps { clip.first().stance(i) } else { clip.last().stance(i) }),
                stride: self.looks.gait,
                solids: n.solids,
            };
            self.gait.step(&self.frame, &ground);
            self.stand(n, clip, &key, warp)
        };

        if let Some(fade) = &mut self.fade {
            fade.t += n.dt;
            pose = fade.from.mix(&pose, smooth(fade.t / fade.seconds));
        }
        if n.seat.is_none() {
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
            if let Some(fade) = self.fade.filter(|f| f.legs) {
                for i in LEG[0]..BONES {
                    pose.turn[i] = fade.from.turn[i].slerp(pose.turn[i], smooth(fade.t / fade.seconds));
                }
            }
        }
        self.fade = self.fade.filter(|f| f.t < f.seconds);
        self.pose = pose;
        self.bones = pose.place(&self.frame, &root);
        self.shown = true;
        self.floor = if sat { f32::NEG_INFINITY } else { n.solids.ground(at.xz(), at.y + 0.3, 0.05) };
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
        let limp = self.limp.get_or_insert_with(|| {
            let own = Vec3::new(self.gait.velocity.x, 0.0, self.gait.velocity.y);
            let velocity = if n.velocity.length_squared() > own.length_squared() || self.seated { n.velocity } else { own };
            // Whoever sets the body's speed has put the blow into it already.
            let (blow, at) = self.blow.unwrap_or_default();
            let blow = blow - blow.normalize_or_zero() * n.velocity.dot(blow.normalize_or_zero()).clamp(0.0, blow.length());
            Limp::new(&self.frame, &self.bones, velocity, blow, (blow != Vec3::ZERO).then_some(at))
        });
        if self.shown {
            limp.step(n.dt, n.solids, n.cars);
        } else {
            for _ in 0..40 {
                limp.step(0.1, n.solids, &[]);
            }
        }
        if !limp.asleep || !self.shown {
            self.pose = limp.pose(&self.frame, &self.root);
            self.bones = self.pose.place(&self.frame, &self.root);
            let middle = limp.middle();
            self.floor = n.solids.ground(middle.xz(), middle.y + 0.1, 0.05);
        }
        self.blow = None;
        (self.fade, self.stray) = (None, None);
        self.grip = [0.2; 2];
        self.shown = true;
        self.doing = Doing::Limp;
        self.gait.forget();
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
        self.fade = Some(Fade { from: self.pose, legs: true, t: 0.0, seconds: 0.38 });
        (self.root, self.doing) = (root, n.doing);
    }

    // ---- choosing -------------------------------------------------------------------------------------------------------

    fn take_tool(&mut self, n: &Now) {
        let id = match n.doing {
            Doing::CallPhone => "phone",
            Doing::HandsUp | Doing::Cuffed | Doing::Cower | Doing::Talk | Doing::Sit | Doing::GetIn | Doing::GetOut | Doing::Limp => "",
            _ if n.seat.is_some() => "",
            Doing::Aim(_) | Doing::Fire(_) | Doing::Reload if n.wields.is_empty() => "pistol",
            Doing::Swing(_) if n.wields.is_empty() => "baton",
            _ => n.wields,
        };
        if self.tool.as_ref().map_or("", |t| t.0.as_str()) != id {
            self.tool = prop(id).map(|p| (id.to_owned(), p));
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
            Doing::Cuffed => "cuffed",
            Doing::Talk => "talk",
            Doing::CallPhone => "phone",
            Doing::Cover => "hide",
            Doing::GetIn => "get-in",
            Doing::GetOut => "get-out",
            Doing::Move | Doing::Sit | Doing::Limp => match self.rising {
                Some(clip) => clip,
                None if hold == Some(Hold::Long) => "carry",
                None => "stand",
            },
        })
    }

    /// Springs and slow values.
    fn tune(&mut self, n: &Now) {
        let dt = n.dt;
        for s in &mut self.flinch {
            s.step(2.6, 0.42, dt);
            s.x = s.x.clamp(-0.55, 0.55);
        }
        self.recoil.step(5.5, 0.62, dt);
        if let Some(up) = n.doing.aim() {
            self.aim_up += (up - self.aim_up) * if self.doing.aim().is_some() { ease(26.0, dt) } else { 1.0 };
        }
        self.crouch += (f32::from(u8::from(n.crouch)) - self.crouch) * ease(11.0, dt);
        self.lean += (n.lean.clamp(-1.0, 1.0) - self.lean) * ease(10.0, dt);
        if dt > 0.0 {
            let speed = self.gait.velocity.dot(Vec2::new(n.yaw.sin(), n.yaw.cos()));
            let push = ((speed - self.last_speed) / dt * 0.022).clamp(-0.20, 0.20);
            let turn = (wrap(n.yaw - self.last_yaw) / dt * speed * 0.018).clamp(-0.22, 0.22);
            self.lean_ahead += (push - self.lean_ahead) * ease(7.0, dt);
            self.lean_side += (turn - self.lean_side) * ease(7.0, dt);
            (self.last_speed, self.last_yaw) = (speed, n.yaw);
        }
        let fist = poses().get(self.clip).hit.is_some() || self.clip.starts_with("guard");
        let holds = self.hold().is_some();
        let two = matches!(self.hold(), Some(Hold::Long | Hold::Bat));
        let open = matches!(n.doing, Doing::HandsUp | Doing::Cower | Doing::Talk) || self.rising.is_some();
        let wheel = n.seat.is_some_and(|s| s.hands.is_some());
        for (i, g) in self.grip.iter_mut().enumerate() {
            let closed = fist || wheel || if i == 1 { holds } else { two || holds && n.doing.aim().is_some() };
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
        let aim = n.doing.aim().map(|_| self.aim_up);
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
        let lean = 0.025 * walk + 0.17 * run + self.lean_ahead;
        let up = g.hips - self.root.translation.y;
        let hips = Vec3::new(k(0) * f.size + sway + self.lean * 0.15, up, (k(2) - 0.05 * crouch - 0.03 * run) * f.size) + warp * 0.35;
        let hip = Vec3::new(
            k(acts::HIP) + 0.6 * lean + 0.20 * crouch + 0.25 * back,
            k(acts::HIP + 1) - g.swing * (0.11 + 0.10 * run) * walk,
            k(acts::HIP + 2) + 0.5 * self.lean_side + 0.2 * side - g.swing * 0.02 * walk,
        );
        // Chest, against the hips when walking.
        let aim_up = aim.unwrap_or(0.0);
        let chest = Vec3::new(
            k(acts::HIP) + k(acts::SPINE) + lean + 0.42 * crouch + back + 0.32 * stoop + breath - 0.42 * aim_up - 0.10 * g.air,
            k(acts::HIP + 1)
                + k(acts::SPINE + 1)
                + g.swing * (0.10 + 0.16 * run) * walk * if aim.is_some() { 0.2 } else { 1.0 }
                + 0.3 * look,
            k(acts::HIP + 2) + k(acts::SPINE + 2) + self.lean_side + side + 0.34 * self.lean - 2.0 * sway,
        );
        let turn = |v: Vec3| turned(v.x, v.y, v.z);
        let mut whole = [Quat::IDENTITY; BONES];
        (whole[HIPS], whole[CHEST]) = (turn(hip), turn(chest));
        whole[SPINE] = whole[HIPS].slerp(whole[CHEST], 0.5);
        whole[HEAD] = turned(
            k(acts::HEAD) + 0.10 * lean + 0.10 * stoop - 0.35 * back - aim_up,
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
        let arms = if let Some(up) = aim {
            self.aim(up, &whole, at, [shoulder(0), shoulder(1)])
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
            let share = k(acts::ARMS + i).clamp(0.0, 1.0);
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
        let ahead = -side * self.gait.swing;
        let holds = i == 1 && self.hold().is_some();
        let far = (0.04 + 0.36 * walk + 0.42 * run) * if holds { 0.6 } else { 1.0 };
        let forward = far * ahead - 0.20 * run + 0.25 * crouch + 0.30 * air + 0.04;
        let fold = 0.16 + 0.14 * walk + run * (1.25 + 0.30 * ahead) + 0.55 * crouch + 0.5 * air + if holds { 0.25 } else { 0.0 };
        let out = side * (0.10 + 0.05 * self.looks.build + 0.06 * run + 0.55 * air);
        let upper = *chest * Quat::from_rotation_z(out) * Quat::from_rotation_x(-forward) * Quat::from_rotation_y(-side * 0.25 * run);
        let lower = upper * Quat::from_rotation_x(-fold);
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
            let eye = chest + whole[CHEST] * f.joint[HEAD] + whole[HEAD] * Vec3::new(0.0, 0.165, 0.09) * s;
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
    fn sit(&self, seat: &Seat, limp: bool) -> Pose {
        let f = &self.frame;
        let s = f.size;
        let inverse = self.root.inverse();
        let to = |v: Vec3| inverse.transform_point3(v);
        let mut whole = [Quat::IDENTITY; BONES];
        let breath = (self.life * 1.7).sin() * 0.008;
        let slump = if limp { 0.55 } else { 0.0 };
        let [back, side] = self.flinch.map(|s| s.x);
        whole[HIPS] = turned(seat.lean * 0.7, 0.0, 0.0);
        whole[CHEST] = turned(seat.lean + breath + slump + back, 0.0, side + 0.4 * slump);
        whole[SPINE] = whole[HIPS].slerp(whole[CHEST], 0.5);
        whole[HEAD] = turned(if limp { 0.95 } else { 0.03 + 0.25 * seat.lean.max(0.0) }, 0.0, 0.4 * slump);
        let chest = whole[HIPS] * f.joint[SPINE] + whole[SPINE] * f.joint[CHEST];
        for i in 0..2 {
            let x = SIDE[i];
            let shoulder = chest + whole[CHEST] * f.joint[ARM[i]];
            let arm = match seat.hands {
                // The wrist is behind what the hand holds.
                Some(hands) if !limp => {
                    let grip = to(hands[i]);
                    let wrist = grip - (grip - shoulder).normalize_or(Vec3::Z) * f.palm * 0.62;
                    self.arm(i, shoulder, wrist, Vec3::new(0.55 * x, -1.0, -0.1), 0.6)
                }
                _ if limp => self.arm(i, shoulder, shoulder + Vec3::new(0.05 * x, -0.50, 0.10) * s, Vec3::new(x, 0.0, -1.0), 0.0),
                _ => self.arm(i, shoulder, Vec3::new(0.13 * x, 0.125, 0.29) * s, Vec3::new(0.8 * x, -0.5, -0.5), 0.9),
            };
            (whole[ARM[i]], whole[ARM[i] + 1], whole[ARM[i] + 2]) = (arm.upper, arm.lower, arm.hand);
            let joint = whole[HIPS] * f.joint[LEG[i]];
            let ankle = to(seat.feet[i]) + Vec3::Y * f.ankle;
            let r = reach(joint, ankle, f.thigh, f.shin, Vec3::new(0.18 * x, 1.0, 0.55), -1.0);
            (whole[LEG[i]], whole[LEG[i] + 1]) = (r.upper, r.lower);
            whole[LEG[i] + 2] = turned(if seat.hands.is_some() { -0.12 } else { 0.0 }, 0.12 * x, 0.0);
        }
        Pose::from_whole(Vec3::ZERO, &whole)
    }

    // ---- drawing --------------------------------------------------------------------------------------------------------

    fn tool_place(&self) -> Affine3A {
        let hand = self.bones[ARM[1] + 2];
        let palm = Vec3::Y * -self.frame.palm * (1.0 - 0.38 * self.grip[1]);
        let turn = if self.hold().is_some_and(Hold::gun) { Quat::from_rotation_x(FRAC_PI_2) } else { Quat::IDENTITY };
        hand * Affine3A::from_rotation_translation(turn, palm)
    }

    /// The end of the barrel in the world, for the flash.
    pub fn muzzle(&self) -> Option<Vec3> {
        let (_, prop) = self.tool.as_ref()?;
        prop.hold.gun().then(|| self.tool_place().transform_point3(prop.tip))
    }

    pub fn draw(&self, near: bool, out: &mut Batch) {
        let shape = if near { &self.near } else { &self.far };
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
        if near && let Some((_, prop)) = &self.tool {
            out.stiff(&prop.shape, &self.tool_place());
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
