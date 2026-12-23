use crate::{
    fire::{Fires, News, State},
    serve::*,
    stations::{self, *},
    tank::{self, *},
};
use glam::{Vec2, Vec3};

const MODELS: [&str; 7] = ["mote_hatch", "fire_engine", "city_bus", "wisp_scooter", "tolvan_box", "skarv_gt", "nobody_knows"];

#[test]
fn a_full_tank_lasts_a_long_evening() {
    for m in MODELS {
        let d = tank::of(m);
        assert!(d.litres / d.per_km() > 50.0, "{m} gets {} km", d.litres / d.per_km());
        // An hour at 45 km/h with half the pedal takes no more than nine tenths of it.
        let hour: f32 = (0..3600).map(|_| d.burns(12.5, 0.5, 1.0)).sum();
        assert!(hour > 0.2 * d.litres && hour < 0.95 * d.litres, "{m}: {hour} of {}", d.litres);
    }
    let car = tank::of("mote_hatch");
    assert!(car.burns(20.0, 1.0, 1.0) > car.burns(20.0, 0.0, 1.0) && car.burns(0.0, 0.0, 1.0) > 0.0);
    assert_eq!(car.burns(20.0, 1.0, 0.0), 0.0, "nothing while the game stands still");
}

#[test]
fn the_engine_stutters_with_the_last_drops_and_then_stops() {
    let pulls = |share: f32| (0..200).filter(|i| tank::pulls(share, f64::from(*i) * 0.05)).count();
    assert_eq!((pulls(1.0), pulls(0.05), pulls(0.0)), (200, 200, 0));
    assert!((60..180).contains(&pulls(0.005)));
    assert_eq!([0.5, 0.1, 0.0].map(tank::level), [Level::Good, Level::Low, Level::Empty]);
}

#[test]
fn a_car_without_fuel_still_brakes() {
    assert_eq!(tank::pedal(1.0, 10.0), 0.0);
    assert_eq!(tank::pedal(-1.0, 10.0), -1.0);
    assert_eq!(tank::pedal(-1.0, 0.0), 0.0, "and does not go backwards");
    assert_eq!(tank::pedal(1.0, -4.0), 1.0);
}

#[test]
fn filling_up_costs_what_the_sign_says_and_never_more_than_there_is() {
    let mut f = Filling { cents: 58, litres: 0.0 };
    let (full, mut tank, mut seconds) = (65.0, 20.0, 0.0);
    while tank < full - 0.01 {
        tank += f.runs(full, full - tank, 1000, 0.05);
        seconds += 0.05;
        assert!(seconds < 15.0);
    }
    assert!((f.litres - 45.0).abs() < 0.05);
    assert_eq!(f.costs(), 27, "45 × 0.58 is 26.10");
    // Six dollars buy ten litres and not a drop more.
    let mut f = Filling { cents: 60, litres: 0.0 };
    (0..200).for_each(|_| _ = f.runs(65.0, 65.0, 6, 0.05));
    assert!((f.litres - 10.0).abs() < 0.01 && f.costs() == 6, "{f:?}");
    assert_eq!(Filling { cents: 60, litres: 0.0 }.costs(), 0);
    assert_eq!((a_litre(58), a_litre(105)), ("$0.58".into(), "$1.05".into()));
}

#[test]
fn stations_are_twelve_places_and_their_pumps_are_found() {
    for (n, s) in STATIONS.iter().enumerate() {
        assert!((50..70).contains(&s.cents), "{}: a fair price", s.name);
        assert_eq!(stations::nearest(s.middle()).0, n);
        for i in 0..PUMPS.len() {
            let p = s.pump(i);
            assert!(p.distance(s.middle()) + 3.0 < REACH);
            assert_eq!(stations::pump_at(n, 2.0, |q| q.distance(p + Vec2::X)), Some(i));
            let side = s.box_of(i) + Vec3::new(0.375, 0.3, 0.1);
            assert_eq!(stations::struck(side), Some((n, i)));
            assert_eq!(stations::struck(side + Vec3::X), None);
        }
    }
    assert_eq!(stations::struck(Vec3::ZERO), None);
}

#[test]
fn how_far_a_pump_is_from_the_side_of_a_car() {
    let half = Vec2::new(0.9, 2.2);
    let off = |yaw: f32, x: f32, z: f32| stations::beside(Vec2::ZERO, yaw, half, Vec2::new(x, z));
    assert!((off(0.0, 2.9, 0.0) - 2.0).abs() < 1e-4 && (off(0.0, 0.0, 4.2) - 2.0).abs() < 1e-4);
    let turned = std::f32::consts::FRAC_PI_2;
    assert!((off(turned, 4.2, 0.0) - 2.0).abs() < 1e-4 && (off(turned, 0.0, 2.9) - 2.0).abs() < 1e-4);
    assert_eq!(off(0.3, 0.2, 0.2), 0.0);
    // Whoever stops in any lane of a station reaches a pump, 2.4 m away at most.
    let s = &STATIONS[5];
    for lane in [1.5, 6.9, 13.0, 18.6] {
        let at = s.point(lane, 6.5);
        assert!(stations::pump_at(5, 2.4, |p| stations::beside(at, 0.0, half, p)).is_some(), "lane {lane}");
    }
}

#[test]
fn the_rack_leaves_the_pumps_free_and_soot_is_only_paint() {
    for s in &STATIONS {
        let rack = stations::rack(s);
        assert_eq!(rack.iter().filter(|b| b.solid).count(), 1);
        for b in &rack {
            let off = |i: usize| (b.centre - s.box_of(i)).abs() - b.size / 2.0 - HALF;
            assert!((0..6).all(|i| off(i).max_element() > 0.5), "{}: the rack is in a pump", s.name);
        }
    }
    assert!(stations::soot(&STATIONS[0], [1, 4].into_iter()).iter().all(|b| !b.solid));
    assert!(stations::soot(&STATIONS[0], std::iter::empty()).is_empty());
}

fn fires(news: &[News]) -> usize {
    news.iter().filter(|n| matches!(n, News::Fire { .. })).count()
}
fn blasts(news: &[News]) -> Vec<Vec3> {
    news.iter().filter_map(|n| if let News::Blast { at, .. } = n { Some(*at) } else { None }).collect()
}

#[test]
fn a_pump_leaks_burns_and_blows_up() {
    let (mut f, mut news) = (Fires::default(), Vec::new());
    f.shot(0.0, (3, 2), Some(7), &mut news);
    assert!(matches!(news[..], [News::Leak { by: Some(7), .. }]) && !f.is_shut(3));
    f.shot(1.0, (3, 2), Some(7), &mut news);
    assert!(fires(&news) == 1 && f.is_shut(3) && !f.is_shut(4));
    let here = STATIONS[3].middle();
    f.step(5.9, here, &mut news);
    assert!(blasts(&news).is_empty(), "there is time to run");
    f.step(6.1, here, &mut news);
    assert_eq!(blasts(&news), [STATIONS[3].box_of(2)]);
    assert!(news.contains(&News::Soot(3)) && f.burnt(3).eq([2]));
    // More shots do nothing to it.
    let before = news.len();
    f.shot(7.0, (3, 2), Some(7), &mut news);
    assert_eq!(news.len(), before);
}

#[test]
fn one_shot_that_nothing_follows_is_forgotten() {
    let (mut f, mut news) = (Fires::default(), Vec::new());
    f.shot(0.0, (3, 2), None, &mut news);
    f.step(12.5, Vec2::ZERO, &mut news);
    assert!(f.pumps.is_empty() && !f.is_shut(3));
}

#[test]
fn three_pumps_burn_at_most_and_the_station_is_mended_when_nobody_looks() {
    let (mut f, mut news) = (Fires::default(), Vec::new());
    let here = STATIONS[3].middle();
    f.flames(0.0, STATIONS[3].box_of(0) + Vec3::X, None, &mut news);
    let (mut now, mut heard) = (0.0, 0);
    while now < 100.0 {
        now += 0.1;
        f.step(now, here, &mut news);
        // As the vehicles send every blast round.
        for at in blasts(&news).into_iter().skip(heard).collect::<Vec<_>>() {
            heard += 1;
            f.blast(now, at, 1.0, None, &mut news);
        }
    }
    assert_eq!((heard, fires(&news), f.burnt(3).count()), (3, 3, 3));
    assert!(f.pumps.iter().all(|p| p.state == State::Burnt));
    f.step(400.0, here, &mut news);
    assert!(f.is_shut(3), "not under the eyes of the player");
    f.step(401.0, here + Vec2::X * 300.0, &mut news);
    assert!(!f.is_shut(3) && f.pumps.is_empty() && news.last() == Some(&News::Soot(3)));
}

#[test]
fn a_blast_far_off_or_a_small_one_lights_nothing() {
    let (mut f, mut news) = (Fires::default(), Vec::new());
    let at = STATIONS[3].box_of(0);
    f.blast(0.0, at + Vec3::Z * 9.0, 1.0, None, &mut news);
    f.blast(0.0, at + Vec3::Z * 4.0, 0.3, None, &mut news);
    f.blast(0.0, at + Vec3::Y * 20.0, 1.0, None, &mut news);
    f.flames(0.0, at + Vec3::Z * 3.0, None, &mut news);
    assert!(news.is_empty());
    f.blast(0.0, at + Vec3::Z * 4.0, 1.0, None, &mut news);
    assert_eq!(fires(&news), 1);
}
