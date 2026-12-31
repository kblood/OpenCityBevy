//! Two games in one program, each with the wire, the mirrors, the puppets and the deeds: they meet, ride together, swap drivers,
//! hand over a parked car, and one leaves. A small stand-in does what the game's core does for them.
#![cfg(feature = "wire")]

use bevy::prelude::*;
use oc_contract::*;
use oc_net::{
    deeds::DeedsPlugin,
    mirrors::{Known, MirrorsPlugin, MirrorsSystems},
    puppets::PuppetsPlugin,
    seam::{Friends, Join, Leave, Numbered, Open, Side},
    wire::{MemoryHub, WirePlugin, WireSettings},
};
use std::time::{Duration, Instant};

/// Makes what is asked for, seats who asks to sit, and lets go of what it is told to.
#[allow(clippy::too_many_arguments)]
fn core(
    mut commands: Commands,
    (mut people, mut cars): (MessageReader<MakePerson>, MessageReader<MakeCar>),
    (mut get_in, mut get_out): (MessageReader<GetIn>, MessageReader<GetOut>),
    (mut teleport, mut release): (MessageReader<Teleport>, MessageReader<Release>),
    mut vehicles: Query<&mut Vehicle>,
    mut owners: Query<&mut Owner>,
    mut bodies: Query<&mut Body>,
    seated: Query<&Seated>,
    mut taken: Local<Vec<(Entity, u8, Entity)>>,
) {
    taken.clear();
    for m in people.read() {
        commands.entity(m.entity).insert((
            Person { role: m.role, seed: m.seed },
            Body { at: m.at, yaw: m.yaw, velocity: Vec3::ZERO, half: Vec3::new(0.35, 0.9, 0.35) },
            Owner(m.owner),
            (Motion::Free, Walk::default(), Act::Move, Health { now: 100.0, full: 100.0, armour: 0.0 }),
            Visibility::default(),
        ));
    }
    for m in cars.read() {
        commands.entity(m.entity).insert((
            Vehicle { model: m.model.clone(), paint: m.paint, keeper: m.keeper, shape: 1.0, ..default() },
            Body { at: m.at, yaw: m.yaw, velocity: Vec3::ZERO, half: Vec3::new(0.9, 0.7, 2.2) },
            Owner(m.owner),
            Pedals::default(),
            m.motion,
        ));
    }
    for g in get_in.read() {
        let afar = |e: Entity| owners.get(e).is_ok_and(|o| o.0 == AFAR);
        // As `src/doors.rs`: nobody of ours sits down at the wheel of another's car.
        if g.seat == 0 && afar(g.car) && !afar(g.who) {
            continue;
        }
        let Ok(mut car) = vehicles.get_mut(g.car) else { continue };
        let free = car.seats[g.seat as usize].is_none() && !car.seats.contains(&Some(g.who));
        let busy = seated.contains(g.who) || taken.iter().any(|t| t.2 == g.who);
        if free && !busy {
            car.seats[g.seat as usize] = Some(g.who);
            taken.push((g.car, g.seat, g.who));
            commands.entity(g.who).insert((Seated { car: g.car, seat: g.seat }, Act::Sit));
        }
    }
    for g in get_out.read() {
        if let Ok(s) = seated.get(g.who)
            && let Ok(mut car) = vehicles.get_mut(s.car)
        {
            car.seats[s.seat as usize] = None;
            commands.entity(g.who).remove::<Seated>().insert(Act::Move);
        }
    }
    for t in teleport.read() {
        if let Ok(mut body) = bodies.get_mut(t.who) {
            body.at = t.at;
        }
    }
    for r in release.read() {
        if let Ok(mut owner) = owners.get_mut(r.entity) {
            owner.0 = r.to;
        }
    }
}

fn clock(time: Res<Time<Real>>, mut clock: ResMut<Clock>) {
    clock.dt = time.delta_secs();
    clock.seconds += f64::from(time.delta_secs());
}

/// Set to make this game leave: the game's menus write `Leave` in `Update`, before the mirrors run.
#[derive(Resource, Default)]
struct Going(bool);
fn go(mut going: ResMut<Going>, mut leave: MessageWriter<Leave>) {
    if std::mem::take(&mut going.0) {
        leave.write(Leave);
    }
}

struct Game {
    app: App,
    me: Entity,
}

impl Game {
    fn new(hub: &MemoryHub, at: Vec3) -> Game {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, WirePlugin, MirrorsPlugin, PuppetsPlugin, DeedsPlugin))
            .insert_resource(WireSettings { memory: Some(hub.clone()), ..default() })
            .insert_resource(Clock { seconds: 100.0, dt: 0.0, day: 1, hour: 12.0 })
            .init_resource::<Weather>()
            .init_resource::<Wallet>()
            .init_resource::<Goal>()
            .init_resource::<Blips>()
            .init_resource::<Wanted>()
            .init_resource::<Going>()
            .add_message::<Hurt>()
            .add_message::<Crash>()
            .configure_sets(Update, (Phase::Input, Phase::Think, Phase::Move, Phase::Contact, Phase::React, Phase::Show).chain())
            .add_systems(Update, (clock.before(Phase::Input), go.before(MirrorsSystems), core.after(Phase::Think).before(Phase::Move)));
        let half = Vec3::new(0.35, 0.9, 0.35);
        let me = app
            .world_mut()
            .spawn((
                Player,
                Person { role: Role::Player, seed: 1 },
                Body { at, half, ..Body::default() },
                Owner("core"),
                (Motion::Free, Walk::default(), Act::Move, Health { now: 100.0, full: 100.0, armour: 0.0 }),
            ))
            .id();
        Game { app, me }
    }
    fn parked(&mut self, at: Vec3) -> Entity {
        let vehicle = Vehicle { model: "mote_hatch".into(), keeper: Keeper::Civilian, shape: 1.0, ..default() };
        let body = Body { at, half: Vec3::new(0.9, 0.7, 2.2), ..Body::default() };
        self.app.world_mut().spawn((vehicle, body, Owner("core"), Motion::Free, Pedals::default())).id()
    }
    fn side(&self) -> Side {
        *self.app.world().resource::<Side>()
    }
    /// What stands here for what the other game calls `theirs`.
    fn of(&self, other: &Game, theirs: Entity) -> Option<Entity> {
        let id = other.app.world().get::<Numbered>(theirs)?.0;
        self.app.world().resource::<Known>().entity(id).filter(|&e| self.app.world().get::<Body>(e).is_some())
    }
    fn owner(&self, e: Entity) -> &'static str {
        self.app.world().get::<Owner>(e).map_or("", |o| o.0)
    }
    fn seats(&self, car: Entity) -> [Option<Entity>; 4] {
        self.app.world().get::<Vehicle>(car).map_or([None; 4], |v| v.seats)
    }
    fn get_in(&mut self, car: Entity, seat: u8) {
        let who = self.me;
        self.app.world_mut().write_message(GetIn { who, car, seat, force: false });
    }
    fn get_out(&mut self) {
        let who = self.me;
        self.app.world_mut().write_message(GetOut { who, dive: false });
    }
    fn walk_to(&mut self, at: Vec3) {
        let me = self.me;
        self.app.world_mut().get_mut::<Body>(me).unwrap().at = at;
    }
}

fn step(games: &mut [Game; 2]) {
    for game in games.iter_mut() {
        game.app.update();
    }
    std::thread::sleep(Duration::from_millis(10));
}

fn until(games: &mut [Game; 2], what: &str, done: impl Fn(&[Game; 2]) -> bool) {
    let start = Instant::now();
    while !done(games) {
        assert!(start.elapsed() < Duration::from_secs(10), "never: {what}");
        step(games);
    }
}

fn run(games: &mut [Game; 2], seconds: f32) {
    let start = Instant::now();
    while start.elapsed().as_secs_f32() < seconds {
        step(games);
    }
}

#[test]
fn two_games_meet_ride_together_swap_drivers_hand_over_a_car_and_part() {
    let hub = MemoryHub::default();
    let mut g = [Game::new(&hub, Vec3::ZERO), Game::new(&hub, Vec3::new(3.0, 0.0, 0.0))];
    let car = g[0].parked(Vec3::new(6.0, 0.0, 0.0));
    let other = g[0].parked(Vec3::new(0.0, 0.0, 12.0));
    g[0].app.world_mut().write_message(Open { port: 47800, name: "Ann".into() });
    step(&mut g);
    g[1].app.world_mut().write_message(Join { address: "somewhere".into(), name: "Ben".into() });
    until(&mut g, "Ben gets in", |g| g[1].side() == Side::Guest(1) && g[0].app.world().resource::<Friends>().0.len() == 2);

    // They meet: each sees the other and the host's parked cars.
    until(&mut g, "they see each other and the cars", |g| {
        g[0].of(&g[1], g[1].me).is_some()
            && g[1].of(&g[0], g[0].me).is_some()
            && g[1].of(&g[0], car).is_some()
            && g[1].of(&g[0], other).is_some()
    });
    let (ann, ben) = (g[1].of(&g[0], g[0].me).unwrap(), g[0].of(&g[1], g[1].me).unwrap());
    let (there, spare) = (g[1].of(&g[0], car).unwrap(), g[1].of(&g[0], other).unwrap());
    assert_eq!((g[1].owner(there), g[0].owner(ben)), (AFAR, AFAR));

    // Ride together: Ann drives, Ben beside.
    let me = [g[0].me, g[1].me];
    g[0].get_in(car, 0);
    until(&mut g, "Ann sits, seen by Ben", |g| g[1].seats(there)[0] == Some(ann));
    g[1].get_in(there, 1);
    until(&mut g, "Ben sits beside her on both", |g| g[0].seats(car)[1] == Some(ben) && g[1].seats(there)[1] == Some(me[1]));
    assert_eq!(g[0].seats(car)[0], Some(me[0]));

    // Swap drivers: both out, and Ben takes the wheel, so the car becomes his.
    g[0].get_out();
    g[1].get_out();
    until(&mut g, "both are out", |g| g[0].seats(car) == [None; 4] && g[1].seats(there) == [None; 4]);
    run(&mut g, 0.5);
    g[1].get_in(there, 0);
    until(&mut g, "the car is Ben's and he drives it", |g| {
        g[1].owner(there) != AFAR && g[0].owner(car) == AFAR && g[1].seats(there)[0] == Some(me[1]) && g[0].seats(car)[0] == Some(ben)
    });
    g[0].get_in(car, 1);
    until(&mut g, "Ann is his passenger", |g| g[0].seats(car)[1] == Some(me[0]) && g[1].seats(there)[1] == Some(ann));
    g[0].get_out();
    g[1].get_out();
    until(&mut g, "out again", |g| g[0].seats(car) == [None; 4] && g[1].seats(there) == [None; 4]);

    // Ann walks far off: the parked car she leaves behind goes to Ben, who stands by it.
    g[0].walk_to(Vec3::new(300.0, 0.0, 0.0));
    until(&mut g, "the parked car is Ben's", |g| g[1].owner(spare) != AFAR && g[0].owner(other) == AFAR);
    g[0].walk_to(Vec3::ZERO);
    run(&mut g, 1.0);

    // Ben leaves: his cars stay with Ann, and nothing of him or of her stays on the other's screen.
    g[1].app.world_mut().resource_mut::<Going>().0 = true;
    until(&mut g, "Ben has gone", |g| g[1].side() == Side::Alone && g[0].app.world().resource::<Friends>().0.len() == 1);
    run(&mut g, 2.0);
    assert_eq!((g[0].owner(car) != AFAR, g[0].owner(other) != AFAR), (true, true), "the cars are Ann's again");
    assert!(g[0].app.world().get_entity(ben).is_err(), "Ben is gone from Ann's street");
    assert!(g[1].app.world().get_entity(ann).is_err(), "Ann is gone from Ben's street");
}

#[test]
fn what_one_keeps_is_the_others_when_one_is_moved_far_or_leaves() {
    let hub = MemoryHub::default();
    let mut g = [Game::new(&hub, Vec3::ZERO), Game::new(&hub, Vec3::new(3.0, 0.0, 0.0))];
    let car = g[0].parked(Vec3::new(6.0, 0.0, 0.0));
    let half = Vec3::new(0.35, 0.9, 0.35);
    let walker = g[0]
        .app
        .world_mut()
        .spawn((
            Person { role: Role::Civilian, seed: 7 },
            Body { at: Vec3::new(0.0, 0.0, 5.0), half, ..Body::default() },
            Owner("people"),
            (Motion::Free, Walk::default(), Act::Move, Health { now: 60.0, full: 100.0, armour: 0.0 }),
        ))
        .id();
    g[0].app.world_mut().write_message(Open { port: 47801, name: "Ann".into() });
    step(&mut g);
    g[1].app.world_mut().write_message(Join { address: "somewhere".into(), name: "Ben".into() });
    until(&mut g, "Ben sees the car and the walker", |g| g[1].of(&g[0], car).is_some() && g[1].of(&g[0], walker).is_some());
    let (there, she) = (g[1].of(&g[0], car).unwrap(), g[1].of(&g[0], walker).unwrap());
    run(&mut g, 0.5);

    // Ann is carried off to hospital: Ben keeps the very same ones, where they stood.
    g[0].walk_to(Vec3::new(2000.0, 0.0, 0.0));
    until(&mut g, "they are Ben's", |g| g[1].owner(she) == "people" && g[1].owner(there) != AFAR);
    run(&mut g, 2.0);
    assert!(g[1].app.world().get_entity(there).is_ok() && g[1].app.world().get_entity(she).is_ok());
    assert_eq!(g[1].app.world().get::<Body>(she).unwrap().at, Vec3::new(0.0, 0.0, 5.0));
    assert_eq!(g[1].app.world().get::<Health>(she).unwrap().now, 60.0);

    // She comes back and sees them as Ben's; then he leaves, and they are hers again.
    g[0].walk_to(Vec3::ZERO);
    until(&mut g, "Ann sees Ben's", |g| g[0].of(&g[1], there).is_some() && g[0].of(&g[1], she).is_some());
    let (mine, hers) = (g[0].of(&g[1], there).unwrap(), g[0].of(&g[1], she).unwrap());
    assert_eq!((g[0].owner(mine), g[0].owner(hers)), (AFAR, AFAR));
    g[1].app.world_mut().resource_mut::<Going>().0 = true;
    until(&mut g, "Ben has gone", |g| g[1].side() == Side::Alone && g[0].app.world().resource::<Friends>().0.len() == 1);
    run(&mut g, 2.0);
    assert!(g[0].app.world().get_entity(mine).is_ok() && g[0].app.world().get_entity(hers).is_ok());
    assert_eq!((g[0].owner(mine) != AFAR, g[0].owner(hers)), (true, "people"));
    assert_eq!(g[0].app.world().get::<Health>(hers).unwrap().now, 60.0);
}
