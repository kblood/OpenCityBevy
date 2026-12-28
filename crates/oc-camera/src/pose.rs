//! Where the camera may be: in the player's hand, and free in photo mode while the world stands still.

use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

/// The colour filters of photo mode, by the number the shaders know them by.
pub const FILTERS: [&str; 10] = [
    "As it is",
    "Old postcard",
    "Black and white",
    "Evening gold",
    "Cold morning",
    "Neon",
    "Four greens",
    "Newsprint",
    "Faded",
    "Blueprint",
];

/// Ahead of a camera with this yaw and pitch; a positive pitch looks down.
pub fn ahead(yaw: f32, pitch: f32) -> Vec3 {
    let ((sy, cy), (sp, cp)) = (yaw.sin_cos(), pitch.sin_cos());
    Vec3::new(sy * cp, -sp, cy * cp)
}

/// The yaw and pitch of a direction.
pub fn angles(forward: Vec3) -> (f32, f32) {
    (forward.x.atan2(forward.z), -forward.y.clamp(-1.0, 1.0).asin())
}

// ---- in the hand --------------------------------------------------------------------------------------------------------

/// The fields of view of the phone, in degrees, from wide to near.
pub const LENSES: [f32; 5] = [64.0, 46.0, 32.0, 20.0, 12.0];

pub fn times(lens: usize) -> String {
    let by = (LENSES[0].to_radians() * 0.5).tan() / (LENSES[lens.min(LENSES.len() - 1)].to_radians() * 0.5).tan();
    format!("{by:.1}x")
}

/// How much closer one looks while the aim button is held.
pub const LEAN: f32 = 0.72;

/// How far up one looks through the phone, in radians: 75 degrees, for birds and towers. Core turns the view no further.
pub const STEEPEST: f32 = 1.309;
/// Up to here the phone stays before the face.
const LEVEL: f32 = 0.6;
/// Over the hair.
const OVER: f32 = 0.38;

/// From the feet, where the phone is held: ahead of the head, or on a long arm to look back at oneself. `sweep` is how far
/// something small gets from a point along a way before it meets a wall.
pub fn in_hand(feet: Vec3, yaw: f32, pitch: f32, own: bool, sweep: impl Fn(Vec3, Vec3, f32) -> f32) -> (Vec3, Vec3) {
    let head = feet + Vec3::Y * 1.62;
    if own {
        // Up and a little to the side, so that there is a city behind the face.
        let arm = (ahead(yaw + 0.22, 0.0) + Vec3::Y * 0.1).normalize();
        // With a wall close by the arm is short, but the phone is never behind the wall.
        let eye = head + arm * sweep(head, arm, 1.5);
        return (eye, (head + Vec3::Y * 0.02 - ahead(yaw, 0.0).cross(Vec3::Y) * 0.22 - eye).normalize());
    }
    let level = ahead(yaw, 0.0);
    let out = (sweep(head, level, 0.7) - 0.1).max(0.0);
    let mut eye = head + level * out;
    // Close to a wall the arm is short, and whoever looks steeply up from there would see their own forehead: the phone goes over it.
    let lift = OVER * ((-pitch - LEVEL) / (STEEPEST - LEVEL)).clamp(0.0, 1.0) * (1.0 - out / 0.6);
    if lift > 0.0 {
        eye.y += (sweep(eye, Vec3::Y, lift + 0.1) - 0.1).max(0.0);
    }
    (eye, ahead(yaw, pitch))
}

// ---- photo mode ---------------------------------------------------------------------------------------------------------

/// Metres from where it began, and over the ground.
pub const REACH: f32 = 30.0;
pub const LOW: f32 = 0.35;
pub const HIGH: f32 = 25.0;
const TILT: f32 = 45.0;
const FOV: (f32, f32) = (12.0, 80.0);
/// A camera this thick does not look into walls. One that began closer to a wall than that is held by the thinner ones, because
/// a sweep does not see a wall that it starts in.
const THICK: [f32; 3] = [0.25, 0.1, 0.0];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moves {
    /// Right, and ahead.
    pub go: Vec2,
    pub up: f32,
    /// Radians: right, and up.
    pub look: Vec2,
    pub fast: bool,
    /// Steps of the wheel, forward is nearer.
    pub wheel: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rig {
    pub eye: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    /// Degrees to the right.
    pub tilt: f32,
    /// Degrees from the top to the bottom.
    pub fov: f32,
    pub hour: f32,
    pub filter: usize,
    /// A number of [`BLURS`].
    pub blur: usize,
    /// Metres; `None` is what stands in the middle of the picture.
    pub focus: Option<f32>,
}

/// How much what is not sharp is blurred: the radius of a point far away, as a part of the picture's height.
pub const BLURS: [(&str, f32); 4] = [("none", 0.0), ("soft", 0.009), ("medium", 0.016), ("strong", 0.028)];
/// The nearest and the farthest place that can be sharp by hand.
const FOCUS: (f32, f32) = (0.6, 80.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dial {
    Hour,
    Tilt,
    Zoom,
    Blur,
    Focus,
    Colours,
}
pub const DIALS: [Dial; 6] = [Dial::Hour, Dial::Tilt, Dial::Zoom, Dial::Blur, Dial::Focus, Dial::Colours];

/// The free camera, with the way back to where it began.
#[derive(Clone, Debug)]
pub struct Free {
    pub now: Rig,
    start: Rig,
    pub dial: usize,
}

impl Free {
    pub fn new(eye: Vec3, forward: Vec3, fov: f32, hour: f32) -> Free {
        let (yaw, pitch) = angles(forward);
        let now = Rig { eye, yaw, pitch, tilt: 0.0, fov: fov.clamp(FOV.0, FOV.1), hour, filter: 0, blur: 0, focus: None };
        Free { now, start: now, dial: 0 }
    }

    pub fn reset(&mut self) {
        self.now = self.start;
    }

    /// `ground` is the height of the floor below a point, `sweep` as for [`in_hand`], with the thickness.
    pub fn step(&mut self, moves: &Moves, dt: f32, ground: impl Fn(Vec3) -> f32, sweep: impl Fn(Vec3, Vec3, f32, f32) -> f32) {
        let r = &mut self.now;
        // Far zoomed in, the hand is slower.
        let slow = (r.fov / 60.0).min(1.0);
        r.yaw = (r.yaw - moves.look.x * slow).rem_euclid(TAU);
        r.pitch = (r.pitch - moves.look.y * slow).clamp(-1.45, 1.45);
        if moves.wheel != 0 {
            r.fov = (r.fov * 0.9f32.powi(moves.wheel)).clamp(FOV.0, FOV.1);
        }
        let level = ahead(r.yaw, 0.0);
        let right = level.cross(Vec3::Y);
        let way = right * moves.go.x + ahead(r.yaw, r.pitch) * moves.go.y + Vec3::Y * moves.up;
        let long = way.length().min(1.0) * if moves.fast { 12.0 } else { 4.0 } * dt;
        if long < 1e-5 {
            return;
        }
        // Along a wall rather than stuck to it: one direction after the other.
        let step = way.normalize() * long;
        let before = r.eye;
        for part in [Vec3::new(step.x, 0.0, 0.0), Vec3::new(0.0, 0.0, step.z), Vec3::new(0.0, step.y, 0.0)] {
            r.eye += glide(r.eye, part, &sweep);
        }
        let from = r.eye - self.start.eye;
        if from.length() > REACH {
            r.eye += glide(r.eye, self.start.eye + from.normalize() * REACH - r.eye, &sweep);
            // With a wall on the way back it does not go at all.
            if r.eye.distance(self.start.eye) > REACH + 0.01 {
                r.eye = before;
            }
        }
        let floor = ground(r.eye);
        let y = r.eye.y.clamp(floor + LOW, (floor + HIGH).max(self.start.eye.y));
        r.eye += glide(r.eye, Vec3::Y * (y - r.eye.y), &sweep);
    }

    /// Turns the chosen dial: `by` is in steps, a part of one while the key is held.
    pub fn turn(&mut self, by: f32) {
        let r = &mut self.now;
        match DIALS[self.dial] {
            Dial::Hour => r.hour = (r.hour + by * 0.5).rem_euclid(24.0),
            Dial::Tilt => {
                r.tilt = (r.tilt + by * 5.0).clamp(-TILT, TILT);
                // Easy to get level again.
                if r.tilt.abs() < 0.6 {
                    r.tilt = 0.0;
                }
            }
            Dial::Zoom => r.fov = (r.fov * 0.9f32.powf(by)).clamp(FOV.0, FOV.1),
            Dial::Blur => r.blur = (r.blur + if by > 0.0 { 1 } else { BLURS.len() - 1 }) % BLURS.len(),
            // Down from the nearest place it is again whatever stands in the middle, and up from there it begins with that place.
            Dial::Focus => {
                let to = r.focus.map_or(FOCUS.0, |at| at * 1.12f32.powf(by));
                r.focus = (to >= FOCUS.0 && (by > 0.0 || r.focus.is_some())).then_some(to.min(FOCUS.1));
                // Whoever turns it wants to see it.
                r.blur = r.blur.max(1);
            }
            Dial::Colours => {
                let step = if by > 0.0 { 1 } else { FILTERS.len() - 1 };
                r.filter = (r.filter + step) % FILTERS.len();
            }
        }
    }

    /// Whether the chosen dial turns on while its key is held.
    pub fn smooth(&self) -> bool {
        !matches!(DIALS[self.dial], Dial::Colours | Dial::Blur)
    }

    pub fn choose(&mut self, by: i32) {
        self.dial = (self.dial as i32 + by).rem_euclid(DIALS.len() as i32) as usize;
    }

    /// Name and value of each dial.
    pub fn dials(&self) -> [(&'static str, String); 6] {
        let r = &self.now;
        let minutes = (r.hour * 60.0).round() as u32 % (24 * 60);
        let tilt = r.tilt.round() as i32;
        [
            ("Hour", format!("{:02}:{:02}", minutes / 60, minutes % 60)),
            ("Tilt", if tilt == 0 { "level".into() } else { format!("{}° {}", tilt.abs(), if tilt > 0 { "right" } else { "left" }) }),
            ("Zoom", format!("{:.1}x", 30f32.to_radians().tan() / (r.fov.to_radians() * 0.5).tan())),
            ("Blur", BLURS[r.blur].0.into()),
            ("Sharp", r.focus.map_or("in the middle".into(), |at| format!("at {at:.1} m"))),
            ("Colours", FILTERS[r.filter].into()),
        ]
    }
}

/// As much of a way as the walls allow, and a hair less when they do not.
fn glide(from: Vec3, way: Vec3, sweep: impl Fn(Vec3, Vec3, f32, f32) -> f32) -> Vec3 {
    const HAIR: f32 = 0.02;
    let far = way.length();
    if far < 1e-6 {
        return Vec3::ZERO;
    }
    let to = way / far;
    let free = THICK.into_iter().map(|thick| sweep(from, to, far + HAIR, thick)).fold(far + HAIR, f32::min);
    to * (free - HAIR).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use oc_city::collide::{Kind, Obb, World};

    fn free() -> Free {
        Free::new(Vec3::new(0.0, 2.0, 0.0), Vec3::Z, 60.0, 12.0)
    }

    /// Steps of a twentieth of a second beside a wall with this middle and size.
    fn walk(f: &mut Free, (middle, size): (Vec3, Vec3), moves: Moves, steps: usize) {
        let solids = World::from_boxes(vec![Obb::new(middle, size, 0.0, 0.0, Kind::Solid)]);
        let ground = |at: Vec3| solids.ground(Vec2::new(at.x, at.z), at.y, 0.1);
        (0..steps).for_each(|_| f.step(&moves, 0.05, ground, |from, way, far, thick| solids.sweep(from, way, far, thick)));
    }

    #[test]
    fn no_way_leads_through_a_wall() {
        // It begins closer to the wall than it is thick.
        let mut f = free();
        let right = Moves { go: Vec2::X, fast: true, ..Default::default() };
        walk(&mut f, (Vec3::new(-0.25, 2.0, 0.0), Vec3::new(0.2, 8.0, 40.0)), right, 40);
        assert!(f.now.eye.x > -0.15, "{}", f.now.eye);
        // Round the end of a wall and on along its back, where the reach pulls it towards the wall.
        let mut f = free();
        let wall = (Vec3::new(4.95, 2.0, 35.0), Vec3::new(0.1, 60.0, 50.0));
        walk(&mut f, wall, Moves { go: -Vec2::X, ..Default::default() }, 40);
        walk(&mut f, wall, Moves { go: Vec2::Y, fast: true, ..Default::default() }, 400);
        assert!(f.now.eye.x > 5.0 && f.now.eye.z > 25.0, "{}", f.now.eye);
        assert!(f.now.eye.distance(f.start.eye) < REACH + 0.02);
    }

    #[test]
    fn it_stays_in_its_reach_over_the_ground_and_out_of_walls() {
        let mut f = free();
        // A wall at x = -5: right is towards -x when one looks along +z.
        let sweep = |from: Vec3, way: Vec3, far: f32, thick: f32| if way.x < 0.0 { far.min((from.x + 5.0 - thick).max(0.0)) } else { far };
        let right = Moves { go: Vec2::X, fast: true, ..Default::default() };
        (0..200).for_each(|_| f.step(&right, 0.05, |_| 0.0, sweep));
        assert!((-4.8..-4.5).contains(&f.now.eye.x), "{:?}", f.now.eye);
        let down = Moves { up: -1.0, ..right };
        (0..200).for_each(|_| f.step(&Moves { go: Vec2::ZERO, ..down }, 0.05, |_| 0.0, sweep));
        assert_eq!(f.now.eye.y, LOW);
        let up = Moves { go: Vec2::new(0.0, 1.0), up: 1.0, ..right };
        (0..400).for_each(|_| f.step(&up, 0.05, |_| 0.0, sweep));
        assert!(f.now.eye.y <= HIGH && f.now.eye.distance(Vec3::new(0.0, 2.0, 0.0)) <= REACH + 0.01, "{:?}", f.now.eye);
        f.reset();
        assert_eq!(f.now.eye, Vec3::new(0.0, 2.0, 0.0));
    }

    #[test]
    fn the_dials_turn_and_read_well() {
        let mut f = free();
        f.turn(-26.0);
        f.choose(1);
        f.turn(3.0);
        f.choose(1);
        f.turn(100.0);
        f.choose(1);
        f.turn(-1.0);
        assert!(!f.smooth());
        f.choose(1);
        (0..5).for_each(|_| f.turn(1.0));
        f.choose(1);
        f.turn(-1.0);
        let shown: Vec<String> = f.dials().into_iter().map(|d| d.1).collect();
        assert_eq!(shown, ["23:00", "15° right", "5.5x", "strong", "at 0.9 m", "Blueprint"]);
        assert!(!f.smooth());
        f.choose(-1);
        (0..9).for_each(|_| f.turn(-1.0));
        assert_eq!(f.now.focus, None, "back to what stands in the middle");
        f.choose(-4);
        assert_eq!((f.dial, f.now.fov), (0, 12.0));
        f.choose(-1);
        assert_eq!(f.dial, 5);
    }

    #[test]
    fn whoever_looks_steeply_up_sees_neither_their_own_head_nor_the_inside_of_a_ceiling() {
        // The corner of the widest picture is 52 degrees from its middle.
        let corner = 52f32.to_radians().cos();
        for gap in (0..8).map(|i| i as f32 * 0.1) {
            let wall = |_: Vec3, way: Vec3, far: f32| if way.y > 0.5 { far } else { far.min(gap) };
            let (eye, way) = in_hand(Vec3::ZERO, 0.0, -STEEPEST, false, wall);
            assert!((way.y - 75f32.to_radians().sin()).abs() < 1e-3 && eye.z <= (gap - 0.1).max(0.0) + 1e-5);
            // Face and hair: 13 cm to every side, up to 1.82 m.
            for (y, z) in [(1.62, 0.13), (1.74, 0.13), (1.82, 0.06), (1.82, -0.1)] {
                for x in [-0.09, 0.0, 0.09] {
                    let seen = (Vec3::new(x, y, z) - eye).normalize().dot(way);
                    assert!(seen < corner, "{gap} m before a wall one sees one's head at {y} {z} from {eye}: {seen}");
                }
            }
            // Under a ceiling at 1.9 m, which stops something 12 cm thick at 1.78 m.
            let low = |from: Vec3, way: Vec3, far: f32| if way.y > 0.5 { far.min(1.78 - from.y) } else { far.min(gap) };
            assert!(in_hand(Vec3::ZERO, 0.0, -STEEPEST, false, low).0.y < 1.7);
            // As far up as without the phone nothing has changed.
            assert_eq!(in_hand(Vec3::ZERO, 0.0, -LEVEL, false, wall).0.y, 1.62);
        }
        assert!((in_hand(Vec3::ZERO, 0.0, -STEEPEST, false, |_, _, far| far).0.y - 1.62).abs() < 1e-4, "in the open it stays where it is");
    }

    #[test]
    fn the_hand_holds_the_phone_before_the_face_and_not_in_a_wall() {
        let feet = Vec3::new(3.0, 0.0, 4.0);
        let (eye, way) = in_hand(feet, 0.0, 0.1, false, |_, _, far| far);
        assert!(eye.distance(Vec3::new(3.0, 1.62, 4.6)) < 1e-4 && way.distance(ahead(0.0, 0.1)) < 1e-6);
        assert_eq!(in_hand(feet, 0.0, 0.0, false, |_, _, _| 0.0).0, Vec3::new(3.0, 1.62, 4.0));
        let (eye, way) = in_hand(feet, 0.0, 0.0, true, |_, _, far| far);
        assert!(eye.z > 5.3 && way.z < -0.9, "looks back at the face: {eye} {way}");
        let (eye, way) = in_hand(feet, 0.0, 0.0, true, |_, _, _| 0.2);
        assert!(eye.distance(feet + Vec3::Y * 1.62) < 0.21 && way.is_normalized(), "before the wall: {eye} {way}");
        let (yaw, pitch) = angles(ahead(1.2, -0.4));
        assert!((yaw - 1.2).abs() < 1e-5 && (pitch + 0.4).abs() < 1e-5);
        assert_eq!((times(0).as_str(), times(4).as_str()), ("1.0x", "5.9x"));
    }
}
