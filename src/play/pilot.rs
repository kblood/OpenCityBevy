//! Boats and aircraft with the keys a player has: pressed or not, looking only at what the instruments show. Plain functions, so that
//! a whole flight can be tried without the game.

use bevy::{
    math::Vec3Swizzles,
    prelude::{KeyCode, Vec2, Vec3},
};
use oc_air::spec::Spec;

/// What somebody at the controls knows.
#[derive(Clone, Copy, Debug)]
pub struct Now {
    pub at: Vec3,
    pub yaw: f32,
    pub velocity: Vec3,
    /// Over what is below.
    pub height: f32,
    /// Right side down, radians.
    pub roll: f32,
    /// How fast the climb grows, m/s²: what one feels in the seat.
    pub lift: f32,
}
impl Now {
    fn ahead(&self) -> Vec2 {
        Vec2::new(self.yaw.sin(), self.yaw.cos())
    }
    fn left(&self) -> Vec2 {
        Vec2::new(self.yaw.cos(), -self.yaw.sin())
    }
    pub(super) fn along(&self) -> f32 {
        self.velocity.xz().dot(self.ahead())
    }
    /// How far to the left a way lies.
    fn off(&self, way: Vec2) -> f32 {
        super::turn(self.yaw, way.x.atan2(way.y))
    }
    fn down(&self) -> bool {
        self.height < 0.35
    }
}

type Keys = Vec<KeyCode>;

/// Presses the one key while a value is too low and the other while it is too high.
fn hold(keys: &mut Keys, now: f32, want: f32, slack: f32, more: KeyCode, less: KeyCode) {
    if now < want - slack {
        keys.push(more);
    } else if now > want + slack {
        keys.push(less);
    }
}

/// Straight there by boat; with `stop` it comes to rest there.
pub fn sail(n: &Now, to: Vec2, near: f32, stop: bool) -> (Keys, bool) {
    let mut keys = Keys::new();
    let way = to - n.at.xz();
    let (far, along) = (way.length(), n.along());
    if far < near {
        if stop && along.abs() > 0.6 {
            keys.push(if along > 0.0 { KeyCode::KeyS } else { KeyCode::KeyW });
            return (keys, false);
        }
        return (keys, true);
    }
    let off = n.off(way);
    hold(&mut keys, 0.0, off, 0.05, KeyCode::KeyA, KeyCode::KeyD);
    // Slower round sharp corners, and in time before the end.
    let most = if off.abs() > 0.9 { 4.0 } else { 40.0f32 }.min(if stop { (2.4 * (far - near * 0.4).max(0.0)).sqrt() + 0.8 } else { 40.0 });
    hold(&mut keys, along, most, 0.6, KeyCode::KeyW, KeyCode::KeyS);
    (keys, false)
}

/// There at a pace by a boat that slides, as the airboat does: it steers only while its propeller blows, and goes on sideways for a
/// long time. So the bow points to where the push has to go, and not to the place itself.
pub fn slide(n: &Now, to: Vec2, near: f32, pace: f32) -> (Keys, bool) {
    let mut keys = Keys::new();
    let way = to - n.at.xz();
    if way.length() < near {
        return (keys, true);
    }
    let way = way.normalize();
    let lacks = way * pace - n.velocity.xz();
    let off = n.off(lacks + way * 6.0);
    hold(&mut keys, 0.0, off, 0.05, KeyCode::KeyA, KeyCode::KeyD);
    if lacks.dot(n.ahead()) > 0.5 || off.abs() > 1.0 {
        keys.push(KeyCode::KeyW);
    }
    (keys, false)
}

/// Backwards on wheels, no faster than `pace`: S held for two seconds makes 11 m/s, and nobody looks what is behind.
pub fn back(n: &Now, pace: f32) -> Keys {
    if n.along() > -pace { vec![KeyCode::KeyS] } else { Keys::new() }
}

/// Straight there on wheels or floats: a plane, and a car where there is no road.
pub fn taxi(plane: bool, n: &Now, to: Vec2, near: f32, pace: f32) -> (Keys, bool) {
    let mut keys = Keys::new();
    let way = to - n.at.xz();
    if way.length() < near {
        return (keys, true);
    }
    let off = n.off(way);
    hold(&mut keys, 0.0, off, 0.05, KeyCode::KeyA, KeyCode::KeyD);
    let pace = if off.abs() > 0.4 { pace.min(3.5) } else { pace };
    if plane {
        // The lever stays where W put it, and pushes on while it comes back: a short push, and then back with it.
        keys.push(if n.along() < pace * 0.5 { KeyCode::KeyW } else { KeyCode::ShiftLeft });
    } else {
        hold(&mut keys, n.along(), pace, 0.6, KeyCode::KeyW, KeyCode::KeyS);
    }
    (keys, false)
}

/// Up and through a place in the air, `near` metres past it at most. A plane takes off by itself, the way it stands.
pub fn fly(spec: &Spec, n: &Now, to: Vec3, near: f32) -> (Keys, bool) {
    let mut keys = Keys::new();
    let way = to.xz() - n.at.xz();
    if way.length() < near && !n.down() {
        return (keys, true);
    }
    if spec.is_heli() {
        hover(n, way, to.y, None, &mut keys);
        return (keys, false);
    }
    let speed = n.velocity.length();
    if n.down() {
        // As somebody does who has read the first line of the help: W until it is fast, then S.
        keys.push(if speed < spec.stall() * 1.2 { KeyCode::KeyW } else { KeyCode::KeyS });
        if n.off(way).abs() < 0.6 {
            hold(&mut keys, 0.0, n.off(way), 0.02, KeyCode::KeyA, KeyCode::KeyD);
        }
        return (keys, false);
    }
    glide(spec, n, n.off(way), ((to.y - n.at.y) * 0.35).clamp(-4.0, 4.0), spec.cruise, &mut keys);
    (keys, false)
}

/// Heading, climb and speed of a plane in the air. `off` is the turn still to make, to the left.
fn glide(spec: &Spec, n: &Now, off: f32, climb: f32, pace: f32, keys: &mut Keys) {
    let speed = n.velocity.length();
    // Slow it leans only a little, and just over the ground not at all.
    let most = if n.height < 25.0 || speed < spec.stall() * 1.4 { ((n.height - 2.0) * 0.04).clamp(0.0, 0.3) } else { 0.7 };
    let lean = (off * 1.4).clamp(-most, most);
    if lean.abs() > 0.05 {
        hold(keys, -n.roll, lean, 0.08, KeyCode::KeyA, KeyCode::KeyD);
    }
    let climb = if speed < spec.stall() * 1.25 { climb.min(0.0) } else { climb };
    // A key is all or nothing, so it is let go before the climb is there.
    hold(keys, n.velocity.y + n.lift * 0.3, climb, 0.6, KeyCode::KeyS, KeyCode::KeyW);
    hold(keys, speed, pace + climb.max(0.0), 1.0, KeyCode::Space, KeyCode::ShiftLeft);
}

/// Down on a runway or on the water: over `at` along `yaw`, and to a stop. It must come from the right side and not too high.
pub fn land(spec: &Spec, n: &Now, at: Vec2, yaw: f32) -> (Keys, bool) {
    let mut keys = Keys::new();
    if spec.is_heli() {
        let way = at - n.at.xz();
        if n.down() && way.length() < 6.0 {
            return (keys, n.velocity.length() < 0.5);
        }
        let over = way.length() < 1.6 && n.velocity.xz().length() < 1.6;
        hover(n, way, if over { -999.0 } else { n.at.y - n.height + 9.0 }, Some(yaw), &mut keys);
        return (keys, false);
    }
    if n.down() {
        keys.push(KeyCode::ShiftLeft);
        return (keys, n.velocity.length() < 0.5);
    }
    let (line, left) = (Vec2::new(yaw.sin(), yaw.cos()), Vec2::new(yaw.cos(), -yaw.sin()));
    let (to_go, aside) = ((at - n.at.xz()).dot(line), (n.at.xz() - at).dot(left));
    let off = super::turn(n.yaw, yaw - (aside * 0.02).clamp(-0.6, 0.6));
    let pace = spec.stall() * 1.35;
    let climb = if n.height < 3.5 { -0.8 } else { ((to_go * 0.1 - n.height) * 0.4 - pace * 0.1).clamp(-4.0, 1.0) };
    glide(spec, n, off, climb, if n.height < 2.0 { 0.0 } else { pace }, &mut keys);
    // On the floats or wheels W is the throttle, so the last metre comes by itself.
    keys.retain(|k| n.height > 2.0 || *k != KeyCode::KeyW);
    (keys, false)
}

/// A helicopter over a place, `up` metres high; far away it looks where it goes.
fn hover(n: &Now, way: Vec2, up: f32, yaw: Option<f32>, keys: &mut Keys) {
    let far = way.length();
    let face = if far > 25.0 { n.off(way) } else { yaw.map_or(0.0, |y| super::turn(n.yaw, y)) };
    let clear = n.height > 6.0 || up < -900.0;
    if clear && face.abs() > 0.1 {
        keys.push(if face > 0.0 { KeyCode::KeyQ } else { KeyCode::KeyE });
    }
    // Up first, and slower while it is still far too low.
    let most = if !clear {
        0.0
    } else if up - n.at.y > 15.0 {
        8.0
    } else {
        26.0
    };
    let more = (way * 0.22).clamp_length_max(most) - n.velocity.xz();
    let slack = if far < 12.0 { 0.5 } else { 1.2 };
    hold(keys, 0.0, more.dot(n.ahead()), slack, KeyCode::KeyW, KeyCode::KeyS);
    hold(keys, 0.0, more.dot(n.left()), slack, KeyCode::KeyA, KeyCode::KeyD);
    hold(keys, n.at.y, up, 0.8, KeyCode::Space, KeyCode::ShiftLeft);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collide::World;
    use oc_air::{
        STEP,
        controls::{Hands, Sticks},
        flight::Craft,
        land::Land,
    };

    struct Flight<'a> {
        spec: Spec,
        craft: Craft,
        hands: Hands,
        land: Land<'a>,
        t: f32,
        slowest: f32,
    }
    impl Flight<'_> {
        /// Thirty times a second the keys are chosen anew, as in the game.
        fn on(&mut self, limit: f32, mut keys: impl FnMut(&Spec, &Now) -> (Keys, bool)) {
            let end = self.t + limit;
            let mut climb = self.craft.velocity.y;
            while self.t < end {
                let c = &self.craft;
                let now = Now {
                    at: c.at,
                    yaw: c.yaw(),
                    velocity: c.velocity,
                    height: c.height(&self.land),
                    roll: c.attitude().1,
                    lift: (c.velocity.y - climb) * 30.0,
                };
                climb = c.velocity.y;
                let (keys, there) = keys(&self.spec, &now);
                if there {
                    return;
                }
                let both = |a: KeyCode, b: KeyCode| f32::from(keys.contains(&a)) - f32::from(keys.contains(&b));
                let main = Vec2::new(both(KeyCode::KeyD, KeyCode::KeyA), both(KeyCode::KeyW, KeyCode::KeyS));
                let sticks =
                    Sticks { main, turn: both(KeyCode::KeyE, KeyCode::KeyQ), power: both(KeyCode::Space, KeyCode::ShiftLeft), fine: false };
                for _ in 0..4 {
                    let controls = self.hands.steer(sticks, &self.craft, &self.spec, STEP);
                    let hits = self.craft.step(&self.spec, controls, &self.land, STEP);
                    assert!(hits.is_empty(), "{hits:?} at {:.1} s: {:?}", self.t, self.craft);
                    self.t += STEP;
                }
                if !self.craft.touching {
                    self.slowest = self.slowest.min(self.craft.speed());
                }
            }
            panic!("not there after {limit} s: {:?}", self.craft);
        }
    }
    fn flight<'a>(world: &'a World, id: &str, at: Vec3, yaw: f32) -> Flight<'a> {
        let mut craft = Craft::new(at, yaw);
        craft.engine = true;
        let land = Land { solids: world, wind: Vec2::new(2.0, 1.0) };
        Flight { spec: Spec::built_in(id), craft, hands: Hands::default(), land, t: 0.0, slowest: 99.0 }
    }

    /// Mission 14 with the keys, by the script's own places.
    #[test]
    fn ground_school_can_be_flown() {
        let world = World::default();
        let mut f = flight(&world, "plover_plane", Vec3::new(-835.0, 0.0, 40.0), -std::f32::consts::FRAC_PI_2);
        for to in [Vec2::new(-868.0, 40.0), Vec2::new(-884.0, 46.0), Vec2::new(-896.0, 34.0), Vec2::new(-900.0, 10.0)] {
            f.on(40.0, |_, n| taxi(true, n, to, 4.0, 5.0));
        }
        let places = [[-900.0, 60.0, -420.0], [-420.0, 120.0, 0.0], [490.0, 140.0, -150.0], [670.0, 140.0, 38.0], [490.0, 140.0, 230.0]];
        let more = [[72.0, 140.0, 90.0], [-304.0, 130.0, 314.0], [-275.0, 120.0, -308.0], [-700.0, 80.0, -620.0], [-900.0, 48.0, -600.0]];
        for to in places.into_iter().chain(more) {
            f.on(90.0, |s, n| fly(s, n, to.into(), 60.0));
        }
        f.on(90.0, |s, n| land(s, n, Vec2::new(-900.0, -120.0), 0.0));
        let c = &f.craft;
        assert!(f.slowest > 11.5, "slowest {}", f.slowest);
        assert!((c.at.x + 900.0).abs() < 9.0 && c.at.z.abs() < 190.0, "stands at {}", c.at);
        assert!(f.t < 330.0, "{} s", f.t);
    }

    /// Mission 16 with the keys, by the script's own places and paces.
    #[test]
    fn the_airboat_stays_on_the_lake() {
        use oc_water::{
            boat::{self, Boat, Helm, Model},
            water::{LAKE, LAKE_RADII, Sea},
        };
        let m = Model::read(include_str!("../../assets/boats/reed_airboat.json")).unwrap();
        let wind = Vec2::new(2.0, 1.0);
        let mut b = Boat::new(Vec2::new(-187.6, 577.2), 0.0, &Sea::new(0.0, wind, 0.0, 1.0));
        let (mut steps, mut news) = (0u32, Vec::new());
        let script = include_str!("../../scripts/play/main-16-shallow-end.txt");
        let ways: Vec<Vec<f32>> = script
            .lines()
            .filter_map(|l| l.strip_prefix("sail "))
            .map(|l| l.split_whitespace().map(|n| n.parse().unwrap()).collect())
            .collect();
        assert_eq!(ways.len(), 12);
        for (n, way) in ways.into_iter().enumerate() {
            let end = steps + 40 * 120;
            loop {
                let (at, velocity) = (b.at, b.velocity);
                let (keys, there) =
                    slide(&Now { at, yaw: b.yaw, velocity, height: 0.0, roll: 0.0, lift: 0.0 }, Vec2::new(way[0], way[1]), way[2], way[3]);
                if there {
                    break;
                }
                assert!(steps < end, "not at {way:?}: {at}, {velocity}");
                let both = |a: KeyCode, b: KeyCode| f32::from(keys.contains(&a)) - f32::from(keys.contains(&b));
                let helm = Helm { drive: both(KeyCode::KeyW, KeyCode::KeyS), steer: both(KeyCode::KeyA, KeyCode::KeyD), brake: false };
                for _ in 0..4 {
                    let sea = Sea::new(f64::from(steps) * f64::from(boat::STEP), wind, 0.0, 1.0);
                    b.step(&m, &helm, [true, false, false, false], &sea, &mut news);
                    steps += 1;
                }
                let part = (b.at.xz() - LAKE) / LAKE_RADII;
                assert!(part.length() < 1.0, "ashore at {} on the way to {way:?}", b.at);
                // The jetty reaches out to z = 583; the boat starts and ends beside it, and passes its end between the marker poles.
                let clear = (b.at.x + 190.0).abs() > 4.0 || b.at.z > 588.0;
                assert!(clear || !(5..8).contains(&n), "into the jetty at {} on the way to {way:?}", b.at);
            }
        }
        assert!(b.velocity.length() < 8.0 && steps < 130 * 120, "{} m/s after {steps} steps", b.velocity.length());
    }

    #[test]
    fn a_helicopter_and_a_seaplane_come_down_where_they_should() {
        let world = World::default();
        let mut f = flight(&world, "kestrel_heli", Vec3::new(-820.0, 0.0, 0.0), -std::f32::consts::FRAC_PI_2);
        f.on(120.0, |s, n| fly(s, n, Vec3::new(585.0, 130.0, -60.0), 40.0));
        f.on(90.0, |s, n| land(s, n, Vec2::new(585.0, -60.0), 0.0));
        assert!(f.craft.at.distance(Vec3::new(585.0, 0.0, -60.0)) < 4.0, "{:?}", f.craft);

        let mut f = flight(&world, "pelican_seaplane", Vec3::new(632.0, -2.0, 238.6), std::f32::consts::FRAC_PI_2);
        f.on(120.0, |s, n| fly(s, n, Vec3::new(1010.0, 60.0, 360.0), 60.0));
        f.on(120.0, |s, n| fly(s, n, Vec3::new(1220.0, 45.0, 370.0), 40.0));
        f.on(120.0, |s, n| land(s, n, Vec2::new(940.0, 180.0), -std::f32::consts::FRAC_PI_2));
        assert!(f.craft.at.xz().distance(Vec2::new(800.0, 200.0)) < 70.0, "{:?}", f.craft);
    }
}
