//! The police's eyes and ears: a cone ahead, a range that shrinks at night, and a moment to be sure.

use crate::{wrap, yaw_of};
use glam::{IVec2, Vec2, Vec3};
use oc_city::export::Tree;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eye {
    /// The crew through the windscreen.
    Car,
    Foot,
    Air,
    /// Two on the open deck of a boat, with field glasses and a lamp: they look all round.
    Deck,
}

const DAY: f32 = 60.0;
const NIGHT: f32 = 35.0;
/// From above, by day and at night.
const AIR: (f32, f32) = (140.0, 70.0);
const DECK: (f32, f32) = (120.0, 65.0);
/// Within this they notice all round.
const AWARE: f32 = 8.0;
/// Seconds of clear view to be sure, close by and at the edge of the range.
const BUILD: (f32, f32) = (0.5, 1.5);
/// The crew of a helicopter keeps in mind for longer where somebody went under a roof.
const FADE: (f32, f32) = (0.7, 0.25);
/// A recognition holds while the sighting is above this.
const KEEP: f32 = 0.3;
/// A long look from close by is enough even when nothing fits.
const CLOSE_LOOK: (f32, f32) = (2.2, 9.0);
/// A noise turns them round for this long.
const ALERT: f64 = 2.5;

impl Eye {
    /// `dark` from 0 (day) to 1 (night), `fog` and `rain` from 0 to 1. Rain only bothers those above.
    pub fn range(self, dark: f32, fog: f32, rain: f32) -> f32 {
        let ((day, night), rain) = match self {
            Eye::Air => (AIR, rain.clamp(0.0, 1.0)),
            Eye::Deck => (DECK, 0.0),
            _ => ((DAY, NIGHT), 0.0),
        };
        (day + (night - day) * dark.clamp(0.0, 1.0)) * (1.0 - 0.5 * fog.clamp(0.0, 1.0)) * (1.0 - 0.3 * rain)
    }
    fn half_angle(self) -> f32 {
        match self {
            Eye::Car => 65f32.to_radians(),
            Eye::Foot => 60f32.to_radians(),
            Eye::Air | Eye::Deck => std::f32::consts::PI,
        }
    }
    /// Whether a point is where this eye looks. Walls are the caller's business.
    pub fn field(self, from: Vec2, yaw: f32, to: Vec2, range: f32, alert: bool) -> bool {
        let d = from.distance(to);
        d <= AWARE || (d <= range && (alert || wrap(yaw_of(to - from) - yaw).abs() <= self.half_angle()))
    }
}

/// How dark it is at an hour of the day.
pub fn dark(hour: f32) -> f32 {
    let from_noon = (hour - 12.0).abs();
    ((from_noon - 6.5) / 2.0).clamp(0.0, 1.0)
}

/// What the watcher knows besides what is in view.
#[derive(Clone, Copy, Debug, Default)]
pub struct Hint {
    /// The suspect fits the description and is in the searched area.
    pub fits: bool,
    pub shooting: bool,
    /// In the helicopter's light.
    pub lit: bool,
    /// How little the clothes are like those described, 0 to 1: it takes longer to be sure.
    pub unlike: f32,
    /// Even close by there is no face to know.
    pub faceless: bool,
}

/// One watcher's view of the suspect.
#[derive(Clone, Copy, Debug)]
pub struct Sighting {
    pub eye: Eye,
    pub sure: f32,
    pub knows: bool,
    pub sees: bool,
    close: f32,
    alert_until: f64,
}
impl Sighting {
    pub fn new(eye: Eye) -> Sighting {
        Sighting { eye, sure: 0.0, knows: false, sees: false, close: 0.0, alert_until: f64::NEG_INFINITY }
    }
    pub fn alert(&self, now: f64) -> bool {
        now < self.alert_until
    }
    pub fn hear(&mut self, now: f64) {
        self.alert_until = now + ALERT;
    }
    /// Saw the crime itself.
    pub fn witness(&mut self) {
        (self.sees, self.knows, self.sure) = (true, true, 1.0);
    }
    pub fn step(&mut self, dt: f32, distance: f32, range: f32, in_view: bool, hint: Hint) {
        self.sees = in_view;
        if in_view {
            let t = ((distance - AWARE) / (range - AWARE).max(1.0)).clamp(0.0, 1.0);
            let sure_now = hint.shooting || hint.lit;
            self.sure =
                if sure_now { 1.0 } else { (self.sure + dt / ((BUILD.0 + (BUILD.1 - BUILD.0) * t) * (1.0 + hint.unlike))).min(1.0) };
            self.close = if distance <= CLOSE_LOOK.1 { self.close + dt } else { (self.close - dt).max(0.0) };
            let by_face = !hint.faceless && self.close >= CLOSE_LOOK.0 * (1.0 + hint.unlike);
            if sure_now || (self.sure >= 1.0 && (hint.fits || by_face)) {
                self.knows = true;
            }
        } else {
            let fade = if self.eye == Eye::Air { FADE.1 } else { FADE.0 };
            self.sure = (self.sure - fade * dt).max(0.0);
            self.close = (self.close - 2.0 * dt).max(0.0);
        }
        self.knows &= self.sure >= KEEP;
    }
    pub fn forget(&mut self) {
        *self = Sighting::new(self.eye);
    }
}

/// Whether a noise carries: half as far through a wall.
pub fn hears(reach: f32, distance: f32, clear: bool) -> bool {
    distance <= if clear { reach } else { reach * 0.5 }
}

/// Where to look when looking round.
pub fn glance(yaw: f32, now: f64, id: u32) -> f32 {
    wrap(yaw + ((now * 0.9) as f32 + id as f32).sin() * 0.9)
}

/// The crowns of the city's trees. They hide people from above; from the street one looks in under them.
#[derive(Clone, Debug, Default)]
pub struct Crowns(HashMap<IVec2, Vec<(Vec3, Vec3)>>);
const CELL: f32 = 16.0;
/// No tree is higher.
const CROWN_TOP: f32 = 14.0;
impl Crowns {
    pub fn new<'a>(trees: impl IntoIterator<Item = &'a Tree>) -> Crowns {
        let mut cells: HashMap<IVec2, Vec<(Vec3, Vec3)>> = HashMap::new();
        for t in trees {
            // The sizes the trees are drawn with: a round crown, or a slim cone.
            let high = 4.5 * t.scale;
            let (middle, wide, half) = if t.species == 1 { (0.55, 0.13, 0.36) } else { (0.66, 0.31, 0.32) };
            let crown = (Vec3::new(t.x, middle * high, t.z), Vec3::new(wide, half, wide) * high);
            cells.entry((Vec2::new(t.x, t.z) / CELL).floor().as_ivec2()).or_default().push(crown);
        }
        Crowns(cells)
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    /// Whether no crown is between somebody up at `eye` and somebody at `p`.
    pub fn clear(&self, eye: Vec3, p: Vec3) -> bool {
        // Only the last bit of the way is among the trees.
        let share = if eye.y > CROWN_TOP { ((CROWN_TOP - p.y) / (eye.y - p.y).max(0.1)).clamp(0.0, 1.0) } else { 1.0 };
        let top = p + (eye - p) * share;
        let (a, b) = (Vec2::new(p.x, p.z), Vec2::new(top.x, top.z));
        let from = ((a.min(b) - 4.0) / CELL).floor().as_ivec2();
        let to = ((a.max(b) + 4.0) / CELL).floor().as_ivec2();
        (from.x..=to.x).flat_map(|x| (from.y..=to.y).map(move |y| IVec2::new(x, y))).filter_map(|c| self.0.get(&c)).flatten().all(
            |(middle, half)| {
                // As if the crown were a ball of radius 1.
                let (q, way) = ((p - middle) / half, (top - p) / half);
                let t = (-q.dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
                (q + way * t).length() > 0.9
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eyes_have_a_cone_a_range_and_need_a_moment() {
        let (me, yaw) = (Vec2::ZERO, 0.0);
        let range = Eye::Foot.range(0.0, 0.0, 0.0);
        assert!(Eye::Foot.field(me, yaw, Vec2::new(0.0, 50.0), range, false));
        assert!(!Eye::Foot.field(me, yaw, Vec2::new(0.0, -50.0), range, false), "not behind the back");
        assert!(Eye::Foot.field(me, yaw, Vec2::new(0.0, -50.0), range, true), "turned round by a noise");
        assert!(Eye::Foot.field(me, yaw, Vec2::new(0.0, -5.0), range, false), "close by");
        assert!(!Eye::Foot.field(me, yaw, Vec2::new(0.0, 50.0), Eye::Foot.range(dark(0.0), 0.0, 0.0), false), "too far at night");
        assert_eq!((dark(12.0), dark(23.5)), (0.0, 1.0));

        let mut s = Sighting::new(Eye::Foot);
        let hint = Hint { fits: true, ..Hint::default() };
        s.step(0.1, 30.0, range, true, hint);
        assert!(s.sees && !s.knows);
        (0..15).for_each(|_| s.step(0.1, 30.0, range, true, hint));
        assert!(s.knows);
        (0..5).for_each(|_| s.step(0.1, 30.0, range, false, hint));
        assert!(s.knows, "a moment behind a tree is not enough");
        (0..10).for_each(|_| s.step(0.1, 30.0, range, false, hint));
        assert!(!s.knows);
        // Somebody who does not fit is passed by, unless they shoot.
        s.forget();
        (0..40).for_each(|_| s.step(0.1, 30.0, range, true, Hint::default()));
        assert!(!s.knows);
        s.step(0.1, 30.0, range, true, Hint { shooting: true, ..Hint::default() });
        assert!(s.knows);
    }

    #[test]
    fn other_clothes_take_longer_and_a_hidden_face_is_never_known() {
        let seconds = |hint: Hint| {
            let mut s = Sighting::new(Eye::Foot);
            (0..200).find(|_| {
                s.step(0.05, 6.0, 60.0, true, hint);
                s.knows
            })
        };
        let same = seconds(Hint::default()).unwrap();
        let other = seconds(Hint { unlike: 0.8, ..Hint::default() }).unwrap();
        assert!(other as f32 > same as f32 * 1.5, "{same} {other}");
        assert_eq!(seconds(Hint { faceless: true, ..Hint::default() }), None);
        assert!(seconds(Hint { faceless: true, fits: true, ..Hint::default() }).unwrap() < same, "known by the clothes");
    }

    #[test]
    fn from_above_night_rain_fog_and_crowns_hide_people() {
        let far = |dark, fog, rain| Eye::Air.range(dark, fog, rain);
        assert!(far(0.0, 0.0, 0.0) > 130.0 && far(1.0, 0.0, 0.0) < 80.0);
        assert!(far(1.0, 0.8, 0.8) < 46.0, "not even straight down");
        assert_eq!(Eye::Foot.range(0.0, 0.0, 1.0), Eye::Foot.range(0.0, 0.0, 0.0));
        let tree = |species| Tree { x: 10.0, z: -3.0, scale: 1.6, yaw: 0.0, species, crown: 0 };
        let (eye, under) = (Vec3::new(24.0, 46.0, 0.0), Vec3::new(10.3, 1.2, -3.0));
        let round = Crowns::new(&[tree(0)]);
        assert!(!round.clear(eye, under) && round.clear(eye, under + Vec3::X * 5.0));
        assert!(Crowns::new(&[tree(1)]).clear(eye, under + Vec3::X * 2.0), "a slim one hides less");
        // Three seconds out of view, not less, and the crew has lost them.
        let mut s = Sighting::new(Eye::Air);
        s.witness();
        (0..20).for_each(|_| s.step(0.1, 50.0, 140.0, false, Hint::default()));
        assert!(s.knows);
        (0..15).for_each(|_| s.step(0.1, 50.0, 140.0, false, Hint::default()));
        assert!(!s.knows);
    }
}
