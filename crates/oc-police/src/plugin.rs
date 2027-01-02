//! Joins the rules to the game through `oc-contract`.

// A system's queries are its types.
#![allow(clippy::type_complexity)]

mod air;
mod boats;
mod course;
mod doors;
mod extras;
mod junction;
mod know;
mod officers;
mod stops;
mod storeys;
mod tactics;
mod talk;
#[cfg(test)]
mod tests;
mod units;

use crate::{
    Plan,
    course::Deed,
    crimes::Loot,
    drive, flat,
    force::{self, Dispatcher},
    hide, nav, officer, park, perch, roadblock, roads,
    sight::{Crowns, Eye, Sighting},
    walks,
    wanted::{CarLook, Level, Suspect},
    wants::{self, PlayerHeld, RedLanes},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_city::collide::{QUAY, World as Solids};
use oc_contract::{
    Act, Alarm, Attack, Body, Clock, Crime, Cue, Dead, Dice, Effect, Fired, Fx, GetIn, GetOut, GiveWeapon, Held, Hint, Hurt, Keeper,
    MakeCar, MakePerson, Motion, Notice, OffRoad, Owner, Pay, Person, Phase, PlaySound, Player, Pressed, Role, Say, Seated, Setback,
    Shines, Spoken, Teleport, Town, Utter, Vehicle, Wanted,
};

/// The name in `Owner`.
pub const POLICE: &str = "police";
const CAR: &str = "police_saloon";
const HEAVY_CAR: &str = "tolvan_box";
const PAINT: u32 = 0x1C2642;
/// The road class of an alley. The pavement runs straight across its mouth, so nobody waits there.
const ALLEY: u8 = 4;

/// Add it once core has registered the contract's messages. Its order among the other systems' plugins does not matter.
pub struct PolicePlugin;

impl Plugin for PolicePlugin {
    fn build(&self, app: &mut App) {
        let think = (
            observe,
            know::callers,
            know::look,
            know::tick,
            stops::stops,
            course::rounds,
            units::dispatch,
            units::plan,
            storeys::plan,
            officers::act,
            officers::crouch,
            officers::cuff,
            course::step,
            extras::roadblock,
            air::helicopter,
            boats::boats,
        );
        app.init_resource::<Wanted>()
            .init_resource::<PlayerHeld>()
            .init_resource::<wants::CarOnly>()
            .init_resource::<RedLanes>()
            .init_resource::<wants::Concealed>()
            .init_resource::<wants::Appearance>()
            .init_resource::<wants::ArmyFront>()
            .init_resource::<wants::Smokes>()
            .init_resource::<Police>()
            .init_resource::<wants::Watch>()
            .init_resource::<wants::NoStops>()
            .init_resource::<wants::SendAir>()
            .init_resource::<wants::HandsOff>()
            .init_resource::<wants::Unseen>()
            .init_resource::<wants::StopLines>()
            .init_resource::<wants::WalkSigns>()
            .init_resource::<wants::Rehearsal>()
            .init_resource::<wants::Cases>()
            .init_resource::<wants::Lifts>()
            .add_message::<oc_contract::Rocket>()
            .init_resource::<oc_contract::Aircraft>()
            .add_message::<wants::WalkOn>()
            .add_message::<wants::HoldCar>()
            .add_message::<wants::HoldDoor>()
            .add_message::<wants::Medics>()
            .add_message::<Utter>()
            .add_message::<wants::BrokeRule>()
            .add_message::<Pay>()
            .add_message::<Hint>()
            .add_message::<oc_contract::ArrestWish>()
            .add_message::<oc_contract::ArrestEnd>()
            .add_message::<oc_contract::TakeOver>()
            .add_message::<oc_contract::Bribed>()
            .add_systems(Update, officers::paid_off.in_set(Phase::Think).before(officers::act).run_if(resource_exists::<Town>))
            .add_systems(Update, (arrest_wish, arrest_end, take_over).in_set(Phase::Think))
            .add_message::<wants::Report>()
            .add_message::<wants::ReportStopped>()
            .add_message::<wants::ClearStars>()
            .add_message::<wants::SetStars>()
            .add_message::<wants::Traced>()
            .add_message::<wants::Decoy>()
            .add_message::<wants::Pictured>()
            .add_message::<wants::Spotted>()
            .add_message::<wants::Cuffed>()
            .add_message::<wants::Arrested>()
            .add_message::<wants::Learned>()
            .add_message::<wants::Spiked>()
            .add_message::<wants::HitCar>()
            .add_systems(
                Update,
                (
                    think.chain().in_set(Phase::Think),
                    units::roll.in_set(Phase::Move),
                    (know::hear, air::hits, officers::pose, talk::talk).chain().in_set(Phase::React),
                    (extras::blips, know::tell).in_set(Phase::Show),
                )
                    .run_if(resource_exists::<Town>),
            );
        app.add_plugins(tactics::TacticsPlugin);
    }
}

/// The player as they really are. Officers use it only for what is in their view.
#[derive(Clone, Debug)]
struct Mark {
    who: Entity,
    at: Vec3,
    velocity: Vec2,
    car: Option<Entity>,
    look: Option<CarLook>,
    armed: bool,
    aiming: bool,
    gave_up: bool,
    dead: bool,
    /// High over the ground, or on or in water too deep to stand in.
    flies: bool,
    swims: bool,
    /// Under water, and in a house, if it is one with a door for officers.
    dives: bool,
    indoors: bool,
    house: Option<hide::House>,
    wears: Option<wants::Clothes>,
    /// The lamp on their gun burns.
    shines: bool,
}
impl Mark {
    /// A driver on the road, for roadblocks and spikes.
    fn drives(&self) -> bool {
        self.car.is_some() && !self.flies && !self.swims
    }
    fn suspect(&self) -> Suspect {
        // Through a car's window nobody sees what somebody wears.
        let wears = self.wears.filter(|_| self.car.is_none());
        let heading = (self.velocity.length() > 1.5).then(|| crate::yaw_of(self.velocity));
        Suspect { at: self.at, heading, car: self.look.clone(), wears }
    }
}

#[derive(Clone, Copy, Debug)]
struct Folk {
    who: Entity,
    at: Vec3,
    velocity: Vec2,
    role: Role,
    dead: bool,
    car: Option<Entity>,
}

#[derive(Clone, Copy, Debug)]
struct CarSeen {
    who: Entity,
    plan: Plan,
    /// The ground under it, and how high its roof is over that.
    y: f32,
    high: f32,
    velocity: Vec2,
    keeper: Keeper,
    /// Nobody is at the wheel, and nobody drives it unseen either: it was left there.
    empty: bool,
    /// It will blow up soon.
    burns: bool,
    /// One of our own with its crew in it that stands in the traffic, and drives on when that does.
    drives_on: bool,
    /// Its front doors, when it is one of ours.
    doors: [Option<wants::Shield>; 2],
}

/// Somebody else than the player with whom the police have to do, from the report until it is all over.
#[derive(Clone, Debug)]
struct Case {
    who: Entity,
    deed: Deed,
    /// An officer saw it done.
    saw: bool,
    armed: bool,
    at: Vec3,
    seen_at: f64,
    shot_at: f64,
    /// What officers further off called last.
    told: &'static str,
    /// When to ask traffic again to leave their car where it is.
    hold_at: f64,
    /// Since an officer is there: how far it has come.
    course: Option<course::Course>,
}
impl Case {
    fn new(who: Entity, deed: Deed, saw: bool, at: Vec3, now: f64) -> Case {
        Case { who, deed, saw, armed: false, at, seen_at: now, shot_at: f64::NEG_INFINITY, told: "", hold_at: 0.0, course: None }
    }
}
/// A call about a criminal.
#[derive(Clone, Copy, Debug)]
struct Tip {
    who: Entity,
    crime: Crime,
    /// When it was done, and when the call is over.
    done: f64,
    lands: f64,
}
#[derive(Clone, Copy, Debug)]
struct Arrest {
    by: Entity,
    struggle: officer::Struggle,
}
#[derive(Clone, Debug)]
struct Standing {
    plan: roadblock::Block,
    since: f64,
    strip: Entity,
    cars: Vec<Entity>,
}

#[derive(Resource)]
struct Police {
    roads: roads::Roads,
    /// Pavements and crossings.
    walks: walks::Walks,
    /// Kerbside parking.
    strips: Vec<(Vec2, Vec2)>,
    /// The grounds of built plots: no parking there.
    held: oc_contract::Cleared,
    loaded: bool,
    dice: Dice,
    level: Level,
    force: Dispatcher,
    mark: Option<Mark>,
    folk: Vec<Folk>,
    cars: Vec<CarSeen>,
    /// The suspect attacked the police with a weapon: they shoot whatever the stars say.
    hostile: bool,
    shot_at: f64,
    /// What the suspect stole last.
    loot: Loot,
    surrender: bool,
    /// They gave up out of reach and are coming down.
    descent: Option<perch::Descent>,
    arrest: Option<Arrest>,
    /// Since when the cuffs are on.
    busted: Option<f64>,
    no_grab_until: f64,
    /// As `HandsOff` was set in this frame.
    hands_off: bool,
    /// The player was just dead or in cuffs: nobody shouts at them or offers anything.
    quiet_until: f64,
    talk: talk::Talk,
    honks: know::Honks,
    cases: Vec<Case>,
    tips: Vec<Tip>,
    /// Whose case is over, and since when: what they did before that is dealt with, whoever still calls about it.
    closed: Vec<(Entity, f64)>,
    /// The suspect stands out of reach, and who climbs up to them.
    perch: perch::Perch,
    climber: Option<Entity>,
    /// Where officers step aside to, so that no two go to the same place.
    asides: Vec<(Entity, Vec2)>,
    blocks: Vec<Standing>,
    blocks_made: u32,
    next_block: f64,
    /// Helicopters that came in this hunt, and when the next one may.
    helis: u32,
    heli_at: Option<f64>,
    /// The one that a story called is there or on its way.
    air_came: bool,
    /// Patrol boats that came in this hunt, and when the next one may.
    boats: u32,
    boat_at: Option<f64>,
    /// One of them lies beside the suspect.
    alongside: bool,
    /// The crew up there sees the suspect right now.
    from_above: bool,
    crowns: Crowns,
    /// Until then the word of others counts that they see the suspect.
    told_until: f64,
    hiding: hide::Hiding,
    storeys: storeys::Storeys,
    /// Where soldiers fight.
    fronts: Vec<(Vec2, f32)>,
    smokes: Vec<(Vec3, f32)>,
    spiked: Vec<Entity>,
    next_patrol: f64,
    next_try: f64,
    next_shout: f64,
    /// Numbers for units and officers.
    units: u32,
    count: u32,
    tactics: tactics::Tactics,
    stops: stops::Stops,
    rounds: course::Rounds,
}
impl Default for Police {
    fn default() -> Police {
        Police {
            roads: roads::Roads::default(),
            walks: walks::Walks::default(),
            strips: vec![],
            held: oc_contract::Cleared::default(),
            loaded: false,
            dice: Dice(0x9011CE),
            level: Level::default(),
            force: Dispatcher::default(),
            mark: None,
            folk: vec![],
            cars: vec![],
            hostile: false,
            shot_at: f64::NEG_INFINITY,
            loot: Loot::Car,
            surrender: false,
            descent: None,
            arrest: None,
            busted: None,
            no_grab_until: 0.0,
            hands_off: false,
            quiet_until: 0.0,
            talk: talk::Talk::default(),
            honks: know::Honks::default(),
            cases: vec![],
            tips: vec![],
            closed: vec![],
            perch: perch::Perch::default(),
            climber: None,
            asides: vec![],
            blocks: vec![],
            blocks_made: 0,
            next_block: 0.0,
            helis: 0,
            heli_at: None,
            air_came: false,
            boats: 0,
            boat_at: None,
            alongside: false,
            from_above: false,
            crowns: Crowns::default(),
            told_until: 0.0,
            hiding: hide::Hiding::default(),
            storeys: storeys::Storeys::default(),
            fronts: vec![],
            smokes: vec![],
            spiked: vec![],
            next_patrol: 0.0,
            next_try: 0.0,
            next_shout: 0.0,
            units: 0,
            count: 0,
            tactics: tactics::Tactics::default(),
            stops: stops::Stops::default(),
            rounds: course::Rounds::default(),
        }
    }
}
impl Police {
    fn person(&self, who: Entity) -> Option<&Folk> {
        self.folk.iter().find(|f| f.who == who)
    }
    fn alive(&self, who: Entity) -> bool {
        self.person(who).is_some_and(|f| !f.dead)
    }
    fn car(&self, who: Entity) -> Option<&CarSeen> {
        self.cars.iter().find(|c| c.who == who)
    }
    /// The hunt is over, however it ended.
    fn stand_down(&mut self) {
        self.level.clear();
        (self.hostile, self.surrender, self.arrest, self.busted) = (false, false, None, None);
        (self.blocks_made, self.helis, self.heli_at, self.from_above) = (0, 0, None, false);
        (self.boats, self.boat_at) = (0, None);
        self.spiked.clear();
        (self.perch, self.climber, self.descent) = (perch::Perch::default(), None, None);
        self.hiding = hide::Hiding::default();
        self.tactics.stand_down();
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Duty {
    Patrol,
    /// After the player.
    Respond,
    /// After a criminal, or speaks to somebody.
    Case(Entity),
    /// Comes for somebody in cuffs, and takes them away.
    Fetch(Entity),
    Haul(Entity),
    /// Stops the player for how they drove; see `stops`.
    Stop,
    /// Stands across the road.
    Block,
    /// Done: the crew gets in and the car drives away.
    Leave,
    /// Stolen or wrecked.
    Lost,
}

/// On a police car.
#[derive(Component)]
struct Unit {
    number: u32,
    duty: Duty,
    /// Everybody who came in it, also the dead. Nobody is ever added.
    crew: Vec<Entity>,
    go: drive::Follower,
    order: drive::Order,
    speed: f32,
    /// The crew is, or should be, out on foot.
    out: bool,
    /// Lost only because it lies on its side or roof: with the same crew it works again when it stands.
    tipped: bool,
    /// When `out` last changed.
    since: f64,
    goal: Vec2,
    planned_at: f64,
    /// Where on its path it is going to stop, and when to look for such a place again.
    park: Option<park::Place>,
    park_at: f64,
    /// It waits this much further outside the army's fight, as there was no place.
    further: f32,
    /// How it gets on by car towards the place it is sent to.
    onset: units::Onset,
    /// How far from the errand the crew got out.
    left_at: f32,
    /// Where it searches, and until when.
    search: Option<(Vec2, f64)>,
    eye: Sighting,
    clear: bool,
    look_at: f64,
    noise_at: f64,
    /// Seconds it has waited at a green light for room in the junction.
    held: f32,
    free_since: f64,
    stand: junction::Stand,
    /// Metres it stops earlier than it would like, not to stand in a junction.
    earlier: f32,
    /// There was no room to turn round in the street: until then it looks for a way that goes on.
    onward: f64,
    /// Where the laundry raid handed it over to the police, until it has come 60 m from there (logged once).
    handed_at: Option<Vec2>,
    /// When it was handed over, and whether its first 20 s were logged (how far it got).
    handed_since: f64,
    handed_20: bool,
    /// When a "stands still" line was last logged for this car (logging only).
    stood_log: f64,
    /// Whether the "moves off" line was logged for this car (logging only).
    moved_logged: bool,
}

/// Nobody is led further than this to a car that came for them.
const COLLECTS: f32 = 40.0;

impl Unit {
    /// It stands where it wanted to stop.
    fn parked(&self) -> bool {
        self.speed.abs() < 0.6 && self.park.is_some_and(|q| self.go.s > q.s - 2.5)
    }
    /// It has not got where it is going to stay, and its crew is in it.
    fn drives_on(&self) -> bool {
        !self.out && !self.parked() && !matches!(self.duty, Duty::Lost | Duty::Block) && self.go.left() > units::STAND_OFF + 3.0
    }
    /// It has come for somebody in handcuffs at `who`, and stands near enough and in nobody's way: never in a junction, in a queue or
    /// where it shuts the street.
    fn collects(&self, p: &Police, me: Entity, car: &Plan, who: Vec2) -> bool {
        let rests = self.parked() || self.go.path.length() > 0.0 && (self.go.left() < units::STAND_OFF + 3.0 || self.go.tried());
        let near = self.speed.abs() < 0.6 && rests && self.stand.leaves.is_none() && car.at.distance(who) < COLLECTS;
        near && !p.roads.junction(car) && !junction::shuts(p, me, self.duty, car)
    }
}

/// A place to the side with a clear line of fire.
#[derive(Clone, Copy, Debug)]
struct Aside {
    to: Vec2,
    /// Where the suspect was then.
    from: Vec2,
    since: f64,
}

/// On an officer.
#[derive(Component)]
struct Cop {
    number: u32,
    unit: Entity,
    seat: u8,
    brain: officer::Brain,
    walker: nav::Walker,
    eye: Sighting,
    clear: bool,
    look_at: f64,
    down_until: f64,
    /// At a roadblock: where to stand until the suspect is near.
    post: Option<Vec2>,
    aside: Option<Aside>,
    /// The open door they are behind or on the way to, and whether they are down there.
    behind: Option<doors::Behind>,
    waits: f64,
    ducks: bool,
    low: bool,
    /// Another one of the crew is on foot, too.
    paired: bool,
    /// When to look for a clear line again.
    aside_at: f64,
    weapon: &'static str,
    /// The next request to core, so that it is not asked every frame.
    ask_at: f64,
    goal: Option<(Vec2, f64)>,
    /// On the way to another storey.
    lift: Option<wants::Rides>,
    /// Which corner of its cabin is theirs.
    corner: u32,
    dead_since: Option<f64>,
    /// Laundry's wished officer: the raid owns him until the arrest is over (see `arrest_end`), so the clean-up keeps him.
    raid: bool,
}

impl Cop {
    fn new(number: u32, unit: Entity, seat: u8, post: Option<Vec2>) -> Cop {
        Cop {
            number,
            unit,
            seat,
            brain: officer::Brain::default(),
            walker: nav::Walker::default(),
            eye: Sighting::new(Eye::Foot),
            clear: false,
            look_at: 0.0,
            down_until: 0.0,
            post,
            aside: None,
            behind: None,
            waits: 0.0,
            ducks: false,
            low: false,
            paired: false,
            aside_at: 0.0,
            weapon: "",
            ask_at: 0.0,
            goal: None,
            lift: None,
            corner: 0,
            dead_since: None,
            raid: false,
        }
    }
}

/// Everything the police say to other systems.
#[derive(SystemParam)]
struct Out<'w> {
    make_person: MessageWriter<'w, MakePerson>,
    make_car: MessageWriter<'w, MakeCar>,
    get_in: MessageWriter<'w, GetIn>,
    get_out: MessageWriter<'w, GetOut>,
    give: MessageWriter<'w, GiveWeapon>,
    attack: MessageWriter<'w, Attack>,
    say: MessageWriter<'w, Say>,
    utter: MessageWriter<'w, Utter>,
    sound: MessageWriter<'w, PlaySound>,
    notice: MessageWriter<'w, Notice>,
    alarm: MessageWriter<'w, Alarm>,
    teleport: MessageWriter<'w, Teleport>,
    setback: MessageWriter<'w, Setback>,
    cuffed: MessageWriter<'w, wants::Cuffed>,
    arrested: MessageWriter<'w, wants::Arrested>,
    learned: MessageWriter<'w, wants::Learned>,
    spiked: MessageWriter<'w, wants::Spiked>,
    hit_car: MessageWriter<'w, wants::HitCar>,
    hurt: MessageWriter<'w, Hurt>,
    fired: MessageWriter<'w, Fired>,
    effect: MessageWriter<'w, Effect>,
    walk_on: MessageWriter<'w, wants::WalkOn>,
    hold_car: MessageWriter<'w, wants::HoldCar>,
    hold_door: MessageWriter<'w, wants::HoldDoor>,
}
impl Out<'_> {
    fn radio(&mut self, text: &str) {
        self.say.write(Say { who: "Dispatch".into(), text: text.into(), seconds: 3.5, kind: Spoken::Street });
        self.sound.write(PlaySound { name: "scanner".into(), at: None, volume: 1.0, pitch: 1.0 });
    }
    fn shout(&mut self, text: &str) {
        self.say.write(Say { who: "Officer".into(), text: text.into(), seconds: 2.0, kind: Spoken::Street });
    }
    /// Whose voice the words beside it have. A car or a boat speaks through its loudspeaker.
    fn voice(&mut self, who: Entity, what: Cue) {
        self.utter.write(Utter { who, what });
    }
    /// What the suspect has to do at once, or is shot at.
    fn order(&mut self, text: &str) {
        self.say.write(Say { who: "Officer".into(), text: text.into(), seconds: 2.0, kind: Spoken::Warning });
    }
    /// To somebody else than the player, who must not take it for theirs.
    fn order_crook(&mut self, text: &str) {
        self.shout(&format!("[To a crook] {text}"));
    }
    /// The last word before force.
    fn threat(&mut self, text: &str) {
        self.say.write(Say { who: "Officer".into(), text: text.into(), seconds: 2.4, kind: Spoken::Force });
    }
    /// Over the radio of the helicopter.
    fn air(&mut self, text: impl Into<String>) {
        self.say.write(Say { who: "Air unit".into(), text: text.into(), seconds: 3.0, kind: Spoken::Street });
    }
    /// Over its loudspeaker, to the suspect.
    fn hail(&mut self, text: &str) {
        self.say.write(Say { who: "Air unit".into(), text: text.into(), seconds: 3.0, kind: Spoken::Warning });
    }
    /// Over the loudspeaker of a patrol boat.
    fn loud(&mut self, text: &str) {
        self.say.write(Say { who: "Patrol boat".into(), text: text.into(), seconds: 3.5, kind: Spoken::Warning });
    }
    fn fx(&mut self, kind: Fx, at: Vec3, way: Vec3, size: f32) {
        self.effect.write(Effect { kind, at, way, size });
    }
    fn noise(&mut self, name: &str, at: Vec3) {
        self.sound.write(PlaySound { name: name.into(), at: Some(at), volume: 1.0, pitch: 1.0 });
    }
}

/// Whether nothing solid is between two points.
fn line(solids: &Solids, from: Vec3, to: Vec3) -> bool {
    let way = to - from;
    let far = way.length();
    far < 0.4 || solids.sweep(from, way / far, far, 0.05) >= far - 0.35
}

/// Makes a police car with its whole crew.
/// The unit a police car drives with: its crew, its duty, and where it stands (its goal is where it is until it is sent on).
fn unit_for(number: u32, duty: Duty, crew: Vec<Entity>, at: Vec2, now: f64, out_now: bool) -> Unit {
    Unit {
        number,
        duty,
        crew,
        go: drive::Follower::default(),
        order: drive::Order::default(),
        speed: 0.0,
        out: out_now,
        tipped: false,
        since: now,
        goal: at,
        planned_at: 0.0,
        park: None,
        park_at: 0.0,
        further: 0.0,
        onset: units::Onset::default(),
        left_at: 0.0,
        search: None,
        eye: Sighting::new(Eye::Car),
        clear: false,
        look_at: 0.0,
        noise_at: 0.0,
        held: 0.0,
        free_since: f64::NEG_INFINITY,
        stand: junction::Stand::default(),
        earlier: 0.0,
        onward: f64::NEG_INFINITY,
        handed_at: None,
        handed_since: 0.0,
        handed_20: false,
        stood_log: 0.0,
        moved_logged: false,
    }
}

fn make_unit(
    commands: &mut Commands,
    out: &mut Out,
    p: &mut Police,
    at: Vec2,
    yaw: f32,
    duty: Duty,
    crew: u8,
    heavy: bool,
    post: Option<Vec2>,
    now: f64,
) -> Entity {
    let car = commands.spawn_empty().id();
    p.units += 1;
    let number = p.units;
    let motion = if duty == Duty::Block { Motion::Still } else { Motion::Guided };
    let place = Vec3::new(at.x, 0.0, at.y);
    let (model, paint) = tactics::crews::livery(commands, p, car, duty).unwrap_or((if heavy { HEAVY_CAR } else { CAR }, PAINT));
    out.make_car.write(MakeCar { entity: car, owner: POLICE, model: model.into(), paint, keeper: Keeper::Police, at: place, yaw, motion });
    let mut people = vec![];
    for seat in 0..crew.min(4) {
        let who = commands.spawn_empty().id();
        p.count += 1;
        let side =
            crate::right(yaw) * if seat.is_multiple_of(2) { -1.9 } else { 1.9 } + crate::ahead(yaw) * if seat < 2 { 0.4 } else { -0.8 };
        let stand = post.unwrap_or(at + side);
        let stand = Vec3::new(stand.x, 0.0, stand.y);
        out.make_person.write(MakePerson { entity: who, owner: POLICE, role: Role::Officer, seed: p.dice.roll(), at: stand, yaw });
        commands.entity(who).try_insert(Cop::new(p.count, car, seat, post));
        people.push(who);
    }
    commands.entity(car).try_insert(unit_for(number, duty, people, at, now, duty == Duty::Block));
    car
}

/// Whether a car fits there, free of walls and other cars, where the player cannot see it appear.
fn vacant(cars: &[CarSeen], solids: &Solids, eye: Vec3, forward: Vec3, at: Vec2, yaw: f32) -> bool {
    !force::in_picture(eye, forward, at, 90.0)
        && cars.iter().all(|c| c.plan.at.distance(at) > 8.0)
        && solids.rect_contact(at, crate::ahead(yaw), Vec2::new(1.2, 2.5), 0.3, 1.5).is_none()
}

/// Faster than this somebody who was knocked down still rolls, and only after so long at rest do they lie still.
const ROLLS: f32 = 0.6;
const LIES: f64 = 0.6;

/// Reads the graph once, and takes a picture of everybody for this frame's systems.
fn observe(
    clock: Res<Clock>,
    town: Res<Town>,
    held: Option<Res<Held>>,
    pressed: Option<Res<Pressed>>,
    mut police: ResMut<Police>,
    people: Query<(Entity, &Body, &Person, Has<Dead>, Option<&Seated>, Option<&Act>, Has<Player>, Has<Shines>)>,
    cars: Query<(Entity, &Body, &Vehicle, Option<&Motion>, Option<&wants::Shields>)>,
    units: Query<&Unit>,
    off_road: Query<&OffRoad>,
    crafts: Query<&Body, (Without<Person>, Without<Vehicle>)>,
    concealed: Res<wants::Concealed>,
    army: Res<wants::ArmyFront>,
    smokes: Res<wants::Smokes>,
    appearance: Res<wants::Appearance>,
    hands_off: Res<wants::HandsOff>,
    cleared: Option<Res<oc_contract::Cleared>>,
) {
    let p = &mut *police;
    if let Some(c) = cleared.filter(|c| c.is_changed()) {
        p.held.clone_from(&c);
    }
    p.hands_off = hands_off.0;
    if p.hands_off {
        // Over with the first frame in which it is not set.
        p.no_grab_until = p.no_grab_until.max(clock.seconds + 0.001);
    }
    p.fronts.clone_from(&army.0);
    p.smokes.clone_from(&smokes.0);
    if p.crowns.is_empty() {
        p.crowns = Crowns::new(town.city.tiles.iter().flat_map(|t| &t.trees));
    }
    if !p.loaded {
        p.loaded = true;
        p.strips = town.city.parking.iter().map(|s| (s.from.into(), s.to.into())).collect();
        let text = oc_platform::fs::read_to_string(town.folder.join("graph.json")).map_err(|e| e.to_string());
        let streets = town.city.tiles.iter().flat_map(|t| &t.roads).filter(|r| r.kind != ALLEY);
        let streets: Vec<[f32; 4]> = streets.map(|r| [r.x0, r.z0, r.x1, r.z1]).collect();
        match text.and_then(|t| Ok((roads::Roads::parse(&t)?, walks::Walks::parse(&t, &streets)?))) {
            Ok(net) => (p.roads, p.walks) = net,
            Err(e) => warn!("no roads for the police: {e}"),
        }
    }
    p.cars.clear();
    // A car that was parked, or a mission's, is still nobody's when the player drives it.
    let drives = |who: Entity, car: Entity| cars.get(car).is_ok_and(|c| c.2.seats[0] == Some(who));
    let own = people.iter().find(|one| one.6).and_then(|one| Some(one.4?.car).filter(|car| drives(one.0, *car)));
    // What flies over the street is not in anybody's way.
    let there = cars.iter().filter(|(who, body, ..)| body.at.y < 3.0 || !off_road.contains(*who));
    p.cars.extend(there.map(|(who, body, car, motion, shields)| CarSeen {
        who,
        plan: Plan { at: flat(body.at), yaw: body.yaw, half: Vec2::new(body.half.x, body.half.z) },
        y: body.at.y,
        high: body.half.y * 2.0,
        velocity: flat(body.velocity),
        keeper: if own == Some(who) { Keeper::Player } else { car.keeper },
        // Our own stay guided while their crew is out.
        empty: car.seats[0].is_none() && (motion != Some(&Motion::Guided) || car.keeper == Keeper::Police),
        burns: car.on_fire,
        drives_on: car.seats[0].is_some() && units.get(who).is_ok_and(Unit::drives_on),
        doors: shields.map_or([None; 2], |s| s.0),
    }));
    p.folk.clear();
    p.mark = None;
    for (who, body, person, dead, seated, act, player, shines) in &people {
        let car = seated.map(|s| s.car);
        // Somebody in a car, a boat or an aircraft is where that is.
        let ride = car.and_then(|c| cars.get(c).ok());
        let place = ride.map(|r| r.1).or(car.and_then(|c| crafts.get(c).ok())).unwrap_or(body);
        let (at, velocity) = (place.at, place.velocity);
        p.folk.push(Folk { who, at, velocity: flat(velocity), role: person.role, dead, car });
        if !player {
            continue;
        }
        let steps = pressed.as_deref().is_some_and(|k| k.step.length() > 0.1);
        let threatens = |k: &Pressed| k.is(oc_contract::Action::Fire) || k.is(oc_contract::Action::Aim);
        p.descent = p.descent.filter(|d| d.lasts(flat(at), clock.seconds));
        if pressed.as_deref().is_some_and(threatens) {
            (p.surrender, p.descent) = (false, None);
        } else if steps {
            if p.surrender && p.perch.up() {
                p.descent = Some(perch::Descent::new(flat(at), clock.seconds));
            }
            p.surrender = false;
        } else if p.descent.is_some() && !p.perch.up() && velocity.length() < ROLLS {
            // Down, and there they stand: the hands go up again.
            (p.surrender, p.descent) = (true, None);
        }
        if act == Some(&Act::Limp) && velocity.length() > ROLLS {
            // Nobody puts handcuffs on somebody who still falls or rolls.
            p.no_grab_until = p.no_grab_until.max(clock.seconds + LIES);
        }
        let up = p.surrender || act.is_some_and(|a| matches!(a, Act::HandsUp | Act::Cuffed));
        let look = match (ride, car) {
            (Some((ride, _, v, ..)), _) => {
                let model = match off_road.get(ride) {
                    Ok(OffRoad::Boat) => format!("{BOAT}{}", v.model),
                    Ok(_) => format!("{CRAFT}{}", v.model),
                    Err(_) => v.model.clone(),
                };
                Some(CarLook { model, paint: v.paint })
            }
            // Not a car: one of a kind.
            (None, Some(craft)) => Some(CarLook { model: CRAFT.into(), paint: craft.to_bits() as u32 }),
            _ => None,
        };
        p.mark = Some(Mark {
            who,
            at,
            velocity: flat(velocity),
            car,
            look,
            armed: held.as_ref().is_some_and(|h| h.harms()),
            aiming: held.as_ref().is_some_and(|h| h.threatens()),
            gave_up: up || p.busted.is_some() || p.descent.is_some(),
            dead,
            flies: at.y - town.solids.ground(flat(at), at.y + 0.5, 0.0).max(crate::SEA) > 5.0,
            swims: swims(&town.solids, at),
            dives: concealed.under_water,
            indoors: concealed.indoors,
            house: concealed.house,
            wears: appearance.0,
            shines,
        });
    }
    if let Some(mark) = p.mark.as_ref().filter(|m| m.gave_up) {
        // The soldiers hold their fire, and somebody has to bring the handcuffs.
        p.fronts.retain(|(c, r)| c.distance(flat(mark.at)) >= *r);
    }
}

/// Before the model in the look of a boat, and in that of whatever else is no car.
const BOAT: &str = "boat ";
const CRAFT: &str = "craft ";

/// Whether somebody there is out of the depth of officers. On the beach, a pontoon or a headland they are not.
fn swims(solids: &Solids, at: Vec3) -> bool {
    let p = flat(at);
    let deep = p.x < QUAY || solids.shore.is_none() || solids.ground(p, at.y + 0.6, 0.0) < crate::SEA - 0.9;
    crate::over_water(p) && at.y < 1.5 && deep
}

/// How dark and foggy it is, for the eyes.
#[derive(SystemParam)]
struct Air<'w> {
    clock: Res<'w, Clock>,
    weather: Option<Res<'w, oc_contract::Weather>>,
}
impl Air<'_> {
    fn range(&self, eye: Eye) -> f32 {
        self.range_at(eye, crate::sight::dark(self.clock.hour))
    }
    /// As far as `eye` sees something that lies in this much darkness.
    fn range_at(&self, eye: Eye, dark: f32) -> f32 {
        let (fog, rain) = self.weather.as_ref().map_or((0.0, 0.0), |w| (w.fog, w.rain));
        eye.range(dark, fog, rain)
    }
}

/// Laundry's raid wants the player arrested. Each officer it names becomes a police officer on the spot, with no unit of their own, so
/// that they act as the police do: they see the player and grab them as at one star (see `officer::stance`). A player with no stars
/// becomes wanted for one; somebody already wanted keeps their stars.
fn arrest_wish(
    mut commands: Commands,
    mut wishes: MessageReader<oc_contract::ArrestWish>,
    wanted: Res<oc_contract::Wanted>,
    mut police: ResMut<Police>,
    cops: Query<(), With<Cop>>,
    mut set: MessageWriter<wants::SetStars>,
) {
    let mut asked = false;
    for wish in wishes.read() {
        asked = true;
        if cops.get(wish.officer).is_err() {
            police.count += 1;
            let mut cop = Cop::new(police.count, wish.officer, 0, None);
            cop.raid = true;
            commands.entity(wish.officer).try_insert(cop);
        }
    }
    if let Some(stars) = wished_stars(asked, wanted.stars) {
        set.write(wants::SetStars { stars });
    }
}

/// Laundry's wished officer is a police officer only while the arrest lasts: once told so, he is a person again.
fn arrest_end(mut commands: Commands, mut ends: MessageReader<oc_contract::ArrestEnd>) {
    for end in ends.read() {
        commands.entity(end.officer).try_remove::<Cop>();
    }
}

/// Laundry's raid hands its car and crew over once they are all seated: they are police from then on, and the car leaves as a police car
/// does (`Duty::Leave`). A car that cannot go is refused, with a line in the log (see [`refused`]).
fn take_over(
    mut commands: Commands,
    clock: Res<Clock>,
    mut takes: MessageReader<oc_contract::TakeOver>,
    mut police: ResMut<Police>,
    mut cars: Query<(&Body, &mut Vehicle, Has<Unit>)>,
    dead: Query<(), With<Dead>>,
    mut get_out: MessageWriter<GetOut>,
) {
    // Commands are applied later, so a car taken over twice in one frame is remembered here as well as by its `Unit`.
    let mut taken: Vec<Entity> = vec![];
    for take in takes.read() {
        let Ok((body, mut vehicle, has_unit)) = cars.get_mut(take.car) else {
            info!("police do not take over a car that is gone");
            continue;
        };
        let at = flat(body.at);
        if has_unit || taken.contains(&take.car) {
            info!("police have the car at {:.0},{:.0} already", at.x, at.y);
            continue;
        }
        let driver_dead = vehicle.seats[0].is_some_and(|d| dead.get(d).is_ok());
        let living: Vec<Entity> = take.crew.iter().copied().filter(|w| dead.get(*w).is_err()).collect();
        if driver_dead && living.is_empty() {
            info!("police do not take over the car at {:.0},{:.0}: both officers are dead", at.x, at.y);
            continue;
        }
        // A dead driver: the living officers get out and are ordinary officers on foot; the car is an ordinary car the police left, and goes once nobody sees it.
        if let Some(why) = refused(vehicle.shape, vehicle.on_fire, driver_dead || vehicle.seats[0].is_some()) {
            info!("police do not take over the car at {:.0},{:.0}: {why}", at.x, at.y);
            continue;
        }
        taken.push(take.car);
        vehicle.keeper = Keeper::Police;
        police.units += 1;
        if driver_dead {
            let dead_crew: Vec<Entity> = take.crew.iter().copied().filter(|w| dead.get(*w).is_ok()).collect();
            let unit = unit_for(police.units, Duty::Lost, dead_crew, at, clock.seconds, true);
            commands.entity(take.car).try_insert((Owner(POLICE), unit));
            for &who in &living {
                get_out.write(GetOut { who, dive: false });
            }
            info!(
                "police take over the car {} at {:.0},{:.0}: the driver is dead, {} officer(s) get out",
                police.units,
                at.x,
                at.y,
                living.len()
            );
            continue;
        }
        let mut unit = unit_for(police.units, Duty::Leave, take.crew.clone(), at, clock.seconds, false);
        unit.handed_at = Some(at);
        unit.handed_since = clock.seconds;
        commands.entity(take.car).try_insert((Owner(POLICE), unit));
        for (seat, &who) in take.crew.iter().enumerate() {
            police.count += 1;
            commands.entity(who).try_insert((Owner(POLICE), Cop::new(police.count, take.car, seat as u8, None)));
        }
        info!("police take over the car {} at {:.0},{:.0} with {} officers", police.units, at.x, at.y, take.crew.len());
    }
}

/// Why the police cannot take a car over, if they cannot: it is wrecked, it is on fire, or nobody is at its wheel.
pub fn refused(shape: f32, on_fire: bool, driver: bool) -> Option<&'static str> {
    if shape <= 0.05 {
        Some("it is wrecked")
    } else if on_fire {
        Some("it is on fire")
    } else if !driver {
        Some("nobody is at its wheel")
    } else {
        None
    }
}

/// The stars an arrest wish gives: one, to a player who has none.
pub fn wished_stars(asked: bool, stars: u8) -> Option<u8> {
    (asked && stars == 0).then_some(1)
}

#[cfg(test)]
mod wish_tests {
    use super::*;

    #[test]
    fn a_wished_officer_becomes_a_cop_who_acts_for_the_police() {
        let mut app = App::new();
        app.init_resource::<Police>().init_resource::<oc_contract::Wanted>();
        app.add_message::<oc_contract::ArrestWish>().add_message::<wants::SetStars>();
        app.add_systems(Update, arrest_wish);
        let (officer, player) = (app.world_mut().spawn_empty().id(), app.world_mut().spawn_empty().id());
        app.world_mut().resource_mut::<Messages<oc_contract::ArrestWish>>().write(oc_contract::ArrestWish { officer, who: player });
        app.update();
        assert!(app.world().get::<Cop>(officer).is_some(), "the officer who is asked is a cop");
        assert!(app.world().get::<Cop>(officer).is_some_and(|c| c.raid), "and the raid owns him until the arrest ends");
        assert!(app.world().get::<Cop>(player).is_none());
    }

    #[test]
    fn an_arrest_end_takes_the_cop_away_and_leaves_the_person() {
        let mut app = App::new();
        app.init_resource::<Police>().init_resource::<oc_contract::Wanted>();
        app.add_message::<oc_contract::ArrestWish>().add_message::<oc_contract::ArrestEnd>().add_message::<wants::SetStars>();
        app.add_systems(Update, (arrest_wish, arrest_end));
        let (officer, player) = (app.world_mut().spawn_empty().id(), app.world_mut().spawn_empty().id());
        app.world_mut().resource_mut::<Messages<oc_contract::ArrestWish>>().write(oc_contract::ArrestWish { officer, who: player });
        app.update();
        assert!(app.world().get::<Cop>(officer).is_some(), "wished: a cop");
        app.world_mut().resource_mut::<Messages<oc_contract::ArrestEnd>>().write(oc_contract::ArrestEnd { officer });
        app.update();
        assert!(app.world().get::<Cop>(officer).is_none(), "ended: no longer a cop, the raid steers him again");
    }

    /// A hand-over App: the car with two officers in it, the rest of the police resources, and the messages.
    fn takeover_app() -> App {
        let mut app = App::new();
        app.init_resource::<Police>().init_resource::<oc_contract::Clock>().init_resource::<oc_contract::VehiclesMade>();
        app.add_message::<oc_contract::TakeOver>().add_message::<GetOut>();
        app.add_systems(Update, take_over);
        app
    }

    /// A sound car with its two officers in the seats; `dead` says which of them are dead.
    fn car_with_crew(app: &mut App, dead: [bool; 2]) -> (Entity, [Entity; 2]) {
        let crew = [0, 1].map(|k| {
            let mut who = app.world_mut().spawn_empty();
            if dead[k] {
                who.insert(oc_contract::Dead { since: 0.0, by: None });
            }
            who.id()
        });
        let car = app
            .world_mut()
            .spawn((
                oc_contract::Body::default(),
                oc_contract::Vehicle { shape: 1.0, seats: [Some(crew[0]), Some(crew[1]), None, None], ..default() },
            ))
            .id();
        (car, crew)
    }

    #[test]
    fn a_car_with_two_living_officers_is_taken_over_as_a_leaving_unit_with_them_as_cops() {
        let mut app = takeover_app();
        let (car, crew) = car_with_crew(&mut app, [false, false]);
        app.world_mut().resource_mut::<Messages<oc_contract::TakeOver>>().write(oc_contract::TakeOver { car, crew: crew.to_vec() });
        app.update();
        let unit = app.world().get::<Unit>(car).expect("the car has a unit");
        assert_eq!(unit.duty, Duty::Leave, "it leaves, as a police car does");
        assert!(unit.handed_at.is_some(), "it is measured from where it was handed over");
        assert_eq!(unit.crew, crew.to_vec());
        for (seat, who) in crew.iter().enumerate() {
            let cop = app.world().get::<Cop>(*who).expect("each officer is a cop of the car");
            assert_eq!((cop.unit, cop.seat), (car, seat as u8));
        }
        assert_eq!(app.world().resource::<Police>().units, 1);
    }

    #[test]
    fn a_car_with_a_dead_driver_is_taken_over_as_a_lost_car_and_the_living_officer_gets_out() {
        let mut app = takeover_app();
        let (car, crew) = car_with_crew(&mut app, [true, false]);
        app.world_mut().resource_mut::<Messages<oc_contract::TakeOver>>().write(oc_contract::TakeOver { car, crew: crew.to_vec() });
        app.update();
        let unit = app.world().get::<Unit>(car).expect("the car has a unit");
        assert_eq!(unit.duty, Duty::Lost, "a car with nobody living to drive it is a left car: it goes when nobody sees it");
        assert_eq!(unit.crew, vec![crew[0]], "only the dead driver is its crew, so the living officer is not counted in it");
        assert!(app.world().get::<Cop>(crew[1]).is_none(), "the living officer is not a cop of this car: an ordinary officer on foot");
        assert!(app.world().get::<Cop>(crew[0]).is_none());
    }

    #[test]
    fn a_car_with_both_officers_dead_is_refused_and_stays_as_it_is() {
        let mut app = takeover_app();
        let (car, crew) = car_with_crew(&mut app, [true, true]);
        app.world_mut().resource_mut::<Messages<oc_contract::TakeOver>>().write(oc_contract::TakeOver { car, crew: crew.to_vec() });
        app.update();
        assert!(app.world().get::<Unit>(car).is_none(), "refused: no unit");
        assert_eq!(app.world().resource::<Police>().units, 0);
    }

    #[test]
    fn a_car_handed_over_twice_in_one_frame_counts_once() {
        let mut app = takeover_app();
        let (car, crew) = car_with_crew(&mut app, [false, false]);
        for _ in 0..2 {
            app.world_mut().resource_mut::<Messages<oc_contract::TakeOver>>().write(oc_contract::TakeOver { car, crew: crew.to_vec() });
        }
        app.update();
        assert_eq!(app.world().resource::<Police>().units, 1, "one police car, not two");
    }

    #[test]
    fn a_car_is_refused_when_it_is_wrecked_burning_or_has_nobody_at_the_wheel() {
        assert_eq!(refused(1.0, false, true), None, "a sound car with a driver is taken over");
        assert!(refused(0.0, false, true).is_some(), "wrecked");
        assert!(refused(1.0, true, true).is_some(), "on fire");
        assert!(refused(1.0, false, false).is_some(), "nobody at the wheel");
    }

    #[test]
    fn an_arrest_wish_makes_an_unwanted_player_wanted_for_one_star_only() {
        assert_eq!(wished_stars(true, 0), Some(1), "a player with no stars is wanted for one");
        assert_eq!(wished_stars(true, 2), None, "a player already wanted keeps their stars");
        assert_eq!(wished_stars(false, 0), None, "no wish, no stars");
    }
}
