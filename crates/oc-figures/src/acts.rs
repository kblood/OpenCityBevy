//! What a body does, and the motions written as keys in `assets/figures/poses.json`.
//!
//! A key names where the wrists and ankles are, how pelvis, back and head turn, and how fists and tools point: metres and radians
//! in the person's frame (x to the left) for a body of 1.78 m.

use glam::Vec3;
use serde::Deserialize;
use std::{collections::HashMap, sync::OnceLock};

/// The acts of the contract, as the figure sees them, and then its pastimes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Doing {
    #[default]
    Move,
    /// How far up the aim points, in radians.
    Aim(f32),
    Fire(f32),
    Reload,
    Punch(u8),
    Swing(u8),
    Block,
    Flinch,
    Cower,
    HandsUp,
    /// On both knees with the hands up.
    Kneel,
    /// Face down, the hands beside the head.
    Lie,
    Cuffed,
    Talk,
    CallPhone,
    Cover,
    Sit,
    GetIn,
    GetOut,
    Limp,
    /// With a raised phone, in both hands or in the right one.
    Film {
        both: bool,
    },
    /// Under an open umbrella of this colour.
    Umbrella(u8),
    Guitar,
    /// On a seat: at a table, or out of the hand.
    Eat {
        table: bool,
    },
    /// On their feet, out of the hand.
    Snack,
    /// Something small from a shelf ahead.
    Take,
    /// Dresses a wound.
    Patch,
    Jog,
}

impl Doing {
    /// Aiming and firing are one motion; anything else starts anew when the act changes.
    pub fn same(self, other: Doing) -> bool {
        self.aim().is_some() && other.aim().is_some() || self == other
    }
    pub fn aim(self) -> Option<f32> {
        match self {
            Doing::Aim(up) | Doing::Fire(up) => Some(up),
            _ => None,
        }
    }
    /// On their own feet and free to go: whoever lies gets up first.
    pub fn free(self) -> bool {
        matches!(self, Doing::Move | Doing::Film { .. } | Doing::Umbrella(_) | Doing::Guitar | Doing::Snack | Doing::Jog)
    }
    /// Whether a pastime closes this hand.
    pub fn grips(self, i: usize) -> bool {
        match self {
            Doing::Film { both } => both || i == 1,
            Doing::Umbrella(_) | Doing::Snack => i == 1,
            Doing::Guitar => i == 0,
            Doing::Eat { .. } | Doing::Jog => true,
            _ => false,
        }
    }
}

// Channels of a key. Left before right.
pub const PELVIS: usize = 0;
/// Pitch forward, yaw to the left, roll to the left.
pub const HIP: usize = 3;
/// The back's bend over the hips.
pub const SPINE: usize = 6;
/// Pitch and yaw, against looking straight ahead.
pub const HEAD: usize = 9;
pub const HAND: [usize; 2] = [11, 14];
/// The way the elbow points.
pub const ELBOW: [usize; 2] = [17, 20];
/// Ankle, then pitch and yaw.
pub const FOOT: [usize; 2] = [23, 28];
/// How the fist is turned: 0 thumb up, 1 palm down, -1 palm to the face.
pub const TURN: usize = 33;
/// The way the thing in the right hand points.
pub const TOOL: usize = 35;
/// Whether both hands hold it, and how far along it the left hand is.
pub const TWO: usize = 38;
/// How much each arm follows the key, and not the swing of walking.
pub const ARMS: usize = 40;
pub const CHANNELS: usize = 42;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key(pub [f32; CHANNELS]);
impl Key {
    pub fn v(&self, at: usize) -> Vec3 {
        Vec3::new(self.0[at], self.0[at + 1], self.0[at + 2])
    }
    /// Where a foot stands at rest: left, forward, turned to the left.
    pub fn stance(&self, i: usize) -> Vec3 {
        Vec3::new(self.0[FOOT[i]], self.0[FOOT[i] + 2], self.0[FOOT[i] + 4])
    }
}

#[derive(Clone, Debug)]
pub struct Clip {
    pub name: String,
    /// When a blow lands.
    pub hit: Option<f32>,
    pub again: bool,
    /// The feet follow the keys. Otherwise they step into the last key's stance and stay there.
    pub steps: bool,
    times: Vec<f32>,
    keys: Vec<Key>,
    slopes: Vec<Key>,
}

impl Clip {
    pub fn seconds(&self) -> f32 {
        self.times[self.times.len() - 1]
    }
    pub fn first(&self) -> &Key {
        &self.keys[0]
    }
    pub fn last(&self) -> &Key {
        &self.keys[self.keys.len() - 1]
    }

    /// The pose at a time: a monotone cubic, so nothing swings past a key and what two keys hold still stays still.
    pub fn at(&self, t: f32) -> Key {
        let end = self.seconds();
        let t = if self.again && end > 0.0 { t.rem_euclid(end) } else { t };
        if t <= 0.0 || t >= end {
            return if t <= 0.0 { *self.first() } else { *self.last() };
        }
        let i = self.times.partition_point(|&k| k <= t) - 1;
        let h = self.times[i + 1] - self.times[i];
        let u = (t - self.times[i]) / h;
        let (u2, u3) = (u * u, u * u * u);
        let (a, b, c, d) = (2.0 * u3 - 3.0 * u2 + 1.0, (u3 - 2.0 * u2 + u) * h, 3.0 * u2 - 2.0 * u3, (u3 - u2) * h);
        let (k0, k1, s0, s1) = (&self.keys[i].0, &self.keys[i + 1].0, &self.slopes[i].0, &self.slopes[i + 1].0);
        Key(std::array::from_fn(|n| a * k0[n] + b * s0[n] + c * k1[n] + d * s1[n]))
    }
}

/// Fritsch and Carlson: no slope where the direction turns.
fn slopes(times: &[f32], keys: &[Key]) -> Vec<Key> {
    let mut out = vec![Key([0.0; CHANNELS]); keys.len()];
    for k in 1..keys.len().saturating_sub(1) {
        let (h0, h1) = (times[k] - times[k - 1], times[k + 1] - times[k]);
        for n in 0..CHANNELS {
            let (d0, d1) = ((keys[k].0[n] - keys[k - 1].0[n]) / h0, (keys[k + 1].0[n] - keys[k].0[n]) / h1);
            if d0 * d1 > 0.0 {
                let (w1, w2) = (2.0 * h1 + h0, h1 + 2.0 * h0);
                out[k].0[n] = (w1 + w2) / (w1 / d0 + w2 / d1);
            }
        }
    }
    out
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
struct RawKey {
    t: f32,
    pelvis: Option<[f32; 3]>,
    hip: Option<[f32; 3]>,
    spine: Option<[f32; 3]>,
    head: Option<[f32; 2]>,
    lh: Option<[f32; 3]>,
    rh: Option<[f32; 3]>,
    le: Option<[f32; 3]>,
    re: Option<[f32; 3]>,
    lf: Option<[f32; 5]>,
    rf: Option<[f32; 5]>,
    turn: Option<[f32; 2]>,
    tool: Option<[f32; 3]>,
    two: Option<[f32; 2]>,
    arms: Option<[f32; 2]>,
}

impl RawKey {
    fn over(&self, base: &Key) -> Key {
        let mut k = *base;
        let mut set = |at: usize, v: Option<&[f32]>| v.into_iter().for_each(|v| k.0[at..at + v.len()].copy_from_slice(v));
        set(PELVIS, self.pelvis.as_ref().map(|v| &v[..]));
        set(HIP, self.hip.as_ref().map(|v| &v[..]));
        set(SPINE, self.spine.as_ref().map(|v| &v[..]));
        set(HEAD, self.head.as_ref().map(|v| &v[..]));
        set(HAND[0], self.lh.as_ref().map(|v| &v[..]));
        set(HAND[1], self.rh.as_ref().map(|v| &v[..]));
        set(ELBOW[0], self.le.as_ref().map(|v| &v[..]));
        set(ELBOW[1], self.re.as_ref().map(|v| &v[..]));
        set(FOOT[0], self.lf.as_ref().map(|v| &v[..]));
        set(FOOT[1], self.rf.as_ref().map(|v| &v[..]));
        set(TURN, self.turn.as_ref().map(|v| &v[..]));
        set(TOOL, self.tool.as_ref().map(|v| &v[..]));
        set(TWO, self.two.as_ref().map(|v| &v[..]));
        set(ARMS, self.arms.as_ref().map(|v| &v[..]));
        k
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawClip {
    from: String,
    hit: Option<f32>,
    #[serde(default)]
    again: bool,
    #[serde(default)]
    steps: bool,
    keys: Vec<RawKey>,
}

#[derive(Deserialize)]
struct RawPoses {
    bases: HashMap<String, RawKey>,
    clips: HashMap<String, RawClip>,
}

pub struct Poses(HashMap<String, Clip>);

impl Poses {
    pub fn read(json: &str) -> Result<Poses, String> {
        let raw: RawPoses = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let mut zero = Key([0.0; CHANNELS]);
        zero.0[ARMS..].fill(1.0);
        let bases: HashMap<&str, Key> = raw.bases.iter().map(|(n, k)| (n.as_str(), k.over(&zero))).collect();
        let clip = |(name, c): (&String, &RawClip)| {
            let base = bases.get(c.from.as_str()).ok_or_else(|| format!("{name}: no base {}", c.from))?;
            let times: Vec<f32> = c.keys.iter().map(|k| k.t).collect();
            if times.first() != Some(&0.0) || times.windows(2).any(|t| t[1] <= t[0]) {
                return Err(format!("{name}: the keys must start at 0 and go on"));
            }
            let keys: Vec<Key> = c.keys.iter().map(|k| k.over(base)).collect();
            let steps = c.steps || c.hit.is_some();
            let slopes = slopes(&times, &keys);
            Ok((name.clone(), Clip { name: name.clone(), hit: c.hit, again: c.again, steps, times, keys, slopes }))
        };
        raw.clips.iter().map(clip).collect::<Result<_, _>>().map(Poses)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    pub fn get(&self, name: &str) -> &Clip {
        self.0.get(name).unwrap_or_else(|| panic!("poses.json has no {name}"))
    }
}

static POSES: OnceLock<Poses> = OnceLock::new();

/// The motions of the game.
pub fn poses() -> &'static Poses {
    POSES.get_or_init(|| Poses::read(include_str!("../../../assets/figures/poses.json")).expect("poses.json"))
}

/// Other motions, set before the first use: the sheet tries a changed file without building.
pub fn try_poses(json: &str) -> Result<(), String> {
    POSES.set(Poses::read(json)?).map_err(|_| "the poses are already in use".to_owned())
}
