//! What the police know of somebody under water or in a house, in the same made-up city.

use super::*;
use crate::{
    hide::House,
    wants::{Concealed, Dog},
};

/// A house with a ceiling, thin walls and one door towards the street.
const HOUSE: House =
    House { low: Vec2::new(-5.0, -80.0), high: Vec2::new(5.0, -70.0), outside: Vec2::new(0.0, -81.2), inside: Vec2::new(0.0, -78.8) };
/// Beside the door, where nobody outside looks, and straight behind it.
const NOOK: Vec3 = Vec3::new(-4.5, 0.0, -79.6);
const HALL: Vec3 = Vec3::new(0.0, 0.0, -76.0);
const STREET: Vec3 = Vec3::new(0.0, 0.0, -94.0);

fn house() -> Vec<Obb> {
    let part = |x: f32, y: f32, z: f32, size: Vec3| Obb::new(Vec3::new(x, y, z), size, 0.0, 0.0, Kind::Solid);
    let front = [-2.95, 2.95].map(|x| part(x, 1.5, -80.1, Vec3::new(4.5, 3.0, 0.2)));
    let sides = [-5.1, 5.1].map(|x| part(x, 1.5, -75.0, Vec3::new(0.2, 3.0, 10.4)));
    let rest = [part(0.0, 1.5, -69.9, Vec3::new(10.4, 3.0, 0.2)), part(0.0, 3.1, -75.0, Vec3::new(10.4, 0.2, 10.4))];
    [&front[..], &sides, &rest].concat()
}

impl Game {
    /// A hunt in the street before the house, to which nobody comes but whom the test brings.
    fn before_the_house(stars: u8) -> Game {
        let mut g = hunted_from_above(house());
        g.send(SetStars { stars });
        g.run(0.1);
        assert_eq!(g.stars(), stars);
        g
    }
    fn hides(&mut self, at: Vec3, how: Concealed) {
        self.place(self.me, at);
        self.app.world_mut().insert_resource(how);
    }
    fn lead(&self) -> Vec3 {
        self.app.world().resource::<Wanted>().last_known.unwrap()
    }
    fn known(&mut self) -> bool {
        self.police().level.identified()
    }
    fn in_sight(&self) -> bool {
        self.app.world().resource::<Wanted>().seen
    }
}

fn indoors() -> Concealed {
    Concealed { indoors: true, house: Some(HOUSE), ..default() }
}
fn under_water() -> Concealed {
    Concealed { under_water: true, ..default() }
}

#[test]
fn who_goes_into_a_house_unseen_is_not_known_to_be_there_until_seen_through_the_door() {
    let mut g = Game::before_the_house(1);
    g.hides(NOOK, indoors());
    g.run(0.1);
    // On a post across the street, with a look at the house.
    let post = Vec3::new(0.0, 0.0, -104.0);
    let officer = g.officer(post, 0.0);
    g.app.world_mut().get_mut::<Cop>(officer).unwrap().post = Some(flat(post));
    g.run(8.0);
    assert!(!g.known() && !g.in_sight());
    assert_eq!((g.lead(), g.stars()), (STREET, 1), "they still look where they lost the player");
    g.place(g.me, HALL);
    g.run(3.0);
    assert!(g.known() && g.in_sight(), "through the open door");
}

#[test]
fn an_officer_follows_whom_they_saw_go_in_through_the_door_and_sees_in_there_as_anywhere() {
    let mut g = Game::before_the_house(1);
    let officer = g.officer(Vec3::new(0.0, 0.0, -104.0), 0.0);
    g.run(1.0);
    assert!(g.known());
    g.hides(NOOK, indoors());
    g.run(0.1);
    assert!(g.lead().distance(NOOK) < 0.01, "they know where the player went");
    let (mut before, mut door) = (Vec2::new(0.0, -104.0), None);
    for _ in 0..800 {
        g.run(0.051);
        let at = flat(g.app.world().get::<Body>(officer).unwrap().at);
        if before.y < -80.1 && at.y >= -80.1 {
            door = Some(at.x);
        }
        before = at;
        if g.cuffed > 0 {
            break;
        }
    }
    assert!(door.is_some_and(|x| x.abs() < 0.7), "in at {door:?}");
    assert_eq!((g.cuffed, g.attacks), (1, 0));
}

#[test]
fn nobody_at_the_place_an_officer_goes_on_looking_and_the_stars_are_not_lost_at_once() {
    let mut g = Game::before_the_house(1);
    let officer = g.officer(Vec3::new(0.0, 0.0, -104.0), 0.0);
    g.run(1.0);
    g.hides(NOOK, indoors());
    // Until nobody sees them any more: walls are tried only now and then, and nobody else gets out at the back in one step.
    g.run(1.0);
    assert!(!g.in_sight() && !g.known() && g.lead().distance(NOOK) < 0.01);
    g.hides(Vec3::new(0.0, 0.0, -50.0), Concealed::default());
    let inside = |g: &Game| HOUSE.holds(flat(g.app.world().get::<Body>(officer).unwrap().at));
    let mut steps = 0;
    while !inside(&g) {
        g.run(0.051);
        steps += 1;
        assert!(steps < 300, "nobody goes in");
    }
    // From then on, for five seconds.
    let mut stays = 0;
    for _ in 0..100 {
        g.run(0.051);
        stays += i32::from(inside(&g));
    }
    assert!(stays > 90 && g.stars() == 1, "{stays} steps of 100 in there, {} stars", g.stars());
}

#[test]
fn a_dog_near_by_knows_where_somebody_goes() {
    for near in [false, true] {
        let mut g = Game::before_the_house(2);
        if near {
            let body = Body { at: Vec3::new(0.0, 0.0, -88.0), half: Vec3::splat(0.3), ..Body::default() };
            g.app.world_mut().spawn((body, Dog::default()));
        }
        g.hides(HALL, indoors());
        g.run(0.5);
        assert_eq!(g.lead(), if near { HALL } else { STREET });
        assert!(!g.known(), "it does not tell who it is");
    }
}

#[test]
fn from_above_nobody_sees_into_a_house_or_under_water_but_they_know_where_it_was() {
    let mut g = hunted_from_above(vec![]);
    g.send(SetStars { stars: 3 });
    for how in [under_water(), indoors()] {
        let mut seconds = 0;
        while !g.police().from_above {
            g.run(1.0);
            seconds += 1;
            assert!(seconds < 80, "never seen (again)");
        }
        g.hides(STREET, how);
        g.run(1.0);
        assert!(!g.police().from_above && !g.known() && g.lead() == STREET, "{how:?}");
        g.run(8.0);
        assert!(!g.police().from_above && g.stars() == 3, "{how:?}");
        g.hides(STREET, Concealed::default());
    }
}

#[test]
fn a_patrol_boat_loses_a_diver_but_not_one_right_beside_it() {
    let mut g = hunted_in_the_bay();
    g.send(SetStars { stars: 2 });
    let boat = |g: &mut Game| {
        let world = g.app.world_mut();
        world.query_filtered::<&Body, With<boats::Launch>>().iter(world).next().map(|b| b.at)
    };
    let here = g.app.world().get::<Body>(g.me).unwrap().at;
    let mut steps = 0;
    while !(g.known() && boat(&mut g).is_some_and(|b| b.distance(here) < 60.0)) {
        g.run(0.1);
        steps += 1;
        assert!(steps < 600, "no boat");
    }
    let deep = here - Vec3::Y * 3.0;
    g.hides(deep, under_water());
    g.run(0.5);
    assert!(!g.in_sight() && !g.known() && g.lead().distance(deep) < 0.01, "gone, but they saw where");
    g.run(8.0);
    assert!(!g.in_sight() && g.stars() == 2);
    // Up again, some way off.
    g.hides(here + Vec3::X * 25.0, Concealed::default());
    g.run(2.0);
    assert!(g.in_sight() && g.known(), "seen again");
    g.app.world_mut().insert_resource(under_water());
    for _ in 0..10 {
        let beside = boat(&mut g).unwrap() + Vec3::new(3.0, -3.0, 0.0);
        g.place(g.me, beside);
        g.run(0.051);
    }
    assert!(g.in_sight(), "a shadow under the side of the boat");
}

#[test]
fn a_soldiers_word_does_not_count_for_somebody_under_water() {
    let mut g = Game::before_the_house(1);
    for (how, counts) in [(under_water(), false), (Concealed::default(), true)] {
        g.hides(STREET + Vec3::X * 30.0, how);
        for _ in 0..10 {
            g.send(Spotted);
            g.run(0.1);
        }
        assert_eq!((g.known(), g.in_sight()), (counts, counts));
    }
}
