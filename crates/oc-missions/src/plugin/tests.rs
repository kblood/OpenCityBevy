//! The plugin in a small town with a stand-in for core: whatever way a mission ends, nobody and nothing of it stays.

use super::*;
use crate::{
    drive::{Feet, Pose, roll},
    emergency::Service,
    map::{Settlement, forward, small},
    race,
};
use oc_city::collide::{Kind, Obb, World};
use std::sync::Arc;

/// What was sent, for the tests to look at.
#[derive(Resource, Default)]
struct Log {
    told: Vec<String>,
    paid: Vec<i64>,
    ended: Vec<bool>,
    saves: usize,
    water: usize,
    placed: Vec<String>,
    freed: usize,
    news: Vec<RadioNews>,
    /// What the guards were told, and how many stars there are to be.
    orders: Vec<String>,
    films: Vec<String>,
    arms: Vec<String>,
    rounds: Vec<u32>,
    sounds: Vec<String>,
}

const DT: f32 = 0.05;

fn clock(mut clock: ResMut<Clock>, mut prompt: ResMut<Prompt>) {
    clock.dt = DT;
    clock.seconds += f64::from(DT);
    *prompt = Prompt::default();
}

type Cars<'w, 's> = Query<'w, 's, (Entity, &'static mut Vehicle, &'static mut Body, &'static Pedals), Without<Person>>;
type People<'w, 's> = Query<'w, 's, (Entity, &'static mut Body, &'static Walk, Option<&'static Seated>), With<Person>>;

fn make(
    mut commands: Commands,
    mut people: MessageReader<MakePerson>,
    mut cars: MessageReader<MakeCar>,
    mut release: MessageReader<Release>,
) {
    for m in people.read() {
        let body = Body { at: m.at, yaw: m.yaw, half: Vec3::new(0.35, 0.9, 0.35), ..default() };
        let health = Health { now: 100.0, full: 100.0, armour: 0.0 };
        let person = Person { role: m.role, seed: m.seed };
        commands.entity(m.entity).insert((body, person, Walk::default(), Act::default(), health, Owner(m.owner)));
    }
    for m in cars.read() {
        let body = Body { at: m.at, yaw: m.yaw, half: Vec3::new(0.9, 0.7, 2.2), ..default() };
        let vehicle = Vehicle { model: m.model.clone(), paint: m.paint, keeper: m.keeper, shape: 1.0, ..default() };
        commands.entity(m.entity).insert((body, vehicle, Pedals::default(), m.motion, Owner(m.owner)));
    }
    for m in release.read() {
        commands.entity(m.entity).insert(Owner(m.to));
    }
}

/// The player opens the door first: the car is core's at once, and they sit in it only when they have climbed in.
const CLIMB: f64 = 1.5;

fn seats(
    mut commands: Commands,
    clock: Res<Clock>,
    mut into: MessageReader<GetIn>,
    mut out: MessageReader<GetOut>,
    mut got_in: MessageWriter<GotIn>,
    mut cars: Cars,
    player: Query<Entity, With<Player>>,
    mut climbing: Local<Vec<(f64, GetIn)>>,
) {
    for m in into.read() {
        let drives = m.seat == 0 && player.contains(m.who);
        if drives && cars.contains(m.car) {
            commands.entity(m.car).insert(Owner("core"));
        }
        climbing.push((clock.seconds + if drives { CLIMB } else { 0.0 }, *m));
    }
    let now = clock.seconds;
    for (_, m) in climbing.extract_if(.., |c| c.0 <= now) {
        let Ok((_, mut car, ..)) = cars.get_mut(m.car) else { continue };
        let seat = &mut car.seats[usize::from(m.seat)];
        if seat.is_some() && !m.force {
            continue;
        }
        *seat = Some(m.who);
        commands.entity(m.who).insert(Seated { car: m.car, seat: m.seat });
        got_in.write(GotIn { who: m.who, car: m.car, seat: m.seat, pulled_out: None });
    }
    for m in out.read() {
        for (_, mut car, ..) in &mut cars {
            car.seats.iter_mut().filter(|s| **s == Some(m.who)).for_each(|s| *s = None);
        }
        commands.entity(m.who).remove::<Seated>();
    }
}

fn motion(mut commands: Commands, mut teleport: MessageReader<Teleport>, mut cars: Cars, mut people: People) {
    let mut out = Vec::new();
    for (_, mut car, ..) in &mut cars {
        car.seats.iter_mut().filter(|s| s.is_some_and(|who| !people.contains(who))).for_each(|s| *s = None);
    }
    for m in teleport.read() {
        if let Ok((_, _, mut body, _)) = cars.get_mut(m.who) {
            (body.at, body.yaw, body.velocity) = (m.at, m.yaw, Vec3::ZERO);
        } else if let Ok((_, mut body, ..)) = people.get_mut(m.who) {
            (body.at, body.yaw) = (m.at, m.yaw);
            // Out of the car they sat in.
            commands.entity(m.who).remove::<Seated>();
            cars.iter_mut().for_each(|(_, mut car, ..)| car.seats.iter_mut().filter(|s| **s == Some(m.who)).for_each(|s| *s = None));
            out.push(m.who);
        }
    }
    for (_, _, mut body, pedals) in &mut cars {
        let mut pose = Pose { at: flat(body.at), yaw: body.yaw, speed: flat(body.velocity).dot(forward(body.yaw)) };
        roll(&mut pose, Feet { drive: pedals.drive, steer: pedals.steer, handbrake: pedals.handbrake }, DT);
        let way = forward(pose.yaw) * pose.speed;
        *body = Body { at: Vec3::new(pose.at.x, body.at.y, pose.at.y), yaw: pose.yaw, velocity: Vec3::new(way.x, 0.0, way.y), ..*body };
    }
    for (who, mut body, walk, seated) in &mut people {
        if let Some((_, _, car, _)) = seated.filter(|_| !out.contains(&who)).and_then(|s| cars.get(s.car).ok()) {
            body.at = car.at;
        } else {
            body.velocity = Vec3::new(walk.way.x, 0.0, walk.way.y) * walk.speed;
            let step = body.velocity * DT;
            body.at += step;
        }
    }
}

fn listen(
    mut log: ResMut<Log>,
    mut wallet: ResMut<Wallet>,
    mut notices: MessageReader<Notice>,
    mut pays: MessageReader<Pay>,
    mut ended: MessageReader<MissionEnded>,
    mut requests: MessageReader<SaveRequest>,
    mut water: MessageReader<Douse>,
    mut sounds: MessageReader<PlaySound>,
    mut saving: MessageWriter<Saving>,
) {
    log.sounds.extend(sounds.read().map(|s| s.name.clone()));
    log.told.extend(notices.read().map(|n| n.text.clone()));
    for pay in pays.read() {
        wallet.cash += pay.amount;
        log.paid.push(pay.amount);
    }
    // Saved after a won mission and when the player asks.
    let won = ended.read().inspect(|e| log.ended.push(e.won)).filter(|e| e.won).count();
    for _ in 0..won + requests.read().count() {
        log.saves += 1;
        saving.write(Saving);
    }
    log.water += water.read().count();
}

/// Core and the hideouts together: whoever asks gets it.
fn dens(
    mut log: ResMut<Log>,
    mut asked: MessageReader<Reserve>,
    mut placed: MessageReader<PlaceThing>,
    mut freed: MessageReader<Unreserve>,
    mut news: MessageReader<RadioNews>,
    mut truce: MessageReader<SetTruce>,
    mut alarm: MessageReader<SetAlarm>,
    mut stars: MessageReader<SetWanted>,
    mut films: MessageReader<crate::wants::Film>,
    mut arms: MessageReader<GiveWeapon>,
    mut answer: MessageWriter<Reserved>,
) {
    for r in asked.read() {
        // Nobody makes a place fresh around the player.
        let refused = if r.fresh && r.hideout == "roof" { "inside" } else { "" };
        answer.write(Reserved { by: r.by.clone(), hideout: r.hideout.clone(), refused: refused.into() });
    }
    log.orders.extend(truce.read().map(|t| format!("truce {}", t.on)));
    log.orders.extend(alarm.read().map(|a| format!("alarm {}", a.on)));
    log.orders.extend(stars.read().map(|s| format!("stars {}", s.stars)));
    log.placed.extend(placed.read().map(|p| p.key.clone()));
    log.freed += freed.read().count();
    log.news.extend(news.read().cloned());
    log.films.extend(films.read().map(|f| f.0.clone()));
    for a in arms.read() {
        log.arms.push(a.weapon.clone());
        log.rounds.push(a.rounds);
    }
}

/// Somebody who floats about at sea is fetched with a boat.
const OVERBOARD: &str = r##"{ "id": "job", "name": "The Swan", "giver": "Ada Bell", "giver_seed": 1, "about": "Fetch him.", "pays": 100,
    "start": [-60, 7],
    "people": { "pim": { "name": "Pim", "seed": 2, "at": [760, 0], "does": "adrift", "rides": "boat", "lands": [60, 7], "from": 1,
                         "calls": ["Pim: Here!", "Pim: I am letting go."] } },
    "cars": { "boat": { "name": "the boat", "model": "skerry_speedboat", "paint": "#ffffff", "at": [700, 0], "yaw": 1.5708 } },
    "goals": [ { "goal": "enter", "car": "boat", "text": "Aboard." },
               { "goal": "take", "thing": "Pim", "who": "pim", "hold": "Hold still.", "at": [760, 0], "seconds": 5, "radius": 9, "limit": 100, "text": "Fetch." },
               { "goal": "deliver", "car": "boat", "to": [690, 0], "radius": 5, "text": "Home." },
               { "goal": "talk", "with": ["pim"], "radius": 8, "lines": ["Pim: I floated."], "text": "Talk." } ] }"##;

/// Every kind of goal of a quiet job: a scene, something to take from under somebody's nose, a choice, somebody to go after.
const QUIET: &str = r##"{ "id": "job", "name": "The Job", "giver": "Ada Bell", "giver_seed": 1, "about": "A bag.", "pays": 100, "quiet": 20,
    "start": [-60, 7], "news": { "low-tide": "A bag is gone." },
    "people": { "ada": { "name": "Ada", "seed": 1, "at": [-60, 9], "does": "waits" },
                "guard": { "name": "the guard", "seed": 2, "at": [60, 7], "does": "watches", "stand_in": true },
                "clerk": { "name": "the clerk", "seed": 3, "at": [7, 60], "does": "watches", "round": [[7, 90], [7, 60]], "from": 2 } },
    "goals": [ { "goal": "talk", "with": ["ada"], "lines": ["Ada: One.", "Ada: Two.", "Ada: Three."], "text": "Listen." },
               { "goal": "take", "thing": "the bag", "at": [60, 9], "seconds": 1, "hideout": "den", "watchers": ["guard"], "text": "Take it.",
                 "gives": [["bat", 1]] },
               { "goal": "choice", "ask": "Whose is it?", "text": "Choose.",
                 "picks": [ { "text": "Hers", "tag": "hers" }, { "text": "Mine", "tag": "mine", "pays": 7 } ] },
               { "goal": "shadow", "who": "clerk", "to": [[7, 50], [7, 40]], "text": "After them." } ] }"##;

const JOB: &str = r##"{ "id": "job", "name": "The Job", "giver": "Ada Bell", "giver_seed": 1, "about": "A van and a man.", "pays": 100,
    "start": [-60, 7], "films": { "start": "one", "2": "two", "end/no": "never", "end": "three" },
    "people": { "man": { "name": "the man", "seed": 2, "at": [7, 60], "does": "guards" },
                "friend": { "name": "Bo", "seed": 3, "at": [60, 7], "does": "waits", "rides": "van" } },
    "cars": { "van": { "name": "the van", "model": "tolvan_box", "paint": "#ffffff", "at": [-40, -4], "yaw": 1.57, "locked": true } },
    "goals": [ { "goal": "enter", "car": "van", "text": "Take the van." },
               { "goal": "eliminate", "who": ["man"], "needs": ["friend"], "text": "Take the man down." },
               { "goal": "deliver", "to": [1.7, -60], "car": "van", "text": "Bring the van." } ] }"##;

/// Somebody who runs, drives off with a friend and gets out again, and who is not to be hurt.
const RUNNER: &str = r##"{ "id": "job", "name": "The Runner", "giver": "Ada Bell", "giver_seed": 1, "about": "Stay close.", "pays": 100,
    "start": [-60, 7], "unarmed": true,
    "people": { "cy": { "name": "Cy", "seed": 2, "at": [7, 60], "does": "flees", "later": [[1, "hatch"], [2, null]] },
                "di": { "name": "Di", "seed": 3, "rides": "hatch", "does": "waits" } },
    "cars": { "hatch": { "name": "the hatchback", "model": "mote_hatch", "paint": "#ffffff", "at": [4, 30], "yaw": 3.14 } },
    "goals": [ { "goal": "chase", "stay": true, "who": "cy", "to": [[7, 50], [7, 40]], "radius": 10, "text": "Run." },
               { "goal": "chase", "stay": true, "who": "cy", "to": [[1.7, -60]], "radius": 45, "needs": ["di"], "text": "Drive." },
               { "goal": "talk", "with": ["cy"], "radius": 45, "lines": ["Cy: Fine."], "text": "Listen." } ] }"##;

/// Somebody who comes along, something to look at, and a boat that lies elsewhere already.
const TOUR: &str = r##"{ "id": "job", "name": "The Tour", "giver": "Ada Bell", "giver_seed": 1, "about": "See the sea.", "pays": 100,
    "start": [-60, 7],
    "people": { "bo": { "name": "Bo", "seed": 3, "at": [-60, 9], "does": "waits" } },
    "cars": { "boat": { "name": "the boat", "model": "skerry_speedboat", "paint": "#ffffff", "at": [700, 0], "yaw": 1.57 } },
    "goals": [ { "goal": "lead", "who": ["bo"], "to": [-60, 40], "radius": 3, "text": "Come along." },
               { "goal": "look", "at": [-60, 60], "height": 2, "seconds": 1, "text": "Look." },
               { "goal": "enter", "car": "boat", "text": "Aboard." },
               { "goal": "collect", "car": "boat", "at": [[720, 0], [740, 0]], "radius": 5, "text": "Fish." } ] }"##;

/// Something to look at, a picture to take, and another look.
const PHOTO: &str = r##"{ "id": "job", "name": "The Picture", "giver": "Ada Bell", "giver_seed": 1, "about": "Look.", "pays": 100,
    "start": [-60, 7],
    "goals": [ { "goal": "look", "at": [-60, 20], "height": 2, "seconds": 1, "text": "Look." },
               { "goal": "look", "at": [-60, 20], "height": 2, "seconds": 2, "photo": true, "text": "Click." },
               { "goal": "look", "at": [-60, 20], "height": 2, "seconds": 1, "text": "Look again." },
               { "goal": "go", "to": [60, 40], "radius": 3, "text": "Go." } ] }"##;

/// Somebody who is brought along, and has something to say before the drive.
const LESSON: &str = r##"{ "id": "job", "name": "The Lesson", "giver": "Ada Bell", "giver_seed": 1, "about": "Listen.", "pays": 100,
    "start": [-60, 7],
    "people": { "bo": { "name": "Bo", "seed": 3, "at": [-60, 9], "does": "waits" } },
    "cars": { "car": { "name": "the car", "model": "linden_saloon", "paint": "#ffffff", "at": [-60, -10], "yaw": 0 } },
    "goals": [ { "goal": "lead", "who": ["bo"], "to": [-60, 40], "radius": 3, "text": "Come along." },
               { "goal": "talk", "with": ["bo"], "radius": 6, "text": "Listen.", "lines": ["Bo: One.", "Bo: Two.", "Bo: Three."] },
               { "goal": "enter", "car": "car", "text": "Get in." } ] }"##;

/// A place of the army where the player is taken for a guest, and what goes on from there on a roof.
const GUEST: &str = r##"{ "id": "job", "name": "The Guest", "giver": "Ada Bell", "giver_seed": 1, "about": "Go in.", "pays": 100, "quiet": 50,
    "start": [-60, 7], "depot": true, "next": "after",
    "goals": [ { "goal": "go", "to": [60, 7], "radius": 3, "text": "Go in." },
               { "goal": "go", "to": [60, 40], "radius": 3, "when": "seen", "text": "Run." },
               { "goal": "go", "to": [60, 60], "radius": 3, "text": "Go home." } ] }"##;
const AFTER: &str = r##"{ "id": "after", "name": "The Roof", "giver": "Ada Bell", "giver_seed": 1, "about": "Go on.", "pays": 10,
    "start": [-60, 7], "after": ["job"], "hideout": "roof", "truce": true,
    "goals": [ { "goal": "go", "to": [60, 20], "radius": 3, "guards": "alarm", "stars": 3, "text": "Up." },
               { "goal": "choice", "ask": "Which?", "text": "Choose.",
                 "picks": [ { "text": "This", "tag": "this", "news": { "low-tide": "This." } }, { "text": "That", "tag": "that" } ] },
               { "goal": "go", "to": [60, 30], "radius": 3, "when": "this & job/seen", "guards": "truce", "called_off": true, "text": "Both." },
               { "goal": "go", "to": [60, 50], "radius": 3, "when": "this & !job/seen", "text": "Neither." } ] }"##;

/// To hold out under the helicopter, and then on without it.
const FLIGHT: &str = r##"{ "id": "job", "name": "The Flight", "giver": "Ada Bell", "giver_seed": 1, "about": "Hold out.", "pays": 100,
    "start": [-60, 7],
    "goals": [ { "goal": "survive", "seconds": 10, "stars": 3, "stars_again": 3, "air": true, "text": "Hold out." },
               { "goal": "go", "to": [60, 7], "radius": 3, "called_off": true, "text": "Go home." } ] }"##;

/// A rival in a car, who is after the player from the start.
const HUNTED: &str = r##"{ "id": "job", "name": "The Tail", "giver": "Ada Bell", "giver_seed": 1, "about": "Get away.", "pays": 100,
    "start": [-60, 7],
    "people": { "tail": { "name": "the tail", "seed": 2, "drives": "coupe", "does": "hunts" } },
    "cars": { "coupe": { "name": "the tail's car", "model": "vireo_coupe", "paint": "#20242b", "at": [30, -1.7], "yaw": -1.5708 } },
    "goals": [ { "goal": "escape", "from": "tail", "to": [1.7, 100], "radius": 60, "text": "Get away." } ] }"##;

/// Somebody who drives away, and talks where they were caught.
const CAUGHT: &str = r##"{ "id": "job", "name": "The Wages", "giver": "Ada Bell", "giver_seed": 1, "about": "Stop them.", "pays": 100,
    "start": [-60, 7],
    "people": { "tail": { "name": "the driver", "seed": 2, "drives": "coupe", "does": "flees" } },
    "cars": { "coupe": { "name": "the coupe", "model": "vireo_coupe", "paint": "#20242b", "at": [30, -1.7], "yaw": -1.5708 } },
    "goals": [ { "goal": "chase", "who": "tail", "to": [[1.7, 100]], "radius": 14, "text": "After them." },
               { "goal": "talk", "with": ["tail"], "radius": 12, "lines": ["The driver: One.", "The driver: Two.", "The driver: Three."], "text": "Talk." } ] }"##;

struct Game {
    app: App,
    hero: Entity,
}
impl Game {
    fn new() -> Game {
        Self::with(JOB)
    }
    fn with(job: &str) -> Game {
        let mut app = App::new();
        app.configure_sets(Update, (Phase::Input, Phase::Think, Phase::Move, Phase::Contact, Phase::React, Phase::Show).chain());
        app.add_message::<MakePerson>().add_message::<MakeCar>().add_message::<Release>().add_message::<GetIn>().add_message::<GetOut>();
        app.add_message::<Teleport>().add_message::<Pay>().add_message::<GiveWeapon>().add_message::<Attack>().add_message::<Notice>();
        app.add_message::<Say>().add_message::<PlaySound>().add_message::<Effect>().add_message::<Crime>().add_message::<SaveRequest>();
        app.add_message::<MissionStarted>().add_message::<MissionEnded>().add_message::<Setback>().add_message::<Restored>();
        app.add_message::<Fired>()
            .add_message::<Alarm>()
            .add_message::<Crash>()
            .add_message::<Hurt>()
            .add_message::<GotIn>()
            .add_message::<Saving>();
        app.init_resource::<Clock>().init_resource::<Pressed>().init_resource::<Wanted>().init_resource::<Held>().init_resource::<Blips>();
        app.init_resource::<Prompt>().init_resource::<Menu>().init_resource::<SaveParts>().init_resource::<Log>();
        app.insert_resource(Wallet { cash: 500, ..default() });
        // Nobody looks, so whoever has to go can go.
        app.insert_resource(View { eye: Vec3::new(0.0, 900.0, 0.0), forward: Vec3::Y });
        let city = oc_city::export::City { tiles: Vec::new(), parking: Vec::new(), spawn: [0.0; 3], spawn_yaw: 0.0 };
        app.insert_resource(Town { city: Arc::new(city), solids: default(), folder: "nowhere".into() });
        app.add_plugins(MissionsPlugin);
        let mission = Mission::parse(job).unwrap();
        let depot = Depot {
            service: Service::Fire,
            name: "Fire run".into(),
            model: "tolvan_box".into(),
            paint: "#9e2931".into(),
            at: "none".into(),
            larkhaven: None,
        };
        let cab = CabFirm {
            name: "Cabs".into(),
            model: "linden_saloon".into(),
            paint: "#d6a92c".into(),
            stops: vec![("Hospital".into(), "hospital-1".into())],
            across: vec![("Over there".into(), [2000.0, 0.0])],
        };
        let jobs = Jobs { depots: vec![depot], races: Vec::new(), cab, larkhaven_hospital: None };
        app.insert_resource(Desk { map: small(), missions: BTreeMap::from([("job".into(), mission)]), jobs, ..default() });
        app.add_systems(Update, clock.in_set(Phase::Input));
        app.add_systems(Update, (make, seats, motion).chain().in_set(Phase::Move));
        app.add_systems(Update, (listen, dens).in_set(Phase::React));
        let body = Body { at: Vec3::new(-60.0, 0.0, 30.0), half: Vec3::new(0.35, 0.9, 0.35), ..default() };
        let health = Health { now: 100.0, full: 100.0, armour: 0.0 };
        let hero =
            app.world_mut().spawn((Player, Person { role: Role::Player, seed: 0 }, body, Walk::default(), Act::default(), health)).id();
        let mut game = Game { app, hero };
        game.wait(0.2);
        game
    }

    fn wait(&mut self, seconds: f32) {
        for _ in 0..(seconds / DT).ceil() as usize {
            self.app.update();
            self.pressed().just.clear();
        }
    }
    /// Until something is so; false when it takes too long.
    fn until(&mut self, seconds: f32, mut so: impl FnMut(&mut Game) -> bool) -> bool {
        (0..(seconds / DT) as usize).any(|_| {
            self.wait(DT);
            so(self)
        })
    }
    fn pressed(&mut self) -> Mut<'_, Pressed> {
        self.app.world_mut().resource_mut::<Pressed>()
    }
    fn press(&mut self, actions: &[Action]) {
        for action in actions {
            self.pressed().just.push(*action);
            self.wait(DT);
        }
    }
    fn send<M: Message>(&mut self, message: M) {
        self.app.world_mut().write_message(message);
    }
    fn put(&mut self, who: Entity, x: f32, z: f32) {
        self.app.world_mut().get_mut::<Body>(who).unwrap().at = Vec3::new(x, 0.0, z);
    }
    fn res<R: Resource>(&self) -> &R {
        self.app.world().resource::<R>()
    }
    fn at(&self, who: Entity) -> Vec2 {
        flat(self.app.world().get::<Body>(who).unwrap().at)
    }
    fn told(&self, what: &str) -> bool {
        self.res::<Log>().told.iter().any(|t| t.contains(what))
    }
    fn extra(&self, id: &str) -> Entity {
        self.res::<Desk>().troupe.list.iter().find(|e| e.id == id).unwrap_or_else(|| panic!("no {id}")).entity
    }
    /// How many people and cars in the city are ours.
    fn ours(&mut self) -> usize {
        let world = self.app.world_mut();
        world.query::<&Owner>().iter(world).filter(|o| o.0 == MISSIONS).count()
    }

    fn vans(&mut self) -> Vec<Entity> {
        let world = self.app.world_mut();
        let mut all = world.query::<(Entity, &Vehicle)>();
        all.iter(world).filter(|(_, v)| v.model == "tolvan_box").map(|(e, _)| e).collect()
    }

    /// The lights of the junction, the same for all four arms.
    fn lamps(&mut self, green: bool) {
        let line = |way: Vec2| StopLine { at: way * 8.0 + crate::map::left(way) * 1.675, way: -way, green, left: green };
        self.app.insert_resource(StopLines([Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y].map(line).to_vec()));
    }

    /// Into the ring, and the van and both people are there.
    fn start(&mut self) {
        let hero = self.hero;
        self.put(hero, -60.0, 7.0);
        self.wait(0.1);
        assert_eq!(self.res::<Prompt>().text, "E  START THE JOB");
        self.press(&[Action::Interact]);
        self.wait(0.3);
        assert_eq!((self.ours(), self.res::<Goal>().text.as_str()), (3, "Take the van."));
    }
    fn start_guest(&mut self) {
        self.put(self.hero, -60.0, 7.0);
        self.wait(0.1);
        self.press(&[Action::Interact]);
        self.wait(0.3);
    }
    fn steal(&mut self) {
        let (who, car) = (self.hero, self.extra("van"));
        self.send(GetIn { who, car, seat: 0, force: false });
        self.wait(CLIMB as f32 + 0.6);
        assert_eq!(self.res::<Goal>().text, "Take the man down.");
        assert_eq!(self.app.world().get::<Owner>(car), Some(&Owner(MISSIONS)), "asked back from core");
    }
    /// To the hospital or the station and out of there, and the last goal again.
    fn lose_and_try_again(&mut self, arrested: bool) {
        let who = self.hero;
        self.send(Setback { arrested });
        self.wait(0.2);
        self.send(GetOut { who, dive: false });
        self.wait(0.1);
        self.put(who, 100.0, -7.0);
        self.wait(2.0);
        self.press(&[Action::Interact]);
        self.wait(2.5);
    }
}

/// With a friend in the city, what the mission lets go of far from the host may be in the friend's sight: it stays, as part of the city.
#[test]
fn nothing_of_a_mission_vanishes_beside_a_friend() {
    let mut game = Game::new();
    game.start();
    let cast: Vec<Entity> = game.res::<Desk>().troupe.list.iter().map(|e| e.entity).collect();
    let here = game.app.world().get::<Body>(cast[0]).unwrap().at;
    game.app.insert_resource(Turf { me: Vec3::new(1000.0, 0.0, 0.0), others: vec![(here, 0.0)] });
    let hero = game.hero;
    game.send(Setback { arrested: false });
    game.put(hero, 1000.0, 0.0);
    game.wait(3.0);
    assert!(game.res::<Desk>().troupe.list.is_empty(), "let go");
    for entity in cast {
        let owner = game.app.world().get::<Owner>(entity).map(|o| o.0);
        assert!(owner.is_some_and(|o| o != MISSIONS), "{entity}: {owner:?}");
        assert!(owner != Some("people") || game.app.world().get::<Strays>(entity).is_some(), "{entity}: taken in by the crowd");
    }
}

/// A second try clears the street at once, but not what a friend may be looking at.
#[test]
fn a_second_try_leaves_a_friend_what_they_are_looking_at() {
    use bevy::ecs::system::RunSystemOnce;
    for friend in [false, true] {
        let mut game = Game::new();
        game.start();
        let cast: Vec<Entity> = game.res::<Desk>().troupe.list.iter().map(|e| e.entity).collect();
        let here = game.app.world().get::<Body>(cast[0]).unwrap().at;
        let others = if friend { vec![(here, 0.0)] } else { Vec::new() };
        game.app.insert_resource(Turf { me: Vec3::new(1000.0, 0.0, 0.0), others });
        let clear = |mut desk: ResMut<Desk>, mut st: Stage| desk.troupe.clear(Some(cast::Job::Story), &mut st);
        game.app.world_mut().run_system_once(clear).unwrap();
        game.app.world_mut().flush();
        game.wait(0.1);
        for entity in cast {
            let owner = game.app.world().get::<Owner>(entity).map(|o| o.0);
            assert_eq!(owner.is_some_and(|o| o != MISSIONS), friend, "{entity}: {owner:?}");
        }
    }
}

/// A car with somebody at the wheel joins the traffic, and whoever sits in it stays there.
#[test]
fn a_driven_car_of_a_mission_joins_the_traffic_beside_a_friend() {
    let mut game = Game::with(CAUGHT);
    game.start_guest();
    let coupe = game.extra("coupe");
    let start = game.at(coupe);
    assert!(game.until(30.0, |g| g.at(coupe).distance(start) > 25.0), "they do not drive off");
    let at = game.app.world().get::<Body>(coupe).unwrap().at;
    let seats = game.app.world().get::<Vehicle>(coupe).unwrap().seats;
    let driver = seats[0].expect("somebody drives");
    game.app.insert_resource(Turf { me: Vec3::new(1000.0, 0.0, 0.0), others: vec![(at, 0.0)] });
    let hero = game.hero;
    game.send(Setback { arrested: false });
    game.put(hero, 1000.0, 0.0);
    game.wait(3.0);
    for entity in [coupe, driver] {
        assert_eq!(game.app.world().get::<Owner>(entity), Some(&Owner("traffic")), "{entity}");
    }
    assert_eq!(game.app.world().get::<Vehicle>(coupe).unwrap().keeper, Keeper::Civilian);
}

/// In a doorway the post hides where the player went on to: who follows stood there for ever.
#[test]
fn who_follows_gets_round_a_doorpost() {
    let trail = [Vec2::ZERO, Vec2::new(1.5, 0.0), Vec2::new(1.5, 1.5), Vec2::new(0.0, 1.5)];
    let onward = |x: f32, seen: usize| story::onward(&trail, Vec2::new(x, 0.0), |p| trail[..seen].contains(&p));
    assert_eq!(onward(0.1, 2), Some(trail[1]));
    assert_eq!(onward(0.8, 2), Some(trail[2]), "there, and on to the one behind the post");
    assert_eq!(onward(1.5, 3), Some(trail[2]), "to the newest in sight");
    assert_eq!(onward(1.5, 0), None);
    // Arrived at the one in sight and at the one behind the post: on to the next, or they stand there for good.
    let line = [0.0, 1.5, 3.0].map(|x| Vec2::new(x, 0.0));
    assert_eq!(story::onward(&line, Vec2::new(0.75, 0.0), |p| p == line[0]), Some(line[2]));
    let last = trail[3];
    assert_eq!(story::onward(&trail, last, |_| true), Some(last));
}

/// The eye gets past the post in a straight line, and a body does not: Lem stood against it until the mission was lost.
#[test]
fn a_body_goes_round_a_doorpost_that_only_a_look_gets_by() {
    use bevy::ecs::system::RunSystemOnce;
    let mut game = Game::new();
    game.start();
    let post = |x: f32| Obb::new(Vec3::new(40.0 + x, 1.5, 30.0), Vec3::new(4.0, 3.0, 0.2), 0.0, 0.0, Kind::Solid);
    // A door of 1.4 metres between 40 and 41.4.
    game.app.world_mut().resource_mut::<Town>().solids = Arc::new(World::from_boxes(vec![post(-2.0), post(3.4)]));
    let (from, to) = (Vec2::new(40.2, 29.4), Vec2::new(40.2, 30.9));
    let look = move |st: Stage, desk: Res<Desk>| {
        assert!(st.clear(from, to) && !st.no_step(from, to));
        let way = desk.troupe.get(cast::Job::Story, "man").unwrap().way(&st, &desk.map, from, to);
        let legs: Vec<Vec2> = [from].into_iter().chain(way.iter().copied()).collect();
        assert!(way.len() > 1 && legs.windows(2).all(|l| st.no_step(l[0], l[1])), "{way:?}");
        // In the middle of the door it is free.
        let (a, b) = (Vec2::new(40.7, 29.4), Vec2::new(40.7, 30.9));
        assert_eq!(desk.troupe.get(cast::Job::Story, "man").unwrap().way(&st, &desk.map, a, b), [b]);
    };
    game.app.world_mut().run_system_once(look).unwrap();
}

#[test]
fn a_won_mission_pays_saves_and_leaves_nobody() {
    let mut game = Game::new();
    game.start();
    game.steal();
    let (man, van) = (game.extra("man"), game.extra("van"));
    game.app.world_mut().entity_mut(man).insert(Dead { since: 0.0, by: None });
    game.wait(0.3);
    assert_eq!(game.res::<Goal>().text, "Bring the van.");
    game.put(van, 1.7, -60.0);
    game.wait(0.5);
    assert_eq!((game.res::<Log>().ended.as_slice(), game.res::<Log>().paid.as_slice()), (&[true][..], &[100][..]));
    assert_eq!(game.res::<SaveParts>().0[MISSIONS], serde_json::json!({ "job": 1 }), "finished missions and nothing else");
    assert_eq!(game.res::<Log>().films, ["one", "two", "three"], "a sequence for each moment that has one");
    game.wait(3.0);
    assert_eq!(game.ours(), 0);
    assert_eq!(game.app.world().get::<Owner>(van), Some(&Owner("core")), "the player keeps the van they sit in");
    assert!(game.res::<Desk>().story.is_none() && game.res::<Goal>().text.is_empty());
    assert!(!game.res::<Blips>().0.contains_key("missions/job"), "it is not offered again");
}

#[test]
fn every_other_end_leaves_nobody_either() {
    type End = (&'static str, fn(&mut Game), &'static [bool]);
    let ends: [End; 6] = [
        ("hospital", |g| g.send(Setback { arrested: false }), &[false]),
        ("arrested", |g| g.send(Setback { arrested: true }), &[false]),
        (
            "dead",
            |g| {
                let hero = g.hero;
                g.app.world_mut().entity_mut(hero).insert(Dead { since: 0.0, by: None });
            },
            &[false],
        ),
        (
            "van wrecked",
            |g| {
                let van = g.extra("van");
                g.app.world_mut().get_mut::<Vehicle>(van).unwrap().shape = 0.0;
            },
            &[false],
        ),
        ("abandoned", |g| g.press(&[Action::Phone, Action::Accept, Action::Accept]), &[false]),
        (
            "loaded",
            |g| {
                g.app.world_mut().resource_mut::<SaveParts>().0.insert(MISSIONS.into(), serde_json::json!({ "job": 2, "gone": 1 }));
                g.send(Restored);
            },
            &[false],
        ),
    ];
    for (name, end, ended) in ends {
        let mut game = Game::new();
        game.start();
        game.steal();
        end(&mut game);
        game.wait(0.3);
        assert_eq!(game.res::<Log>().ended, ended, "{name}");
        // Core puts the player somewhere else, or they walk away.
        let who = game.hero;
        game.send(GetOut { who, dive: false });
        game.wait(0.1);
        game.put(who, -60.0, -90.0);
        game.wait(3.0);
        assert_eq!((game.ours(), game.res::<Desk>().troupe.list.len()), (0, 0), "{name}");
        assert!(game.res::<Log>().paid.is_empty(), "{name}");
        game.wait(95.0);
        assert!(game.res::<Desk>().story.is_none() && game.res::<Goal>().text.is_empty(), "{name}: over for good");
        let done = if name == "loaded" { BTreeMap::from([("job".to_string(), 2)]) } else { BTreeMap::new() };
        assert_eq!(game.res::<Desk>().done, done, "{name}");
    }
}

#[test]
fn the_air_unit_is_called_to_the_player_until_the_step_ends_however_it_does() {
    let calls = |g: &Game| g.res::<AirUnit>().0;
    let begin = || {
        let mut game = Game::with(FLIGHT);
        assert_eq!(calls(&game), None);
        game.start_guest();
        assert_eq!(game.res::<Goal>().text, "Hold out.");
        assert_eq!(calls(&game).map(|c| c.at), Some(Vec2::new(-60.0, 7.0)));
        game
    };
    let mut game = begin();
    game.put(game.hero, -30.0, 9.0);
    game.wait(DT);
    assert_eq!(calls(&game).map(|c| c.at), Some(Vec2::new(-30.0, 9.0)), "after the player");
    assert!(game.until(12.0, |g| g.res::<Goal>().text == "Go home."));
    assert_eq!((calls(&game), game.res::<Log>().orders.last().map(String::as_str)), (None, Some("stars 0")), "won");

    let ends: [(&str, fn(&mut Game)); 4] = [
        ("hospital", |g| g.send(Setback { arrested: false })),
        ("arrested", |g| g.send(Setback { arrested: true })),
        ("abandoned", |g| g.press(&[Action::Phone, Action::Accept, Action::Accept])),
        ("loaded", |g| g.send(Restored)),
    ];
    for (name, end) in ends {
        let mut game = begin();
        end(&mut game);
        game.wait(0.3);
        assert_eq!((calls(&game), game.res::<Log>().ended.as_slice()), (None, &[false][..]), "{name}");
    }
}

#[test]
fn a_survival_goal_ends_at_the_arrest_before_the_trip_to_the_station() {
    let mut game = Game::with(FLIGHT);
    game.start_guest();
    game.wait(9.0);
    assert_eq!(game.res::<Goal>().text, "Hold out.");
    game.app.world_mut().entity_mut(game.hero).insert(Act::Cuffed);
    game.wait(2.0);
    assert_eq!(game.res::<Log>().ended, [false]);
    assert!(game.told(crate::run::ARRESTED));
    assert!(!game.res::<Prompt>().text.contains("TRY"));

    game.app.world_mut().entity_mut(game.hero).insert(Act::Move);
    game.send(Setback { arrested: true });
    game.wait(0.2);
    assert_eq!(game.res::<Log>().ended, [false], "the station does not end the same mission a second time");
    assert_eq!(game.res::<Prompt>().text, "E  TRY THE FLIGHT AGAIN");
}

/// The armoured truck of the bank job burned out four seconds after the player was back in it.
#[test]
fn a_tough_car_is_saved_as_often_as_it_says() {
    let mut game = Game::with(&JOB.replace(r#""locked": true"#, r#""locked": true, "tough": 1"#));
    game.start();
    game.steal();
    let van = game.extra("van");
    let worn = |g: &mut Game| {
        g.app.world_mut().get_mut::<Vehicle>(van).unwrap().shape = 0.0;
        g.wait(0.3);
        g.app.world().get::<Vehicle>(van).unwrap().shape
    };
    assert!(worn(&mut game) > 0.5 && game.res::<Log>().ended.is_empty(), "saved once");
    assert!(worn(&mut game) == 0.0 && game.res::<Log>().ended == [false], "and no more");
}

#[test]
fn a_second_try_brings_the_cast_and_the_wheel_back() {
    let mut game = Game::new();
    game.start();
    game.steal();
    game.send(Setback { arrested: true });
    game.wait(0.2);
    let who = game.hero;
    game.send(GetOut { who, dive: false });
    game.wait(0.1);
    game.put(who, 100.0, -7.0);
    game.wait(2.0);
    assert_eq!(game.ours(), 0);
    assert!(game.res::<Prompt>().text.contains("TRY THE JOB AGAIN"), "{}", game.res::<Prompt>().text);
    game.press(&[Action::Interact]);
    game.wait(2.5);
    assert_eq!((game.ours(), game.res::<Goal>().text.as_str()), (3, "Take the man down."), "the goal that was lost, not the first");
    let van = game.extra("van");
    assert_eq!(game.app.world().get::<Seated>(who).map(|s| (s.car, s.seat)), Some((van, 0)));
}

/// The one the player came in stood there beside the new one. It stays only if there is something in it to lose.
#[test]
fn a_second_try_takes_the_old_car_away() {
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Old {
        Empty,
        Own,
        Taken,
        Laden,
    }
    for old in [Old::Empty, Old::Own, Old::Taken, Old::Laden] {
        let mut game = Game::new();
        game.start();
        game.steal();
        let was = game.extra("van");
        let world = game.app.world_mut();
        match old {
            Old::Empty => {}
            Old::Own => world.get_mut::<Vehicle>(was).unwrap().keeper = Keeper::Player,
            Old::Taken => {
                let person = Person { role: Role::Civilian, seed: 0 };
                let stranger = world.spawn((person, Body::default(), Walk::default(), Owner("traffic"))).id();
                world.get_mut::<Vehicle>(was).unwrap().seats[3] = Some(stranger);
            }
            Old::Laden => world.resource_mut::<Laden>().0.push(was),
        }
        game.lose_and_try_again(true);
        let (who, van, vans) = (game.hero, game.extra("van"), game.vans());
        assert_eq!(game.res::<Goal>().text, "Take the man down.", "{old:?}");
        assert_eq!(game.app.world().get::<Seated>(who).map(|s| s.car), Some(van), "{old:?}");
        let (stays, more) = (vans.contains(&was), vans.len() - 1);
        assert_eq!((stays, more), (old != Old::Empty, usize::from(matches!(old, Old::Own | Old::Taken))), "{old:?}");
        assert_eq!(van == was, old == Old::Laden, "{old:?}: the box comes along");
    }
}

/// Whoever still sits in the van when they try again is set back in it, not in a second one, and it is as good as that would be.
#[test]
fn a_second_try_uses_the_car_the_player_sits_in() {
    for shape in [0.4, 0.0] {
        let mut game = Game::new();
        game.start();
        game.steal();
        let (who, was) = (game.hero, game.extra("van"));
        let from = game.at(was);
        game.send(Setback { arrested: false });
        game.wait(0.2);
        game.app.world_mut().get_mut::<Vehicle>(was).unwrap().shape = shape;
        game.put(was, 100.0, -7.0);
        game.wait(2.0);
        game.press(&[Action::Interact]);
        game.wait(2.5);
        let van = game.extra("van");
        assert_eq!((game.vans(), van == was), (vec![van], shape > 0.0), "one van, and no wreck");
        assert_eq!(game.app.world().get::<Seated>(who).map(|s| (s.car, s.seat)), Some((van, 0)));
        assert_eq!(game.app.world().get::<Vehicle>(van).unwrap().shape, 1.0);
        assert!(game.at(van).distance(from) < 3.0, "at {}", game.at(van));
        assert_eq!((game.ours(), game.res::<Goal>().text.as_str()), (3, "Take the man down."));
    }
}

/// No goal speaks of the van after the first one, and it is still what the player came in.
#[test]
fn a_second_try_brings_back_a_car_that_no_goal_names_any_more() {
    let job = JOB
        .replace(r#", "needs": ["friend"]"#, "")
        .replace(r#""goal": "deliver", "to": [1.7, -60], "car": "van""#, r#""goal": "go", "to": [1.7, -60]"#);
    let mut game = Game::with(&job);
    game.start_guest();
    let (who, car) = (game.hero, game.extra("van"));
    game.send(GetIn { who, car, seat: 0, force: false });
    game.wait(CLIMB as f32 + 0.6);
    game.lose_and_try_again(true);
    assert_eq!(game.res::<Goal>().text, "Take the man down.");
    let van = game.res::<Desk>().troupe.get(cast::Job::Story, "van").map(|e| e.entity);
    let seat = game.app.world().get::<Seated>(who).map(|s| (s.car, s.seat));
    assert!(van.is_some() && seat == van.map(|v| (v, 0)), "the van {van:?}, the player in {seat:?}");
}

/// They gave up far from where they set out, and the player is put back beside them, not beside an empty street.
#[test]
fn whoever_was_caught_is_still_there_on_a_second_try() {
    let mut game = Game::with(CAUGHT);
    game.start_guest();
    let coupe = game.extra("coupe");
    let start = game.at(coupe);
    assert!(game.until(30.0, |g| g.at(coupe).distance(start) > 25.0), "they do not drive off");
    let at = game.at(coupe);
    game.put(game.hero, at.x, at.y + 5.0);
    assert!(game.until(5.0, |g| g.res::<Goal>().text == "Talk."));
    let caught = game.at(coupe);
    game.lose_and_try_again(true);
    let again = game.at(game.extra("coupe"));
    assert!(again.distance(caught) < 8.0 && again.distance(start) > 15.0, "caught at {caught}, back at {again}");
}

/// The weapon for the fight came with the goal before it. Only the police take it away: whoever was in hospital still has it.
#[test]
fn a_second_try_after_an_arrest_brings_the_weapon_for_the_fight() {
    for (arrested, times) in [(true, 2), (false, 1)] {
        let mut game = Game::with(&JOB.replace(r#""text": "Take the van.""#, r#""text": "Take the van.", "gives": [["bat", 1]]"#));
        game.start();
        game.steal();
        assert_eq!(game.res::<Log>().arms, ["bat"]);
        game.lose_and_try_again(arrested);
        assert_eq!(game.res::<Goal>().text, "Take the man down.");
        assert_eq!(game.res::<Log>().arms, vec!["bat"; times], "arrested: {arrested}");
    }
}

/// Whoever tried often enough went into the fight with every pocket full of rounds.
#[test]
fn a_second_try_only_fills_up_the_rounds() {
    let mut game = Game::with(&JOB.replace(r#""needs": ["friend"]"#, r#""needs": ["friend"], "gives": [["pistol", 36]]"#));
    game.start();
    game.app.insert_resource(Armed(vec![("pistol".into(), 5)]));
    game.steal();
    assert_eq!(game.res::<Log>().rounds, [36], "the first time on top of what the player has");
    for (has, given) in [(Some(10), vec![36, 26]), (Some(41), vec![36, 26]), (None, vec![36, 26, 36])] {
        game.app.insert_resource(Armed(has.map(|n| ("pistol".into(), n)).into_iter().collect()));
        game.lose_and_try_again(false);
        assert_eq!(game.res::<Goal>().text, "Take the man down.");
        assert_eq!(game.res::<Log>().rounds, given, "with {has:?}");
    }
}

/// Two goals handed out rounds for the same gun before the police took it, and some more was found since.
#[test]
fn what_an_arrest_took_is_filled_up_together() {
    let gives = |rounds: u32| ("rifle".to_string(), rounds);
    assert_eq!(story::lacks(vec![gives(90), gives(30)], &[]), [gives(120)]);
    assert_eq!(story::lacks(vec![gives(90), gives(30)], &[gives(50)]), [gives(70)]);
    assert!(story::lacks(vec![gives(90), gives(30)], &[gives(200)]).is_empty());
}

#[test]
fn the_player_may_get_out_of_the_van_and_in_again() {
    let mut game = Game::new();
    game.start();
    game.steal();
    let (who, car) = (game.hero, game.extra("van"));
    for _ in 0..2 {
        game.wait(2.0);
        game.send(GetOut { who, dive: false });
        game.wait(2.0);
        game.send(GetIn { who, car, seat: 0, force: false });
        game.wait(CLIMB as f32 + 0.6);
        assert_eq!(game.app.world().get::<Seated>(who).map(|s| s.car), Some(car));
        assert_eq!(game.app.world().get::<Owner>(car), Some(&Owner(MISSIONS)), "asked back from core once more");
    }
    // Longer than a car may be missing.
    game.wait(8.0);
    assert!(game.res::<Log>().ended.is_empty(), "{:?}", game.res::<Log>().told);
    assert_eq!((game.extra("van"), game.res::<Goal>().text.as_str()), (car, "Take the man down."));
}

#[test]
fn the_phone_takes_a_job_and_goes_away_when_hit() {
    let mut game = Game::new();
    game.press(&[Action::Phone]);
    let menu = game.res::<Menu>();
    assert_eq!((menu.owner.as_str(), menu.title.as_str(), menu.rows[0].text.as_str()), (PHONE, "Phone", "Contacts"));
    assert_eq!(game.res::<Pressed>().focus, Focus::Menu);
    // Contacts, Ada Bell, Take the job.
    game.press(&[Action::Accept, Action::Accept, Action::Accept]);
    assert_eq!((game.res::<Menu>().owner.as_str(), game.res::<Pressed>().focus), ("", Focus::Game));
    game.wait(0.1);
    assert_eq!(game.res::<Goal>().text, "Meet Ada in Ledger Heights");
    assert!(game.res::<Blips>().0["missions/job"].far);

    game.press(&[Action::Phone]);
    let hero = game.hero;
    game.app.world_mut().get_mut::<Health>(hero).unwrap().now = 80.0;
    game.wait(0.1);
    assert_eq!((game.res::<Menu>().owner.as_str(), game.res::<Pressed>().focus), ("", Focus::Game));
    // Somebody else's menu is left alone.
    game.app.world_mut().resource_mut::<Menu>().owner = "shop".into();
    game.press(&[Action::Phone]);
    assert_eq!(game.res::<Menu>().owner, "shop");
}

/// What other systems show: the goal of their work, and a hint nobody cares about much.
#[derive(Resource, Default)]
struct Others {
    work: bool,
    bench: bool,
}
fn others(on: Res<Others>, mut goal: ResMut<Goal>, mut prompt: ResMut<Prompt>) {
    if on.work && goal.text.is_empty() {
        goal.text = "FIND THE EGGS".into();
    }
    if on.bench {
        prompt.offer(0, "E  SIT DOWN");
    }
}
fn with_others() -> Game {
    let mut game = Game::new();
    game.app.init_resource::<Others>().add_systems(Update, others.in_set(Phase::Move));
    game
}
const CALLS: &str = "Ada Bell calls · T  PHONE";

#[test]
fn a_call_waits_until_the_player_is_free() {
    type Set = fn(&mut bevy::prelude::World, bool);
    let taken: [(&str, Set); 5] = [
        ("under water", |w, on| w.resource_mut::<Occupied>().dives = on),
        ("in a race", |w, on| w.resource_mut::<Occupied>().works = on),
        ("in a film", |w, on| w.insert_resource(Filming { on, live: false })),
        ("wanted", |w, on| w.resource_mut::<Wanted>().stars = u8::from(on)),
        ("at work for somebody else", |w, on| w.resource_mut::<Others>().work = on),
    ];
    for (why, set) in taken {
        let mut game = with_others();
        assert!(game.until(30.0, |g| g.res::<Prompt>().text == CALLS), "{why}: {}", game.res::<Prompt>().text);
        assert_eq!(game.res::<Calling>().0.as_deref(), Some("Ada Bell"));
        set(game.app.world_mut(), true);
        // The goal of others is seen a frame later, and the phone looks twice a second.
        game.wait(0.7);
        assert!(game.res::<Prompt>().text.is_empty() && game.res::<Desk>().phone.call.is_none(), "{why}");
        assert_eq!(game.res::<Calling>().0, None);
        assert!(!game.until(30.0, |g| g.res::<Desk>().phone.call.is_some()), "{why}: nobody rings");
        set(game.app.world_mut(), false);
        assert!(game.until(6.0, |g| g.res::<Prompt>().text == CALLS), "{why}: free again");
        assert!(!game.told("Missed call"), "{why}");
    }
}

#[test]
fn a_call_covers_no_hint_and_fades_into_a_message() {
    let mut game = with_others();
    let bench = |g: &mut Game, on| g.app.world_mut().resource_mut::<Others>().bench = on;
    bench(&mut game, true);
    assert!(!game.until(40.0, |g| g.res::<Desk>().phone.call.is_some()));
    bench(&mut game, false);
    assert!(!game.until(3.0, |g| g.res::<Desk>().phone.call.is_some()), "a few seconds after the hint");
    assert!(game.until(4.0, |g| g.res::<Prompt>().text == CALLS));
    bench(&mut game, true);
    game.wait(0.1);
    assert_eq!(game.res::<Prompt>().text, "E  SIT DOWN");
    bench(&mut game, false);
    game.wait(0.1);
    assert_eq!(game.res::<Prompt>().text, CALLS);

    assert!(game.until(11.0, |g| g.told("Missed call from Ada Bell")));
    assert!(game.res::<Prompt>().text.is_empty());
    // Messages, and back to Ada.
    game.press(&[Action::Phone, Action::Down, Action::Down, Action::Accept, Action::Accept]);
    assert_eq!(game.res::<Menu>().title, "Ada - The Job");
    game.press(&[Action::Accept]);
    assert_eq!(game.res::<Desk>().tracked.as_deref(), Some("job"));
}

#[test]
fn clicking_a_phone_row_opens_that_page() {
    let mut game = Game::new();
    game.press(&[Action::Phone]);
    let row = game.res::<Menu>().rows.iter().position(|row| row.text == "Messages").unwrap();
    assert_ne!(row, game.res::<Menu>().chosen);
    game.app.world_mut().resource_mut::<Menu>().chosen = row;
    game.press(&[Action::Accept]);
    assert_eq!(game.res::<Menu>().title, "Messages");
}

#[test]
fn a_cab_comes_drives_and_is_paid() {
    let mut game = Game::new();
    let hero = game.hero;
    game.put(hero, -60.0, -7.0);
    game.press(&[Action::Phone, Action::Down, Action::Down, Action::Down, Action::Accept, Action::Accept]);
    assert!(game.told("a cab is on its way"), "{:?}", game.res::<Log>().told);
    assert!(game.until(90.0, |g| g.told("Your cab is here")), "it stands at {}", game.at(game.extra("cab")));
    let cab = game.at(game.extra("cab"));
    assert!(cab.distance(Vec2::new(-60.0, -7.0)) < 15.0, "{cab}");
    game.put(hero, cab.x, cab.y - 2.0);
    game.wait(0.1);
    assert!(game.res::<Prompt>().text.starts_with("E  RIDE TO HOSPITAL"), "{}", game.res::<Prompt>().text);
    game.press(&[Action::Interact]);
    assert!(game.until(90.0, |g| g.told("Hospital - $")), "at {}", game.at(hero));
    assert!(game.until(2.0, |g| g.app.world().get::<Seated>(g.hero).is_none()));
    assert!(game.at(hero).distance(Vec2::new(7.0, 90.0)) < 20.0, "{}", game.at(hero));
    let paid = game.res::<Log>().paid.clone();
    assert!(paid.len() == 1 && paid[0] < -8, "{paid:?}");
    game.put(hero, 7.0, -100.0);
    game.wait(5.0);
    assert_eq!(game.ours(), 0);
}

/// The player sits in it already, and it stays until whoever goes with them does too.
#[test]
fn a_cab_waits_for_a_friend() {
    let mut game = Game::new();
    let hero = game.hero;
    game.put(hero, -60.0, -7.0);
    game.press(&[Action::Phone, Action::Down, Action::Down, Action::Down, Action::Accept, Action::Accept]);
    assert!(game.until(90.0, |g| g.told("Your cab is here")));
    let car = game.extra("cab");
    let cab = game.at(car);
    let near = Body { at: Vec3::new(cab.x + 4.0, 0.0, cab.y - 4.0), ..default() };
    let friend = game.app.world_mut().spawn((near, Person { role: Role::Story, seed: 3 })).id();
    game.app.insert_resource(Along(Some(friend)));
    game.put(hero, cab.x, cab.y - 2.0);
    game.wait(0.1);
    game.press(&[Action::Interact]);
    game.wait(8.0);
    assert!(game.app.world().get::<Seated>(hero).is_some() && game.at(car).distance(cab) < 0.5, "it left without them");
    game.app.world_mut().entity_mut(friend).insert(Seated { car, seat: 1 });
    assert!(game.until(90.0, |g| g.told("Hospital - $")), "at {}", game.at(hero));
}

/// It used to creep along the whole row and stop behind each of them.
#[test]
fn a_cab_drives_past_the_parked_cars_and_stops_beside_them() {
    let mut game = Game::new();
    game.put(game.hero, -60.0, -7.0);
    // The lane out to the west goes along z = -1.675.
    for n in 0..11 {
        let (at, half) = (Vec3::new(-14.0 - 7.0 * n as f32, 0.0, -4.6), Vec3::new(0.9, 0.7, 2.2));
        let body = Body { at, yaw: -std::f32::consts::FRAC_PI_2, half, ..default() };
        game.app.world_mut().spawn((body, Vehicle { shape: 1.0, ..default() }));
    }
    game.press(&[Action::Phone, Action::Down, Action::Down, Action::Down, Action::Accept, Action::Accept]);
    let came = game.until(40.0, |g| g.told("Your cab is here"));
    let cab = game.at(game.extra("cab"));
    assert!(came && (cab.x + 60.0).abs() < 8.0 && (cab.y + 1.675).abs() < 1.2, "{came}, it stands at {cab}");
}

#[test]
fn a_cab_waits_at_a_red_light() {
    let mut game = Game::new();
    game.put(game.hero, -60.0, -7.0);
    game.lamps(false);
    game.press(&[Action::Phone, Action::Down, Action::Down, Action::Down, Action::Accept, Action::Accept]);
    assert!(!game.until(60.0, |g| g.told("Your cab is here")), "over the red light");
    let cab = game.at(game.extra("cab"));
    let off = cab.abs().max_element();
    assert!((10.2..14.0).contains(&off), "with its nose at the line, not at {cab}");
    game.lamps(true);
    assert!(game.until(30.0, |g| g.told("Your cab is here")), "it stands at {}", game.at(game.extra("cab")));
}

#[test]
fn a_cab_goes_to_the_mark_on_the_map() {
    let mut game = Game::new();
    let hero = game.hero;
    game.put(hero, -60.0, -7.0);
    game.app.insert_resource(MapMark(Some(Vec2::new(16.0, 80.0))));
    game.press(&[Action::Phone, Action::Down, Action::Down, Action::Down, Action::Accept]);
    let rows: Vec<String> = game.res::<Menu>().rows.iter().map(|r| r.text.clone()).collect();
    assert_eq!(rows, [town::MARK, "Hospital"]);
    game.press(&[Action::Accept]);
    assert!(game.told("a cab is on its way"), "{:?}", game.res::<Log>().told);
    assert!(game.until(90.0, |g| g.told("Your cab is here")));
    let cab = game.at(game.extra("cab"));
    game.put(hero, cab.x, cab.y - 2.0);
    game.wait(0.1);
    game.press(&[Action::Interact]);
    assert!(game.until(90.0, |g| g.told("Your map mark - $")), "at {}", game.at(hero));
    assert!(game.at(hero).distance(Vec2::new(7.0, 80.0)) < 20.0, "{}", game.at(hero));
}

#[test]
fn a_cab_sent_away_on_the_road_is_paid_for_half() {
    let mut game = Game::new();
    let hero = game.hero;
    game.put(hero, -60.0, -7.0);
    game.press(&[Action::Phone, Action::Down, Action::Down, Action::Down, Action::Accept, Action::Accept]);
    assert!(game.until(90.0, |g| g.told("Your cab is here")));
    let cab = game.at(game.extra("cab"));
    game.put(hero, cab.x, cab.y - 2.0);
    game.wait(0.1);
    let price: i64 = game.res::<Prompt>().text.rsplit('$').next().unwrap().parse().unwrap();
    game.press(&[Action::Interact]);
    game.wait(3.0);
    assert!(game.app.world().get::<Seated>(hero).is_some() && game.res::<Log>().paid.is_empty());
    // With the police after them there is no skipping it.
    assert!(game.res::<Prompt>().text.contains("SKIP THE RIDE"), "{}", game.res::<Prompt>().text);
    game.app.world_mut().resource_mut::<Wanted>().stars = 1;
    game.press(&[Action::Interact]);
    assert!(!game.res::<Prompt>().text.contains("SKIP") && game.res::<Log>().paid.is_empty());
    game.app.world_mut().resource_mut::<Wanted>().stars = 0;
    game.press(&[Action::Phone, Action::Down, Action::Down, Action::Down, Action::Accept]);
    game.wait(0.2);
    assert_eq!(game.res::<Log>().paid, [-(price / 2)]);
}

#[test]
fn a_burning_car_brings_a_fire_truck() {
    let mut game = Game::new();
    let hero = game.hero;
    game.put(hero, -20.0, 20.0);
    let body = Body { at: Vec3::new(1.7, 0.0, 40.0), half: Vec3::new(0.9, 0.7, 2.2), ..default() };
    let wreck = game.app.world_mut().spawn((body, Vehicle { on_fire: true, shape: 0.2, ..default() }, Pedals::default())).id();
    assert!(game.until(110.0, |g| g.res::<Log>().water > 5), "the truck stands at {}", game.at(game.extra("truck")));
    let truck = game.extra("truck");
    assert!((6.0..32.0).contains(&game.at(truck).distance(game.at(wreck))), "{}", game.at(truck));
    game.app.world_mut().get_mut::<Vehicle>(wreck).unwrap().on_fire = false;
    assert!(game.until(110.0, |g| g.ours() == 0), "it does not leave");
    assert!(game.app.world().get::<Vehicle>(wreck).is_some(), "the wreck is not ours to take");
}

#[test]
fn a_depot_stands_where_it_would_if_it_were_looked_for_in_every_frame() {
    let mut game = Game::new();
    assert_eq!(game.res::<Desk>().stands.as_ref().unwrap().1, [[None, None]], "there is no such place");
    let mut last = None;
    for z in [84.0, 60.0] {
        let kerb = oc_city::export::Parking { from: [9.0, z - 12.0], to: [9.0, z], length: 12.0 };
        let city = City { tiles: Vec::new(), parking: vec![kerb], spawn: [0.0; 3], spawn_yaw: 0.0 };
        // Another city, as when a game is loaded.
        let mut desk = game.app.world_mut().resource_mut::<Desk>();
        desk.jobs.depots[0].at = "hospital-1".into();
        let truly = work::stand(&desk, &city, Settlement::PortWren, 0);
        game.app.world_mut().resource_mut::<Town>().city = Arc::new(city);
        game.wait(DT);
        assert_eq!(game.res::<Desk>().stands.as_ref().unwrap().1, [[truly, None]]);
        assert!(truly.is_some() && truly != last, "{truly:?}");
        last = truly;
    }
}

/// A car of the city or of somebody else at the kerb where the van of the job will stand.
fn at_the_kerb(game: &mut Game, x: f32, z: f32, keeper: Keeper) -> Entity {
    let body = Body { at: Vec3::new(x, 0.0, z), yaw: 1.57, half: Vec3::new(0.9, 0.7, 2.2), ..default() };
    game.app.world_mut().spawn((body, Vehicle { keeper, shape: 1.0, ..default() }, Pedals::default(), Motion::Still, Owner("economy"))).id()
}
const VAN: Vec2 = Vec2::new(-40.0, -4.0);

/// By day every parking place in a street may be taken, and the mission's car came to stand where roads cross.
#[test]
fn parked_cars_give_way_to_a_car_of_the_mission_and_others_do_not() {
    let start = |whose: Keeper| {
        let mut game = Game::new();
        // One in its place, those before and behind it, the next one, and one across the street.
        let row = [(-40.0, -4.4, whose), (-45.9, -4.0, Keeper::Civilian), (-34.1, -4.0, Keeper::Civilian)];
        let rest = [(-28.2, -4.0, Keeper::Civilian), (-40.0, 4.0, Keeper::Civilian)];
        let cars: Vec<Entity> = row.into_iter().chain(rest).map(|(x, z, k)| at_the_kerb(&mut game, x, z, k)).collect();
        game.start();
        let there: Vec<bool> = cars.iter().map(|car| game.app.world().get::<Body>(*car).is_some()).collect();
        (game.at(game.extra("van")).distance(VAN), there)
    };
    let (off, there) = start(Keeper::Civilian);
    assert!(off < 0.1, "{off} m from its place");
    assert_eq!(there, [false, false, false, true, true]);
    // One of the player's own cars stays where they left it.
    let (off, there) = start(Keeper::Player);
    assert!(off > 5.0 && there[0], "{off} m from its place, {there:?}");
}

#[test]
fn a_parked_car_does_not_vanish_while_the_player_looks_at_it() {
    let there = |g: &Game, car: Entity| g.app.world().get::<Body>(car).is_some();
    let look =
        |game: &mut Game, forward: Vec3| *game.app.world_mut().resource_mut::<View>() = View { eye: Vec3::new(-40.0, 1.5, 30.0), forward };

    // It goes before the job is begun, once the player looks elsewhere.
    let mut game = Game::new();
    look(&mut game, Vec3::NEG_Z);
    let car = at_the_kerb(&mut game, VAN.x, VAN.y, Keeper::Civilian);
    game.wait(2.0);
    assert!(there(&game, car), "it vanished before the player's eyes");
    look(&mut game, Vec3::Z);
    game.wait(1.0);
    assert!(!there(&game, car), "it is still there");

    // The job begins while they look: the van comes when they look away.
    let mut game = Game::new();
    look(&mut game, Vec3::NEG_Z);
    let car = at_the_kerb(&mut game, VAN.x, VAN.y, Keeper::Civilian);
    game.start_guest();
    game.wait(1.0);
    let van = game.extra("van");
    assert!(there(&game, car) && !there(&game, van));
    look(&mut game, Vec3::Z);
    game.wait(0.3);
    assert!(!there(&game, car) && there(&game, van) && game.at(van).distance(VAN) < 0.1);

    // They never look away: it comes all the same, before the mission gives it up.
    let mut game = Game::new();
    look(&mut game, Vec3::NEG_Z);
    let car = at_the_kerb(&mut game, VAN.x, VAN.y, Keeper::Civilian);
    game.start_guest();
    game.wait(3.5);
    assert!(!there(&game, car) && there(&game, game.extra("van")) && game.res::<Log>().ended.is_empty());
}

/// From the shadow goal to the end: always twenty metres behind.
fn follow_the_clerk(game: &mut Game) {
    let hero = game.hero;
    let won = game.until(60.0, |g| {
        if g.res::<Desk>().story.is_some() {
            let clerk = g.at(g.extra("clerk"));
            g.put(hero, clerk.x, clerk.y + 20.0);
        }
        !g.res::<Log>().ended.is_empty()
    });
    assert!(won && game.res::<Log>().ended == [true], "{:?}", game.res::<Log>().told);
}

/// How often the boot beside the player was opened.
#[derive(Resource, Default)]
struct Boot(usize);

#[test]
fn a_talk_comes_before_a_boot_and_a_medic() {
    for (rank, text) in [(22, "E  OPEN THE BOOT"), (29, "E  GET PATCHED UP  $80")] {
        let mut game = Game::with(QUIET);
        let hero = game.hero;
        // It asks before the missions do, and takes the key as soon as nothing better has been offered.
        let boot = move |mut prompt: ResMut<Prompt>, mut pressed: ResMut<Pressed>, mut boot: ResMut<Boot>| {
            prompt.offer(rank, text);
            if prompt.rank == rank && pressed.now(Action::Interact) {
                pressed.just.retain(|a| *a != Action::Interact);
                boot.0 += 1;
            }
        };
        game.app.insert_resource(Hideouts(vec![("den".into(), Vec3::new(100.0, 0.0, 7.0))]));
        game.app.init_resource::<Boot>();
        game.put(hero, -60.0, 7.0);
        game.wait(0.1);
        game.press(&[Action::Interact]);
        game.app.add_systems(Update, boot.in_set(Phase::Think).before(think));
        game.wait(0.5);
        assert_eq!(game.res::<Prompt>().text, "E  SKIP");
        game.press(&[Action::Interact]);
        game.wait(0.5);
        assert_eq!((game.res::<Goal>().text.as_str(), game.res::<Boot>().0), ("Take it.", 0));
        // The talk is over: now the key is the other one's.
        assert_eq!(game.res::<Prompt>().text, text);
        game.press(&[Action::Interact]);
        assert_eq!(game.res::<Boot>().0, 1);
    }
}

#[test]
fn a_mission_starts_only_for_whoever_has_read_that_it_would() {
    for (line, starts) in [("E  STOP CALL", false), ("E  START THE JOB", true)] {
        let mut game = Game::with(QUIET);
        game.app.insert_resource(Hideouts(vec![("den".into(), Vec3::new(100.0, 0.0, 7.0))]));
        game.put(game.hero, -60.0, 7.0);
        game.wait(0.1);
        assert_eq!(game.res::<Prompt>().text, "E  START THE JOB");
        let read = move |mut p: ResMut<Prompt>| p.was = Some([line.into(), String::new()]);
        game.app.add_systems(Update, read.after(Phase::Input).before(Phase::Think));
        game.press(&[Action::Interact]);
        game.wait(0.5);
        assert_eq!(game.res::<Prompt>().text != "E  START THE JOB", starts, "{line}");
    }
}

#[test]
fn in_the_ring_of_a_mission_one_reads_how_to_give_up_whoever_offers_first() {
    let offers = [
        (Prompt::GIVE_UP, "E  GIVE UP"),
        (Prompt::GIVE_UP, "E  GET OUT AND GIVE UP"),
        (Prompt::GIVE_UP + 1, "E  GIVE UP     R  OFFER $80"),
        (Prompt::URGENT, "{enter}  GET OUT, IT IS BURNING"),
    ];
    for (rank, text) in offers {
        for first in [true, false] {
            let mut game = Game::new();
            game.put(game.hero, -60.0, 7.0);
            game.app.world_mut().resource_mut::<Wanted>().stars = 1;
            game.wait(0.1);
            assert_eq!(game.res::<Prompt>().text, "Ada waits until you lose the police");
            // As the police do it, before the missions or after them.
            let police = (move |mut prompt: ResMut<Prompt>| prompt.offer(rank, text)).in_set(Phase::Think);
            game.app.add_systems(Update, if first { police.before(think) } else { police.after(think) });
            game.wait(0.1);
            assert_eq!(game.res::<Prompt>().line(), text, "first: {first}");
        }
    }
}

#[test]
fn a_quiet_job_in_a_hideout() {
    let mut game = Game::with(QUIET);
    let hero = game.hero;
    game.app.insert_resource(Hideouts(vec![("den".into(), Vec3::new(100.0, 0.0, 7.0))]));
    game.put(hero, -60.0, 7.0);
    game.wait(0.1);
    game.press(&[Action::Interact]);
    game.wait(0.5);
    assert_eq!(game.res::<Prompt>().text, "E  SKIP");
    game.press(&[Action::Interact]);
    game.wait(0.5);
    assert_eq!(game.res::<Goal>().text, "Take it.");
    let desk = game.res::<Desk>();
    assert!(desk.troupe.get(cast::Job::Story, "guard").is_none(), "the hideout has guards of its own");
    let blip = &game.res::<Blips>().0["missions/goal0"];
    assert_eq!((blip.at.x, game.res::<Log>().placed.as_slice()), (100.0, &["thing".to_string()][..]));
    game.put(hero, 100.0, 7.0);
    game.wait(2.0);
    assert_eq!(game.res::<Goal>().text, "Take it.", "only the hideout can say that it was taken");
    game.send(HideoutNews { hideout: "den".into(), what: Happened::ThingTaken { key: "thing".into() } });
    game.wait(0.5);

    let menu = game.res::<Menu>();
    assert_eq!((menu.owner.as_str(), menu.title.as_str(), menu.rows.len()), (scene::CHOICE, "Whose is it?", 2));
    assert_eq!(game.res::<Pressed>().focus, Focus::Menu);
    // Whoever takes their time finds the clerk where they stood, not half way round.
    game.wait(3.0);
    assert!(game.at(game.extra("clerk")).distance(Vec2::new(7.0, 60.0)) < 0.5, "off without the player");
    game.press(&[Action::Down, Action::Accept]);
    assert_eq!((game.res::<Menu>().owner.as_str(), game.res::<Pressed>().focus), ("", Focus::Game));
    game.put(hero, 7.0, 85.0);
    game.wait(0.5);
    assert_eq!(game.res::<Goal>().text, "After them.");
    follow_the_clerk(&mut game);
    game.wait(0.1);
    let log = game.res::<Log>();
    assert_eq!((log.paid.as_slice(), log.freed, log.news.len()), (&[127][..], 1, 1));
    assert_eq!(game.res::<SaveParts>().0[MISSIONS], serde_json::json!({ "job": 1, "job/mine": 1 }));
}

/// It is put back for whoever has yet to take it, and not for whoever has it already.
#[test]
fn a_second_try_puts_the_thing_back_only_until_it_is_taken() {
    let mut game = Game::with(QUIET);
    game.app.insert_resource(Hideouts(vec![("den".into(), Vec3::new(100.0, 0.0, 7.0))]));
    game.start_guest();
    game.wait(0.3);
    game.press(&[Action::Interact]);
    game.wait(0.5);
    assert_eq!((game.res::<Goal>().text.as_str(), game.res::<Log>().placed.len()), ("Take it.", 1));
    game.lose_and_try_again(false);
    assert_eq!((game.res::<Goal>().text.as_str(), game.res::<Log>().placed.len()), ("Take it.", 2));

    game.put(game.hero, 100.0, 7.0);
    game.wait(0.5);
    game.send(HideoutNews { hideout: "den".into(), what: Happened::ThingTaken { key: "thing".into() } });
    game.wait(0.5);
    assert_eq!(game.res::<Menu>().owner, scene::CHOICE);
    game.lose_and_try_again(false);
    assert_eq!((game.res::<Menu>().owner.as_str(), game.res::<Log>().placed.len()), (scene::CHOICE, 2), "a second bag");
}

#[test]
fn a_tour_with_company_a_view_and_a_borrowed_boat() {
    let mut game = Game::with(TOUR);
    let hero = game.hero;
    let body = Body { at: Vec3::new(626.0, 0.0, 57.0), half: Vec3::new(1.0, 0.7, 3.0), ..default() };
    let lies = Vehicle { model: "skerry_speedboat".into(), shape: 1.0, ..default() };
    let boat = game.app.world_mut().spawn((body, lies, Pedals::default(), Owner("water"))).id();
    game.put(hero, -60.0, 7.0);
    game.wait(0.1);
    game.press(&[Action::Interact]);
    game.wait(0.3);
    assert_eq!((game.extra("boat"), game.at(boat).x), (boat, 700.0), "the one that is there is brought");
    let keeper = |g: &Game| g.app.world().get::<Vehicle>(boat).unwrap().keeper;
    assert_eq!(keeper(&game), Keeper::Story);

    game.put(hero, -60.0, 40.0);
    game.wait(1.0);
    assert_eq!(game.res::<Goal>().text, "Come along.", "Bo is still on the way");
    assert!(game.until(20.0, |g| g.res::<Goal>().text == "Look."), "Bo stands at {}", game.at(game.extra("bo")));
    game.wait(2.0);
    assert_eq!(game.res::<Goal>().text, "Look.", "nobody looks there");
    let eye = Vec3::new(-60.0, 2.0, 40.0);
    game.app.insert_resource(View { eye, forward: Vec3::Z });
    assert!(game.until(3.0, |g| g.res::<Goal>().text == "Aboard."));

    game.send(GetIn { who: hero, car: boat, seat: 0, force: false });
    game.wait(CLIMB as f32 + 0.6);
    assert_eq!(game.res::<Goal>().text, "Fish.");
    game.put(boat, 720.0, 0.0);
    game.wait(0.3);
    game.put(boat, 740.0, 0.0);
    game.wait(0.5);
    assert_eq!(game.res::<Log>().ended, [true], "{:?}", game.res::<Log>().told);
    game.wait(3.0);
    assert_eq!(keeper(&game), Keeper::Nobody, "given back");
    assert!(game.app.world().get::<Vehicle>(boat).is_some());
}

/// The camera clicks once, when the look for a picture was long enough, and at no other look.
#[test]
fn a_camera_clicks_when_the_picture_is_taken() {
    let mut game = Game::with(PHOTO);
    game.start_guest();
    let clicks = |g: &Game| g.res::<Log>().sounds.iter().filter(|s| *s == "camera_shutter").count();
    let (eye, away) = (Vec3::new(-60.0, 2.0, 7.0), Vec3::NEG_Z);
    game.app.insert_resource(View { eye, forward: Vec3::Z });
    assert!(game.until(3.0, |g| g.res::<Goal>().text == "Click."), "{}", game.res::<Goal>().text);
    assert_eq!(clicks(&game), 0, "only a look");
    game.wait(1.0);
    game.app.insert_resource(View { eye, forward: away });
    game.wait(3.0);
    assert_eq!((clicks(&game), game.res::<Goal>().text.as_str()), (0, "Click."), "half a look");
    game.app.insert_resource(View { eye, forward: Vec3::Z });
    assert!(game.until(3.0, |g| g.res::<Goal>().text == "Look again."));
    assert_eq!(clicks(&game), 1);
    assert!(game.until(3.0, |g| g.res::<Goal>().text == "Go."));
    assert_eq!(clicks(&game), 1);
}

#[test]
fn who_is_adrift_waves_comes_over_rides_along_and_is_ashore_once_nobody_looks() {
    let mut game = Game::with(OVERBOARD);
    let hero = game.hero;
    game.start_guest();
    let boat = game.extra("boat");
    game.send(GetIn { who: hero, car: boat, seat: 0, force: false });
    assert!(game.until(4.0, |g| g.res::<Goal>().text == "Fetch."));
    game.wait(0.5);
    let pim = game.extra("pim");
    let act = |g: &Game| *g.app.world().get::<Act>(pim).unwrap();
    assert_eq!((act(&game), game.at(pim)), (Act::HandsUp, Vec2::new(760.0, 0.0)), "to be seen from afar");

    game.put(boat, 752.0, 0.0);
    game.wait(1.0);
    let goal = game.res::<Goal>().clone();
    assert_eq!((goal.text.as_str(), act(&game)), ("Hold still.", Act::Sit));
    assert!(goal.seconds_left.is_some_and(|s| s > 60.0), "no countdown that looks like the end: {:?}", goal.seconds_left);
    // Off again while he is in the water: he does not come after a boat that has left, and the text sends one back.
    game.wait(2.8);
    game.put(boat, 700.0, 0.0);
    game.wait(1.5);
    assert_eq!(game.res::<Goal>().text, "Fetch.");
    assert!(game.at(pim).distance(Vec2::new(760.0, 0.0)) < 10.0, "{}", game.at(pim));
    // Without the boat the text asks for it.
    game.send(GetOut { who: hero, dive: false });
    game.wait(0.5);
    assert_eq!(game.res::<Goal>().text, "Get back into the boat.");
    game.send(GetIn { who: hero, car: boat, seat: 0, force: false });
    game.wait(0.5);
    game.put(boat, 752.0, 0.0);
    assert!(game.until(8.0, |g| g.res::<Goal>().text == "Home."));
    let sits = |g: &Game| g.app.world().get::<Seated>(pim).is_some_and(|s| s.car == boat && s.seat == 1);
    assert!(sits(&game), "the goal is not done before he sits");

    game.put(boat, 690.0, 0.0);
    assert!(game.until(2.0, |g| g.res::<Goal>().text == "Talk."));
    game.wait(3.0);
    assert!(sits(&game), "as long as the player is aboard");
    assert!(game.res::<Log>().ended.is_empty(), "the talk is ashore, not on the water");
    game.send(GetOut { who: hero, dive: false });
    game.wait(0.1);
    game.put(hero, 60.0, 11.0);
    game.wait(0.5);
    assert!(game.app.world().get_entity(pim).is_err(), "nobody sits in the boat any more");
    assert_eq!(game.at(game.extra("pim")), Vec2::new(60.0, 7.0));
    assert!(game.until(15.0, |g| g.res::<Log>().ended == [true]), "{:?}", game.res::<Log>().told);
}

/// A parked plane is a wall of the city until it moves, and in that moment whoever comes along thinks out their way to it.
#[test]
fn a_companion_comes_into_the_car_and_goes_on_talking() {
    // By the pavements it is twice as far to the first place. To the other they do set out that way, and must see that it is free.
    for (place, seconds) in [(Vec2::new(-60.0, -10.0), 16.0), (Vec2::new(60.0, -60.0), 42.0)] {
        let mut game = Game::with(LESSON);
        let hero = game.hero;
        game.start_guest();
        game.put(hero, -60.0, 40.0);
        assert!(game.until(20.0, |g| g.res::<Goal>().text == "Listen."));
        let (who, car) = (game.extra("bo"), game.extra("car"));
        game.put(car, place.x, place.y);
        let hull = Obb::new(Vec3::new(place.x, 1.0, place.y), Vec3::new(9.0, 2.4, 7.0), 0.0, 0.0, Kind::Solid);
        game.app.world_mut().resource_mut::<Town>().solids = Arc::new(World::from_boxes(vec![hull]));
        game.send(GetIn { who: hero, car, seat: 0, force: false });
        game.wait(CLIMB as f32 + 0.6);
        game.app.world_mut().resource_mut::<Town>().solids = default();
        // Straight at it as soon as the wall is gone, or there by then.
        let there = |g: &mut Game| g.app.world().get::<Seated>(who).is_some_and(|s| s.car == car);
        game.wait(3.0);
        let from = game.at(who);
        game.wait(1.0);
        let step = (game.at(who) - from).normalize_or_zero();
        assert!(there(&mut game) || step.dot((place - from).normalize()) > 0.95, "{place}: from {from} Bo goes {step}");
        assert!(game.until(seconds, there), "{place}: Bo stands at {}", game.at(who));
        assert!(game.until(15.0, |g| !g.res::<Log>().ended.is_empty()), "the talk goes on in the car");
        assert_eq!(game.res::<Log>().ended, [true]);
    }
}

/// "Take my car": the door of that one says GET IN, and nothing else about it is different.
#[test]
fn a_lent_car_is_marked_and_another_is_not() {
    let job = LESSON.replace(
        r##""yaw": 0 } }"##,
        r##""yaw": 0, "lent": true },
        "other": { "name": "the other", "model": "linden_saloon", "paint": "#ffffff", "at": [-60, -30], "yaw": 0, "spare": true } }"##,
    );
    let mut game = Game::with(&job);
    let hero = game.hero;
    game.put(hero, -60.0, 7.0);
    game.wait(0.1);
    game.press(&[Action::Interact]);
    game.wait(1.0);
    let [car, other] = ["car", "other"].map(|id| game.extra(id));
    let world = game.app.world();
    assert_eq!([car, other].map(|c| world.get::<Lent>(c).is_some()), [true, false]);
    let [a, b] = [car, other].map(|c| world.get::<Vehicle>(c).unwrap().keeper);
    assert_eq!(a, b, "the police and the thieves see no difference");
}

#[test]
fn a_runner_changes_cars_and_must_not_be_hurt() {
    let mut game = Game::with(RUNNER);
    let hero = game.hero;
    game.put(hero, -60.0, 7.0);
    game.wait(0.1);
    game.press(&[Action::Interact]);
    game.wait(1.0);
    let (cy, di, hatch) = (game.extra("cy"), game.extra("di"), game.extra("hatch"));
    let seat = |g: &Game, who| g.app.world().get::<Seated>(who).map(|s| (s.car, s.seat));
    assert_eq!((seat(&game, cy), seat(&game, di)), (None, Some((hatch, 1))));
    assert_eq!(game.app.world().get::<Vehicle>(hatch).unwrap().keeper, Keeper::Story, "nobody else drives off in it");
    assert!(game.res::<Unarmed>().0);
    // Somebody has parked right in front of the hatchback, as in the row at the kerb where Tess leaves hers.
    let entity = game.app.world_mut().spawn_empty().id();
    let (owner, model, at) = ("core", "linden_saloon".into(), Vec3::new(4.0, 0.0, 23.5));
    game.send(MakeCar { entity, owner, model, paint: 0, keeper: Keeper::Nobody, at, yaw: std::f32::consts::PI, motion: Motion::Still });

    game.put(hero, 7.0, 45.0);
    assert!(game.until(20.0, |g| g.res::<Goal>().text == "Drive."), "Cy is at {}", game.at(cy));
    game.put(hero, 7.0, -50.0);
    game.wait(2.0);
    assert_eq!(seat(&game, cy), Some((hatch, 0)));
    // Whoever is chased does not wait for the lights.
    game.lamps(false);
    assert!(game.until(60.0, |g| g.res::<Goal>().text == "Listen."), "the hatchback is at {}", game.at(hatch));
    assert!(game.until(2.0, |g| seat(g, cy).is_none()), "out again");

    game.app.world_mut().get_mut::<Health>(cy).unwrap().now = 0.0;
    game.app.world_mut().entity_mut(cy).insert(Dead { since: 0.0, by: None });
    game.wait(0.3);
    assert!(game.told("Cy is dead."), "{:?}", game.res::<Log>().told);
    assert!(!game.res::<Unarmed>().0, "a lost mission gives the weapons back");
}

/// In Quiet Exit the tail ran the player over while two officers were cuffing them.
#[test]
fn who_hunts_the_player_stops_short_of_the_officers_who_cuff_them() {
    // The cuffs go on while the rival is still far off, and when it already comes straight at the player.
    for near in [false, true] {
        let mut game = Game::with(HUNTED);
        game.start_guest();
        let (hero, coupe) = (game.hero, game.extra("coupe"));
        game.put(hero, -60.0, -1.7);
        let officer = Body { at: Vec3::new(-59.0, 0.0, -1.7), half: Vec3::new(0.35, 0.9, 0.35), ..default() };
        game.app.world_mut().spawn((Person { role: Role::Officer, seed: 9 }, officer, Walk::default(), Act::default()));
        let off = move |g: &Game| g.at(coupe).distance(g.at(hero));
        assert!(off(&game) > 60.0, "it begins {} m off", off(&game));
        if near {
            assert!(game.until(20.0, |g| off(g) < 25.0), "it does not come: {} m", off(&game));
        }
        game.app.insert_resource(Caught(true));
        let mut least = f32::MAX;
        for _ in 0..(12.0 / DT) as usize {
            game.wait(DT);
            least = least.min(off(&game));
        }
        let speed = game.app.world().get::<Body>(coupe).unwrap().velocity.length();
        assert!((8.0..45.0).contains(&least) && speed < 0.3, "near {near}: {least} m off, {speed} m/s");

        // Out of the cuffs, and it is after them again.
        game.app.insert_resource(Caught(false));
        assert!(game.until(15.0, |g| off(g) < 3.0), "near {near}: it does not go on, {} m off", off(&game));
    }
}

/// By a fist, or by the player's car, but not by a crash of their own.
#[test]
fn whoever_the_player_hurts_ends_the_chase() {
    for ram in [false, true] {
        let mut game = Game::with(RUNNER);
        let hero = game.hero;
        game.put(hero, -60.0, 7.0);
        game.wait(0.1);
        game.press(&[Action::Interact]);
        game.wait(1.0);
        let (cy, hatch) = (game.extra("cy"), game.extra("hatch"));
        if ram {
            game.put(hero, 7.0, 45.0);
            assert!(game.until(20.0, |g| g.res::<Goal>().text == "Drive."));
            game.wait(2.0);
            let car = game.app.world_mut().spawn_empty().id();
            let (owner, model, at) = ("core", "linden_saloon".into(), Vec3::new(7.0, 0.0, 45.0));
            game.send(MakeCar {
                entity: car,
                owner,
                model,
                paint: 0,
                keeper: Keeper::Nobody,
                at,
                yaw: std::f32::consts::PI,
                motion: Motion::Still,
            });
            game.wait(0.1);
            game.send(GetIn { who: hero, car, seat: 0, force: true });
            game.wait(CLIMB as f32 + 0.3);
            // Cy knocks against a wall, and somebody else against Cy: neither is the player's doing.
            let hurt = |by| Hurt { who: cy, by, amount: 5.0, how: Harm::Car, at: Vec3::ZERO, push: Vec3::ZERO };
            game.send(Crash { car: hatch, other: Some(car), speed: 12.0, at: Vec3::ZERO });
            game.send(hurt(None));
            game.send(hurt(Some(car)));
            game.app.world_mut().get_mut::<Health>(cy).unwrap().now = 95.0;
            game.wait(0.3);
            assert!(!game.told("You hurt"), "{:?}", game.res::<Log>().told);
            game.send(Crash { car, other: Some(hatch), speed: 12.0, at: Vec3::ZERO });
        } else {
            game.put(hero, 7.0, 56.0);
            game.send(Hurt { who: cy, by: Some(hero), amount: 5.0, how: Harm::Fist, at: Vec3::ZERO, push: Vec3::ZERO });
        }
        game.wait(0.3);
        assert!(game.told("You hurt Cy."), "{ram}: {:?}", game.res::<Log>().told);
    }
}

/// One who does not know that they are followed waits at a red light, and the player behind them, at the distance of a queue, loses
/// nothing by it. One who flees drives through.
#[test]
fn who_is_followed_waits_at_red_and_so_may_the_player() {
    for lawful in [false, true] {
        let drive = r#""to": [[1.7, -60]],"#;
        assert!(RUNNER.contains(drive));
        let mut game = Game::with(&RUNNER.replace(drive, &format!(r#"{drive} "lawful": {lawful},"#)));
        let hero = game.hero;
        game.lamps(false);
        game.put(hero, -60.0, 7.0);
        game.wait(0.1);
        game.press(&[Action::Interact]);
        game.wait(1.0);
        let hatch = game.extra("hatch");
        game.put(hero, 7.0, 45.0);
        assert!(game.until(20.0, |g| g.res::<Goal>().text == "Drive."));
        let through = game.until(20.0, |g| g.at(hatch).y < 0.0);
        assert_eq!(through, !lawful, "at {}", game.at(hatch));
        if !lawful {
            continue;
        }
        let stands = game.at(hatch);
        assert!((10.2..14.0).contains(&stands.y) && (stands.x - 1.675).abs() < 1.0, "with its nose at the line, not at {stands}");

        // Bumper to bumper, and with a nudge from behind.
        let car = game.app.world_mut().spawn_empty().id();
        let at = Vec3::new(stands.x, 0.0, stands.y + 5.4);
        let (yaw, motion) = (std::f32::consts::PI, Motion::Still);
        game.send(MakeCar { entity: car, owner: "core", model: "linden_saloon".into(), paint: 0, keeper: Keeper::Nobody, at, yaw, motion });
        game.wait(0.1);
        game.send(GetIn { who: hero, car, seat: 0, force: true });
        game.wait(CLIMB as f32 + 0.3);
        game.send(Crash { car, other: Some(hatch), speed: 2.0, at: Vec3::ZERO });
        game.wait(60.0);
        assert!(game.at(hatch).distance(stands) < 0.5, "it goes on at red, to {}", game.at(hatch));
        assert_eq!(game.res::<Goal>().text, "Drive.", "{:?}", game.res::<Log>().told);
        assert!(game.res::<Log>().ended.is_empty() && !game.told("getting away"));

        game.lamps(true);
        assert!(game.until(20.0, |g| g.at(hatch).y < -30.0), "it stands at {}", game.at(hatch));
        game.put(car, 1.7, -20.0);
        assert!(game.until(20.0, |g| g.res::<Goal>().text == "Listen."), "{:?}", game.res::<Log>().told);
    }
}

/// The corporal turned on his heel in the moment the pass was taken behind his back.
#[test]
fn who_walks_a_round_goes_on_with_it_when_a_step_is_done() {
    let mut game = Game::with(
        r##"{ "id": "job", "name": "The Job", "giver": "Ada Bell", "giver_seed": 1, "about": "A pass.", "pays": 100, "start": [-60, 7],
        "people": { "guard": { "name": "the guard", "seed": 2, "at": [7, 60], "does": "watches", "round": [[7, 60], [7, 90]] } },
        "goals": [ { "goal": "go", "to": [-60, 40], "radius": 3, "watchers": ["guard"], "text": "Take it." },
                   { "goal": "go", "to": [-60, 80], "radius": 3, "watchers": ["guard"], "text": "Away." } ] }"##,
    );
    let hero = game.hero;
    game.put(hero, -60.0, 7.0);
    game.wait(0.1);
    game.press(&[Action::Interact]);
    game.wait(0.3);
    let guard = game.extra("guard");
    assert!(game.until(20.0, |g| g.at(guard).y > 70.0), "the guard is at {}", game.at(guard));
    game.put(hero, -60.0, 40.0);
    game.wait(3.0);
    assert_eq!(game.res::<Goal>().text, "Away.");
    assert!(game.at(guard).y > 72.0, "back again: {}", game.at(guard));
}

#[test]
fn without_a_hideout_the_stand_ins_watch() {
    let mut game = Game::with(QUIET);
    let hero = game.hero;
    game.put(hero, -60.0, 7.0);
    game.wait(0.1);
    game.press(&[Action::Interact]);
    game.wait(0.5);
    game.press(&[Action::Interact]);
    game.wait(0.5);
    let guard = game.extra("guard");
    // Behind their back, then under their eyes.
    game.pressed().down = vec![Action::Crouch];
    game.put(hero, 60.0, 5.0);
    game.wait(0.8);
    assert!(!game.told("They know you are here.") && game.res::<Noticed>().0 == 0.0);
    game.pressed().down.clear();
    let at = game.at(guard);
    game.put(hero, at.x, at.y + 6.0);
    assert!(game.until(2.0, |g| g.told("They know you are here.")), "{:?}", game.res::<Noticed>());
    game.put(hero, 60.0, 9.0);
    game.wait(1.5);
    assert_eq!(game.res::<Menu>().owner, scene::CHOICE, "loud is no failure");
    game.wait(3.0);
    assert!(game.at(game.extra("clerk")).distance(Vec2::new(7.0, 60.0)) < 0.5, "the clerk knows what only the guard saw");
    game.press(&[Action::Accept]);
    game.wait(0.5);
    follow_the_clerk(&mut game);
    assert_eq!(game.res::<Log>().paid, [100], "nothing extra for being quiet");
}

/// Guest List failed because the police shot at somebody else down the street.
#[test]
fn only_what_the_player_and_friends_do_alarms_the_watch() {
    for (whose, how) in [("hero", "shot"), ("ada", "shot"), ("hero", "blast")] {
        watch_hears(whose, how);
    }
}

fn watch_hears(whose: &str, how: &str) {
    // Ada stays to the end: whose part is over goes home, and is no accomplice.
    let mut game = Game::with(&QUIET.replace(r#""text": "After them.""#, r#""needs": ["ada"], "text": "After them.""#));
    let hero = game.hero;
    game.put(hero, -60.0, 7.0);
    game.wait(0.1);
    game.press(&[Action::Interact]);
    game.wait(0.5);
    game.press(&[Action::Interact]);
    game.wait(0.5);
    let officer = game.app.world_mut().spawn_empty().id();
    let shot = |by| Fired { by, from: Vec3::new(50.0, 1.4, 7.0), to: Vec3::new(62.0, 1.0, 7.0), hit: None };
    let blast = |by, x| Alarm { at: Vec3::new(x, 0.0, 7.0), kind: AlarmKind::Blast, by, reach: 140.0 };
    game.send(shot(officer));
    game.send(blast(Some(officer), 70.0));
    game.send(blast(None, 70.0));
    game.send(blast(Some(hero), -60.0));
    game.wait(0.5);
    assert!(!game.told("They know you are here."), "alarmed by others, or from far away");
    let by = if whose == "ada" { game.extra("ada") } else { hero };
    if how == "shot" {
        game.send(shot(by))
    } else {
        game.send(blast(Some(by), 90.0))
    }
    game.wait(0.5);
    assert!(game.told("They know you are here."), "deaf to the {how} of {whose}");
}

#[test]
fn a_guest_is_noticed_and_the_next_mission_goes_on_at_once() {
    let mut game = Game::with(GUEST);
    let hero = game.hero;
    game.app.world_mut().resource_mut::<Desk>().missions.insert("after".into(), Mission::parse(AFTER).unwrap());
    game.app.insert_resource(Hideouts(vec![("roof".into(), Vec3::new(60.0, 0.0, 20.0))]));
    game.put(hero, -60.0, 7.0);
    game.wait(0.1);
    assert_eq!(*game.res::<DepotRules>(), DepotRules::default(), "nobody is a guest before it starts");
    game.press(&[Action::Interact]);
    game.wait(0.5);
    assert_eq!(*game.res::<DepotRules>(), DepotRules { quiet: true, guests: true });
    game.send(DepotAlarm);
    game.wait(0.3);
    assert_eq!(*game.res::<DepotRules>(), DepotRules::default(), "no guest any more");
    game.put(hero, 60.0, 7.0);
    game.wait(0.5);
    assert_eq!(game.res::<Goal>().text, "Run.");
    game.put(hero, 60.0, 40.0);
    game.wait(0.5);
    game.put(hero, 60.0, 60.0);
    game.wait(0.5);
    let log = game.res::<Log>();
    assert_eq!((log.ended.as_slice(), log.paid.as_slice()), (&[true][..], &[100][..]), "seen: nothing extra");
    assert_eq!(game.res::<Goal>().text, "Up.", "no ring and no key in between");
    assert!(log.orders.contains(&"stars 3".to_string()), "{:?}", log.orders);
    assert_eq!(log.orders.last().unwrap(), "alarm true", "the hideout is ours although the player is inside");

    game.put(hero, 60.0, 20.0);
    game.wait(0.5);
    game.press(&[Action::Accept]);
    game.wait(0.5);
    assert_eq!(game.res::<Goal>().text, "Both.");
    let mut last: Vec<_> = game.res::<Log>().orders.iter().rev().take(2).cloned().collect();
    last.sort();
    assert_eq!(last, ["stars 0", "truce true"]);
    game.put(hero, 60.0, 30.0);
    game.wait(0.5);
    let log = game.res::<Log>();
    assert_eq!((log.ended.len(), log.news.len(), log.freed), (2, 1, 1), "{:?}", log.told);
}

#[test]
fn a_script_goes_straight_to_a_late_mission() {
    let mut game = Game::with(GUEST);
    game.app.world_mut().resource_mut::<Desk>().missions.insert("after".into(), Mission::parse(AFTER).unwrap());
    game.app.insert_resource(Hideouts(vec![("roof".into(), Vec3::new(60.0, 0.0, 20.0))]));
    game.start_guest();
    assert_eq!(*game.res::<Step>(), Step { mission: "job".into(), goal: 0, of: 3 });
    let to = StartAt { id: "after".into(), tags: vec!["job/seen".into()] };
    game.send(to);
    game.wait(0.3);
    assert_eq!(*game.res::<Step>(), Step::default(), "what was on is over");
    assert_eq!(game.at(game.hero), Vec2::new(-60.0, 7.0));
    assert_eq!(game.res::<Prompt>().text, "E  START THE ROOF", "the one before counts as done");
    assert_eq!(game.res::<Desk>().done.keys().map(String::as_str).collect::<Vec<_>>(), ["job", "job/seen"]);
    game.press(&[Action::Interact]);
    game.wait(0.3);
    assert_eq!((game.res::<Step>().goal, game.res::<Goal>().text.as_str()), (0, "Up."));
}

#[test]
fn a_choice_can_cost_more_than_the_mission_pays() {
    let mut game = Game::with(
        r##"{ "id": "job", "name": "The Advance", "giver": "Ada Bell", "giver_seed": 1, "about": "Hire.", "pays": 40, "start": [-60, 7],
        "goals": [ { "goal": "go", "to": [60, 7], "radius": 3, "text": "Go." },
                   { "goal": "choice", "ask": "Who?", "text": "Choose.",
                     "picks": [ { "text": "Bo", "tag": "bo", "pays": -300 }, { "text": "Cy", "tag": "cy" } ] },
                   { "goal": "go", "to": [60, 40], "radius": 3, "text": "Go home." } ] }"##,
    );
    let hero = game.hero;
    game.start_guest();
    game.put(hero, 60.0, 7.0);
    game.wait(0.5);
    game.press(&[Action::Accept]);
    game.put(hero, 60.0, 40.0);
    game.wait(0.5);
    let log = game.res::<Log>();
    assert_eq!((log.ended.as_slice(), log.paid.as_slice()), (&[true][..], &[-260][..]), "{:?}", log.told);
    assert!(game.told("Mission passed - The Advance - you paid $260"));
}

/// Somebody with ten dollars hired Bo for 300, and was told they had paid 260.
#[test]
fn a_pick_nobody_can_pay_for_is_refused_and_says_what_it_costs() {
    let mut game = Game::with(
        r##"{ "id": "job", "name": "The Advance", "giver": "Ada Bell", "giver_seed": 1, "about": "Hire.", "pays": 40, "start": [-60, 7],
        "goals": [ { "goal": "go", "to": [60, 7], "radius": 3, "text": "Go." },
                   { "goal": "choice", "ask": "Who?", "text": "Choose.",
                     "picks": [ { "text": "Bo", "tag": "bo", "pays": -300, "note": "Knows the way." }, { "text": "Di", "tag": "di", "pays": -30 },
                                { "text": "Cy", "tag": "cy" } ] },
                   { "goal": "go", "to": [60, 40], "radius": 3, "text": "Go home." } ] }"##,
    );
    let hero = game.hero;
    game.app.insert_resource(Wallet { cash: 10, ..default() });
    game.start_guest();
    game.put(hero, 60.0, 7.0);
    game.wait(0.5);
    let menu = game.res::<Menu>().clone();
    let rows: Vec<_> = menu.rows.iter().map(|r| (r.right.as_str(), r.greyed)).collect();
    assert_eq!(rows, [("-$300", true), ("-$30", false), ("", false)]);
    assert_eq!(menu.note, "Knows the way. It costs $260 more than your pay. You have $10.");
    game.press(&[Action::Accept]);
    game.wait(0.3);
    assert_eq!(game.res::<Menu>().owner, scene::CHOICE, "Bo is not hired");
    game.press(&[Action::Down]);
    assert_eq!(game.res::<Menu>().note, "$30 comes out of your pay. $10 is left.");
    game.press(&[Action::Accept]);
    game.put(hero, 60.0, 40.0);
    game.wait(0.5);
    assert_eq!(game.res::<Log>().paid, [10]);
}

/// The wallet was saved without the stake, and the race is gone after a load.
#[test]
fn a_stake_in_a_race_that_was_saved_away_comes_back() {
    let rival = |behind| race::Rival { name: "R".into(), model: "vireo_coupe".into(), paint: "#ffffff".into(), seed: 1, pace: 1.0, behind };
    for (stage, stake) in [(race::Stage::ToGrid, None), (race::Stage::Racing, Some(35))] {
        let mut game = Game::new();
        let lane = game.res::<Desk>().map.lanes[0].id.clone();
        let course = race::Course { id: "t".into(), name: "T".into(), lane, fee: 35, prize: 185, rivals: vec![rival(0.0), rival(5.5)] };
        let mut race = race::Race::new(course, &game.res::<Desk>().map).unwrap();
        race.stage = stage;
        game.app.world_mut().resource_mut::<Desk>().work = Some(work::Work::Race { race, car: None, made: false });
        // Saved before the race has moved on by itself.
        use bevy::ecs::system::RunSystemOnce;
        game.send(Saving);
        game.app.world_mut().run_system_once(save).unwrap();
        game.app.world_mut().resource_mut::<Messages<Saving>>().clear();
        game.app.world_mut().resource_mut::<Desk>().work = None;
        game.send(Restored);
        game.wait(0.2);
        assert_eq!(game.res::<Log>().paid, stake.into_iter().collect::<Vec<i64>>());
    }
}

/// Two blows of a bat are the end of anybody but the player: three attackers at once left Lem two seconds.
#[test]
fn a_friend_is_struck_by_one_of_them_at_a_time() {
    let mut blow_at = 0.0;
    // Twenty times a second somebody stands before the friend, and after a while without anybody it begins anew.
    let blows = |from: u32, to: u32, blow_at: &mut f64| {
        (from..to).map(|n| 100.0 + f64::from(n) / 20.0).filter(|now| cast::takes_turn(blow_at, *now)).collect::<Vec<f64>>()
    };
    let first = blows(0, 320, &mut blow_at);
    assert_eq!((first.len(), first[0]), (3, 105.0), "{first:?}");
    assert!(first.windows(2).all(|t| t[1] - t[0] >= 5.0));
    assert_eq!(blows(1000, 1101, &mut blow_at), [155.0]);
    // Of those few shots a pistol's is an aimed one; a bat and a shotgun are bad enough as they are.
    assert_eq!([22.0, 12.0, 1.5].map(|reach| cast::aimed(reach, 0.3)), [1.0, 0.3, 0.3]);
}

mod asked;
mod replay;
mod strangers;
mod valet;

#[test]
fn a_horse_is_no_cab_and_no_racing_car() {
    use bevy::ecs::system::RunSystemOnce;
    let mut game = Game::new();
    let world = game.app.world_mut();
    let (body, vehicle) = (Body::default(), Vehicle { model: "horse_riding".into(), shape: 1.0, ..default() });
    let horse = world.spawn((body, vehicle, Pedals::default(), Motion::Guided, OffRoad::Horse)).id();
    world.entity_mut(game.hero).insert(Seated { car: horse, seat: 0 });
    let wheel = |world: &mut bevy::prelude::World| world.run_system_once(|st: Stage| st.hero().map(|h| (h.car, h.wheel()))).unwrap();
    assert_eq!(wheel(world), Some((Some(horse), None)));
    // The same with an engine is driven.
    world.entity_mut(horse).remove::<OffRoad>();
    assert_eq!(wheel(world), Some((Some(horse), Some(horse))));
}
