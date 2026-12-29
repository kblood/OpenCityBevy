//! Joins the rules to the game: keeps the laundry, sends the notices, pays the clean money into the account, and "The Books" on the
//! phone. The fronts are the businesses the economy holds; the police's stars are `Wanted`. It has no buttons for hiring couriers or
//! paying officers yet: the page only shows what is there.

use crate::{Event, Laundry, Sight, dollars, fronts::Business, police::Stage};
use bevy::prelude::*;
use oc_contract::{
    Action, Clock, Focus, Menu, MenuRow, Notice, Phase, PlaySound, Pressed, Restored, SaveParts, Saving, Town, Wallet, Wanted,
};
use oc_economy::{estate::business, plugin::Holdings, shops::SHOPS};
use oc_missions::wants::{AppOpened, BackToPhone, PhoneApp, PhoneApps};

/// Our part of the save, and the owner of our menu. The phone's row is `APP`.
const KEY: &str = "laundry";
const OWNER: &str = "laundry";
const APP: &str = "books";
/// Hours that may be caught up in one frame. More than a day is skipped, rather than played in a rush.
const MOST_HOURS: i64 = 48;
/// Larkhaven is from x 1950 to 2700.
const LARKHAVEN: f32 = 1950.0;

/// The laundry, as the game has it.
#[derive(Resource, Default)]
pub struct Laundering(pub Laundry);

/// The last hour counted, as day × 24 + hour. `None` until the first frame.
#[derive(Resource, Default)]
struct Clockwork {
    last: Option<i64>,
}

/// Add it after the economy's and core's plugins, so that their resources are there.
pub struct LaundryPlugin;
impl Plugin for LaundryPlugin {
    fn build(&self, app: &mut App) {
        let town = resource_exists::<Town>;
        app.init_resource::<Laundering>().init_resource::<Clockwork>();
        app.add_systems(Update, clock_steps.in_set(Phase::React).run_if(town));
        app.add_systems(Update, (phone_row, the_books).chain().in_set(Phase::Think).run_if(town));
        app.add_systems(Update, saves.in_set(Phase::React).run_if(town));
    }
}

/// The businesses the economy holds, as fronts. Their place is Larkhaven when they stand east of x 1950.
fn fronts_of(holdings: &Holdings) -> Vec<Business> {
    holdings
        .0
        .tills
        .keys()
        .filter_map(|id| {
            let b = business(id)?;
            let shop = SHOPS.iter().find(|s| s.id == id)?;
            let place = if shop.counter.x >= LARKHAVEN { "Larkhaven" } else { "Port Wren" };
            Some(Business { id: id.clone(), name: shop.name.into(), place: place.into(), takings: b.takings })
        })
        .collect()
}

fn name_of(l: &Laundry, id: &str) -> String {
    l.front(id).map(|f| f.name.clone()).or_else(|| l.place(id).map(|p| p.name.clone())).unwrap_or_else(|| id.to_string())
}

/// The words for one event, or nothing when it is only a number on the page.
fn words(l: &Laundry, event: &Event) -> Option<String> {
    Some(match event {
        Event::Owned { name, .. } => format!("{name} is yours. It makes dirty money every day."),
        Event::Produced { place, full: true, .. } => format!("{} is full. It waits until you empty it.", name_of(l, place)),
        Event::Produced { .. } | Event::Idle { .. } | Event::Wages { .. } => return None,
        Event::Washed { front, dirty, clean, loss } => {
            format!(
                "{}: {} washed, {} on the account. The wash kept {}.",
                name_of(l, front),
                dollars(*dirty),
                dollars(*clean),
                dollars(*loss)
            )
        }
        Event::Stopped { front, dirty } => {
            format!("A patrol stopped a courier for {}. The bag, {}, is gone.", name_of(l, front), dollars(*dirty))
        }
        Event::Rival { front, dirty } => format!("A rival took a courier's bag for {}: {}.", name_of(l, front), dollars(*dirty)),
        Event::Seen { front } => format!("A patrol saw a courier at {}.", name_of(l, front)),
        Event::Letter { front, .. } => format!("A letter from the tax office about {}.", name_of(l, front)),
        Event::Watched { front } => format!("A plain car is parked outside {}. A detective is at the door.", name_of(l, front)),
        Event::Warrant { front, hours: 0 } => format!("The police are on their way to {} now.", name_of(l, front)),
        Event::Warrant { front, .. } => format!("A warrant for {}. The police come in two hours.", name_of(l, front)),
        Event::Tip { front } => format!("A tip came in about {}.", name_of(l, front)),
        Event::Raid { front, stage } => {
            let name = name_of(l, front);
            match stage {
                Stage::Arrive => format!("Police cars pull up outside {name}."),
                Stage::GoIn => format!("Officers go in at {name}."),
                Stage::Search => format!("They search the back room at {name}."),
                Stage::CarryOut => format!("They carry the books out of {name}."),
                Stage::Leave => format!("They leave. {name} is shut for two days."),
            }
        }
        Event::Seized { front, dirty, clean } => {
            format!("The police took {} in dirty money and {} of the till at {}.", dollars(*dirty), dollars(*clean), name_of(l, front))
        }
        Event::Stars { n } => format!("The police saw you. {n} more star{}.", if *n == 1 { "" } else { "s" }),
        Event::RouteGone { from, to } => format!("The route from {} to {} is gone.", name_of(l, from), name_of(l, to)),
        Event::Leak { front } => format!("A leak from the chief's office: police go into {} with no warning.", name_of(l, front)),
        Event::Bribe { front, outcome, .. } => match outcome {
            crate::Outcome::Paid => format!("The officer took the money at {}.", name_of(l, front)),
            crate::Outcome::Refused => format!("The officer said no at {}. Nothing was taken.", name_of(l, front)),
            crate::Outcome::Reported => "The patrol officer took the money and reported you.".into(),
        },
    })
}

/// Runs the hours since the last frame, and does what each event asks: the account, the stars, the tills and the notices.
#[allow(clippy::too_many_arguments)]
fn clock_steps(
    mut laundering: ResMut<Laundering>,
    mut clockwork: ResMut<Clockwork>,
    clock: Res<Clock>,
    mut tills: ResMut<Holdings>,
    mut wanted: ResMut<Wanted>,
    mut wallet: ResMut<Wallet>,
    mut notice: MessageWriter<Notice>,
) {
    let now = i64::from(clock.day) * 24 + clock.hour.clamp(0.0, 23.0).floor() as i64;
    let last = clockwork.last.unwrap_or(now);
    clockwork.last = Some(now);
    let l = &mut laundering.0;
    l.dirty = wallet.dirty;
    // The fronts follow the businesses: a bought one comes in, a sold one goes with its routes.
    let fronts = fronts_of(&tills);
    let gone = l.set_fronts(&fronts);
    let sight = Sight { stars: u32::from(wanted.stars), ..Sight::default() };
    let mut events = gone;
    for t in (last + 1)..=now.min(last + MOST_HOURS) {
        let hour = t.rem_euclid(24);
        if hour == 0 {
            events.extend(l.day(&sight));
        }
        events.extend(l.hour(hour as u8, &sight));
    }
    for e in &events {
        match e {
            Event::Washed { clean, front, .. } => {
                let _ = front;
                wallet.account += clean;
            }
            Event::Wages { amount } => {
                wallet.take(*amount);
            }
            Event::Stars { n } => wanted.stars = (u32::from(wanted.stars) + n).min(5) as u8,
            Event::Seized { front, clean, .. } => {
                if let Some(till) = tills.0.tills.get_mut(front) {
                    *till = (*till - clean).max(0);
                }
            }
            _ => {}
        }
        if let Some(text) = words(l, e) {
            notice.write(Notice { text, big: false, answer: false });
        }
    }
    wallet.dirty = l.dirty;
}

/// The app row on the phone, while the player has a place or a front. Single writer for now; see `docs/LAUNDRY.md`.
fn phone_row(laundering: Res<Laundering>, mut apps: ResMut<PhoneApps>) {
    let l = &laundering.0;
    let any = l.places.iter().any(|p| p.owned) || !l.fronts.is_empty();
    let want = if any {
        let heat = l.fronts.iter().map(|f| f.heat).max().unwrap_or(0);
        vec![PhoneApp {
            id: APP.into(),
            name: "The Books".into(),
            right: if heat >= 40 { format!("heat {heat}") } else { String::new() },
            note: "Dirty money, washing and heat.".into(),
            why: None,
        }]
    } else {
        Vec::new()
    };
    if apps.0 != want {
        apps.0 = want;
    }
}

/// One line per thing on the page: the purse, each place, each front and each route.
fn page(l: &Laundry) -> Vec<(String, String, String)> {
    let mut rows = vec![(
        "Dirty purse".to_string(),
        dollars(l.dirty),
        "Dirty money cannot go in the account. Wash it at a business you own.".to_string(),
    )];
    for p in l.places.iter().filter(|p| p.owned) {
        rows.push((
            p.name.clone(),
            format!("pool {}", dollars(p.pool)),
            format!("Makes {} a day. Stops at {} until you empty it.", dollars(p.daily), dollars(p.ceiling())),
        ));
    }
    for f in &l.fronts {
        let state = if f.closed(l.day) { "closed" } else { "" };
        rows.push((
            f.name.clone(),
            format!("heat {}{}", f.heat, if state.is_empty() { String::new() } else { format!(" {state}") }),
            format!(
                "Washed {} of {} today. Heat 40: a letter. 60: a car outside. 80: a warrant. 100: the police come.",
                dollars(f.washed),
                dollars(f.capacity())
            ),
        ));
    }
    for r in &l.routes {
        let who = if r.courier.is_some() { "courier" } else { "you" };
        rows.push((format!("{} to {}", r.from, r.to), who.to_string(), format!("Hours {:?}.", r.hours)));
    }
    if !l.couriers.is_empty() {
        rows.push((format!("{} couriers", l.couriers.len()), format!("{} a day", dollars(l.couriers.len() as i64 * 60)), String::new()));
    }
    if rows.len() == 1 {
        rows.push((
            "Nothing yet".into(),
            String::new(),
            "Take over a criminal place once its hideout is cleared, and own a business.".into(),
        ));
    }
    rows
}

fn the_books(
    mut opened: MessageReader<AppOpened>,
    mut back: MessageWriter<BackToPhone>,
    laundering: Res<Laundering>,
    mut menu: ResMut<Menu>,
    mut pressed: ResMut<Pressed>,
    mut play: MessageWriter<PlaySound>,
) {
    if opened.read().any(|a| a.id == APP) && menu.owner.is_empty() {
        *menu = Menu { owner: OWNER.into(), title: "The Books".into(), chosen: 0, ..Menu::default() };
        pressed.focus = Focus::Menu;
        pressed.just.clear();
    }
    if menu.owner != OWNER {
        return;
    }
    if pressed.now(Action::Back) || pressed.now(Action::Accept) {
        *menu = Menu::default();
        pressed.focus = Focus::Game;
        pressed.just.clear();
        play.write(PlaySound { name: "menu-back".into(), at: None, volume: 0.6, pitch: 1.0 });
        back.write(BackToPhone { id: APP.into() });
        return;
    }
    let rows = page(&laundering.0);
    let n = rows.len().max(1);
    let mut chosen = menu.chosen.min(n - 1);
    if pressed.now(Action::Down) || pressed.now(Action::Up) {
        chosen = (chosen + if pressed.now(Action::Down) { 1 } else { n - 1 }) % n;
        play.write(PlaySound { name: "menu-move".into(), at: None, volume: 0.6, pitch: 1.0 });
    }
    menu.note = rows.get(chosen).map(|r| r.2.clone()).unwrap_or_default();
    menu.rows = rows.into_iter().map(|(text, right, _)| MenuRow { text, right, greyed: false }).collect();
    menu.chosen = chosen;
}

fn saves(
    mut saving: MessageReader<Saving>,
    mut restored: MessageReader<Restored>,
    mut parts: ResMut<SaveParts>,
    mut laundering: ResMut<Laundering>,
    mut clockwork: ResMut<Clockwork>,
) {
    if saving.read().count() > 0 {
        if let Ok(v) = serde_json::to_value(&laundering.0) {
            parts.0.insert(KEY.into(), v);
        }
    }
    if restored.read().count() > 0 {
        laundering.0 = parts.0.get(KEY).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        clockwork.last = None;
    }
}
