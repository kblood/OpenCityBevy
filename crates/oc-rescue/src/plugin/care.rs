//! Medics at work: to the patient, on their knees, and then either the patient gets up or the stretcher comes.

use super::{CarSeen, Duty, Folk, Hand, Job, LENT, Out, PEOPLE, Rescue, Task, Unit, Work, spot, upon};
use crate::{
    Plan, ahead,
    calls::Need,
    care, flat, nav, right, stretcher,
    wants::{Aid, HoldRear, Lifts, Loads, Patient, Stretcher},
    wrap, yaw_of,
};
use bevy::prelude::*;
use oc_city::collide::World as Solids;
use oc_contract::{Body, Clock, Dead, GetOut, Health, Release, Role, Town, Walk};

/// How many they take along.
const BEDS: u8 = 2;
/// They look for more patients this near while they are there.
const ROUND: f32 = 40.0;
/// Nobody is pushed further than this on the stretcher: they are helped where they lie.
const PUSHES: f32 = 60.0;
/// But whoever is badly hurt and in custody has nowhere else to go: that far, as long as there is time for it. They need about a second
/// for each metre there and back, and of the time they may work so many are left without lifting and pushing in.
const PUSHES_KEPT: f32 = 90.0;
const LEFT: f32 = 110.0;
/// Whoever has further to go takes the stretcher along at once, instead of coming back for it.
const AFAR: f32 = 26.0;
/// Seconds on their knees, to lift somebody over, and to push the stretcher in.
const HELPS: f64 = 6.0;
const LIFTS: f64 = GRIPS + OVER + 0.1;
const STOWS: f64 = 2.0;
/// Seconds that the stretcher takes out of the ambulance.
const COMES_OUT: f64 = 1.5;
/// They get their hands under somebody first, and it takes so long to lift them over.
const GRIPS: f64 = 0.7;
const OVER: f64 = 1.4;
/// So high is the floor of the ambulance.
const FLOOR: f32 = 0.45;
/// Whoever comes for the stretcher opens the doors when they are this near.
const OPENS: f32 = 3.5;
/// After so many seconds they take a step as done if they are near, and give up if not.
const PATIENCE: f64 = 18.0;
/// Whoever is to fetch the stretcher and has not come away from where they stood after so many seconds leaves it to the other one.
const STUCK: f64 = 5.0;
/// After so many seconds they take the stretcher out from the corner of the ambulance: a car stands too close behind it.
const CORNER: f64 = 8.0;
/// They run with an empty stretcher as long as it is further than this.
const RUNS: f32 = 8.0;
/// It never moves faster than this, m/s, whatever they do.
const ROLLS: f32 = 6.0;
/// A car that is no faster than this stands, and one further than this from the stretcher is not in its way.
const STANDS: f32 = 0.3;
const NEAR: f32 = 12.0;
/// The stretcher waits beside the patient where whoever pushed it left it, if it is this near.
const THERE: f32 = 2.6;
/// Seconds more for each metre they push it.
const PER_METRE: f64 = 0.7;
/// Whoever lies further to the right of the ambulance than this does not lie in the road.
const KERB: f32 = 1.5;
/// So far to the side of the patient the stretcher needs room, and whoever pushes it.
const ASIDE: f32 = 2.75;
/// Officers are told that a medic comes when one is this near, so that they make room in time.
const COMES: f32 = 5.0;
/// Whoever got up and went further than this has to be followed.
const MOVED: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    /// To the patient.
    Walk,
    Help,
    /// One gets the stretcher.
    Fetch,
    Bring,
    Lift,
    Carry,
    /// Nobody lies on it, and it goes back into the ambulance.
    Return,
    Stow,
    /// The patient is on their feet.
    Up,
}

#[derive(Clone, Debug)]
pub struct Care {
    patient: Entity,
    at: Vec2,
    /// Whose they were.
    owner: &'static str,
    ours: bool,
    /// Alive, and in custody: they stay whose they are until they lie on the stretcher.
    living: bool,
    /// The officers know that a medic comes.
    told: bool,
    /// In a car, out of which they have to be lifted first; and when to ask for that again.
    sits: bool,
    ask_at: f64,
    step: Step,
    since: f64,
    up: bool,
    /// They still have to take the stretcher out before they go.
    takes: bool,
    stretcher: Option<Entity>,
    /// When it came out of the doors.
    out_at: f64,
    /// Somebody pushes it.
    rolls: bool,
    /// It comes to the other side of the patient, away from those who drive past.
    aside: bool,
    /// Where the stretcher is.
    bed: (Vec2, f32),
    /// The other one cannot get to the stretcher, so this one does it all.
    alone: Option<Entity>,
    /// Where they were when they were sent for it.
    from: Vec2,
}
impl Care {
    /// Somebody lies on the stretcher.
    pub fn holds(&self) -> bool {
        matches!(self.step, Step::Lift | Step::Carry | Step::Stow)
    }
    #[cfg(test)]
    pub fn gets_up(&mut self) {
        self.up = true;
    }
    fn next(&mut self, step: Step, now: f64) {
        (self.step, self.since) = (step, now);
    }
    fn let_go(&mut self, out: &mut Out) {
        if std::mem::take(&mut self.ours) && !matches!(self.step, Step::Carry | Step::Stow) {
            out.release.write(Release { entity: self.patient, to: self.owner });
        }
    }
    /// They have to leave it as it is.
    pub fn stop(mut self, out: &mut Out, r: &mut Rescue) {
        r.litter.extend(self.stretcher);
        self.let_go(out);
    }
    /// Nothing more to do for this patient. A stretcher that is still out there goes back first.
    fn over(mut self, out: &mut Out, now: f64) -> Work {
        self.let_go(out);
        if self.stretcher.is_none() {
            return Work::None;
        }
        self.rolls = true;
        self.next(Step::Return, now);
        Work::Care(self)
    }
    /// The stretcher comes out of the rear doors, or beside whoever takes it if a car stands close behind them.
    fn take_out(
        &mut self,
        commands: &mut Commands,
        out: &mut Out,
        solids: &Solids,
        van: &Plan,
        ground: f32,
        r: &Rescue,
        by: Entity,
        now: f64,
    ) {
        self.out_at = now;
        self.bed = (doors(van, 1.6), yaw_of(self.at - van.at));
        let cars = standing(r, van.at);
        if !stretcher::fits(self.bed, &cars)
            && let Some(p) = spot(r, by).filter(|p| p.distance(self.bed.0) < NEAR / 2.0)
        {
            self.bed = stretcher::beside(p, self.bed.1, &cars).unwrap_or(self.bed);
        }
        let at = upon(solids, self.bed.0, ground);
        let bed = Body { at, yaw: self.bed.1, velocity: Vec3::ZERO, half: Vec3::new(0.31, 0.45, 1.0) };
        let inside = loads(0.0, van, self.bed, at);
        self.stretcher = Some(commands.spawn((bed, Stretcher::default(), inside)).id());
        (self.takes, self.rolls) = (false, true);
        out.noise("door", at);
    }
}

/// The rear doors of the ambulance, `out` metres behind it.
fn doors(van: &Plan, out: f32) -> Vec2 {
    van.at - ahead(van.yaw) * (van.half.y + out)
}

/// Where the stretcher is seen on its way out: straight back from the floor of the ambulance, and then down to where it stands.
fn loads(share: f32, van: &Plan, bed: stretcher::Bed, at: Vec3) -> Loads {
    const BACK: f32 = 0.6;
    let up = at.y + FLOOR;
    let [inside, behind] = [-1.3, 1.1].map(|out| doors(van, out).extend(up).xzy());
    if share < BACK {
        return Loads { at: inside.lerp(behind, share / BACK), yaw: van.yaw };
    }
    let down = smooth((share - BACK) / (1.0 - BACK));
    Loads { at: behind.lerp(at, down), yaw: van.yaw + wrap(bed.1 - van.yaw) * down }
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The cars that stand near a place.
fn standing(r: &Rescue, near: Vec2) -> Vec<Plan> {
    let stands = |c: &&CarSeen| !c.off_road && c.velocity.length() < STANDS && c.plan.at.distance(near) < NEAR;
    r.cars.iter().filter(stands).map(|c| c.plan).collect()
}

/// To the right for somebody who comes from the ambulance.
fn crosses(c: &Care, van: &Plan) -> Vec2 {
    right(yaw_of((c.at - van.at).normalize_or(Vec2::Y)))
}

/// Beside a car, on the side of the ambulance.
fn beside(car: &Plan, van: &Plan) -> Vec2 {
    let out = right(car.yaw);
    car.at + out * (van.at - car.at).dot(out).signum() * (car.half.x + 0.9)
}

/// Whether somebody who died gets up again, `far` metres from the ambulance.
fn rises(r: &mut Rescue, lies: &Folk, far: f32, now: f64) -> bool {
    let (cause, long) = r.fallen.get(&lies.who).map_or((care::Cause::Shot, 60.0), |f| (f.cause, (now - f.since) as f32));
    (care::gets_up(cause, long, r.dice.unit()) || far > PUSHES) && lies.role != Role::Criminal
}

/// The next patient: the one they came for, or another one near.
fn begin(
    r: &mut Rescue,
    unit: &mut Unit,
    van: &Plan,
    hands: &Query<&mut Hand>,
    patients: &Query<(&mut Health, Option<&Patient>)>,
    now: f64,
) -> Option<Care> {
    let reach = Vec3::new(van.at.x, 0.0, van.at.y);
    let room = unit.carried < BEDS && unit.watch.worked < 85.0;
    let next = unit.job.map(|j| j.who).or_else(|| {
        let i = r.calls.beside(Need::Medic, reach, ROUND).filter(|_| room)?;
        Entity::try_from_bits(i.what)
    })?;
    r.calls.take(next.to_bits(), Need::Medic);
    let kept = patients.get(next).ok().and_then(|p| p.1).filter(|_| r.asked(next) && !r.calls.tried(next.to_bits(), Need::Medic));
    let needs = |f: &&Folk| if f.dead { f.in_reach(&r.cars) } else { kept.is_some() && f.car.is_none() };
    let lies = r.person(next).filter(needs).copied();
    let Some(lies) = lies else {
        unit.job = None;
        return None;
    };
    unit.job = Some(Job { who: next, at: lies.at });
    let far = van.at.distance(flat(lies.at));
    let up = match kept.filter(|_| !lies.dead) {
        Some(p) => !p.badly || far > (LEFT - unit.watch.worked).clamp(PUSHES, PUSHES_KEPT),
        None => rises(r, &lies, far, now),
    };
    // One of our own goes back to work: the crowd would only pull them the other way.
    let own = lies.role == Role::Medic || hands.contains(next);
    // Whoever drove or stood about for others walks on as one of the crowd.
    let owner = if (lies.owner == super::RESCUE || LENT.contains(&lies.owner)) && !own { PEOPLE } else { lies.owner };
    let bed = (doors(van, 1.4), van.yaw);
    let (at, sits) = (flat(lies.at), lies.car.is_some());
    Some(Care {
        patient: next,
        at,
        owner,
        ours: false,
        living: !lies.dead,
        told: false,
        sits,
        ask_at: now,
        step: Step::Walk,
        since: now,
        up,
        takes: unit.on_foot || far > AFAR,
        stretcher: None,
        out_at: f64::MIN,
        rolls: false,
        aside: false,
        bed,
        alone: None,
        from: at,
    })
}

pub fn work(
    mut commands: Commands,
    clock: Res<Clock>,
    town: Res<Town>,
    mut rescue: ResMut<Rescue>,
    mut out: Out,
    mut units: Query<(Entity, &Body, &mut Unit), Without<Stretcher>>,
    mut hands: Query<&mut Hand>,
    mut patients: Query<(&mut Health, Option<&Patient>)>,
    mut beds: Query<(&mut Body, &mut Stretcher)>,
    shown: Query<(Has<Lifts>, Has<Loads>), With<Stretcher>>,
    walks: Query<&Walk, With<Hand>>,
) {
    let r = &mut *rescue;
    let now = clock.seconds;
    for (car, body, mut unit) in &mut units {
        let unit = &mut *unit;
        if unit.duty != Duty::Work || unit.kind.need != Need::Medic {
            continue;
        }
        let van = Plan { at: flat(body.at), yaw: body.yaw, half: unit.kind.half };
        let Some([lead, other]) = unit.hands(r) else { continue };
        let mut c = match std::mem::take(&mut unit.work) {
            Work::Care(c) => c,
            _ => match begin(r, unit, &van, &hands, &patients, now) {
                Some(c) => c,
                None => {
                    unit.set(Duty::Pack, now);
                    continue;
                }
            },
        };
        let both = [lead, other];
        let [lead, other] = c.alone.filter(|one| both.contains(one)).map_or(both, |one| [one; 2]);
        let lies = r.person(c.patient).copied();
        let waiting = !matches!(c.step, Step::Carry | Step::Return | Step::Stow | Step::Up);
        if waiting
            && c.living
            && let Some(f) = lies.filter(|f| f.dead)
        {
            // They came too late, and go on as with others who lie there.
            c.living = false;
            c.up = matches!(c.step, Step::Walk | Step::Help) && rises(r, &f, van.at.distance(flat(f.at)), now);
            if c.step != Step::Walk {
                c.ours = true;
                out.release.write(Release { entity: c.patient, to: super::RESCUE });
            }
        }
        let kept = |who: Entity| r.asked(who) && patients.get(who).is_ok_and(|p| p.1.is_some());
        if waiting && lies.is_none_or(|f| !f.dead && !(c.living && f.car.is_none() && kept(f.who))) {
            // Taken away or up again without us, or nobody waits for us any more.
            info!("{now:.1} the medics leave a patient at {:.0} who is gone or needs them no more", c.at);
            unit.job = None;
            unit.work = c.over(&mut out, now);
            continue;
        }
        if waiting && c.living && c.step != Step::Walk && lies.is_some_and(|f| flat(f.at).distance(c.at) > MOVED) {
            c.rolls = c.stretcher.is_some();
            c.next(Step::Walk, now);
        }
        if let Some(f) = lies.filter(|_| c.step == Step::Walk) {
            let car = f.car.and_then(|car| r.cars.iter().find(|s| s.who == car));
            if c.sits && car.is_none() {
                // Out of the car, perhaps on its other side.
                c.since = now;
            }
            (c.sits, c.at) = (car.is_some(), car.map_or(flat(f.at), |s| beside(&s.plan, &van)));
            let kerb = right(van.yaw);
            c.aside = crosses(&c, &van).dot(kerb) > 0.3 && (c.at - van.at).dot(kerb) < KERB && {
                let cars: Vec<Plan> = r.cars.iter().filter(|s| s.velocity.length() < 0.3).map(|s| s.plan).collect();
                nav::stands(&town.solids, body.at.y, c.at + crosses(&c, &van) * ASIDE, &cars)
            };
        }
        let mut order = |who: Entity, task: Task| {
            if let Ok(mut hand) = hands.get_mut(who)
                && hand.task != task
            {
                hand.task = task;
            }
        };
        // Each way takes longer when no street leads there.
        let patience = PATIENCE + town.solids.car_stop(c.at).map_or(0.0, |s| s.distance(c.at) as f64);
        let far = |who: Entity, to: Vec2| spot(r, who).map_or(f32::INFINITY, |p| p.distance(to));
        let waited = now - c.since;
        let at_doors = |who: Entity| far(who, doors(&van, 0.9)) < if waited > CORNER { 2.2 } else { 1.3 };
        let long = van.at.distance(c.at) as f64 * PER_METRE;
        // One on each side of the patient.
        let across = crosses(&c, &van) * if c.aside { -1.0 } else { 1.0 };
        let sides = [c.at + across * 0.85, c.at - across * 0.85];
        let kneel = |i: usize| Task::Kneel { to: sides[i], facing: c.at };
        // Whoever pushes the stretcher stops there with it.
        let behind = sides[1] - across * 1.9;
        let ground = body.at.y;
        let mut done = false;
        match c.step {
            Step::Walk => {
                let back = doors(&van, 0.9);
                if c.takes && at_doors(other) {
                    c.take_out(&mut commands, &mut out, &town.solids, &van, ground, r, other, now);
                }
                // Without it, if they do not get there.
                c.takes &= waited < PATIENCE;
                if c.takes && far(other, back) < OPENS {
                    out.rear.write(HoldRear { car });
                }
                let to = if c.takes {
                    back
                } else if c.rolls {
                    behind
                } else {
                    sides[1]
                };
                // One alone does it all.
                if other != lead || !c.takes && !c.rolls {
                    order(lead, Task::Go { to: sides[0], run: true });
                }
                if other != lead || c.takes || c.rolls {
                    order(other, Task::Go { to, run: true });
                }
                if c.living && !c.told && far(lead, c.at).min(far(other, c.at)) < COMES {
                    c.told = true;
                    out.aid(c.patient, Aid::Begun);
                }
                let near = far(lead, c.at) < 1.5 || far(other, c.at) < if c.rolls { 3.2 } else { 1.5 };
                if near && !c.sits {
                    (c.ours, c.takes) = (!c.living, false);
                    if c.ours {
                        out.release.write(Release { entity: c.patient, to: super::RESCUE });
                    }
                    let text = match (c.up, c.rolls) {
                        (true, _) if c.living => "Let me have a look at you. Hold still.",
                        (true, _) => "Can you hear me? Stay with us.",
                        (false, true) => "This one comes with us. On the stretcher!",
                        (false, false) => "This one comes with us. Get the stretcher!",
                    };
                    out.says("Medic", text);
                    c.next(Step::Help, now);
                } else if waited > patience + van.at.distance(c.at) as f64 * 0.6 {
                    // Twice as long as they run, from where they got out: what is still to go shrinks faster than time passes.
                    // No way to them.
                    info!("{now:.1} the medics find no way to a patient at {:.0}", c.at);
                    r.calls.give_up(c.patient.to_bits(), Need::Medic);
                    done = true;
                } else if near && now >= c.ask_at {
                    c.ask_at = now + 1.0;
                    out.get_out.write(GetOut { who: c.patient, dive: false });
                }
            }
            Step::Help => {
                order(lead, kneel(0));
                // Until it stands beside them, it needs somebody.
                c.rolls &= other != lead && far(other, behind) > 0.7;
                if c.rolls {
                    order(other, Task::Go { to: behind, run: true });
                } else if other != lead {
                    order(other, kneel(1));
                }
                if c.up && waited > HELPS {
                    if let Ok((mut health, _)) = patients.get_mut(c.patient) {
                        health.now = if c.living { health.now.max(health.full * care::SHARE) } else { care::HEALTH.min(health.full) };
                    }
                    if c.living {
                        r.settled(c.patient);
                        out.aid(c.patient, Aid::Patched);
                    } else {
                        commands.entity(c.patient).try_remove::<Dead>();
                    }
                    out.says("Medic", "There you are. Slowly now.");
                    c.next(Step::Up, now);
                } else if !c.up && waited > HELPS * 0.4 {
                    c.from = spot(r, other).unwrap_or(c.at);
                    c.next(if c.stretcher.is_some() { Step::Bring } else { Step::Fetch }, now);
                }
            }
            Step::Up => {
                order(lead, Task::Stand);
                order(other, Task::Stand);
                if waited > 1.2 {
                    if std::mem::take(&mut c.ours) {
                        out.release.write(Release { entity: c.patient, to: c.owner });
                    }
                    done = true;
                }
            }
            Step::Fetch => {
                let to = doors(&van, 0.9);
                order(lead, kneel(0));
                order(other, Task::Go { to, run: true });
                if far(other, to) < OPENS {
                    out.rear.write(HoldRear { car });
                }
                let stuck = waited > STUCK && far(other, c.from) < 1.0;
                if at_doors(other) {
                    c.take_out(&mut commands, &mut out, &town.solids, &van, ground, r, other, now);
                    c.next(Step::Bring, now);
                } else if other != lead && (stuck || waited > patience) {
                    let left = far(other, to);
                    info!(
                        "{now:.1} a medic does not get to the stretcher, {left:.1} m from it at {:?}: the other one goes",
                        spot(r, other)
                    );
                    order(other, Task::Stand);
                    (c.alone, c.from) = (Some(lead), c.at);
                    c.next(Step::Fetch, now);
                } else if waited > patience + long {
                    if c.living {
                        // It stays where it is, and they are helped where they lie.
                        info!("{now:.1} no medic gets to the stretcher");
                        c.up = true;
                        c.next(Step::Help, now);
                    } else {
                        c.take_out(&mut commands, &mut out, &town.solids, &van, ground, r, other, now);
                        c.next(Step::Bring, now);
                    }
                }
            }
            Step::Bring => {
                // To the other side of the patient, with the stretcher in between.
                order(lead, kneel(0));
                let to = sides[1] - across * 1.3;
                order(other, Task::Go { to, run: far(other, to) > RUNS });
                let left = c.bed.0.distance(c.at);
                let late = waited > patience + 10.0 + long;
                if late && c.living && left > 4.0 {
                    info!("{now:.1} the stretcher does not get to the patient, {left:.0} m from it");
                    c.up = true;
                    c.next(Step::Help, now);
                } else if far(other, to) < 0.7 || left < 1.9 && far(other, c.at) < 2.4 || late {
                    let bed = (c.at - across * 1.0, yaw_of(across) + std::f32::consts::FRAC_PI_2);
                    if left > THERE || stretcher::fits(bed, &standing(r, c.at)) {
                        c.bed = bed;
                    }
                    c.rolls = false;
                    if let Some(bed) = c.stretcher
                        && let Ok((_, mut stretcher)) = beds.get_mut(bed)
                    {
                        (stretcher.who, stretcher.covered) = (Some(c.patient), !c.living);
                    }
                    c.next(Step::Lift, now);
                }
            }
            Step::Lift => {
                // Down to them, and up again with them.
                let task = |to: Vec2| match waited < GRIPS {
                    true => Task::Kneel { to, facing: c.at },
                    false => Task::Handle { to, facing: c.at },
                };
                order(lead, task(sides[0]));
                if other != lead {
                    order(other, task(sides[1] - across * 0.9));
                }
                if waited > LIFTS {
                    if let Some(bed) = c.stretcher
                        && let Ok((_, mut stretcher)) = beds.get_mut(bed)
                    {
                        stretcher.loaded = true;
                    }
                    // From here on the patient is what lies on the stretcher.
                    commands.entity(c.patient).try_despawn();
                    if c.living {
                        r.settled(c.patient);
                        out.aid(c.patient, Aid::Taken);
                    }
                    unit.job = None;
                    c.rolls = true;
                    c.next(Step::Carry, now);
                }
            }
            Step::Carry | Step::Return => {
                let to = doors(&van, 2.6);
                let run = c.step == Step::Return;
                order(other, Task::Go { to, run });
                if other != lead {
                    order(lead, Task::Go { to: to + right(van.yaw) * 1.1, run });
                }
                // With a car close behind the ambulance they get only so near.
                let there = far(other, to) < if waited > 5.0 + long { 3.5 } else { 0.8 };
                if there || waited > patience + 14.0 + long {
                    let bed = (doors(&van, 1.05), van.yaw);
                    if stretcher::fits(bed, &standing(r, van.at)) {
                        c.bed = bed;
                    }
                    c.rolls = false;
                    c.next(Step::Stow, now);
                }
            }
            Step::Stow => {
                order(other, Task::Handle { to: doors(&van, 2.4), facing: van.at });
                if waited > STOWS {
                    if let Some(bed) = c.stretcher.take() {
                        unit.carried += u8::from(beds.get(bed).is_ok_and(|b| b.1.loaded));
                        commands.entity(bed).try_despawn();
                    }
                    out.noise("door", body.at);
                    done = true;
                }
            }
        }
        // Whoever pushes has the stretcher before them, if there is room.
        if c.rolls
            && let Some(p) = spot(r, other)
        {
            // What it points to in the end, and how near to where they stop it turns there.
            let (to, stop, near) = match c.step {
                Step::Carry | Step::Return => (van.at, doors(&van, 2.6), 2.0),
                _ => (c.at, c.at, 4.0),
            };
            let walk = walks.get(other).map_or(Vec2::ZERO, |w| w.way * w.speed);
            // On a long way it goes round whatever they walk round.
            let way = if walk.length() > 0.5 && p.distance(stop) > near { walk } else { to - p };
            let way = way.normalize_or(ahead(c.bed.1));
            // It keeps up with them when they run.
            let quick = if walk.length() > 2.0 { 14.0 } else { 6.0 };
            c.bed = stretcher::roll(c.bed, p, way, (quick * clock.dt).min(1.0), ROLLS * clock.dt, &standing(r, p));
        }
        if let Some(bed) = c.stretcher
            && let Ok((mut place, _)) = beds.get_mut(bed)
        {
            let at = upon(&town.solids, c.bed.0, ground);
            if place.at != at || place.yaw != c.bed.1 {
                (place.at, place.yaw) = (at, c.bed.1);
            }
            // The doors stay open until it is back.
            out.rear.write(HoldRear { car });
            let (lifts, moves) = shown.get(bed).unwrap_or_default();
            if c.step == Step::Lift {
                let share = smooth(((now - c.since - GRIPS) / OVER) as f32);
                commands.entity(bed).try_insert(Lifts { who: c.patient, share });
            } else if lifts {
                commands.entity(bed).try_remove::<Lifts>();
            }
            let still_in = if c.step == Step::Stow { (now - c.since) / STOWS } else { 1.0 - (now - c.out_at) / COMES_OUT };
            if still_in > 0.0 {
                commands.entity(bed).try_insert(loads(1.0 - still_in as f32, &van, c.bed, at));
            } else if moves {
                commands.entity(bed).try_remove::<Loads>();
            }
        }
        if done {
            unit.job = None;
            // If they had to turn back, the patient is somebody else's again.
            unit.work = c.over(&mut out, now);
            for who in [lead, other] {
                if let Ok(mut hand) = hands.get_mut(who) {
                    hand.task = Task::Stand;
                }
            }
        } else {
            unit.work = Work::Care(c);
        }
    }
}
