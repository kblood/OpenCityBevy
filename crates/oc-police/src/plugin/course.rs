//! Plays out what becomes of somebody the police deal with; the rules are in [`crate::course`]. From the first word to the end one
//! officer, the contact, has the case, and a second one covers. Nobody else has a say in it, so nobody is sent back and forth.

use super::{CarSeen, Cop, Duty, Out, POLICE, Police, Unit, boats::Aboard, know::CASES, line, officers, units};
use crate::{
    Plan, ahead,
    course::{Answer, BADLY, CAUGHT, Deed, HURT, Outcome, Stage, answer, brought_in, custody_words, excuse, outcome, reason, verdict},
    flat, force, nav, officer, right,
    roads::Path,
    walks::{Comes, Crossing, Next, Route, may_cross},
    wants::{
        Aid, Arrested, Cases, HoldCar, InHand, Kneels, Leads, Medics, NeedsMedic, Rehearsal, STATION, STATION_ROOM, WalkOn, WalkSigns,
        Writes, at_station, into_station, station,
    },
    yaw_of,
};
use bevy::prelude::*;
use oc_city::collide::World as Solids;
use oc_contract::{
    Act, Attack, Body, Clock, Cue, Dead, Dice, GetIn, GetOut, GiveWeapon, Health, Keeper, Owner, Player, Release, Role, Say, Seated,
    Spoken, Town, Vehicle, View, Walk,
};

/// Who gets everybody whom the police let go, and who drives the cars that a patrol may stop.
const PEOPLE: &str = "people";
const TRAFFIC: &str = "traffic";
/// This near an officer in sight calls to somebody who did something bad, and to anybody else.
const CALLS: f32 = 18.0;
const SPEAKS: f32 = 6.0;
/// Seconds without a shot until they are talked to again.
const QUIET: f64 = 5.0;
/// Where the officers stand: the contact, until the other one is further off than the second number, and the cover.
const CONTACT: (f32, f32) = (1.1, 2.5);
const COVER: f32 = 2.6;
/// How far both stand back for the medics and their stretcher.
const ROOM: (f32, f32) = (3.0, 3.6);
/// The cover leaves a spot when the person is this far from where they were.
const MOVED: f32 = 2.5;
/// How fast somebody runs from officers, for how long before they tire if they are to be caught, and how fast then.
const FLEES: (f32, f64, f32) = (4.6, 4.0, 2.0);
/// After this long the officers let a runner go.
const LOST: f64 = 7.0;
/// Walking pace, with a hand on the arm.
const LEADS: f32 = 1.35;
/// To a car further away than the first nobody is led while another one may come for them. When none came they walk as far as the second,
/// to their own car or to the station. Whoever is `brought_in` is led to the station however far that is.
const WALKS: (f32, f32) = (90.0, 250.0);
/// Straight to the station if it is no further than the first, else along the pavements. Further beside that way than the second they
/// look for a new one.
const PAVEMENT: (f32, f32) = (30.0, 12.0);
/// This near the station's door they are there and go in. Out of the player's sight and further away than the second they are gone at
/// once. After the third, in seconds, whoever is in the room or, held up by something, right before its door is gone in any case.
const STATION_DOOR: (f32, f32, f64) = (1.0, 30.0, 10.0);
/// The door of the back seat: beside the middle of the car, and behind it.
const DOOR: (f32, f32) = (1.84, 0.8);
/// Farther from the player than this, and out of the picture, it is only decided how a case ends.
const PLAYED: f32 = 150.0;
/// The player hears them within the first, and is told to step back within the second, this often.
const EARSHOT: f32 = 30.0;
const STEP_BACK: (f32, f64) = (1.7, 6.0);
/// Somebody in the hands of the police who died is gone this far from the player.
const GONE: f32 = 60.0;
/// Seconds between two people a patrol speaks to of its own accord, and until the first one.
const ROUND: (f32, f32) = (240.0, 420.0);
const FIRST: (f32, f32) = (150.0, 300.0);
/// Whoever they had to do with is not spoken to again for this many seconds, whatever came of it.
const AGAIN: f64 = 180.0;
/// After this long on the way to somebody the other officer does it, if they are nearer.
const RELIEF: f64 = 6.0;
/// So near the player that they may see it.
const SHOWN: f32 = 110.0;

/// One case from the first word on.
#[derive(Clone, Debug)]
pub struct Course {
    pub stage: Stage,
    /// Since when it is in this stage, and when it began.
    pub since: f64,
    pub began: f64,
    /// Whose crew has it, who speaks, and who stands by.
    pub unit: Entity,
    pub contact: Entity,
    pub cover: Option<Entity>,
    pub answer: Answer,
    pub outcome: Outcome,
    /// Somebody who runs gets caught.
    pub caught: bool,
    /// The car they are taken away in, and the seat.
    pub car: Entity,
    pub seat: u8,
    /// The car that comes for them, and when to send for one again.
    pub fetch: Option<Entity>,
    pub fetch_at: f64,
    /// The player is at the station or the hospital: it is not to go on, unless they have somebody in handcuffs.
    pub drop: bool,
    /// Which words, and how many of them were said in this stage.
    n: usize,
    said: u8,
    /// The contact is beside them.
    there: bool,
    /// Where the cover stands, and where the person was then.
    post: Option<(Vec2, Vec2)>,
    /// Where they run to, and until when.
    goal: Option<(Vec2, f64)>,
    walker: nav::Walker,
    ask_at: f64,
    /// They have waited for another car before.
    waited: bool,
    /// They walk to the station, not to a car.
    home: bool,
    /// The way there along the pavements.
    route: Option<Route>,
    /// None came, and they have set out on foot: to the officers' own car, and to the station.
    tried: [bool; 2],
    /// On the way: how near they have come to its end, and when.
    nearest: (f32, f64),
    /// Who shows what of it.
    kneels: Option<Entity>,
    leads: Option<Entity>,
    writes: Option<Entity>,
    /// Medics were asked for: whether they are badly hurt.
    asks: Option<bool>,
}
impl Course {
    fn new(stage: Stage, now: f64, unit: Entity, contact: Entity, cover: Option<Entity>) -> Course {
        Course {
            stage,
            since: now,
            began: now,
            unit,
            contact,
            cover,
            answer: Answer::Complies,
            outcome: Outcome::Warning,
            caught: true,
            car: unit,
            seat: 3,
            fetch: None,
            fetch_at: 0.0,
            drop: false,
            n: 0,
            said: 0,
            there: false,
            post: None,
            goal: None,
            walker: nav::Walker::default(),
            ask_at: 0.0,
            waited: false,
            home: false,
            route: None,
            tried: [false; 2],
            nearest: (f32::INFINITY, 0.0),
            kneels: None,
            leads: None,
            writes: None,
            asks: None,
        }
    }
    fn go_on(&mut self, stage: Stage, now: f64) {
        (self.stage, self.since, self.said, self.ask_at, self.goal) = (stage, now, 0, 0.0, None);
        self.nearest = (f32::INFINITY, now);
    }
    /// They are on their way to the station.
    pub fn on_foot(&self) -> bool {
        self.stage == Stage::Led && self.home && self.said < 2
    }
    /// In the car, and no officer on foot has anything to do with it.
    pub fn rides(&self) -> bool {
        self.stage == Stage::Rides
    }
}

/// When a patrol next speaks to somebody of its own accord.
#[derive(Clone, Copy, Debug)]
pub struct Rounds {
    pub next: Option<f64>,
    look_at: f64,
    pub dice: Dice,
    back_at: f64,
}
impl Default for Rounds {
    fn default() -> Rounds {
        Rounds { next: None, look_at: 0.0, dice: Dice(0xC0045E), back_at: 0.0 }
    }
}

impl Police {
    /// Whether this officer has a case in hand, so that `step` says what they do. With stars on the player only the contact stays.
    pub(super) fn engaged(&self, who: Entity) -> bool {
        let hunted = self.level.stars() > 0;
        let works = |c: &Course| !c.rides() && c.stage != Stage::Fight && (c.contact == who || !hunted && c.cover == Some(who));
        self.cases.iter().filter_map(|c| c.course.as_ref()).any(works)
    }
    pub(super) fn contact(&self, who: Entity) -> bool {
        self.cases.iter().filter_map(|c| c.course.as_ref()).any(|c| !c.rides() && c.contact == who)
    }
}

/// On somebody whom the police took over.
#[derive(Component)]
pub struct Prisoner;

/// A former prisoner still waiting for a safe way out of the lost police car.
#[derive(Component)]
pub(super) struct LeavingCar {
    car: Entity,
    next: f64,
}

/// Now and then a patrol sees somebody cross at red or drive badly.
pub fn rounds(
    clock: Res<Clock>,
    town: Res<Town>,
    off: Res<Rehearsal>,
    mut police: ResMut<Police>,
    mut units: Query<(Entity, &Body, &mut Unit)>,
    owners: Query<&Owner>,
) {
    let p = &mut *police;
    let now = clock.seconds;
    let next = match p.rounds.next {
        Some(next) => next,
        None => *p.rounds.next.insert(now + f64::from(p.rounds.dice.between(FIRST.0, FIRST.1))),
    };
    let due = now >= next || off.check.is_some();
    // One at a time, and with room for a crime. Somewhere in the city there nearly always is one.
    let busy = p.cases.len() + 1 >= CASES || p.cases.iter().any(|c| !c.deed.crime());
    if !due || now < p.rounds.look_at || p.level.stars() > 0 || busy || p.stops.halted().is_some() {
        return;
    }
    p.rounds.look_at = now + 1.0;
    let Some(mark) = p.mark.clone().filter(|m| !m.dead && now >= p.quiet_until) else { return };
    let deed = off.check.unwrap_or(if p.rounds.dice.unit() < 0.5 { Deed::Small } else { Deed::Driving });
    for (id, body, mut unit) in &mut units {
        let aboard = |c: &Entity| p.person(*c).is_some_and(|f| !f.dead && f.car == Some(id));
        if unit.duty != Duty::Patrol || unit.out || body.at.distance(mark.at) > SHOWN || !unit.crew.iter().all(aboard) {
            continue;
        }
        let (at, nose, side) = (flat(body.at), ahead(body.yaw), right(body.yaw));
        let near = |q: Vec2| ((q - at).dot(nose), (q - at).dot(side).abs());
        let of = |who: Entity, name: &str| owners.get(who).is_ok_and(|o| o.0 == name);
        let found = if deed == Deed::Driving {
            let fits = |c: &&CarSeen| {
                let far = near(c.plan.at).0;
                let further = Plan { at: c.plan.at + ahead(c.plan.yaw) * 10.0, ..c.plan };
                (8.0..35.0).contains(&far)
                    && c.keeper == Keeper::Civilian
                    && ahead(c.plan.yaw).dot(nose) > 0.9
                    && of(c.who, TRAFFIC)
                    && !p.roads.junction(&c.plan)
                    && !p.roads.junction(&further)
            };
            // Only the next one ahead: the patrol would not get past others to somebody further on.
            let lane = p.cars.iter().map(|c| (near(c.plan.at), c)).filter(|((far, off), c)| c.who != id && *far > 0.0 && *off < 2.0);
            let car = lane.min_by(|a, b| a.0.0.total_cmp(&b.0.0)).map(|n| n.1).filter(fits).map(|c| c.who);
            p.folk.iter().find(|f| car.is_some() && f.car == car && f.role == Role::Civilian && !f.dead && f.who != mark.who)
        } else {
            let fits = |f: &&super::Folk| {
                let (far, off) = near(flat(f.at));
                (8.0..30.0).contains(&far)
                    && off < 12.0
                    && f.role == Role::Civilian
                    && f.car.is_none()
                    && !f.dead
                    && f.who != mark.who
                    && (f.at.y - body.at.y).abs() < 1.0
                    && of(f.who, PEOPLE)
                    && line(&town.solids, body.at + Vec3::Y * 1.4, f.at + Vec3::Y * 1.2)
            };
            p.folk.iter().find(fits)
        };
        let known = |who: Entity| p.cases.iter().any(|c| c.who == who) || p.closed.iter().any(|c| c.0 == who && now - c.1 < AGAIN);
        let Some(found) = found.copied().filter(|f| !known(f.who)) else { continue };
        info!("{now:.1} a patrol at {at:.0} speaks to somebody at {:.0}: {deed:?}", flat(found.at));
        p.cases.push(super::Case::new(found.who, deed, true, found.at, now));
        p.rounds.next = Some(now + f64::from(p.rounds.dice.between(ROUND.0, ROUND.1)));
        (unit.duty, unit.since, unit.planned_at, unit.park) = (Duty::Case(found.who), now, 0.0, None);
        return;
    }
}

type Cops<'w, 's> = Query<
    'w,
    's,
    (&'static Body, &'static mut Cop, &'static mut Walk, &'static mut Act, Option<&'static Seated>),
    (Without<Dead>, Without<Aboard>),
>;
type People<'w, 's> = Query<
    'w,
    's,
    (
        &'static Body,
        &'static mut Walk,
        &'static mut Act,
        &'static Owner,
        Has<Dead>,
        Option<&'static Seated>,
        Option<&'static Health>,
        Has<Prisoner>,
    ),
    (Without<Cop>, Without<Player>),
>;

/// What everybody's way needs.
struct Ground<'a> {
    solids: &'a Solids,
    cars: &'a [Plan],
    signs: &'a WalkSigns,
    now: f64,
    dt: f32,
}

/// Has an officer go somewhere, or stand and look there.
fn send(cops: &mut Cops, g: &Ground, plans: &mut u32, who: Entity, to: Option<(Vec2, f32)>, look: Vec2, what: Act) {
    let Ok((body, mut cop, mut walk, mut act, seated)) = cops.get_mut(who) else { return };
    if seated.is_some() || g.now < cop.down_until {
        return;
    }
    *walk = Walk::default();
    if let Some((to, speed)) = to {
        officers::go(g.solids, g.cars, body, &mut cop, &mut walk, to, speed, g.now, g.dt, plans);
    }
    let at = flat(body.at);
    if walk.way == Vec2::ZERO || at.distance(look) < 4.0 {
        walk.face = Some(yaw_of(look - at));
    }
    act.set_if_neq(what);
}

/// Puts a sign on somebody and takes it off whoever had it.
fn sign<T: Component + Default>(commands: &mut Commands, had: &mut Option<Entity>, has: Option<Entity>) {
    if *had == has {
        return;
    }
    if let Some(e) = *had
        && let Ok(mut e) = commands.get_entity(e)
    {
        e.try_remove::<T>();
    }
    if let Some(e) = has
        && let Ok(mut e) = commands.get_entity(e)
    {
        e.try_insert(T::default());
    }
    *had = has;
}
fn no_signs(commands: &mut Commands, c: &mut Course, who: Entity) {
    asks(commands, c, who, None);
    sign::<Kneels>(commands, &mut c.kneels, None);
    sign::<Leads>(commands, &mut c.leads, None);
    sign::<Writes>(commands, &mut c.writes, None);
}

/// Asks for medics, or calls them off.
fn asks(commands: &mut Commands, c: &mut Course, who: Entity, badly: Option<bool>) {
    if c.asks == badly {
        return;
    }
    c.asks = badly;
    if let Ok(mut e) = commands.get_entity(who) {
        match badly {
            Some(badly) => e.try_insert(NeedsMedic { badly }),
            None => e.try_remove::<NeedsMedic>(),
        };
    }
}

/// How the officers call whom they talk to, so that the player does not take it for theirs, and the name of the other one.
fn whom(deed: Deed) -> (&'static str, &'static str) {
    match deed {
        Deed::Small => ("[To a passer-by] ", "Passer-by"),
        Deed::Driving => ("[To a driver] ", "Driver"),
        _ => ("[To a crook] ", "Suspect"),
    }
}

/// How a case that is over leaves the person.
enum End {
    /// They were never in anybody's hands, or are none of ours any more.
    Nothing,
    WalksOn,
    Flees,
    /// Nobody sees it: they are at the station.
    Gone,
    /// They are with the medics.
    Hospital,
    LeavesCar(Entity),
}

pub(super) fn step(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    view: Option<Res<View>>,
    rehearsal: Res<Rehearsal>,
    signs: Res<WalkSigns>,
    mut police: ResMut<Police>,
    mut told: ResMut<Cases>,
    mut medics: MessageReader<Medics>,
    mut out: Out,
    mut release: MessageWriter<Release>,
    mut units: Query<(&mut Unit, &Vehicle)>,
    mut cops: Cops,
    mut people: People,
    mut strays: Query<(Entity, &Body, &Owner, Has<Dead>, Option<&Seated>, Option<&mut LeavingCar>), (With<Prisoner>, Without<Cop>)>,
) {
    let p = &mut *police;
    let Some(mark) = p.mark.clone() else { return };
    let (now, dt) = (clock.seconds, clock.dt);
    let here = flat(mark.at);
    let (eye, forward) = view.map_or((mark.at, Vec3::Z), |v| (v.eye, v.forward));
    let unseen = |at: Vec2, far: f32| at.distance(here) > far && !force::in_picture(eye, forward, at, 240.0);

    // Whoever is no longer in any case is let go, and the dead are taken away.
    for (who, body, owner, dead, seated, leaving) in &mut strays {
        if p.cases.iter().any(|c| c.who == who && !dead) {
            continue;
        }
        if dead {
            if owner.0 == POLICE && unseen(flat(body.at), GONE) {
                commands.entity(who).try_despawn();
            }
        } else if let Some(mut leaving) = leaving.filter(|l| seated.is_some_and(|s| s.car == l.car)) {
            if dt > 0.0 && now >= leaving.next {
                leaving.next = now + 2.0;
                out.get_out.write(GetOut { who, dive: false });
            }
        } else if seated.is_none() {
            release.write(Release { entity: who, to: PEOPLE });
            commands.entity(who).try_remove::<(Prisoner, LeavingCar)>();
        }
    }
    if dt <= 0.0 {
        return;
    }
    told.0.clear();
    if p.cases.is_empty() {
        return;
    }

    let cars = officers::outlines(&p.cars);
    let g = Ground { solids: &town.solids, cars: &cars, signs: &signs, now, dt };
    let mut plans = 2;
    let medics: Vec<Medics> = medics.read().copied().collect();
    let stars = p.level.stars();
    let cases = std::mem::take(&mut p.cases);
    for mut case in cases {
        let who = case.who;
        let there =
            people.get(who).ok().filter(|x| !x.4).map(|x| (x.0.at, x.0.yaw, x.5.copied(), x.6.map_or(1.0, |h| h.now / h.full.max(1.0))));
        let Some((place, yaw, seated, health)) = there else {
            // Dead or gone. The ordinary course for that is not ours.
            if let Some(c) = &mut case.course {
                no_signs(&mut commands, c, who);
            }
            p.closed.push((who, now));
            continue;
        };
        let seated = seated.map(|s| s.car);
        // Where they are, also in a car.
        let spot = p.person(who).map_or(place, |f| f.at);
        let at = flat(spot);
        if !case.deed.crime() || case.course.is_some() {
            case.at = spot;
        }
        if case.deed == Deed::Driving
            && now >= case.hold_at
            && let Some(car) = seated.filter(|_| case.course.as_ref().is_none_or(|c| !c.rides()))
        {
            case.hold_at = now + 1.0;
            out.hold_car.write(HoldCar { car, seconds: 2.5 });
        }
        if case.course.is_none() {
            case.course = begin(p, &g, &units, &cops, &case, (place, seated), stars, &rehearsal);
            if case.course.is_none() {
                p.cases.push(case);
                continue;
            }
        }
        let deed = case.deed;
        let Some(c) = case.course.as_mut() else { continue };
        let (them, name) = whom(deed);
        let t = now - c.since;
        let mut end = None;
        // Somebody of the crew has to have it in hand.
        if !c.rides() {
            c.cover = c.cover.filter(|e| cops.contains(*e));
            if c.cover.is_none() {
                // Whoever got out of the car later.
                let free = |f: &&super::Folk| {
                    let of = |x: &Cop, seated: bool| x.unit == c.unit && !seated && now >= x.down_until;
                    f.role == Role::Officer && f.who != c.contact && cops.get(f.who).is_ok_and(|x| of(x.1, x.4.is_some()))
                };
                c.cover = p.folk.iter().find(free).map(|f| f.who);
            }
            if !cops.contains(c.contact) {
                match c.cover.take() {
                    Some(other) => (c.contact, c.there) = (other, false),
                    None => end = Some(End::Flees),
                }
            }
        }
        let officer = cops.get(c.contact).ok().map(|x| x.0.at);
        let by = officer.map_or(at, flat);
        let near = by.distance(at);
        let taken = !matches!(c.stage, Stage::Approach);
        let custody = c.stage.custody();
        let aid = medics.iter().rev().find(|m| m.who == who).map(|m| m.what).filter(|_| custody);
        if aid == Some(Aid::Taken) {
            // Theirs now, whatever the officers were about to do.
            c.asks = None;
            end = Some(End::Hospital);
        } else if end.is_some() || c.rides() {
            // Decided, or nobody on foot is needed.
        } else if !custody && (stars > 0 && c.stage != Stage::Fight || c.drop) {
            // The officers have something worse to do.
            end = Some(match () {
                _ if !taken => End::Nothing,
                _ if deed.crime() => End::Flees,
                _ => End::WalksOn,
            });
        } else if unseen(at, PLAYED) && (seated.is_none() || !custody) {
            let caught = custody || taken && c.outcome == Outcome::Arrest && (c.answer != Answer::Runs || c.caught);
            if caught && !custody {
                out.arrested.write(Arrested { who, by: c.contact });
            }
            end = Some(match () {
                _ if caught => End::Gone,
                _ if taken => End::WalksOn,
                _ => End::Nothing,
            });
        }

        // The words, for a player who stands near.
        let close = mark.at.distance(spot) < EARSHOT;
        let officer_says = |out: &mut Out, text: &str| {
            if close {
                out.shout(&format!("{them}{text}"));
            }
        };
        let says = |out: &mut Out, text: &str| {
            if close {
                out.say.write(Say { who: name.into(), text: text.into(), seconds: 2.5, kind: Spoken::Street });
            }
        };
        let late = t > c.stage.limit();
        let mut next = None;
        if end.is_none() {
            match c.stage {
                Stage::Approach => {
                    let reached = if seated.is_some() { c.there } else { near < SPEAKS };
                    if reached {
                        next = Some(Stage::Order);
                    } else if late {
                        end = Some(End::Nothing);
                        let free = |q: &Vec2| nav::stands(g.solids, officer.map_or(spot.y, |o| o.y), *q, g.cars);
                        let window = seated.and_then(|car| p.car(car)).map(|v| windows(&v.plan));
                        let why = match window {
                            _ if !free(&by) => "wedged in where they stand",
                            Some(all) if !all.iter().any(free) => "no room at any window",
                            _ => "too long a way",
                        };
                        info!("{now:.1} an officer at {by:.1} does not get to somebody at {at:.1}, {near:.1} m away: {why}");
                    } else if t > RELIEF
                        && c.said == 0
                        && let Some(other) = c.cover
                        && p.person(other).is_some_and(|f| flat(f.at).distance(at) < near)
                    {
                        // Something holds the first one up.
                        c.said = 1;
                        (c.contact, c.cover, c.post) = (other, Some(c.contact), None);
                    }
                }
                Stage::Order => {
                    if c.said == 0 {
                        c.said = 1;
                        let text = match deed {
                            Deed::Small => "Excuse me! One moment, please.",
                            Deed::Driving => "Good day. Your papers, please.",
                            _ if deed.armed() => "Police! Hands up! On your knees!",
                            _ => "Police! Stay right there!",
                        };
                        officer_says(&mut out, text);
                        if deed.crime() && close {
                            out.voice(c.contact, if deed.armed() { Cue::Hands } else { Cue::Stop });
                        }
                    }
                    if late {
                        next = Some(match c.answer {
                            Answer::Complies => Stage::Yield,
                            Answer::Argues => Stage::Argue,
                            Answer::Runs if seated.is_none() => Stage::Flight,
                            Answer::Fights if seated.is_none() => Stage::Fight,
                            _ => Stage::Yield,
                        });
                    }
                }
                Stage::Argue => {
                    if c.said == 0 {
                        c.said = 1;
                        says(&mut out, excuse(deed, c.n));
                    }
                    if late {
                        next = Some(Stage::Yield);
                    }
                }
                Stage::Flight => {
                    if c.said == 0 {
                        c.said = 1;
                        officer_says(&mut out, "Stop! Police!");
                    }
                    if !c.caught && t > LOST {
                        officer_says(&mut out, "Let them go. We know the face.");
                        end = Some(End::Flees);
                    } else if near < 1.7 || late {
                        next = Some(Stage::Yield);
                    }
                }
                Stage::Fight => {
                    case.shot_at = now;
                    if c.said == 0 {
                        c.said = 1;
                        out.give.write(GiveWeapon { who, weapon: "pistol".into(), rounds: 12 });
                        c.ask_at = now + 0.6;
                    } else if now >= c.ask_at
                        && let Some(target) = officer
                    {
                        c.ask_at = now + 1.1;
                        out.attack.write(Attack { who, target: target + Vec3::Y * 1.1, skill: 0.25 });
                    }
                    if late {
                        case.shot_at = f64::NEG_INFINITY;
                        next = Some(Stage::Yield);
                    }
                }
                Stage::Yield => {
                    let arrest = c.outcome == Outcome::Arrest;
                    if arrest && seated.is_some() {
                        // Out of the car first.
                        if now >= c.ask_at {
                            if c.said == 0 {
                                c.said = 1;
                                officer_says(&mut out, "Step out of the car, please.");
                            }
                            c.ask_at = now + 1.5;
                            out.get_out.write(GetOut { who, dive: false });
                        }
                        if late {
                            end = Some(End::WalksOn);
                        }
                    } else if c.there && t > 0.8 || late && near < 5.0 {
                        next = Some(if arrest { Stage::Cuffs } else { Stage::Talk });
                    } else if late {
                        // Nobody gets to them.
                        end = Some(End::WalksOn);
                    }
                }
                Stage::Talk => {
                    if c.said == 0 {
                        c.said = 1;
                        officer_says(&mut out, reason(deed, c.outcome, c.n));
                    } else if c.said == 1 && t > 2.2 {
                        c.said = 2;
                        if c.answer != Answer::Argues {
                            says(&mut out, excuse(deed, c.n));
                        }
                    }
                    if late {
                        if c.outcome == Outcome::Fine {
                            next = Some(Stage::Write);
                        } else {
                            let words = verdict(c.outcome, c.n);
                            officer_says(&mut out, words.0);
                            says(&mut out, words.1);
                            end = Some(End::WalksOn);
                        }
                    }
                }
                Stage::Write => {
                    let words = verdict(c.outcome, c.n);
                    if c.said == 0 && t > 4.0 {
                        c.said = 1;
                        officer_says(&mut out, words.0);
                    }
                    if late {
                        says(&mut out, words.1);
                        end = Some(End::WalksOn);
                    }
                }
                Stage::Cuffs => {
                    let words = custody_words(c.n);
                    if c.said == 0 {
                        c.said = 1;
                        officer_says(&mut out, words.0);
                        if close {
                            out.voice(c.contact, Cue::Arrest);
                        }
                    }
                    if late {
                        says(&mut out, words.1);
                        out.noise("cuffs", spot);
                        out.arrested.write(Arrested { who, by: c.contact });
                        next = Some(if health < HURT { Stage::Medics } else { Stage::Led });
                    }
                }
                Stage::Medics => {
                    if c.said == 0 {
                        c.said = 1;
                        asks(&mut commands, c, who, Some(health < BADLY));
                        officer_says(&mut out, "You are hurt. Sit down, an ambulance is coming.");
                    }
                    if aid == Some(Aid::Begun) {
                        next = Some(Stage::Treated);
                    } else if aid.is_some() || late {
                        next = Some(if aid == Some(Aid::Patched) { Stage::Led } else { Stage::Aid });
                    }
                }
                Stage::Treated => {
                    if aid == Some(Aid::Patched) {
                        officer_says(&mut out, "Thank you. We take it from here.");
                        next = Some(Stage::Led);
                    } else if aid == Some(Aid::NoWay) || late {
                        next = Some(Stage::Aid);
                    }
                }
                Stage::Aid => {
                    if c.said == 0 {
                        c.said = 1;
                        officer_says(&mut out, "Let me see that. We will patch you up.");
                    }
                    if late {
                        next = Some(Stage::Led);
                    }
                }
                Stage::Led => {
                    let door = led_to(p, &units, c, who, at);
                    let far = door.map_or(f32::INFINITY, |d| d.0.distance(at));
                    if let Some((_, seat)) = door {
                        c.seat = seat;
                    }
                    // Along the pavements, if that is how they go.
                    let left = c.route.as_ref().map_or(far, Route::left);
                    if left < c.nearest.0 - 1.0 {
                        c.nearest = (left, now);
                    }
                    let late = now - c.nearest.1 > c.stage.limit();
                    // On foot because no car came: the one that was sent for may still turn up on the way.
                    let came = came(p, &units, c, who, at).filter(|_| c.tried != [false; 2]);
                    let door_of = |car: Entity| back_door_of(p, &units, car, who, at).map_or(f32::INFINITY, |d| d.0.distance(at));
                    if c.said == 0 {
                        c.said = 1;
                        if c.home {
                            officer_says(&mut out, "No car is free. We walk to the station.");
                        } else if c.tried[0] && c.car == c.unit {
                            officer_says(&mut out, "No car is free. We walk to ours.");
                        }
                    }
                    if c.home && c.said == 2 {
                        let waited = now - c.ask_at;
                        let inside = STATION_ROOM.0.holds(at) && far < 1.0;
                        if unseen(at, STATION_DOOR.1) || inside || at_station(at) && waited > STATION_DOOR.2 {
                            end = Some(End::Gone);
                        } else if waited > c.stage.limit() {
                            // They do not get to the door.
                            (next, end) = otherwise(p, &units, c, deed, who, at, now);
                        }
                    } else if c.home && (far < STATION_DOOR.0 || late && far < 8.0) {
                        // Where something stands before the door they are there a little earlier.
                        (c.said, c.ask_at) = (2, now);
                        info!("{now:.1} somebody in handcuffs is at the station, {:.0} s after the first word", now - c.began);
                        officer_says(&mut out, "Here we are.");
                        out.noise("door", spot);
                    } else if let Some(car) = came.filter(|car| (c.home || *car != c.car) && door_of(*car) < left) {
                        // If they do not get into it, they walk on.
                        c.tried[1] &= !(c.home && brought_in(deed, c.answer));
                        (c.car, c.home, c.route) = (car, false, None);
                        c.nearest = (f32::INFINITY, now);
                    } else if !c.home && (far < 1.3 || late && far < 8.0) {
                        next = Some(Stage::Loads);
                    } else if late || !c.home && far > if c.waited { WALKS.1 } else { WALKS.0 } {
                        if late {
                            info!("{now:.1} somebody in handcuffs gets no further at {at:.0}, {left:.0} m from where they are led");
                        }
                        (next, end) = otherwise(p, &units, c, deed, who, at, now);
                    }
                }
                Stage::Loads => {
                    if seated == Some(c.car) {
                        next = Some(Stage::Rides);
                        if let Ok((mut unit, _)) = units.get_mut(c.car) {
                            (unit.duty, unit.out, unit.since, unit.park, unit.planned_at) = (Duty::Haul(who), false, now, None, 0.0);
                            unit.go.set(Path::default());
                        }
                        info!("{now:.1} somebody is taken away in a police car at {at:.0}, {:.0} s after the first word", now - c.began);
                    } else if late || !usable(&units, c.car, who) {
                        (next, end) = otherwise(p, &units, c, deed, who, at, now);
                    } else if now >= c.ask_at {
                        c.ask_at = now + 1.5;
                        // Where one door is blocked they try the other one.
                        let seat = if t > 6.0 { c.seat ^ 1 } else { c.seat };
                        out.get_in.write(GetIn { who, car: c.car, seat, force: false });
                    }
                }
                Stage::Waits => {
                    if c.said == 0 {
                        c.said = 1;
                        officer_says(&mut out, "Another car is coming for you. Stay here with me.");
                    }
                    if let Some(car) = came(p, &units, c, who, at) {
                        c.car = car;
                        next = Some(Stage::Led);
                    } else if late {
                        info!("{now:.1} no car has come for somebody in handcuffs at {at:.0}: {}", holds_up(p, &units, c.fetch, at));
                        (next, end) = otherwise(p, &units, c, deed, who, at, now);
                    }
                }
                Stage::Rides => {
                    let hauled = units.get(c.car).is_ok_and(|(u, _)| u.duty == Duty::Haul(who));
                    if seated.is_none() {
                        // Pulled out. An officer who stands right there keeps them.
                        if officer.is_some() && near < 12.0 && !c.waited {
                            (next, end) = otherwise(p, &units, c, deed, who, at, now);
                        } else {
                            end = Some(End::Flees);
                        }
                    } else if !hauled && let Some(car) = seated {
                        end = Some(End::LeavesCar(car));
                    }
                }
            }
            if custody && matches!(end, Some(End::WalksOn)) {
                officer_says(&mut out, "No car is free. You will get a letter from us. Go home.");
            }
        }
        if end.is_none() && taken && !c.rides() && mark.car.is_none() && !mark.dead && stars == 0 && now >= p.rounds.back_at {
            let nearest = mark.at.distance(spot).min(officer.map_or(f32::INFINITY, |o| o.distance(mark.at)));
            if nearest < STEP_BACK.0 {
                p.rounds.back_at = now + STEP_BACK.1;
                out.shout("Step back, please! Let us work.");
            }
        }
        if let Some(end) = end {
            no_signs(&mut commands, c, who);
            let ours = people.get(who).is_ok_and(|x| x.7);
            match end {
                End::Gone => {
                    commands.entity(who).try_despawn();
                }
                End::Hospital => {
                    commands.entity(who).try_remove::<Prisoner>();
                }
                End::LeavesCar(car) => {
                    commands.entity(who).try_insert((Prisoner, LeavingCar { car, next: now }));
                }
                End::WalksOn | End::Flees if ours => {
                    release.write(Release { entity: who, to: PEOPLE });
                    if matches!(end, End::WalksOn) {
                        out.walk_on.write(WalkOn { who });
                    }
                    commands.entity(who).try_remove::<Prisoner>();
                    if let Ok((_, mut walk, mut act, ..)) = people.get_mut(who) {
                        (*walk, *act) = (Walk::default(), Act::Move);
                    }
                }
                _ => {}
            }
            info!(
                "{now:.1} a police case at {at:.0} is over in {:?} after {:.0} s: {deed:?}, {:?}, {:?}",
                c.stage,
                now - c.began,
                c.answer,
                c.outcome
            );
            p.closed.push((who, now));
            continue;
        }
        if let Some(stage) = next {
            c.go_on(stage, now);
            if stage == Stage::Treated {
                c.post = None;
            }
            if !matches!(stage, Stage::Medics | Stage::Treated) {
                asks(&mut commands, c, who, None);
            }
        }
        moves(&mut commands, p, &g, &mut plans, &units, &mut cops, &mut people, &mut release, c, deed, who, (spot, yaw), seated);
        told.0.push(InHand { who, deed, by: c.contact, stage: c.stage });
        p.cases.push(case);
    }
}

/// They cannot be taken away in that car. Another one has to come, once. When none does they walk to the officers' own car or to the
/// station, whichever is nearer, and then to the other of the two. Only when neither can be reached they are let go, or when both are
/// too far away for what they have done.
fn otherwise(
    p: &Police,
    units: &Query<(&mut Unit, &Vehicle)>,
    c: &mut Course,
    deed: Deed,
    who: Entity,
    at: Vec2,
    now: f64,
) -> (Option<Stage>, Option<End>) {
    if !c.waited {
        (c.waited, c.fetch, c.fetch_at) = (true, None, 0.0);
        return (Some(Stage::Waits), None);
    }
    if c.stage != Stage::Waits && Some(c.car) == c.fetch {
        // They did not get into the one that came.
        c.fetch = None;
    }
    let own = back_door_of(p, units, c.unit, who, at).map(|d| d.0.distance(at));
    // The only station with a door one can be led through; from Larkhaven it is across the bay.
    let home = station(Vec3::new(at.x, 0.0, at.y)) == STATION;
    let ways = [own, home.then(|| STATION_ROOM.0.outside.distance(at))];
    let ways = ways.into_iter().enumerate().filter_map(|(i, far)| Some((i, far?)));
    let brings = brought_in(deed, c.answer);
    let ways = ways.filter(|(i, far)| !c.tried[*i] && (*far < WALKS.1 || *i == 1 && brings));
    let Some((i, far)) = ways.min_by(|a, b| a.1.total_cmp(&b.1)) else { return (None, Some(End::WalksOn)) };
    c.tried[i] = true;
    (c.home, c.car) = (i == 1, c.unit);
    c.route = if c.home && far > PAVEMENT.0 { p.walks.way(at, STATION_ROOM.0.outside) } else { None };
    let to = if c.home { "to the station" } else { "to the officers' own car" };
    let long = c.route.as_ref().map_or(far, Route::left);
    info!("{now:.1} somebody in handcuffs at {at:.0} is led {to}, {long:.0} m");
    (Some(Stage::Led), None)
}

/// The car that was sent for them, once it stands where they can be led to it.
fn came(p: &Police, units: &Query<(&mut Unit, &Vehicle)>, c: &Course, who: Entity, at: Vec2) -> Option<Entity> {
    c.fetch.filter(|car| {
        let ours = |v: &CarSeen| units.get(*car).is_ok_and(|(u, _)| u.duty == Duty::Fetch(who) && u.collects(p, *car, &v.plan, at));
        usable(units, *car, who) && p.car(*car).is_some_and(ours)
    })
}

/// For the log: where the car stands that was sent for somebody at `at`, and what is before it.
fn holds_up(p: &Police, units: &Query<(&mut Unit, &Vehicle)>, fetch: Option<Entity>, at: Vec2) -> String {
    let Some(car) = fetch else { return "there was none to send".into() };
    let (Some(seen), Ok((unit, _))) = (p.car(car), units.get(car)) else { return "it is gone".into() };
    let (there, speed, left) = (seen.plan.at, seen.velocity.length(), unit.go.left());
    let before = units::stands_there(p, car, there, ahead(seen.plan.yaw));
    format!(
        "it is at {there:.0}, {:.0} m away with {left:.0} m to drive, {speed:.0} m/s, {:?}, before it {before}",
        there.distance(at),
        unit.duty
    )
}

/// Whether there is a back seat for `who` in that police car, and somebody to drive it.
fn usable(units: &Query<(&mut Unit, &Vehicle)>, car: Entity, who: Entity) -> bool {
    units.get(car).is_ok_and(|(unit, vehicle)| {
        let free = |s: usize| vehicle.seats[s].is_none_or(|e| e == who);
        unit.duty != Duty::Lost && !vehicle.on_fire && vehicle.shape > 0.05 && vehicle.model != super::HEAVY_CAR && (free(2) || free(3))
    })
}

/// Where they are led: to the door of the station and in, or to the car they are taken to, and the seat.
fn led_to(p: &Police, units: &Query<(&mut Unit, &Vehicle)>, c: &Course, who: Entity, at: Vec2) -> Option<(Vec2, u8)> {
    match c.home {
        true => Some((if c.said == 2 { into_station(at) } else { STATION_ROOM.0.outside }, c.seat)),
        false => back_door_of(p, units, c.car, who, at),
    }
}

/// Where they walk now on their way along the pavements, if that is how they go. Before a crossing they wait.
fn led_on(p: &Police, g: &Ground, c: &mut Course, at: Vec2) -> Option<Next> {
    if !c.on_foot() {
        return None;
    }
    if c.route.as_ref()?.off() > PAVEMENT.1 {
        // A fire or a blow has driven them off.
        c.route = p.walks.way(at, STATION_ROOM.0.outside);
    }
    let free = |over: &Crossing, way: &Route, waited: f32| {
        let walk = over.light.and_then(|l| Some(g.signs.0.get(p.walks.junctions.get(l.junction)?)?[l.axis]));
        let cars = p.cars.iter().map(|v| Comes { at: v.plan.at, velocity: v.velocity, half: v.plan.half.y });
        may_cross(way.place(over.from), way.place(over.to), walk, cars, LEADS, waited)
    };
    let next = c.route.as_mut()?.next(at, g.dt, free);
    match next {
        // Whoever waits there is not held up by anything.
        Next::Waits => c.nearest.1 = g.now,
        // The rest is not far.
        Next::End => (c.route, c.nearest) = (None, (f32::INFINITY, g.now)),
        Next::To(_) => {}
    }
    Some(next).filter(|n| *n != Next::End)
}

/// The nearer door to a free back seat of that police car, and that seat. Of a car that drives out of a junction first it is where that
/// is going to stand.
fn back_door_of(p: &Police, units: &Query<(&mut Unit, &Vehicle)>, car: Entity, who: Entity, at: Vec2) -> Option<(Vec2, u8)> {
    if !usable(units, car, who) {
        return None;
    }
    let (unit, vehicle) = units.get(car).ok()?;
    let stands = p.car(car)?.plan;
    let plan = unit.park.filter(|_| unit.speed.abs() > 0.5).map_or(stands, |q| q.car);
    let doors = [(3, 1.0), (2, -1.0)].into_iter().filter(|(seat, _)| vehicle.seats[*seat as usize].is_none_or(|e| e == who));
    let doors = doors.map(|(seat, side)| (plan.at + right(plan.yaw) * side * DOOR.0 - ahead(plan.yaw) * DOOR.1, seat));
    doors.min_by(|a, b| a.0.distance_squared(at).total_cmp(&b.0.distance_squared(at)))
}

/// The first word, once an officer is there to say it.
fn begin(
    p: &mut Police,
    g: &Ground,
    units: &Query<(&mut Unit, &Vehicle)>,
    cops: &Cops,
    case: &super::Case,
    (place, seated): (Vec3, Option<Entity>),
    stars: u8,
    rehearsal: &Rehearsal,
) -> Option<Course> {
    let crime = case.deed.crime();
    if stars > 0 || crime && (seated.is_some() || g.now - case.shot_at < QUIET) {
        return None;
    }
    let at = flat(place);
    // The one at the wheel covers, the other one talks.
    let (mut first, mut second): (Option<(Entity, Entity, f32)>, Option<Entity>) = (None, None);
    for cop in p.folk.iter().filter(|f| f.role == Role::Officer && !f.dead && f.car.is_none()) {
        let Ok((body, mine, .., None)) = cops.get(cop.who) else { continue };
        let ours = units.get(mine.unit).is_ok_and(|(u, _)| u.out && u.duty == Duty::Case(case.who));
        if !ours || g.now < mine.down_until {
            continue;
        }
        // By the wheel they count as a little further away.
        let far = flat(body.at).distance(at) + if mine.seat == 0 { 6.0 } else { 0.0 };
        if first.is_none_or(|f| far < f.2) {
            second = first.map(|f| f.0).or(second);
            first = Some((cop.who, mine.unit, far));
        } else {
            second = Some(cop.who);
        }
    }
    let (contact, unit, _) = first?;
    // The other one is just getting out.
    let gets_out = |e: &Entity| *e != contact && p.person(*e).is_some_and(|f| !f.dead && f.car == Some(unit));
    if second.is_none() && units.get(unit).is_ok_and(|(u, _)| g.now - u.since < 1.5 && u.crew.iter().any(gets_out)) {
        return None;
    }
    let from = cops.get(contact).ok()?.0.at;
    if crime && (from.distance(place) > CALLS || !line(g.solids, from + Vec3::Y * 1.6, place + Vec3::Y * 1.2)) {
        return None;
    }
    let mut c = Course::new(if crime { Stage::Order } else { Stage::Approach }, g.now, unit, contact, second);
    let dice = &mut p.rounds.dice;
    c.answer = rehearsal.answer.unwrap_or(answer(case.deed, dice.unit()));
    c.outcome = rehearsal.outcome.unwrap_or(outcome(case.deed, case.saw, c.answer, dice.unit()));
    c.caught = dice.unit() * 100.0 < CAUGHT as f32;
    if let Some(caught) = rehearsal.caught {
        c.caught = caught;
    }
    c.n = dice.roll() as usize % 60;
    info!("{:.1} officers speak to somebody at {at:.0}: {:?}, {:?}, {:?}", g.now, case.deed, c.answer, c.outcome);
    Some(c)
}

/// What the officers and the person do in this frame.
fn moves(
    commands: &mut Commands,
    p: &Police,
    g: &Ground,
    plans: &mut u32,
    units: &Query<(&mut Unit, &Vehicle)>,
    cops: &mut Cops,
    people: &mut People,
    release: &mut MessageWriter<Release>,
    c: &mut Course,
    deed: Deed,
    who: Entity,
    (spot, yaw): (Vec3, f32),
    seated: Option<Entity>,
) {
    let (now, t, at) = (g.now, g.now - c.since, flat(spot));
    let armed = deed.armed() && c.outcome == Outcome::Arrest;
    let kneeling = armed && (c.stage == Stage::Yield || c.stage == Stage::Cuffs && t < 1.0);
    let down = kneeling || matches!(c.stage, Stage::Medics | Stage::Treated);
    let kneels = if down { Some(who) } else { (c.stage == Stage::Aid && c.there).then_some(c.contact) };
    sign::<Kneels>(commands, &mut c.kneels, kneels);
    sign::<Leads>(commands, &mut c.leads, (c.stage == Stage::Led && c.there).then_some(c.contact));
    sign::<Writes>(commands, &mut c.writes, (c.stage == Stage::Write).then_some(c.contact));
    let Some(body) = cops.get(c.contact).ok().map(|x| *x.0) else { return };
    let by = flat(body.at);
    let far = by.distance(at);
    // What burns comes before everything: `officers::act` has them run.
    let fire = |b: &Body| officers::from_fire(p, g.solids, g.cars, b);
    let burns = fire(&body).is_some();

    if !c.rides() && c.stage != Stage::Fight && !burns {
        contact(p, g, plans, cops, c, deed, (at, yaw), seated, by, far);
    }
    if let Some(cover) = c.cover.filter(|_| !c.rides() && c.stage != Stage::Fight && p.level.stars() == 0) {
        // Whoever drives the car out of a junction is not here for that long.
        let drives = units.get(c.unit).is_ok_and(|(u, _)| u.stand.leaves.is_some() && u.crew.iter().find(|e| p.alive(**e)) == Some(&cover));
        let there = cops.get(cover).ok().map(|x| *x.0).filter(|b| fire(b).is_none());
        if let Some(there) = there.filter(|_| !drives || c.stage.hot()) {
            covers(p, g, plans, cops, c, cover, armed, flat(there.at), at, seated);
        }
    }

    let Ok((body, mut walk, mut act, owner, _, sits, _, ours)) = people.get_mut(who) else { return };
    if sits.is_some() || c.stage == Stage::Approach {
        return;
    }
    if !ours {
        release.write(Release { entity: who, to: POLICE });
        commands.entity(who).try_insert(Prisoner);
        return;
    }
    if owner.0 != POLICE {
        return;
    }
    if c.stage == Stage::Loads {
        // Core walks them to the seat.
        if t <= 0.0 {
            (*walk, *act) = (Walk::default(), Act::Move);
        }
        return;
    }
    *walk = Walk::default();
    let look = (far > 0.3).then_some(yaw_of(by - at));
    let cuffed = c.stage.custody() || c.stage == Stage::Cuffs && t > 1.6;
    if let Some(to) = fire(body).filter(|_| c.stage != Stage::Fight) {
        walk.way = c.walker.way(g.solids, g.cars, body.at, to, now, g.dt, plans);
        walk.speed = 2.6;
        act.set_if_neq(if cuffed { Act::Cuffed } else { Act::Move });
        return;
    }
    let what = match c.stage {
        Stage::Argue => Act::Talk,
        Stage::Talk if (2.2..4.0).contains(&t) => Act::Talk,
        Stage::Yield | Stage::Cuffs if !cuffed && c.outcome == Outcome::Arrest => Act::HandsUp,
        Stage::Fight => Act::Aim(0.0),
        _ if cuffed => Act::Cuffed,
        _ => Act::Move,
    };
    act.set_if_neq(what);
    walk.face = look;
    match c.stage {
        // Hands on the back.
        Stage::Cuffs => walk.face = look.map(|l| l + std::f32::consts::PI),
        Stage::Flight => {
            let stale = c.goal.is_none_or(|(to, until)| now > until || to.distance(at) < 2.0);
            if stale {
                let from = yaw_of((at - by).normalize_or(Vec2::Y));
                let open = |turn: &f32| nav::clear(g.solids, body.at, at + ahead(from + turn) * 9.0, g.cars);
                let turn = [0.0, 0.5, -0.5, 1.0, -1.0, 1.6, -1.6].into_iter().find(open).unwrap_or(0.0);
                c.goal = Some((at + ahead(from + turn) * 24.0, now + 3.0));
            }
            let to = c.goal.map_or(at, |x| g.solids.ashore(x.0));
            walk.way = c.walker.way(g.solids, g.cars, body.at, to, now, g.dt, plans);
            walk.speed = if c.caught && t > FLEES.1 { FLEES.2 } else { FLEES.0 };
            walk.face = None;
        }
        // Never a step without the officer.
        Stage::Led if c.there => {
            walk.face = None;
            if let Some(to) = led_on(p, g, c, at).or_else(|| led_to(p, units, c, who, at).map(|d| Next::To(d.0))) {
                match to {
                    Next::To(to) => {
                        walk.way = c.walker.way(g.solids, g.cars, body.at, to, now, g.dt, plans);
                        walk.speed = LEADS;
                    }
                    _ => walk.face = Some(yaw),
                }
            }
        }
        _ => {}
    }
}

/// The side of somebody at `at` that is not where the medics come from, for an officer at `by`.
fn away(p: &Police, at: Vec2, by: Vec2) -> Vec2 {
    let medics = p.folk.iter().filter(|f| f.role == Role::Medic && !f.dead && f.car.is_none()).map(|f| flat(f.at));
    let near = medics.filter(|m| m.distance(at) < 20.0).min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)));
    near.map_or(by - at, |m| at - m).normalize_or(Vec2::Y)
}

/// Where an officer can stand to talk to the driver of a car, best first. The driver sits on the left; where that is walled in, they
/// come from the other side.
fn windows(car: &Plan) -> [Vec2; 4] {
    [(-1.0, 0.3), (-1.0, -0.9), (-1.0, 1.4), (1.0, 0.3)]
        .map(|(side, along)| car.at + right(car.yaw) * side * (car.half.x + 0.7) + ahead(car.yaw) * along)
}

/// The officer who talks to them.
fn contact(
    p: &Police,
    g: &Ground,
    plans: &mut u32,
    cops: &mut Cops,
    c: &mut Course,
    deed: Deed,
    (at, yaw): (Vec2, f32),
    seated: Option<Entity>,
    by: Vec2,
    far: f32,
) {
    let me = c.contact;
    // Theirs is the car they are talked to in, not the one they are put into.
    let window = seated.filter(|car| *car != c.car).and_then(|car| p.car(car)).map(|v| v.plan);
    if let Some(car) = window {
        let y = cops.get(me).map_or(0.0, |x| x.0.at.y);
        let all = windows(&car);
        // Nobody who is there leaves because a car creeps past.
        let stays = all.into_iter().find(|q| c.there && by.distance(*q) < 1.6);
        let to = stays.or(all.into_iter().find(|q| nav::stands(g.solids, y, *q, g.cars))).unwrap_or(all[0]);
        c.there = by.distance(to) < if c.there { 1.6 } else { 0.9 };
        let speaks = c.there && c.stage != Stage::Approach;
        send(cops, g, plans, me, (!c.there).then_some((to, officer::DRAWN_WALK)), car.at, if speaks { Act::Talk } else { Act::Move });
        return;
    }
    if c.stage == Stage::Led {
        // Beside them, a little behind, on their right; through a door right behind them.
        let (beside, behind) = if c.home && c.said == 2 { (0.0, 0.9) } else { (0.6, 0.2) };
        let to = at + right(yaw) * beside - ahead(yaw) * behind;
        c.there = far < if c.there { 2.0 } else { 1.2 };
        let gap = by.distance(to);
        let speed = if gap > 1.0 { officer::DRAWN_WALK } else { LEADS + 0.5 * gap };
        send(cops, g, plans, me, Some((to, speed)), at, Act::Move);
        if gap < 1.0
            && let Ok((_, _, mut walk, ..)) = cops.get_mut(me)
        {
            walk.face = Some(yaw);
        }
        return;
    }
    if c.stage == Stage::Treated {
        let to = c.goal.get_or_insert_with(|| (at + away(p, at, by) * ROOM.0, f64::INFINITY)).0;
        c.there = false;
        send(cops, g, plans, me, (by.distance(to) > 0.5).then_some((to, officer::DRAWN_WALK)), at, Act::Move);
        return;
    }
    let reach = if matches!(c.stage, Stage::Cuffs | Stage::Aid) { 0.75 } else { CONTACT.0 };
    c.there = far < if c.there { CONTACT.1 } else { CONTACT.0 + 0.3 };
    let to = at + (by - at).normalize_or(Vec2::Y) * reach;
    let (goes, speed) = match c.stage {
        // They call from where they are, and stand by the door.
        Stage::Order | Stage::Loads => (false, 0.0),
        Stage::Cuffs | Stage::Aid => (far > reach + 0.15, officer::SEARCH_WALK),
        Stage::Flight => (true, officer::RUN),
        _ if far > 9.0 => (!c.there, officer::RUN),
        _ => (!c.there, officer::DRAWN_WALK),
    };
    let what = match c.stage {
        Stage::Order | Stage::Yield if deed.armed() => Act::Aim(0.0),
        Stage::Talk | Stage::Write | Stage::Cuffs => Act::Talk,
        Stage::Order => Act::Talk,
        _ => Act::Move,
    };
    send(cops, g, plans, me, goes.then_some((to, speed)), at, what);
}

/// The officer who stands by. They keep one place for as long as the person stays where they are.
fn covers(
    p: &Police,
    g: &Ground,
    plans: &mut u32,
    cops: &mut Cops,
    c: &mut Course,
    me: Entity,
    armed: bool,
    mine: Vec2,
    at: Vec2,
    seated: Option<Entity>,
) {
    let window = seated.filter(|car| *car != c.car).and_then(|car| p.car(car)).map(|v| v.plan);
    let y = cops.get(me).map_or(0.0, |x| x.0.at.y);
    let far = mine.distance(at);
    let aims = armed && matches!(c.stage, Stage::Order | Stage::Yield | Stage::Cuffs);
    let what = if aims { Act::Aim(0.0) } else { Act::Move };
    let speed = if far > 9.0 { officer::RUN } else { officer::DRAWN_WALK };
    let to = match c.stage {
        Stage::Order | Stage::Loads => None,
        Stage::Flight => (far > 3.0).then_some((at + (mine - at).normalize_or(Vec2::Y) * COVER, officer::RUN)),
        // Behind them, and not at every step.
        Stage::Led => {
            c.post = None;
            (far > 4.0).then_some((at + (mine - at).normalize_or(Vec2::Y) * COVER, officer::DRAWN_WALK))
        }
        _ => {
            if c.post.is_none_or(|(_, then)| then.distance(at) > MOVED) {
                let side = |car: Plan, s: f32| car.at + right(car.yaw) * s * (car.half.x + 0.7) - ahead(car.yaw) * car.half.y;
                let medics = c.stage == Stage::Treated;
                let from = yaw_of(if medics { away(p, at, mine) } else { (mine - at).normalize_or(Vec2::Y) });
                let round = |turn: f32| at + ahead(from + turn) * if medics { ROOM.1 } else { COVER };
                // Not beside the one who talks, and with a clear line for both.
                let talks = p.person(c.contact).map_or(mine, |f| flat(f.at));
                let free = |q: &Vec2| nav::stands(g.solids, y, *q, g.cars) && q.distance(talks) > 1.5;
                let spot = match window {
                    Some(car) => [side(car, 1.0), side(car, -1.0)].into_iter().find(free),
                    // Straight behind them stands the other one then.
                    None if medics => [0.8, -0.8, 1.2, -1.2, 0.0].map(round).into_iter().find(free),
                    None => [0.0, 0.8, -0.8, 1.5, -1.5].map(round).into_iter().find(free),
                };
                c.post = Some((spot.unwrap_or(mine), at));
            }
            c.post.map(|x| x.0).filter(|to| to.distance(mine) > 0.7).map(|to| (to, speed))
        }
    };
    send(cops, g, plans, me, to, at, what);
}
