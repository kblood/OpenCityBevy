//! The lifts of the flats and the towers, see [`oc_interiors::lifts`]: called at their door, told where to go, and there after a
//! ride. The cabin stands still: half way, with its door shut, whoever is in it is in the same cabin on another storey.
//!
//! Cost: the shafts near the player are looked at once a frame, and there are never more than a few.

use super::{doors::Doors, partner::Partner, rooms::Rooms};
use crate::{core::Between, player::Walker};
use bevy::prelude::*;
use oc_contract::*;
use oc_economy::{house, plugin::Holdings};
use oc_interiors::{
    Room,
    lifts::{self, DEEP, HALF, HIGH, Shaft},
    rooms::Kind,
};
use oc_police::wants as police;
use oc_sound::wants::Hum;

const OWNER: &str = "lift";
/// Below a shop's counter, above sitting down.
const RANK: u8 = 13;
/// From a shaft that is farther away nobody hears or sees anything.
const NEAR: f32 = 40.0;
/// One stands so near its door to call it.
const CALLS: f32 = 1.7;
/// Seconds it stays open, waits for a friend, and needs to set off and to stop.
const OPEN: f32 = 6.0;
const WAITS: f32 = 5.0;
const STARTS: f32 = 2.5;
/// Whoever holds it on their storey, or stands before its door, keeps it so long from those who call it elsewhere.
const KEEPS: f32 = 6.0;
/// It waits so long for the rest of a crew.
const BOARDS: f32 = 8.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum State {
    #[default]
    Idle,
    /// On its way to `at`, with somebody or nobody.
    Comes {
        left: f32,
        rider: Option<Entity>,
    },
    /// Told to go, the door still open for a friend.
    Waits {
        to: usize,
        left: f32,
    },
    /// The door shuts, unless somebody stands in it.
    Shuts {
        to: usize,
        left: f32,
    },
    Rides {
        to: usize,
        left: f32,
        half: f32,
    },
}
#[derive(Clone, Copy, Debug, Default)]
struct Car {
    /// Index of the stop.
    at: usize,
    state: State,
    /// Seconds the door stays open.
    open: f32,
    /// Seconds that somebody waits for it on another storey, and that a crew has been getting in.
    called: f32,
    held: f32,
}
#[derive(Resource)]
pub struct Lifts {
    shafts: Vec<(Shaft, Car)>,
    /// For each room its shaft and stop.
    of: Vec<Option<(usize, usize)>>,
    chosen: usize,
}
impl FromWorld for Lifts {
    fn from_world(world: &mut World) -> Lifts {
        let rooms = world.get_resource_or_init::<Rooms>();
        let shafts: Vec<_> = lifts::shafts(&rooms.0).into_iter().map(|s| (s, Car::default())).collect();
        let mut of = vec![None; rooms.0.len()];
        for (i, (shaft, _)) in shafts.iter().enumerate() {
            for (k, stop) in shaft.stops.iter().enumerate() {
                of[stop.room] = Some((i, k));
            }
        }
        Lifts { shafts, of, chosen: 0 }
    }
}

/// The floor in the middle of a room's cabin.
fn cabin(room: &Room) -> Vec3 {
    let p = room.at(room.cabin().unwrap_or(0.0), room.depth() - DEEP / 2.0);
    Vec3::new(p.x, room.floor, p.y)
}
fn within(room: &Room, at: Vec3) -> bool {
    let off = at - cabin(room);
    off.x.abs() < HALF && off.z.abs() < DEEP / 2.0 && (-0.4..HIGH).contains(&off.y)
}
/// Before its door.
fn at_door(room: &Room, at: Vec3) -> bool {
    let p = room.at(room.cabin().unwrap_or(0.0), room.depth() - DEEP - 0.5);
    (at.y - room.floor).abs() < 1.0 && Vec2::new(at.x, at.z).distance(p) < CALLS && !within(room, at)
}

impl Lifts {
    /// Whether the door in this room is to be open.
    pub fn opens(&self, room: usize) -> bool {
        let Some((i, k)) = self.of.get(room).copied().flatten() else { return false };
        let car = &self.shafts[i].1;
        car.at == k && car.open > 0.0 && matches!(car.state, State::Idle | State::Waits { .. })
    }
    /// The stops of the shaft whose cabin a place is in: its number, and the stop.
    fn inside(&self, rooms: &[Room], at: Vec3) -> Option<(usize, usize)> {
        let near = |(i, (s, _)): (usize, &(Shaft, Car))| s.stops.iter().position(|s| within(&rooms[s.room], at)).map(|k| (i, k));
        self.shafts.iter().enumerate().find_map(near)
    }
    /// Where a friend stands who rides along with somebody in a cabin.
    pub fn beside(&self, rooms: &Rooms, who: Vec3) -> Option<Vec2> {
        let (i, k) = self.inside(&rooms.0, who)?;
        let middle = cabin(&rooms.0[self.shafts[i].0.stops[k].room]);
        let side = if who.x > middle.x { -0.45 } else { 0.45 };
        Some(Vec2::new(middle.x + side, middle.z))
    }
    /// Before the door in the street of the lift that is nearest to a place upstairs.
    pub fn below(&self, rooms: &Rooms, up: Vec3) -> Option<Vec3> {
        let far = |s: &Shaft| cabin(&rooms.0[s.stops[0].room]).with_y(0.0).distance(up.with_y(0.0));
        let (shaft, _) = self.shafts.iter().min_by(|a, b| far(&a.0).total_cmp(&far(&b.0)))?;
        let room = &rooms.0[shaft.stops[0].room];
        let p = room.at(room.cabin()?, room.depth() - DEEP - 0.9);
        Some(Vec3::new(p.x, room.floor, p.y))
    }
    /// Brings somebody from another storey to the one that `to` stands on. False where no lift does.
    pub fn brings(&mut self, rooms: &Rooms, rider: Entity, from: Vec3, to: Vec3) -> bool {
        let stop = |s: &Shaft, p: Vec3| {
            let here = |r: &Room| (r.floor - p.y).abs() < 1.5 && cabin(r).with_y(0.0).distance(p.with_y(0.0)) < NEAR;
            s.stops.iter().position(|s| here(&rooms.0[s.room]))
        };
        // The next house has a lift, too.
        let far = |s: &Shaft| cabin(&rooms.0[s.stops[0].room]).with_y(0.0).distance(to.with_y(0.0));
        let serves = |(s, _): &&mut (Shaft, Car)| stop(s, from).is_some() && stop(s, to).is_some();
        let nearest = self.shafts.iter_mut().filter(serves).min_by(|a, b| far(&a.0).total_cmp(&far(&b.0)));
        let Some((shaft, car)) = nearest else { return false };
        let (Some(a), Some(b)) = (stop(shaft, from), stop(shaft, to)) else { return false };
        if a == b || car.state != State::Idle || within(&rooms.0[shaft.stops[car.at].room], to) {
            return false;
        }
        // It goes for them first.
        let way = takes(shaft, &rooms.0, car.at, a) + takes(shaft, &rooms.0, a, b);
        (car.at, car.open, car.state) = (b, 0.0, State::Comes { left: way, rider: Some(rider) });
        true
    }
}
fn takes(shaft: &Shaft, rooms: &[Room], from: usize, to: usize) -> f32 {
    let floor = |k: usize| rooms[shaft.stops[k].room].floor;
    if from == to { 0.0 } else { STARTS + (floor(to) - floor(from)).abs() / shaft.speed }
}

pub struct LiftsJoin;
impl Plugin for LiftsJoin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Lifts>()
            .add_systems(Update, tell.in_set(Between::Begin))
            .add_systems(Update, (call, knock).in_set(Phase::Think).run_if(resource_exists::<Town>))
            .add_systems(Update, ride.in_set(Between::Answer).before(super::doors::swing).run_if(resource_exists::<Town>));
    }
}

fn click(sound: &mut MessageWriter<PlaySound>, name: &str) {
    sound.write(PlaySound { name: name.into(), at: None, volume: 0.5, pitch: 1.0 });
}

/// The button outside, and the list of storeys inside.
fn call(
    mut lifts: ResMut<Lifts>,
    rooms: Res<Rooms>,
    (mut menu, mut pressed, mut prompt): (ResMut<Menu>, ResMut<Pressed>, ResMut<Prompt>),
    (held, player): (Res<Held>, Query<(&Body, Has<Seated>, Has<Dead>), With<Player>>),
    mut sound: MessageWriter<PlaySound>,
) {
    let Ok((me, seated, dead)) = player.single() else { return };
    let lifts = &mut *lifts;
    let ours = menu.owner == OWNER;
    let shut = |menu: &mut Menu, pressed: &mut Pressed| {
        *menu = Menu::default();
        pressed.focus = Focus::Game;
        pressed.just.clear();
    };
    let inside = lifts.inside(&rooms.0, me.at).filter(|_| !dead && !seated);
    let Some((i, k)) = inside else {
        if ours {
            return shut(&mut menu, &mut pressed);
        }
        if dead || seated || held.aiming || !menu.owner.is_empty() || pressed.focus != Focus::Game {
            return;
        }
        for (shaft, car) in &mut lifts.shafts {
            let Some(k) = shaft.stops.iter().position(|s| at_door(&rooms.0[s.room], me.at)) else { continue };
            match car.state {
                State::Idle if car.at == k && car.open > 0.0 => {}
                State::Idle => {
                    let line = "E  CALL THE LIFT";
                    prompt.offer(RANK, line);
                    if pressed.takes(Action::Interact, &prompt, line) {
                        click(&mut sound, "click");
                        let left = takes(shaft, &rooms.0, car.at, k);
                        (car.at, car.state) = (k, State::Comes { left, rider: None });
                    }
                }
                _ => prompt.offer(RANK, "The lift is coming"),
            }
            return;
        }
        return;
    };
    let (shaft, car) = &mut lifts.shafts[i];
    if car.state != State::Idle {
        if ours {
            shut(&mut menu, &mut pressed);
        }
        if let State::Rides { to, .. } | State::Shuts { to, .. } | State::Waits { to, .. } = car.state {
            prompt.offer(RANK, format!("{} · {}", if to > k { "Going up" } else { "Going down" }, shaft.stops[to].words));
        }
        return;
    }
    // The roof first, as the buttons are.
    let last = shaft.stops.len() - 1;
    if !ours {
        let line = "E  LIFT";
        if held.aiming || !menu.owner.is_empty() || pressed.focus != Focus::Game {
            return;
        }
        prompt.offer(RANK, line);
        if !pressed.takes(Action::Interact, &prompt, line) {
            return;
        }
        lifts.chosen = if k == last { last } else { 0 };
        pressed.focus = Focus::Menu;
        pressed.just.clear();
    }
    let mut chosen = if ours { menu.chosen.min(last) } else { lifts.chosen };
    let by = usize::from(pressed.now(Action::Down)) + last * usize::from(pressed.now(Action::Up));
    if by > 0 {
        chosen = (chosen + by) % (last + 1);
        click(&mut sound, "menu-move");
    }
    if ours && pressed.now(Action::Back) {
        return shut(&mut menu, &mut pressed);
    }
    if ours && pressed.now(Action::Accept) {
        let to = last - chosen;
        if to == k {
            click(&mut sound, "menu-denied");
        } else {
            click(&mut sound, "menu-choose");
            car.state = State::Waits { to, left: WAITS };
            return shut(&mut menu, &mut pressed);
        }
    }
    let row =
        |s: usize| MenuRow { text: shaft.stops[s].words.into(), right: if s == k { "here".into() } else { String::new() }, greyed: s == k };
    let rows = (0..=last).rev().map(row).collect();
    *menu = Menu { owner: OWNER.into(), title: "Lift".into(), rows, chosen, note: String::new(), beside: false };
}

/// What the police know of the lifts.
fn tell(lifts: Res<Lifts>, rooms: Res<Rooms>, mut to: ResMut<police::Lifts>) {
    if to.0.len() != lifts.shafts.len() {
        let stop = |s: &lifts::Stop| {
            let room = &rooms.0[s.room];
            let on = |p: Vec2| Vec3::new(p.x, room.floor, p.y);
            let front = room.doors.first().filter(|_| room.kind != Kind::Roof && !room.upstairs());
            police::Stop {
                cabin: cabin(room),
                before: on(room.at(room.cabin().unwrap_or(0.0), room.depth() - DEEP - 0.9)),
                street: front.map(|d| on(room.at((d[0] + d[1]) / 2.0, -1.3))),
                hall: (room.low, room.high),
            }
        };
        to.0 = lifts.shafts.iter().map(|(s, _)| police::Lift { stops: s.stops.iter().map(stop).collect(), ..default() }).collect();
    }
    let open = |(shaft, car): &(Shaft, Car)| Some(car.at).filter(|k| lifts.opens(shaft.stops[*k].room));
    if to.0.iter().zip(&lifts.shafts).any(|(t, l)| t.open != open(l) || t.at != l.1.at) {
        to.0.iter_mut().zip(&lifts.shafts).for_each(|(t, l)| (t.open, t.at) = (open(l), l.1.at));
    }
}

/// Somebody who wants to ride, and where they stand.
#[derive(Clone, Copy, Debug)]
struct Rider {
    at: Vec3,
    from: usize,
    to: usize,
}
impl Car {
    /// What an idle lift does for a crew: comes when it is called, waits until all who stand there are in, and goes. Whoever is in it
    /// already comes along to the storey it is called to.
    fn serve(&mut self, shaft: &Shaft, rooms: &[Room], riders: &[Rider], me: Vec3, dt: f32) {
        let room = |k: usize| &rooms[shaft.stops[k].room];
        let boards = |r: &&Rider| r.from == self.at && (within(room(self.at), r.at) || cabin(room(self.at)).distance(r.at) < 4.0);
        let here: Vec<&Rider> = riders.iter().filter(boards).collect();
        if let Some(first) = here.iter().find(|r| within(room(self.at), r.at)) {
            self.held += dt;
            let to = first.to;
            self.open = self.open.max(1.0);
            if self.held > BOARDS || here.iter().all(|r| within(room(self.at), r.at)) {
                (self.state, self.held) = (State::Shuts { to, left: 9.0 }, 0.0);
            }
            return;
        }
        let calls = |r: &&Rider| at_door(room(r.from), r.at);
        let Some(caller) = riders.iter().filter(calls).min_by_key(|r| r.from != self.at) else {
            (self.called, self.held) = (0.0, 0.0);
            return;
        };
        let k = caller.from;
        if k == self.at {
            // One after the other steps in, but not for ever.
            self.held += dt;
            if self.open <= 0.0 || self.held < BOARDS {
                self.open = self.open.max(1.5);
            }
            return;
        }
        self.held = 0.0;
        self.called += dt;
        let mine = within(room(self.at), me);
        let kept = mine || (0..shaft.stops.len()).any(|s| at_door(room(s), me));
        if self.called > KEEPS || !kept && self.open <= 0.0 {
            self.called = 0.0;
            if mine {
                self.state = State::Shuts { to: k, left: 9.0 };
            } else {
                let left = takes(shaft, rooms, self.at, k);
                (self.at, self.open, self.state) = (k, 0.0, State::Comes { left, rider: None });
            }
        }
    }
}

type Folk<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static mut Body, &'static mut Walker, Has<Player>, Option<&'static police::Rides>),
    (With<Person>, Without<Seated>),
>;

fn ride(
    mut lifts: ResMut<Lifts>,
    (rooms, doors, partner, clock): (Res<Rooms>, Res<Doors>, Res<Partner>, Res<Clock>),
    mut folk: Folk,
    mut commands: Commands,
    mut hum: Local<Option<Entity>>,
    (mut sound, mut teleport): (MessageWriter<PlaySound>, MessageWriter<Teleport>),
) {
    let Some(me) = folk.iter().find(|f| f.3).map(|f| f.1.at) else { return };
    let friend = partner.follows().and_then(|f| folk.get(f).ok()).map(|f| f.1.at);
    let riders = |i: usize| -> Vec<Rider> {
        let of = folk.iter().filter_map(|f| f.4.filter(|r| r.lift == i).map(|r| Rider { at: f.1.at, from: r.from, to: r.to }));
        of.collect()
    };
    let crews: Vec<Vec<Rider>> = (0..lifts.shafts.len()).map(riders).collect();
    let mut hums = None;
    for (i, ((shaft, car), crew)) in lifts.bypass_change_detection().shafts.iter_mut().zip(crews).enumerate() {
        let was = std::mem::discriminant(&car.state);
        let street = cabin(&rooms.0[shaft.stops[0].room]);
        let crewed = !crew.is_empty() || matches!(car.state, State::Shuts { .. } | State::Rides { .. });
        if !crewed && street.with_y(0.0).distance(me.with_y(0.0)) > NEAR {
            *car = Car::default();
            continue;
        }
        // Whoever begins the game in a cabin is not shut in.
        if car.state == State::Idle
            && let Some(k) = shaft.stops.iter().position(|s| within(&rooms.0[s.room], me))
        {
            (car.at, car.open) = (k, OPEN.min(car.open.max(1.5)));
        }
        car.open = (car.open - clock.dt).max(0.0);
        if car.state == State::Idle {
            let inside = |k: &usize| folk.iter().any(|f| within(&rooms.0[shaft.stops[*k].room], f.1.at));
            if car.open <= 0.0
                && let Some(k) = (0..shaft.stops.len()).find(inside)
            {
                // Nobody stays shut in.
                (car.at, car.open) = (k, OPEN);
            }
            car.serve(shaft, &rooms.0, &crew, me, clock.dt);
        }
        let room = &rooms.0[shaft.stops[car.at].room];
        let mut arrives = false;
        match &mut car.state {
            State::Idle => {}
            State::Comes { left, rider } => {
                *left -= clock.dt;
                if *left <= 0.0 {
                    if let Some(who) = rider.filter(|r| folk.contains(*r)) {
                        let yaw = if room.out > 0.0 { 0.0 } else { std::f32::consts::PI };
                        teleport.write(Teleport { who, at: cabin(room), yaw });
                    }
                    arrives = true;
                }
            }
            State::Waits { to, left } => {
                car.open = 1.0;
                *left -= clock.dt;
                let comes = friend.is_some_and(|f| !within(room, f) && (f.y - me.y).abs() < 2.0 && f.distance(me) < 14.0);
                if !comes || *left <= 0.0 {
                    car.state = State::Shuts { to: *to, left: 9.0 };
                }
            }
            State::Shuts { to, left } => {
                *left -= clock.dt;
                if doors.shut(shaft.stops[car.at].room) {
                    let whole = takes(shaft, &rooms.0, car.at, *to);
                    car.state = State::Rides { to: *to, left: whole, half: whole / 2.0 };
                } else if *left <= 0.0 {
                    // Somebody stands in the door.
                    (car.state, car.open) = (State::Idle, OPEN);
                }
            }
            State::Rides { to, left, half } => {
                *left -= clock.dt;
                hums = Some(cabin(room) + Vec3::Y * 2.2);
                if *left <= *half && car.at != *to {
                    let off = cabin(&rooms.0[shaft.stops[*to].room]) - cabin(room);
                    for (_, mut body, mut walker, ..) in &mut folk {
                        if within(room, body.at) {
                            body.at += off;
                            walker.position += off;
                        }
                    }
                    car.at = *to;
                }
                arrives = *left <= 0.0;
            }
        }
        if !crew.is_empty() && was != std::mem::discriminant(&car.state) {
            info!("lift {i} at {} with a crew of {}: {:?}", car.at, crew.len(), car.state);
        }
        if arrives {
            (car.state, car.open) = (State::Idle, OPEN);
            let at = cabin(&rooms.0[shaft.stops[car.at].room]) + Vec3::Y * 2.2;
            sound.write(PlaySound { name: "lift_bell".into(), at: Some(at), volume: 0.6, pitch: 1.0 });
        }
    }
    match (hums, *hum) {
        (Some(at), None) => {
            let sings = Hum { sound: "lift", volume: 0.7, pitch: 1.0 };
            *hum = Some(commands.spawn((Transform::from_translation(at), sings)).id());
        }
        (Some(at), Some(e)) => _ = commands.entity(e).try_insert(Transform::from_translation(at)),
        (None, Some(e)) => {
            commands.entity(e).try_despawn();
            *hum = None;
        }
        _ => {}
    }
}

// ---- the neighbours -----------------------------------------------------------------------------------------------------

const DAY: [&str; 6] = [
    "Not today, thank you.",
    "The post is downstairs.",
    "If it's about the noise, it was the other one.",
    "I gave at the pelican fund.",
    "Wrong door. They all are, before noon.",
    "Is the lift working? Good. Goodbye.",
];
const NIGHT: [&str; 3] = ["Do you know what time it is?", "I'm asleep. Ask anybody.", "Go home! This is a decent house!"];
/// Seconds until somebody goes to a door again.
const AGAIN: f64 = 6.0;

/// At the doors of the other flats: one knocks, and somebody says something, or nobody is there.
fn knock(
    rooms: Res<Rooms>,
    (clock, holdings, menu, held): (Res<Clock>, Res<Holdings>, Res<Menu>, Res<Held>),
    (mut pressed, mut prompt): (ResMut<Pressed>, ResMut<Prompt>),
    player: Query<&Body, (With<Player>, Without<Seated>, Without<Dead>)>,
    (mut sound, mut say): (MessageWriter<PlaySound>, MessageWriter<Say>),
    mut last: Local<f64>,
    mut answers: Local<Option<(f64, &'static str)>>,
) {
    if let Some((at, text)) = answers.filter(|a| clock.seconds > a.0) {
        let _ = at;
        *answers = None;
        say.write(Say { who: "Behind the door".into(), text: text.into(), seconds: 2.8, kind: Spoken::Street });
    }
    let Ok(me) = player.single() else { return };
    let landing = |r: &&Room| r.kind == Kind::Landing && (r.floor - me.at.y).abs() < 1.0 && r.holds(Vec2::new(me.at.x, me.at.z));
    let Some(room) = rooms.0.iter().find(landing) else { return };
    if held.aiming || !menu.owner.is_empty() || pressed.focus != Focus::Game {
        return;
    }
    let p = room.from(Vec2::new(me.at.x, me.at.z));
    let door = |d: &lifts::Neighbour| Vec2::new(d.across, d.deep).distance(p) < 1.25;
    let Some(d) = lifts::neighbours(room).into_iter().find(door) else { return };
    if d.real {
        // Another's, unless it is one of the flats for sale: see `burgle`.
        let sale = house::FOR_SALE.iter().filter_map(|id| house::find(id)).find(|h| room.distance(h.front) <= 0.5);
        let Some(home) = sale else { return };
        if !holdings.0.homes.contains(home.id) {
            prompt.offer(RANK, format!("FLAT {} · For sale · ask at the door in the street", d.number));
        }
        return;
    }
    if clock.seconds - *last < AGAIN {
        return;
    }
    let line = format!("E  KNOCK · {}", d.number);
    prompt.offer(RANK, line.as_str());
    if pressed.takes(Action::Interact, &prompt, &line) {
        *last = clock.seconds;
        sound.write(PlaySound { name: "knock".into(), at: Some(me.at + Vec3::Y * 1.4), volume: 0.9, pitch: 1.0 });
        // The same people live there every day, and are not always in.
        let seed = (room.low.x * 7.0 + room.low.y * 3.0 + d.across * 11.0).abs() as usize;
        let now = clock.day as usize * 3 + (clock.hour / 4.0) as usize;
        let night = !(8.0..22.0).contains(&clock.hour);
        let text = match (seed + now) % 4 {
            0 => return,
            _ if night => NIGHT[(seed + now) % NIGHT.len()],
            _ => DAY[(seed + now / 2) % DAY.len()],
        };
        *answers = Some((clock.seconds + 1.6, text));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lifts() -> (Lifts, Rooms) {
        let mut world = World::new();
        let lifts = Lifts::from_world(&mut world);
        (lifts, world.remove_resource::<Rooms>().unwrap())
    }

    /// Every cabin knows its shaft, nobody is in one who stands before it, and a friend has a place in it.
    #[test]
    fn one_is_in_a_cabin_or_before_its_door() {
        let (lifts, rooms) = lifts();
        for (i, (shaft, _)) in lifts.shafts.iter().enumerate() {
            for (k, stop) in shaft.stops.iter().enumerate() {
                let room = &rooms.0[stop.room];
                let middle = cabin(room);
                assert_eq!(lifts.inside(&rooms.0, middle), Some((i, k)), "{} {}", room.name, middle);
                let beside = lifts.beside(&rooms, middle).unwrap();
                assert!(within(room, Vec3::new(beside.x, room.floor, beside.y)));
                let p = room.at(room.cabin().unwrap(), room.depth() - DEEP - 0.8);
                let before = Vec3::new(p.x, room.floor, p.y);
                assert!(at_door(room, before) && !within(room, before) && lifts.inside(&rooms.0, before).is_none());
            }
        }
    }

    /// A crew in the street calls it, gets in, and is taken to the roof. Whoever stands in it is not robbed of it at once, but comes
    /// along when it is called.
    #[test]
    fn a_crew_calls_it_and_rides() {
        let (mut lifts, rooms) = lifts();
        let (shaft, car) = &mut lifts.shafts[0];
        let far = Vec3::new(500.0, 0.0, 500.0);
        let place = |k: usize, deep: f32| {
            let room = &rooms.0[shaft.stops[k].room];
            let p = room.at(room.cabin().unwrap(), room.depth() - DEEP + deep);
            Vec3::new(p.x, room.floor, p.y)
        };
        let rider = |deep: f32| Rider { at: place(0, deep), from: 0, to: 2 };
        car.at = 2;
        car.serve(shaft, &rooms.0, &[rider(-0.9)], far, 0.1);
        assert!(car.at == 0 && matches!(car.state, State::Comes { rider: None, .. }), "{car:?}");
        (car.state, car.open) = (State::Idle, OPEN);
        car.serve(shaft, &rooms.0, &[rider(0.9), rider(-0.9)], far, 0.1);
        assert_eq!(car.state, State::Idle, "it waits for the second");
        car.serve(shaft, &rooms.0, &[rider(0.9), rider(0.7)], far, 0.1);
        assert!(matches!(car.state, State::Shuts { to: 2, .. }), "{car:?}");
        // The player holds it on the roof.
        *car = Car { at: 2, open: 1.5, ..Car::default() };
        car.serve(shaft, &rooms.0, &[rider(-0.9)], place(2, 0.9), 0.1);
        assert_eq!(car.state, State::Idle);
        car.serve(shaft, &rooms.0, &[rider(-0.9)], place(2, 0.9), KEEPS);
        assert!(matches!(car.state, State::Shuts { to: 0, .. }), "{car:?}");
    }

    /// Who is left in the street comes up after a while; nobody is brought where no lift goes, or into the cabin one is in.
    #[test]
    fn a_friend_is_brought_by_the_lift() {
        let (mut lifts, rooms) = lifts();
        let stops: Vec<Vec3> = lifts.shafts[3].0.stops.iter().map(|s| cabin(&rooms.0[s.room])).collect();
        let out = Vec3::new(6.0, 0.0, 2.0);
        let who = Entity::from_bits(7);
        assert!(!lifts.brings(&rooms, who, stops[0] + out, stops[0] + out * 0.5), "the same storey");
        assert!(!lifts.brings(&rooms, who, stops[0], Vec3::new(0.0, 50.0, 0.0)));
        assert!(lifts.brings(&rooms, who, stops[0] + out, stops[2] + out));
        let car = lifts.shafts[3].1;
        assert!(car.at == 2 && matches!(car.state, State::Comes { left, rider: Some(r) } if r == who && left > 5.0), "{car:?}");
        assert!(!lifts.brings(&rooms, who, stops[0] + out, stops[2] + out), "it is on its way");
    }
}
