use crate::stands::*;
use glam::Vec2;

#[test]
fn there_is_always_a_bicycle_and_the_same_one_on_the_same_day() {
    let mut second = 0;
    for day in 0..60 {
        for (i, s) in STANDS.iter().enumerate() {
            let there = filled(i, day);
            assert_eq!(there, filled(i, day));
            assert!(there[0].is_some_and(|b| b.private != s.hire), "{} on day {day}", s.id);
            assert!(there[2].is_some_and(|b| b.private && b.model == "tallow_sprint"), "a racer is always somebody's");
            // The green ones are known by their colour.
            assert!(there.iter().flatten().all(|b| b.private == (b.paint != GREEN)));
            second += (s.hire && there[1].is_some()) as usize;
        }
        assert!(filled(0, day)[1].is_some(), "two at the start");
    }
    // Of 5 times 60, the 60 at the start are certain and of the others about three in four.
    assert!((200..290).contains(&second), "{second}");
}

#[test]
fn the_racers_are_not_all_of_one_colour() {
    let paints: std::collections::BTreeSet<u32> = (0..60).filter_map(|day| filled(2, day)[2]).map(|b| b.paint).collect();
    assert!(paints.len() >= 3, "{paints:?}");
}

#[test]
fn a_stand_keeps_to_its_ground() {
    for s in &STANDS {
        let all = blocks(s, 0.16);
        for b in &all {
            let d = Vec2::new(b.centre.x, b.centre.z) - Vec2::from(s.at);
            let reach = d.abs() + Vec2::new(b.size.x, b.size.z) / 2.0;
            assert!(reach.x <= HALF.x + 1e-3 && reach.y <= HALF.y + 1e-3, "{}: {b:?}", s.id);
            // Nothing to stumble over, and nothing hits a head.
            let low = b.centre.y - b.size.y / 2.0 - 0.16;
            assert!(b.solid || b.centre.y + b.size.y / 2.0 < 0.18 || low > 1.9, "{}: {b:?}", s.id);
        }
        assert_eq!(all.iter().any(|b| b.colour == GREEN), s.hire, "only the green ones have a sign");
    }
}

#[test]
fn the_stands_are_far_apart() {
    for (i, a) in STANDS.iter().enumerate() {
        for b in &STANDS[i + 1..] {
            let d = Vec2::from(a.at).distance(b.at.into());
            assert!(d > 200.0, "{} and {}: {d}", a.id, b.id);
        }
    }
}

#[test]
fn left_is_to_the_left_of_where_the_bicycles_look() {
    let s = Stand { yaw: std::f32::consts::FRAC_PI_2, ..STANDS[0] };
    let middle = Vec2::from(s.at);
    // Looking along +x, left is -z.
    assert!((s.point(0.0, 1.0) - middle - Vec2::X).length() < 1e-4);
    assert!((s.point(1.0, 0.0) - middle + Vec2::Y).length() < 1e-4);
}
