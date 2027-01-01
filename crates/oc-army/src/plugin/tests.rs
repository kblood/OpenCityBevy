//! The whole plugin in a made-up city of one block, with a small stand-in for core.

use super::*;
use crate::{
    hunt::total,
    roads::tests::block,
    wants::{Blocks, DepotEvent, Gunship, HuntEvent, SetStars, Shove},
};
use oc_city::export::City;
use oc_contract::{Blips, Crash, GotIn, GotOut, Owner, Pedals, Restored, Setback, Walk, Wanted};
use std::{collections::HashSet, sync::Arc};

/// What core and combat do, as far as the army notices.
fn stand_in(
    mut commands: Commands,
    mut clock: ResMut<Clock>,
    mut news: ParamSet<(MessageReader<MakePerson>, MessageReader<MakeCar>, MessageReader<GetIn>, MessageReader<GetOut>)>,
    (mut release, mut shoves): (MessageReader<Release>, MessageReader<Shove>),
    mut cars: Query<(&mut Body, &mut Vehicle, &Pedals, &Motion), Without<Person>>,
    mut people: Query<(Entity, &mut Body, &Walk, Option<&Seated>, Has<Dead>, &Person)>,
) {
    clock.dt = 0.05;
    clock.seconds += 0.05;
    let dt = clock.dt;
    for m in release.read() {
        commands.entity(m.entity).insert(Owner(m.to));
    }
    for m in news.p0().read() {
        let half = Vec3::new(0.3, 0.9, 0.3);
        commands.entity(m.entity).insert((
            Body { at: m.at, yaw: m.yaw, velocity: Vec3::ZERO, half },
            Person { role: m.role, seed: m.seed },
            (Walk::default(), Act::Move, Owner(m.owner), Name::new("somebody")),
        ));
    }
    for m in news.p1().read() {
        let size = Kind::of(&m.model).map_or(Vec3::new(2.0, 1.5, 4.4), |k| k.facts().size);
        let vehicle = Vehicle { model: m.model.clone(), paint: m.paint, keeper: m.keeper, shape: 1.0, ..Vehicle::default() };
        commands.entity(m.entity).insert((
            Body { at: m.at, yaw: m.yaw, velocity: Vec3::ZERO, half: size / 2.0 },
            vehicle,
            m.motion,
            Pedals::default(),
            Owner(m.owner),
        ));
    }
    for m in news.p2().read().copied().collect::<Vec<_>>() {
        if let Ok((_, mut car, ..)) = cars.get_mut(m.car)
            && car.seats[m.seat as usize].is_none_or(|s| m.force || s == m.who)
        {
            if let Some(old) = car.seats[m.seat as usize].replace(m.who).filter(|old| *old != m.who) {
                commands.entity(old).remove::<Seated>();
            }
            commands.entity(m.who).insert(Seated { car: m.car, seat: m.seat });
            if m.force {
                // As core does.
                commands.entity(m.car).insert(Owner("core"));
            }
        }
    }
    for m in news.p3().read().copied().collect::<Vec<_>>() {
        let Ok((_, mut body, _, Some(seated), ..)) = people.get_mut(m.who) else { continue };
        let Ok((car, mut vehicle, ..)) = cars.get_mut(seated.car) else { continue };
        vehicle.seats[seated.seat as usize] = None;
        let side = if seated.seat.is_multiple_of(2) { -1.9 } else { 1.9 };
        let out = crate::right(car.yaw) * side;
        body.at = car.at + Vec3::new(out.x, 0.0, out.y);
        commands.entity(m.who).remove::<Seated>();
    }
    for m in shoves.read() {
        // The tyres stop it again at once.
        cars.get_mut(m.car).unwrap().0.at += m.change * 0.1;
    }
    let player = people.iter().find(|p| p.5.role == Role::Player).map_or(Vec3::ZERO, |p| p.1.at);
    for (mut body, _, pedals, motion) in &mut cars {
        // As in core, one far away stays as it is.
        if *motion == Motion::Free && body.at.distance(player) < 150.0 {
            let speed = flat(body.velocity).dot(crate::ahead(body.yaw)) + pedals.drive * 6.0 * dt;
            body.yaw += pedals.steer * speed * dt / 6.0;
            let v = crate::ahead(body.yaw) * if pedals.handbrake { 0.0 } else { speed };
            body.velocity = Vec3::new(v.x, 0.0, v.y);
            let step = body.velocity * dt;
            body.at += step;
        }
    }
    for (_, mut body, walk, seated, dead, _) in &mut people {
        if seated.is_some() || dead {
            continue;
        }
        body.velocity = Vec3::new(walk.way.x, 0.0, walk.way.y) * walk.speed;
        let step = body.velocity * dt;
        body.at += step;
        if walk.way.length() > 0.1 || walk.face.is_some() {
            body.yaw = walk.face.unwrap_or(crate::yaw_of(walk.way));
        }
    }
}

struct Game {
    app: App,
    me: Entity,
    attacks: usize,
    stars: Vec<u8>,
    depot: Vec<DepotEvent>,
    hunt: Vec<HuntEvent>,
    said: Vec<String>,
    /// How many boxes stand under each key.
    blocks: BTreeMap<String, usize>,
}
impl Game {
    /// The player stands at `at` and looks away from the block, so that everything can come.
    fn new(at: Vec3, stars: u8) -> Game {
        let mut app = App::new();
        app.configure_sets(Update, (Phase::Input, Phase::Think, Phase::Move, Phase::Contact, Phase::React, Phase::Show).chain());
        app.add_message::<MakePerson>().add_message::<MakeCar>().add_message::<GetIn>().add_message::<GetOut>().add_message::<GiveWeapon>();
        app.add_message::<Attack>().add_message::<Say>().add_message::<PlaySound>().add_message::<Notice>().add_message::<Alarm>();
        app.add_message::<Setback>().add_message::<Restored>().add_message::<Fired>().add_message::<Hurt>().add_message::<Effect>();
        app.add_message::<Crash>().add_message::<GotIn>().add_message::<GotOut>().add_message::<Release>();
        app.insert_resource(Clock { hour: 12.0, ..Clock::default() }).init_resource::<Blips>();
        app.insert_resource(Wanted { stars, ..Wanted::default() });
        app.insert_resource(oc_contract::View { eye: at + Vec3::Y * 2.0, forward: Vec3::NEG_Z });
        let city = City { tiles: vec![], parking: vec![], spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: Arc::new(Solids::from_boxes(vec![])), folder: "none".into() });
        app.add_plugins(ArmyPlugin).add_systems(Update, stand_in.in_set(Phase::Move));
        let mut army = app.world_mut().resource_mut::<Army>();
        (army.roads, army.loaded) = (roads::Roads::parse(&block()).unwrap(), true);
        let body = Body { at, yaw: 0.0, velocity: Vec3::ZERO, half: Vec3::new(0.3, 0.9, 0.3) };
        let me =
            app.world_mut().spawn((body, Person { role: Role::Player, seed: 1 }, Walk::default(), Act::Move, Player, Owner("core"))).id();
        Game { app, me, attacks: 0, stars: vec![], depot: vec![], hunt: vec![], said: vec![], blocks: BTreeMap::new() }
    }
    fn send<M: Message>(&mut self, m: M) {
        self.app.world_mut().write_message(m);
    }
    fn take<M: Message>(&mut self) -> Vec<M> {
        self.app.world_mut().resource_mut::<Messages<M>>().drain().collect()
    }
    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds / 0.05).round() as u32 {
            self.app.update();
            self.attacks += self.take::<Attack>().len();
            let stars = self.take::<SetStars>();
            self.stars.extend(stars.iter().map(|s| s.stars));
            let (depot, hunt, said) = (self.take::<DepotEvent>(), self.take::<HuntEvent>(), self.take::<Say>());
            self.depot.extend(depot);
            self.hunt.extend(hunt);
            self.said.extend(said.into_iter().map(|s| s.text));
            for b in self.take::<Blocks>() {
                self.blocks.insert(b.key, b.blocks.len());
            }
        }
    }
    fn all<T: Component>(&mut self) -> Vec<Entity> {
        let world = self.app.world_mut();
        world.query_filtered::<Entity, With<T>>().iter(world).collect()
    }
    fn kill(&mut self, who: Entity) {
        self.app.world_mut().entity_mut(who).insert(Dead { since: 0.0, by: None });
    }
    fn wanted(&mut self, stars: u8, seen: bool) {
        let at = self.app.world().get::<Body>(self.me).unwrap().at;
        *self.app.world_mut().resource_mut::<Wanted>() = Wanted { stars, seen, last_known: Some(at), cooling: 0.0, squared_at: None };
    }
}
const STREET: Vec3 = Vec3::new(0.0, 0.0, -94.0);

#[test]
fn five_stars_bring_trucks_late_and_the_soldiers_warn_before_they_shoot() {
    let mut g = Game::new(STREET, 4);
    g.run(20.0);
    assert!(g.hunt.is_empty(), "nothing at four stars");
    g.wanted(5, true);
    g.run(6.0);
    assert_eq!((g.hunt.len(), g.all::<Ride>().len()), (1, 0), "news first, trucks later");
    g.run(10.0);
    assert_eq!((g.all::<Ride>().len(), g.all::<Trooper>().len()), (2, 8));
    let green = |g: &Game, e: Entity| {
        let [_, red, green, blue] = g.app.world().get::<Vehicle>(e).unwrap().paint.to_be_bytes();
        green > red && green > blue + 20
    };
    assert!(g.all::<Ride>().iter().all(|r| green(&g, *r)), "the army comes in its own green");
    let far = |g: &Game, e: Entity| g.app.world().get::<Body>(e).unwrap().at.distance(STREET);
    assert!(g.all::<Ride>().iter().all(|r| far(&g, *r) > 60.0));
    // Until the first shot, somebody has shouted, and that some seconds ago.
    let mut waited = None;
    for _ in 0..240 {
        g.run(0.25);
        let shout = g.said.iter().any(|s| s.contains("Weapon down") || s.contains("Drop it"));
        waited = waited.or(shout.then_some(g.app.world().resource::<Clock>().seconds));
        if g.attacks > 0 {
            break;
        }
    }
    let now = g.app.world().resource::<Clock>().seconds;
    let front = &g.app.world().resource::<wants::ArmyFront>().0;
    assert!(front.iter().any(|(at, r)| at.distance(flat(STREET)) < *r && *r < 60.0), "the police know where to stay out: {front:?}");
    assert!(g.attacks > 0 && now - waited.unwrap() > squad::WARNED - 0.3, "{waited:?} {now}");
    // Hands up: nobody shoots any more.
    g.app.world_mut().entity_mut(g.me).insert(Act::HandsUp);
    g.run(1.0);
    g.attacks = 0;
    g.run(10.0);
    assert_eq!(g.attacks, 0);
}

#[test]
fn each_new_hunt_forgets_empty_squads_even_if_other_soldiers_remain() {
    let mut g = Game::new(STREET, 5);
    g.wanted(5, true);
    g.run(35.0);
    let soldier = g.all::<Trooper>()[0];
    let world = g.app.world_mut();
    let live = world.get::<Trooper>(soldier).unwrap().team;
    let stale = u32::MAX;
    // Out of the lorry and in the player's sight: one still on the way would go home with it when the hunt ends.
    world.entity_mut(soldier).remove::<Seated>().get_mut::<Body>().unwrap().at = STREET + Vec3::X * 6.0;
    {
        let mut army = world.resource_mut::<Army>();
        assert!(army.teams.contains_key(&live));
        army.teams.insert(stale, Team::default());
        army.hunt = Hunt::default();
    }

    g.hunt.clear();
    g.run(4.0);
    assert!(g.hunt.contains(&HuntEvent::Began));
    let teams = &g.app.world().resource::<Army>().teams;
    assert!(teams.contains_key(&live) && teams.contains_key(&GUARDS));
    assert!(!teams.contains_key(&stale));
}

#[test]
fn a_soldier_of_the_team_speaks_the_warning() {
    let mut g = Game::new(STREET, 5);
    g.wanted(5, true);
    for _ in 0..2400 {
        g.run(0.05);
        // The helicopter warns too, with its loudspeaker.
        let team = g.all::<Trooper>();
        let warns = |u: &Utter| matches!(u.what, Cue::Drop | Cue::LastWarning) && team.contains(&u.who);
        if let Some(u) = g.take::<Utter>().into_iter().find(warns) {
            let what = if g.said.iter().any(|s| s.contains("Weapon down")) { Cue::Drop } else { Cue::LastWarning };
            assert_eq!(u.what, what, "{:?}", g.said);
            return;
        }
    }
    panic!("nobody warns: {:?}", g.said);
}

#[test]
fn soldiers_step_aside_for_a_clear_shot_past_somebody_who_cowers_in_the_street() {
    let mut g = Game::new(STREET, 5);
    g.wanted(5, true);
    // One is left of each of two trucks, so nobody goes round. They stand side by side in the open.
    let mut left: Vec<(Entity, u32)> = vec![];
    while g.attacks == 0 || left.len() < 2 {
        g.run(0.25);
        let world = g.app.world_mut();
        left.clear();
        for (who, t) in world.query_filtered::<(Entity, &Trooper), Without<Seated>>().iter(world) {
            if left.len() < 2 && t.post.is_none() && left.iter().all(|l| l.1 != t.team) {
                left.push((who, t.team));
            }
        }
        assert!(g.app.world().resource::<Clock>().seconds < 120.0, "{left:?}");
    }
    for who in g.all::<Trooper>().into_iter().filter(|w| left.iter().all(|l| l.0 != *w)) {
        g.kill(who);
    }
    let now = g.app.world().resource::<Clock>().seconds;
    for ((who, _), x) in left.iter().zip([0.0, 3.0]) {
        let mut e = g.app.world_mut().entity_mut(*who);
        e.get_mut::<Body>().unwrap().at = STREET + Vec3::new(x, 0.0, -30.0);
        let mut t = e.get_mut::<Trooper>().unwrap();
        (t.cover, t.cover_at) = (None, now);
    }
    let cowers = STREET + Vec3::new(1.0, 0.0, -18.0);
    let body = Body { at: cowers, yaw: 0.0, velocity: Vec3::ZERO, half: Vec3::new(0.3, 0.9, 0.3) };
    g.app.world_mut().spawn((body, Person { role: Role::Civilian, seed: 2 }, Walk::default(), Act::Cower, Owner("people")));
    g.app.update();
    g.take::<Attack>();
    let place = |g: &Game, e: Entity| flat(g.app.world().get::<Body>(e).unwrap().at);
    let mut fired = HashSet::new();
    for _ in 0..10 * 20 {
        g.app.update();
        for a in g.take::<Attack>().iter().filter(|a| left.iter().any(|l| l.0 == a.who)) {
            let (from, to) = (place(&g, a.who), flat(STREET));
            assert!(guns::clear_of(from, to, [flat(cowers)].into_iter(), 0.5, guns::scatter(from.distance(to))), "from {from}");
            fired.insert(a.who);
        }
    }
    let [a, b] = [0, 1].map(|i| place(&g, left[i].0));
    assert!(fired.len() == 2 && a.distance(b) > 1.4, "{} fired, at {a} and {b}", fired.len());
}

#[test]
fn a_soldier_steps_aside_from_behind_a_van() {
    let mut g = Game::new(STREET, 5);
    g.wanted(5, true);
    let one = loop {
        g.run(0.25);
        let world = g.app.world_mut();
        let out = world.query_filtered::<(Entity, &Trooper), Without<Seated>>().iter(world).find(|t| t.1.post.is_none()).map(|t| t.0);
        if let Some(one) = out.filter(|_| g.attacks > 0) {
            break one;
        }
        assert!(g.app.world().resource::<Clock>().seconds < 120.0, "nobody came");
    };
    for who in g.all::<Trooper>().into_iter().filter(|w| *w != one) {
        g.kill(who);
    }
    // Two metres before them, across the line, and too high to shoot over.
    let at = STREET + Vec3::new(0.0, 0.0, -30.0);
    let half = Vec3::new(1.0, 1.3, 2.6);
    let van = Body { at: at + Vec3::Z * 2.5, yaw: std::f32::consts::FRAC_PI_2, half, ..Body::default() };
    let kind = Vehicle { model: "mote_hatch".into(), shape: 1.0, ..Vehicle::default() };
    g.app.world_mut().spawn((van, kind, Motion::Still, Pedals::default(), Owner("traffic")));
    let now = g.app.world().resource::<Clock>().seconds;
    let mut e = g.app.world_mut().entity_mut(one);
    e.get_mut::<Body>().unwrap().at = at;
    let mut t = e.get_mut::<Trooper>().unwrap();
    let hide = flat(at);
    (t.cover, t.cover_for, t.cover_at) = (Some(cover::Spot { hide, peek: hide }), flat(STREET), now);
    g.app.update();
    g.take::<Attack>();
    let plan = crate::Plan { at: flat(van.at), yaw: van.yaw, half: Vec2::new(half.x, half.z) };
    let mut fired = 0;
    for _ in 0..15 * 20 {
        g.app.update();
        for _ in g.take::<Attack>().iter().filter(|a| a.who == one) {
            let from = g.app.world().get::<Body>(one).unwrap().at;
            assert!(!guns::stops(&plan, van.at.y, half.y * 2.0, from + Vec3::Y * guns::RIFLE, STREET + Vec3::Y), "at the van from {from}");
            fired += 1;
        }
    }
    let stands = g.app.world().get::<Body>(one).unwrap().at;
    assert!(fired > 5, "{fired} rounds, at {stands}");
}

/// One soldier, `at` in the street, on the way to a cover behind the cars that stand on all four sides, so near that nobody gets out
/// between them. The first of them, towards the player, is a truck if so wished.
fn hemmed_in(at: Vec3, truck: bool) -> (Game, Entity, Vec<Entity>) {
    let mut g = Game::new(STREET, 5);
    g.wanted(5, true);
    let one = loop {
        g.run(0.25);
        let world = g.app.world_mut();
        let out = world.query_filtered::<(Entity, &Trooper), Without<Seated>>().iter(world).find(|t| t.1.post.is_none()).map(|t| t.0);
        if let Some(one) = out.filter(|_| g.attacks > 0) {
            break one;
        }
        assert!(g.app.world().resource::<Clock>().seconds < 120.0, "nobody came");
    };
    for who in g.all::<Trooper>().into_iter().filter(|w| *w != one) {
        g.kill(who);
    }
    let first = crate::yaw_of(flat(STREET - at));
    let cars = (0..4).map(|side| {
        let half = if truck && side == 0 { Vec3::new(1.25, 1.5, 3.65) } else { Vec3::new(0.9, 0.5, 2.2) };
        let way = first + side as f32 * std::f32::consts::FRAC_PI_2;
        let to = crate::ahead(way) * (half.x + 0.35);
        let body = Body { at: at + Vec3::new(to.x, 0.0, to.y), yaw: way + std::f32::consts::FRAC_PI_2, half, ..Body::default() };
        let car = Vehicle { model: "mote_hatch".into(), shape: 1.0, ..Vehicle::default() };
        g.app.world_mut().spawn((body, car, Motion::Still, Pedals::default(), Owner("traffic"))).id()
    });
    let cars = cars.collect();
    let now = g.app.world().resource::<Clock>().seconds;
    let mut e = g.app.world_mut().entity_mut(one);
    e.get_mut::<Body>().unwrap().at = at;
    let mut t = e.get_mut::<Trooper>().unwrap();
    let hide = flat(at) + Vec2::new(12.0, 0.0);
    (t.cover, t.cover_for, t.cover_at) = (Some(cover::Spot { hide, peek: hide }), flat(STREET), now);
    g.app.update();
    g.take::<Attack>();
    (g, one, cars)
}

#[test]
fn whoever_is_hemmed_in_between_cars_fights_from_there() {
    let at = STREET + Vec3::new(0.0, 0.0, -36.0);
    let (mut g, one, _) = hemmed_in(at, false);
    let mut fired = 0;
    for _ in 0..15 * 20 {
        g.app.update();
        fired += g.take::<Attack>().iter().filter(|a| a.who == one).count();
    }
    let stands = g.app.world().get::<Body>(one).unwrap().at;
    assert!(stands.distance(at) < 0.5 && fired > 5, "{fired} rounds, at {stands} and not {at}");
}

#[test]
fn whoever_is_hemmed_in_behind_a_truck_looks_for_another_place_and_does_not_fire_into_it() {
    let at = STREET + Vec3::new(0.0, 0.0, -36.0);
    let (mut g, one, cars) = hemmed_in(at, true);
    let truck = *g.app.world().get::<Body>(cars[0]).unwrap();
    let plan = Plan { at: flat(truck.at), yaw: truck.yaw, half: Vec2::new(truck.half.x, truck.half.z) };
    // The rounds past the truck, and those into it.
    let rounds = |g: &mut Game, seconds: u32| {
        let mut count = [0, 0];
        for _ in 0..seconds * 20 {
            g.app.update();
            for _ in g.take::<Attack>().iter().filter(|a| a.who == one) {
                let from = g.app.world().get::<Body>(one).unwrap().at + Vec3::Y * guns::RIFLE;
                count[usize::from(guns::stops(&plan, 0.0, truck.half.y * 2.0, from, STREET + Vec3::Y))] += 1;
            }
        }
        count
    };
    assert_eq!(rounds(&mut g, 12), [0, 0]);
    let t = g.app.world().get::<Trooper>(one).unwrap();
    assert!(!t.stuck && !t.shunned.is_empty(), "stuck {}, tried {:?}", t.stuck, t.shunned);
    // The other cars drive off, and the way round the truck is free.
    cars[1..].iter().for_each(|c| g.app.world_mut().entity_mut(*c).despawn());
    let [past, into] = rounds(&mut g, 25);
    assert!(past > 5 && into == 0, "{past} rounds past the truck, {into} into it");
}

#[test]
fn a_truck_pushes_its_way_through_a_jam_and_never_drives_through_metal() {
    let mut g = Game::new(STREET, 5);
    g.wanted(5, true);
    // Left cars from kerb to kerb, on both ways to the player, and nobody in them.
    let half = Vec3::new(0.9, 0.75, 2.2);
    let mut left = vec![];
    for x in [-70.0, 70.0] {
        for i in 0..9 {
            let body = Body { at: Vec3::new(x, 0.0, -109.0 + 2.6 * i as f32), yaw: std::f32::consts::FRAC_PI_2, half, ..Body::default() };
            let car = (body, Vehicle { model: "mote_hatch".into(), shape: 1.0, ..Vehicle::default() }, Motion::Still, Pedals::default());
            left.push((g.app.world_mut().spawn((car, Owner("traffic"))).id(), body.at));
        }
    }
    let place = |g: &Game, e: Entity| *g.app.world().get::<Body>(e).unwrap();
    let mut here = 200.0f32;
    for _ in 0..400 {
        g.run(0.25);
        for truck in g.all::<Ride>() {
            let t = place(&g, truck);
            here = here.min(t.at.distance(STREET));
            for (car, _) in &left {
                // The middle of a car is never under the truck.
                let plan = Plan { at: flat(t.at), yaw: t.yaw, half: Vec2::new(t.half.x, t.half.z) };
                assert!(!plan.holds(flat(place(&g, *car).at), 0.4), "{:?} in {:?}", place(&g, *car).at, t.at);
            }
        }
    }
    let moved = left.iter().filter(|(e, was)| place(&g, *e).at.distance(*was) > 0.5).count();
    assert!(here < 50.0 && (1..left.len()).contains(&moved), "came to {here} m, pushed {moved}");
}

#[test]
fn a_truck_knocked_far_away_drives_on() {
    let mut g = Game::new(STREET, 5);
    g.wanted(5, true);
    while g.all::<Ride>().is_empty() {
        g.run(0.25);
    }
    let truck = g.all::<Ride>()[0];
    let was = g.app.world().get::<Body>(truck).unwrap().at;
    assert!(was.distance(STREET) > 150.0);
    g.app.world_mut().get_mut::<Body>(truck).unwrap().velocity = Vec3::X * 0.7;
    g.app.world_mut().entity_mut(truck).insert(Motion::Free);
    g.run(14.0);
    assert!(g.app.world().get::<Body>(truck).unwrap().at.distance(was) > 10.0);
}

#[test]
fn whoever_stands_far_from_every_road_is_reached_across_the_open_land() {
    let mut g = Game::new(Vec3::new(-330.0, 0.0, 0.0), 5);
    g.wanted(5, true);
    let place = |g: &Game, e: Entity| g.app.world().get::<Body>(e).unwrap().at.distance(Vec3::new(-330.0, 0.0, 0.0));
    let mut near = f32::INFINITY;
    for _ in 0..120 {
        g.run(1.0);
        near = g.all::<Ride>().into_iter().map(|r| place(&g, r)).fold(near, f32::min);
        if g.attacks > 0 {
            break;
        }
    }
    assert!(near < 60.0 && g.attacks > 0, "{near} m, {} shots", g.attacks);
}

#[test]
fn a_long_fight_never_brings_more_than_the_total_and_leaves_nothing_behind() {
    let mut g = Game::new(STREET, 5);
    g.wanted(5, true);
    let (mut vehicles, mut soldiers) = (HashSet::new(), HashSet::new());
    let (mut barriers, mut fell_in_a_seat) = (false, false);
    for _ in 0..150 {
        g.run(3.0);
        let (rides, troops) = (g.all::<Ride>(), g.all::<Trooper>());
        vehicles.extend(rides);
        barriers |= g.blocks.get("army/shutter/block").is_some_and(|n| *n > 0);
        // One falls every three seconds.
        if let Some(who) = troops.iter().find(|t| g.app.world().get::<Dead>(**t).is_none()) {
            fell_in_a_seat |= g.app.world().get::<Seated>(*who).is_some();
            g.kill(*who);
        }
        soldiers.extend(troops);
    }
    let (most, crew) = total();
    assert!(vehicles.len() < most as usize && soldiers.len() <= crew as usize, "{} {}", vehicles.len(), soldiers.len());
    assert!(vehicles.len() >= 5 && soldiers.len() >= 15 && barriers, "{} {} {barriers}", vehicles.len(), soldiers.len());
    assert_eq!(g.hunt, [HuntEvent::Began]);
    // Whose crew is dead stands there for anybody.
    let left = vehicles.iter().filter(|v| g.app.world().get::<Owner>(**v).is_some_and(|o| o.0 == "core")).count();
    assert!(left > 0);
    g.wanted(4, false);
    // Nobody looks at the street any more, and also those who fell in a seat have to go.
    assert!(fell_in_a_seat);
    let away = Vec3::new(0.0, 0.0, -500.0);
    g.app.world_mut().get_mut::<Body>(g.me).unwrap().at = away;
    g.app.world_mut().resource_mut::<oc_contract::View>().eye = away + Vec3::Y * 2.0;
    g.run(90.0);
    assert_eq!(g.hunt, [HuntEvent::Began, HuntEvent::Withdraws, HuntEvent::Over]);
    assert_eq!((g.all::<Ride>().len(), g.all::<Trooper>().len(), g.all::<Gunship>().len()), (0, 0, 0));
    assert!(g.blocks["army/shutter/block"] == 0 && g.app.world().resource::<ClosedLanes>().0.is_empty());
    assert!(g.app.world().resource::<wants::ArmyFront>().0.is_empty());
}

#[test]
fn nobody_blocks_a_road_against_a_swimmer() {
    let mut g = Game::new(STREET.with_y(crate::SEA - 0.9), 5);
    g.wanted(5, true);
    g.run(110.0);
    assert!(!g.all::<Ride>().is_empty() && g.blocks.get("army/shutter/block").is_none_or(|n| *n == 0));
}

#[test]
fn a_diver_is_seen_from_near_only_and_nobody_in_a_house_from_the_air() {
    let mut g = Game::new(STREET, 5);
    g.wanted(5, true);
    // Until somebody is out on foot.
    let mut foot: Vec<Entity> = vec![];
    for _ in 0..400 {
        g.run(0.25);
        let world = g.app.world_mut();
        foot = world.query_filtered::<Entity, (With<Trooper>, Without<Seated>)>().iter(world).collect();
        if !foot.is_empty() {
            break;
        }
    }
    let one = foot[0];
    let (under, house) = (wants::Concealed { under_water: true, ..default() }, wants::Concealed { indoors: true, ..default() });
    // One frame with that soldier so far off and the eyes on the player.
    let mut sees = |far: f32, how: wants::Concealed| {
        g.app.insert_resource(how);
        let mut body = g.app.world_mut().get_mut::<Body>(one).unwrap();
        (body.at, body.yaw) = (STREET + Vec3::X * far, crate::yaw_of(Vec2::NEG_X));
        g.app.world_mut().get_mut::<Trooper>(one).unwrap().look_at = 0.0;
        g.app.update();
        g.app.world().get::<Trooper>(one).unwrap().sees
    };
    assert!(sees(20.0, default()) && !sees(20.0, under) && sees(5.0, under) && !sees(7.0, under));
    assert!(sees(20.0, house), "through the open door as ever");
    // The automatic close-range sight cannot see the player directly above through a ceiling.
    let roof = oc_city::collide::Obb::new(STREET + Vec3::Y * 4.0, Vec3::new(8.0, 0.3, 8.0), 0.0, 0.0, oc_city::collide::Kind::Solid);
    let mut above_soldier = |blocks| {
        let world = g.app.world_mut();
        world.resource_mut::<Town>().solids = Arc::new(Solids::from_boxes(blocks));
        world.get_mut::<Body>(g.me).unwrap().at = STREET + Vec3::Y * 6.0;
        world.get_mut::<Body>(one).unwrap().at = STREET;
        world.get_mut::<Trooper>(one).unwrap().look_at = 0.0;
        g.app.insert_resource(wants::Concealed::default());
        g.app.update();
        g.app.world().get::<Trooper>(one).unwrap().sees
    };
    assert!(!above_soldier(vec![roof]) && above_soldier(vec![]));
    g.app.world_mut().get_mut::<Body>(g.me).unwrap().at = STREET;
    // By night so far off only somebody with a lamp burning.
    let mut by_night = |lamp: bool| {
        let me = g.me;
        g.app.world_mut().resource_mut::<Clock>().hour = 23.0;
        g.app.insert_resource(wants::Concealed::default());
        if lamp {
            g.app.world_mut().entity_mut(me).insert(Shines);
        }
        let mut body = g.app.world_mut().get_mut::<Body>(one).unwrap();
        (body.at, body.yaw) = (STREET + Vec3::X * 70.0, crate::yaw_of(Vec2::NEG_X));
        g.app.world_mut().get_mut::<Trooper>(one).unwrap().look_at = 0.0;
        g.app.update();
        g.app.world().get::<Trooper>(one).unwrap().sees
    };
    assert_eq!([by_night(false), by_night(true)], [false, true]);
    // The helicopter right above them, after a second look.
    let mut above = |how: wants::Concealed| {
        let mut army = g.app.world_mut().resource_mut::<Army>();
        let mark = Mark { hides: how, ..army.mark.unwrap() };
        army.ship_since = None;
        let solids = Solids::from_boxes(vec![]);
        [0.0, 1.0].map(|now| extras::heli_sees(&mut army, &solids, STREET + Vec3::Y * 30.0, &mark, now))[1]
    };
    assert!(above(default()) && !above(under) && !above(house));
}

#[test]
fn unhurt_soldiers_get_back_in_and_drive_home_when_the_stars_drop() {
    let mut g = Game::new(STREET, 5);
    g.wanted(5, true);
    g.run(75.0);
    assert!(g.all::<Ride>().len() >= 2);
    g.wanted(4, false);
    g.run(110.0);
    assert_eq!((g.all::<Ride>().len(), g.all::<Trooper>().len()), (0, 0), "{:?}", g.hunt);
    assert_eq!(g.all::<Vehicle>().len(), 0, "none is left standing in the street");
    assert_eq!(*g.hunt.last().unwrap(), HuntEvent::Over);
}

#[test]
fn the_helicopter_attacks_and_shots_bring_it_down() {
    let mut g = Game::new(STREET, 5);
    g.wanted(5, true);
    g.run(100.0);
    let ship = g.all::<Gunship>()[0];
    for _ in 0..40 {
        let at = g.app.world().get::<Body>(ship).unwrap().at;
        g.send(Fired { by: g.me, from: STREET + Vec3::Y * 1.4, to: at + Vec3::Y * 1.6, hit: None });
        g.run(0.1);
    }
    g.run(12.0);
    let shown = *g.app.world().get::<Gunship>(ship).unwrap();
    assert!(shown.wreck && g.app.world().get::<Body>(ship).unwrap().at.y < 0.1, "{shown:?}");
    assert_eq!(g.blocks["army/shutter/wreck"], 2);
}

#[test]
fn a_guest_goes_in_through_the_open_barrier_until_a_shot_falls() {
    let mut g = Game::new(Vec3::new(0.0, 0.0, 400.0), 0);
    g.app.world_mut().resource_mut::<Army>().has_depot = true;
    let rule =
        |g: &mut Game, guests: bool| *g.app.world_mut().resource_mut::<wants::DepotRules>() = wants::DepotRules { quiet: guests, guests };
    let put = |g: &mut Game, at: Vec3| g.app.world_mut().get_mut::<Body>(g.me).unwrap().at = at;
    rule(&mut g, true);
    g.run(1.0);
    for (x, z) in [(28.0, 601.0), (35.0, 601.0), (50.0, 601.0), (58.0, 612.0)] {
        put(&mut g, Vec3::new(x, 0.0, z));
        g.run(2.0);
        assert_eq!(g.blocks["army/shutter/boom"], 0, "the barrier is up");
    }
    assert_eq!((g.stars.len(), g.depot.clone(), g.said.clone(), g.attacks), (0, vec![DepotEvent::Entered], vec![], 0));
    let from = Vec3::new(58.0, 1.4, 612.0);
    g.send(Fired { by: g.me, from, to: from + Vec3::Y * 20.0, hit: None });
    g.run(4.0);
    assert_eq!((g.stars.clone(), g.depot.clone()), (vec![4], vec![DepotEvent::Entered, DepotEvent::Alarm]));
    assert!(g.blocks["army/shutter/boom"] > 0, "down, although the rule still says guest");
    // A new visit, and the mission says that they were noticed.
    rule(&mut g, false);
    g.run(0.2);
    rule(&mut g, true);
    g.run(2.0);
    assert_eq!((g.stars.len(), g.blocks["army/shutter/boom"]), (1, 0));
    rule(&mut g, false);
    g.run(0.2);
    assert_eq!((g.stars.clone(), g.depot.len()), (vec![4, 4], 3));
}

#[test]
fn a_vehicle_is_stolen_although_core_has_it_since_the_door_opened() {
    let mut g = Game::new(Vec3::new(0.0, 0.0, 400.0), 0);
    g.app.world_mut().resource_mut::<Army>().has_depot = true;
    g.run(1.0);
    g.app.world_mut().get_mut::<Body>(g.me).unwrap().at = Vec3::new(58.0, 0.0, 612.0);
    g.run(0.5);
    let world = g.app.world_mut();
    let (car, bay) = world.query::<(Entity, &Parked)>().iter(world).find(|c| c.1.model == "army_truck").map(|c| (c.0, c.1.bay)).unwrap();
    assert!(world.query::<(&Vehicle, &Parked)>().iter(world).all(|c| c.0.paint == PAINT), "the depot's stand there in the same green");
    world.entity_mut(car).insert(Owner("core"));
    // Climbing in takes a while.
    g.run(0.5);
    g.send(GetIn { who: g.me, car, seat: 0, force: false });
    g.run(0.5);
    assert_eq!((g.stars.clone(), g.depot[2]), (vec![4, 5], DepotEvent::Stolen { car, model: "army_truck" }));
    let world = g.app.world();
    assert!(world.get::<Parked>(car).is_none());
    let army = world.resource::<Army>();
    assert!(world.resource::<Clock>().seconds - army.taken[bay] < 1.0, "its bay stays empty for a while");
}

#[test]
fn the_depot_raises_the_stars_and_a_stolen_vehicle_makes_it_five() {
    let mut g = Game::new(Vec3::new(0.0, 0.0, 400.0), 0);
    g.app.world_mut().resource_mut::<Army>().has_depot = true;
    g.run(1.0);
    assert_eq!((g.all::<Parked>().len(), g.all::<Trooper>().len(), g.stars.len()), (3, 6, 0));
    g.app.world_mut().get_mut::<Body>(g.me).unwrap().at = Vec3::new(58.0, 0.0, 612.0);
    g.run(1.0);
    assert_eq!((g.stars.clone(), g.depot.clone()), (vec![4], vec![DepotEvent::Entered, DepotEvent::Alarm]));
    g.run(12.0);
    assert!(g.attacks > 0, "the guards fight");
    let world = g.app.world_mut();
    let car = world.query::<(Entity, &Parked)>().iter(world).find(|c| c.1.model == "army_truck").unwrap().0;
    g.send(GetIn { who: g.me, car, seat: 0, force: false });
    g.run(0.5);
    assert_eq!((g.stars.clone(), g.depot[2]), (vec![4, 5], DepotEvent::Stolen { car, model: "army_truck" }));
    assert_eq!(g.app.world().get::<Owner>(car).unwrap().0, "core");
    g.app.world_mut().get_mut::<Body>(car).unwrap().at = Vec3::new(0.0, 0.0, 300.0);
    g.run(0.3);
    assert_eq!(g.depot.last(), Some(&DepotEvent::Away { car }));
    g.app.world_mut().get_mut::<Body>(car).unwrap().at = Vec3::new(0.0, 0.0, 0.0);
    g.run(0.3);
    assert_eq!((g.all::<Parked>().len(), g.all::<Trooper>().len()), (0, 0), "gone when nobody is near");
}

#[test]
fn soldiers_who_drive_home_stay_as_long_as_a_friend_is_near() {
    let mut g = Game::new(STREET, 5);
    g.wanted(5, true);
    g.run(75.0);
    let rides = g.all::<Ride>().len();
    assert!(rides >= 2);
    // Somebody is near wherever it is: a friend every 200 m. Set now, so that it has no say in who was made here.
    let others = (-15..=15).flat_map(|x| (-15..=15).map(move |z| (Vec3::new(x as f32 * 200.0, 0.0, z as f32 * 200.0), 0.0))).collect();
    g.app.insert_resource(oc_contract::Turf { me: STREET, others });
    g.wanted(4, false);
    g.run(110.0);
    assert!(g.all::<Ride>().len() >= rides, "one went from before the friend");
}
