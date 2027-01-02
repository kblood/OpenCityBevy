//! The cars in the lanes: who may go, who follows whom, and where every car stands.
//!
//! A car sits `s` metres along an edge and plans some way ahead. Before it enters a junction it needs a *grant* for every
//! way up to the next lane that can hold it: the light is open, nobody who goes first is on a way that meets its own, and
//! there is room behind the junction. So nobody stops inside a junction, and two cars never cross there.

use crate::{
    dice::Dice,
    fleet::{self, MODELS, Model, RANK_REACH},
    follow::{Change, MAX_BRAKE, SOFT_BRAKE, slow_for},
    graph::{Class, Graph, Rule, Turn, right_of},
    signals::{Demand, Lights, Pole},
    trouble::{Place, Size, Trouble},
    turn::Round,
    wants::Lamp,
};
use glam::Vec2;
use std::collections::{HashMap, VecDeque};

mod jams;
mod spells;

/// The front bumper stops this far before the line.
const LINE_MARGIN: f32 = 0.55;
/// Slower than this is standing.
const STANDING: f32 = 0.2;
/// Room in front of a car that will not move, to turn out past it.
const TURN_OUT: f32 = 9.0;
/// Over the track of the others in a junction: so far before the end of the place where the two ways meet, which is measured from
/// middle to middle, a tail is past their cars. And with so much between them they drive by.
const PAST_TRACK: f32 = 0.5;
const PASSES_BY: f32 = 0.6;
const PASS_PACE: f32 = 5.0;
/// Who has found no gap to get past something at a junction is let through by the others for the first time, and not again before
/// the second.
const CLAIMS: (f64, f64) = (12.0, 40.0);
/// At a stop sign a driver looks for so long.
const LOOKS: f32 = 0.85;
/// So little beside its lane, on the way back from what it has passed, a car may wait at the line.
const AT_LINE: f32 = 1.0;
/// Room beside somebody on a bicycle: this much a car leaves when it overtakes them, and with less it does not go past.
const BESIDE: f32 = 1.0;
const TIGHT: f32 = 0.6;
/// Room beside what stands there, when a car passes it. For being in its way then, less counts than otherwise: or it would turn out
/// past somebody and still stop for them.
const PAST: f32 = 0.55;
/// A sideways shift counts as an indicator only beyond `ASIDE_ON` metres, and it stops only below `ASIDE_OFF`: in between, what was
/// shown stays. Once shown, an indicator stays for `ASIDE_HOLD` seconds. Without this, a car that stands with a jitter about zero
/// flashes its indicator about every 40 ms.
const ASIDE_ON: f32 = 0.6;
const ASIDE_OFF: f32 = 0.3;
const ASIDE_HOLD: f64 = 1.5;

/// What an indicator shows for a sideways shift at `now`: the dead zone of [`ASIDE_ON`] and [`ASIDE_OFF`], and a change only once
/// `ASIDE_HOLD` seconds have passed since the last one.
fn steady_side(shown: &mut i8, since: &mut f64, shift: f32, now: f64) -> i8 {
    let want = if shift.abs() > ASIDE_ON {
        shift.signum() as i8
    } else if shift.abs() < ASIDE_OFF {
        0
    } else {
        *shown
    };
    if want != *shown && now >= *since + ASIDE_HOLD {
        *shown = want;
        *since = now;
    }
    *shown
}
const PAST_IT: f32 = 0.45;
/// So far behind the car they are when it comes back into its lane.
const BACK_IN: f32 = 2.0;
/// Something that has stood for so long does not just wait. This near behind a junction it leaves no room for a car.
const STAYS: f32 = 20.0;
/// A car that leans against something reports a speed all the time. Whoever stays within so many metres for so many seconds stands.
const WEDGED: (f32, f32) = (0.5, 2.0);
const NO_ROOM: f32 = 9.0;
/// After so many seconds a car that stands takes the place where it is for its own, when it is no more than this beside its line.
const SETTLES: f32 = 3.0;
const BESIDE_LANE: f32 = 1.3;
/// This far before a junction those on bicycles come in from the kerb, to be seen there, and nobody overtakes them any more.
const COMES_IN: f32 = 26.0;
/// So many that stand one behind the other are looked at, to see whether they wait for the light.
const ROW: usize = 12;
/// Room before the bumper to turn round in the road.
const TURN_ROUND: f32 = 4.0;
/// So long a car waits outside a dangerous place that it cannot turn away from, before it dares to go in.
const DARES: f32 = 40.0;
/// Nobody appears this near to a dangerous place.
const SHY: f32 = 25.0;
/// So far before somebody a driver takes their horn for meant.
const HONK_AHEAD: f32 = 22.0;
/// Pushes light things out of the way at this pace.
const PUSH_PACE: f32 = 2.0;
/// An emergency car that stands or creeps is made way for as long as this; then it has arrived.
const SIREN_STANDS: f32 = 20.0;
/// Seconds a car stands at the kerb for sirens.
const YIELDS: f32 = 8.0;
/// After that long it counts so many seconds more, and does not stand for one again before they have run off.
const YIELDED: f32 = 6.0;
/// A siren that halts still comes for this long. Otherwise who is before it creeps on whenever it halts, and stops when it rolls.
const HALTS: f32 = 10.0;
/// Metres a siren takes to come back into its lane after something that it went round, and to go out before it.
const COMES_BACK: f32 = 12.0;
const GOES_OUT: f32 = 8.0;
/// Beside what stands at the kerb a car keeps a little more than what it takes for being in its way.
const FROM_KERB: f32 = 0.33;
/// With less than this to go aside it makes no room worth stopping for.
const WORTH: f32 = 0.4;
/// Two bodies whose heights differ by more than this are on different levels: one may pass over or under the other.
pub const LEVEL: f32 = 2.5;
/// Metres a second squared that a car loses on a slope of 100 %, going uphill only: about half of gravity.
const CLIMB: f32 = 4.9;
/// Cars are kept this far from the player. Up to [`NEARBY`] they are as many as usual, and come within the ring; beyond it there
/// are fewer, [`AFAR_SHARE`] of that number, and they come within the far ring.
pub const FAR: f32 = 280.0;
pub const NEARBY: f32 = 160.0;
pub const AFAR_SHARE: f32 = 0.7;
const RING: (f32, f32) = (28.0, 130.0);
const FAR_RING: (f32, f32) = (NEARBY, 250.0);

// ---- what is on the street besides the traffic --------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Walker,
    /// The player on foot.
    Player,
    /// Parked, wrecked, or driven by somebody else.
    Car,
    PlayerCar,
    /// What lies about: parts of wrecks, broken street furniture, barriers, the dead.
    Junk,
}
#[derive(Clone, Copy, Debug)]
pub struct Thing {
    pub id: u64,
    pub kind: Kind,
    pub at: Vec2,
    pub forward: Vec2,
    /// Half width and half length.
    pub half: Vec2,
    pub velocity: Vec2,
    pub siren: bool,
    /// On the road, not on the pavement.
    pub on_road: bool,
    /// So light that a car can push it away.
    pub light: bool,
    /// A car with nobody at the wheel: it waits for no light.
    pub empty: bool,
    /// The height of the body's bottom, or of a car's middle, on the ground. 0 in a flat town.
    pub y: f32,
}
impl Thing {
    fn person(&self) -> bool {
        matches!(self.kind, Kind::Walker | Kind::Player)
    }
    /// Somebody else's bicycle: the player's too. Every motorbike is wider.
    fn slim(&self) -> bool {
        matches!(self.kind, Kind::Car | Kind::PlayerCar) && self.half.x < 0.34
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Honk(u32),
    /// Turning round in the road it got stuck, and stands across it now.
    Stuck(u32),
    /// The car's front passed the line at the end of a lane, while its light showed this.
    Line {
        car: u32,
        lane: usize,
        lamp: Option<Lamp>,
    },
}

// ---- a car --------------------------------------------------------------------------------------------------------------

/// A stretch the car drives beside its line, in metres of its own distance counter. A lane change is one that only ends.
#[derive(Clone, Copy, Debug)]
struct Aside {
    start: f32,
    full: f32,
    back: f32,
    end: f32,
    /// To the right.
    by: f32,
}
impl Aside {
    fn at(&self, q: f32) -> f32 {
        let ramp = |a: f32, b: f32| {
            let t = ((q - a) / (b - a)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        if q < self.start || q >= self.end {
            0.0
        } else if q < self.full {
            self.by * ramp(self.start, self.full)
        } else if q <= self.back {
            self.by
        } else {
            self.by * (1.0 - ramp(self.back, self.end))
        }
    }
}

/// Whom a car overtakes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slow {
    Car(u32),
    Thing(u64),
}

/// Why a car does not get into a junction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hold {
    Light,
    /// It is not at the line yet, has not stopped there, or was asked to stand.
    Rule,
    Closed,
    /// Somebody gets past something there.
    Claimed,
    /// This car goes first, or is still on a way that crosses.
    First(u32),
    Crosses(u32),
    NoRoom,
    Stranger,
}

#[derive(Clone, Copy, Debug)]
struct Held {
    edge: usize,
    /// The distance counter when the car's middle left it.
    left_at: Option<f32>,
}

#[derive(Clone, Debug)]
pub struct Car {
    pub id: u32,
    pub model: usize,
    pub half: Vec2,
    pub at: Vec2,
    pub forward: Vec2,
    pub speed: f32,
    pub edge: usize,
    pub s: f32,
    /// -1 left, 1 right, 2 hazard.
    pub blinker: i8,
    /// Seconds it has stood.
    pub still: f32,
    /// Seconds it has stood for something other than a red light.
    pub held_up: f32,
    /// Seconds of this standstill without a reason that one can see.
    idle: f32,
    /// The car right before it, if it waits for that one.
    front_car: Option<u32>,
    /// It does not go back to let somebody go first before then.
    yields_at: f64,
    pace: f32,
    ahead: VecDeque<usize>,
    odo: f32,
    aside: Option<Aside>,
    /// The indicator shown for the sideways shift of `aside` (-1, 0 or 1), and since when it has been shown.
    aside_side: i8,
    aside_since: f64,
    passing: bool,
    /// What it needs of the lane against its own while it passes something, and when it last waited for one who does that.
    over: Option<spells::Narrow>,
    lets_at: f64,
    /// Since when it has stood there for them.
    lets_from: f64,
    /// Somebody on a bicycle whom it overtakes now.
    past: Option<Slow>,
    lean: f32,
    /// So far to the right it can go for a siren that comes.
    kerb: f32,
    front: Vec2,
    rear: Vec2,
    /// Turns round in the road; `edge` and `s` are already those it comes to.
    turn: Option<Round>,
    /// Seconds it waits behind something before it does more than honk.
    nerve: f32,
    /// What stands in its way for good, and how far before the bumper.
    faces: Option<(Vec2, f32)>,
    /// It gets neither past that nor round.
    stuck: bool,
    push_until: f64,
    /// It wants to turn round because the danger is ahead.
    shy: bool,
    /// The height of its middle on the road, and how steep the road is there (radians, nose up when going uphill).
    pub y: f32,
    pub pitch: f32,
    /// Seconds it has stood for sirens.
    yielded: f32,
    /// It does not go further than this in this lane, because of a dangerous place.
    stops: Option<(usize, f32)>,
    /// It turns off the street here: the lane, the metre and how fast it is there. See [`Street::leave_at`].
    leaves: Option<(usize, f32, f32)>,
    /// Why it does so no more.
    stays: &'static str,
    dares_until: f64,
    go: bool,
    held: Vec<Held>,
    gate: Option<usize>,
    waited: f32,
    back: f32,
    backed: bool,
    honk_at: f64,
    think_at: f64,
    retry_at: f64,
    /// What it had no room for at the last try, for the log.
    lacks: &'static str,
    /// The others at the junction let it get past something there until the first time. It does not ask again before the second.
    claims: (f64, f64),
    halt_until: f64,
    flee_until: f64,
    reckless_until: f64,
    danger: Vec2,
}
impl Car {
    fn model(&self) -> &'static Model {
        &MODELS[self.model]
    }
    pub fn cycle(&self) -> bool {
        fleet::cycle(self.model)
    }
    pub fn overtakes(&self) -> bool {
        self.past.is_some()
    }
    fn offset(&self, arc: f32) -> f32 {
        self.lean + self.aside.map_or(0.0, |a| a.at(self.odo + arc))
    }
    pub fn passing(&self) -> bool {
        self.passing
    }
    pub fn turning(&self) -> bool {
        self.turn.is_some()
    }
    /// How far it is from the middle of its lane, to the right.
    pub fn off_line(&self) -> f32 {
        self.offset(0.0)
    }
}

/// An edge ahead of a car, with the distance from the car's middle to its start.
type Stretch = (usize, f32);

/// A body seen along a car's route: from `near` to `far` ahead of the car's middle, `left` to `right` across its line.
#[derive(Clone, Copy, Debug)]
struct Span {
    near: f32,
    far: f32,
    left: f32,
    right: f32,
    way: Vec2,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    Car(usize),
    Thing(usize),
}
/// What came of the wish to get past something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Passing {
    /// Nothing stands there.
    Free,
    Goes,
    /// There is a way, but not now.
    Later,
    Never,
}
#[derive(Clone, Copy, Debug)]
struct Ahead {
    what: What,
    span: Span,
    gap: f32,
    speed: f32,
}

// ---- the street ---------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Closed {
    #[default]
    No,
    /// Something stands on it.
    Way,
    /// It leads to a dangerous place.
    Danger,
    Street,
}

pub struct Street {
    pub graph: Graph,
    pub lights: Lights,
    pub cars: Vec<Car>,
    pub events: Vec<Event>,
    /// What there is to say about cars that stand for long, and which thing is before them, until somebody takes it.
    pub jams: Vec<(String, Option<u64>)>,
    things: Vec<Thing>,
    /// How long each thing has stood, and where.
    still: HashMap<u64, (f32, Vec2)>,
    /// Things with a siren, and the player on foot in the road, as places in `things`.
    sirens: Vec<usize>,
    player: Option<usize>,
    /// Ways something stands on, and those that lead into a street nobody gets through.
    closed: Vec<Closed>,
    closed_at: f64,
    /// Lanes with something in them that nobody gets past, and what it is.
    blocked: Vec<(usize, u64)>,
    /// Narrow places where the cars from both sides take turns.
    spells: Vec<spells::Spell>,
    trouble: Trouble,
    /// Lanes that lead into a dangerous place. Empty when there is none.
    barred: Vec<bool>,
    /// The middle and half the length of every lane.
    middles: Vec<(Vec2, f32)>,
    honk_at: f64,
    /// Closed to all, from one end to the other.
    pub shut: Option<(Vec2, Vec2)>,
    now: f64,
    dice: Dice,
    next_id: u32,
    /// So many of the cars that `populate` brings are to be bicycles.
    pub cycles: usize,
}

impl Street {
    pub fn new(graph: Graph, poles: &[Pole], seed: u64) -> Street {
        let lights = Lights::new(&graph, poles);
        let closed = vec![Closed::No; graph.edges.len()];
        let middles = graph.edges.iter().map(|e| (e.path.sample(e.length() / 2.0).0, e.length() / 2.0)).collect();
        Street {
            graph,
            lights,
            cars: vec![],
            events: vec![],
            jams: vec![],
            things: vec![],
            still: HashMap::new(),
            sirens: vec![],
            player: None,
            closed,
            closed_at: 0.0,
            blocked: vec![],
            spells: vec![],
            trouble: Trouble::default(),
            barred: vec![],
            middles,
            honk_at: 0.0,
            shut: None,
            now: 0.0,
            dice: Dice(seed),
            next_id: 1,
            cycles: 0,
        }
    }

    pub fn flees(&self, id: u32) -> bool {
        self.car(id).is_some_and(|c| self.now < c.flee_until)
    }
    /// Something dangerous is or happens there: cars keep away for a while.
    pub fn danger(&mut self, at: Vec2, size: Size) {
        self.trouble.note(self.now, at, size);
    }
    pub fn trouble(&self) -> &Trouble {
        &self.trouble
    }
    /// Is a danger there known already, so that it need not be told again now?
    pub fn knows(&self, at: Vec2) -> bool {
        self.trouble.knows(self.now, at, 24.0)
    }
    /// What this car waits behind and since when, if its driver has time to get out for a look and room to drive on later.
    pub fn puzzled(&self, id: u32) -> Option<(Vec2, f32)> {
        let c = self.car(id).filter(|c| c.aside.is_none() && c.back <= 0.0 && c.turn.is_none())?;
        let e = &self.graph.edges[c.edge];
        let (at, _) = c.faces.filter(|f| f.1 > 2.5)?;
        (!e.way && c.s > c.half.y + 1.0 && self.to_line(c) > 8.0).then_some((at, c.held_up))
    }
    pub fn car(&self, id: u32) -> Option<&Car> {
        self.cars.iter().find(|c| c.id == id)
    }
    fn car_mut(&mut self, id: u32) -> Option<&mut Car> {
        self.cars.iter_mut().find(|c| c.id == id)
    }
    /// Takes a car out of the lanes, for example because it was hit or stolen.
    pub fn take(&mut self, id: u32) -> Option<Car> {
        let i = self.cars.iter().position(|c| c.id == id)?;
        Some(self.cars.remove(i))
    }
    /// Asks a car to slow down to `pace` for the metre `s` of its lane, because it turns off the street there, with its lamp on.
    /// Whoever asks takes it out there; until then it is in the street like any other. An error when it has something else to do, or
    /// too little road. It forgets this when it flees or is asked to wait, when a siren comes, when it has stood for six seconds, and
    /// when it is in that lane no more.
    pub fn leave_at(&mut self, id: u32, lane: usize, s: f32, pace: f32) -> Result<(), &'static str> {
        let Some(c) = self.car(id).filter(|c| c.edge == lane && !c.cycle()) else { return Err("no car in that lane") };
        let room = (c.speed * c.speed - pace * pace).max(0.0) / 3.8 + 5.0;
        let beside = c.aside.is_some() || c.passing || c.past.is_some() || c.turn.is_some() || c.back > 0.0;
        let busy = beside || c.go || !c.held.is_empty() || self.now < c.halt_until.max(c.flee_until);
        if busy {
            return Err("had something else to do");
        }
        if s - c.s < room {
            return Err("too little road to slow down");
        }
        if self.siren(c).is_some() {
            return Err("a siren");
        }
        if let Some(c) = self.car_mut(id) {
            c.leaves = Some((lane, s, pace));
        }
        Ok(())
    }
    /// Does it still mean to leave its lane? If not, why.
    pub fn leaves(&self, id: u32) -> Result<(), &'static str> {
        let c = self.car(id).ok_or("no car in that lane")?;
        match c.leaves {
            _ if c.turn.is_some() => Err("turned round"),
            Some((lane, ..)) if lane == c.edge => Ok(()),
            Some(_) => Err("drove past"),
            None => Err(c.stays),
        }
    }
    /// How fast it is to be where it leaves: 0 lets it wait there.
    pub fn leaves_at_pace(&mut self, id: u32, pace: f32) {
        if let Some(l) = self.car_mut(id).and_then(|c| c.leaves.as_mut()) {
            l.2 = pace;
        }
    }
    /// It drives on after all.
    pub fn stay(&mut self, id: u32) {
        if let Some(c) = self.car_mut(id) {
            c.leaves = None;
        }
    }
    /// The nearest car right before somebody at the wheel who looks along `way`, if it goes the same way.
    pub fn before(&self, at: Vec2, way: Vec2, y: f32) -> Option<u32> {
        let ahead = |c: &Car| (c.at - at).dot(way);
        let near = |c: &&Car| (1.0..HONK_AHEAD).contains(&ahead(c)) && (c.at - at).perp_dot(way).abs() < 2.5 && (c.y - y).abs() <= LEVEL;
        let same = |c: &&Car| c.forward.dot(way) > 0.5 && self.now >= c.halt_until;
        self.cars.iter().filter(near).filter(same).min_by(|a, b| ahead(a).total_cmp(&ahead(b))).map(|c| c.id)
    }
    /// Its driver was honked at and gets on with it: past what holds the car up sooner than otherwise, and a little faster.
    pub fn go_on(&mut self, id: u32) {
        if let Some(c) = self.car_mut(id) {
            if c.held_up > 1.5 {
                c.nerve = c.nerve.min(c.held_up.max(4.0));
            }
            c.pace = c.pace.max((c.pace * 1.12).min(1.15));
        }
    }
    /// Brakes to a stop and stands for so long. 0 lets it go.
    pub fn halt(&mut self, id: u32, seconds: f32) {
        let until = self.now + f64::from(seconds);
        if let Some(c) = self.car_mut(id) {
            c.halt_until = until;
        }
    }
    /// Drives fast and away from `danger`, for the first `reckless` seconds through red lights too.
    pub fn flee(&mut self, id: u32, danger: Vec2, seconds: f32, reckless: f32) {
        let now = self.now;
        let Some(i) = self.cars.iter().position(|c| c.id == id) else { return };
        let roll = self.dice.unit();
        let c = &mut self.cars[i];
        let to = danger - c.at;
        if now >= c.flee_until {
            c.shy = roll < 0.45 && (12.0..80.0).contains(&to.length()) && to.normalize_or_zero().dot(c.forward) > 0.6;
        }
        c.flee_until = now + f64::from(seconds);
        c.reckless_until = now + f64::from(reckless);
        c.halt_until = 0.0;
        c.danger = danger;
        if !c.go && !self.graph.edges[c.edge].way && c.turn.is_none() {
            c.ahead.clear();
        }
        self.plan(i);
    }

    /// One moment of traffic. `walkers` are people who asked for a walk: the junction's place in `lights.shown`, and the axis.
    pub fn step(&mut self, dt: f32, things: &[Thing], walkers: &[(usize, usize)]) {
        if dt <= 0.0 {
            return;
        }
        self.now += f64::from(dt);
        self.events.clear();
        self.things.clear();
        self.things.extend_from_slice(things);
        for t in &mut self.things {
            let (since, place) = self.still.entry(t.id).or_insert((0.0, t.at));
            let slow = t.velocity.length() < 0.3;
            let stays = slow || t.at.distance_squared(*place) < WEDGED.0 * WEDGED.0;
            *since = if stays { *since + dt } else { 0.0 };
            if slow || !stays {
                *place = t.at;
            } else if *since > WEDGED.1 {
                t.velocity = Vec2::ZERO;
            }
        }
        // All of them are in there now, so any more are of things that have gone.
        if self.still.len() > things.len() {
            self.still.retain(|id, _| things.iter().any(|t| t.id == *id));
        }
        self.sirens.clear();
        self.sirens.extend((0..things.len()).filter(|&t| things[t].siren));
        self.player = things.iter().position(|t| t.kind == Kind::Player && t.on_road);
        self.end_spells();
        if self.now >= self.closed_at {
            self.closed_at = self.now + f64::from(jams::COUNTS);
            self.close_ways();
            self.count_idle();
        }
        let demand = self.demand(walkers);
        self.lights.step(dt, &demand);
        for i in 0..self.cars.len() {
            self.plan(i);
        }
        self.grants(dt);
        for i in 0..self.cars.len() {
            if self.cars[i].turn.is_none() {
                self.think(i, dt);
            }
        }
        let drives = |i: usize| self.cars[i].turn.is_none().then(|| self.drive(i, dt));
        let wishes: Vec<Option<(f32, Option<Ahead>, bool)>> = (0..self.cars.len()).map(drives).collect();
        for (i, wish) in wishes.into_iter().enumerate() {
            if let Some((accel, ahead, red)) = wish {
                self.wait(i, dt, ahead, red);
                self.advance(i, accel, dt);
            } else {
                self.go_round(i, dt);
            }
        }
    }

    /// Seconds this thing has stood.
    fn stood(&self, t: &Thing) -> f32 {
        self.still[&t.id].0
    }

    // ---- the way ahead --------------------------------------------------------------------------------------------------

    /// Plans far enough to brake in time, up to a lane that can hold the car.
    fn plan(&mut self, i: usize) {
        loop {
            let c = &self.cars[i];
            let last = c.ahead.back().copied().unwrap_or(c.edge);
            let far: f32 = c.ahead.iter().map(|&e| self.graph.edges[e].length()).sum();
            let reach = far + self.graph.edges[c.edge].length() - c.s;
            if !self.graph.edges[last].way && !c.ahead.is_empty() && reach > 90.0 || c.ahead.len() > 24 {
                return;
            }
            let next = self.choose(i, last);
            self.cars[i].ahead.push_back(next);
        }
    }
    fn choose(&mut self, i: usize, from: usize) -> usize {
        let car = &self.cars[i];
        let flees = self.now < car.flee_until;
        let away = (car.at - car.danger).normalize_or_zero();
        let weight = |&n: &usize| {
            let e = &self.graph.edges[n];
            let mut w: f32 = match e.turn {
                Turn::Straight => 5.0,
                Turn::Right => 2.5,
                Turn::Left => 2.0,
            };
            if e.shifts {
                w *= 0.3;
            }
            if car.cycle() && self.graph.edges[e.next[0]].right.is_some() {
                // Theirs is the lane beside the kerb.
                w *= 0.02;
            }
            if flees {
                let end = e.path.sample(e.length()).1;
                w *= 0.05 + (1.0 + end.dot(away)).max(0.0).powi(3);
            }
            if e.u_turn || e.dead_end || self.graph.edges[e.next[0]].dead_end {
                w *= 1e-4;
            }
            w *= match self.closed[n] {
                Closed::No => 1.0,
                Closed::Way => 1e-6,
                Closed::Danger => 1e-7,
                Closed::Street => 1e-8,
            };
            w
        };
        let next = &self.graph.edges[from].next;
        let mut left = next.iter().map(weight).sum::<f32>() * self.dice.unit();
        for n in next {
            left -= weight(n);
            if left < 0.0 {
                return *n;
            }
        }
        next[0]
    }

    fn route(&self, i: usize, far: f32) -> Vec<Stretch> {
        let c = &self.cars[i];
        let mut route = vec![(c.edge, -c.s)];
        let mut at = self.graph.edges[c.edge].length() - c.s;
        for &e in &c.ahead {
            if at > far {
                break;
            }
            route.push((e, at));
            at += self.graph.edges[e].length();
        }
        route
    }
    /// Place and direction on the car's own track, `arc` metres ahead of its middle.
    fn track(&self, c: &Car, route: &[Stretch], arc: f32) -> (Vec2, Vec2) {
        let (edge, base) = route.iter().rev().find(|(_, base)| *base <= arc).copied().unwrap_or(route[0]);
        let (p, way) = self.graph.edges[edge].path.sample(arc - base);
        (p + right_of(way) * c.offset(arc), way)
    }
    fn span(&self, route: &[Stretch], at: Vec2, forward: Vec2, half: Vec2, y: f32) -> Option<Span> {
        let mut best: Option<(f32, f32, usize, f32)> = None;
        for &(e, base) in route {
            let path = &self.graph.edges[e].path;
            // Most bodies are nowhere near most of the way ahead.
            if path.beyond(at, best.map_or(9.0, |b| b.0.abs())) {
                continue;
            }
            let (s, side) = path.project(at);
            // On a bridge over this road, or under it: not in its way.
            if (y - path.height(s)).abs() > LEVEL {
                continue;
            }
            if side.abs() < 9.0 && best.is_none_or(|b| side.abs() < b.0.abs() - 1e-3) {
                best = Some((side, base + s, e, s));
            }
        }
        let (side, arc, e, s) = best?;
        let way = self.graph.edges[e].path.sample(s).1;
        let (f, r) = (forward.dot(way).abs(), forward.dot(right_of(way)).abs());
        let (along, across) = (half.y * f + half.x * r, half.y * r + half.x * f);
        Some(Span { near: arc - along, far: arc + along, left: side - across, right: side + across, way })
    }
    /// Is a body in the way, keeping `margin` beside the car?
    fn blocks(&self, c: &Car, span: &Span, margin: f32) -> bool {
        let gap = span.near - c.half.y;
        // Already beside it: go on past, unless they touch.
        let margin = if gap < -0.5 { 0.0 } else { margin };
        if (span.near + span.far) / 2.0 <= 0.0 || (gap < -0.5 && span.far <= c.half.y * 0.5) {
            return false;
        }
        let places = [span.near, (span.near + span.far) / 2.0, span.far].map(|q| c.offset(q.max(c.half.y)));
        let (low, high) = places.iter().fold((f32::MAX, f32::MIN), |(l, h), o| (l.min(*o), h.max(*o)));
        span.right > low - c.half.x - margin && span.left < high + c.half.x + margin
    }

    /// Everything in the car's way within `look` metres, in no order.
    fn in_way(&self, i: usize, route: &[Stretch], look: f32) -> Vec<Ahead> {
        let c = &self.cars[i];
        let most = if c.passing { PAST_IT } else { f32::INFINITY };
        let mut found = vec![];
        for (j, o) in self.cars.iter().enumerate() {
            if j == i || o.at.distance_squared(c.at) > (look + 6.0).powi(2) {
                continue;
            }
            let Some(span) = self.span(route, o.at, o.forward, o.half, o.y) else { continue };
            let margin = if o.cycle() && !c.cycle() { TIGHT.min(most) } else { 0.25 };
            if self.blocks(c, &span, margin) {
                let speed = o.speed * o.forward.dot(span.way);
                found.push(Ahead { what: What::Car(j), span, gap: span.near - c.half.y, speed });
            }
        }
        let pushes = self.now < c.push_until;
        for (j, t) in self.things.iter().enumerate() {
            let look = if t.person() { look.min(27.0) } else { look };
            if t.at.distance_squared(c.at) > (look + 6.0).powi(2) || (pushes && t.light) {
                continue;
            }
            let Some(mut span) = self.span(route, t.at, t.forward, t.half, t.y) else { continue };
            if t.person() && span.near - c.half.y < -0.5 {
                // Who touches the side of the car is not before it, and waits for it as it did for them.
                (span.left, span.right) = (span.left + t.half.x, span.right - t.half.x);
            }
            let margin = match t.kind {
                Kind::Player => 0.6,
                Kind::Walker => 0.25,
                _ if t.slim() && !c.cycle() => TIGHT,
                Kind::Car | Kind::PlayerCar | Kind::Junk => 0.3,
            };
            let margin = margin.min(most);
            let speed = t.velocity.dot(span.way);
            let gap = span.near - c.half.y;
            if self.blocks(c, &span, margin) || (t.on_road && self.will_cross(c, t, &span, margin)) {
                found.push(Ahead { what: What::Thing(j), span, gap, speed });
            }
        }
        found
    }
    /// Does something that moves across the road reach the car's track about when the car does?
    fn will_cross(&self, c: &Car, t: &Thing, span: &Span, margin: f32) -> bool {
        let across = t.velocity.dot(right_of(span.way));
        if across.abs() < 0.4 || span.near < c.half.y {
            return false;
        }
        let line = c.offset(span.near);
        let reach = c.half.x + margin;
        // Distance still to go until it is in the way, and until it is out again.
        let (into, out) = if across > 0.0 {
            (line - reach - span.right, line + reach - span.left)
        } else {
            (span.left - line - reach, span.right - line + reach)
        };
        if out < 0.0 {
            return false;
        }
        let (into, out) = (into / across.abs(), out / across.abs());
        let arrive = (span.near - c.half.y).max(0.0) / c.speed.max(2.0);
        into < 3.0 && into < arrive + 1.0 && arrive < out
    }
    /// Metres of free road behind the car, up to 12.
    fn room_behind(&self, i: usize) -> f32 {
        let c = &self.cars[i];
        if c.aside.is_some() {
            return self.room_on_the_way_back(i);
        }
        let side = right_of(c.forward);
        let others = self.cars.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, o)| (o.at, o.forward, o.half));
        let things = self.things.iter().map(|t| (t.at, t.forward, t.half));
        others.chain(things).fold(12.0, |room: f32, (at, forward, half)| {
            let d = at - c.at;
            let (f, r) = (forward.dot(c.forward).abs(), forward.dot(side).abs());
            let (along, across) = (half.y * f + half.x * r, half.y * r + half.x * f);
            if d.dot(c.forward) < 0.0 && d.dot(side).abs() < across + c.half.x + 0.2 {
                room.min((-d.dot(c.forward) - along - c.half.y).max(0.0))
            } else {
                room
            }
        })
    }

    // ---- lights and grants ----------------------------------------------------------------------------------------------

    fn to_line(&self, c: &Car) -> f32 {
        self.graph.edges[c.edge].length() - c.s - c.half.y - LINE_MARGIN
    }
    /// The lines at the lights: the middle of the lane there, the way its cars drive, and may they go straight on, and to the left?
    pub fn stop_lines(&self) -> impl Iterator<Item = (Vec2, Vec2, [bool; 2])> {
        self.graph.edges.iter().enumerate().filter_map(move |(lane, e)| {
            let green = self.lamp(lane)? == Lamp::Green;
            let (at, way) = e.path.sample(e.length());
            // Where the traffic does not turn left there is no arrow to wait for.
            let turns = e.next.iter().any(|&n| self.graph.edges[n].turn == Turn::Left);
            Some((at, way, [green, if turns { self.open(lane, Turn::Left) } else { green }]))
        })
    }
    /// The light at the end of this lane.
    fn lamp(&self, lane: usize) -> Option<Lamp> {
        let e = &self.graph.edges[lane];
        let j = &self.graph.junctions[e.junction];
        if e.way || j.rule != Rule::Signal {
            return None;
        }
        self.lights.controllers[j.cluster].as_ref().map(|c| c.lamp(e.approach))
    }
    /// Does the light at the end of this lane let a car go that turns `turn`? True without lights.
    fn open(&self, lane: usize, turn: Turn) -> bool {
        let e = &self.graph.edges[lane];
        let j = &self.graph.junctions[e.junction];
        j.rule != Rule::Signal || self.lights.controllers[j.cluster].as_ref().is_none_or(|c| c.open(e.approach, turn))
    }
    fn next_turn(&self, c: &Car) -> Turn {
        c.ahead.front().map_or(Turn::Straight, |&n| self.graph.edges[n].turn)
    }

    fn demand(&self, walkers: &[(usize, usize)]) -> Vec<Demand> {
        let mut demand = vec![Demand::default(); self.graph.clusters.len()];
        for &(junction, axis) in walkers {
            if let Some(j) = self.lights.shown.junctions.get(junction)
                && let Some(g) = self.graph.junctions.iter().find(|g| g.id == j.id)
            {
                demand[g.cluster].walkers[axis] = true;
            }
        }
        for c in &self.cars {
            let e = &self.graph.edges[c.edge];
            let j = &self.graph.junctions[e.junction];
            let d = self.to_line(c);
            if e.way || c.leaves.is_some() || j.rule != Rule::Signal || d > 70.0 {
                continue;
            }
            let Some(control) = &self.lights.controllers[j.cluster] else { continue };
            let (a, want) = (e.approach.index(), &mut demand[j.cluster]);
            let near = d < (3.6 * c.speed).clamp(32.0, 60.0);
            if self.next_turn(c) == Turn::Left {
                want.left[a] = true;
                want.left_near[a] |= near;
            } else {
                want.ahead[a] = true;
                // Cars stuck behind one that waits for its arrow do not hold the green.
                let waits = |o: &Car| o.leaves.is_none() && self.next_turn(o) == Turn::Left && !control.gap_left[a];
                let stuck = self.cars.iter().any(|o| o.edge == c.edge && o.s > c.s && waits(o));
                want.ahead_near[a] |= near && !stuck;
            }
        }
        // The player and others who drive themselves are seen too.
        for t in self.things.iter().filter(|t| matches!(t.kind, Kind::Car | Kind::PlayerCar) && t.on_road && self.stood(t) < 60.0) {
            if let Some((lane, s, _)) = self.graph.nearest(t.at, Some(t.forward), 2.8) {
                let e = &self.graph.edges[lane];
                let j = &self.graph.junctions[e.junction];
                if j.rule == Rule::Signal && e.length() - s < if t.velocity.length() < 1.0 { 14.0 } else { 40.0 } {
                    let (a, want) = (e.approach.index(), &mut demand[j.cluster]);
                    (want.ahead[a], want.ahead_near[a]) = (true, true);
                    want.left[a] = true;
                }
            }
        }
        // For a siren the light changes as soon as it may, so that the queue before it moves off.
        for t in self.sirens.iter().map(|&t| &self.things[t]).filter(|t| t.on_road && self.stood(t) < SIREN_STANDS) {
            if let Some((lane, s, _)) = self.graph.nearest(t.at, Some(t.forward), 4.5) {
                let e = &self.graph.edges[lane];
                let j = &self.graph.junctions[e.junction];
                if j.rule == Rule::Signal && e.length() - s < 60.0 {
                    let (a, want) = (e.approach.index(), &mut demand[j.cluster]);
                    *want = Demand { walkers: want.walkers, ..Demand::default() };
                    (want.ahead[a], want.ahead_near[a], want.left[a], want.left_near[a]) = (true, true, true, true);
                }
            }
        }
        demand
    }

    /// The ways from the end of the car's lane up to the next lane that holds it, and that lane.
    fn passage(&self, c: &Car) -> (Vec<usize>, Option<usize>) {
        let ways: Vec<usize> = c.ahead.iter().copied().take_while(|&e| self.graph.edges[e].way).collect();
        let exit = c.ahead.get(ways.len()).copied();
        (ways, exit)
    }

    fn grants(&mut self, dt: f32) {
        // Take back what cannot be used.
        for i in 0..self.cars.len() {
            let c = &self.cars[i];
            if self.graph.edges[c.edge].way {
                continue;
            }
            let d = self.to_line(c);
            let first = !self.cars.iter().any(|o| o.edge == c.edge && o.s > c.s && !o.go);
            let turn = self.next_turn(c);
            let open = self.open(c.edge, turn) || self.now < c.reckless_until;
            if c.go && d > -LINE_MARGIN {
                let need = c.speed * c.speed / (2.0 * d.max(0.01));
                let red = matches!(self.lamp(c.edge), Some(Lamp::Red)) && !open;
                let stuck = c.still > 2.0 && d > 0.0 && !c.passing;
                if red || stuck || (!open && need <= 4.5 && d > 0.0) {
                    let c = &mut self.cars[i];
                    c.go = false;
                    c.held.retain(|h| h.left_at.is_some());
                }
            }
            let c = &mut self.cars[i];
            if c.go || !first || d >= 2.0 || c.speed >= 0.3 {
                c.waited = 0.0;
            } else if open {
                c.waited += dt;
            }
        }
        // Those who go first ask first; among equals, who waited longest.
        let mut order: Vec<usize> = (0..self.cars.len())
            .filter(|&i| {
                let c = &self.cars[i];
                !c.go && c.leaves.is_none() && c.turn.is_none() && !self.graph.edges[c.edge].way && self.to_line(c) < ask_from(c.speed)
            })
            .collect();
        let rank = |i: &usize| {
            let c = &self.cars[*i];
            let e = &self.graph.edges[c.edge];
            // At the lights a lesser road has green on both sides: there only who turns left lets the others go.
            let lesser = e.yields && self.graph.junctions[e.junction].rule != Rule::Signal;
            let gives_way = lesser || self.next_turn(c) == Turn::Left;
            (gives_way && c.waited < PATIENCE, -c.waited, self.to_line(c))
        };
        order.sort_by(|a, b| {
            let (a, b) = (rank(a), rank(b));
            a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)).then(a.2.total_cmp(&b.2))
        });
        for i in order {
            self.grant(i);
        }
    }

    fn grant(&mut self, i: usize) -> bool {
        // Something stands on the way: take another.
        let lane = self.cars[i].edge;
        if self.cars[i].ahead.front().is_some_and(|&n| self.closed[n] != Closed::No) {
            let next = self.choose(i, lane);
            self.cars[i].ahead.clear();
            self.cars[i].ahead.push_back(next);
            self.plan(i);
        }
        if !self.may_go(i) {
            return false;
        }
        let ways = self.passage(&self.cars[i]).0;
        let c = &mut self.cars[i];
        c.go = true;
        c.gate = Some(lane);
        c.held.extend(ways.into_iter().map(|edge| Held { edge, left_at: None }));
        true
    }

    fn may_go(&self, i: usize) -> bool {
        self.hold(i).is_none()
    }
    /// What keeps a car from driving into the junction.
    fn hold(&self, i: usize) -> Option<Hold> {
        let c = &self.cars[i];
        let lane = &self.graph.edges[c.edge];
        let (ways, Some(exit)) = self.passage(c) else { return Some(Hold::Rule) };
        let Some(&first) = ways.first() else { return Some(Hold::Rule) };
        let d = self.to_line(c);
        let reckless = self.now < c.reckless_until;
        if self.now < c.halt_until || self.cars.iter().any(|o| o.edge == c.edge && o.s > c.s && !o.go) {
            return Some(Hold::Rule);
        }
        if !reckless {
            if !self.open(c.edge, self.graph.edges[first].turn) {
                return Some(Hold::Light);
            }
            match self.graph.junctions[lane.junction].rule {
                Rule::Stop if c.waited < LOOKS => return Some(Hold::Rule),
                Rule::Yield if lane.yields && d > 14.0 && c.waited < LOOKS => return Some(Hold::Rule),
                _ => {}
            }
        }
        if !reckless && c.speed * c.speed < 2.0 * SOFT_BRAKE * d.max(0.0) + 0.1 && self.claimed(c) {
            return Some(Hold::Claimed);
        }
        // Nobody turns right across somebody on a bicycle who is beside them at the kerb and goes first.
        let kerb = |o: &Car| {
            let to = o.at - c.at;
            let (ahead, side) = (to.dot(c.forward), to.dot(right_of(c.forward)));
            let first = ahead > 0.0 && o.s > c.s || o.go && ahead > -12.0;
            o.cycle() && o.lean > 1.3 && side > 0.5 && side < 4.5 && ahead < 8.0 && first
        };
        if self.graph.edges[first].turn == Turn::Right
            && let Some(o) = self.cars.iter().find(|o| o.id != c.id && kerb(o))
        {
            return Some(Hold::First(o.id));
        }
        // Who has waited for long goes to have a look, and round what stands there.
        let shut = |w: &usize| match self.closed[*w] {
            Closed::No => false,
            Closed::Way => c.held_up < c.nerve,
            // One who is in the middle of it leaves by any way.
            Closed::Danger => c.held_up < if self.trouble.around(c.at, 0.0).is_some() { 4.0 } else { DARES },
            Closed::Street => true,
        };
        if ways.iter().any(shut) {
            return Some(Hold::Closed);
        }
        // Somebody who goes first, or was first, is on a way that meets ours.
        let meets = |h: usize, w: usize| self.graph.edges[h].zones.iter().find(|z| z.with == w);
        for (k, o) in self.cars.iter().enumerate() {
            if k == i {
                continue;
            }
            if o.gate != Some(c.edge) {
                for h in &o.held {
                    // Where it backs to counts already.
                    let tail = match h.left_at {
                        Some(at) => self.graph.edges[h.edge].length() + o.odo - at - o.half.y,
                        None if o.edge == h.edge => o.s - o.half.y,
                        None => f32::NEG_INFINITY,
                    } - o.back.max(0.0);
                    let shuts = |w: usize, to: f32| tail < to + 0.3 && !(tail > to - 1.5 && self.stands_past(o, c, w));
                    if ways.iter().any(|&w| meets(h.edge, w).is_some_and(|z| shuts(w, z.to))) {
                        return Some(Hold::Crosses(o.id));
                    }
                }
            }
            // One who has waited too long gets a gap from those who can still stop. If that does not help, it is not they who hold it up.
            if o.waited > c.waited
                && o.edge != c.edge
                && self.gets_a_gap(o, c.edge)
                && !reckless
                && c.speed * c.speed < 2.0 * SOFT_BRAKE * d.max(0.0) + 0.1
            {
                let (theirs, to) = self.passage(o);
                if self.open(o.edge, self.next_turn(o))
                    && to.is_some_and(|to| self.room(k, to))
                    && ways.iter().any(|&w| theirs.iter().any(|&h| meets(h, w).is_some()))
                {
                    return Some(Hold::First(o.id));
                }
            }
        }
        if !self.room(i, exit) {
            return Some(Hold::NoRoom);
        }
        self.stranger_comes(c, &ways).then_some(Hold::Stranger)
    }

    /// Does `o` stand, its tail over the way `w`, so that `c` gets by behind it? Only for ways straight on: in a bend a car takes more room.
    fn stands_past(&self, o: &Car, c: &Car, w: usize) -> bool {
        let e = &self.graph.edges[w];
        if e.turn != Turn::Straight || o.still < 1.0 || o.back > 0.0 || c.aside.is_some() {
            return false;
        }
        let wide = c.half.x + c.lean.abs() + PASSES_BY;
        let side = right_of(o.forward) * o.half.x;
        (-2..=2).all(|k| {
            let p = o.at + o.forward * (o.half.y * k as f32 / 2.0);
            [p - side, p + side].into_iter().all(|p| e.path.project(p).1.abs() > wide)
        })
    }
    /// The room a car leaves to something that stands `gap` before it. That is enough to turn out past it; but in a junction it drives
    /// up closer when its tail gets off the track of others by that. Not so far that it could not back into the junction again.
    fn stand_off(&self, c: &Car, gap: f32) -> f32 {
        let e = &self.graph.edges[c.edge];
        let least = c.model().driving.gap;
        // Its tail, if it touched that.
        let tail = c.s - c.half.y + gap;
        let past = e.zones.iter().map(|z| z.to - PAST_TRACK);
        let past = past.filter(|to| tail - to > least - 0.6 && to + c.half.y < e.length() - 0.2);
        past.reduce(f32::max).map_or(TURN_OUT, |to| (tail - to).clamp(least, TURN_OUT))
    }
    /// Can the car back so far in a junction without getting in the way of anybody who may drive there now?
    fn may_back_over(&self, i: usize, need: f32) -> bool {
        let c = &self.cars[i];
        let tail = c.s - c.half.y - need;
        let over = |way: usize| self.graph.edges[c.edge].zones.iter().any(|z| z.with == way && tail < z.to + 0.3);
        let there = |(k, o): (usize, &Car)| k != i && o.held.iter().any(|h| over(h.edge));
        !self.cars.iter().enumerate().any(there) && !self.stranger_comes(c, &[c.edge])
    }

    /// Has this car waited so long that those in `lane` leave it a gap now? From the lane beside its own that is every other car.
    fn gets_a_gap(&self, o: &Car, lane: usize) -> bool {
        let e = &self.graph.edges[o.edge];
        let since = o.waited - if [e.left, e.right].contains(&Some(lane)) { ZIPS } else { PATIENCE };
        since > 0.0 && since % (GAP_FOR + NO_GAP) < GAP_FOR
    }

    /// Do those at the end of this car's lane let somebody from another lane get past something there?
    fn claimed(&self, c: &Car) -> bool {
        let junction = self.graph.edges[c.edge].junction;
        self.cars.iter().any(|o| {
            let there = self.now < o.claims.0 && o.edge != c.edge && self.graph.edges[o.edge].junction == junction;
            there && (o.go || self.open(o.edge, self.next_turn(o)))
        })
    }

    /// Is there room for the car behind the junction, with those who are on their way there?
    fn room(&self, i: usize, exit: usize) -> bool {
        let me = &self.cars[i];
        let mut end = self.graph.edges[exit].length();
        let mut coming = 0.0;
        for (k, o) in self.cars.iter().enumerate() {
            if k == i {
                continue;
            }
            if o.edge == exit {
                end = end.min(o.s - o.half.y + if o.speed > 3.0 { o.speed * 1.5 } else { 0.0 });
            } else if o.go || self.graph.edges[o.edge].way {
                let to = o.ahead.iter().copied().find(|&e| !self.graph.edges[e].way);
                if to == Some(exit) {
                    coming += 2.0 * o.half.y + 2.0;
                }
            }
        }
        // Nor may it wait in the junction for somebody who is out in that lane.
        end = self.narrows().filter(|n| n.0.lane == exit).fold(end, |end, n| end.min(n.0.from));
        let path = &self.graph.edges[exit].path;
        for t in self.things.iter().filter(|t| !t.person() && !t.light && t.velocity.length() < 2.0) {
            if path.beyond(t.at, me.half.x + t.half.x) {
                continue;
            }
            let (s, side) = path.project(t.at);
            if side.abs() < me.half.x + t.half.x && s > 0.0 && s < path.length() {
                end = end.min(s - t.half.y);
            }
        }
        end - coming > 2.0 * me.half.y + 1.5
    }

    /// Somebody who drives themselves will be on these ways in the next seconds, or an emergency car comes.
    fn stranger_comes(&self, c: &Car, ways: &[usize]) -> bool {
        // A siren in a queue or before the junction wants to go on, too: nobody drives across in front of it.
        let waits = |t: &Thing| t.siren && !t.empty && self.stood(t) < SIREN_STANDS;
        self.things.iter().filter(|t| !t.person() && t.on_road && (t.velocity.length() > 2.0 || waits(t))).any(|t| {
            let to = t.at - c.at;
            let way = if t.velocity.length() > 2.0 { t.velocity.normalize() } else { t.forward };
            // In our own lane, before or behind us: we follow each other.
            let along = way.dot(c.forward) > 0.7;
            if along && to.dot(right_of(c.forward)).abs() < 2.5 {
                return false;
            }
            if t.siren && to.length() < 45.0 && way.dot(to) < 0.0 {
                return true;
            }
            (0..=5).any(|k| {
                let p = t.at + t.velocity * (k as f32 * 0.5);
                let wide = 1.0 + t.half.x + 0.3;
                ways.iter().map(|&w| &self.graph.edges[w].path).any(|w| !w.beyond(p, wide) && w.project(p).1.abs() < wide)
            })
        })
    }

    /// Whether this lane lies in the closed street, whichever way it goes.
    fn is_shut(&self, edge: usize) -> bool {
        let e = &self.graph.edges[edge];
        let Some((a, b)) = self.shut.filter(|_| !e.way) else { return false };
        let middle = e.path.sample(e.length() * 0.5).0;
        let along = ((middle - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
        middle.distance(a + (b - a) * along) < 12.0
    }

    /// Does every way from this lane lead into a street nobody gets through?
    fn no_way_on(&self, lane: usize) -> bool {
        let next = &self.graph.edges[lane].next;
        !next.is_empty() && next.iter().all(|&n| matches!(self.closed[n], Closed::Street | Closed::Danger))
    }

    /// Finds the lanes that lead into dangerous places. Those that only lead out of one stay open.
    fn bar_lanes(&mut self) {
        self.trouble.step(self.now);
        self.barred.clear();
        if self.trouble.places.is_empty() {
            return;
        }
        for (e, (middle, half)) in self.graph.edges.iter().zip(&self.middles) {
            let near = |p: &&Place| !e.way && p.at.distance_squared(*middle) < (p.radius + half).powi(2);
            let leads = |p: &Place| {
                let start = e.path.sample(0.0).0.distance(p.at);
                (1..=(e.length() / 5.0) as usize)
                    .map(|n| e.path.sample(n as f32 * 5.0).0.distance(p.at))
                    .any(|d| d < p.radius.min(start - 3.0))
            };
            self.barred.push(self.trouble.places.iter().filter(near).any(leads));
        }
        // Who is in the middle of it does not calm down there.
        for c in &mut self.cars {
            if self.now + 1.0 >= c.flee_until
                && let Some(p) = self.trouble.around(c.at, 0.0).filter(|p| p.hot)
            {
                (c.flee_until, c.danger) = (self.now + 3.0, p.at);
            }
        }
    }
    /// Where a car should stop in its lane, because the lane leads into a dangerous place further on.
    fn stops_at(&self, c: &Car) -> Option<(usize, f32)> {
        let e = &self.graph.edges[c.edge];
        if self.trouble.places.is_empty() || e.way || self.now < c.dares_until || self.trouble.around(c.at, 0.0).is_some() {
            return None;
        }
        let bumper = c.s + c.half.y;
        let steps = ((e.length() - bumper) / 4.0).max(0.0) as usize;
        let first = (0..=steps).map(|n| bumper + 4.0 * n as f32).find(|s| self.trouble.around(e.path.sample(*s).0, 0.0).is_some())?;
        let stop = first - c.half.y - 3.0;
        // Not with its tail in the junction, and not when it is too late to brake.
        let kept = c.stops.is_some_and(|s| s.0 == c.edge);
        (stop > 2.0 * c.half.y + 1.0 && (kept || stop - c.s > c.speed * c.speed / 9.0)).then_some((c.edge, stop.max(c.s)))
    }

    /// Ways that something stands on, or that lead into a street nobody gets through, are closed; cars choose others.
    fn close_ways(&mut self) {
        let still = &self.still;
        self.blocked.retain(|(_, thing)| still.get(thing).is_some_and(|s| s.0 > 2.0));
        self.bar_lanes();
        let some = self.shut.is_some() || !self.blocked.is_empty() || !self.barred.is_empty();
        for w in 0..self.closed.len() {
            let ends = |n: &usize| self.is_shut(*n) || self.blocked.iter().any(|b| b.0 == *n);
            let e = &self.graph.edges[w];
            self.closed[w] = if !some || !e.way {
                Closed::No
            } else if e.next.iter().any(ends) {
                Closed::Street
            } else if e.next.iter().any(|n| self.barred.get(*n) == Some(&true)) {
                Closed::Danger
            } else {
                Closed::No
            };
        }
        if some {
            // Nor into a street that only leads there.
            let ends: Vec<usize> = (0..self.closed.len()).filter(|&e| !self.graph.edges[e].way && self.no_way_on(e)).collect();
            for w in 0..self.closed.len() {
                if !self.graph.edges[w].way || self.closed[w] == Closed::Street {
                    continue;
                }
                if let Some(&end) = self.graph.edges[w].next.iter().find(|n| ends.contains(n)) {
                    // With a danger there somebody who has waited for long may go.
                    let danger = self.graph.edges[end].next.iter().any(|&n| self.closed[n] == Closed::Danger);
                    self.closed[w] = if danger { Closed::Danger } else { Closed::Street };
                }
            }
        }
        for t in self.things.iter().filter(|t| !t.person() && !t.light && self.still[&t.id].0 > 3.0) {
            for ways in &self.graph.clusters {
                for &w in ways {
                    let e = &self.graph.edges[w];
                    if self.graph.junctions[e.junction].at.distance_squared(t.at) > 60.0 * 60.0 {
                        break;
                    }
                    if self.closed[w] != Closed::No {
                        continue;
                    }
                    let on = || {
                        let (s, side) = e.path.project(t.at);
                        let way = e.path.sample(s).1;
                        let (f, r) = (t.forward.dot(way).abs(), t.forward.dot(right_of(way)).abs());
                        side.abs() < t.half.y * r + t.half.x * f + 1.2
                    };
                    // Right behind the junction it leaves no room for anybody to drive out of it, and nobody would ever go.
                    let shuts = |n: &usize| {
                        let lane = &self.graph.edges[*n];
                        if lane.way || lane.path.sample(0.0).0.distance_squared(t.at) > NO_ROOM * NO_ROOM {
                            return false;
                        }
                        let (s, side) = lane.path.project(t.at);
                        s > 0.0 && side.abs() < t.half.x + 0.9
                    };
                    let stays = t.empty || self.still[&t.id].0 > STAYS;
                    if !e.path.beyond(t.at, t.half.x + t.half.y + 1.2) && on() || stays && e.next.iter().any(shuts) {
                        self.closed[w] = Closed::Way;
                    }
                }
            }
        }
    }

    // ---- changing lanes and passing -------------------------------------------------------------------------------------

    fn think(&mut self, i: usize, dt: f32) {
        let now = self.now;
        if self.cars[i].aside.is_some_and(|a| self.cars[i].odo - self.cars[i].half.y >= a.end) {
            (self.cars[i].aside, self.cars[i].passing) = (None, false);
        }
        self.keep_aside(i, dt);
        if self.held(&self.cars[i], &self.route_to_narrows(i), false).is_some() {
            self.lets(i);
        }
        if let Some((lane, s, _)) = self.cars[i].leaves {
            let c = &self.cars[i];
            // Whatever holds it up is dealt with as ever: a car that means to leave does not turn out past anything.
            let why = if c.edge != lane || c.s > s + 3.0 {
                "drove past"
            } else if c.still > 6.0 || c.back > 0.0 {
                "stood behind something"
            } else if c.stops.is_some() {
                "danger ahead"
            } else if now < c.halt_until {
                "was asked to wait"
            } else if now < c.flee_until {
                "fled"
            } else if self.siren(c).is_some() {
                "a siren"
            } else {
                ""
            };
            if !why.is_empty() {
                (self.cars[i].leaves, self.cars[i].stays) = (None, why);
            }
        }
        if let Some(who) = self.cars[i].past {
            self.get_past(i, who);
        }
        if now < self.cars[i].think_at || now < self.cars[i].halt_until {
            return;
        }
        self.cars[i].think_at = now + 0.5 + f64::from(self.dice.unit()) * 0.3;
        let c = &mut self.cars[i];
        // Past what it passed, and nearly in its lane again: nobody has to wait for that any more.
        let nearly = |a: &Aside| c.odo >= a.back && a.at(c.odo).abs() < BESIDE_LANE;
        if let Some(a) = c.aside.filter(|a| (!c.passing || nearly(a)) && c.past.is_none() && c.still > SETTLES) {
            // It was on its way to the middle of its lane and gets no nearer. What stands before it is passed from here.
            let by = a.at(c.odo);
            if by.abs() < BESIDE_LANE {
                (c.aside, c.passing, c.lean) = (None, false, c.lean + by);
            } else {
                self.comes_in_again(i);
            }
        } else if let Some(a) = c.aside {
            // Stuck beside what it passes: back to where it turned out, or as far as its lane goes, and try again later.
            let c = &self.cars[i];
            let way_back = (c.odo + c.half.y - a.start + 0.5).min(self.way_back(c));
            if c.passing && c.still > 6.0 && c.back <= 0.0 && way_back > 1.0 && self.make_room(i, way_back) {
                let c = &mut self.cars[i];
                (c.back, c.retry_at, c.lacks) = (way_back, now + 10.0, "it has gone back");
            }
            return;
        }
        if self.cars[i].back > 0.0 || self.unknot(i) {
            return;
        }
        self.cars[i].stops = self.stops_at(&self.cars[i]);
        if let Some((_, stop)) = self.cars[i].stops
            && self.cars[i].speed < STANDING
            && stop - self.cars[i].s < 40.0
        {
            if self.turn_round(i) {
                return;
            }
            if self.cars[i].held_up > DARES {
                (self.cars[i].dares_until, self.cars[i].stops) = (now + 25.0, None);
            }
        }
        if self.cars[i].shy {
            // The danger is ahead: it brakes, and turns as soon as it stands.
            let c = &self.cars[i];
            if now > c.flee_until || !self.may_turn(c) {
                self.cars[i].shy = false;
            } else if c.speed < STANDING {
                self.cars[i].shy = false;
                if self.turn_round(i) {
                    return;
                }
            }
        }
        if !self.overtake(i) && !self.change_lane(i) {
            let passing = self.pass(i);
            self.lose_patience(i, passing);
        }
    }

    /// What a driver does who cannot get past: push what is light, turn round, and tell those who are still to come.
    fn lose_patience(&mut self, i: usize, passing: Passing) {
        let c = &self.cars[i];
        if c.speed > 1.0 || matches!(passing, Passing::Goes) {
            self.cars[i].stuck = false;
            return;
        }
        if c.held_up < c.nerve || self.graph.edges[c.edge].way && passing == Passing::Free {
            return;
        }
        let route = self.route(i, 40.0);
        let first = self.in_way(i, &route, 20.0).into_iter().min_by(|a, b| a.gap.total_cmp(&b.gap));
        if passing == Passing::Free {
            // At the line, and every way on is closed.
            if first.is_none() && self.no_way_on(c.edge) {
                self.cars[i].stuck = !self.turn_round(i);
            }
            return;
        }
        let Some(first) = first else { return };
        if let What::Thing(t) = first.what {
            if self.things[t].light {
                self.cars[i].push_until = self.now + 6.0;
                return;
            }
            let (lane, id) = (c.edge, self.things[t].id);
            if passing == Passing::Never && !self.graph.edges[lane].way && !self.blocked.contains(&(lane, id)) {
                self.blocked.push((lane, id));
            }
        }
        if self.makes_way(i, first.what) {
            return;
        }
        let c = &self.cars[i];
        // One who only waits for a gap waits longer.
        if passing == Passing::Later && c.held_up < c.nerve + 25.0 {
            return;
        }
        if self.turn_round(i) {
            return;
        }
        let c = &self.cars[i];
        let need = TURN_ROUND + 0.5 - first.gap;
        if self.may_turn(c) && need > 0.5 && self.room_behind(i) > need + 0.8 && c.s - need > c.half.y {
            self.cars[i].back = need;
        } else {
            self.cars[i].stuck = true;
        }
    }

    // ---- turning round --------------------------------------------------------------------------------------------------

    /// Can this car turn round in this street at all?
    fn may_turn(&self, c: &Car) -> bool {
        let e = &self.graph.edges[c.edge];
        // Not over a median, and not with a van.
        !e.way && e.class != Class::Arterial && c.half.y < 3.0 && e.against.is_some_and(|a| a.1 < 8.0)
    }

    /// Turns round in the road, onto the lane against this one. False when there is no room, or somebody comes.
    fn turn_round(&mut self, i: usize) -> bool {
        let c = &self.cars[i];
        let busy = c.aside.is_some() || c.back > 0.0 || c.held.iter().any(|h| h.left_at.is_some());
        if !self.may_turn(c) || busy || c.speed.abs() > STANDING || self.now < c.halt_until {
            return false;
        }
        let e = &self.graph.edges[c.edge];
        let Some((to, _)) = e.against else { return false };
        let (target, base) = (&self.graph.edges[to].path, c.model().wheelbase);
        let way = e.path.sample(c.s).1;
        let (s, side) = target.project(c.rear);
        if c.forward.dot(way) < 0.98 || target.sample(s).1.dot(way) > -0.98 || !(2.0..9.0).contains(&-side) {
            return false;
        }
        // How far the corners may come to the left and to the right of the rear axle's line: a little over the kerb is fine.
        let off = (c.rear - e.path.sample(c.s).0).dot(right_of(way));
        let (left, right) = (e.kerbs().0.max(1.5 - side - off) + off + 0.35, e.kerbs().1 - off + 0.35);
        let fits = |turn: &Round| {
            let end = turn.length();
            (0..=(end / 0.7).ceil() as usize).all(|n| {
                let (at, forward) = turn.pose((n as f32 * 0.7).min(end));
                let reach =
                    |out: Vec2| (at - c.rear).dot(out) + forward.dot(out).abs() * c.half.y + right_of(forward).dot(out).abs() * c.half.x;
                reach(-right_of(way)) < left && reach(right_of(way)) < right && self.free_at(i, at, forward, 0.12)
            })
        };
        // The nose swings out past the line it comes to; where that is too far it ends a little short of it.
        let short = [0.0, 0.4, 0.8].into_iter();
        let mut turns = short.flat_map(|short| {
            let angles = [50.0f32, 45.0, 55.0, 60.0, 40.0, 65.0, 70.0, 75.0].into_iter();
            angles.filter_map(move |a| Round::new(c.rear, way, base, -side - short, a.to_radians()))
        });
        let Some(turn) = turns.find(fits) else { return false };
        let s = target.project(turn.pose(turn.length()).0).0;
        if s < c.half.y + 0.5 || target.length() - s - c.half.y < 1.5 || self.somebody_comes(i, to, s) {
            return false;
        }
        let c = &mut self.cars[i];
        (c.turn, c.edge, c.s, c.lean) = (Some(turn), to, s, 0.0);
        (c.go, c.gate, c.waited, c.held_up, c.still, c.stuck, c.shy) = (false, None, 0.0, 0.0, 0.0, false, false);
        (c.faces, c.stops, c.front_car, c.leaves, c.stays) = (None, None, None, None, "turned round");
        c.held.clear();
        c.ahead.clear();
        self.plan(i);
        true
    }
    /// Will somebody be in the lane `to`, at the metres before `s`, before a car has turned there?
    fn somebody_comes(&self, i: usize, to: usize, s: f32) -> bool {
        self.comes(Some(i), self.cars[i].at, to, s, 4.0)
    }
    /// Is there room in the lane `to` for a car that waits at `at`, beside the street, and is to come into it at the metre `s`?
    pub fn lane_free(&self, at: Vec2, to: usize, s: f32) -> bool {
        !self.comes(None, at, to, s, 6.0)
    }
    /// The car `me`, if it is one of the street, does not count, and nobody may be less than `ahead` metres past `s`.
    fn comes(&self, me: Option<usize>, at: Vec2, to: usize, s: f32, ahead: f32) -> bool {
        let length = |e: usize| self.graph.edges[e].length();
        let cars = self.cars.iter().enumerate().filter(|(k, _)| Some(*k) != me).any(|(_, o)| {
            let at = if o.edge == to {
                o.s
            } else if self.graph.edges[o.edge].way && o.ahead.front() == Some(&to) {
                o.s - length(o.edge)
            } else {
                return false;
            };
            at - o.half.y < s + ahead && s - 8.0 - at - o.half.y < o.speed * o.speed / 5.2 + 1.2 * o.speed + 3.0
        });
        let y = self.height_on(to, s);
        cars || self.things.iter().any(|t| {
            let (to, v) = (at - t.at, t.velocity.length());
            !t.person() && (t.y - y).abs() <= LEVEL && v > 1.0 && t.velocity.dot(to) > 0.0 && to.length() < 14.0 + 3.0 * v
        })
    }
    /// Could the car stand here?
    fn free_at(&self, i: usize, at: Vec2, forward: Vec2, margin: f32) -> bool {
        let plan = |at: Vec2, forward: Vec2, half: Vec2| (at, right_of(forward), forward, half);
        let mine = plan(at, forward, self.cars[i].half + margin);
        let free =
            |o: Vec2, f: Vec2, half: Vec2| o.distance_squared(at) > 100.0 || oc_city::collide::rects(mine, plan(o, f, half)).is_none();
        let y = self.cars[i].y;
        let level = |o: f32| (o - y).abs() <= LEVEL;
        self.cars.iter().enumerate().all(|(k, o)| k == i || !level(o.y) || free(o.at, o.forward, o.half))
            && self.things.iter().all(|t| t.light || !level(t.y) || free(t.at, t.forward, t.half))
    }
    /// One moment of turning round.
    fn go_round(&mut self, i: usize, dt: f32) {
        let c = &self.cars[i];
        let Some(mut turn) = c.turn else { return };
        let (left, back) = turn.leg();
        let end = turn.length();
        let free = [0.5, 1.3].iter().all(|d| {
            let (at, forward) = turn.pose((turn.done + d).min(end));
            self.free_at(i, at, forward, 0.0)
        });
        let waits = !free || turn.rest > 0.0 || self.now < c.halt_until;
        let want = if waits { 0.0 } else { (0.15 + 3.0 * left).sqrt().min(if back { 1.6 } else { 2.5 }) };
        let speed = c.speed.abs();
        let speed = speed + (want - speed).clamp(-5.0 * dt, 2.0 * dt);
        let moved = (speed * dt).min(left);
        turn.done += moved;
        turn.rest = (turn.rest - dt).max(0.0);
        let changes = left - moved < 2e-3 && turn.done < end - 2e-3;
        if changes {
            turn.done += left - moved;
            turn.rest = 0.45;
        }
        let (at, forward) = turn.pose(turn.done);
        let done = turn.done >= end - 2e-3;
        let c = &mut self.cars[i];
        let base = c.model().wheelbase;
        (c.at, c.forward, c.odo) = (at, forward, c.odo + moved);
        (c.front, c.rear) = (at + forward * base / 2.0, at - forward * base / 2.0);
        c.speed = if changes {
            0.0
        } else if back {
            -speed
        } else {
            speed
        };
        c.still = if speed < STANDING { c.still + dt } else { 0.0 };
        c.blinker = -1;
        c.turn = (!done).then_some(turn);
        if done {
            // From where it ended it moves over to the lane's middle.
            let from = c.odo + c.half.y;
            let by = self.graph.edges[c.edge].path.project(at).1;
            c.aside = Some(Aside { start: f32::NEG_INFINITY, full: f32::NEG_INFINITY, back: from, end: from + TURN_OUT, by });
            c.speed = speed;
            c.think_at = self.now + 2.0;
        } else if c.still > 12.0 {
            c.still = 0.0;
            self.events.push(Event::Stuck(c.id));
        }
        self.set_height(i);
    }

    // ---- making room ----------------------------------------------------------------------------------------------------

    /// Leans to the kerb for a siren, and away from the player on foot.
    fn keep_aside(&mut self, i: usize, dt: f32) {
        let c = &self.cars[i];
        let siren = self.siren(c).is_some();
        let (mut lean, mut kerb) = (0.0, 0.0);
        if c.cycle() {
            lean = self.kerbside(c);
            kerb = if siren && lean > 0.75 { lean } else { 0.0 };
        // Who passes something, or somebody, would lean against them, stop there, and shut the way for the siren.
        } else if siren && !c.passing && c.past.is_none() {
            // Right up to the kerb, but not at a junction, where people stand at the corner.
            let e = &self.graph.edges[c.edge];
            let far = e.kerbs().1 - c.half.x - 0.25;
            let want = match (e.way, e.right) {
                (true, _) => WORTH,
                (_, None) if far > 0.9 => far.min((0.12 * self.to_line(c)).max(0.9)),
                _ => 0.9,
            };
            lean = self.free_aside(c, want);
            kerb = lean;
        // Nor does one that is on its way past the player lean back towards them.
        } else if let Some(t) = self.player
            && c.speed < 6.0
            && !c.passing
        {
            let to = self.things[t].at - c.at;
            let (ahead, side) = (to.dot(c.forward), to.dot(right_of(c.forward)));
            if ahead > 0.0 && ahead < 10.0 && side.abs() < 2.4 {
                lean = if side > 0.0 { -0.9 } else { self.free_aside(c, 0.9) };
            }
        }
        // The wheels must roll to move the car aside.
        let mut most = c.speed.abs() * if c.cycle() { 0.2 } else { 0.15 } * dt;
        // But one that stands against something at the kerb would never roll again.
        if !c.cycle() && c.held_up > 5.0 && lean.abs() < c.lean.abs() {
            most = most.max(0.1 * dt);
        }
        let c = &mut self.cars[i];
        c.kerb = kerb;
        c.lean += (lean - c.lean).clamp(-most, most);
        c.yielded = if !siren {
            (c.yielded - 0.3 * dt).max(0.0)
        } else if c.speed >= STANDING {
            c.yielded
        } else if c.yielded < YIELDS && c.yielded + dt >= YIELDS {
            // Enough: it does not stop again as soon as the siren behind it halts for a moment.
            YIELDS + YIELDED
        } else {
            c.yielded + dt
        };
    }
    /// How far a car can go to the right of its lane's middle, up to `want`, without coming to stand against a parked car or somebody
    /// at the kerb.
    fn free_aside(&self, c: &Car, want: f32) -> f32 {
        let path = &self.graph.edges[c.edge].path;
        // It has to roll some way to get out again.
        let reach = c.half.y + 3.0 + want / 0.15;
        let free = self.things.iter().filter(|t| !t.light && t.at.distance_squared(c.at) < (reach + 6.0).powi(2)).map(|t| {
            let (s, side) = path.project(t.at);
            let way = path.sample(s).1;
            let (f, r) = (t.forward.dot(way).abs(), t.forward.dot(right_of(way)).abs());
            let (along, across) = (t.half.y * f + t.half.x * r, t.half.y * r + t.half.x * f);
            let beside = side > 0.5 && s + along > c.s - c.half.y && s - along < c.s + reach;
            if beside { side - across - c.half.x - FROM_KERB } else { want }
        });
        free.fold(want, f32::min).max(0.0)
    }
    /// Where somebody on a bicycle rides, right of the middle of the lane: near the kerb, but clear of parked cars, and further in
    /// before a junction.
    fn kerbside(&self, c: &Car) -> f32 {
        if c.aside.is_some() {
            return c.lean;
        }
        let e = &self.graph.edges[c.edge];
        let want = if e.way || e.right.is_some() || self.to_line(c) < COMES_IN {
            0.7
        } else if matches!(e.class, Class::Downtown | Class::Collector) {
            0.9
        } else {
            e.kerbs().1 - 0.75
        };
        // Not into somebody who is beside them just now.
        let beside = |at: Vec2, half: Vec2| {
            let to = at - c.at;
            let (ahead, side) = (to.dot(c.forward), to.dot(right_of(c.forward)));
            ahead.abs() < half.y + c.half.y + 0.8 && side < 0.0 && side > want - c.lean - half.x - c.half.x - 0.4
        };
        let taken = want < c.lean
            && (self.cars.iter().any(|o| o.id != c.id && beside(o.at, o.half))
                || self.things.iter().any(|t| !t.person() && beside(t.at, t.half)));
        if taken { c.lean } else { want }
    }
    /// How far off the nearest siren is that comes this way.
    fn siren(&self, c: &Car) -> Option<f32> {
        let near = self.sirens.iter().map(|&t| &self.things[t]).filter(|t| self.siren_near(c, t));
        near.map(|t| t.at.distance(c.at)).min_by(f32::total_cmp)
    }
    fn siren_behind(&self, c: &Car) -> bool {
        self.sirens.iter().map(|&t| &self.things[t]).any(|t| self.siren_near(c, t) && t.forward.dot(c.forward) > 0.5)
    }
    /// For a siren that comes towards the car: where in its lane it stops at the latest, and whether it must drive on now. Where
    /// something stands in the siren's own lane, the siren has only this one to get past, and nobody may stop beside that.
    fn meets(&self, c: &Car) -> (Option<f32>, bool) {
        let e = &self.graph.edges[c.edge];
        let Some(over) = e.oncoming.filter(|_| !c.cycle() && !e.way && e.left.is_none()) else { return (None, false) };
        let comes = self.sirens.iter().map(|&t| &self.things[t]).filter(|t| self.siren_near(c, t) && t.forward.dot(c.forward) < -0.5);
        let comes = comes.map(|t| e.path.project(t.at)).filter(|t| t.0 > c.s);
        let Some((siren, side)) = comes.min_by(|a, b| a.0.total_cmp(&b.0)) else { return (None, false) };

        let cars = self.cars.iter().filter(|o| o.id != c.id && !o.cycle() && o.speed.abs() < STANDING);
        let things = self.things.iter().filter(|t| t.on_road && !t.person() && !t.light && (t.empty || !t.siren));
        let things = things.filter(|t| t.velocity.length() < 0.5).map(|t| (t.at, t.forward, t.half, t.y));
        let (front, mut stop, mut on) = (c.s + c.half.y, f32::INFINITY, false);
        for (at, forward, half, y) in cars.map(|o| (o.at, o.forward, o.half, o.y)).chain(things) {
            // On a bridge over this lane, or under it, is nobody on it.
            if e.path.beyond(at, over + 5.0) || (y - c.y).abs() > LEVEL {
                continue;
            }
            let (s, off) = e.path.project(at);
            let way = e.path.sample(s).1;
            let (f, r) = (forward.dot(way).abs(), forward.dot(right_of(way)).abs());
            let (along, across) = (half.y * f + half.x * r, half.y * r + half.x * f);
            // At the kerb it is in nobody's way, and past it there is room again.
            if (off + over).abs() > across + 1.3 || s > siren || s + along + GOES_OUT < c.s - c.half.y {
                continue;
            }
            let line = s - along - COMES_BACK;
            // It may have rolled a little too far. And right after a turn its tail would shut the junction.
            if front > line + 1.5 || line < 2.0 * c.half.y + 2.0 {
                on = true;
            } else {
                stop = stop.min(line - c.half.y);
            }
        }
        // The siren is out in this lane already: then it is too late to drive towards it.
        if on && side + over > 1.0 && siren < e.length() && siren - front < 25.0 {
            return (Some(c.s), false);
        }
        (Some(stop).filter(|s| s.is_finite()), on)
    }
    /// What the car right before a standing siren waits for, for the log: once after five seconds and once more after 20.
    pub fn before_sirens(&self, dt: f32) -> Vec<String> {
        let long = |t: &&Thing| [5.0, 20.0].iter().any(|s| self.stood(t) >= *s && self.stood(t) - dt < *s);
        let stand = self.sirens.iter().map(|&t| &self.things[t]).filter(|t| !t.empty).filter(long);
        let ahead = |t: &Thing, at: Vec2| {
            let to = at - t.at;
            (to.dot(right_of(t.forward)).abs() < t.half.x + 1.0).then(|| to.dot(t.forward)).filter(|d| (2.0..16.0).contains(d))
        };
        let lines = stand.filter_map(|t| {
            let first = self.cars.iter().filter_map(|c| Some((ahead(t, c.at)?, c))).min_by(|a, b| a.0.total_cmp(&b.0));
            let loose = self.things.iter().filter(|o| o.kind == Kind::Car && o.id != t.id).filter_map(|o| Some((ahead(t, o.at)?, o)));
            let loose = loose.min_by(|a, b| a.0.total_cmp(&b.0)).filter(|l| first.is_none_or(|f| l.0 < f.0));
            let what = if let Some((far, o)) = loose {
                let who = if o.empty { "nobody in it" } else { "somebody in it" };
                format!("{far:.0} m ahead a car in no lane, {who}, still for {:.0} s", self.stood(o))
            } else {
                let (far, c) = first?;
                let e = &self.graph.edges[c.edge];
                let does = [
                    (c.turn.is_some(), "turns round"),
                    (c.back > 0.0, "backs"),
                    (c.passing, "passes"),
                    (c.stops.is_some(), "keeps out of a danger"),
                    (self.now < c.halt_until, "halts"),
                    (c.stuck, "stuck"),
                    (c.go, "may go"),
                ];
                let does: Vec<&str> = does.iter().filter(|d| d.0).map(|d| d.1).collect();
                let lamp = self.lamp(c.edge);
                format!(
                    "{far:.0} m ahead car {} in {} at {:.0} of {:.0} m, still for {:.0} s, {lamp:?}, {does:?}",
                    c.id,
                    e.id,
                    c.s,
                    e.length(),
                    c.still
                )
            };
            Some(format!("a siren stands at {:.0}: {what}", t.at))
        });
        lines.collect()
    }
    fn siren_near(&self, c: &Car, t: &Thing) -> bool {
        let to = c.at - t.at;
        let halts = !t.empty && self.stood(t) < HALTS && t.velocity.length() < 0.5 && t.forward.dot(to) > 0.0;
        to.length() < 60.0 && (t.velocity.dot(to) > 0.0 || halts) && t.forward.dot(c.forward).abs() > 0.5 && (t.y - c.y).abs() <= LEVEL
    }

    /// The nearest bodies before and behind a place in a lane, as gaps between bumpers and their speeds.
    fn around(&self, i: usize, lane: usize, s: f32) -> ((f32, f32), (f32, f32, Option<usize>)) {
        let me = &self.cars[i];
        let e = &self.graph.edges[lane];
        let (mut lead, mut follow) = ((200.0, 50.0), (200.0, 0.0, None));
        for (k, o) in self.cars.iter().enumerate().filter(|&(k, _)| k != i) {
            // One that still moves over from this lane, or into it, counts too.
            let on_it = o.edge == lane && !o.cycle();
            if !on_it && e.path.beyond(o.at, me.half.x + o.half.x + 0.3) {
                continue;
            }
            let (at, side) = if on_it { (o.s, 0.0) } else { e.path.project(o.at) };
            if side.abs() > me.half.x + o.half.x + 0.3 || (o.edge != lane && !(at > 0.0 && at < e.length())) {
                continue;
            }
            let gap = (at - s).abs() - o.half.y - me.half.y;
            if at >= s && gap < lead.0 {
                lead = (gap, o.speed);
            } else if at < s && gap < follow.0 {
                follow = (gap, o.speed, Some(k));
            }
        }
        for t in &self.things {
            if e.path.beyond(t.at, me.half.x + t.half.x + 0.3) {
                continue;
            }
            let (at, side) = e.path.project(t.at);
            if side.abs() > me.half.x + t.half.x + 0.3 || at <= 0.0 || at >= e.length() {
                continue;
            }
            let gap = (at - s).abs() - t.half.y - me.half.y;
            let speed = t.velocity.dot(e.path.sample(at).1).max(0.0);
            if at >= s && gap < lead.0 {
                lead = (gap, speed);
            } else if at < s && gap < follow.0 {
                follow = (gap, speed, None);
            }
        }
        (lead, follow)
    }

    fn change_lane(&mut self, i: usize) -> bool {
        let c = &self.cars[i];
        let e = &self.graph.edges[c.edge];
        let left = e.length() - c.s;
        if c.cycle() || c.leaves.is_some() || e.way || c.go || c.s < 20.0 || left < 25.0 + c.speed * 2.0 || !c.held.is_empty() {
            return false;
        }
        let model = c.model();
        let limit = e.limit * c.pace;
        let (now_lead, _) = self.around(i, c.edge, c.s);
        let mine_now = model.driving.follow(c.speed, limit, now_lead.0, now_lead.1);
        let siren = self.siren(c).is_some();
        let mut best: Option<(f32, usize, f32, f32)> = None;
        for (lane, bias) in [(e.left, -1.5), (e.right, 1.5)] {
            let Some(lane) = lane else { continue };
            let (s, side) = self.graph.edges[lane].path.project(c.at);
            let (lead, follow) = self.around(i, lane, s);
            // Room to turn out behind what stands here, and to come in between the two over there.
            let blocked = now_lead.1 < STANDING && now_lead.0 < TURN_OUT - 0.5 && c.speed < 2.0;
            if lead.0 < 3.0 || follow.0 < 2.0 + 0.6 * (follow.1 - c.speed).max(0.0) || blocked {
                continue;
            }
            let behind = follow.2.map_or(model, |k| self.cars[k].model()).driving;
            let change = Change {
                mine_now,
                mine_there: model.driving.follow(c.speed, limit, lead.0, lead.1),
                theirs_now: behind.follow(follow.1, limit, follow.0 + lead.0 + 2.0 * c.half.y, lead.1),
                theirs_there: behind.follow(follow.1, limit, follow.0, c.speed),
            };
            let bias = if siren { bias } else { 0.0 };
            if let Some(worth) = change.worth(model.politeness)
                && best.is_none_or(|b| worth + bias > b.0)
            {
                best = Some((worth + bias, lane, s, side));
            }
        }
        let Some((_, lane, s, side)) = best.filter(|b| b.0 > 0.0) else { return false };
        let c = &mut self.cars[i];
        (c.edge, c.s) = (lane, s);
        c.ahead.clear();
        let from = c.odo + c.half.y;
        c.aside = Some(Aside {
            start: f32::NEG_INFINITY,
            full: f32::NEG_INFINITY,
            back: from,
            end: from + (c.speed * 2.2).max(TURN_OUT),
            by: side - c.lean,
        });
        c.think_at = self.now + 4.0;
        self.plan(i);
        true
    }

    /// Turns out past somebody on a bicycle who rides ahead, if nobody comes and there is time before the junction.
    fn overtake(&mut self, i: usize) -> bool {
        let c = &self.cars[i];
        let e = &self.graph.edges[c.edge];
        let left = self.to_line(c);
        if c.cycle() || c.leaves.is_some() || e.way || c.speed < 1.5 || c.stops.is_some() || left < 2.0 * COMES_IN || self.now < c.retry_at
        {
            return false;
        }
        let near = |at: Vec2| at.distance_squared(c.at) < 40.0 * 40.0;
        let some = self.cars.iter().any(|o| o.cycle() && o.edge == c.edge && near(o.at));
        if !some && !self.things.iter().any(|t| t.slim() && near(t.at)) {
            return false;
        }
        let route = self.route(i, 130.0);
        let Some(first) = self.in_way(i, &route, 40.0).into_iter().min_by(|a, b| a.gap.total_cmp(&b.gap)) else { return false };
        let who = match first.what {
            What::Car(j) if self.cars[j].cycle() => Slow::Car(self.cars[j].id),
            What::Thing(t) if self.things[t].slim() => Slow::Thing(self.things[t].id),
            _ => return false,
        };
        let top = e.limit * c.pace;
        if first.speed < 1.0 || top < first.speed + 1.5 || first.gap < 2.0 || first.gap > 8.0 + 2.0 * c.speed {
            return false;
        }
        let by = first.span.left - BESIDE - c.half.x;
        let wide = e.oncoming.is_some() || e.left.is_some() || e.class == Class::Collector;
        if !wide || by < -(e.kerbs().0 - c.half.x - 0.2).min(3.4) {
            return false;
        }
        // How long it is beside its lane, while it gathers speed.
        let pace = ((c.speed + top) / 2.0).max(first.speed + 1.5);
        let way = first.gap + first.span.far - first.span.near + 2.0 * c.half.y + BACK_IN;
        let seconds = way / (pace - first.speed);
        let far = pace * seconds + 10.0;
        if far + COMES_IN > left {
            return false;
        }
        let start = c.odo + c.half.y;
        let full = start + (first.gap - 0.5).clamp(3.0, 6.0 + 1.2 * c.speed);
        let aside = Aside { start, full, back: c.odo + far - 10.0, end: c.odo + far, by };
        if !self.clear_beside(i, &route, &aside, seconds + 1.5) {
            (self.cars[i].retry_at, self.cars[i].lacks) = (self.now + 0.6, "");
            return false;
        }
        // It stays out until they are behind it, however long that takes.
        let c = &mut self.cars[i];
        (c.aside, c.past) = (Some(Aside { back: f32::INFINITY, end: f32::INFINITY, ..aside }), Some(who));
        true
    }

    /// Beside somebody on a bicycle: back into the lane when they are well behind, or behind them if it will not do after all.
    fn get_past(&mut self, i: usize, who: Slow) {
        let c = &self.cars[i];
        let body = match who {
            Slow::Car(id) => self.car(id).map(|o| (o.at, o.half.y)),
            Slow::Thing(id) => self.things.iter().find(|t| t.id == id).map(|t| (t.at, t.half.y)),
        };
        let place = body.map(|(at, half)| ((at - c.at).dot(c.forward), half)).filter(|p| p.0.abs() < 45.0);
        let late = self.graph.edges[c.edge].way || self.to_line(c) < COMES_IN - 8.0;
        let (mut done, mut waits, mut next) = (place.is_none(), false, None);
        if let Some((ahead, half)) = place {
            let before = ahead - half > c.half.y + 0.5;
            if ahead + half < -c.half.y - if late { 0.4 } else { BACK_IN } {
                done = true;
                next = self.next_beside(c, who);
            } else if before && late {
                done = true;
            } else if before && self.now >= c.think_at {
                // Somebody comes after all.
                let end = c.odo + 50.0;
                let rest = c.aside.map(|a| Aside { back: end - 10.0, end, ..a });
                done = rest.is_some_and(|a| !self.clear_beside(i, &self.route(i, 60.0), &a, 4.0));
            }
            waits = late && ahead > 0.0;
        }
        if next.is_some() {
            self.cars[i].past = next;
            return;
        }
        let now = self.now;
        let c = &mut self.cars[i];
        if done {
            // From where the front axle is now.
            let from = c.odo + c.model().wheelbase / 2.0;
            let by = c.aside.map_or(0.0, |a| a.at(from));
            let end = from + (c.speed * 1.8).max(TURN_OUT);
            c.aside = Some(Aside { start: f32::NEG_INFINITY, full: f32::NEG_INFINITY, back: from, end, by });
            c.past = None;
        } else if waits {
            // Too near the junction: it lets them go ahead.
            c.halt_until = c.halt_until.max(now + 0.3);
        }
    }

    /// Another one on a bicycle, beside the car or a little further on, besides the one it has just passed.
    fn next_beside(&self, c: &Car, passed: Slow) -> Option<Slow> {
        let cars = self.cars.iter().filter(|o| o.cycle()).map(|o| (Slow::Car(o.id), o.at, o.forward, o.speed));
        let things = self.things.iter().filter(|t| t.slim()).map(|t| (Slow::Thing(t.id), t.at, t.forward, t.velocity.length()));
        let beside = |(who, at, forward, speed): &(Slow, Vec2, Vec2, f32)| {
            let to = *at - c.at;
            let (ahead, side) = (to.dot(c.forward), to.dot(right_of(c.forward)));
            let along = ahead > -c.half.y - BACK_IN && ahead < c.half.y + 8.0;
            *who != passed && *speed > 1.0 && forward.dot(c.forward) > 0.7 && along && side > 0.0 && side < 4.0
        };
        cars.chain(things).find(beside).map(|b| b.0)
    }

    /// Will it stand there for good, as far as anyone can tell?
    fn stands(&self, i: usize, what: What) -> bool {
        match what {
            What::Car(j) => {
                let o = &self.cars[j];
                o.still > 4.0 && (o.stuck || o.halt_until > self.now + 2.0)
            }
            What::Thing(j) => {
                let t = &self.things[j];
                let patience = match t.kind {
                    Kind::Junk => 2.5,
                    Kind::PlayerCar if !t.empty => 7.0,
                    Kind::Car | Kind::PlayerCar => 4.0,
                    Kind::Walker | Kind::Player => 9.0,
                };
                // It may only wait for the light, like us.
                let c = &self.cars[i];
                let drives = matches!(t.kind, Kind::Car | Kind::PlayerCar) && !t.empty;
                let shut = matches!(self.lamp(c.edge), Some(Lamp::Red | Lamp::Amber | Lamp::Left));
                let queues = drives && shut && self.in_queue(c.edge, t);
                self.stood(t) > patience && !(queues && self.stood(t) < 60.0)
            }
        }
    }

    /// Does it stand in a row that waits at the end of the lane? One behind something that waits for no light does not.
    fn in_queue(&self, lane: usize, t: &Thing) -> bool {
        let path = &self.graph.edges[lane].path;
        let mut last = t;
        for _ in 0..ROW {
            let (s, _) = path.project(last.at);
            let way = path.sample(s).1;
            // Who stands across the lane, or against it, waits for no light.
            if last.forward.dot(way) < 0.5 {
                return false;
            }
            if self.graph.edges[lane].length() - s - last.half.y < 10.0 {
                return true;
            }
            let before = |at: Vec2, half: Vec2| {
                let to = at - last.at;
                let far = to.dot(way);
                (far > 1.0 && far < last.half.y + half.y + 8.0 && to.perp_dot(way).abs() < 2.0).then_some(far)
            };
            let things = self.things.iter().filter(|o| !o.person()).filter_map(|o| Some((before(o.at, o.half)?, o)));
            let next = things.min_by(|a, b| a.0.total_cmp(&b.0));
            let near = next.map_or(f32::INFINITY, |n| n.0);
            if self.cars.iter().filter_map(|o| before(o.at, o.half)).any(|far| far < near) {
                return true;
            }
            match next {
                Some((_, o)) if !o.empty && o.kind != Kind::Junk => last = o,
                _ => return false,
            }
        }
        true
    }

    /// Turns out past something that stands in the lane for good.
    fn pass(&mut self, i: usize) -> Passing {
        let c = &self.cars[i];
        // Nobody turns out just to stand before a dangerous place, or to turn off the street.
        if c.speed > 4.0 || c.leaves.is_some() || c.stops.is_some_and(|s| s.1 - c.s < 40.0) {
            return Passing::Free;
        }
        let route = self.route(i, 120.0);
        let ahead = self.in_way(i, &route, 45.0);
        let Some(first) = ahead.iter().min_by(|a, b| a.gap.total_cmp(&b.gap)).copied() else {
            return Passing::Free;
        };
        if first.gap > 14.0 || !self.stands(i, first.what) {
            return Passing::Free;
        }
        if self.now < c.retry_at {
            return Passing::Later;
        }
        if matches!(first.what, What::Car(j) if self.cars[j].stuck) {
            return Passing::Never;
        }
        // Too close to turn the wheel past it: back up a little.
        let need = if first.gap < TURN_OUT - 1.0 { TURN_OUT - first.gap } else { 0.0 };
        // Out of a junction too, over the line it came from.
        let back_to = self.way_back(c) > need;
        let backs = need > 0.0 && back_to && self.room_behind(i) > need + 1.0;
        // All that stands close behind it is passed in one go.
        let mut run = first.span;
        let mut more = true;
        // A bicycle comes back to the kerb behind it, not to the middle.
        let line = if c.cycle() { c.lean } else { 0.0 };
        let vehicle = |t: &Thing| matches!(t.kind, Kind::Car | Kind::PlayerCar);
        let bodies: Vec<(Span, bool)> = self
            .things
            .iter()
            .filter(|t| t.velocity.length() < 0.3)
            .filter_map(|t| Some((self.span(&route, t.at, t.forward, t.half, t.y)?, vehicle(t))))
            .filter(|(s, _)| s.right > line.min(0.0) - c.half.x - 0.3 && s.left < line.max(0.0) + c.half.x + 0.3)
            .collect();
        let mut vehicles = matches!(first.what, What::Thing(t) if vehicle(&self.things[t]));
        while more {
            more = false;
            for (b, vehicle) in &bodies {
                if b.far > run.far && b.near < run.far + 2.0 * c.half.y + 14.0 {
                    run.far = b.far;
                    vehicles |= *vehicle;
                    (run.left, run.right) = (run.left.min(b.left), run.right.max(b.right));
                    more = true;
                }
            }
        }
        if run.far > 60.0 {
            return Passing::Never;
        }
        let e = &self.graph.edges[c.edge];
        let beside = c.half.x + PAST;
        let (to_right, to_left) = (run.right + beside, run.left - beside);
        // In a junction there is room, but nobody cuts a bend to the left.
        let wide = e.way || e.oncoming.is_some() || e.left.is_some() || e.class == Class::Collector;
        let far_left = if wide && !(e.way && e.turn == Turn::Left) { -4.0 } else { -0.9 };
        let far_right = match (e.way, e.turn) {
            (true, Turn::Left) => 2.5,
            (true, Turn::Right) => 0.9,
            // Straight over a junction the street is as wide as before it.
            _ => (e.kerbs().1 - c.half.x - 0.2).clamp(0.9, 4.0),
        };
        let mut sides: Vec<f32> = Vec::with_capacity(2);
        sides.extend((to_right <= far_right).then_some(to_right));
        sides.extend((to_left >= far_left).then_some(to_left));
        if sides.is_empty() {
            return Passing::Never;
        }
        if to_right > 0.9 && sides.len() == 2 && e.oncoming.is_none() {
            // An empty lane is better than the kerb.
            sides.swap(0, 1);
        }
        if vehicles {
            // Its crew at work, a patient, or whoever has got out: nobody drives past them.
            sides.retain(|by| !self.somebody_there(c, &route, *by, &run));
            if sides.is_empty() {
                (self.cars[i].retry_at, self.cars[i].lacks) = (self.now + 1.0, "people beside it");
                return Passing::Later;
            }
        }
        if need > 0.0 && self.stand_off(c, first.gap) < TURN_OUT {
            // It would shut the crossing again: only when it gets past at once from there.
            let start = c.odo + c.half.y - need;
            let full = (c.odo + first.span.near - 1.0).min(start + TURN_OUT);
            let back = c.odo + run.far + 1.6 * c.half.y + 0.5;
            let end = back + 8.0;
            let seconds = (end - c.odo + need) / 4.0 + need / 1.2 + 1.0;
            let free = |by: &f32| self.clear_beside(i, &route, &Aside { start, full, back, end, by: *by }, seconds);
            if !self.may_back_over(i, need) || !sides.iter().any(free) {
                (self.cars[i].retry_at, self.cars[i].lacks) = (self.now + 1.0, "it would shut the crossing");
                return Passing::Later;
            }
        }
        if backs {
            self.cars[i].back = need;
            return Passing::Later;
        }
        // With somebody right behind it turns out as sharply as it can.
        let least = |by: &f32| (2.0 + 1.6 * by.abs()).min(TURN_OUT - 1.0);
        let enough = sides.iter().map(least).fold(TURN_OUT, f32::min) + 0.2 - first.gap;
        sides.retain(|by| first.gap > least(by));
        if sides.is_empty() {
            let room = self.room_behind(i) - 1.0;
            if back_to && room > enough {
                self.cars[i].back = need.min(room);
                return Passing::Later;
            }
            // The row behind it goes back first, if it can.
            if back_to && c.speed.abs() < STANDING {
                self.make_room(i, need + 2.0);
            }
            return if self.follower(i).is_some_and(|j| self.cars[j].back > 0.0) { Passing::Later } else { Passing::Never };
        }
        let start = c.odo + c.half.y;
        let back = c.odo + run.far + 1.6 * c.half.y + 0.5;
        let full = (c.odo + first.span.near - 1.0).min(start + TURN_OUT);
        let end = back + 8.0;
        let seconds = (end - c.odo) / 4.0 + 1.0;
        let asides: Vec<Aside> = sides.into_iter().map(|by| Aside { start, full, back, end, by }).collect();
        // Through the junction only with a grant for it. It needs none if it can wait at the line, nearly back in its lane.
        let at_line = c.odo + self.to_line(c);
        let waits = at_line >= back && asides.iter().all(|a| a.at(at_line).abs() < AT_LINE);
        let crosses = !self.graph.edges[c.edge].way && !waits;
        let free = |s: &Street| asides.iter().copied().find(|a| s.clear_beside(i, &route, a, seconds));
        let mut clear = free(self);
        if clear.is_none() && !crosses && self.asks(i, &route, &asides) {
            clear = free(self);
        }
        if crosses && self.cars[i].speed.abs() < STANDING {
            // At a stop sign one has to stand at the line first, and this one cannot get there. It has stood long enough here.
            self.cars[i].waited = self.cars[i].waited.max(LOOKS);
        }
        let lacks = if clear.is_none() { "somebody comes, or something else is there" } else { "it may not cross the junction" };
        let Some(aside) = clear.filter(|_| !crosses || self.cars[i].go || self.grant(i)) else {
            let c = &self.cars[i];
            let asks = crosses && c.held_up > c.nerve && self.now >= c.claims.1;
            if asks && self.open(c.edge, self.next_turn(c)) && !self.claimed(c) {
                self.cars[i].claims = (self.now + CLAIMS.0, self.now + CLAIMS.1);
            }
            (self.cars[i].retry_at, self.cars[i].lacks) = (self.now + 1.0, lacks);
            return Passing::Later;
        };
        let over = self.narrow(&self.cars[i], &aside);
        let c = &mut self.cars[i];
        c.over = over;
        if self.now < c.claims.0 {
            c.claims.0 = self.now + f64::from(seconds);
        }
        if c.cycle() {
            // It keeps its distance from the middle of the lane, and turns out from there.
            (c.aside, c.passing) = (Some(Aside { by: aside.by - c.lean, ..aside }), true);
        } else {
            (c.aside, c.passing, c.lean) = (Some(aside), true, 0.0);
        }
        Passing::Goes
    }

    /// Nobody is, or will be in these seconds, where the car drives beside its lane.
    fn clear_beside(&self, i: usize, route: &[Stretch], aside: &Aside, seconds: f32) -> bool {
        self.clear_of_things(i, route, aside, seconds) && self.clear_of_cars(i, route, aside, seconds)
    }
    /// Does a body so wide at `p` touch the way of a car that drives beside its lane?
    fn on_aside(&self, c: &Car, route: &[Stretch], aside: &Aside, p: Vec2, wide: f32) -> bool {
        let end = aside.end - c.odo;
        route.iter().any(|&(e, base)| {
            let (s, side) = self.graph.edges[e].path.project(p);
            let arc = base + s;
            let off = aside.at(c.odo + arc);
            arc > 0.0 && arc < end && off.abs() > 0.5 && (side - off).abs() < c.half.x + wide + 0.25
        })
    }
    fn clear_of_cars(&self, i: usize, route: &[Stretch], aside: &Aside, seconds: f32) -> bool {
        let c = &self.cars[i];
        for (k, o) in self.cars.iter().enumerate() {
            // One that is out already and gets on is followed.
            let leads = o.passing && o.back <= 0.0 && o.speed > 1.0 && (o.at - c.at).dot(c.forward) > 0.0;
            if k == i || (o.edge == c.edge && (!o.passing || leads)) || o.at.distance(c.at) > 220.0 {
                continue;
            }
            let mut far = o.speed.max(6.0) * seconds;
            // Whoever has just let somebody past drives on now.
            if o.speed < 0.5 && !o.go && self.now > o.lets_at + 2.0 {
                far = 0.0;
            } else if !o.go && !self.graph.edges[o.edge].way {
                far = far.min(self.to_line(o).max(0.0));
            }
            // It waits before the narrow place while it is our turn.
            far = self.held(o, &self.route_to_narrows(k), true).map_or(far, |stop| far.min(stop));
            let track = self.route(k, far);
            let steps = ((far + o.half.y) / 2.5).ceil() as usize;
            for n in 0..=steps {
                let arc = -o.half.y + n as f32 * 2.5;
                if self.on_aside(c, route, aside, self.track(o, &track, arc.min(far + o.half.y)).0, o.half.x) {
                    return false;
                }
            }
        }
        true
    }
    fn clear_of_things(&self, i: usize, route: &[Stretch], aside: &Aside, seconds: f32) -> bool {
        let c = &self.cars[i];
        let end = aside.end - c.odo;
        self.things.iter().filter(|t| !t.light).all(|t| {
            if t.velocity.length() >= 0.5 {
                let steps = (seconds.min(8.0) * 3.0) as usize;
                return (0..=steps).all(|n| !self.on_aside(c, route, aside, t.at + t.velocity * (n as f32 / 3.0), t.half.x));
            }
            // What stands may lie across the road: all of its length counts.
            let Some(span) = self.span(route, t.at, t.forward, t.half, t.y) else { return true };
            let wide = c.half.x + 0.25;
            (0..=4).all(|n| {
                let arc = span.near + (span.far - span.near) * n as f32 / 4.0;
                let off = aside.at(c.odo + arc);
                arc < 0.0 || arc > end || off.abs() <= 0.5 || span.left > off + wide || span.right < off - wide
            })
        })
    }

    // ---- driving --------------------------------------------------------------------------------------------------------

    /// The acceleration this moment, what holds the car up, and whether that is a red light.
    fn drive(&self, i: usize, dt: f32) -> (f32, Option<Ahead>, bool) {
        let c = &self.cars[i];
        let driving = c.model().driving;
        let look = (12.0 + c.speed * 1.5 + c.speed * c.speed / 4.0).clamp(28.0, 95.0);
        let route = self.route(i, look);
        let flees = self.now < c.flee_until;
        let mut pace = if flees { c.pace.max(1.0) * 1.3 } else { c.pace };
        let siren = if flees { None } else { self.siren(c) };
        // Who cannot let one that comes from behind get past, or has tried for long enough, does not creep on before it.
        let here = &self.graph.edges[c.edge];
        let waits = c.kerb >= WORTH && c.yielded < YIELDS;
        let room = waits && !here.way && !c.go && here.right.is_none() && !c.passing && c.past.is_none();
        let behind = self.siren_behind(c);
        let (stop, on) = if siren.is_some() && !behind { self.meets(c) } else { (None, false) };
        // Right after a turn its tail would shut the junction that the siren comes to.
        let clear = behind || c.s > c.half.y + 2.0;
        if siren.is_some() && (room || !behind) && !on {
            pace *= 0.53;
        }
        if self.now < c.push_until {
            pace = pace.min(PUSH_PACE / self.graph.edges[c.edge].limit);
        }
        let top = |e: usize| {
            let limit = fleet::limit(c.model, self.graph.edges[e].limit) * pace;
            if c.passing { limit.min(PASS_PACE) } else { limit }
        };
        let mut accel = driving.free(c.speed, top(c.edge));
        if self.now < c.halt_until {
            accel = accel.min(-3.5);
        }
        if c.shy && c.aside.is_none() {
            accel = accel.min(-6.0);
        }
        // At the kerb it stands until the siren is past, but not for ever, and never in a junction.
        if c.lean > (c.kerb - 0.1).min(0.75) && room && siren.is_some_and(|far| far < 45.0) && !on && clear {
            accel = accel.min(-2.5);
        }
        if c.cycle() && c.lean > 1.3 && !here.way && self.to_line(c) < 12.0 {
            // Somebody is still beside it, where it has to come in before the junction.
            accel = accel.min(1.2 - c.speed);
        }
        let mut red = false;
        for (n, &(e, base)) in route.iter().enumerate() {
            if n > 0 {
                accel = accel.min(slow_for(c.speed, base - c.half.y - c.speed * dt, top(e), 1.9, dt));
            }
            let edge = &self.graph.edges[e];
            if !edge.way && (n > 0 || !c.go) {
                let d = base + edge.length() - c.half.y - LINE_MARGIN;
                let brake = SOFT_BRAKE.max(c.speed * c.speed / (2.0 * d.max(0.05)));
                accel = accel.min(slow_for(c.speed, d - c.speed * dt, 0.0, brake, dt));
                red = n == 0 && d < 3.0;
                break;
            }
        }
        let danger = c.stops.filter(|s| s.0 == c.edge).map(|s| s.1);
        if let Some((_, s, there)) = c.leaves {
            accel = accel.min(slow_for(c.speed, s - c.s - c.speed * dt, there, 1.9, dt));
        }
        let siren = stop.filter(|_| c.yielded < YIELDS && !c.passing && c.past.is_none());
        // One who is out in this lane gets past first.
        let lets = self.held(c, &route, false).map(|far| c.s + far);
        for stop in danger.into_iter().chain(siren).chain(lets) {
            let d = stop - c.s;
            let brake = SOFT_BRAKE.max(c.speed * c.speed / (2.0 * d.max(0.05)));
            accel = accel.min(slow_for(c.speed, d - c.speed * dt, 0.0, brake, dt));
        }
        let mut worst: Option<Ahead> = None;
        for a in self.in_way(i, &route, look) {
            let mut gap = a.gap;
            if let What::Thing(t) = a.what {
                let t = &self.things[t];
                if t.person() {
                    gap -= 1.2;
                } else if (matches!(t.kind, Kind::Car | Kind::Junk) || t.empty) && self.stood(t) > 2.0 {
                    // Room to turn out past it, but not at the price of the crossing.
                    gap = (gap - (self.stand_off(c, a.gap) - driving.gap)).max(gap.min(0.3));
                }
            }
            // Something that comes towards us eats up the gap too.
            let gap = gap + a.speed.min(0.0);
            let mut wish = driving.follow(c.speed, top(c.edge), gap, a.speed.max(0.0));
            if gap < 0.3 {
                wish = wish.min(-MAX_BRAKE);
            }
            accel = accel.min(wish);
            if worst.is_none_or(|w| a.gap < w.gap) {
                worst = Some(a);
            }
        }
        (accel, worst, red)
    }

    /// Counts the waiting, honks, and gives the player on foot some room.
    fn wait(&mut self, i: usize, dt: f32, ahead: Option<Ahead>, at_line: bool) {
        let now = self.now;
        let lamp = self.lamp(self.cars[i].edge);
        // At the end of a street that leads nowhere no light helps.
        let closed = matches!(lamp, Some(l) if !self.open(self.cars[i].edge, self.next_turn(&self.cars[i])) || l == Lamp::Amber)
            && self.cars[i].stops.is_none()
            && !self.no_way_on(self.cars[i].edge);
        let by_player = ahead.filter(|a| a.gap < 6.0).and_then(|a| match a.what {
            What::Thing(t) => Some(self.things[t].kind).filter(|k| matches!(k, Kind::Player | Kind::PlayerCar)),
            What::Car(_) => None,
        });
        // What stands there for good: `Some` place.
        let stands = ahead.filter(|a| a.gap < 14.0 && self.stands(i, a.what)).map(|a| match a.what {
            What::Thing(t) => (self.things[t].at, a.gap),
            What::Car(j) => (self.cars[j].at, a.gap),
        });
        let front = ahead.filter(|a| a.gap < jams::CLOSE).and_then(|a| match a.what {
            What::Car(j) => Some(self.cars[j].id),
            What::Thing(_) => None,
        });
        let quiet = now < self.honk_at;
        let roll = self.dice.unit();
        let c = &mut self.cars[i];
        (c.faces, c.front_car) = (stands, front);
        c.still = if c.speed.abs() < STANDING { c.still + dt } else { 0.0 };
        c.held_up = if c.speed.abs() < STANDING && (!closed || stands.is_some()) { c.held_up + dt } else { 0.0 };
        if c.speed.abs() > 1.0 {
            c.backed = false;
        }
        if c.held_up <= 0.0 || now < c.halt_until || (at_line && ahead.is_none()) {
            return;
        }
        let patience = if by_player.is_some() { 2.0 } else { 4.0 };
        if ahead.is_some_and(|a| a.gap < 14.0) && c.held_up > patience && now >= c.honk_at && (!quiet || by_player.is_some()) {
            let pause = match (by_player, stands) {
                (Some(_), _) => 3.0 + 2.0 * roll,
                (None, Some(_)) => 7.0 + 9.0 * roll,
                _ => 24.0 + 6.0 * roll,
            };
            c.honk_at = now + f64::from(pause);
            // A queue does not blow all its horns at once.
            self.honk_at = now + 0.8;
            self.events.push(Event::Honk(c.id));
        }
        let close = ahead.is_some_and(|a| a.gap < 3.0);
        if by_player == Some(Kind::Player) && close && c.held_up > 3.0 && !c.backed && c.aside.is_none() {
            c.backed = true;
            let free = self.cars[i].s - self.cars[i].half.y;
            if self.room_behind(i) > 3.5 && free > 2.5 {
                self.cars[i].back = 2.5;
            }
        }
    }

    fn advance(&mut self, i: usize, accel: f32, dt: f32) {
        let backing = self.cars[i].back > 0.0;
        if backing && (self.cars[i].speed > STANDING || self.room_behind(i) < 0.8) {
            self.cars[i].back = if self.cars[i].speed > STANDING { self.cars[i].back } else { 0.0 };
        }
        // Back out of a junction it may go over the line again.
        let from = self.came_from(&self.cars[i]);
        let least = if from.is_some() { -self.way_back(&self.cars[i]) } else { self.cars[i].half.y * 0.5 - self.cars[i].s };
        let c = &mut self.cars[i];
        let moved = if c.back > 0.0 && c.speed <= STANDING {
            c.speed = (c.speed - 2.0 * dt).max(if c.passing { -1.8 } else { -1.2 });
            let moved = (c.speed * dt).max(-c.back).max(least).min(0.0);
            c.back = if moved > -1e-5 { 0.0 } else { c.back + moved };
            if c.back <= 0.0 {
                c.speed = 0.0;
                if let Some(a) = c.aside.filter(|_| c.passing) {
                    // It may not be all the way back in its lane.
                    (c.lean, c.aside, c.passing) = (c.lean + a.at(c.odo + moved), None, false);
                }
            }
            moved
        } else {
            c.back = c.back.max(0.0);
            c.speed = c.speed.max(0.0);
            let before = c.speed;
            // Uphill it loses some speed, and downhill it keeps what the engine gives it.
            let climb = CLIMB * self.graph.edges[c.edge].path.grade(c.s).max(0.0);
            c.speed = (c.speed + (accel - climb) * dt).max(0.0);
            if c.speed < 0.05 && accel <= 0.0 {
                c.speed = 0.0;
            }
            (before + c.speed) / 2.0 * dt
        };
        let line = self.graph.edges[c.edge].length() - c.half.y;
        let crossed = !self.graph.edges[c.edge].way && c.s < line && c.s + moved >= line;
        c.s += moved;
        c.odo += moved;
        if crossed {
            let (car, lane) = (c.id, c.edge);
            let lamp = self.lamp(lane);
            self.events.push(Event::Line { car, lane, lamp });
        }
        let c = &mut self.cars[i];
        if c.s < 0.0
            && let Some(lane) = from
        {
            c.s += self.graph.edges[lane].length();
            c.ahead.push_front(c.edge);
            // It still has its grant, until that is taken back as usual.
            (c.edge, c.go) = (lane, true);
        }
        while c.s > self.graph.edges[c.edge].length() {
            let Some(next) = c.ahead.pop_front() else { break };
            let over = c.s - self.graph.edges[c.edge].length();
            for h in c.held.iter_mut().filter(|h| h.edge == c.edge && h.left_at.is_none()) {
                h.left_at = Some(c.odo - over);
            }
            if !self.graph.edges[c.edge].way {
                c.go = false;
            }
            (c.edge, c.s) = (next, over);
        }
        let tail = c.odo - c.half.y - 0.3;
        c.held.retain(|h| h.left_at.is_none_or(|at| tail < at));
        if c.held.is_empty() && !c.go {
            c.gate = None;
        }
        self.pose(i, moved);
        self.blink(i);
    }

    /// The leading axle keeps to the track, the other one follows it.
    fn pose(&mut self, i: usize, moved: f32) {
        let route = self.route(i, 12.0);
        let c = &self.cars[i];
        let base = c.model().wheelbase;
        let most = moved.abs() * 1.6 + 0.01;
        let (mut front, mut rear) = (c.front, c.rear);
        if moved >= 0.0 {
            front += (self.track(c, &route, base / 2.0).0 - front).clamp_length_max(most);
            rear = front - (front - rear).normalize_or(c.forward) * base;
        } else {
            rear += (self.track(c, &route, -base / 2.0).0 - rear).clamp_length_max(most);
            front = rear + (front - rear).normalize_or(c.forward) * base;
        }
        let c = &mut self.cars[i];
        (c.front, c.rear) = (front, rear);
        c.at = (front + rear) / 2.0;
        c.forward = (front - rear).normalize_or(c.forward);
        self.set_height(i);
    }

    /// Takes the car's height and pitch from the lane it is in, where its middle is.
    fn set_height(&mut self, i: usize) {
        let c = &self.cars[i];
        let path = &self.graph.edges[c.edge].path;
        let (y, pitch) = (path.height(c.s), path.grade(c.s).atan());
        (self.cars[i].y, self.cars[i].pitch) = (y, pitch);
    }

    /// The height of a lane where `s` metres along it.
    pub fn height_on(&self, lane: usize, s: f32) -> f32 {
        self.graph.edges[lane].path.height(s)
    }

    /// The sideways shift of a car that drives aside, as its indicator: see [`ASIDE_ON`].
    fn hold_aside(&mut self, i: usize) {
        let now = self.now;
        let c = &mut self.cars[i];
        let Some(a) = c.aside else {
            c.aside_side = 0;
            return;
        };
        let shift = a.at(c.odo + c.half.y + 5.0) - a.at(c.odo);
        steady_side(&mut c.aside_side, &mut c.aside_since, shift, now);
    }

    fn blink(&mut self, i: usize) {
        self.hold_aside(i);
        let c = &self.cars[i];
        let e = &self.graph.edges[c.edge];
        let side = |turn: Turn| match turn {
            Turn::Left => -1,
            Turn::Right => 1,
            Turn::Straight => 0,
        };
        let mut blinker = if e.way { side(e.turn) } else { 0 };
        if !e.way && self.to_line(c) < (10.0 + 2.5 * c.speed).clamp(30.0, 55.0) {
            blinker = side(self.next_turn(c));
        }
        if c.aside.is_some() {
            // Towards where the track goes from here, once the shift is steady enough to show.
            if c.aside_side != 0 {
                blinker = c.aside_side;
            }
        } else if c.yielded > 0.0 && c.lean > 0.4 {
            blinker = 1;
        }
        if c.leaves.is_some() {
            blinker = 1;
        }
        if self.now < c.halt_until && c.still > 3.0 || c.held_up > 60.0 {
            blinker = 2;
        }
        self.cars[i].blinker = blinker;
    }

    // ---- coming and going -----------------------------------------------------------------------------------------------

    /// Fills the streets round `near` up to `want` cars, `most` at a time, where `hidden` says nobody looks. Returns the new.
    pub fn populate(&mut self, near: Vec2, want: usize, most: usize, hidden: &dyn Fn(Vec2) -> bool) -> Vec<u32> {
        self.populate_round(&[near], &[], want, most, hidden)
    }

    /// The same round several players, the first of them our own: each new car goes where there are fewest. `theirs` are cars
    /// that drive here and are another machine's.
    pub fn populate_round(
        &mut self,
        centres: &[Vec2],
        theirs: &[Vec2],
        want: usize,
        most: usize,
        hidden: &dyn Fn(Vec2) -> bool,
    ) -> Vec<u32> {
        self.populate_band(centres, theirs, (RING, 0.0..=NEARBY), want, most, hidden)
    }

    /// The same for the far ring: `want` is how many are to be beyond [`NEARBY`] of all of `centres`.
    pub fn populate_afar(&mut self, centres: &[Vec2], want: usize, most: usize, hidden: &dyn Fn(Vec2) -> bool) -> Vec<u32> {
        self.populate_band(centres, &[], (FAR_RING, NEARBY..=f32::MAX), want, most, hidden)
    }

    fn populate_band(
        &mut self,
        centres: &[Vec2],
        theirs: &[Vec2],
        (ring, band): ((f32, f32), std::ops::RangeInclusive<f32>),
        want: usize,
        most: usize,
        hidden: &dyn Fn(Vec2) -> bool,
    ) -> Vec<u32> {
        let Some(&near) = centres.first() else { return vec![] };
        let lanes: Vec<usize> = (0..self.graph.edges.len())
            .filter(|&e| {
                let edge = &self.graph.edges[e];
                edge.lane
                    && !edge.way
                    && !edge.dead_end
                    && !self.is_shut(e)
                    && !self.blocked.iter().any(|b| b.0 == e)
                    && !self.no_way_on(e)
                    && self.barred.get(e) != Some(&true)
                    && centres.iter().any(|&c| edge.path.project(c).1.abs() < ring.1)
            })
            .collect();
        let mut new = vec![];
        if lanes.is_empty() {
            return new;
        }
        // The cars that are missing where it is dangerous do not crowd the other streets.
        let want = (want as f32 * self.open_share(near)).ceil() as usize;
        let away = |at: Vec2| centres.iter().fold(f32::MAX, |d, &c| d.min(at.distance(c)));
        let mut have = self.cars.iter().filter(|c| band.contains(&away(c.at))).count();
        for turn in 0..40 {
            if have >= want || new.len() >= most {
                break;
            }
            let lane = lanes[self.dice.below(lanes.len())];
            let e = &self.graph.edges[lane];
            // Bicycles where they are missing, in the lanes beside a kerb.
            let cycles = self.cars.iter().filter(|c| c.cycle()).count() < self.cycles && e.right.is_none();
            let rank = fleet::RANKS.iter().any(|&r| !e.path.beyond(r, RANK_REACH) && e.path.project(r).1.abs() < RANK_REACH);
            let roll = self.dice.unit();
            let model = if cycles { fleet::pick_cycle(roll) } else { fleet::pick(&e.district, rank, roll) };
            let half = MODELS[model].half.1;
            // Not right before the line, where it would stand at once.
            let last = e.length() - half - if e.length() > 60.0 { 28.0 } else { 3.0 };
            let s = self.dice.between(half + 1.0, last.max(half + 1.0));
            let at = e.path.sample(s).0;
            let far = away(at);
            // The last tries go anywhere, should there be no room where the fewest are.
            let there = centres.len() < 2 || turn >= 30 || ring != RING || at.distance(self.emptiest(centres, theirs)) < RING.1;
            if last > half + 1.0 && far > ring.0 && far < ring.1 && there && self.trouble.around(at, SHY).is_none() && hidden(at) {
                let share = self.dice.between(0.28, 0.53);
                if let Some(id) = self.add(model, lane, s, share) {
                    new.push(id);
                    have += 1;
                }
            }
        }
        new
    }

    /// How much of the lanes round `near` is out of danger, 0 to 1.
    fn open_share(&self, near: Vec2) -> f32 {
        if self.trouble.places.is_empty() {
            return 1.0;
        }
        let (mut all, mut open) = (0, 0);
        for (n, (e, (middle, half))) in self.graph.edges.iter().zip(&self.middles).enumerate() {
            if !e.lane || e.way || middle.distance(near) > RING.1 + half {
                continue;
            }
            for p in (0..=(e.length() / 25.0) as usize).map(|n| e.path.sample(12.5 + 25.0 * n as f32).0) {
                if p.distance(near) < RING.1 {
                    all += 1;
                    open += usize::from(self.barred.get(n) != Some(&true) && self.trouble.around(p, SHY).is_none());
                }
            }
        }
        if all == 0 { 1.0 } else { open as f32 / all as f32 }
    }

    /// Puts a car in a lane at a share of the limit, if there is room.
    pub fn add(&mut self, model: usize, lane: usize, s: f32, share: f32) -> Option<u32> {
        let (at, forward) = self.graph.edges[lane].path.sample(s);
        let half = Vec2::new(MODELS[model].half.0, MODELS[model].half.1);
        let room = |p: Vec2, long: f32| p.distance(at) > half.y + long + 3.0;
        let y = self.height_on(lane, s);
        let level = |o: f32| (o - y).abs() <= LEVEL;
        // In the next lane is fine; the same lane, or anything that lies about on the same level, is not.
        let taken = self.cars.iter().any(|o| {
            let d = o.at - at;
            d.dot(right_of(forward)).abs() < half.x + o.half.x + 0.3 && !room(o.at, o.half.y) && level(o.y)
        });
        if taken || self.things.iter().any(|t| !room(t.at, t.half.y) && level(t.y)) {
            return None;
        }
        let e = &self.graph.edges[lane];
        let behind = self.cars.iter().filter(|o| o.edge == lane && o.s < s).all(|o| {
            let gap = s - o.s - half.y - o.half.y;
            o.speed * o.speed < 2.0 * 3.0 * (gap - 2.0).max(0.0)
        });
        let lead = self.cars.iter().filter(|o| o.edge == lane && o.s > s).map(|o| o.s - o.half.y - s - half.y - 2.0);
        let free = lead.fold(e.length() - s - half.y - LINE_MARGIN, f32::min).max(0.0);
        if !behind {
            return None;
        }
        let speed = (fleet::limit(model, e.limit) * share).min((2.0 * 2.0 * free).sqrt());
        Some(self.insert(model, lane, s, at, forward, speed))
    }

    /// Takes a car that drove by itself back into the lanes, where it stands. `None` when it is not in a lane, or not free.
    pub fn put(&mut self, model: usize, at: Vec2, forward: Vec2, speed: f32) -> Option<u32> {
        let (lane, s, side) = self.gap_for(model, at, forward, speed)?;
        let id = self.insert(model, lane, s, at, forward, speed);
        if let Some(c) = self.car_mut(id) {
            c.aside = Some(Aside { start: f32::NEG_INFINITY, full: f32::NEG_INFINITY, back: c.half.y, end: c.half.y + 8.0, by: side });
        }
        Some(id)
    }

    /// The lane, metre and side at which [`Street::put`] would take a car.
    fn gap_for(&self, model: usize, at: Vec2, forward: Vec2, speed: f32) -> Option<(usize, f32, f32)> {
        let (lane, s, side) = self.graph.nearest(at, Some(forward), 1.2)?;
        let e = &self.graph.edges[lane];
        let half = MODELS[model].half.1;
        let straight = e.path.sample(s).1.dot(forward) > 0.85;
        (e.lane && straight && s >= half && e.length() - s - half >= 1.0 + speed * speed / 5.0).then_some((lane, s, side))
    }

    /// Whether another street could take this car over where it is, without losing its lane or its way: not in a junction
    /// and not so near one that it has begun on it.
    pub fn settled(&self, id: u32) -> bool {
        let Some(c) = self.car(id) else { return true };
        c.turn.is_none() && self.gap_for(c.model, c.at, c.forward, c.speed).is_some()
    }

    fn insert(&mut self, model: usize, lane: usize, s: f32, at: Vec2, forward: Vec2, speed: f32) -> u32 {
        let m = &MODELS[model];
        let id = self.next_id;
        self.next_id += 1;
        self.cars.push(Car {
            id,
            model,
            half: Vec2::new(m.half.0, m.half.1),
            at,
            forward,
            speed,
            edge: lane,
            s,
            blinker: 0,
            still: 0.0,
            held_up: 0.0,
            idle: 0.0,
            front_car: None,
            yields_at: 0.0,
            pace: m.pace * self.dice.between(0.82, 1.04),
            ahead: VecDeque::new(),
            odo: 0.0,
            aside: None,
            aside_side: 0,
            aside_since: f64::NEG_INFINITY,
            passing: false,
            over: None,
            lets_at: f64::NEG_INFINITY,
            lets_from: f64::NEG_INFINITY,
            past: None,
            lean: 0.0,
            kerb: 0.0,
            front: at + forward * m.wheelbase / 2.0,
            rear: at - forward * m.wheelbase / 2.0,
            turn: None,
            nerve: self.dice.between(8.0, 14.0),
            faces: None,
            stuck: false,
            push_until: 0.0,
            shy: false,
            stops: None,
            leaves: None,
            stays: "",
            dares_until: 0.0,
            yielded: 0.0,
            go: false,
            held: vec![],
            gate: None,
            waited: 0.0,
            back: 0.0,
            backed: false,
            honk_at: 0.0,
            think_at: self.now + f64::from(self.dice.unit()),
            retry_at: 0.0,
            lacks: "",
            claims: (0.0, 0.0),
            halt_until: 0.0,
            flee_until: 0.0,
            reckless_until: 0.0,
            danger: Vec2::ZERO,
            y: 0.0,
            pitch: 0.0,
        });
        self.set_height(self.cars.len() - 1);
        self.plan(self.cars.len() - 1);
        id
    }

    /// Cars to clear away: too far off, or stuck for long where nobody looks.
    pub fn surplus(&self, near: Vec2, hidden: &dyn Fn(Vec2) -> bool) -> Vec<u32> {
        self.cars
            .iter()
            .filter(|c| c.at.distance(near) > FAR || (c.held_up > 45.0 && c.at.distance(near) > 20.0 && hidden(c.at)))
            .map(|c| c.id)
            .collect()
    }

    fn emptiest(&self, centres: &[Vec2], theirs: &[Vec2]) -> Vec2 {
        let about = |c: Vec2| {
            let cars = self.cars.iter().map(|car| car.at).chain(theirs.iter().copied());
            cars.filter(|at| at.distance(c) < RING.1).count()
        };
        centres.iter().copied().min_by_key(|&c| about(c)).unwrap_or_default()
    }

    /// Up to `spare` cars to clear away because there should be fewer now, the farthest first. None that is near, and none that
    /// somebody has asked to wait.
    pub fn thin(&self, near: Vec2, (from, to): (f32, f32), spare: usize, may_go: &dyn Fn(&Car) -> bool) -> Vec<u32> {
        if spare == 0 {
            return vec![];
        }
        let mut far: Vec<(f32, &Car)> = self.cars.iter().map(|c| (c.at.distance(near), c)).collect();
        far.retain(|(distance, c)| *distance > THIN_FROM.max(from) && *distance <= to && c.halt_until <= self.now);
        far.sort_by(|a, b| b.0.total_cmp(&a.0));
        far.into_iter().map(|f| f.1).filter(|c| may_go(c)).take(spare).map(|c| c.id).collect()
    }
}

/// Nobody notices from so far on that a car is missing round the corner.
const THIN_FROM: f32 = 40.0;

/// Waiting longer than this at an open light or a sign earns a gap from the others.
const PATIENCE: f32 = 20.0;
/// Who only comes from the next lane into the same one does not wait for that long.
const ZIPS: f32 = 5.0;
/// The others leave it a gap for so many seconds, and then for so many they do not.
const GAP_FOR: f32 = 15.0;
const NO_GAP: f32 = 10.0;

/// How far before the line a car asks for its grant: early enough that it need not brake.
fn ask_from(speed: f32) -> f32 {
    speed * 1.05 + speed * speed / (2.0 * SOFT_BRAKE) + 8.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{test_town, trouble::SHOT};

    const DT: f32 = 0.1;

    pub(super) fn street(seed: u64) -> Street {
        Street::new(test_town::grid(), &[], seed)
    }
    pub(super) fn lane(s: &Street, id: &str) -> usize {
        s.graph.edges.iter().position(|e| e.id == id).unwrap_or_else(|| panic!("no lane {id}"))
    }
    pub(super) fn overlap(a: (Vec2, Vec2, Vec2), b: (Vec2, Vec2, Vec2)) -> f32 {
        let plan = |(at, forward, half): (Vec2, Vec2, Vec2)| (at, right_of(forward), forward, half);
        oc_city::collide::rects(plan(a), plan(b)).map_or(0.0, |c| c.depth)
    }
    pub(super) fn plan(c: &Car) -> (Vec2, Vec2, Vec2) {
        (c.at, c.forward, c.half)
    }
    pub(super) fn thing(kind: Kind, at: Vec2, forward: Vec2) -> Thing {
        let half = if matches!(kind, Kind::Walker | Kind::Player) { Vec2::splat(0.3) } else { Vec2::new(1.0, 2.1) };
        Thing { id: 9, kind, at, forward, half, velocity: Vec2::ZERO, siren: false, on_road: true, light: false, empty: false, y: 0.0 }
    }
    #[test]
    fn a_car_in_or_just_before_a_junction_is_not_settled() {
        let mut s = street(5);
        let long = |e: &&crate::graph::Edge| e.lane && e.length() > 40.0;
        let on = s.graph.edges.iter().position(|e| long(&e)).unwrap();
        let (at, way) = s.graph.edges[on].path.sample(s.graph.edges[on].length() / 2.0);
        let id = s.put(0, at, way, 0.0).unwrap();
        assert!(s.settled(id));
        // Across a junction, and fast towards the next one.
        let through = s.graph.edges.iter().position(|e| !e.lane && e.turn == Turn::Straight).unwrap();
        let (cross, along) = s.graph.edges[through].path.sample(s.graph.edges[through].length() / 2.0);
        let c = s.car_mut(id).unwrap();
        (c.at, c.forward) = (cross, along);
        assert!(!s.settled(id));
        let c = s.car_mut(id).unwrap();
        (c.at, c.forward, c.speed) = (at, way, 30.0);
        assert!(!s.settled(id));
    }

    #[test]
    fn a_body_far_from_the_way_ahead_is_passed_over_and_no_other() {
        let mut s = street(5);
        s.populate(Vec2::ZERO, 40, 40, &|_| true);
        (0..100).for_each(|_| s.step(DT, &[], &[]));
        // As it was: every stretch measured to the centimetre.
        let measured = |route: &[Stretch], at: Vec2| {
            let mut best: Option<(f32, f32)> = None;
            for &(e, base) in route {
                let (along, side) = s.graph.edges[e].path.project(at);
                if side.abs() < 9.0 && best.is_none_or(|b| side.abs() < b.0.abs() - 1e-3) {
                    best = Some((side, base + along));
                }
            }
            best
        };
        let (mut on, mut off) = (0, 0);
        for (i, c) in s.cars.iter().enumerate() {
            let route = s.route(i, 95.0);
            for k in 0..400 {
                let at = c.at + Vec2::new((k % 20) as f32 - 9.7, (k / 20) as f32 - 9.7) * 7.3;
                // A body without any size: its edges are its middle.
                let found = s.span(&route, at, c.forward, Vec2::ZERO, 0.0).map(|f| (f.left, f.near));
                assert_eq!(found, measured(&route, at), "{} at {at}", c.id);
                if found.is_some() { on += 1 } else { off += 1 }
            }
        }
        assert!(on > 200 && off > 200, "{on} on the way, {off} beside it");
    }
    /// The deepest overlap of any two cars that are within reach of each other.
    fn worst(s: &Street) -> (f32, String) {
        let mut worst = (0.0, String::new());
        for (i, a) in s.cars.iter().enumerate() {
            // On another level, a bridge over the car is not in its way.
            for b in s.cars[..i].iter().filter(|b| b.at.distance_squared(a.at) < 100.0 && (b.y - a.y).abs() <= LEVEL) {
                let depth = overlap(plan(a), plan(b));
                if depth > worst.0 {
                    let tell = |c: &Car| format!("{} {} s {:.1} v {:.1}", c.id, s.graph.edges[c.edge].id, c.s, c.speed);
                    worst = (depth, format!("{depth:.2} m: {} / {}", tell(a), tell(b)));
                }
            }
        }
        worst
    }

    /// Runs traffic and checks the rules that must always hold. Returns how far each car drove, and the car-seconds
    /// on each kind of road (the first part of a lane's name).
    fn watch(s: &mut Street, seconds: f32, centre: Vec2, count: usize) -> (HashMap<u32, f32>, HashMap<String, usize>) {
        // The game too asks again and again until the streets are full.
        for _ in 0..20 {
            s.populate(centre, count, count, &|_| true);
        }
        let mut driven: HashMap<u32, f32> = HashMap::new();
        let mut was: HashMap<u32, Vec2> = HashMap::new();
        let mut ys: HashMap<u32, f32> = HashMap::new();
        let mut visits: HashMap<String, usize> = HashMap::new();
        for step in 0..(seconds / DT) as usize {
            s.step(DT, &[], &[]);
            let time = step as f32 * DT;
            for c in &s.cars {
                let before = was.insert(c.id, c.at).unwrap_or(c.at);
                *driven.entry(c.id).or_default() += c.at.distance(before);
                assert!(
                    c.still < 150.0,
                    "at {time:.0} s car {} stands on {} at {:.1}, light {:?}, waited {:.0}",
                    c.id,
                    s.graph.edges[c.edge].id,
                    c.s,
                    s.lamp(c.edge),
                    c.waited
                );
                // Heights: a car is at the height of its road, it never jumps from one to another, and its wheels, as the
                // car is pitched on the slope, are within 15 cm of the road. (Drawn flat, a 4.2 m bus is 17 cm off at 8 %.)
                let path = &s.graph.edges[c.edge].path;
                let name = s.graph.edges[c.edge].id.split(':').next().unwrap_or_default().to_string();
                *visits.entry(name).or_default() += 1;
                assert!((c.y - path.height(c.s)).abs() < 1e-5, "car {} is at {} m, its road at {} m", c.id, c.y, path.height(c.s));
                let was_y = ys.insert(c.id, c.y).unwrap_or(c.y);
                assert!((c.y - was_y).abs() <= 0.2, "at {time:.1} s car {} jumps from {was_y:.2} m to {:.2} m", c.id, c.y);
                let half = c.model().wheelbase / 2.0;
                if c.s - half >= 0.0 && c.s + half <= path.length() {
                    for wheel in [c.s - half, c.s + half] {
                        let modelled = c.y + c.pitch.sin() * (wheel - c.s);
                        let off = (modelled - path.height(wheel)).abs();
                        assert!(off <= 0.15, "at {time:.1} s car {} has a wheel {off:.3} m off the road", c.id);
                    }
                }
            }
            for e in &s.events {
                assert!(!matches!(e, Event::Line { lamp: Some(Lamp::Red), .. }), "at {time:.0} s: {e:?}");
            }
            let (depth, who) = worst(s);
            assert!(depth < 0.1, "at {time:.1} s cars overlap by {who}");
        }
        (driven, visits)
    }

    #[test]
    fn a_horn_is_meant_for_the_next_car_that_goes_the_same_way() {
        let mut s = street(4);
        for _ in 0..20 {
            s.populate(Vec2::ZERO, 24, 24, &|_| true);
        }
        let c = s.cars[0].clone();
        let id = s.before(c.at - c.forward * 8.0, c.forward, c.y).expect("somebody is right ahead");
        let far = (s.car(id).unwrap().at - c.at).dot(c.forward);
        assert!(far <= 0.01, "a nearer one than {far}");
        assert_ne!(s.before(c.at + c.forward * 8.0, -c.forward, c.y), Some(c.id), "it comes towards them");
        assert_ne!(s.before(c.at + c.forward * 8.0, c.forward, c.y), Some(c.id), "it is behind them");
        let old = s.cars[0].pace;
        (s.cars[0].held_up, s.cars[0].nerve) = (9.0, 12.0);
        (0..9).for_each(|_| s.go_on(c.id));
        let now = &s.cars[0];
        assert!(now.nerve == 9.0 && now.pace >= old && now.pace <= old.max(1.15), "{} {}", now.nerve, now.pace);
    }

    #[test]
    fn ten_minutes_without_jams_overlaps_or_red_lights_run() {
        let mut s = street(1);
        let (driven, _) = watch(&mut s, 600.0, Vec2::ZERO, 24);
        assert!(driven.len() > 18, "{} cars", driven.len());
        for (id, far) in driven {
            assert!(far > 800.0, "car {id} drove {far:.0} m in ten minutes");
        }
    }

    /// Needs the exported city, which `tools/fetch-assets.mjs` fetches; without it there is nothing to test.
    #[test]
    fn the_real_city_flows_too() {
        let file = oc_city::export::folder().join("graph.json");
        let Ok(text) = std::fs::read_to_string(&file) else {
            eprintln!("SKIPPED: no {file:?}");
            return;
        };
        for (seed, x, z) in [(5, -100.0, 60.0), (6, 450.0, 0.0), (7, 0.0, 450.0)] {
            let mut s = Street::new(Graph::read(&text).unwrap(), &[], seed);
            assert_eq!(s.lights.shown.junctions.len(), 61);
            let (driven, _) = watch(&mut s, 180.0, Vec2::new(x, z), 26);
            let mean = driven.values().sum::<f32>() / driven.len() as f32;
            assert!(driven.len() > 20 && mean > 500.0, "round {x}, {z}: {} cars drove {mean:.0} m each", driven.len());
        }
    }

    #[test]
    fn taxis_turn_up_in_the_real_city_within_the_number_of_cars() {
        let file = oc_city::export::folder().join("graph.json");
        let Ok(text) = std::fs::read_to_string(&file) else {
            eprintln!("SKIPPED: no {file:?}");
            return;
        };
        let mut s = Street::new(Graph::read(&text).unwrap(), &[], 9);
        // The streets filled a hundred times: taxis among all the cars.
        let mut taxis = |near: Vec2| {
            (0..100).fold((0, 0), |(taxis, all), _| {
                s.cars.clear();
                s.populate(near, 26, 26, &|_| true);
                assert!(s.cars.len() <= 26);
                (taxis + s.cars.iter().filter(|c| c.model().id == fleet::TAXI).count(), all + s.cars.len())
            })
        };
        let share = |(taxis, all): (usize, usize)| taxis as f32 / all as f32;
        let suburb = taxis(Vec2::new(336.0, -328.0));
        let town = taxis(Vec2::new(338.0, 286.0));
        let ranks = fleet::RANKS.map(&mut taxis);
        assert!(suburb.1 > 500 && share(suburb) < 0.05, "{suburb:?}");
        for busy in [town].iter().chain(&ranks) {
            assert!(busy.1 > 500 && share(*busy) > 0.06, "{town:?} {ranks:?}");
        }
    }

    /// The town with so many people on bicycles among its cars.
    #[test]
    fn a_town_with_bicycles_flows_and_nobody_touches_them() {
        let mut s = street(12);
        s.cycles = 4;
        let (driven, _) = watch(&mut s, 200.0, Vec2::ZERO, 24);
        let cycles: Vec<&Car> = s.cars.iter().filter(|c| c.cycle()).collect();
        assert!(cycles.len() == 4 && s.cars.len() > 18 && s.cars.len() <= 24, "{} of {}", cycles.len(), s.cars.len());
        for c in cycles {
            assert!(driven[&c.id] > 200.0 && c.speed < 8.0, "{} rode {:.0} m", c.id, driven[&c.id]);
        }
    }

    /// Runs until the time is up; the least room between a car and a bicycle beside it, and whether the car got ahead in the lane.
    fn beside(s: &mut Street, car: u32, cycle: u32, seconds: f32, mut each: impl FnMut(&Street)) -> (f32, bool) {
        let (mut room, mut ahead) = (f32::MAX, false);
        for _ in 0..(seconds / DT) as usize {
            s.step(DT, &[], &[]);
            each(s);
            let (Some(a), Some(b)) = (s.car(car), s.car(cycle)) else { break };
            let to = b.at - a.at;
            if to.dot(a.forward).abs() < a.half.y + b.half.y {
                room = room.min(to.dot(right_of(a.forward)).abs() - a.half.x - b.half.x);
            }
            ahead |= a.edge == b.edge && a.s > b.s + 3.0;
        }
        (room, ahead)
    }

    #[test]
    fn a_car_overtakes_a_bicycle_with_a_metre_of_room_and_comes_back() {
        let mut s = street(11);
        let l = lane(&s, "lane:0,1>0,2:0");
        let cycle = s.add(17, l, 30.0, 0.9).unwrap();
        let car = s.add(0, l, 12.0, 0.5).unwrap();
        (s.cars[0].pace, s.cars[1].pace) = (0.85, 1.0);
        let (mut out, mut home) = (false, false);
        let (room, ahead) = beside(&mut s, car, cycle, 14.0, |s| {
            let c = s.car(car).unwrap();
            out |= c.overtakes() && c.off_line() < -1.0;
            home |= out && !c.overtakes() && c.edge == l && c.off_line().abs() < 0.2;
        });
        assert!(ahead && out && home, "{ahead} {out} {home}");
        assert!(room > 0.8 && room < 3.0, "{room} m beside the bicycle");
    }

    #[test]
    fn a_truck_does_not_overtake_a_bicycle_while_somebody_comes() {
        let mut s = street(13);
        let (l, against) = (lane(&s, "lane:0,1>0,2:0"), lane(&s, "lane:0,2>0,1:0"));
        let cycle = s.add(17, l, 30.0, 0.9).unwrap();
        let truck = s.add(3, l, 10.0, 0.5).unwrap();
        let comes = s.add(0, against, 55.0, 0.5).unwrap();
        (s.cars[0].pace, s.cars[1].pace) = (0.85, 1.0);
        let mut far = f32::MIN;
        let (room, _) = beside(&mut s, truck, cycle, 20.0, |s| {
            assert!(worst(s).0 < 0.05, "{}", worst(s).1);
            if let (Some(t), Some(o)) = (s.car(truck), s.car(comes))
                && t.overtakes()
                && o.edge == against
            {
                far = far.max((o.at - t.at).dot(t.forward));
            }
        });
        assert!(far < 9.0 && room > 0.5, "one was still {far} m ahead, {room} m of room");
    }

    #[test]
    fn on_a_wide_road_a_bicycle_keeps_to_its_strip_and_cars_just_drive_past() {
        let mut s = street(14);
        let l = lane(&s, "lane:1,0>1,1:1");
        let cycle = s.add(18, l, 45.0, 0.9).unwrap();
        s.cars[0].pace = 0.6;
        for _ in 0..35 {
            s.step(DT, &[], &[]);
        }
        let off = s.car(cycle).unwrap().off_line();
        assert!((2.0..2.4).contains(&off), "{off}");
        let car = s.add(0, l, 20.0, 0.5).unwrap();
        let mut turned = false;
        let (room, ahead) = beside(&mut s, car, cycle, 9.0, |s| turned |= s.car(car).unwrap().overtakes());
        assert!(ahead && !turned && room > 0.6, "{ahead} {turned} {room}");
    }

    #[test]
    fn the_player_on_a_bicycle_is_overtaken_too_but_not_near_the_junction() {
        let mut s = street(15);
        let l = lane(&s, "lane:0,1>0,2:0");
        for (from, wanted) in [(30.0, true), (75.0, false)] {
            // Nobody is left of the time before.
            s.step(DT, &[], &[]);
            s.cars.clear();
            let car = s.add(0, l, from - 18.0, 0.5).unwrap();
            s.cars[0].pace = 1.0;
            let mut out = false;
            for step in 0..60 {
                let (at, way) = s.graph.edges[l].path.sample(from + 4.0 * DT * step as f32);
                let half = Vec2::new(0.31, 0.9);
                let player = Thing { half, velocity: way * 4.0, ..thing(Kind::PlayerCar, at + right_of(way) * 0.6, way) };
                s.step(DT, &[player], &[]);
                let c = s.car(car).unwrap();
                out |= c.overtakes();
                assert!(overlap(plan(c), (player.at, way, half)) <= 0.0);
            }
            assert_eq!(out, wanted, "from {from} m");
        }
    }

    #[test]
    fn a_closed_street_empties_and_fills_again() {
        let mut s = street(4);
        let l = lane(&s, "lane:0,1>0,2:0");
        let ends = |s: &Street| (s.graph.edges[l].path.sample(0.0).0, s.graph.edges[l].path.sample(1e6).0);
        let (a, b) = ends(&s);
        let inside = |s: &Street| s.cars.iter().filter(|c| near(c.at, a, b) < 9.0).count();
        let most = |s: &mut Street, seconds: f32| {
            let mut most = 0;
            for _ in 0..(seconds / DT) as usize {
                s.populate(Vec2::ZERO, 24, 3, &|_| true);
                s.step(DT, &[], &[]);
                most = most.max(inside(s));
            }
            most
        };
        assert!(most(&mut s, 120.0) > 0);
        s.shut = Some((a, b));
        most(&mut s, 60.0);
        assert_eq!(most(&mut s, 120.0), 0);
        s.shut = None;
        assert!(most(&mut s, 120.0) > 0);
    }
    fn near(p: Vec2, a: Vec2, b: Vec2) -> f32 {
        let along = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        p.distance(a + (b - a) * along)
    }

    #[test]
    fn a_car_stops_for_somebody_in_the_road_honks_and_goes_on() {
        let mut s = street(2);
        let l = lane(&s, "lane:0,1>0,2:0");
        let id = s.add(0, l, 20.0, 0.8).unwrap();
        let (at, way) = s.graph.edges[l].path.sample(48.0);
        // On the line itself, so that there is no way round.
        let player = thing(Kind::Player, at, way);
        let mut honks = 0;
        // Not so long that it takes the player for somebody who stands there for good, and drives round.
        for _ in 0..88 {
            s.step(DT, &[player], &[]);
            honks += s.events.iter().filter(|e| matches!(e, Event::Honk(_))).count();
            assert!(overlap(plan(s.car(id).unwrap()), (at, way, player.half)) <= 0.0);
        }
        let c = s.car(id).unwrap();
        assert!(c.speed < 0.5 && c.s > 38.0 && honks > 0, "speed {} at {}, {honks} honks", c.speed, c.s);
        for _ in 0..60 {
            s.step(DT, &[], &[]);
        }
        assert!(s.car(id).unwrap().speed > 4.0);
    }

    #[test]
    fn a_car_that_stands_for_ever_is_passed_but_not_into_oncoming_cars() {
        let mut s = street(3);
        let (l, against) = (lane(&s, "lane:0,1>0,2:0"), lane(&s, "lane:0,2>0,1:0"));
        let id = s.add(1, l, 12.0, 0.8).unwrap();
        s.add(0, against, 15.0, 0.5).unwrap();
        s.add(3, against, 40.0, 0.5).unwrap();
        let (at, way) = s.graph.edges[l].path.sample(55.0);
        let parked = thing(Kind::Car, at, way);
        let mut passed = false;
        for step in 0..600 {
            s.step(DT, &[parked], &[]);
            let Some(c) = s.car(id) else { break };
            let hit = overlap(plan(c), (at, way, parked.half));
            assert!(hit <= 0.0, "it scrapes the parked car by {hit:.2} m at {:.1} s", step as f32 * DT);
            assert!(worst(&s).0 < 0.05, "{}", worst(&s).1);
            passed |= c.edge != l || c.s > 70.0;
        }
        assert!(passed, "still at {:.1}", s.car(id).unwrap().s);
    }

    #[test]
    fn a_car_with_nobody_at_the_wheel_does_not_wait_for_the_light() {
        let mut s = street(3);
        let l = lane(&s, "lane:0,1>1,1:0");
        let id = s.add(0, l, 12.0, 0.8).unwrap();
        s.halt(id, 100.0);
        let (at, way) = s.graph.edges[l].path.sample(s.graph.edges[l].length() - 5.0);
        let driven = thing(Kind::Car, at, way);
        let empty = Thing { id: 10, empty: true, ..thing(Kind::Car, at + right_of(way) * 40.0, way) };
        // Nor one far before the line with a free road ahead.
        let alone = Thing { id: 11, ..thing(Kind::Car, at - way * 40.0, way) };
        let mut red = 0;
        for _ in 0..500 {
            s.step(DT, &[driven, empty, alone], &[]);
            if s.still[&9].0 > 5.0 && s.lamp(l) == Some(Lamp::Red) {
                red += 1;
                assert_eq!([0, 1, 2].map(|t| s.stands(0, What::Thing(t))), [false, true, true]);
            }
        }
        assert!(red > 0);
    }

    #[test]
    fn on_two_lanes_a_car_changes_lane_round_a_wreck() {
        let mut s = street(4);
        let (l, other) = (lane(&s, "lane:1,0>1,1:0"), lane(&s, "lane:1,0>1,1:1"));
        assert_eq!((s.graph.edges[l].right, s.graph.edges[other].left), (Some(other), Some(l)));
        let id = s.add(0, l, 22.0, 0.5).unwrap();
        let (at, way) = s.graph.edges[l].path.sample(75.0);
        let wreck = thing(Kind::Car, at, way);
        let mut changed = false;
        for _ in 0..300 {
            s.step(DT, &[wreck], &[]);
            let c = s.car(id).unwrap();
            changed |= c.edge == other;
            assert!(overlap(plan(c), (at, way, wreck.half)) <= 0.0);
        }
        assert!(changed);
    }

    #[test]
    fn a_siren_gets_room() {
        let mut s = street(5);
        let l = lane(&s, "lane:0,1>0,2:0");
        let id = s.add(0, l, 40.0, 0.8).unwrap();
        for step in 0..25 {
            let (at, way) = s.graph.edges[l].path.sample(5.0 + step as f32);
            let siren = Thing { siren: true, velocity: way * 10.0, ..thing(Kind::Car, at, way) };
            s.step(DT, &[siren], &[]);
        }
        let c = s.car(id).unwrap();
        assert!(c.off_line() > 0.5 && c.speed < s.graph.edges[l].limit * 0.7, "{} m aside, {} m/s", c.off_line(), c.speed);
        // It stands at the kerb until the siren is past, and drives on.
        let mut stood = false;
        for step in 25..160 {
            let (at, way) = s.graph.edges[l].path.sample(5.0 + step as f32);
            let siren = Thing { siren: true, velocity: way * 10.0, ..thing(Kind::Car, at + right_of(way) * -3.0, way) };
            s.step(DT, &[siren], &[]);
            stood |= s.car(id).is_some_and(|c| c.speed < STANDING);
        }
        assert!(stood && s.car(id).unwrap().speed > 3.0);
    }

    #[test]
    fn who_cannot_get_out_of_the_way_does_not_creep_on_before_a_siren() {
        let mut s = street(5);
        let l = lane(&s, "lane:0,1>0,2:0");
        let id = s.add(0, l, 20.0, 0.8).unwrap();
        let limit = s.graph.edges[l].limit;
        let (mut stood, mut fastest) = (false, 0.0f32);
        // It never gets past: always right behind.
        for _ in 0..300 {
            let c = s.car(id).unwrap();
            let (at, way) = s.graph.edges[l].path.sample((c.s - 12.0).max(1.0));
            s.step(DT, &[Thing { siren: true, velocity: way * 5.0, ..thing(Kind::Car, at, way) }], &[]);
            let Some(c) = s.car(id).filter(|c| c.edge == l) else { break };
            stood |= c.speed < STANDING;
            fastest = if stood { fastest.max(c.speed) } else { 0.0 };
        }
        assert!(stood && fastest > limit * 0.65, "{stood}, {fastest} m/s of {limit}");
    }

    /// An ambulance and a car once stood face to face: the car had stopped for it where the ambulance had to get past something.
    #[test]
    fn nobody_stops_for_a_siren_where_it_has_to_get_past_something() {
        // Where the car starts, and whether it has room to stop before the narrow place.
        for (start, waits) in [(5.0, true), (45.0, false), (58.0, false)] {
            let mut s = street(5);
            let l = lane(&s, "lane:0,1>0,2:0");
            let (e, there) = (&s.graph.edges[l], 60.0);
            let (path, over) = (e.path.clone(), e.oncoming.unwrap());
            let beside = |along: f32, side: f32| {
                let (at, way) = path.sample(along);
                (at + right_of(way) * side, -way)
            };
            let (at, way) = beside(there, -over);
            let parked = Thing { id: 10, empty: true, ..thing(Kind::Car, at, way) };
            let id = s.add(0, l, start, 0.8).unwrap();
            let (mut stood, mut siren) = (false, 115.0);
            while siren > 5.0 {
                siren -= 9.0 * DT;
                // Out round what stands there, and back.
                let out: f32 = (1.0 - ((siren - there).abs() - 5.0) / 7.0).clamp(0.0, 1.0);
                let (at, way) = beside(siren, 2.6 * out - over);
                let comes = Thing { siren: true, velocity: way * 9.0, ..thing(Kind::Car, at, way) };
                s.step(DT, &[parked, comes], &[]);
                let Some(c) = s.car(id).filter(|c| c.edge == l) else { break };
                let hit = overlap(plan(c), (at, way, comes.half));
                assert!(hit <= 0.0, "from {start} m: at {:.0} m it is in the siren's way", c.s);
                let narrow = c.s + c.half.y > there - 10.0 && c.s - c.half.y < there + 5.0;
                assert!(!narrow || c.speed > 1.0, "from {start} m: it stands at {:.0} m, the siren is at {siren:.0} m", c.s);
                stood |= c.speed < STANDING;
            }
            assert!(stood || !waits, "from {start} m: it did not wait");
        }
    }

    /// A fire engine once waited 45 s behind such a car: it leaned to the kerb for the siren, against what it was just passing.
    #[test]
    fn a_car_that_passes_something_gets_past_it_with_a_siren_behind() {
        for seed in 0..6 {
            let mut s = street(seed);
            let l = lane(&s, "lane:0,1>0,2:0");
            let id = s.add(0, l, 12.0, 0.8).unwrap();
            let (there, way) = s.graph.edges[l].path.sample(55.0);
            let parked = Thing { id: 10, empty: true, ..thing(Kind::Car, there, way) };
            let (mut at, mut comes, mut seconds) = (0.0f32, false, 0.0);
            while seconds < 45.0 {
                let Some(c) = s.car(id).filter(|c| c.edge == l && c.s < 70.0) else { break };
                comes |= c.passing() && c.off_line() < -1.0;
                // From behind, up to 7 m before the middle of the car, and there it stands.
                let from = if comes && at == 0.0 { c.s - 14.0 } else { at };
                let to = (from + 10.0 * DT).min(c.s - 7.0).max(from);
                at = if comes { to } else { 0.0 };
                let place = s.graph.edges[l].path.sample(at.max(0.0));
                let siren = Thing { siren: true, velocity: way * (to - from) / DT, ..thing(Kind::Car, place.0, way) };
                s.step(DT, &[parked, siren][..if comes { 2 } else { 1 }], &[]);
                seconds += if comes { DT } else { DT / 4.0 };
            }
            let c = s.car(id).map(|c| (c.s, c.off_line(), c.still));
            assert!(comes && seconds < 20.0, "{seed}: {comes}, after {seconds:.0} s at {c:?}");
        }
    }

    #[test]
    fn the_log_says_what_the_car_before_a_standing_siren_waits_for() {
        let mut s = street(5);
        let l = lane(&s, "lane:0,1>0,2:0");
        let id = s.add(0, l, 40.0, 0.0).unwrap();
        s.halt(id, 100.0);
        let (at, way) = s.graph.edges[l].path.sample(30.0);
        let siren = Thing { siren: true, ..thing(Kind::Car, at, way) };
        let lines: Vec<String> = (0..100)
            .flat_map(|_| {
                s.step(DT, &[siren], &[]);
                s.before_sirens(DT)
            })
            .collect();
        assert!(lines.len() == 1 && lines[0].contains("lane:0,1>0,2:0") && lines[0].contains("halts"), "{lines:?}");
        // One that is in no lane, but nearer.
        let other = Thing { id: 10, ..thing(Kind::Car, at + way * 6.0, right_of(way)) };
        let lines: Vec<String> = (0..110)
            .flat_map(|_| {
                s.step(DT, &[siren, other], &[]);
                s.before_sirens(DT)
            })
            .collect();
        assert!(lines.len() == 1 && lines[0].contains("in no lane"), "{lines:?}");
    }

    #[test]
    fn nobody_drives_across_before_a_siren_that_stands_at_the_junction() {
        let mut s = street(5);
        let (l, across) = (lane(&s, "lane:0,1>1,1:0"), lane(&s, "lane:1,0>1,1:0"));
        let place = |s: &Street, lane: usize, before: f32| s.graph.edges[lane].path.sample(s.graph.edges[lane].length() - before);
        s.add(0, across, s.graph.edges[across].length() - 20.0, 0.3).unwrap();
        let comes = |s: &mut Street, lane: usize, before: f32, siren: bool| {
            let (at, way) = place(s, lane, before);
            s.step(DT, &[Thing { siren, ..thing(Kind::Car, at, way) }], &[]);
            s.stranger_comes(&s.cars[0], &[])
        };
        assert!(comes(&mut s, l, 8.0, true) && !comes(&mut s, l, 8.0, false));
        // The queue before it drives on.
        assert!(!comes(&mut s, across, 32.0, true));
        // One that stands there for long has arrived.
        s.still.get_mut(&9).unwrap().0 = SIREN_STANDS;
        assert!(!comes(&mut s, l, 8.0, true));
    }

    #[test]
    fn who_turns_left_at_the_lights_lets_those_who_come_go_first() {
        // On a lesser road, too: the two face each other and get green at the same moment.
        let mut s = street(5);
        let lanes = ["lane:2,1>1,1:0", "lane:0,1>1,1:0"].map(|id| lane(&s, id));
        let ids = [(Turn::Straight, 3.0), (Turn::Left, 4.0)].into_iter().zip(lanes).enumerate().map(|(i, ((turn, before), lane))| {
            let id = s.add(0, lane, s.graph.edges[lane].length() - before, 0.0).unwrap();
            let way = *s.graph.edges[lane].next.iter().find(|&&n| s.graph.edges[n].turn == turn).unwrap();
            s.cars[i].ahead = [way].into();
            s.plan(i);
            id
        });
        let ids: Vec<u32> = ids.collect();
        while s.lamp(lanes[1]) != Some(Lamp::Red) {
            s.lights.step(DT, &vec![Demand { ahead: [true; 4], ..Demand::default() }; s.graph.clusters.len()]);
        }
        // The seconds at which they drive into the junction.
        let mut went = [f32::INFINITY; 2];
        for step in 0..900_u16 {
            s.step(DT, &[], &[]);
            for (n, &id) in ids.iter().enumerate() {
                if went[n].is_infinite() && s.car(id).is_none_or(|c| c.edge != lanes[n]) {
                    went[n] = f32::from(step) * DT;
                }
            }
            if went.iter().all(|w| w.is_finite()) {
                break;
            }
        }
        let [straight, left] = went;
        assert!(straight < left && left < straight + 12.0, "straight on after {straight} s, to the left after {left} s");
    }

    #[test]
    fn the_lines_at_the_lights_tell_of_the_arrows() {
        let mut s = street(3);
        let busy = Demand { ahead: [true; 4], left: [true; 4], left_near: [true; 4], ..Demand::default() };
        let demand = vec![busy; s.graph.clusters.len()];
        // Of one lane on the main road and one on the side street: nothing, straight on, to the left, both.
        let mut seen = [[0; 4]; 2];
        let of = ["lane:1,0>1,1:0", "lane:0,1>1,1:0"].map(|id| {
            let e = &s.graph.edges[lane(&s, id)];
            e.path.sample(e.length()).0
        });
        for _ in 0..1500 {
            s.lights.step(0.1, &demand);
            for (at, _, [ahead, left]) in s.stop_lines() {
                if let Some(n) = of.iter().position(|p| p.distance(at) < 0.1) {
                    seen[n][usize::from(ahead) + 2 * usize::from(left)] += 1;
                }
            }
        }
        let [main, side] = seen;
        assert!(main[0] > 0 && main[1] > 0 && main[2] > 0 && main[3] == 0, "the main road has an arrow: {main:?}");
        assert!(side[0] > 0 && side[1] == 0 && side[2] == 0 && side[3] > 0, "on the side street they wait for a gap: {side:?}");
    }

    #[test]
    fn the_light_changes_soon_for_a_siren() {
        // Seconds until somebody who waits at the red light has green, while others keep coming on the main road.
        let red = |siren: bool| {
            let mut s = street(3);
            let place = |id: &str, before: f32| {
                let path = &s.graph.edges[lane(&s, id)].path;
                path.sample(s.graph.edges[lane(&s, id)].length() - before)
            };
            let ((at, way), (there, main)) = (place("lane:0,1>1,1:0", 10.0), place("lane:1,0>1,1:0", 25.0));
            let waits = Thing { siren, ..thing(Kind::Car, at, way) };
            let comes = Thing { id: 10, velocity: main * 8.0, ..thing(Kind::Car, there, main) };
            let l = lane(&s, "lane:0,1>1,1:0");
            let steps = (0..900_i32).take_while(|n| {
                // One after the other: what stays in one place is not driving.
                s.step(DT, &[waits, Thing { at: there - main * (n % 2) as f32, ..comes }], &[]);
                s.lamp(l) != Some(Lamp::Green)
            });
            steps.count() as f32 * DT
        };
        let (others, siren) = (red(false), red(true));
        assert!(siren > 2.0 && siren < 15.0 && others > siren + 6.0, "{siren} s, others {others} s");
    }

    /// A concrete barrier across the lane, or across the whole road.
    fn barrier(s: &Street, lane: usize, at: f32, whole: bool) -> Thing {
        let (p, way) = s.graph.edges[lane].path.sample(at);
        let (aside, long) = if whole { (-2.05, 5.5) } else { (0.0, 1.1) };
        Thing { half: Vec2::new(0.3, long), ..thing(Kind::Junk, p + right_of(way) * aside, right_of(way)) }
    }

    #[test]
    fn a_barrier_in_the_lane_is_passed_and_one_across_the_road_turns_cars_back() {
        let mut s = street(6);
        let (l, against) = (lane(&s, "lane:0,1>0,2:0"), lane(&s, "lane:0,2>0,1:0"));
        let id = s.add(0, l, 15.0, 0.8).unwrap();
        let small = barrier(&s, l, 60.0, false);
        let clear = |s: &Street, t: &Thing| s.cars.iter().all(|c| overlap(plan(c), (t.at, t.forward, t.half)) <= 0.0);
        let mut past = false;
        for _ in 0..250 {
            s.step(DT, &[small], &[]);
            assert!(clear(&s, &small));
            past |= s.car(id).is_some_and(|c| c.edge != l || c.s > 70.0);
        }
        assert!(past);

        let mut s = street(7);
        let id = s.add(1, l, 15.0, 0.8).unwrap();
        let wall = barrier(&s, l, 60.0, true);
        let mut turned = 0.0;
        for step in 0..600 {
            s.step(DT, &[wall], &[]);
            assert!(clear(&s, &wall));
            let c = s.car(id).unwrap();
            if turned == 0.0 && c.edge == against && !c.turning() {
                turned = step as f32 * DT;
            }
        }
        assert!(turned > 5.0 && turned < 45.0, "{turned}");
        // Then no more cars come that way, and hardly one has to be taken away because it is too long to turn.
        let mut taken = 0;
        for step in 0..1800 {
            if step % 10 == 0 {
                for id in s.surplus(Vec2::ZERO, &|_| true) {
                    taken += u32::from(s.take(id).is_some_and(|c| c.held_up > 45.0));
                }
                s.populate(Vec2::ZERO, 24, 3, &|_| true);
            }
            s.step(DT, &[wall], &[]);
            assert!(clear(&s, &wall));
            assert!(worst(&s).0 < 0.1, "{}", worst(&s).1);
            let long = s.cars.iter().find(|c| c.still > 75.0);
            assert!(long.is_none(), "car {} on {} at {}", long.unwrap().id, s.graph.edges[long.unwrap().edge].id, long.unwrap().s);
        }
        assert!(taken < 8, "{taken} taken away");
    }

    #[test]
    fn cars_keep_out_of_a_gunfight_and_do_not_queue_round_it() {
        // In the middle of a street, and near the junction in the middle of the town.
        for (seed, fight) in [(9, Vec2::new(-150.0, 75.0)), (10, Vec2::new(60.0, 0.0))] {
            let mut s = street(seed);
            let run = |s: &mut Street| {
                s.populate(Vec2::ZERO, 24, 3, &|_| true);
                s.step(DT, &[], &[]);
            };
            (0..400).for_each(|_| run(&mut s));
            let inside = |c: &Car| c.at.distance(fight) < SHOT.0;
            // Who is there or nearly there when it begins may not be able to stop.
            let close = |c: &Car| c.at.distance(fight) < SHOT.0 + 70.0;
            let mut were: Vec<u32> = s.cars.iter().filter(|c| close(c)).map(|c| c.id).collect();
            let (mut went_in, mut waited, mut appeared) = (0, 0.0f32, s.next_id);
            for step in 0..700 {
                // Shots for 40 seconds.
                if step < 400 && step % 20 == 0 {
                    s.danger(fight, SHOT);
                }
                run(&mut s);
                for c in s.cars.iter().filter(|c| inside(c)) {
                    assert!(c.id < appeared, "one appeared in it");
                    if !were.contains(&c.id) {
                        were.push(c.id);
                        went_in += 1;
                    }
                }
                appeared = s.next_id;
                waited = s.cars.iter().map(|c| c.held_up).fold(waited, f32::max);
                assert!(worst(&s).0 < 0.1, "{}", worst(&s).1);
                if step == 650 {
                    assert!(!s.trouble.places.is_empty());
                }
            }
            assert!(went_in == 0 && waited < 45.0, "at {fight} {went_in} went in, one waited {waited} s");
            assert!(s.trouble.places.is_empty() && s.barred.is_empty());
            let mut back = false;
            for _ in 0..900 {
                run(&mut s);
                back |= s.cars.iter().any(inside);
            }
            assert!(back, "nobody drives there any more");
        }
    }

    #[test]
    fn a_car_gets_past_what_falls_into_its_way_in_a_junction() {
        let mut s = street(8);
        let l = lane(&s, "lane:0,1>1,1:0");
        let way = lane(&s, "turn:lane:0,1>1,1:0:lane:1,1>2,1:0");
        let id = s.add(0, l, 60.0, 0.5).unwrap();
        s.cars[0].ahead = VecDeque::from([way]);
        s.plan(0);
        let (at, along) = s.graph.edges[way].path.sample(24.0);
        let wreck = thing(Kind::Car, at, along);
        let (mut there, mut past) = (false, false);
        for _ in 0..900 {
            let c = s.car(id).unwrap();
            there |= c.edge == way;
            past |= there && c.edge != way;
            s.step(DT, if there { std::slice::from_ref(&wreck) } else { &[] }, &[]);
            let c = s.car(id).unwrap();
            assert!(!there || overlap(plan(c), (at, along, wreck.half)) <= 0.0);
            if past && c.s > 10.0 {
                return;
            }
        }
        panic!("it never came past: {there} {past}");
    }

    fn hills_street(seed: u64) -> Street {
        Street::new(test_town::hills(), &[], seed)
    }
    /// Where the bridge over the road crosses it: the lane of the road, and the middle of the crossing.
    fn crossing(s: &Street) -> (usize, Vec2) {
        let at = Vec2::new(200.0, -100.0);
        (lane(s, "road:1"), at)
    }

    #[test]
    fn the_hill_town_is_on_the_levels_it_is_drawn_on() {
        let s = hills_street(1);
        for e in &s.graph.edges {
            let heights = (0..=10).map(|k| e.path.height(e.length() * k as f32 / 10.0));
            if e.id.starts_with("bridge:") {
                assert!(heights.clone().all(|h| (h - 6.0).abs() < 1e-4), "{}", e.id);
            }
            if e.id.starts_with("road:") {
                assert!(heights.clone().all(|h| h.abs() < 1e-4), "{}", e.id);
            }
        }
        let grade = |id: &str| {
            let e = &s.graph.edges[lane(&s, id)];
            e.path.grade(e.length() / 2.0)
        };
        assert!((grade("hill:0") - 0.08).abs() < 1e-3, "{}", grade("hill:0"));
        assert!((grade("hill:2") + 0.08).abs() < 1e-3, "{}", grade("hill:2"));
        assert!(grade("hill:1").abs() < 1e-6 && grade("road:0").abs() < 1e-6);
    }

    #[test]
    fn a_flat_town_has_no_heights_at_all() {
        let mut s = street(3);
        for _ in 0..20 {
            s.populate(Vec2::ZERO, 24, 24, &|_| true);
        }
        (0..200).for_each(|_| s.step(DT, &[], &[]));
        assert!(!s.cars.is_empty());
        assert!(s.cars.iter().all(|c| c.y == 0.0 && c.pitch == 0.0));
        assert!(s.graph.edges.iter().all(|e| e.path.height(e.length() / 3.0) == 0.0 && e.path.grade(1.0) == 0.0));
    }

    #[test]
    fn uphill_a_car_loses_the_climb_and_downhill_it_gains_nothing() {
        // Each car is alone on its lane, at the same place and speed, with the same limit: only the grade is different.
        let after_a_step = |id: &str| {
            let mut s = hills_street(1);
            let lane = lane(&s, id);
            let car = s.add(0, lane, 60.0, 1.0).expect("the lane is free");
            let c = s.car_mut(car).unwrap();
            (c.speed, c.pace) = (6.0, 1.0);
            s.step(DT, &[], &[]);
            s.car(car).unwrap().speed
        };
        let flat = after_a_step("road:0");
        let up = after_a_step("hill:0");
        let down = after_a_step("hill:2");
        let climb = CLIMB * 0.08 * DT;
        assert!(((flat - up) - climb).abs() < 0.004, "flat {flat}, uphill {up}, the climb {climb}");
        assert!((flat - down).abs() < 0.004, "flat {flat}, downhill {down}");
    }

    #[test]
    fn a_car_on_a_bridge_does_not_brake_for_a_parked_car_on_the_road_underneath() {
        // A car comes along the road at 8 m/s, and a parked car stands where the bridge crosses it, at the height given.
        let run = |height: f32| {
            let mut s = hills_street(2);
            let (lane, at) = crossing(&s);
            let s0 = s.graph.edges[lane].path.project(at).0;
            let car = s.add(0, lane, s0 - 45.0, 1.0).expect("the lane is free");
            let c = s.car_mut(car).unwrap();
            (c.speed, c.pace) = (8.0, 1.0);
            let parked = Thing { id: 50, empty: false, y: height, ..thing(Kind::Car, at, Vec2::X) };
            let mut speeds = vec![];
            for _ in 0..30 {
                s.step(DT, &[parked], &[]);
                speeds.push(s.car(car).unwrap().speed);
            }
            speeds
        };
        let bridge = run(6.0);
        let road = run(0.0);
        let (bridge_last, road_last) = (*bridge.last().unwrap(), *road.last().unwrap());
        assert!(bridge.iter().all(|v| *v > 7.0), "it slowed under the bridge: {bridge:?}");
        // The same car on the road brakes for the parked one: it is well slower after three seconds.
        assert!(road_last < bridge_last - 1.0, "a car on the road does not brake for the parked car: {road:?}");
    }

    #[test]
    fn a_car_is_put_on_a_bridge_over_a_parked_car_and_not_on_the_road_under_it() {
        let spawn = |height: f32, lane_name: &str| {
            let mut s = hills_street(3);
            let (road, at) = crossing(&s);
            let lane = if lane_name == "road:1" { road } else { lane(&s, lane_name) };
            let s0 = s.graph.edges[lane].path.project(at).0;
            let parked = Thing { id: 50, empty: false, y: height, ..thing(Kind::Car, at, Vec2::X) };
            s.step(DT, &[parked], &[]);
            s.add(0, lane, s0, 1.0).is_some()
        };
        // On the road, a parked car on the road is in the way; a parked car on the bridge is not.
        assert!(!spawn(0.0, "road:1"));
        assert!(spawn(6.0, "road:1"));
        // On the bridge, it is the other way round.
        assert!(!spawn(6.0, "bridge:0"));
        assert!(spawn(0.0, "bridge:0"));
    }

    #[test]
    fn a_car_on_the_bridge_over_water_stays_six_metres_up_all_the_way_round() {
        let mut s = hills_street(9);
        let lane_id = lane(&s, "lake:0");
        let at = Vec2::new(500.0, -100.0);
        let s0 = s.graph.edges[lane_id].path.project(at).0;
        let id = s.add(0, lane_id, s0, 1.0).expect("a car goes onto the bridge over water");
        let mut seen = 0;
        // Round the loop of 800 m at 11 m/s and on: two minutes is enough for a turn at every corner.
        for _ in 0..(120.0 / DT) as usize {
            s.step(DT, &[], &[]);
            if let Some(c) = s.cars.iter().find(|c| c.id == id) {
                seen += 1;
                assert!((c.y - 6.0).abs() < 0.05, "a car on the water bridge is at {} m, not 6", c.y);
                assert!(c.at.x > 380.0 && c.at.x < 620.0 && c.at.y.abs() < 120.0, "off the bridge at {:?}", c.at);
            }
        }
        assert!(seen > 900, "the car was on the bridge only {seen} steps");
    }

    #[test]
    fn ten_minutes_on_a_hill_and_under_bridges_flow_and_nobody_changes_level_by_mistake() {
        let mut s = hills_street(7);
        // Cars spawn 28 to 130 m from the middle: from here the road and the bridges are both in reach.
        let (driven, visits) = watch(&mut s, 600.0, Vec2::new(150.0, 0.0), 40);
        assert!(driven.len() > 20, "{} cars", driven.len());
        assert!(visits.get("bridge").copied().unwrap_or(0) > 0 && visits.get("road").copied().unwrap_or(0) > 0, "{visits:?}");
        let mut s = hills_street(8);
        let (driven, visits) = watch(&mut s, 600.0, Vec2::new(-500.0, 0.0), 16);
        assert!(driven.len() > 10, "{} cars", driven.len());
        assert!(visits.get("hill").copied().unwrap_or(0) > 0, "{visits:?}");
    }

    #[test]
    fn the_road_under_a_body_is_the_one_on_its_level() {
        let s = hills_street(4);
        let at = Vec2::new(200.0, -100.0);
        assert_eq!(s.graph.road_height(at, 6.0, 9.0), 6.0, "on the bridge");
        assert_eq!(s.graph.road_height(at, 0.0, 9.0), 0.0, "on the road under it");
        assert_eq!(s.graph.road_height(Vec2::new(900.0, 900.0), 3.0, 9.0), 0.0, "in nobody's town");
        // A car on the hill is at the height of the hill, and so is the road it stands on.
        let up = lane(&s, "hill:0");
        let p = s.graph.edges[up].path.sample(90.0).0;
        let h = s.graph.edges[up].path.height(90.0);
        assert!((s.graph.road_height(p, h, 9.0) - h).abs() < 1e-4);
    }

    /// A sideways shift that jitters about zero does not flash an indicator, and a real shift that jitters round the dead zone
    /// stays shown for the hold.
    #[test]
    fn a_jitter_about_zero_does_not_flash_the_indicator() {
        let (mut shown, mut since) = (0i8, f64::NEG_INFINITY);
        for k in 0..100 {
            let shift = if k % 2 == 0 { 0.45 } else { -0.2 };
            assert_eq!(steady_side(&mut shown, &mut since, shift, 10.0 + f64::from(k) * 0.04), 0, "frame {k}");
        }
        let mut seen = vec![];
        for k in 0..50 {
            let shift = if k % 2 == 0 { 0.8 } else { 0.45 };
            seen.push(steady_side(&mut shown, &mut since, shift, 20.0 + f64::from(k) * 0.04));
        }
        assert!(seen.iter().all(|&s| s == 1), "a real shift shows, and the dead zone keeps it");
        // The shift flips to the other side every frame for two seconds: the indicator changes at most once per hold, not every frame.
        let mut flip = vec![];
        for k in 0..50 {
            let shift = if k % 2 == 0 { -0.8 } else { 0.8 };
            flip.push(steady_side(&mut shown, &mut since, shift, 30.0 + f64::from(k) * 0.04));
        }
        let changes = flip.windows(2).filter(|w| w[0] != w[1]).count();
        assert!(changes <= 2, "{changes} changes in two seconds");
    }
}
