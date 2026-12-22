//! Joins the horses to the game. In `Phase::Think` who is there, minds, the keeper, prompts and games; in `Phase::Move` (the set
//! [`Horses::Moves`]) who gets on and off, horses and riders; in `Phase::React` frights, saves and gauges; in `Phase::Show` the
//! drawing.
//!
//! A horse is a contract `Vehicle` with [`Mount`] instead of core's car. Horses exist only within [`NEAR`] of the player, at most
//! [`HORSES`] of the stable's own.

use crate::{
    Luck, ahead,
    batch::{Looks, Shapes},
    breed::{Build, RESIDENTS},
    course::Event,
    flat, left, lift,
    mind::{Guide, Mind, Task, night},
    places::{GATE, HORSES, KEEPER, PADDOCK, RAIL, TRAIL, on_trail, pasture, stall, trail_length, way_out},
    ride::{Doing, Gait, Horse, Reins},
    stable::{Book, Page},
    wants::*,
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_city::collide::{Kind, Obb, World as Solids};
use oc_contract::*;

mod draw;
mod games;
mod moves;
mod office;
#[cfg(test)]
mod tests;

/// Owner of the stable's horses and of the people who work and ride there.
pub const OWNER: &str = "horses";
/// The crowd: whoever is released to it walks on.
const CROWD: &str = "people";
/// Horses come this near and go this far from the player.
const NEAR: f32 = 230.0;
const FAR: f32 = 280.0;
/// The first of the three horses with a rider of their own.
const RIDERS: usize = 7;
/// Those riders are out between these hours.
const OUT: [f32; 2] = [8.0, 19.0];
/// From this much rain on everybody is under a roof.
const WET: f32 = 0.35;

#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Horses {
    /// In `Phase::Move`: horses and riders are where they belong after it.
    Moves,
}

pub struct HorsesPlugin;
impl Plugin for HorsesPlugin {
    fn build(&self, app: &mut App) {
        let there = resource_exists::<Town>;
        app.add_message::<Thrown>()
            .add_message::<Jolt>()
            .add_message::<Whistled>()
            .init_resource::<Bulk>()
            .init_resource::<Gauge>()
            .init_resource::<Stable>()
            .init_resource::<Drawer>()
            .configure_sets(Update, Horses::Moves.in_set(Phase::Move))
            .add_systems(
                Update,
                (keep, crew, office::office, office::hands, games::games, minds).chain().in_set(Phase::Think).run_if(there),
            )
            .add_systems(
                Update,
                (
                    moves::answer_teleport,
                    moves::answer_get_in,
                    moves::answer_get_out,
                    moves::tidy_seats,
                    moves::move_horses,
                    moves::meet_cars,
                    moves::meet_people,
                    moves::seat_riders,
                    moves::bulk,
                )
                    .chain()
                    .in_set(Horses::Moves)
                    .run_if(there),
            )
            .add_systems(Update, (frights, (save, restore).chain(), gauge, blips).in_set(Phase::React))
            .add_systems(Update, remember.in_set(Phase::Show));
        if app.world().contains_resource::<Assets<Mesh>>() {
            app.add_plugins(draw::DrawPlugin);
        }
    }
}

/// On every horse: how it moves and what it thinks. `Body` and `Vehicle` are copies for the others.
#[derive(Component, Clone, Debug)]
pub struct Mount {
    pub horse: Horse,
    pub looks: Looks,
    pub mind: Mind,
    pub name: &'static str,
    /// Its box in the stable, for those that live there.
    slot: Option<usize>,
    /// What it asks of itself when nobody rides it.
    reins: Reins,
    /// Keys that went down since the last step.
    jump: bool,
    rear: bool,
    /// The keys that were down in the last frame: jump, rear.
    held: [bool; 2],
    /// Stands among the city's solids, and may step only a moment after it was taken out of them.
    solid: bool,
    wait: f32,
    /// Somebody wants to get off as soon as it goes slowly; for so long.
    leaving: Option<(Entity, f32)>,
    /// Comes to the player as soon as it is out in the yard.
    called: bool,
    /// Its number in the race.
    rival: Option<usize>,
    /// Seconds since anybody sat on it, and since the last start it got.
    empty: f32,
    startled: f32,
    /// Whoever sits on it flies off at the next step, with this velocity.
    throws: Option<Vec3>,
}

impl Mount {
    pub fn new(looks: Looks, name: &'static str, at: Vec3, yaw: f32) -> Mount {
        let seed = at.x.to_bits() as u64 ^ (looks.cloth as u64) << 20;
        Mount {
            horse: Horse::new(looks.build, at, yaw),
            looks,
            mind: Mind::new(seed, Task::Waits),
            name,
            slot: None,
            reins: Reins::default(),
            jump: false,
            rear: false,
            held: [false; 2],
            solid: false,
            wait: 0.0,
            leaving: None,
            called: false,
            rival: None,
            empty: 0.0,
            startled: 0.0,
            throws: None,
        }
    }

    /// Something struck it down, and whoever sits on it does not stay there.
    fn struck(&mut self, ridden: bool, seconds: f32, push: Vec2) {
        if ridden && !matches!(self.horse.doing, Doing::Down(_)) {
            self.throws = Some(self.horse.velocity() * 0.6 + lift(push * 0.7, 3.0));
        }
        self.horse.fell(seconds, push);
    }

    fn bundle(self, keeper: Keeper, owner: &'static str) -> impl Bundle + use<> {
        let kind = self.horse.kind();
        (
            Vehicle { model: kind.model.into(), paint: self.looks.cloth, keeper, shape: 1.0, ..default() },
            Body { at: self.horse.at, yaw: self.horse.yaw, velocity: Vec3::ZERO, half: Vec3::from_array(kind.half) },
            Owner(owner),
            Pedals::default(),
            Motion::Guided,
            OffRoad::Horse,
            self,
        )
    }

    /// One in its box snorts and stays there.
    fn scare(&mut self, ridden: bool, amount: f32, from: Vec2) {
        self.horse.scare(amount, from);
        if !ridden && matches!(self.mind.task, Task::Home(..) | Task::Leads(..)) {
            self.horse.fright = self.horse.fright.min(0.48);
        }
    }
}

/// A new horse, ready to be spawned. `keeper` says whose it is: taking one from a `Civilian` is theft.
pub fn horse(looks: Looks, name: &'static str, at: Vec3, yaw: f32, keeper: Keeper, owner: &'static str) -> impl Bundle + use<> {
    Mount::new(looks, name, at, yaw).bundle(keeper, owner)
}

/// The shapes of the horses, for the drawing and for the riders' hands.
#[derive(Resource, Default)]
struct Drawer(Shapes);

/// What the stable knows from frame to frame.
#[derive(Resource)]
pub struct Stable {
    pub book: Book,
    pub event: Event,
    slots: [Option<Entity>; HORSES],
    /// Those who ride the last three horses.
    riders: [Option<Entity>; HORSES - RIDERS],
    keeper: Option<Entity>,
    /// Time not yet stepped.
    owed: f32,
    /// Until it looks again who is to be there, and until the next horse goes in or out.
    wait: f32,
    door: f32,
    /// The race that is over, whose riders still go round.
    over: Option<crate::course::Race>,
    /// How long the player has been out of the saddle in an event, and how long they sit.
    afoot: f32,
    seated: f32,
    /// Seconds until each rail of the course lies on its cups again.
    rails: [f32; crate::places::FENCES.len()],
    page: Option<Page>,
    chosen: usize,
    /// Until the keeper gets up again.
    cower: f32,
    /// Flies at the next step: core has to see them out of the saddle first.
    thrown: Vec<Thrown>,
    /// Whoever fell is not run over by the same horses at once.
    knocks: Vec<(Entity, f64)>,
    whistled: f64,
    objected: f64,
    /// After a load, for a moment: the player and the clock are still on their way, and the player's horse has to be there with
    /// them.
    fresh: Option<f32>,
    /// The prompt that won in the last frame. A key means only what stands there.
    shown: String,
    /// F's line beside it, where that one is for the use key.
    beside: String,
    /// How long the event is on.
    lasted: f32,
    /// The horse of their own that the player rode just now, and whether they know of the whistle.
    rode: Option<usize>,
    told: bool,
}
/// How long everything is on its way after a load.
const FRESH: f32 = 4.0;
impl Default for Stable {
    fn default() -> Stable {
        Stable {
            book: Book::default(),
            event: Event::None,
            slots: [None; HORSES],
            riders: [None; HORSES - RIDERS],
            keeper: None,
            owed: 0.0,
            wait: 0.0,
            door: 0.0,
            over: None,
            afoot: 0.0,
            seated: 0.0,
            rails: [0.0; crate::places::FENCES.len()],
            page: None,
            chosen: 0,
            cower: 0.0,
            thrown: Vec::new(),
            knocks: Vec::new(),
            whistled: -100.0,
            objected: -100.0,
            fresh: None,
            shown: String::new(),
            beside: String::new(),
            lasted: 0.0,
            rode: None,
            told: false,
        }
    }
}

#[derive(SystemParam)]
struct Out<'w> {
    notice: MessageWriter<'w, Notice>,
    say: MessageWriter<'w, Say>,
    sound: MessageWriter<'w, PlaySound>,
    pay: MessageWriter<'w, Pay>,
}
impl Out<'_> {
    fn tell(&mut self, text: impl Into<String>, answer: bool) {
        self.notice.write(Notice { text: text.into(), big: false, answer });
    }
    fn big(&mut self, text: impl Into<String>) {
        self.notice.write(Notice { text: text.into(), big: true, answer: true });
    }
    fn say(&mut self, who: &str, text: &str) {
        self.say.write(Say { who: who.into(), text: text.into(), seconds: 3.4, kind: Spoken::Street });
    }
    fn sound(&mut self, name: &str, at: Option<Vec3>, volume: f32, pitch: f32) {
        self.sound.write(PlaySound { name: name.into(), at, volume, pitch });
    }
    fn click(&mut self, name: &str) {
        self.sound(name, None, 0.6, 1.0);
    }
}

fn looks(slot: usize) -> Looks {
    let r = &RESIDENTS[slot];
    Looks { build: r.build, coat: r.coat, cloth: r.cloth }
}
/// Hours since the first midnight.
fn hours(clock: &Clock) -> f64 {
    clock.day as f64 * 24.0 + clock.hour as f64
}
/// Whether the player could see something appear there.
fn seen(view: &View, at: Vec3) -> bool {
    let to = at + Vec3::Y - view.eye;
    let far = to.length();
    far < 12.0 || far < 190.0 && to.dot(view.forward) > 0.5 * far
}

impl Stable {
    /// Whose a horse is, for whoever takes it.
    fn keeper_of(&self, slot: usize) -> Keeper {
        match () {
            _ if self.book.own.is_some_and(|o| o.slot == slot) => Keeper::Player,
            _ if self.book.may(slot) => Keeper::Nobody,
            _ => Keeper::Civilian,
        }
    }
    /// Where a horse of the stable is when nobody has moved it, and what it does there.
    fn place(&self, slot: usize, outside: bool, seconds: f64) -> (Vec3, f32, Task) {
        if slot >= RIDERS && outside {
            // As if they had ridden on all the while.
            let along = (seconds * 2.0) as f32 % trail_length() + (slot - RIDERS) as f32 * trail_length() / 3.0;
            let (at, yaw, _) = on_trail(along);
            return (lift(at, 0.0), yaw, Task::Waits);
        }
        if let Some((at, yaw)) = self.book.own.filter(|o| o.slot == slot).and_then(|o| o.out) {
            return (at, yaw, Task::Waits);
        }
        if outside && RESIDENTS[slot].grazes {
            let (at, yaw) = pasture(slot);
            return (at, yaw, Task::Grazes(at));
        }
        let (at, yaw) = stall(slot);
        (at, yaw, Task::Home(at, yaw))
    }

    fn spawn(&mut self, slot: usize, (at, yaw, task): (Vec3, f32, Task), commands: &mut Commands) -> Entity {
        let mut mount = Mount { slot: Some(slot), ..Mount::new(looks(slot), self.book.name(slot), at, yaw) };
        mount.mind.set(task);
        let e = commands.spawn(mount.bundle(self.keeper_of(slot), OWNER)).id();
        self.slots[slot] = Some(e);
        e
    }

    /// Somebody new for one of the last three horses, instead of whoever was to ride it.
    fn man(&mut self, slot: usize, at: Vec3, yaw: f32, commands: &mut Commands, make: &mut MessageWriter<MakePerson>) {
        self.unman(slot, commands);
        self.riders[slot - RIDERS] = Some(rider(slot, at, yaw, commands, make));
    }
    /// Takes away whoever is to ride a horse that is no longer there.
    fn unman(&mut self, slot: usize, commands: &mut Commands) {
        if let Some(who) = slot.checked_sub(RIDERS).and_then(|i| self.riders[i].take()) {
            commands.entity(who).try_despawn();
        }
    }

    /// Ends a race, a course or a ride. The rivals trot on until nobody looks.
    fn stop(&mut self) {
        if let Event::Race(mut race) = std::mem::take(&mut self.event) {
            race.stage = crate::course::Stage::Runs(race.seconds());
            race.field.iter_mut().for_each(|r| r.done = r.done.or(Some(999.0)));
            self.over = Some(race);
        }
        (self.afoot, self.lasted) = (0.0, 0.0);
    }
    /// The same before its time: what has not begun costs nothing.
    fn call_off(&mut self, out: &mut Out) {
        if let Some((entry, what)) = self.event.owes() {
            out.pay.write(Pay { amount: entry, why: format!("{what} CALLED OFF") });
            out.tell(format!("IT HAD NOT BEGUN. YOU GET YOUR ${entry} BACK."), false);
        }
        self.stop();
    }
}

/// From the paddock or a box to the yard.
fn to_yard(slot: usize, at: Vec3) -> Vec<Vec2> {
    let way = way_out(slot, true);
    let inside = |(low, high): (Vec2, Vec2)| flat(at).cmpgt(low).all() && flat(at).cmplt(high).all();
    if inside(PADDOCK) {
        let gate = way_out(slot, false);
        vec![gate[3], gate[2], way[2], way[3]]
    } else {
        way[1..].to_vec()
    }
}
fn at_home(at: Vec3) -> bool {
    let p = flat(at);
    let within = |(low, high): (Vec2, Vec2), by: f32| p.cmpgt(low - by).all() && p.cmplt(high + by).all();
    within(crate::places::BARN, 0.0) || within(PADDOCK, 0.0)
}

type Mounts<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static mut Mount, &'static mut Vehicle, &'static mut Pedals, &'static mut Body, &'static Owner),
    Without<Person>,
>;
type Me<'w, 's> =
    Query<'w, 's, (Entity, &'static Body, Option<&'static Seated>, &'static Act), (With<Player>, Without<Dead>, Without<Mount>)>;

/// Who is to be there. It looks twice a second.
fn keep(
    mut commands: Commands,
    (clock, weather, view): (Res<Clock>, Option<Res<Weather>>, Res<View>),
    mut stable: ResMut<Stable>,
    player: Query<(Entity, &Body), (With<Player>, Without<Mount>)>,
    people: Query<(&Body, Option<&Owner>, Has<Dead>), (With<Person>, Without<Mount>)>,
    mut mounts: Mounts,
    (mut make, mut release, mut get_out): (MessageWriter<MakePerson>, MessageWriter<Release>, MessageWriter<GetOut>),
    mut out: Out,
) {
    stable.wait -= clock.dt;
    stable.fresh = stable.fresh.map(|f| f - clock.dt);
    stable.door -= clock.dt;
    stable.cower -= clock.dt;
    if stable.wait > 0.0 {
        return;
    }
    stable.wait = 0.5;
    let Some((hero, me)) = player.iter().next().map(|(e, b)| (e, b.at)) else { return };
    let rain = weather.map_or(0.0, |w| w.rain);
    let outside = !night(clock.hour) && rain < WET;
    let rides = (OUT[0]..OUT[1]).contains(&clock.hour) && rain < WET;
    let racing = matches!(stable.event, Event::Race(_));

    if stable.fresh.is_some_and(|f| f <= 0.0) {
        stable.fresh = None;
        if let Some(rent) = stable.book.rent.filter(|r| hours(&clock) <= r.until) {
            out.tell(format!("{} WAITS AT THE LOOSE REIN, OR COMES WHEN YOU WHISTLE", stable.book.name(rent.slot)), false);
        }
    }
    // Right after a load the clock may still show another day.
    let fresh = stable.fresh.is_some();
    if let Some(rent) = stable.book.rent
        && !fresh
        && hours(&clock) > rent.until
        && stable.slots[rent.slot].is_none_or(|e| mounts.get(e).is_ok_and(|m| m.2.seats[0] != Some(hero)))
    {
        let name = stable.book.name(rent.slot);
        stable.book.rent = None;
        out.tell(format!("YOUR DAY WITH {name} IS OVER. IT WAS MUTUAL."), false);
        if let Some(mut m) = stable.slots[rent.slot].and_then(|e| mounts.get_mut(e).ok()) {
            m.2.keeper = Keeper::Civilian;
        }
        office::send_home(&stable, rent.slot, &mut mounts);
    }

    // ---- those that are there
    for (slot, resident) in RESIDENTS.iter().enumerate() {
        let Some(e) = stable.slots[slot] else { continue };
        let Ok((_, mut m, vehicle, _, _, owner)) = mounts.get_mut(e) else {
            stable.slots[slot] = None;
            stable.unman(slot, &mut commands);
            continue;
        };
        if owner.0 != OWNER {
            // A mission or the police have it now, and it is theirs to clear away. Its rider walks on.
            m.slot = None;
            stable.slots[slot] = None;
            if let Some(who) = slot.checked_sub(RIDERS).and_then(|i| stable.riders[i].take()) {
                if vehicle.seats[0] == Some(who) {
                    get_out.write(GetOut { who, dive: false });
                }
                release.write(Release { entity: who, to: CROWD });
            }
            continue;
        }
        let (at, rider) = (m.horse.at, vehicle.seats[0]);
        let away = at.distance(me);
        m.empty = if rider.is_some() { 0.0 } else { m.empty + 0.5 };
        let own = stable.book.own.is_some_and(|o| o.slot == slot);
        if own {
            let out = !at_home(at) && !matches!(m.mind.task, Task::Leads(_, true));
            if let Some(o) = &mut stable.book.own {
                o.out = out.then_some((at, m.horse.yaw));
            }
        }
        // A rider's horse goes home when it is late, or without its rider; best when nobody looks.
        let lone = slot >= RIDERS && m.rival.is_none() && rider != Some(hero);
        let late = lone && (rider.is_some() && !rides || rider.is_none() && m.empty > 25.0 && !at_home(at));
        if rider != Some(hero) && (!racing || slot < RIDERS) && (away > FAR || late && !seen(&view, at)) {
            commands.entity(e).try_despawn();
            if let Some(who) = rider {
                commands.entity(who).try_despawn();
            }
            stable.slots[slot] = None;
            stable.unman(slot, &mut commands);
            continue;
        }
        if rider.is_some() || slot >= RIDERS || m.horse.wild() {
            continue;
        }
        // In and out by the clock and the weather, one after the other.
        let grazes = resident.grazes && outside;
        match m.mind.task {
            Task::Home(..) if grazes && stable.door <= 0.0 => {
                m.mind.send(way_out(slot, false)[1..].to_vec(), 0.0, false);
                stable.door = 7.0;
            }
            Task::Grazes(_) if !grazes && stable.door <= 0.0 => {
                let mut way = way_out(slot, false).to_vec();
                way.reverse();
                m.mind.send(way, stall(slot).1, true);
                stable.door = 7.0;
            }
            Task::Waits if at_home(at) && !m.called => {
                let (p, high) = (flat(at), PADDOCK.1);
                if grazes && p.x < high.x {
                    m.mind.set(Task::Grazes(pasture(slot).0));
                } else if !grazes {
                    // Put into the paddock in the rain, or left in the aisle.
                    let way = way_out(slot, false);
                    let from = if p.x < high.x { vec![way[3], way[2], way[1], way[0]] } else { vec![way[1], way[0]] };
                    m.mind.send(from, stall(slot).1, true);
                }
            }
            Task::Leads(yaw, home) if m.mind.stuck > 14.0 => {
                // It stands in its own way.
                let end = m.mind.way.last().copied().unwrap_or(flat(at));
                if !seen(&view, at) || m.mind.stuck > 24.0 {
                    m.horse = Horse::new(m.looks.build, lift(end, 0.0), yaw);
                    m.mind.set(if home { Task::Home(lift(end, 0.0), yaw) } else { Task::Waits });
                }
            }
            _ => {}
        }
    }

    // ---- those that come
    for slot in 0..HORSES {
        if stable.slots[slot].is_some() {
            continue;
        }
        let place = stable.place(slot, if slot >= RIDERS { rides } else { outside }, clock.seconds);
        // In a box nobody sees it come unless they stand before it.
        // After a load it was there all the while, beside whoever saved.
        let own = fresh && stable.book.own.is_some_and(|o| o.slot == slot && o.out.is_some());
        let hides = own || !seen(&view, place.0) || matches!(place.2, Task::Home(..)) && place.0.distance(me) > 25.0;
        let away = place.0.distance(me);
        if away > NEAR || away < 100.0 && !hides {
            continue;
        }
        let e = stable.spawn(slot, place, &mut commands);
        if slot >= RIDERS && rides {
            stable.man(slot, place.0, place.1, &mut commands, &mut make);
            commands.entity(e).try_insert(trail_guide(flat(place.0)));
        }
    }

    // ---- the keeper
    let away = KEEPER.0.distance(me);
    match stable.keeper {
        None if away < NEAR => {
            let who = commands.spawn_empty().id();
            let person = MakePerson { entity: who, owner: OWNER, role: Role::Shopkeeper, seed: 0x0a75, at: KEEPER.0, yaw: KEEPER.1 };
            make.write(person);
            stable.keeper = Some(who);
        }
        Some(who) if away > FAR => {
            if people.get(who).is_ok_and(|p| p.1.is_none_or(|o| o.0 == OWNER)) {
                commands.entity(who).try_despawn();
            }
            stable.keeper = None;
        }
        _ => {}
    }
}

/// Somebody for one of the last three horses. [`crew`] puts them into the saddle.
fn rider(slot: usize, at: Vec3, yaw: f32, commands: &mut Commands, make: &mut MessageWriter<MakePerson>) -> Entity {
    let who = commands.spawn_empty().id();
    let seed = 0x71de + 31 * slot as u32;
    make.write(MakePerson { entity: who, owner: OWNER, role: Role::Civilian, seed, at, yaw });
    who
}

/// Round the trail from a place on it.
fn trail_guide(from: Vec2) -> Guide {
    let mut guide = Guide::new(TRAIL.to_vec(), Gait::Trot, true);
    // The corner after the nearest leg.
    let gap = |i: usize| {
        let (a, b) = (TRAIL[i], TRAIL[(i + 1) % TRAIL.len()]);
        let t = ((from - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        a.lerp(b, t).distance(from)
    };
    let nearest = (0..TRAIL.len()).min_by(|a, b| gap(*a).total_cmp(&gap(*b))).unwrap_or(0);
    guide.next = (nearest + 1) % TRAIL.len();
    guide
}

/// Puts new riders into the saddle, lets go of those who lost their horse, and keeps the keeper at her door.
fn crew(
    mut stable: ResMut<Stable>,
    clock: Res<Clock>,
    mounts: Query<&Vehicle, With<Mount>>,
    mut people: Query<(&Body, &mut Act, &mut Walk, &Owner, Option<&Seated>, Has<Dead>), With<Person>>,
    mut waits: Local<[(Option<Entity>, f32); HORSES - RIDERS]>,
    mut get_in: MessageWriter<GetIn>,
    mut release: MessageWriter<Release>,
    mut commands: Commands,
) {
    for (i, (whose, wait)) in waits.iter_mut().enumerate() {
        if *whose != stable.riders[i] {
            (*whose, *wait) = (stable.riders[i], 0.0);
        }
        let (Some(who), Some(car)) = (stable.riders[i], stable.slots[RIDERS + i]) else {
            *wait = 0.0;
            continue;
        };
        // Core has not made one of the two yet.
        let (Ok(vehicle), Ok((.., owner, sits, dead))) = (mounts.get(car), people.get(who)) else {
            *wait += clock.dt;
            if *wait > 5.0 {
                stable.unman(RIDERS + i, &mut commands);
            }
            continue;
        };
        if sits.is_some_and(|s| s.car == car) {
            *wait = -1.0;
        } else if *wait >= 0.0 && !dead && vehicle.seats[0].is_none() && *wait < 3.0 {
            *wait += clock.dt;
            get_in.write(GetIn { who, car, seat: 0, force: false });
        } else {
            // Thrown, pulled off, or shot.
            stable.riders[i] = None;
            *wait = 0.0;
            if owner.0 == OWNER {
                release.write(Release { entity: who, to: CROWD });
            }
        }
    }
    let Some(who) = stable.keeper else { return };
    let Ok((body, mut act, mut walk, .., dead)) = people.get_mut(who) else { return };
    if dead {
        // She lies where she lies until nobody is near.
        return;
    }
    let to = flat(KEEPER.0) - flat(body.at);
    *walk =
        if to.length() > 0.5 { Walk { way: to.normalize(), speed: 1.4, ..default() } } else { Walk { face: Some(KEEPER.1), ..default() } };
    let new = match *act {
        Act::Move | Act::Talk | Act::Cower if stable.cower > 0.0 => Act::Cower,
        Act::Move | Act::Talk | Act::Cower if stable.page.is_some() => Act::Talk,
        Act::Talk | Act::Cower => Act::Move,
        now => now,
    };
    act.set_if_neq(new);
}

/// What every horse is about, and what riders who are no player ask of theirs.
fn minds(
    (clock, town, view): (Res<Clock>, Res<Town>, Res<View>),
    mut stable: ResMut<Stable>,
    player: Query<(Entity, &Body, Has<Seated>), (With<Player>, Without<Mount>)>,
    mut mounts: Query<(Entity, &mut Mount, &Vehicle, &mut Pedals, Option<&mut Guide>)>,
    others: Query<&Body, (Or<(With<Vehicle>, With<Player>)>, Without<Mount>)>,
    mut there: Local<Vec<Vec3>>,
    mut commands: Commands,
) {
    if mounts.is_empty() {
        return;
    }
    let me = player.iter().next();
    let solids: &Solids = &town.solids;
    // What somebody on a horse here could ride into.
    there.clear();
    there.extend(others.iter().map(|b| b.at).filter(|p| p.x < GATE.x + 60.0));
    there.extend(mounts.iter().map(|m| m.1.horse.at));
    let hour = clock.hour;
    let dt = clock.dt;
    // The camera looks over one shoulder; a horse that comes stops at the other.
    let (aside, back) = me.map_or((Vec2::ZERO, Vec2::ZERO), |p| {
        let forward = flat(view.forward).normalize_or(ahead(p.1.yaw));
        let side = left(forward);
        (if (flat(view.eye) - flat(p.1.at)).dot(side) > 0.05 { -side } else { side }, -forward)
    });
    for (e, mut m, vehicle, mut pedals, guide) in &mut mounts {
        let m = &mut *m;
        m.startled -= dt;
        if let Some(who) = vehicle.seats[0] {
            (m.called, m.reins) = (false, Reins::default());
            m.mind.nod(&m.horse, true, false, dt);
            if me.is_some_and(|p| p.0 == who) {
                if guide.is_some() || m.rival.is_some() {
                    // The player took it from its rider.
                    m.rival = None;
                    commands.entity(e).try_remove::<Guide>();
                }
                m.mind.set(Task::Waits);
                continue;
            }
            let own = m.horse;
            let ahead_free = || crate::mind::room(&own, there.iter().copied().filter(|p| p.distance_squared(own.at) > 0.01));
            let reins = match (m.rival, guide) {
                (Some(i), _) => {
                    let stable = &mut *stable;
                    let race = if let Event::Race(race) = &mut stable.event { Some(race) } else { stable.over.as_mut() };
                    race.map(|r| r.reins(i, &own, ahead_free()))
                }
                (None, Some(mut guide)) => Some(guide.reins(&own, solids, ahead_free(), dt)),
                (None, None) => None,
            };
            if let Some(r) = reins {
                *pedals = Pedals { drive: r.drive, steer: r.steer, handbrake: r.jump };
            }
            continue;
        }
        let sees = crate::mind::Sees { hour, me: me.map(|p| p.1.at), aside, back, dt };
        let own = m.horse;
        m.reins = m.mind.think(&own, solids, &sees);
        if m.called && m.mind.task == Task::Waits {
            m.called = false;
            if me.is_some_and(|p| p.1.at.distance(m.horse.at) > 4.0) {
                m.mind.set(Task::Comes);
            }
        }
        if m.mind.task == Task::Comes {
            let Some((_, body, seated)) = me else { continue };
            if seated {
                m.mind.set(Task::Waits);
            } else if m.mind.stuck > 9.0 || m.mind.stuck > 3.5 && !seen(&view, m.horse.at) {
                let back = flat(view.forward).normalize_or(ahead(body.yaw));
                if let Some((at, yaw)) = crate::mind::hiding(solids, body.at, back, clock.seconds.to_bits()) {
                    m.horse = Horse { fright: 0.0, ..Horse::new(m.looks.build, at, yaw) };
                    m.mind.set(Task::Comes);
                } else {
                    m.mind.set(Task::Waits);
                }
            }
        }
    }
}

// ---- what follows -------------------------------------------------------------------------------------------------------

/// Shots, blasts and noise.
fn frights(
    clock: Res<Clock>,
    mut stable: ResMut<Stable>,
    (mut fired, mut alarms, mut crashes): (MessageReader<Fired>, MessageReader<Alarm>, MessageReader<Crash>),
    mut mounts: Query<(Entity, &mut Mount, &Vehicle)>,
    quiet: Query<&Muffled>,
    player: Query<(Entity, &Body), With<Player>>,
    mut crime: MessageWriter<Crime>,
    mut out: Out,
) {
    if mounts.is_empty() {
        fired.clear();
        alarms.clear();
        crashes.clear();
        return;
    }
    let stable = &mut *stable;
    let me = player.iter().next().map(|p| p.0);
    let mut hits = 0;
    for shot in fired.read() {
        let reach = Muffled::reach(quiet.get(shot.by).ok(), 28.0);
        if shot.from.distance(KEEPER.0) < 45.0 {
            stable.cower = 9.0;
        }
        for (e, mut m, vehicle) in &mut mounts {
            let m = &mut *m;
            if shot.hit == Some(e) {
                // It is more frightened than hurt, and gets up again.
                let push = (flat(shot.to) - flat(shot.from)).normalize_or_zero() * 1.5;
                m.struck(vehicle.seats[0].is_some(), 6.5, push);
                hits += 1;
                if vehicle.keeper == Keeper::Civilian && Some(shot.by) == me {
                    crime.write(Crime { kind: CrimeKind::Damage, by: shot.by, victim: vehicle.seats[0], at: m.horse.at });
                }
                continue;
            }
            let far = m.horse.at.distance(shot.from);
            if vehicle.seats[0] == Some(shot.by) {
                m.scare(true, 0.12, flat(shot.from));
            } else if far < reach {
                m.scare(vehicle.seats[0].is_some(), 0.15 + 0.5 * (1.0 - far / reach), flat(shot.from));
            }
        }
    }
    for a in alarms.read() {
        let (reach, much) = match a.kind {
            AlarmKind::Blast => (60.0, 0.95),
            AlarmKind::Horn => (10.0, 0.35),
            AlarmKind::Siren => (15.0, 0.2),
            AlarmKind::Crash => (18.0, 0.3),
            _ => continue,
        };
        if a.kind == AlarmKind::Blast && a.at.distance(KEEPER.0) < 60.0 {
            stable.cower = 12.0;
        }
        for (e, mut m, vehicle) in &mut mounts {
            let m = &mut *m;
            let far = m.horse.at.distance(a.at);
            // Its own rider's crash, and noises that go on.
            let own = a.by.is_some_and(|by| by == e || vehicle.seats[0] == Some(by));
            if far > reach || own || a.kind != AlarmKind::Blast && m.startled > 0.0 {
                continue;
            }
            m.startled = 1.5;
            if a.kind == AlarmKind::Blast && far < 7.0 {
                let push = (flat(m.horse.at) - flat(a.at)).normalize_or_zero() * 6.0;
                m.struck(vehicle.seats[0].is_some(), 7.0, push);
            } else {
                m.scare(vehicle.seats[0].is_some(), much * (1.0 - 0.6 * far / reach), flat(a.at));
            }
        }
    }
    // A car against one that stands: core took it for a wall.
    for c in crashes.read().filter(|c| c.speed > 3.0) {
        for (e, mut m, vehicle) in &mut mounts {
            if c.car != e && m.solid && (c.at.y - m.horse.at.y).abs() < 2.5 && m.horse.gap(flat(c.at)) < 0.6 {
                let push = (flat(m.horse.at) - flat(c.at)).normalize_or_zero() * c.speed * 0.5;
                m.struck(vehicle.seats[0].is_some(), 6.0, push);
                hits += 1;
            }
        }
    }
    if hits > 0 && clock.seconds > stable.objected + 8.0 {
        let near = player.iter().next().is_some_and(|p| p.1.at.distance(KEEPER.0) < 60.0);
        let mut luck = Luck(clock.seconds.to_bits());
        if near && stable.keeper.is_some() {
            stable.objected = clock.seconds;
            let lines = [
                "That is a horse. What did it ever do to you?",
                "He is only stunned. I am not.",
                "You hurt my horses, I send you the vet. For you.",
            ];
            out.say(office::KEEPER_NAME, lines[(luck.unit() * 3.0) as usize % 3]);
        }
    }
}

/// By now everybody has offered their prompt, and the player reads the one that won.
fn remember(prompt: Res<Prompt>, mut stable: ResMut<Stable>) {
    if stable.shown != prompt.text {
        stable.shown.clone_from(&prompt.text);
    }
    if stable.beside != prompt.beside {
        stable.beside.clone_from(&prompt.beside);
    }
}

const KEY: &str = "horses";

fn save(mut asked: MessageReader<Saving>, stable: Res<Stable>, mut parts: ResMut<SaveParts>) {
    if asked.read().count() == 0 {
        return;
    }
    match serde_json::to_value(&stable.book) {
        Ok(v) => drop(parts.0.insert(KEY.into(), v)),
        Err(e) => error!("horses: not saved: {e}"),
    }
}

fn restore(
    mut told: MessageReader<Restored>,
    parts: Res<SaveParts>,
    mut stable: ResMut<Stable>,
    mounts: Query<(Entity, &Mount, &Vehicle)>,
    player: Query<(), With<Player>>,
    (mut menu, mut pressed): (ResMut<Menu>, ResMut<Pressed>),
    mut commands: Commands,
) {
    if told.read().count() == 0 {
        return;
    }
    let book = parts.0.get(KEY).map_or(Ok(Book::default()), <Book as serde::Deserialize>::deserialize).unwrap_or_else(|e| {
        warn!("horses: their part of the save is not readable: {e}");
        Book::default()
    });
    // The stable's horses come anew, where the save has them.
    for (e, _, vehicle) in mounts.iter().filter(|m| m.1.slot.is_some()) {
        let rider = vehicle.seats[0].filter(|who| !player.contains(*who));
        commands.entity(e).try_despawn();
        if let Some(who) = rider {
            commands.entity(who).try_despawn();
        }
    }
    // Those who had not got into the saddle yet.
    for who in stable.riders.into_iter().flatten() {
        commands.entity(who).try_despawn();
    }
    // Nobody talks to the keeper any more, and a list without her would stay for good.
    if menu.owner == OWNER {
        *menu = Menu::default();
        if pressed.focus == Focus::Menu {
            pressed.focus = Focus::Game;
        }
    }
    let (keeper, told) = (stable.keeper, stable.told);
    *stable = Stable { book: book.sound(), keeper, told, fresh: Some(FRESH), ..default() };
}

fn gauge(stable: Res<Stable>, me: Me, mounts: Query<&Mount>, mut gauge: ResMut<Gauge>) {
    let own = me.single().ok().and_then(|p| p.2).and_then(|s| mounts.get(s.car).ok());
    let new = own.map(|m| {
        let h = &m.horse;
        let text = match &stable.event {
            Event::Race(r) if r.seconds() > 0.0 => {
                format!("{} · LAP {} · {}", crate::course::place(r.place()), r.lap().min(2), crate::course::time(r.seconds()))
            }
            Event::Course(c) if c.started => format!("FENCE {} · {} · {} DOWN", c.next + 1, crate::course::time(c.time), c.faults),
            _ if h.spent => format!("{} · OUT OF BREATH", m.name),
            _ if h.doing != Doing::Goes || h.bolt > 0.0 => format!("{} · FRIGHTENED", m.name),
            _ => format!("{} · {}", m.name, h.gait.name()),
        };
        (text, h.breath, !h.spent && h.breath > 0.25)
    });
    gauge.set_if_neq(Gauge(new));
}

fn blips(me: Me, stable: Res<Stable>, mounts: Query<&Mount>, mut blips: ResMut<Blips>) {
    let mut put = |key: &str, new: Option<Blip>| match (new, blips.0.get(key)) {
        (Some(b), Some(old)) if old.at.distance_squared(b.at) < 0.04 => {}
        (Some(b), _) => drop(blips.0.insert(key.into(), b)),
        (None, Some(_)) => drop(blips.0.remove(key)),
        (None, None) => {}
    };
    put("horses.stable", Some(Blip { at: GATE, icon: BlipIcon::Shop, far: false }));
    let seated = me.single().is_ok_and(|p| p.2.is_some());
    let mine = stable.book.rent.map(|r| r.slot).or(stable.book.own.map(|o| o.slot)).filter(|_| !seated);
    let at = mine.and_then(|slot| {
        let there = stable.slots[slot].and_then(|e| mounts.get(e).ok()).map(|m| m.horse.at);
        there.or_else(|| stable.book.own.filter(|o| o.slot == slot)?.out.map(|o| o.0))
    });
    put("horses.mine", at.filter(|at| !at_home(*at)).map(|at| Blip { at, icon: BlipIcon::Car, far: false }));
    put("horses.next", games::mark(&stable).map(|at| Blip { at, icon: BlipIcon::Goal, far: true }));
}

/// A horse as something solid.
fn block(h: &Horse) -> Obb {
    let half = h.kind().half;
    let size = Vec3::new(half[0] * 2.0, half[1] * 1.9, half[2] * 2.0);
    Obb::new(h.at + Vec3::Y * size.y / 2.0, size, h.yaw, 0.0, Kind::Solid)
}

/// How high a build makes itself heard.
fn pitch(build: Build) -> f32 {
    match build {
        Build::Riding => 1.0,
        Build::Heavy => 0.82,
        Build::Pony => 1.22,
    }
}
