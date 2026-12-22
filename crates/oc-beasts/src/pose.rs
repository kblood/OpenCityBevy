//! Where every joint is now: poses turn joints, and a change of pose runs softly from the one to the other.

use crate::{beast::Beast, bird, fish, four, long, shape::Model};
use glam::{Affine3A, EulerRot, Quat, Vec3, Vec3A};

/// What an animal does, for the picture. What a kind can't do it shows as [`Pose::Stand`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Pose {
    /// On its feet, still or on its way: gait and legs follow the speed.
    #[default]
    Stand,
    /// Muzzle to the ground, chewing; also on its way. Birds peck.
    Graze,
    /// Head low without eating: sniffs, drinks, fishes.
    Low,
    /// Head up into the leaves.
    Browse,
    /// Mouth open: barks, lows, neighs, crows.
    Call,
    /// Dogs, cats, bears; birds on the ground.
    Sit,
    Lie,
    /// Lies with its head down; a bird with its head on its back.
    Sleep,
    /// On the hind legs.
    Rear,
    /// Kicks out behind.
    Buck,
    /// Down and stunned, on its side.
    Limp,
    /// In the water with the back just out of it: `at` is the water's surface.
    Swim,
    /// Wings that beat.
    Fly,
    /// Wings held out.
    Glide,
    /// Wings held up and wide, as big birds circle.
    Soar,
    /// Wings back, beak down.
    Dive,
    /// A bird on the water: `at` is the surface.
    Float,
    /// Shows its tail (peacock), its hood (cobra), or its height (bear).
    Display,
    /// A long body wound up on the spot.
    Coil,
}

/// Which body the poses move.
#[derive(Clone, Debug)]
pub(crate) enum Rig {
    Still,
    Four(four::Rig),
    Bird(bird::Rig),
    Long(long::Rig),
    Fish(fish::Rig),
}

/// How the joints are turned against the standing model.
#[derive(Clone, Debug, Default)]
pub struct Turns {
    /// Moves the whole animal, in its own directions and for size 1.
    pub shift: Vec3,
    turn: Vec<Quat>,
    hidden: Vec<bool>,
}
impl Turns {
    fn reset(&mut self, joints: usize) {
        self.shift = Vec3::ZERO;
        self.turn.clear();
        self.turn.resize(joints, Quat::IDENTITY);
        self.hidden.clear();
        self.hidden.resize(joints, false);
    }
    pub fn get(&self, joint: usize) -> Quat {
        self.turn[joint]
    }
    pub fn set(&mut self, joint: usize, turn: Quat) {
        self.turn[joint] = turn;
    }
    /// Turns a joint further, after what the pose did.
    pub fn more(&mut self, joint: usize, turn: Quat) {
        self.turn[joint] *= turn;
    }
    /// Does not draw what is on a joint.
    pub fn hide(&mut self, joint: usize) {
        self.hidden[joint] = true;
    }
    pub fn show(&mut self, joint: usize) {
        self.hidden[joint] = false;
    }
    /// A share of the way to other turns.
    fn mix(&mut self, to: &Turns, t: f32) {
        self.shift = self.shift.lerp(to.shift, t);
        for (a, b) in self.turn.iter_mut().zip(&to.turn) {
            *a = a.slerp(*b, t);
        }
        if t > 0.5 {
            self.hidden.clone_from(&to.hidden);
        }
    }
}

/// Nose down, or a leg backward.
pub fn nod(a: f32) -> Quat {
    Quat::from_rotation_x(a)
}
/// To the left.
pub fn sway(a: f32) -> Quat {
    Quat::from_rotation_y(a)
}
/// The left side up.
pub fn tilt(a: f32) -> Quat {
    Quat::from_rotation_z(a)
}

/// The joints of one animal in the world. Keep one and use it again: then nothing is allocated.
#[derive(Clone, Debug, Default)]
pub struct Posed {
    turns: Turns,
    other: Turns,
    places: Vec<Affine3A>,
}

fn pose(m: &Model, b: &Beast, pose: Pose, time: f32, t: &mut Turns) {
    t.reset(m.joints.len());
    match &m.rig {
        Rig::Still => {}
        Rig::Four(r) => four::pose(r, m, b, pose, time, t),
        Rig::Bird(r) => bird::pose(r, m, b, pose, time, t),
        Rig::Long(r) => long::pose(r, m, b, pose, time, t),
        Rig::Fish(r) => fish::pose(r, b, pose, time, t),
    }
}

impl Posed {
    /// `time` runs on in seconds, for what moves without going anywhere; `also` turns joints further than the pose did.
    pub fn set(&mut self, m: &Model, b: &Beast, time: f32, also: impl FnOnce(&mut Turns)) {
        // Not all in the same beat.
        let time = time + b.beat;
        pose(m, b, b.pose, time, &mut self.turns);
        let done = b.changed();
        if done < 1.0 {
            pose(m, b, b.before(), time, &mut self.other);
            self.turns.mix(&self.other, 1.0 - done);
        }
        also(&mut self.turns);
        let turn = Quat::from_euler(EulerRot::YXZ, b.yaw, -b.pitch, b.roll);
        let root = Affine3A::from_scale_rotation_translation(Vec3::splat(b.size), turn, b.at);
        self.places.clear();
        for (i, j) in m.joints.iter().enumerate() {
            let (from, base) = if i == 0 { (root, -self.turns.shift) } else { (self.places[j.parent], m.joints[j.parent].place) };
            self.places.push(from * Affine3A::from_rotation_translation(self.turns.turn[i], j.place - base));
        }
    }
    /// The place of a joint in the world, or nothing if it is not shown.
    pub fn joint(&self, joint: usize) -> Option<&Affine3A> {
        self.places.get(joint).filter(|_| !self.turns.hidden[joint])
    }
    /// Where a point of the standing model is now that moves with a joint: a saddle, a collar, the end of a beak.
    pub fn point(&self, m: &Model, joint: usize, at: Vec3) -> Vec3 {
        self.places[joint].transform_point3a(Vec3A::from(at - m.joints[joint].place)).into()
    }
}
