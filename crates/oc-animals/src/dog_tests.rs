//! The breeds, the shelter and the player's own dog, without the game.

use crate::{
    batch::{Batch, Eye, Shapes},
    breeds::{cats, coats, dogs},
    creature::{Creature, Kind, Luck, Pose, flat},
    own::{Around, Door, Mind, OwnDog, Word},
    shelter::{self, Deed, GATE, GIFT, Key, NAMES, Page},
    wants::{Hero, Mover, Senses},
};
use glam::{Vec2, Vec3};
use oc_beasts::{STEP, picture::faults};
use oc_city::collide::{Kind as Solid, Obb, World};

struct Scene {
    world: World,
    movers: Vec<Mover>,
    hero: Option<Hero>,
    eye: Vec3,
    forward: Vec3,
    hour: f32,
    seat: Option<(Vec3, f32)>,
    homes: Vec<Door>,
}
impl Scene {
    fn new(boxes: Vec<Obb>) -> Scene {
        let hero = Some(Hero { on_foot: true, ..Default::default() });
        let world = World::from_boxes(boxes);
        Scene { world, movers: Vec::new(), hero, eye: Vec3::Y * 2.0, forward: Vec3::Z, hour: 12.0, seat: None, homes: Vec::new() }
    }
    fn around<R>(&self, f: impl FnOnce(&Around) -> R) -> R {
        let s = Senses {
            solids: &self.world,
            movers: &self.movers,
            hero: self.hero,
            eye: self.eye,
            forward: self.forward,
            hour: self.hour,
            rain: 0.0,
            swell: &|_| -100.0,
        };
        f(&Around { s, seat: self.seat, homes: &self.homes, shelter: Vec2::new(0.0, 60.0) })
    }
    /// So many seconds, in which the player goes at a speed and the camera with them. Returns what was told.
    fn run(&mut self, dog: &mut OwnDog, seconds: f32, velocity: Vec3) -> Vec<Word> {
        let mut words = Vec::new();
        for _ in 0..(seconds / STEP) as usize {
            if let Some(h) = &mut self.hero {
                h.velocity = velocity;
                h.at += velocity * STEP;
                self.eye = h.at + Vec3::new(0.0, 2.0, -4.0);
            }
            self.around(|a| dog.step(a, &mut words, STEP));
        }
        words
    }
    fn far(&self, dog: &OwnDog) -> f32 {
        flat(dog.body.at).distance(flat(self.hero.unwrap().at))
    }
}
fn dog(at: Vec3) -> OwnDog {
    OwnDog::new(3, "TOAST", at, 0.0)
}
fn heard(words: &[Word], what: &str) -> bool {
    words.iter().any(|w| matches!(w, Word::Sound { name, .. } if *name == what))
}

#[test]
fn breeds_are_sound_and_differ_in_outline() {
    assert!(dogs().len() >= 8 && cats().len() >= 6);
    for all in [dogs(), cats()] {
        for (i, a) in all.iter().enumerate() {
            assert!(faults(&a.model).is_empty(), "{}: {:?}", a.name, faults(&a.model));
            assert!((0.7..=1.5).contains(&a.voice) && (4.0..=13.0).contains(&a.runs), "{}", a.name);
            for b in &all[..i] {
                let off = a.differs(b);
                assert!(off > 0.12 && a.name != b.name, "{} looks like {}: {off}", a.name, b.name);
            }
        }
    }
}

#[test]
fn strays_come_in_every_breed() {
    for (kind, breeds) in [(Kind::Dog, dogs()), (Kind::Cat, cats())] {
        let mut luck = Luck(5);
        let mut met = vec![false; breeds.len()];
        (0..300).for_each(|_| met[usize::from(Creature::new(kind, Vec3::ZERO, 0.0, &mut luck).coat)] = true);
        assert!(met.iter().all(|m| *m) && coats(kind) == breeds.len(), "{}", kind.name());
    }
    assert_eq!(coats(Kind::Heron), 4);
}

#[test]
fn a_change_of_pose_runs_softly() {
    let (shapes, eye) = (Shapes::default(), Eye { at: Vec3::new(0.0, 0.5, -3.0), forward: Vec3::Z, time: 0.0 });
    let mut c = Creature::new(Kind::Dog, Vec3::ZERO, 0.0, &mut Luck(2));
    let mut last: Option<Vec<[f32; 3]>> = None;
    for i in 0..45 {
        if i == 10 {
            c.pose = Pose::Sit;
        }
        c.keep();
        let mut out = Batch::default();
        shapes.draw(&c, &eye, &mut out);
        assert!(!out.positions.is_empty());
        if let Some(last) = &last {
            let leap = last.iter().zip(&out.positions).map(|(a, b)| Vec3::from(*a).distance(Vec3::from(*b))).fold(0.0, f32::max);
            assert!(leap < 0.12, "step {i}: a point leaps {leap} m");
        }
        last = Some(out.positions);
    }
}

#[test]
fn it_follows_round_a_wall_and_sits() {
    let wall = Obb::new(Vec3::new(0.0, 1.0, -5.0), Vec3::new(6.0, 2.0, 0.3), 0.0, 0.0, Solid::Solid);
    let mut scene = Scene::new(vec![wall]);
    let mut d = dog(Vec3::new(0.5, 0.0, -8.0));
    scene.run(&mut d, 14.0, Vec3::ZERO);
    assert!(scene.far(&d) < 3.5, "it is {} m away", scene.far(&d));
    assert_eq!(d.body.pose, oc_beasts::Pose::Sit);
    scene.run(&mut d, 8.0, Vec3::X * 5.0);
    assert!(scene.far(&d) < 8.0 && d.mind == Mind::Follows, "it is {} m away", scene.far(&d));
}

#[test]
fn a_whistle_fetches_it_from_where_it_waits() {
    let mut scene = Scene::new(Vec::new());
    let mut d = dog(Vec3::new(2.0, 0.0, 20.0));
    let mut words = Vec::new();
    d.wait_here(&mut words);
    scene.run(&mut d, 3.0, Vec3::ZERO);
    assert!(d.mind == Mind::Waits && scene.far(&d) > 18.0);
    d.whistled(Vec3::Z * 90.0, 60.0, &mut words);
    assert_eq!(d.mind, Mind::Waits, "too far away to hear it");
    words.clear();
    d.whistled(Vec3::ZERO, 60.0, &mut words);
    assert!(d.mind == Mind::Follows && heard(&words, "bark"));
    scene.run(&mut d, 8.0, Vec3::ZERO);
    assert!(scene.far(&d) < 3.5, "it is {} m away", scene.far(&d));
    // Stunned, it hears nothing.
    d.stun(Vec3::ZERO, &mut words);
    words.clear();
    d.whistled(Vec3::ZERO, 60.0, &mut words);
    (0..9).for_each(|_| d.honked(d.body.at, &mut words));
    assert!(d.stunned() && words.is_empty());
}

#[test]
fn it_answers_a_horn_beside_it_now_and_then() {
    let mut scene = Scene::new(Vec::new());
    let mut d = dog(Vec3::new(1.5, 0.0, 0.0));
    let mut answers = 0;
    for _ in 0..12 {
        let mut words = Vec::new();
        d.honked(Vec3::Z * 40.0, &mut words);
        assert!(words.is_empty(), "that one is far away");
        d.honked(Vec3::Z * 4.0, &mut words);
        answers += usize::from(heard(&words, "bark"));
        scene.run(&mut d, 1.0, Vec3::ZERO);
    }
    assert!((1..12).contains(&answers), "{answers}");
}

#[test]
fn whoever_leaves_it_behind_finds_it_at_their_heels() {
    let mut scene = Scene::new(Vec::new());
    let mut d = dog(Vec3::new(3.0, 0.0, -300.0));
    scene.run(&mut d, 0.5, Vec3::ZERO);
    assert!(scene.far(&d) < 20.0, "it is {} m away", scene.far(&d));
    // It came from behind the camera.
    assert!((d.body.at - scene.eye).dot(scene.forward) < 6.0);
}

#[test]
fn it_fetches_the_ball_and_wants_it_again() {
    let mut scene = Scene::new(Vec::new());
    let mut d = dog(Vec3::X * 1.4);
    d.throw(&scene.hero.unwrap(), Vec3::Z);
    let (mut most, mut words) = (0.0_f32, Vec::new());
    for _ in 0..60 {
        words.extend(scene.run(&mut d, 0.25, Vec3::ZERO));
        most = most.max(d.ball.map_or(0.0, |b| b.at.z));
        if d.wants_ball() {
            break;
        }
    }
    assert!(most > 8.0 && d.wants_ball() && d.ball.is_none(), "{most} m, {:?}", d.mind);
    assert!(heard(&words, "bark"));
    let mut h = scene.hero.unwrap();
    h.at = d.body.at - Vec3::Z * 1.2;
    assert_eq!(d.offer(&h, Vec3::Z).as_deref(), Some("E  THROW IT AGAIN"));
    assert_eq!(d.offer(&h, -Vec3::Z), None, "the player looks away");
    scene.run(&mut d, 10.0, Vec3::ZERO);
    assert!(!d.wants_ball());
}

#[test]
fn it_waits_until_it_is_bored_and_goes_home() {
    let mut scene = Scene::new(Vec::new());
    scene.homes = vec![Door { name: "Far".into(), at: Vec2::new(900.0, 0.0) }, Door { name: "Wren Flat".into(), at: Vec2::new(0.0, 40.0) }];
    let mut d = dog(Vec3::X * 1.4);
    let mut words = Vec::new();
    d.wait_here(&mut words);
    scene.run(&mut d, 6.0, -Vec3::Z * 6.0);
    assert!(d.mind == Mind::Waits && scene.far(&d) > 30.0);
    scene.hero.as_mut().unwrap().at.z = -200.0;
    let words = scene.run(&mut d, 1.0, Vec3::ZERO);
    assert!(words.iter().any(|w| matches!(w, Word::Tell(t) if t.contains("WREN FLAT"))), "{words:?}");
    assert_eq!(d.mind, Mind::Home { there: true });
    assert!(flat(d.body.at).distance(Vec2::new(0.0, 40.0)) < 3.0);
    d.come(&mut Vec::new());
    scene.run(&mut d, 1.0, Vec3::ZERO);
    assert!(scene.far(&d) < 25.0);
}

#[test]
fn whoever_waits_runs_from_a_car_and_comes_back_to_the_same_place() {
    let mut scene = Scene::new(Vec::new());
    let mut d = dog(Vec3::X * 1.4);
    let post = flat(d.body.at);
    d.wait_here(&mut Vec::new());
    let car = Mover { at: Vec3::new(1.2, 0.0, -24.0), velocity: Vec3::Z * 8.0, half: Vec3::new(0.9, 0.7, 2.2), ..Default::default() };
    scene.movers.push(car);
    // It drives up to that very place and stops.
    while scene.movers[0].at.z < 0.0 {
        scene.movers[0].at.z += 8.0 * STEP;
        scene.run(&mut d, STEP * 1.5, Vec3::ZERO);
    }
    scene.movers[0].velocity = Vec3::ZERO;
    scene.run(&mut d, 5.0, Vec3::ZERO);
    let off = |d: &OwnDog| flat(d.body.at).distance(post);
    assert!(d.mind == Mind::Waits && off(&d) > 0.9, "{:?}, {} m from its place", d.mind, off(&d));
    assert_eq!(d.body.pose, oc_beasts::Pose::Sit);
    scene.movers.clear();
    scene.run(&mut d, 8.0, Vec3::ZERO);
    assert!(d.mind == Mind::Waits && off(&d) < 0.9, "{:?}, {} m from its place", d.mind, off(&d));
}

#[test]
fn it_rides_along_and_gets_out_again() {
    let mut scene = Scene::new(Vec::new());
    let mut d = dog(Vec3::X * 2.0);
    scene.hero.as_mut().unwrap().on_foot = false;
    scene.seat = Some((Vec3::new(0.4, 0.5, 0.0), 0.3));
    scene.run(&mut d, 1.0, Vec3::ZERO);
    assert!(d.is_seated() && d.body.at == Vec3::new(0.4, 0.5, 0.0) && d.body.yaw == 0.3);
    // Nothing happens to it in there.
    d.stun(Vec3::X, &mut Vec::new());
    assert!(d.is_seated());
    (scene.seat, scene.hero) = (None, Some(Hero { at: Vec3::Z * 90.0, on_foot: true, ..Default::default() }));
    scene.run(&mut d, 0.5, Vec3::ZERO);
    assert!(d.mind == Mind::Follows && scene.far(&d) < 3.0 && d.body.at.y < 0.05);
}

#[test]
fn it_barks_at_who_is_after_the_player_and_never_touches_them() {
    let mut scene = Scene::new(Vec::new());
    let (mut d, foe, mut words, mut nearest) = (dog(Vec3::X * 1.4), Vec3::Z * 8.0, Vec::new(), f32::MAX);
    for _ in 0..120 {
        d.foe(foe, &mut words);
        words.extend(scene.run(&mut d, STEP * 1.01, Vec3::ZERO));
        nearest = nearest.min(d.body.at.distance(foe));
    }
    assert!(heard(&words, "bark") && nearest > 2.8 && nearest < 6.0, "{nearest} m");
    scene.run(&mut d, 6.0, Vec3::ZERO);
    assert!(d.mind == Mind::Follows && scene.far(&d) < 3.5);
}

#[test]
fn it_is_stunned_and_never_lost() {
    let mut scene = Scene::new(Vec::new());
    let mut words = Vec::new();
    let mut d = dog(Vec3::X * 1.4);
    let middle = d.body.middle(&d.kind().model.build);
    d.shot(middle - Vec3::Z * 9.0, middle + Vec3::Z * 9.0, &mut words);
    assert!(d.stunned() && heard(&words, "yelp"));
    assert!(d.offer(&scene.hero.unwrap(), Vec3::X).is_some_and(|t| t.contains("ONLY STUNNED")));
    // Shot at again and blown about: it lies no longer for that.
    for _ in 0..20 {
        d.blast(d.body.at + Vec3::X, &mut words);
        d.shot(middle - Vec3::Z * 9.0, middle + Vec3::Z * 9.0, &mut words);
        scene.run(&mut d, 0.7, Vec3::ZERO);
        if !d.stunned() {
            break;
        }
    }
    assert!(!d.stunned());
    let mut d = dog(Vec3::X * 1.4);
    d.blast(Vec3::X * 2.0, &mut words);
    scene.run(&mut d, 14.0, Vec3::ZERO);
    assert!(!d.stunned() && scene.far(&d) < 4.0, "{:?}, {} m", d.mind, scene.far(&d));
}

#[test]
fn it_gets_out_of_the_way_of_a_car() {
    let mut scene = Scene::new(Vec::new());
    let mut d = dog(Vec3::X * 1.4);
    scene.run(&mut d, 3.0, Vec3::ZERO);
    let start = d.body.at;
    let mut car = Mover { at: start - Vec3::Z * 30.0, velocity: Vec3::Z * 11.0, half: Vec3::new(0.9, 0.7, 2.2), ..Default::default() };
    for _ in 0..150 {
        car.at += car.velocity * STEP;
        scene.movers = vec![car];
        scene.run(&mut d, STEP * 1.01, Vec3::ZERO);
        assert!(!d.stunned(), "it is run over");
    }
}

#[test]
fn the_shelter_has_four_dogs_in_its_yard() {
    let guests = shelter::guests(7);
    assert_eq!(guests, shelter::guests(8));
    assert_ne!(guests, shelter::guests(12));
    for day in (0..90).step_by(3) {
        let g = shelter::guests(day);
        assert!((0..4).all(|i| g[..i].iter().all(|o| o.breed != g[i].breed && o.name != g[i].name)), "day {day}");
    }
    let world = World::from_boxes(
        shelter::blocks(0.0).iter().filter(|b| b.solid).map(|b| Obb::new(b.centre, b.size, b.yaw, 0.0, Solid::Solid)).collect(),
    );
    let (mut herd, models) = shelter::yard(&guests, &world, 3);
    let day = oc_beasts::Day::default();
    for i in 0..(60.0 / STEP) as usize {
        let night = oc_beasts::Day { dark: i > 900, ..day };
        herd.step(&models, &world, night, &[(GATE, 0.0)], STEP);
    }
    for g in &herd.all {
        let at = flat(g.beast.at);
        assert!(at.x > -157.0 && at.x < -144.0 && at.y > -430.0 && at.y < -414.4, "one is out, at {at}");
    }
    assert!(shelter::is_at_desk(Vec3::new(-164.0, 0.0, -431.5), 0.0) && !shelter::is_at_desk(Vec3::new(-164.0, 0.0, -425.0), 0.0));
    assert!(shelter::is_open(8.0) && !shelter::is_open(20.0) && !shelter::is_open(3.0));
}

#[test]
fn the_menus_lead_to_a_dog_with_a_name() {
    let guests = shelter::guests(0);
    let mut page = Page::List { guests, row: 0 };
    assert_eq!((page.press(Key::Down), page.press(Key::Accept), page.row()), (Deed::Moved, Deed::Moved, 1));
    assert_eq!(page.title(""), dogs()[guests[1].breed].name);
    page.press(Key::Up);
    page.press(Key::Right);
    let name = (guests[1].name + 1) % NAMES.len();
    assert!(page.rows(10, false)[0].1.contains(NAMES[name]) && page.rows(10, false)[1].1 == "$10" && page.rows(0, false)[1].1 == "FREE");
    page.press(Key::Down);
    assert_eq!(page.press(Key::Accept), Deed::Adopt(shelter::Guest { breed: guests[1].breed, name }));
    assert_eq!(page.press(Key::Back), Deed::Moved);
    assert_eq!((page.row(), page.press(Key::Back)), (1, Deed::Leave));
    assert_eq!((shelter::gift(-5), shelter::gift(12), shelter::gift(9_000)), (0, 12, GIFT));
    let mut own = Page::Own { row: 0 };
    own.press(Key::Up);
    assert_eq!((own.press(Key::Accept), own.rows(0, true)[2].0.as_str()), (Deed::Home, "WAIT HERE"));
}
