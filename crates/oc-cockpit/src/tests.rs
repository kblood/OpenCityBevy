use crate::*;
use glam::Vec3;

fn normal(t: &Triangle) -> Vec3 {
    (t.at[1] - t.at[0]).cross(t.at[2] - t.at[0]).normalize_or_zero()
}

/// From one end of a shape to the other.
fn ends(p: &Parts) -> (Vec3, Vec3) {
    p.0.iter().flat_map(|t| t.at).fold((Vec3::MAX, Vec3::MIN), |(low, high), c| (low.min(c), high.max(c)))
}

fn dashes() -> impl Iterator<Item = Dash> {
    Style::ALL.into_iter().flat_map(|style| {
        // A car, an old open one with hardly any depth, and a bus.
        [(0.36, 0.60, 0.72, 0.0), (0.36, 0.06, 0.60, 0.0), (0.70, 0.37, 1.14, 0.077)].map(|(eye, deep, wide, lift)| Dash {
            eye,
            top: 1.0,
            near: 0.56,
            far: 0.56 + deep,
            wide,
            lift,
            style,
            speed: Face::speed(50.0),
        })
    })
}

#[test]
fn a_speedometer_goes_a_little_over_the_top_speed() {
    for (top, tens) in [(52.0, 24), (30.0, 12), (13.7, 8), (15.0, 8), (4.0, 8)] {
        let face = Face::speed(top);
        assert_eq!(face, Face::Speed(tens), "{top} m/s");
        assert!(face.part(top) < 1.0 && face.part(0.0) == 0.0);
        assert!((face.part(tens as f32 / 0.36) - 1.0).abs() < 1e-5 && face.part(-3.0) > 0.0);
    }
    for face in [Face::Speed(12), Face::Fuel, Face::Height, Face::Climb] {
        assert!(face.turn(0.7) > face.turn(0.3), "{face:?} goes with the clock");
        assert_eq!((face.turn(-1.0), face.turn(2.0)), (face.turn(0.0), face.turn(1.0)), "{face:?} stops at its ends");
    }
}

/// Rings and all, whatever the room is, and no larger than they may be where there is much of it.
#[test]
fn a_row_of_dials_stays_in_its_place() {
    for count in [2, 3] {
        for (left, right) in [(0.21, 0.05), (0.02, -0.25), (0.9, -0.9)] {
            let (r, at) = row(left, right, count, 0.048);
            assert!(at.len() == count && r > 0.02 && r <= 0.048);
            assert!(at[0] + r * 1.07 < left + 1e-5 && at[count - 1] - r * 1.07 > right - 1e-5, "{at:?}, half {r}");
            assert!(at.windows(2).all(|m| m[0] - m[1] > r * 2.2) && (at[0] + at[count - 1] - left - right).abs() < 1e-5);
        }
    }
    assert_eq!(row(0.9, -0.9, 3, 0.048).0, 0.048);
}

/// Whoever sits before it sees the front of the dials, and nothing of the dashboard is before them.
#[test]
fn the_dials_are_in_sight() {
    for dash in dashes() {
        let eye = Vec3::new(dash.eye, dash.top + 0.25, 0.0);
        let parts = dash.parts();
        for (middle, r, _) in dash.dials() {
            // The lid may be over the uppermost marks.
            for to in [Vec3::ZERO, Vec3::X * 0.6, Vec3::X * -0.6, Vec3::Y * -0.6, Vec3::Y * 0.5].map(|by| middle + by * r - Vec3::Z * 0.004)
            {
                let way = to - eye;
                for t in &parts.0 {
                    let (a, u, v) = (t.at[0], t.at[1] - t.at[0], t.at[2] - t.at[0]);
                    let p = way.cross(v);
                    let det = u.dot(p);
                    if det.abs() < 1e-9 {
                        continue;
                    }
                    let q = (eye - a).cross(u);
                    let (x, y, far) = ((eye - a).dot(p) / det, way.dot(q) / det, v.dot(q) / det);
                    let hit = x >= 0.0 && y >= 0.0 && x + y <= 1.0 && far > 0.0 && far < 0.998;
                    assert!(!hit, "{:?}, lift {}: something is before the dial at {middle}", dash.style, dash.lift);
                }
            }
        }
    }
}

/// What the game counts on so that no road is lost: nothing is over the lid, and little before the edge but the levers.
#[test]
fn nothing_of_a_dashboard_is_higher_than_it_says() {
    for dash in dashes() {
        let (low, high) = ends(&dash.parts());
        assert!(high.y <= dash.top + dash.lift + Dash::HIGH + 1e-4, "{:?}: {high}", dash.style);
        assert!(high.x <= dash.wide + 1e-4 && low.x >= -dash.wide - 1e-4, "{:?}: {low} {high}", dash.style);
        assert!(low.z > dash.near - 0.2 && high.z <= dash.far.max(dash.near + 0.041) + 1e-4, "{:?}: {low} {high}", dash.style);
        for t in dash.parts().0.iter().filter(|t| t.at.iter().any(|c| c.y > dash.top + dash.lift + 0.001)) {
            assert!(t.at.iter().all(|c| c.z >= dash.near - Dash::BEFORE - 1e-4), "{:?}: the lid is nearer than it says", dash.style);
        }
    }
}

/// The hands are on the rim, and all wheels are as large; so one can take the place of another.
#[test]
fn every_wheel_has_its_rim_where_the_hands_are() {
    for rim in Rim::ALL {
        let parts = wheel(rim);
        let far = parts.0.iter().flat_map(|t| t.at).map(|c| c.truncate().length()).fold(0.0, f32::max);
        assert!((0.178..0.190).contains(&far), "{rim:?}: {far}");
        let (low, high) = ends(&parts);
        assert!(low.z > -0.04 && high.z < 0.03, "{rim:?}: {low} {high}");
        // It is closed all round.
        for i in 0..12 {
            let (s, c) = (i as f32 / 12.0 * std::f32::consts::TAU).sin_cos();
            let at = Vec3::new(s, c, 0.0) * 0.17;
            assert!(parts.0.iter().any(|t| t.at.iter().all(|c| c.distance(at) < 0.075)), "{rim:?} is open at {at}");
        }
    }
}

/// All flat faces of dials, needles and mirrors look at the driver, or they would not be drawn.
#[test]
fn whatever_is_flat_looks_at_the_driver() {
    for style in Style::ALL {
        for face in [Face::Speed(12), Face::Speed(28), Face::Fuel, Face::Height, Face::Climb] {
            let mut p = needle(0.05);
            dial(&mut p, Vec3::ZERO, 0.05, face, style);
            assert!(p.0.iter().all(|t| normal(t).z < -0.99), "{style:?} {face:?}");
            // The needle is nearer than everything under it.
            let mut only = Parts::default();
            dial(&mut only, Vec3::ZERO, 0.05, face, style);
            assert!(ends(&only).0.z > ends(&needle(0.05)).1.z, "{style:?} {face:?}");
        }
    }
    let glass = mirror(Vec3::ZERO, 0.17, 0.045);
    assert!(glass.0.iter().filter(|t| t.at.iter().all(|c| c.z < -0.001)).all(|t| normal(t).z < -0.99));
    let (low, high) = ends(&glass);
    assert!(low.y > -0.06 && high.y < 0.01 && high.x - low.x < 0.171, "{low} {high}");
}

#[test]
fn it_is_all_a_little_furniture() {
    for dash in dashes() {
        assert!((250..560).contains(&dash.parts().0.len()), "{:?}: {}", dash.style, dash.parts().0.len());
    }
    assert!(Rim::ALL.into_iter().all(|r| wheel(r).0.len() < 380) && needle(1.0).0.len() < 12);
}
