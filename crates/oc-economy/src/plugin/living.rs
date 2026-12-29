//! What the player does at home: opens the front door by walking up to it, sleeps, eats, washes, watches the news. They go to the
//! thing and take their time over it, and can walk away from it at any moment.

use super::*;
use crate::{
    dialog::Row,
    estate::{End, Estate, HALL, HOMES},
    goods::{self, Goods},
    house::{self, Does, HOUSES, House, Leaf},
};
use std::f32::consts::TAU;

/// Below "E  SHOP", as it is only ever the thing before one's nose.
const RANK: u8 = counter::RANK;
/// So near one stands to use something.
const REACH: f32 = 0.95;
/// Seconds after which somebody who cannot get to the place gives up.
const GIVES_UP: f32 = 3.0;
/// Asleep: they sit down, it gets dark, and light again.
const DARK: [f32; 4] = [1.0, 2.2, 3.0, 4.2];

/// Hours before they can sleep again.
const AWAKE: f32 = 8.0;
fn hours(day: u32, hour: f32) -> f32 {
    day as f32 * 24.0 + hour
}

/// What the player is busy with at home.
#[derive(Resource, Default)]
pub struct Living {
    now: Option<Doing>,
    /// The pose we gave them.
    posed: Option<Act>,
    /// Something in the hand that is ours to take away.
    holds: bool,
    leaves: [Leaf; HOUSES.len()],
    /// The hour they last got up, counted from the first day.
    woke: Option<f32>,
    /// What they eat, while they do.
    bite: Option<Bite>,
    /// Index into [`SHOPS`], and what they take there.
    taken: Option<(usize, &'static Goods)>,
}
/// Something to eat or to put on a wound.
#[derive(Clone, Copy, Debug)]
pub(super) struct Bite {
    pub good: &'static str,
    pub health: f32,
    /// It is gone from the pocket when it is eaten, and not before.
    pub pocket: bool,
}
impl Living {
    pub fn busy(&self) -> bool {
        self.now.is_some()
    }
    pub(super) fn eat(&mut self, bite: Bite) {
        (self.bite, self.now) = (Some(bite), Some(Doing::new(Does::Eat, None)));
    }
    pub(super) fn take(&mut self, shop: usize, good: &'static Goods, stand: (Vec2, f32)) {
        (self.taken, self.now) = (Some((shop, good)), Some(Doing::new(Does::Take, Some(stand))));
    }
}
#[cfg(test)]
impl Living {
    pub fn does(&self) -> Option<Does> {
        self.now.map(|d| d.does)
    }
    pub fn door(&self, house: usize) -> f32 {
        self.leaves[house].open
    }
}
#[derive(Clone, Copy, Debug)]
struct Doing {
    does: Does,
    /// Where they are to be, and how they look; at the door of a flat they stay where they are.
    place: Option<(Vec2, f32)>,
    /// Seconds on the way, and then at it.
    way: f32,
    time: f32,
    there: bool,
    /// It has had its effect.
    done: bool,
}
impl Doing {
    fn new(does: Does, place: Option<(Vec2, f32)>) -> Doing {
        Doing { does, place, way: 0.0, time: 0.0, there: place.is_none(), done: false }
    }
    fn pose(&self) -> Act {
        match self.does {
            Does::Bed | Does::Tv if self.place.is_some() && self.there => Act::Sit,
            _ => Act::Move,
        }
    }
    /// How dark it is.
    fn dark(&self) -> f32 {
        let [a, b, c, d] = DARK;
        if self.does != Does::Bed || !self.there {
            return 0.0;
        }
        ((self.time - a) / (b - a)).min((d - self.time) / (d - c)).clamp(0.0, 1.0)
    }
    fn takes(&self) -> f32 {
        match self.does {
            Does::Bed => DARK[3],
            Does::Fridge => house::EATS,
            Does::Coffee => house::DRINKS,
            Does::Shower => house::WASHES,
            Does::Eat => 4.3,
            Does::Take => 0.95,
            // Until the page is shut, or they get up.
            _ => f32::INFINITY,
        }
    }
}

/// The house one is in, if it is theirs, and the thing before them.
fn before(at: Vec3, estate: &Estate) -> Option<(usize, house::Thing)> {
    let p = flat(at);
    let (i, h) = HOUSES.iter().enumerate().find(|(_, h)| h.has(at) && estate.homes.contains(h.id))?;
    let near = |t: &house::Thing| h.reach(t).distance(p);
    let t = h.things().into_iter().min_by(|a, b| near(a).total_cmp(&near(b)))?;
    (near(&t) < REACH).then_some((i, t))
}

fn line(does: Does, estate: &Estate) -> String {
    match does {
        Does::Bed => "E  BED".into(),
        Does::Wardrobe => "E  WARDROBE".into(),
        Does::Fridge if estate.meals == 0 => "FRIDGE · Empty · a market has groceries".into(),
        Does::Fridge if estate.meals == 1 => "E  EAT · 1 meal left".into(),
        Does::Fridge => format!("E  EAT · {} meals left", estate.meals),
        Does::Coffee => "E  COFFEE".into(),
        Does::Shower => "E  SHOWER".into(),
        Does::Tv => "E  TELEVISION".into(),
        Does::Guns => "E  WEAPONS CABINET".into(),
        Does::Eat | Does::Take => String::new(),
    }
}

/// What a list at a thing has.
pub(super) fn rows(does: Does) -> Vec<Row> {
    match does {
        Does::Bed => vec![
            Row::new("sleep", "Sleep until morning", 0).note("Full health, and a new day").easy(),
            Row::new("rest", "Rest and save", 0).note("Full health, then choose a slot").easy(),
        ],
        Does::Tv => vec![
            Row::new("news", "News", 0).note("What the city talks about").easy(),
            Row::new("weather", "Weather", 0).note("Today, and what to wear").easy(),
            Row::new("money", "Your businesses", 0).note("What they paid into your account").easy(),
        ],
        _ => Vec::new(),
    }
}

/// Offers the thing they stand before.
pub(super) fn things(
    (mut desk, mut menu, mut pressed, mut prompt): (ResMut<Desk>, ResMut<Menu>, ResMut<Pressed>, ResMut<Prompt>),
    (mut living, holdings, held): (ResMut<Living>, Res<Holdings>, Res<Held>),
    player: Query<Hero, With<Player>>,
    (mut dress, mut cabinet, mut store): (MessageWriter<wants::Dress>, MessageWriter<wants::Cabinet>, MessageWriter<wants::StoreFood>),
    fresh: Res<wants::FreshFood>,
) {
    let Ok((_, body, .., None, false)) = player.single() else { return };
    let free = desk.open.is_none() && !desk.just_shut && menu.owner.is_empty() && pressed.focus == Focus::Game;
    if !free || held.aiming || living.now.is_some() {
        return;
    }
    let Some((i, t)) = before(body.at, &holdings.0) else { return };
    let mut text = line(t.does, &holdings.0);
    let room = house::MEALS.saturating_sub(holdings.0.meals);
    let puts = t.does == Does::Fridge && fresh.0 > 0 && room > 0;
    if puts {
        let head = if holdings.0.meals == 0 { "FRIDGE · Empty".into() } else { text };
        text = format!("{head} · {{reload}}  PUT YOUR FISH IN · {} meals", fresh.0.min(room));
    }
    prompt.offer(RANK, text.as_str());
    if puts && pressed.takes(Action::Reload, &prompt, &text) {
        store.write(wants::StoreFood { room });
        return;
    }
    if t.does == Does::Fridge && holdings.0.meals == 0 || !pressed.takes(Action::Interact, &prompt, &text) {
        return;
    }
    let place = Some(HOUSES[i].spot(&t));
    match t.does {
        Does::Wardrobe => _ = dress.write(wants::Dress::Home),
        Does::Guns => _ = cabinet.write(wants::Cabinet),
        Does::Bed => {
            desk.show(Counter::Thing(i, t.does), Dialog::new("Bed", rows(t.does)), &mut menu, &mut pressed);
        }
        Does::Tv => {
            living.now = Some(Doing::new(t.does, place));
            desk.show(Counter::Thing(i, t.does), Dialog::new("Television", rows(t.does)), &mut menu, &mut pressed);
        }
        Does::Fridge | Does::Coffee | Does::Shower => living.now = Some(Doing::new(t.does, place)),
        Does::Eat | Does::Take => {}
    }
}

/// Carries out what was chosen at a thing in a house, or at the door of a flat, where there is no more to see than a list.
pub(super) fn chosen(
    (mut desk, mut menu, mut pressed): (ResMut<Desk>, ResMut<Menu>, ResMut<Pressed>),
    (mut living, holdings, disk): (ResMut<Living>, Res<Holdings>, Res<saving::Disk>),
    (clock, sky, wanted, end): (Res<Clock>, Res<Weather>, Res<Wanted>, Res<wants::StoryEnd>),
    mut cabinet: MessageWriter<wants::Cabinet>,
) {
    let Some((what, id)) = desk.bought.clone() else { return };
    let (Counter::Home(_) | Counter::Thing(..)) = what else { return };
    let does = match id.as_str() {
        "sleep" => Does::Bed,
        "eat" => Does::Fridge,
        "coffee" => Does::Coffee,
        "guns" => Does::Guns,
        "news" | "weather" | "money" => Does::Tv,
        _ => return,
    };
    let Some((_, dialog)) = &mut desk.open else { return };
    if does == Does::Tv {
        return dialog.say(match id.as_str() {
            "news" => news(clock.day, wanted.stars, end.0),
            "weather" => forecast(&sky),
            _ => takings(&holdings.0),
        });
    }
    if does == Does::Bed {
        let no = match () {
            () if wanted.stars > 0 => Some("Not while the police look for you"),
            () if disk.on_mission.is_some() => Some("Finish what you have begun first"),
            // Else one would sleep the days away while the tills fill.
            () if living.woke.is_some_and(|w| (0.0..AWAKE).contains(&(hours(clock.day, clock.hour) - w))) => {
                Some("You have only just got up")
            }
            () => None,
        };
        if let Some(no) = no {
            return dialog.say(no);
        }
    }
    if does == Does::Fridge && holdings.0.meals == 0 {
        return dialog.say("Empty · a market has groceries");
    }
    desk.shut(&mut menu, &mut pressed);
    if does == Does::Guns {
        cabinet.write(wants::Cabinet);
        return;
    }
    let place = match what {
        Counter::Thing(i, _) => HOUSES[i].things().iter().find(|t| t.does == does).map(|t| HOUSES[i].spot(t)),
        _ => None,
    };
    living.now = Some(Doing::new(does, place));
}

/// The same all day, and another tomorrow.
fn news(day: u32, stars: u8, end: End) -> String {
    const TALK: [&str; 10] = [
        "Ferry runs on time. Officials look into it",
        "Pelican elected to the harbour board",
        "Rents rise again. So does the tide",
        "Motel pool reopens, water to follow",
        "Alligator returned to the lake for the ninth time",
        "Hangline late: a hat on the line",
        "Burger with egg wins against burger without",
        "Taxi drives round the block for eleven hours",
        "New lamp on Heron Way. Residents see each other",
        "Man sells the same boat twice, to himself",
    ];
    match (stars, end) {
        (1.., _) => "Police ask who has seen you. This is you".into(),
        (_, End::Burnt) if day.is_multiple_of(3) => "Still nobody owes rent. The bank is at lunch".into(),
        (_, End::Signed) if day.is_multiple_of(3) => "412 addresses, one owner. No comment".into(),
        _ => TALK[(day as usize * 7) % TALK.len()].into(),
    }
}
fn forecast(w: &Weather) -> String {
    match () {
        () if w.snow > 0.1 => "Snow. Drive as if you had paid for the car",
        () if w.rain > 0.5 => "Heavy rain. The roads are slippery",
        () if w.rain > 0.05 => "Rain. Take an umbrella and a longer way to brake",
        () if w.fog > 0.4 => "Fog. What you cannot see is still there",
        () if w.cover > 0.2 => "Dry, but the snow stays where it is",
        () if w.cloud > 0.6 => "Clouds, and no more than that",
        () => "Clear. Nobody has an excuse today",
    }
    .into()
}
fn takings(e: &Estate) -> String {
    let (count, paid) = (e.tills.len(), e.paid_in.values().sum::<i64>() + e.rent_paid_in);
    match (count, paid) {
        (0, 0) => "You have none. Yet".into(),
        (_, 0) => "Nothing was paid in this morning".into(),
        _ => format!("Your businesses paid {} into your account this morning", money::dollars(paid)),
    }
}

/// Brings them to the thing, gives them the pose, and does what it does. Core has already set its own wish for this frame.
pub(super) fn live(
    mut commands: Commands,
    (clock, pressed, desk): (Res<Clock>, Res<Pressed>, Res<Desk>),
    (mut living, mut holdings, mut dark, mut pockets): (ResMut<Living>, ResMut<Holdings>, ResMut<wants::Dark>, ResMut<Pockets>),
    mut player: Query<(Entity, &Body, &mut Health, &mut Walk, &mut Act, Has<Seated>, Has<Dead>), With<Player>>,
    mut disk: ResMut<saving::Disk>,
    (mut set, mut effect): (MessageWriter<wants::SetClock>, MessageWriter<Effect>),
    mut out: Out,
) {
    let living = &mut *living;
    if living.now.is_none() && living.posed.is_none() && !living.holds {
        return;
    }
    let Ok((me, body, mut health, mut walk, mut act, seated, dead)) = player.single_mut() else { return };
    let ours = living.posed == Some(*act);
    // Whoever walks away, or has something else happen to them, is done with it. Nobody walks while they sleep.
    if let Some(d) = living.now {
        let gets_up = pressed.focus == Focus::Game && pressed.step.length() > 0.4 && d.dark() < 0.5;
        let shut = d.does == Does::Tv && !matches!(desk.open, Some((Counter::Thing(..), _)));
        if gets_up || shut || seated || dead || !(ours || *act == Act::Move) || d.time > d.takes() || !d.there && d.way > GIVES_UP {
            living.now = None;
        }
    }
    dark.set_if_neq(wants::Dark(living.now.map_or(0.0, |d| d.dark())));
    let Some(d) = &mut living.now else {
        if ours && !seated && *act != Act::Move {
            *act = Act::Move;
        }
        if std::mem::take(&mut living.holds) {
            commands.entity(me).try_remove::<Pastime>();
        }
        living.posed = None;
        return;
    };

    let mut arrived = false;
    if let Some((spot, face)) = d.place {
        let way = spot - flat(body.at);
        let far = way.length();
        let turned = (face - body.yaw + TAU * 1.5).rem_euclid(TAU) - TAU / 2.0;
        let speed = if far > 0.06 { (far * 5.0).min(1.6) } else { 0.0 };
        // They look where they go, and turn round when they are there.
        let look = if far > 0.3 && !d.there { way.x.atan2(way.y) } else { face };
        *walk = Walk { way: way.normalize_or_zero(), speed, face: Some(look), jump: false };
        arrived = far < 0.12 && turned.abs() < 0.5;
    } else {
        *walk = Walk { way: Vec2::ZERO, speed: 0.0, face: walk.face, jump: false };
    }
    if !d.there {
        d.way += clock.dt;
        d.there = arrived;
    }
    if !d.there {
        living.posed = Some(*act);
        return;
    }

    let begins = d.time == 0.0;
    let before = d.time;
    d.time += clock.dt.max(1e-4);
    let pose = d.pose();
    if *act != pose {
        *act = pose;
    }
    living.posed = Some(pose);
    // Now and then during it.
    let every = |seconds: f32| begins || (before / seconds).floor() != (d.time / seconds).floor();
    match d.does {
        Does::Fridge | Does::Coffee if begins => {
            commands.entity(me).try_insert(Pastime::Meal { table: false });
            living.holds = true;
            out.play("cup", body.at);
        }
        Does::Eat if begins => {
            let medicine = living.bite.is_some_and(|b| goods::is_medicine(b.good));
            commands.entity(me).try_insert(if medicine { Pastime::Bandage } else { Pastime::Meal { table: false } });
            living.holds = true;
            out.play(if medicine { "medkit" } else { "cup" }, body.at);
        }
        Does::Take if begins => {
            out.play("rustle", body.at);
            commands.entity(me).try_insert(Pastime::Take);
            living.holds = true;
        }
        Does::Shower if every(0.5) => {
            let head = body.at + Vec3::Y * 2.0;
            out.sound.write(PlaySound { name: "splash".into(), at: Some(body.at), volume: 0.25, pitch: 1.5 });
            effect.write(Effect { kind: Fx::Dust, at: head - Vec3::Y * 0.6, way: Vec3::Y, size: 0.35 });
        }
        _ => {}
    }
    let when = match d.does {
        // In the middle of the dark.
        Does::Bed => (DARK[1] + DARK[2]) / 2.0,
        // The hand is at the shelf.
        Does::Take => 0.42,
        _ => d.takes() - 0.3,
    };
    if d.done || d.time < when {
        return;
    }
    d.done = true;
    let mut heal = |by: f32| health.now = (health.now + by).min(health.full).max(health.now);
    match d.does {
        Does::Bed => {
            health.now = health.full;
            let (day, hour) = house::morning(clock.day, clock.hour);
            set.write(wants::SetClock { day, hour });
            living.woke = Some(hours(day, hour));
            disk.autosave();
        }
        Does::Fridge => {
            heal(house::MEAL);
            holdings.0.meals = holdings.0.meals.saturating_sub(1);
        }
        Does::Coffee | Does::Shower => heal(house::CUP),
        Does::Eat => {
            if let Some(bite) = living.bite.take() {
                let own = pockets.0.items.iter().position(|i| i.due.is_none() && i.good == bite.good);
                if !bite.pocket || own.map(|n| pockets.0.items.remove(n)).is_some() {
                    heal(bite.health);
                }
            }
        }
        Does::Take => {
            if let Some((i, good)) = living.taken.take().filter(|_| !pockets.0.full()) {
                pockets.0.take(good, &SHOPS[i]);
                out.answer(
                    format!("IN YOUR POCKET · {} · {} to pay", good.name.to_uppercase(), money::dollars(pockets.0.due(SHOPS[i].id))),
                    false,
                );
            }
        }
        _ => {}
    }
}

/// The front doors of the houses.
pub(super) fn leaves(
    mut living: ResMut<Living>,
    (clock, holdings, town, ajar): (Res<Clock>, Res<Holdings>, Res<Town>, Res<wants::Ajar>),
    player: Query<(&Body, Has<Seated>), With<Player>>,
    folk: Query<&Body, (With<Person>, Without<Player>)>,
    mut blocks: MessageWriter<wants::Blocks>,
    mut out: Out,
) {
    let Ok((me, seated)) = player.single() else { return };
    let at = flat(me.at);
    for (h, leaf) in HOUSES.iter().zip(&mut living.leaves).filter(|(h, _)| h.built.is_some()) {
        let door = h.at(0.0, 0.0);
        let far = match h.id {
            // Its own people open it, or somebody at the lock.
            house::STRANGER if ajar.0 => 0.0,
            id if holdings.0.homes.contains(id) && !seated => door.distance(at),
            _ => f32::INFINITY,
        };
        if leaf.open == 0.0 && far > 20.0 {
            continue;
        }
        let blocked = h.in_doorway(at) || folk.iter().any(|b| h.in_doorway(flat(b.at)));
        let was_shut = leaf.open == 0.0;
        if leaf.tick(far, blocked, clock.dt) {
            if was_shut || leaf.open == 0.0 {
                out.play("door", grounded(&town, door) + Vec3::Y);
            }
            blocks.write(wants::Blocks { key: leaf_key(h), blocks: h.door(leaf.open) });
        }
    }
}
pub(super) fn leaf_key(h: &House) -> String {
    format!("{OWNER}/leaf/{}", h.id)
}

/// Whether this home is one that is walked into, or a hall for cars: its door has no list for its owner.
pub(super) fn no_list(home: usize) -> bool {
    let id = HOMES[home].id;
    id == HALL || house::find(id).is_some_and(|h| h.built.is_some() || house::for_sale(h.id))
}
