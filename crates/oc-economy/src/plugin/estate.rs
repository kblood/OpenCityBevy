//! Homes, businesses, boats and aircraft of his own, and what the end of the story changes. The rules are in `estate` and `craft`.

use super::*;
use crate::{
    craft::{self, AIRCRAFT, BERTH_YAW, BOATS},
    dialog::Row,
    estate::{self, BUSINESSES, End, Estate, HOMES, ROOF, TOWER},
    shops::{Kind, REACH},
};

/// Our part of the save.
const KEY: &str = "estate";
/// Robbers come only when he is this far from the shop, and run when he is this near.
const AWAY: f32 = 120.0;
const BACK: f32 = 14.0;
/// So long they need, in seconds.
const ROBBERY: f32 = 150.0;
/// After loading, the clock needs a moment until it shows the day of the save.
const SETTLES: f32 = 1.0;
/// An aircraft he has left is brought back when he is this far from it.
const LEFT: f32 = 300.0;

/// All that is his but the cars.
#[derive(Resource, Default)]
pub struct Holdings(pub Estate);

/// The day as far as it has been counted.
#[derive(Resource, Default)]
pub(super) struct Round {
    day: Option<u32>,
    hour: f32,
    settles: f32,
    raid: Option<Raid>,
    /// Takings of an older save that wait for the account: paid in once the game has settled.
    owed: i64,
}
struct Raid {
    business: usize,
    left: f32,
}
const RAID_MARK: &str = "economy/raid";

/// One of his own aircraft, by the key of its stand.
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct Flown(&'static str);

pub(super) fn save(mut asked: MessageReader<Saving>, holdings: Res<Holdings>, mut parts: ResMut<SaveParts>) {
    if asked.read().count() == 0 {
        return;
    }
    // Written the way this game counts: the takings go to the account by themselves.
    let saved = Estate { version: estate::VERSION, ..holdings.0.clone() };
    match serde_json::to_value(&saved) {
        Ok(v) => drop(parts.0.insert(KEY.into(), v)),
        Err(e) => error!("estate: not saved: {e}"),
    }
}

/// A new game, or a save from before there was property, has no part: then nothing is his.
pub(super) fn restore(
    mut told: MessageReader<Restored>,
    parts: Res<SaveParts>,
    (mut holdings, mut round, mut blips): (ResMut<Holdings>, ResMut<Round>, ResMut<Blips>),
    crafts: Query<(Entity, Option<&Vehicle>), With<Flown>>,
    mut commands: Commands,
) {
    if told.read().count() == 0 {
        return;
    }
    let part = parts.0.get(KEY).cloned().map_or(Ok(Estate::default()), serde_json::from_value::<Estate>);
    let mut loaded = part.map(Estate::tidy).unwrap_or_else(|e| {
        warn!("estate: its part of the save is not readable: {e}");
        Estate::default()
    });
    // An older save still has money in its tills: it is paid into the account a moment later, once the account is loaded.
    let owed = loaded.take_old_takings();
    holdings.0 = loaded;
    *round = Round { settles: SETTLES, owed, ..default() };
    blips.0.remove(RAID_MARK);
    for (e, v) in &crafts {
        if v.is_none_or(|v| v.seats.iter().all(Option::is_none)) {
            commands.entity(e).despawn();
        }
    }
}

/// Pays the takings into the account every morning, and lets somebody rob one now and then while he is away.
pub(super) fn days(
    (clock, disk, end): (Res<Clock>, Res<saving::Disk>, Res<wants::StoryEnd>),
    (mut holdings, mut round, mut blips): (ResMut<Holdings>, ResMut<Round>, ResMut<Blips>),
    mut wallet: ResMut<Wallet>,
    town: Res<Town>,
    player: Query<&Body, With<Player>>,
    mut out: Out,
) {
    round.settles -= clock.dt;
    let Ok(me) = player.single() else { return };
    if round.settles > 0.0 {
        return;
    }
    if round.owed > 0 {
        let owed = std::mem::take(&mut round.owed);
        estate::bank_income(&mut wallet.account, owed);
        out.note(format!("Takings from before are paid into your account · {}", money::dollars(owed)), false);
    }
    let (day, hour, me) = (clock.day, clock.hour, flat(me.at));
    let before = round.day.replace(day);
    let from = if before == Some(day) { round.hour } else { 0.0 };
    round.hour = hour;
    let Some(before) = before else { return };
    if day > before {
        let paid = holdings.0.morning(end.0);
        if paid.total() > 0 {
            estate::bank_income(&mut wallet.account, paid.total());
            let who = if paid.rent > 0 { "Your businesses and the tower paid" } else { "Your businesses paid" };
            out.note(format!("{who} {} into your account", money::dollars(paid.total())), false);
        }
    }

    if let Some(raid) = &mut round.raid {
        raid.left -= clock.dt;
        let b = &BUSINESSES[raid.business];
        let shop = b.place();
        if shop.counter.distance(me) < BACK {
            out.note(format!("They ran when they saw you · {}", shop.name), false);
        } else if raid.left <= 0.0 {
            let gone = holdings.0.robbed(b, day);
            out.note(format!("{} was robbed · {} gone", shop.name, money::dollars(gone)), false);
        } else {
            return;
        }
        round.raid = None;
        blips.0.remove(RAID_MARK);
        return;
    }
    // Nobody robs the owner of the tower, and nobody disturbs him in a mission.
    if end.0 == End::Signed || disk.on_mission.is_some() {
        return;
    }
    let raided = |b: &estate::Business| {
        holdings.0.tills.get(b.shop).is_some_and(|w| *w > 0)
            && b.raid_hour(day).is_some_and(|h| from < h && h <= hour)
            && b.place().counter.distance(me) > AWAY
    };
    if let Some(business) = BUSINESSES.iter().position(raided) {
        let shop = BUSINESSES[business].place();
        round.raid = Some(Raid { business, left: ROBBERY });
        blips.0.insert(RAID_MARK.into(), Blip { at: grounded(&town, shop.counter), icon: BlipIcon::Enemy, far: true });
        out.note(format!("{} is being robbed · go there and they run", shop.name), true);
    }
}

/// The marks of homes and of the garages that came with them.
pub(super) fn marks(town: Res<Town>, holdings: Res<Holdings>, end: Res<wants::StoryEnd>, mut blips: ResMut<Blips>) {
    if !holdings.is_changed() && !end.is_changed() {
        return;
    }
    let mut mark = |key: String, p: Vec2, there: bool| {
        if there {
            blips.0.insert(key, Blip { at: grounded(&town, p), icon: BlipIcon::Garage, far: false });
        } else {
            blips.0.remove(&key);
        }
    };
    for h in &HOMES {
        mark(format!("{OWNER}/home/{}", h.id), h.door, h.there(end.0));
    }
    for g in GARAGES.iter().filter(|g| g.with_home) {
        mark(format!("{OWNER}/{}", g.id), g.door, holdings.0.opens(g));
    }
}

/// Offers the door he stands at: his own, one that is for sale, or the lift on the roof of the tower.
pub(super) fn doors(
    (mut desk, mut menu, mut pressed, mut prompt): (ResMut<Desk>, ResMut<Menu>, ResMut<Pressed>, ResMut<Prompt>),
    (holdings, end, town, held): (Res<Holdings>, Res<wants::StoryEnd>, Res<Town>, Res<Held>),
    player: Query<Hero, With<Player>>,
) {
    let Ok((_, body, .., None, false)) = player.single() else { return };
    if desk.open.is_some() || desk.just_shut || !menu.owner.is_empty() || pressed.focus != Focus::Game || held.aiming {
        return;
    }
    let at = flat(body.at);
    let (what, title, text) = if end.0 == End::Signed && on_roof(body) {
        (Counter::Roof, "Sawgrass Tower", "E  LIFT".to_string())
    } else {
        let near = |h: &estate::Home| h.there(end.0) && h.door.distance(at) < REACH && body.at.y < ground(&town, at) + 1.5;
        let Some(i) = HOMES.iter().position(near) else { return };
        let h = &HOMES[i];
        if holdings.0.has(h, end.0) && living::no_list(i) {
            return;
        }
        let text = if holdings.0.has(h, end.0) {
            format!("E  {}", h.name)
        } else {
            format!("E  {} · for sale, {}", h.name, money::dollars(h.price))
        };
        (Counter::Home(i), h.name, text)
    };
    prompt.offer(counter::RANK, text.as_str());
    if pressed.takes(Action::Interact, &prompt, &text) {
        let dialog = Dialog::new(title, door_rows(what, &holdings.0, end.0));
        desk.show(what, dialog, &mut menu, &mut pressed);
    }
}
pub(super) fn on_roof(body: &Body) -> bool {
    body.at.distance(ROOF.0) < REACH
}
pub(super) fn door_rows(what: Counter, estate: &Estate, end: End) -> Vec<Row> {
    match what {
        Counter::Home(i) => estate.home_rows(&HOMES[i], end),
        Counter::Thing(_, does) => living::rows(does),
        _ => vec![Row::new("down", "Lift to the street", 0).easy()],
    }
}

/// Carries out what was chosen at a door, and what concerns a business itself at its counter.
pub(super) fn deals(
    (mut desk, mut menu, mut pressed): (ResMut<Desk>, ResMut<Menu>, ResMut<Pressed>),
    (mut wallet, mut holdings, end): (ResMut<Wallet>, ResMut<Holdings>, Res<wants::StoryEnd>),
    (mut disk, mut ferry): (ResMut<saving::Disk>, ResMut<Ferry>),
    (town, wanted, mut dress): (Res<Town>, Res<Wanted>, MessageWriter<wants::Dress>),
    mut player: Query<(&Body, &mut Health), With<Player>>,
    vehicles: Query<&Body, With<Vehicle>>,
    mut commands: Commands,
    mut make: MessageWriter<MakeCar>,
    mut out: Out,
) {
    let Some((what, id)) = desk.bought.clone() else { return };
    let Ok((body, mut health)) = player.single_mut() else { return };
    let bodies: Vec<Vec2> = vehicles.iter().map(|b| flat(b.at)).collect();
    let berth = craft::free_berth(&bodies);
    let rows = match what {
        Counter::Shop(i) if SHOPS[i].kind == Kind::Broker => craft::rows(&holdings.0, berth.is_some()),
        Counter::Shop(i) => holdings.0.with_business(SHOPS[i].id, end.0, Vec::new()),
        Counter::Home(_) | Counter::Thing(..) | Counter::Roof => door_rows(what, &holdings.0, end.0),
        _ => return,
    };
    // Food and weapons are not in this list: they are the counter's.
    let Some(row) = rows.into_iter().find(|r| r.id == id) else { return };
    let Some((_, dialog)) = &mut desk.open else { return };
    if let Some(why) = row.why(wallet.funds()) {
        return dialog.say(why);
    }
    if !row.payout && !wallet.spend(row.price) {
        return;
    }
    let estate = &mut holdings.0;
    match (what, id.as_str()) {
        (Counter::Shop(i), "business") => {
            // Today's takings start now, and the morning pays them in.
            let daily = estate::business(SHOPS[i].id).map_or(0, |b| b.daily(end.0));
            estate.tills.insert(SHOPS[i].id.into(), daily);
            dialog.say("Yours · the first takings are paid in tomorrow morning");
            out.answer(format!("YOURS · {}", SHOPS[i].name), true);
        }
        (Counter::Shop(_), model) => {
            if let (Some(boat), Some(berth)) = (BOATS.iter().find(|b| b.model == model), berth) {
                let (entity, at) = (commands.spawn_empty().id(), berth.place(boat.half));
                let at = Vec3::new(at.x, 0.0, at.y);
                // The water looks after boats, and saves the player's.
                let (owner, keeper, motion) = ("water", Keeper::Player, Motion::Still);
                make.write(MakeCar { entity, owner, model: model.into(), paint: boat.paint, keeper, at, yaw: BERTH_YAW, motion });
                dialog.say(format!("It lies {}", berth.words));
            } else if AIRCRAFT.iter().any(|a| a.model == model) {
                estate.aircraft.insert(model.into());
                dialog.say("It stands at the airfield, in the west");
            }
        }
        (Counter::Home(i), "buy") => {
            estate.homes.insert(HOMES[i].id.into());
            let way = if crate::house::for_sale(HOMES[i].id) { " · take the lift to the fifth floor" } else { "" };
            out.answer(format!("YOURS · {}{way}", HOMES[i].name), true);
            if living::no_list(i) {
                desk.shut(&mut menu, &mut pressed);
            }
        }
        (Counter::Home(_) | Counter::Thing(..), "rest") => {
            health.now = health.full;
            let rows = disk.rows(false, wanted.stars);
            desk.show(Counter::Slots { load: false }, Dialog::new("Save game", rows), &mut menu, &mut pressed);
            return;
        }
        (Counter::Home(_), "wardrobe") => {
            dress.write(wants::Dress::Home);
            return desk.shut(&mut menu, &mut pressed);
        }
        (_, "up") => {
            ferry.send(ROOF.0, ROOF.1);
            return desk.shut(&mut menu, &mut pressed);
        }
        (_, "down") => {
            let door = HOMES.iter().find(|h| h.id == TOWER).map_or(Vec2::ZERO, |h| h.door);
            ferry.send(grounded(&town, door), std::f32::consts::PI);
            return desk.shut(&mut menu, &mut pressed);
        }
        _ => return,
    }
    out.play("till", body.at);
    disk.autosave();
}

type OwnCraft = (Entity, &'static Flown, Option<(&'static Body, &'static Vehicle)>);

/// Keeps his aircraft where they belong: a wreck, or one that he has left somewhere, stands on its place again when he is away.
pub(super) fn aircraft(
    clock: Res<Clock>,
    (holdings, end): (Res<Holdings>, Res<wants::StoryEnd>),
    mut told: MessageReader<Restored>,
    // Seconds until the next look, and whether the game has just begun.
    mut state: Local<Option<(f32, bool)>>,
    player: Query<&Body, With<Player>>,
    crafts: Query<OwnCraft>,
    vehicles: Query<&Body, With<Vehicle>>,
    mut commands: Commands,
    mut make: MessageWriter<MakeCar>,
) {
    let (wait, fresh) = state.get_or_insert((1.0, true));
    if told.read().count() > 0 {
        (*wait, *fresh) = (1.0, true);
    }
    *wait -= clock.dt;
    let Ok(me) = player.single() else { return };
    if *wait > 0.0 {
        return;
    }
    *wait = 1.0;
    let first = std::mem::take(fresh);
    let stands = craft::stands(&holdings.0, end.0);
    let mut out: Vec<&str> = Vec::new();
    for (entity, flown, there) in &crafts {
        let Some((body, v)) = there else {
            // Asked for, and not made yet.
            out.push(flown.0);
            continue;
        };
        let stand = stands.iter().find(|s| s.key == flown.0);
        let lost = |s: &craft::Stand| v.shape <= 0.0 || s.at.distance(body.at) > 15.0;
        let done = stand.is_none_or(|s| lost(s) && body.at.distance(me.at) > LEFT);
        // One that a mission has borrowed is where the mission wants it.
        if done && v.keeper != Keeper::Story && v.seats.iter().all(Option::is_none) {
            commands.entity(entity).despawn();
        } else {
            out.push(flown.0);
        }
    }
    for s in stands.iter().filter(|s| !out.contains(&s.key)) {
        let taken = vehicles.iter().any(|b| b.at.distance(s.at) < 5.0);
        if taken || !first && me.at.distance(s.at) < 60.0 {
            continue;
        }
        let entity = commands.spawn(Flown(s.key)).id();
        let (model, keeper, motion) = (s.model.to_string(), Keeper::Player, Motion::Still);
        make.write(MakeCar { entity, owner: OWNER, model, paint: s.paint, keeper, at: s.at, yaw: s.yaw, motion });
    }
}
