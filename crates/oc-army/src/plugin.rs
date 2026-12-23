//! Joins the rules to the game through `oc-contract`.

// A system's queries are its types.
#![allow(clippy::type_complexity)]

mod extras;
mod soldiers;
#[cfg(test)]
mod tests;
mod vehicles;

use crate::{
    Plan, block, cover, depot, drive,
    facts::{Kind, PAINT},
    flat, guns,
    hunt::Hunt,
    nav, roads,
    squad::{self, Cry, Job, Squad},
    uniform::{self, Uniform},
    wants::{self, ArmyVehicle, ClosedLanes, DepotRules, Soldier},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_city::collide::World as Solids;
use oc_contract::{
    Act, Alarm, Attack, Body, Clock, Cue, Dead, Dice, Effect, Fired, Fx, GetIn, GetOut, GiveWeapon, Health, Hurt, Keeper, MakeCar,
    MakePerson, Motion, Notice, Person, Phase, PlaySound, Player, Release, Role, Say, Seated, Shines, Spoken, Town, Utter, Vehicle,
};
use std::collections::BTreeMap;

/// The name in `Owner`.
pub const ARMY: &str = "army";
/// The team of the depot's guards.
const GUARDS: u32 = 0;

/// Add it once core has registered the contract's messages. Its order among the other systems' plugins does not matter.
pub struct ArmyPlugin;

impl Plugin for ArmyPlugin {
    fn build(&self, app: &mut App) {
        let think = (
            observe,
            soldiers::look,
            vehicles::command,
            extras::roadblock,
            extras::depot,
            vehicles::plan,
            extras::gunners,
            soldiers::squads,
            soldiers::act,
            soldiers::fronts,
            extras::smoke,
        );
        app.init_resource::<Army>()
            .init_resource::<ClosedLanes>()
            .init_resource::<DepotRules>()
            .init_resource::<wants::Smokes>()
            .init_resource::<wants::Concealed>()
            .init_resource::<wants::ArmyFront>()
            .add_message::<Utter>()
            .add_message::<wants::SetStars>()
            .add_message::<wants::Spotted>()
            .add_message::<wants::Blocks>()
            .add_message::<wants::Blast>()
            .add_message::<wants::ShotCar>()
            .add_message::<wants::Shove>()
            .add_message::<wants::HitAircraft>()
            .add_message::<wants::DepotEvent>()
            .add_message::<wants::HuntEvent>()
            .add_systems(
                Update,
                (
                    think.chain().in_set(Phase::Think),
                    (vehicles::roll, extras::helicopter).in_set(Phase::Move),
                    soldiers::hear.in_set(Phase::React),
                    extras::blips.in_set(Phase::Show),
                )
                    .run_if(resource_exists::<Town>),
            );
    }
}

/// The player as they really are. Soldiers use it only for what they see.
#[derive(Clone, Copy, Debug)]
struct Mark {
    who: Entity,
    at: Vec3,
    velocity: Vec2,
    car: Option<Entity>,
    gave_up: bool,
    dead: bool,
    hides: wants::Concealed,
    /// The lamp on their gun burns.
    shines: bool,
}
impl Mark {
    /// Where to aim.
    fn chest(&self) -> Vec3 {
        self.at + Vec3::Y * if self.car.is_some() { 0.9 } else { 1.15 }
    }
    /// Too deep under water for somebody who looks from `eye`.
    fn sunk(&self, eye: Vec3) -> bool {
        self.hides.under_water && eye.distance(self.chest()) > crate::UNDER
    }
}
#[derive(Clone, Copy, Debug)]
struct Folk {
    who: Entity,
    at: Vec3,
    role: Role,
    dead: bool,
    car: Option<Entity>,
}
#[derive(Clone, Copy, Debug)]
struct CarSeen {
    who: Entity,
    plan: Plan,
    velocity: Vec2,
    y: f32,
    height: f32,
}

#[derive(Default)]
struct Team {
    squad: Squad,
    jobs: Vec<(u64, Job)>,
}

/// A roadblock that stands.
struct Standing {
    plan: block::Block,
    since: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Boom {
    #[default]
    Shut,
    Open {
        until: f64,
    },
    /// Somebody drove through it.
    Broken {
        until: f64,
    },
}

#[derive(Resource)]
struct Army {
    loaded: bool,
    roads: roads::Roads,
    depot: depot::Depot,
    /// The depot is part of this city.
    has_depot: bool,
    watch: depot::Watch,
    hunt: Hunt,
    dice: Dice,
    mark: Option<Mark>,
    folk: Vec<Folk>,
    cars: Vec<CarSeen>,
    teams: BTreeMap<u32, Team>,
    next_team: u32,
    count: u32,
    /// When anybody last saw the player, where, and how fast they went.
    seen_at: f64,
    spot: Vec3,
    going: Vec2,
    /// Where the player was a frame ago.
    before: Vec3,
    /// How many vehicles of the present group are out, and since when it is trying.
    column: (usize, Option<f64>),
    block: Option<Standing>,
    /// Smoke: where, since when, how wide now.
    smokes: Vec<(Vec3, f64, f32)>,
    /// Smoke of others: middle, radius.
    haze: Vec<(Vec3, f32)>,
    /// Who takes aimed shots now, and when last.
    aimed: Vec<(Entity, f64)>,
    /// Damage to the helicopter since it last looked.
    heli_hurt: f32,
    boom: Boom,
    boom_drawn: Option<bool>,
    /// When each parked vehicle was taken and each guard fell.
    taken: Vec<f64>,
    fell: Vec<f64>,
    stocked: bool,
    next_try: f64,
    next_say: f64,
    next_people: f64,
    next_spotted: f64,
    /// When the helicopter's crew last saw the player.
    ship_saw: f64,
    /// Since when the helicopter's crew has the player in view.
    ship_since: Option<f64>,
    /// Shots or blows against a guard, for the depot's alarm.
    noise: bool,
}
impl Default for Army {
    fn default() -> Army {
        let depot = depot::Depot::built_in();
        Army {
            loaded: false,
            roads: roads::Roads::default(),
            has_depot: false,
            watch: depot::Watch::default(),
            hunt: Hunt::default(),
            dice: Dice(0xA2_417),
            mark: None,
            folk: vec![],
            cars: vec![],
            teams: BTreeMap::from([(GUARDS, Team::default())]),
            next_team: GUARDS + 1,
            count: 0,
            seen_at: f64::NEG_INFINITY,
            spot: Vec3::ZERO,
            going: Vec2::ZERO,
            before: Vec3::ZERO,
            column: (0, None),
            block: None,
            smokes: vec![],
            haze: vec![],
            aimed: vec![],
            heli_hurt: 0.0,
            boom: Boom::Shut,
            boom_drawn: None,
            taken: vec![f64::NEG_INFINITY; depot.bays.len()],
            fell: vec![f64::NEG_INFINITY; depot.guards.len()],
            depot,
            stocked: false,
            next_try: 0.0,
            next_say: 0.0,
            next_people: 0.0,
            next_spotted: 0.0,
            ship_saw: f64::NEG_INFINITY,
            ship_since: None,
            noise: false,
        }
    }
}
impl Army {
    fn person(&self, who: Entity) -> Option<&Folk> {
        self.folk.iter().find(|f| f.who == who)
    }
    fn alive(&self, who: Entity) -> bool {
        self.person(who).is_some_and(|f| !f.dead)
    }
    fn car(&self, who: Entity) -> Option<&CarSeen> {
        self.cars.iter().find(|c| c.who == who)
    }
    fn unseen(&self, now: f64) -> f32 {
        (now - self.seen_at) as f32
    }
    fn sighted(&mut self, mark: &Mark, now: f64) {
        (self.seen_at, self.spot, self.going) = (now, mark.at, mark.velocity);
    }
    /// Whether one can see from `a` to `b`: no walls, no smoke.
    fn sight(&self, solids: &Solids, a: Vec3, b: Vec3) -> bool {
        let way = b - a;
        let far = way.length();
        let clear = |at: Vec3, size: f32| {
            let t = ((at - a).dot(way) / way.length_squared().max(1e-3)).clamp(0.0, 1.0);
            at.distance(a + way * t) > size * 0.8
        };
        let open = self.smokes.iter().all(|s| clear(s.0, s.2)) && self.haze.iter().all(|s| clear(s.0, s.1));
        open && (far < 0.4 || solids.sweep(a, way / far, far, 0.05) >= far - 0.35)
    }
    /// Everybody on foot who is neither `me` nor the player.
    fn others(&self, me: Entity) -> impl Iterator<Item = Vec2> + '_ {
        let player = self.mark.map(|m| m.who);
        self.folk.iter().filter(move |f| f.who != me && Some(f.who) != player && !f.dead && f.car.is_none()).map(|f| flat(f.at))
    }
    /// Whether `me` may fire from `a` at `b`: nobody else in the line, and nobody who has hold of the target.
    fn free_line(&self, me: Entity, a: Vec2, b: Vec2, wide: f32, cone: f32) -> bool {
        guns::clear_of(a, b, self.others(me), wide, cone) && self.others(me).all(|o| o.distance(b) > guns::HOLD)
    }
    /// Whether no vehicle keeps a rifle's round on the way from `a` to `b`. The player's own does not count: its door is worth a shot.
    fn past_cars(&self, a: Vec3, b: Vec3) -> bool {
        let own = self.mark.and_then(|m| m.car);
        !self.cars.iter().any(|c| Some(c.who) != own && guns::stops(&c.plan, c.y, c.height, a, b))
    }
    /// What a round can hit, but for the vehicle that fires it.
    fn targets(&self, me: Entity) -> Vec<guns::Mark<Entity>> {
        let people = self.folk.iter().filter(|f| !f.dead && f.car.is_none());
        let people = people.map(|f| guns::Mark { who: f.who, at: f.at, height: 1.75, plan: None });
        let cars = self.cars.iter().filter(|c| c.who != me);
        let cars = cars.map(|c| guns::Mark { who: c.who, at: Vec3::new(c.plan.at.x, c.y, c.plan.at.y), height: 1.5, plan: Some(c.plan) });
        people.chain(cars).collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Doing {
    Fight,
    /// The crew gets in and it drives out of the city.
    Home,
}

/// On a vehicle of a hunt.
#[derive(Component)]
struct Ride {
    kind: Kind,
    doing: Doing,
    number: u32,
    /// Everybody who came in it, also the dead. Nobody is ever added.
    crew: Vec<Entity>,
    go: drive::Follower,
    order: drive::Order,
    speed: f32,
    /// The crew is, or should be, out on foot; when that last changed.
    out: bool,
    since: f64,
    /// Since when it is at the end of its way.
    ended_at: Option<f64>,
    /// How far the player was when the crew got out.
    left_at: f32,
    /// Since when it does not steer after a hard knock.
    knocked: Option<f64>,
    /// It stands in a roadblock.
    stands: bool,
    goal: Vec2,
    planned_at: f64,
    noise_at: f64,
    /// Until when it pushes cars out of its way, and when it last did.
    push_until: f64,
    pushed_at: f64,
    sees: bool,
    look_at: f64,
    warned: Option<f64>,
    aim: guns::Aim,
    bursts: guns::Bursts,
    cannon: guns::Cannon,
}

/// On a soldier.
#[derive(Component)]
struct Trooper {
    number: u32,
    team: u32,
    ride: Option<Entity>,
    seat: u8,
    /// Which guard of the depot this is.
    guard: Option<usize>,
    brain: squad::Soldier,
    walker: nav::Walker,
    sees: bool,
    look_at: f64,
    cover: Option<cover::Spot>,
    cover_for: Vec2,
    cover_at: f64,
    /// Since when somebody has been in the line of fire, when they last looked for a clear one, and until when they stay there.
    blocked: Option<f64>,
    aside_at: f64,
    holds: f64,
    /// Where they last got on in a fight, and for how long they have tried to get further since.
    tried: (Vec2, f32),
    /// Their cover is only where they got stuck. And the places they did not get to, until when they look for others.
    stuck: bool,
    shunned: Vec<(Vec2, f64)>,
    /// Where to stand until the player is near.
    post: Option<Vec2>,
    /// Which point of a guard's round is next, and until when to stand there.
    leg: usize,
    wait: f64,
    armed: bool,
    health: f32,
    hurt_at: f64,
    /// Shoots back until then, whatever the orders.
    hot: f64,
    attack_at: f64,
    ask_at: f64,
    dead_since: Option<f64>,
}

/// On a vehicle in the depot.
#[derive(Component)]
struct Parked {
    bay: usize,
    model: &'static str,
}

/// Everything the army says to other systems.
#[derive(SystemParam)]
struct Out<'w> {
    make_person: MessageWriter<'w, MakePerson>,
    make_car: MessageWriter<'w, MakeCar>,
    release: MessageWriter<'w, Release>,
    get_in: MessageWriter<'w, GetIn>,
    get_out: MessageWriter<'w, GetOut>,
    give: MessageWriter<'w, GiveWeapon>,
    attack: MessageWriter<'w, Attack>,
    say: MessageWriter<'w, Say>,
    sound: MessageWriter<'w, PlaySound>,
    notice: MessageWriter<'w, Notice>,
    alarm: MessageWriter<'w, Alarm>,
    more: More<'w>,
}
#[derive(SystemParam)]
struct More<'w> {
    utter: MessageWriter<'w, Utter>,
    hurt: MessageWriter<'w, Hurt>,
    fired: MessageWriter<'w, Fired>,
    effect: MessageWriter<'w, Effect>,
    stars: MessageWriter<'w, wants::SetStars>,
    blocks: MessageWriter<'w, wants::Blocks>,
    blast: MessageWriter<'w, wants::Blast>,
    shot_car: MessageWriter<'w, wants::ShotCar>,
    depot: MessageWriter<'w, wants::DepotEvent>,
    hunt: MessageWriter<'w, wants::HuntEvent>,
}
impl Out<'_> {
    fn radio(&mut self, text: &str) {
        self.say.write(Say { who: "City Radio".into(), text: text.into(), seconds: 5.0, kind: Spoken::Street });
        self.sound.write(PlaySound { name: "scanner".into(), at: None, volume: 1.0, pitch: 0.8 });
    }
    fn say(&mut self, who: &str, text: &str) {
        self.say.write(Say { who: who.into(), text: text.into(), seconds: 2.5, kind: Spoken::Street });
    }
    /// The player has to act on it at once.
    fn warn(&mut self, who: &str, text: &str) {
        self.say.write(Say { who: who.into(), text: text.into(), seconds: 2.5, kind: Spoken::Warning });
    }
    /// Whose voice the words beside it have. An aircraft speaks through its loudspeaker.
    fn voice(&mut self, who: Option<Entity>, what: Cue) {
        if let Some(who) = who {
            self.more.utter.write(Utter { who, what });
        }
    }
    fn cry(&mut self, p: &mut Army, who: Option<Entity>, cry: Cry, now: f64) {
        if now >= p.next_say || cry == Cry::Warn {
            p.next_say = now + 1.4;
            let words = cry.words(p.dice.roll());
            if cry == Cry::Warn {
                self.warn("Soldier", words);
                self.voice(who, if words.contains("or we") { Cue::LastWarning } else { Cue::Drop });
            } else {
                self.say("Soldier", words);
            }
        }
    }
    fn noise(&mut self, name: &str, at: Vec3) {
        self.sound.write(PlaySound { name: name.into(), at: Some(at), volume: 1.0, pitch: 1.0 });
    }
    fn effect(&mut self, kind: Fx, at: Vec3, way: Vec3, size: f32) {
        self.more.effect.write(Effect { kind, at, way, size });
    }
    fn blocks(&mut self, key: &str, pieces: impl Iterator<Item = wants::Block>) {
        self.more.blocks.write(wants::Blocks { key: format!("army/{key}"), blocks: pieces.collect() });
    }
}
fn piece(p: &depot::Piece) -> wants::Block {
    wants::Block { centre: p.at, size: p.size, yaw: p.yaw, colour: p.colour, solid: p.solid }
}

/// Makes one soldier. `set` says what is special about this one.
fn make_soldier(
    commands: &mut Commands,
    out: &mut Out,
    p: &mut Army,
    at: Vec2,
    yaw: f32,
    team: u32,
    look: Uniform,
    set: impl FnOnce(&mut Trooper),
) -> Entity {
    let who = commands.spawn_empty().id();
    p.count += 1;
    let at = Vec3::new(at.x, 0.0, at.y);
    out.make_person.write(MakePerson { entity: who, owner: ARMY, role: Role::Officer, seed: p.dice.roll(), at, yaw });
    let health = Health { now: uniform::HEALTH, full: uniform::HEALTH, armour: uniform::ARMOUR };
    let mut trooper = Trooper {
        number: p.count,
        team,
        ride: None,
        seat: 0,
        guard: None,
        brain: squad::Soldier::default(),
        walker: nav::Walker::default(),
        sees: false,
        look_at: 0.0,
        cover: None,
        cover_for: Vec2::ZERO,
        cover_at: f64::NEG_INFINITY,
        blocked: None,
        aside_at: f64::NEG_INFINITY,
        holds: f64::NEG_INFINITY,
        tried: (Vec2::ZERO, 0.0),
        stuck: false,
        shunned: vec![],
        post: None,
        leg: 0,
        wait: 0.0,
        armed: false,
        health: uniform::HEALTH + uniform::ARMOUR,
        hurt_at: f64::NEG_INFINITY,
        hot: f64::NEG_INFINITY,
        attack_at: 0.0,
        ask_at: 0.0,
        dead_since: None,
    };
    set(&mut trooper);
    commands.entity(who).try_insert((trooper, health, Soldier { uniform: look }));
    who
}

/// Makes a vehicle of a hunt with its whole crew. With `posts` it stands in a roadblock, and the crew is out.
fn make_ride(
    commands: &mut Commands,
    out: &mut Out,
    p: &mut Army,
    kind: Kind,
    crew: u8,
    at: Vec2,
    yaw: f32,
    team: u32,
    posts: &[Vec2],
    now: f64,
) -> Entity {
    let facts = kind.facts();
    let car = commands.spawn_empty().id();
    let stands = !posts.is_empty();
    out.make_car.write(MakeCar {
        entity: car,
        owner: ARMY,
        model: facts.id.into(),
        paint: PAINT,
        keeper: Keeper::Nobody,
        at: Vec3::new(at.x, 0.0, at.y),
        yaw,
        motion: if stands { Motion::Still } else { Motion::Guided },
    });
    let mut people = vec![];
    for seat in 0..crew.min(4) {
        let place = posts.get(seat as usize).copied().unwrap_or(door(kind, &Plan { at, yaw, half: Vec2::ZERO }, seat));
        let look = if seat == 0 || kind != Kind::Truck { uniform::CREWMAN } else { uniform::RIFLEMAN };
        let post = posts.get(seat as usize).copied();
        people.push(make_soldier(commands, out, p, place, yaw, team, look, |t| (t.ride, t.seat, t.post) = (Some(car), seat, post)));
    }
    p.hunt.count(crew);
    let ride = Ride {
        kind,
        doing: Doing::Fight,
        number: p.hunt.vehicles,
        crew: people,
        go: drive::Follower::new(facts.drive),
        order: drive::Order::default(),
        speed: 0.0,
        out: stands,
        since: now,
        stands,
        goal: at,
        planned_at: 0.0,
        noise_at: 0.0,
        ended_at: None,
        left_at: 0.0,
        knocked: None,
        push_until: 0.0,
        pushed_at: 0.0,
        sees: false,
        look_at: 0.0,
        warned: None,
        aim: guns::Aim::default(),
        bursts: guns::Bursts::default(),
        cannon: guns::Cannon::default(),
    };
    commands.entity(car).try_insert((ride, ArmyVehicle { kind, yaw: 0.0, pitch: 0.0, armour: facts.armour }));
    car
}

/// Where to stand to get in on a seat. The driver's door is on the left.
fn door(kind: Kind, plan: &Plan, seat: u8) -> Vec2 {
    let facts = kind.facts();
    let side = if seat.is_multiple_of(2) { -1.0 } else { 1.0 };
    let along = facts.seats[seat as usize % 4].z;
    plan.at + crate::right(plan.yaw) * side * (facts.size.x / 2.0 + 0.65) + crate::ahead(plan.yaw) * along
}

/// Whether a vehicle fits there, free of walls and others, where the player cannot see it appear.
fn vacant(p: &Army, solids: &Solids, view: (Vec3, Vec3), at: Vec2, yaw: f32, kind: Kind) -> bool {
    hindrance(p, solids, view, at, yaw, kind).is_none()
}

/// What keeps a vehicle from appearing there.
fn hindrance(p: &Army, solids: &Solids, view: (Vec3, Vec3), at: Vec2, yaw: f32, kind: Kind) -> Option<&'static str> {
    let half = Vec2::new(kind.facts().size.x, kind.facts().size.z) / 2.0 + 0.1;
    if crate::in_picture(view.0, view.1, at, 300.0) {
        Some("in the picture")
    } else if p.cars.iter().any(|c| c.plan.at.distance(at) <= 9.0) {
        Some("cars")
    } else if p.folk.iter().any(|f| f.car.is_none() && flat(f.at).distance(at) <= 4.0) {
        Some("people")
    } else {
        solids.rect_contact(at, crate::ahead(yaw), half, 0.35, 1.5).map(|_| "walls or trees")
    }
}

/// Reads the graph once, and takes a picture of everybody for this frame's systems.
fn observe(
    town: Res<Town>,
    hides: Res<wants::Concealed>,
    mut army: ResMut<Army>,
    mut out: Out,
    people: Query<(Entity, &Body, &Person, Has<Dead>, Option<&Seated>, Option<&Act>, Has<Player>, Has<Shines>)>,
    cars: Query<(Entity, &Body), With<Vehicle>>,
) {
    let p = &mut *army;
    if !p.loaded {
        p.loaded = true;
        let text = oc_platform::fs::read_to_string(town.folder.join("graph.json")).map_err(|e| e.to_string());
        match text.and_then(|t| roads::Roads::parse(&t)) {
            Ok(roads) => p.roads = roads,
            Err(e) => warn!("no roads for the army: {e}"),
        }
        p.has_depot = p.roads.nearest(p.depot.road, None, true).is_some_and(|s| s.off < 6.0);
        if p.has_depot {
            out.blocks("depot", p.depot.blocks.iter().map(piece));
        }
    }
    p.cars.clear();
    p.cars.extend(cars.iter().map(|(who, body)| CarSeen {
        who,
        plan: Plan { at: flat(body.at), yaw: body.yaw, half: Vec2::new(body.half.x, body.half.z) },
        velocity: flat(body.velocity),
        y: body.at.y,
        height: body.half.y * 2.0,
    }));
    p.folk.clear();
    p.mark = None;
    for (who, body, person, dead, seated, act, player, shines) in &people {
        // Somebody in a car is where the car is.
        let car = seated.map(|s| s.car);
        let ride = car.and_then(|c| cars.get(c).ok()).map_or(body, |c| c.1);
        p.folk.push(Folk { who, at: ride.at, role: person.role, dead, car });
        if player {
            let gave_up = act.is_some_and(|a| matches!(a, Act::HandsUp | Act::Cuffed));
            p.mark = Some(Mark { who, at: ride.at, velocity: flat(ride.velocity), car, gave_up, dead, hides: *hides, shines });
        }
    }
}

/// From 0 by day to 1 at night.
fn dark(clock: &Clock) -> f32 {
    (((clock.hour - 12.0).abs() - 6.5) / 2.0).clamp(0.0, 1.0)
}
