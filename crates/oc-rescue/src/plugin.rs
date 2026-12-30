//! Joins the rules to the game through `oc-contract`.

mod care;
mod crew;
mod haul;
mod hose;
mod passers;
mod see;
#[cfg(test)]
mod tests;
mod units;

use crate::{
    Plan,
    calls::{Calls, Need},
    care::Cause,
    danger::Danger,
    drive, flat, nav, park, passing, roads,
    service::{Kind, Service, Watch},
    trailer,
    wants::{self, RescueVehicle},
    water::Blaze,
};
use bevy::{ecs::system::SystemParam, platform::collections::HashMap, prelude::*};
use oc_city::collide::World as Solids;
use oc_contract::{
    Alarm, Blips, Dice, Effect, Fx, GetIn, GetOut, GiveWeapon, Keeper, MakeCar, MakePerson, Motion, Pay, Phase, PlaySound, Prompt, Release,
    Role, Say, Spoken, Town, Wanted,
};

/// The name in `Owner`.
pub const RESCUE: &str = "rescue";
const PEOPLE: &str = "people";
const POLICE: &str = "police";
const VEHICLES: &str = "vehicles";
const TRAFFIC: &str = "traffic";
/// Whom others let go when they died, or who has no owner.
const CORE: &str = "core";
/// Those of others whom medics may take care of: drivers, dog walkers, and whom somebody let go.
const LENT: [&str; 3] = [CORE, TRAFFIC, "animals"];

/// Add it once core has registered the contract's messages. Its order among the other systems' plugins does not matter.
pub struct RescuePlugin;

impl Plugin for RescuePlugin {
    fn build(&self, app: &mut App) {
        let think = (
            see::observe,
            see::notice,
            units::dispatch,
            units::plan,
            (care::work, hose::work, haul::work),
            haul::fetches,
            crew::act,
            crew::duty_medic,
            crew::treat,
        );
        app.init_resource::<Rescue>()
            .init_resource::<wants::Fronts>()
            .init_resource::<Wanted>()
            .init_resource::<Prompt>()
            .init_resource::<Blips>()
            .add_message::<wants::Phoned>()
            .add_message::<wants::PhoneStopped>()
            .add_message::<wants::Water>()
            .add_message::<wants::Shove>()
            .add_message::<wants::StepAside>()
            .add_message::<wants::Fetches>()
            .add_message::<wants::News>()
            .add_message::<wants::Cared>()
            .add_message::<wants::HoldRear>()
            .add_systems(
                Update,
                (
                    think.chain().in_set(Phase::Think),
                    units::roll.in_set(Phase::Move),
                    (see::hear, see::callers, passers::watch).in_set(Phase::React),
                    see::fires.in_set(Phase::Show),
                )
                    .run_if(resource_exists::<Town>),
            );
    }
}

#[derive(Clone, Copy, Debug)]
struct Folk {
    who: Entity,
    /// Where they are, or where their body lies.
    at: Vec3,
    role: Role,
    dead: bool,
    car: Option<Entity>,
    limp: bool,
    owner: &'static str,
    player: bool,
}

impl Folk {
    /// Whether medics may take care of them: passers-by, drivers and officers, but nobody whom another system still needs.
    fn anyones(&self) -> bool {
        matches!(self.owner, PEOPLE | POLICE | RESCUE) || self.role == Role::Civilian && LENT.contains(&self.owner)
    }
    /// They lie in the open, or sit in a car of the street, out of which one can lift them.
    fn in_reach(&self, cars: &[CarSeen]) -> bool {
        let opens =
            |c: &CarSeen| c.keeper != Keeper::Player && !c.wreck && !c.on_fire && !c.lies && matches!(c.owner, CORE | TRAFFIC | VEHICLES);
        self.car.is_none_or(|car| cars.iter().any(|c| c.who == car && opens(c)))
    }
}

#[derive(Clone, Copy, Debug)]
struct CarSeen {
    who: Entity,
    plan: Plan,
    y: f32,
    velocity: Vec2,
    keeper: Keeper,
    owner: &'static str,
    empty: bool,
    wreck: bool,
    on_fire: bool,
    off_road: bool,
    /// On its side or roof.
    lies: bool,
}

/// How somebody died, as long as they lie there.
#[derive(Clone, Copy, Debug)]
struct Fallen {
    cause: Cause,
    since: f64,
}

/// Somebody attacked one of ours, or one of them died.
#[derive(Clone, Copy, Debug)]
struct Attacked {
    /// Their vehicle, or the medic at the hospital door.
    unit: Entity,
    by: Option<Entity>,
    at: Vec2,
    now: f64,
}
/// So many seconds after the last blow or shot they are afraid.
const FEAR: f64 = 20.0;
/// No more than so many attacks are kept in mind.
const ATTACKS: usize = 8;

/// Somebody alive with a [`wants::Patient`] on them.
#[derive(Clone, Copy, Debug)]
struct Asked {
    who: Entity,
    /// Since when no ambulance is on its way to them.
    since: f64,
    /// The last word about them is said.
    over: bool,
}

/// An empty car that stands somewhere.
#[derive(Clone, Copy, Debug)]
struct Standing {
    at: Vec2,
    since: f64,
    /// Whether that is in a lane, once somebody has looked.
    in_lane: Option<bool>,
    seen: f64,
}

#[derive(Resource)]
struct Rescue {
    roads: roads::Roads,
    /// Kerbside parking.
    strips: Vec<(Vec2, Vec2)>,
    /// The grounds of built plots: no parking there.
    held: oc_contract::Cleared,
    loaded: bool,
    dice: Dice,
    calls: Calls,
    danger: Danger,
    service: Service,
    folk: Vec<Folk>,
    cars: Vec<CarSeen>,
    /// Vehicles of ours that are about, also lost ones.
    out: usize,
    look_at: f64,
    scan_at: f64,
    fallen: HashMap<Entity, Fallen>,
    asked: Vec<Asked>,
    blazes: HashMap<Entity, Blaze>,
    standing: HashMap<Entity, Standing>,
    /// Things of ours that nobody uses any more: they go when nobody looks.
    litter: Vec<Entity>,
    /// Vehicles of ours that were given up: cars of the street like others, but they go when nobody looks.
    left: Vec<Entity>,
    attacks: Vec<Attacked>,
    /// Since when somebody stands in the jet, so that each is pushed once.
    hosed: Vec<(Entity, f64)>,
    flame_at: f64,
    news_at: Option<f64>,
    number: u32,
}
impl Default for Rescue {
    fn default() -> Rescue {
        Rescue {
            roads: roads::Roads::default(),
            strips: vec![],
            held: oc_contract::Cleared::default(),
            loaded: false,
            dice: Dice(0x0A1D_F1E5),
            calls: Calls::default(),
            danger: Danger::default(),
            service: Service::default(),
            folk: vec![],
            cars: vec![],
            out: 0,
            look_at: 0.0,
            scan_at: 0.0,
            fallen: HashMap::default(),
            asked: vec![],
            blazes: HashMap::default(),
            standing: HashMap::default(),
            litter: vec![],
            left: vec![],
            attacks: vec![],
            hosed: vec![],
            flame_at: 0.0,
            news_at: None,
            number: 0,
        }
    }
}
impl Rescue {
    fn person(&self, who: Entity) -> Option<&Folk> {
        self.folk.iter().find(|f| f.who == who)
    }
    fn alive(&self, who: Entity) -> bool {
        self.person(who).is_some_and(|f| !f.dead)
    }
    /// Officers wait for medics for them.
    fn asked(&self, who: Entity) -> bool {
        self.asked.iter().any(|a| a.who == who && !a.over)
    }
    /// They have what they needed, or are on the stretcher.
    fn settled(&mut self, who: Entity) {
        self.asked.iter_mut().filter(|a| a.who == who).for_each(|a| a.over = true);
        self.calls.forget(who.to_bits(), Need::Medic);
    }
    fn car(&self, who: Entity) -> Option<&CarSeen> {
        self.cars.iter().find(|c| c.who == who)
    }
    fn player(&self) -> Option<&Folk> {
        self.folk.iter().find(|f| f.player)
    }
    /// Whom or what the crew of this vehicle runs from: where the attacker is now, or where it happened.
    fn threat(&self, unit: Entity, now: f64) -> Option<Vec2> {
        let a = self.attacks.iter().rev().find(|a| a.unit == unit && (0.0..FEAR).contains(&(now - a.now)))?;
        let by = a.by.and_then(|by| self.person(by)).filter(|f| !f.dead);
        Some(by.map_or(a.at, |f| flat(f.at)))
    }
    /// A wreck or a car that burns now.
    fn burns(&self, car: Entity) -> bool {
        self.car(car).is_some_and(|c| c.on_fire) || self.blazes.get(&car).is_some_and(|b| !b.out)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Duty {
    /// To where they are needed, or to wait outside.
    Go,
    /// The crew is out.
    Work,
    /// The crew gets in.
    Pack,
    /// Away, until nobody sees it go.
    Leave,
    /// Stolen, wrecked or without a crew.
    Lost,
}

#[derive(Clone, Copy, Debug)]
struct Job {
    who: Entity,
    at: Vec3,
}

/// What hangs on the cable of the tow truck.
#[derive(Clone, Debug)]
struct Tow {
    car: Entity,
    cable: Entity,
    winch: trailer::Winch,
    /// The end that is being pulled.
    end: Vec2,
    /// It hangs behind the truck, ready to go.
    settled: bool,
    /// Something is in its way since then.
    held: bool,
}
impl Tow {
    /// The end at the hook is the front.
    fn nose(&self) -> bool {
        !self.winch.nose
    }
}

#[derive(Clone, Debug, Default)]
enum Work {
    #[default]
    None,
    Care(care::Care),
    Hose(hose::Hose),
    Haul(haul::Haul),
}

/// On one of our vehicles.
#[derive(Component)]
struct Unit {
    kind: &'static Kind,
    number: u32,
    duty: Duty,
    /// When `duty` last changed.
    since: f64,
    job: Option<Job>,
    crew: Vec<Entity>,
    watch: Watch,
    /// It waits outside until it is safe.
    waits: bool,
    /// Its crew was attacked: they get away, and whoever needs them waits for others.
    flees: bool,
    work: Work,
    /// Patients in the ambulance.
    carried: u8,
    tow: Option<Tow>,
    kit: Option<hose::Kit>,
    go: drive::Follower,
    order: drive::Order,
    speed: f32,
    goal: Vec2,
    planned_at: f64,
    park: Option<park::Place>,
    park_at: f64,
    noise_at: f64,
    free_since: f64,
    /// It gets no further and drives to the kerb since then: only there its crew gets out.
    aside: Option<f64>,
    /// Meanwhile it was in a junction, and drives on to beyond it first.
    crosses: bool,
    /// Its crew got out where it could not get on, not where it wanted to stop.
    on_foot: bool,
    /// Who gets past it while it stands.
    others: Option<passing::Stood>,
    /// Seconds it has stood on its way there.
    stood: f32,
    /// Seconds and metres driven since the log last looked how it gets on.
    leg: (f32, f32),
    /// Where it found no way through on this errand.
    shut: Vec<Vec2>,
    /// The truck found no room to pull from where it stood, and goes past what it fetches to its other side.
    beyond: bool,
}
impl Unit {
    fn set(&mut self, duty: Duty, now: f64) {
        let Watch { driven, waited, worked } = self.watch;
        info!("{now:.1} {}: {duty:?} after {driven:.0} s under way, {waited:.0} s outside, {worked:.0} s at work", self.kind.model);
        (self.duty, self.since) = (duty, now);
    }
    /// The way there is looked for anew, to the other side.
    fn goes_beyond(&mut self) {
        (self.beyond, self.park, self.planned_at) = (true, None, 0.0);
        self.go.set(roads::Path::default());
        self.go.fresh();
    }
    /// It stands where it wanted to stop.
    fn parked(&self) -> bool {
        self.speed.abs() < 0.6 && self.park.is_some_and(|q| self.go.s > q.s - 2.5)
    }
    /// The first two of the crew who can work; one alone does both parts.
    fn hands(&self, r: &Rescue) -> Option<[Entity; 2]> {
        let able = |w: &&Entity| r.person(**w).is_some_and(|f| !f.dead);
        let first = *self.crew.iter().find(able)?;
        Some([first, self.crew.iter().rev().find(able).copied().unwrap_or(first)])
    }
}

/// What one of a crew does while they are out.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Task {
    #[default]
    Stand,
    Go {
        to: Vec2,
        run: bool,
    },
    /// Works at a place on their knees, turned to something.
    Kneel {
        to: Vec2,
        facing: Vec2,
    },
    /// Stands at a place and handles something there.
    Handle {
        to: Vec2,
        facing: Vec2,
    },
}
/// On everybody of a crew.
#[derive(Component)]
struct Hand {
    unit: Entity,
    seat: u8,
    task: Task,
    walker: nav::Walker,
    /// The next request to core, so that it is not asked every frame.
    ask_at: f64,
    dead_since: Option<f64>,
}

/// Everything we say to other systems.
#[derive(SystemParam)]
struct Out<'w> {
    make_person: MessageWriter<'w, MakePerson>,
    make_car: MessageWriter<'w, MakeCar>,
    get_in: MessageWriter<'w, GetIn>,
    get_out: MessageWriter<'w, GetOut>,
    release: MessageWriter<'w, Release>,
    give: MessageWriter<'w, GiveWeapon>,
    pay: MessageWriter<'w, Pay>,
    say: MessageWriter<'w, Say>,
    sound: MessageWriter<'w, PlaySound>,
    effect: MessageWriter<'w, Effect>,
    alarm: MessageWriter<'w, Alarm>,
    water: MessageWriter<'w, wants::Water>,
    shove: MessageWriter<'w, wants::Shove>,
    aside: MessageWriter<'w, wants::StepAside>,
    news: MessageWriter<'w, wants::News>,
    cared: MessageWriter<'w, wants::Cared>,
    rear: MessageWriter<'w, wants::HoldRear>,
}
impl Out<'_> {
    fn says(&mut self, who: &str, text: &str) {
        self.say.write(Say { who: who.into(), text: text.into(), seconds: 3.0, kind: Spoken::Street });
    }
    fn aid(&mut self, who: Entity, what: wants::Aid) {
        info!("medics for somebody in custody: {what:?}");
        self.cared.write(wants::Cared { who, what });
    }
    fn noise(&mut self, name: &str, at: Vec3) {
        self.sound.write(PlaySound { name: name.into(), at: Some(at), volume: 1.0, pitch: 1.0 });
    }
    fn fx(&mut self, kind: Fx, at: Vec3, way: Vec3, size: f32) {
        self.effect.write(Effect { kind, at, way, size });
    }
}

/// The ground as a point in the world.
fn upon(solids: &Solids, p: Vec2, near: f32) -> Vec3 {
    Vec3::new(p.x, solids.ground(p, near + 0.6, 0.0), p.y)
}

/// Whether nothing solid is between two points.
fn line(solids: &Solids, from: Vec3, to: Vec3) -> bool {
    let way = to - from;
    let far = way.length();
    far < 0.4 || solids.sweep(from, way / far, far, 0.05) >= far - 0.35
}

/// Makes a vehicle with its whole crew, on the way to `job`.
fn make_unit(commands: &mut Commands, out: &mut Out, r: &mut Rescue, kind: &'static Kind, at: Vec2, yaw: f32, job: Job, now: f64) {
    let car = commands.spawn_empty().id();
    r.number += 1;
    out.make_car.write(MakeCar {
        entity: car,
        owner: RESCUE,
        model: kind.model.into(),
        paint: kind.paint,
        keeper: Keeper::Civilian,
        at: Vec3::new(at.x, 0.0, at.y),
        yaw,
        motion: Motion::Guided,
    });
    let role = match kind.need {
        Need::Medic => Role::Medic,
        Need::Fire => Role::Firefighter,
        Need::Tow => Role::Civilian,
    };
    let plan = Plan { at, yaw, half: kind.half };
    let mut crew = vec![];
    for seat in 0..kind.crew {
        let who = commands.spawn_empty().id();
        let door = crew::door(&plan, kind, seat);
        let stand = Vec3::new(door.x, 0.0, door.y);
        out.make_person.write(MakePerson { entity: who, owner: RESCUE, role, seed: r.dice.roll(), at: stand, yaw });
        let hand = Hand { unit: car, seat, task: Task::Stand, walker: nav::Walker::default(), ask_at: 0.0, dead_since: None };
        commands.entity(who).try_insert(hand);
        crew.push(who);
    }
    let unit = Unit {
        kind,
        number: r.number,
        duty: Duty::Go,
        since: now,
        job: Some(job),
        crew,
        watch: Watch::default(),
        waits: false,
        flees: false,
        work: Work::None,
        carried: 0,
        tow: None,
        kit: None,
        go: drive::Follower::new(kind.wide),
        order: drive::Order::default(),
        speed: 0.0,
        goal: at,
        planned_at: 0.0,
        park: None,
        park_at: 0.0,
        noise_at: 0.0,
        free_since: f64::NEG_INFINITY,
        aside: None,
        crosses: false,
        on_foot: false,
        others: None,
        stood: 0.0,
        leg: (0.0, 0.0),
        shut: vec![],
        beyond: false,
    };
    commands.entity(car).try_insert((unit, RescueVehicle(kind.need)));
}

/// The work stops where it is: what lies about stays until nobody looks, and the patient is the crowd's again.
fn drop_work(commands: &mut Commands, out: &mut Out, r: &mut Rescue, unit: &mut Unit) {
    match std::mem::take(&mut unit.work) {
        Work::Care(care) => care.stop(out, r),
        Work::None | Work::Hose(_) | Work::Haul(_) => {}
    }
    if let Some(kit) = unit.kit.take() {
        kit.away(commands);
    }
    if unit.tow.as_ref().is_some_and(|t| !t.settled) {
        unhook(commands, out, r, unit);
    }
}

/// Lets go of what hangs on the truck: it is a car of the street again.
fn unhook(commands: &mut Commands, out: &mut Out, r: &Rescue, unit: &mut Unit) {
    if let Some(tow) = unit.tow.take() {
        commands.entity(tow.cable).try_despawn();
        // Not when somebody has taken it for themselves.
        if r.car(tow.car).is_some_and(|c| c.owner == RESCUE) {
            commands.entity(tow.car).try_insert(Motion::Free);
            out.release.write(Release { entity: tow.car, to: VEHICLES });
        }
    }
}

/// The place of a person, seen from above.
fn spot(r: &Rescue, who: Entity) -> Option<Vec2> {
    r.person(who).map(|f| flat(f.at))
}
