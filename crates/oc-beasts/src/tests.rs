use crate::{
    Batch, Beast, Bird, Day, Eye, Field, Fish, Flock, FourLegs, Habits, Herd, Long, Luck, Model, Mood, Pose, STEP, Stable, Steps,
    luck::flat,
};
use glam::{Vec2, Vec3};
use oc_city::collide::{Kind, Obb, World};

fn open() -> World {
    World::from_boxes(Vec::new())
}
fn kinds() -> Vec<Model> {
    vec![
        FourLegs::hoofed(1.5).model(),
        FourLegs::pawed(0.5).model(),
        FourLegs::heavy(2.8).model(),
        Bird::songbird(0.18).model(),
        Bird::raptor(0.42).model(),
        Bird::wader(0.5).model(),
        Long::snake(1.4).model(),
        Long::crocodile(3.2).model(),
        Fish::fish(0.4).model(),
        Fish::dolphin(2.3).model(),
        Fish::ray(3.0).model(),
        FourLegs { trunk: 1.9, tusks: 0.9, tail_size: [1.3, 0.09], ..FourLegs::heavy(2.9) }.model(),
        Bird::waterfowl(0.34).model(),
        Bird::fowl(0.3).model(),
    ]
}
fn cows(seed: u64, n: usize) -> (Vec<Model>, Herd) {
    let models = vec![FourLegs::hoofed(1.35).model()];
    let mut herd = Herd::new(Field::rect(Vec2::new(-20.0, -15.0), Vec2::new(20.0, 15.0)), Habits::of(&models[0].build), seed);
    (0..n).for_each(|_| {
        herd.add(0, &models[0].build, &open());
    });
    (models, herd)
}
fn run(herd: &mut Herd, models: &[Model], seconds: f32, day: Day, people: &[(Vec2, f32)]) {
    let w = open();
    (0..(seconds / STEP) as u32).for_each(|_| herd.step(models, &w, day, people, STEP));
}

#[test]
fn steps_are_even_and_stop_with_the_clock() {
    let mut s = Steps::default();
    let n: u32 = (0..100).map(|_| s.take(1.0 / 77.0)).sum();
    assert!((38..=39).contains(&n), "{n}");
    assert_eq!(s.take(0.0), 0);
    assert_eq!(s.take(9.0), 4);
    assert!(s.share() < 1.0);
}

#[test]
fn a_field_knows_its_inside_also_when_it_has_a_bay() {
    // An L: the corner at the top right is missing.
    let l = [[0.0, 0.0], [10.0, 0.0], [10.0, 4.0], [4.0, 4.0], [4.0, 10.0], [0.0, 10.0]].map(Vec2::from);
    let mut back = l;
    back.reverse();
    for f in [Field::new(l), Field::new(back)] {
        assert!(f.holds(Vec2::new(2.0, 8.0)) && f.holds(Vec2::new(8.0, 2.0)) && !f.holds(Vec2::new(8.0, 8.0)));
        assert!((f.depth(Vec2::new(8.0, 1.0)) - 1.0).abs() < 1e-4);
        assert!(f.depth(Vec2::new(7.0, 5.0)) < 0.0);
        for p in [[8.0, 8.0], [-3.0, 5.0], [12.0, -2.0], [9.9, 3.9]].map(Vec2::from) {
            assert!(f.depth(f.keep(p, 0.5)) > 0.45, "{p} went to {}", f.keep(p, 0.5));
        }
        assert!(f.back(Vec2::new(9.5, 2.0), 1.5).x < -0.3);
        assert_eq!(f.back(Vec2::new(2.0, 2.0), 1.5), Vec2::ZERO);
        let mut luck = Luck(3);
        assert!((0..50).all(|_| f.depth(f.any(&mut luck, 1.0)) >= 0.95));
    }
}

#[test]
fn a_herd_stays_on_its_field_whatever_frightens_it() {
    let (models, mut herd) = cows(9, 8);
    for i in 0..12 {
        let at = Vec2::from_angle(i as f32) * 12.0;
        herd.scare(at, 60.0);
        for _ in 0..10 {
            run(&mut herd, &models, 1.0, Day::default(), &[(at, 6.0)]);
            for g in &herd.all {
                assert!(herd.field.depth(flat(g.beast.at)) > 0.2, "{:?} at {}", g.mood(), g.beast.at);
            }
        }
    }
}

#[test]
fn a_herd_goes_in_at_night_and_out_by_day() {
    let (models, mut herd) = cows(2, 5);
    herd.stable = Some(Stable { inside: Field::rect(Vec2::new(21.0, -6.0), Vec2::new(33.0, 6.0)), door: Vec2::new(20.5, 0.0) });
    run(&mut herd, &models, 200.0, Day { dark: true, rain: false }, &[]);
    assert!(herd.all.iter().all(|g| g.is_inside() && g.beast.at.x > 20.5), "{:?}", herd.all.iter().map(|g| g.beast.at).collect::<Vec<_>>());
    assert!(herd.all.iter().filter(|g| g.mood() == Mood::Sleeps).count() >= 3);
    run(&mut herd, &models, 200.0, Day::default(), &[]);
    assert!(herd.all.iter().all(|g| !g.is_inside() && g.beast.at.x < 20.5));
}

#[test]
fn a_stunned_one_falls_and_gets_up_and_the_others_run() {
    let (models, mut herd) = cows(4, 4);
    let at = herd.all[1].beast.at;
    let hit = herd.hit(&models, at + Vec3::new(0.0, 0.9, -30.0), at + Vec3::new(0.0, 0.9, 1.0));
    assert!(hit.is_some());
    herd.stun(1, Vec3::X * 4.0, 5.0);
    run(&mut herd, &models, 1.0, Day::default(), &[]);
    assert_eq!((herd.all[1].mood(), herd.all[1].beast.pose), (Mood::Stunned, Pose::Limp));
    assert!(herd.all.iter().any(|g| g.mood() == Mood::Flees));
    run(&mut herd, &models, 6.0, Day::default(), &[]);
    assert_ne!(herd.all[1].mood(), Mood::Stunned);
    assert_ne!(herd.all[1].beast.pose, Pose::Limp);
}

#[test]
fn the_same_seed_gives_the_same_day() {
    let day = |seed| {
        let (models, mut herd) = cows(seed, 6);
        run(&mut herd, &models, 90.0, Day::default(), &[]);
        herd.all.iter().map(|g| g.beast.at).collect::<Vec<_>>()
    };
    assert_eq!(day(7), day(7));
    assert_ne!(day(7), day(8));
}

#[test]
fn a_led_one_is_left_alone_and_walks_home_when_let_go() {
    let (models, mut herd) = cows(5, 3);
    herd.lead(0);
    herd.all[0].beast.at = Vec3::new(40.0, 0.0, 0.0);
    run(&mut herd, &models, 5.0, Day::default(), &[(Vec2::new(40.0, 1.0), 6.0)]);
    assert_eq!(herd.all[0].beast.at, Vec3::new(40.0, 0.0, 0.0));
    herd.let_go(0);
    run(&mut herd, &models, 30.0, Day::default(), &[]);
    assert!(herd.field.holds(flat(herd.all[0].beast.at)));
}

#[test]
fn a_flock_flies_together_but_not_in_one_place() {
    let b = Bird::songbird(0.18).model().build;
    let mut luck = Luck(6);
    let mut all: Vec<Beast> = (0..12).map(|i| Beast::new(Vec3::new(i as f32 * 1.5, 10.0, 0.0), 0.0, &mut luck)).collect();
    let flock = Flock::of(&b);
    let far = |all: &[Beast]| {
        let middle = all.iter().map(|b| b.at).sum::<Vec3>() / all.len() as f32;
        all.iter().map(|b| b.at.distance(middle)).fold(0.0, f32::max)
    };
    for i in 0..900 {
        let to = Vec3::new((i as f32 / 200.0).sin() * 40.0, 12.0, (i as f32 / 200.0).cos() * 40.0);
        all.iter_mut().for_each(|b| b.keep(STEP));
        flock.fly(&mut all, &b, to, 8.0, STEP);
    }
    assert!(far(&all) < 12.0, "{}", far(&all));
    assert!(far(&all) > 0.3);
    assert!(all.iter().all(|b| b.at.is_finite() && b.at.y > 2.0));
}

#[test]
fn it_feels_a_wall_but_not_its_own_back() {
    let b = FourLegs::hoofed(1.5).model().build;
    let mut horse = Beast::new(Vec3::ZERO, 0.0, &mut Luck(1));
    let mut w = open();
    for _ in 0..60 {
        w.put(1, horse.solid(&b));
        horse.keep(STEP);
        horse.tread(&b, &w, Vec2::Y, 1.5, STEP);
    }
    assert!(horse.at.z > 2.3 && horse.at.x.abs() < 0.05, "{}", horse.at);
    w.put(2, Obb::new(Vec3::new(0.0, 1.5, 6.0), Vec3::new(20.0, 3.0, 0.5), 0.0, 0.0, Kind::Solid));
    let mut stopped = false;
    for _ in 0..150 {
        w.put(1, horse.solid(&b));
        horse.keep(STEP);
        stopped |= horse.tread(&b, &w, Vec2::Y, 1.5, STEP);
    }
    assert!(stopped && horse.at.z < 5.8, "{}", horse.at);
}

#[test]
fn every_builder_makes_a_sound_shape_in_every_pose() {
    for (i, m) in kinds().iter().enumerate() {
        assert_eq!(crate::picture::faults(m), Vec::<String>::new(), "kind {i}");
    }
}

#[test]
fn the_batch_never_grows_over_its_cap() {
    let m = FourLegs::hoofed(1.5).model();
    let mut batch = Batch::new(5_000);
    let eye = Eye { at: Vec3::new(0.0, 1.7, -8.0), forward: Vec3::Z, time: 1.0 };
    let mut luck = Luck(1);
    let all: Vec<Beast> = (0..12).map(|i| Beast::new(Vec3::new(i as f32 - 6.0, 0.0, 4.0), 0.0, &mut luck)).collect();
    let drawn = all.iter().filter(|b| batch.draw(&m, b, &eye)).count();
    assert!((1..12).contains(&drawn) && batch.left_out == 12 - drawn);
    assert!(!batch.draw(&m, &Beast::new(Vec3::new(0.0, 0.0, -30.0), 0.0, &mut luck), &eye), "it is behind the eye");
    batch.clear();
    assert!(batch.is_empty());
}

#[test]
fn a_change_of_pose_is_soft_and_can_turn_back() {
    let mut b = Beast::new(Vec3::ZERO, 0.0, &mut Luck(1));
    b.take(Pose::Lie);
    assert!(b.changed() < 0.01);
    (0..10).for_each(|_| b.keep(STEP));
    let half = b.changed();
    assert!(half > 0.1 && half < 0.6);
    b.take(Pose::Stand);
    assert!((b.changed() - (1.0 - half)).abs() < 1e-3);
    (0..40).for_each(|_| b.keep(STEP));
    assert_eq!(b.changed(), 1.0);
}
