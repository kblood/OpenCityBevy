use crate::{
    account::{CHOICES, Choice, dollars},
    places::*,
};
use glam::Vec2;

#[test]
fn no_choice_makes_or_loses_money() {
    for (cash, savings) in [(0, 0), (99, 100), (100, 99), (750, 0), (0, 750), (12_345, 6_789)] {
        for c in CHOICES {
            let Some(out) = c.moves(cash, savings) else { continue };
            assert!(cash + out >= 0 && savings - out >= 0, "{c:?} of {cash} and {savings}");
            assert_eq!(out == 0, c == Choice::Leave);
        }
    }
    assert_eq!(Choice::TakeAll.moves(5, 750), Some(750));
    assert_eq!(Choice::PayAll.moves(5, 750), Some(-5));
    assert_eq!((Choice::Take(100).moves(500, 99), Choice::Pay(100).moves(99, 500)), (None, None));
    assert_eq!((Choice::TakeAll.moves(5, 0), Choice::PayAll.moves(0, 5)), (None, None), "nothing is nothing to move");
}

#[test]
fn sums_read_well() {
    assert_eq!([0, 999, 1_000, 1_234_567].map(dollars), ["$0", "$999", "$1,000", "$1,234,567"]);
}

#[test]
fn every_machine_is_used_from_the_front() {
    for (i, m) in MACHINES.iter().enumerate() {
        assert_eq!(near(m.stand(), REACH), Some(i), "{}", m.id);
        assert_eq!(near(m.point(0.0, -1.0), REACH), None, "{}: not through the wall", m.id);
        assert_eq!(near(m.point(0.0, 6.0), LEAVES), None);
        // Whoever stands there looks at it.
        let ahead = Vec2::new(m.yaw().sin(), m.yaw().cos());
        assert!(ahead.dot(Vec2::from(m.front) - m.stand()) > 0.7, "{}", m.id);
        assert!(MACHINES[..i].iter().all(|o| o.id != m.id && Vec2::from(o.front).distance(m.front.into()) > 40.0));
    }
}

#[test]
fn a_machine_is_one_solid_box_that_nothing_hides_the_screen_of() {
    for m in &MACHINES {
        let all = blocks(m);
        assert_eq!(all.iter().filter(|b| b.solid).count(), 1);
        for l in lit(m) {
            // How far something reaches out of the wall.
            let front = |b: &Block| (b.centre.z - m.front[1]) * m.out + b.size.z / 2.0;
            let over = all.iter().filter(|b| {
                let off = (b.centre - l.centre).abs() - (b.size + l.size) / 2.0;
                off.x < 0.0 && off.y < 0.0
            });
            assert!(over.map(front).all(|f| f < front(&l)), "{}", m.id);
        }
    }
}
