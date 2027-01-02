//! Joins the rules to the game: keeps the laundry, sends the notices, pays the clean money, and "The Books" on the phone. There the
//! player hires couriers, plans routes, takes places over, posts guards, empties pools, burns books and pays officers. The world
//! tells the laundry what it sees through [`Presence`] and the methods of [`Laundry`]; `src/join/laundry.rs` does that.

use crate::{
    Event, Laundry, Refusal, Sight, dollars,
    fronts::Business,
    police::{Officer, Stage},
};
use bevy::prelude::*;
use oc_contract::{
    Action, Asked, BagAction, BagWhat, Blip, BlipIcon, Blips, Body, Clock, Dirty, Focus, Heat, Held, Menu, MenuRow, Notice, Person, Phase,
    PlaySound, Player, Pressed, Prompt, Restored, Role, SaveParts, Saving, Say, Spoken, Town, Wallet, Wanted,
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
/// The patrol officer the Books pay. Paying him twice in a day is reported.
const PATROL_ID: u32 = 1;

/// The laundry, as the game has it.
#[derive(Resource, Default)]
pub struct Laundering(pub Laundry);

/// What the rules sent out since the world last looked: a route that starts ([`Event::Sent`]) and the stages of a raid
/// ([`Event::Raid`]). `src/join/laundry_runs.rs` takes them out and acts them out.
#[derive(Resource, Default)]
pub struct Outbound(pub Vec<Event>);

/// The fronts whose raid officers stand at the door. The join writes it each frame; the rules wait for it before the officers go in.
#[derive(Resource, Default)]
pub struct AtDoors(pub Vec<String>);

/// The fronts whose raid officers are back in their cars with the books. The join writes it each frame: the car leaves at once.
#[derive(Resource, Default)]
pub struct CrewBack(pub Vec<String>);

/// Where the player is, as the world knows it: the hideout whose ground they stand on, if any. The join writes it.
#[derive(Resource, Default, Debug, Clone, PartialEq, Eq)]
pub struct Presence {
    pub hideout: Option<String>,
}

/// The last hour counted, as day × 24 + hour. `None` until the first frame.
#[derive(Resource, Default)]
struct Clockwork {
    last: Option<i64>,
}

/// Which page of the Books is open.
#[derive(Resource, Default, Clone, Debug, PartialEq, Eq)]
enum Screen {
    #[default]
    Home,
    /// Pick the place a route starts at.
    From,
    /// Pick the front it goes to, from this place.
    To(String),
    /// Pick who drives it, and when.
    Hour(String, String),
    Places,
    Officers,
    Routes,
    /// The fronts, with what each one has in its till and the room left today.
    Fronts,
    /// Put dirty money through the books of this front.
    Put(String),
}

/// What a row does when it is chosen.
#[derive(Clone, Debug, PartialEq)]
enum Act {
    Note,
    Go(Screen),
    Hire,
    LetGo(u32),
    Empty(String),
    Guard(String, bool),
    Burn(String),
    Take(String),
    Pay(Officer),
    Plan {
        from: String,
        to: String,
        hours: Vec<u8>,
        courier: Option<u32>,
    },
    Drive(usize),
    Stop(usize),
    /// Put this much of the dirty purse through the books of the front; 0 means all that fits.
    Put(String, i64),
}

/// The rows of the page now shown, so that the chosen one knows what it does.
#[derive(Resource, Default)]
struct Book {
    acts: Vec<Act>,
}

/// Add it after the economy's and core's plugins, so that their resources are there.
pub struct LaundryPlugin;
impl Plugin for LaundryPlugin {
    fn build(&self, app: &mut App) {
        let town = resource_exists::<Town>;
        app.add_message::<Dirty>()
            .add_message::<Heat>()
            .add_message::<oc_contract::Bribed>()
            .add_message::<BagAction>()
            .init_resource::<Laundering>()
            .init_resource::<Asked>()
            .init_resource::<Clockwork>()
            .init_resource::<Presence>()
            .init_resource::<Outbound>()
            .init_resource::<AtDoors>()
            .init_resource::<CrewBack>()
            .init_resource::<Screen>()
            .init_resource::<Book>();
        app.add_systems(Update, clock_steps.in_set(Phase::React).run_if(town));
        app.add_systems(Update, (phone_row, the_books).chain().in_set(Phase::Think).run_if(town));
        app.add_systems(Update, saves.in_set(Phase::React).run_if(town));
        app.add_systems(Update, bribe_here.in_set(Phase::Think).run_if(town));
        app.add_systems(Update, put_here.in_set(Phase::Think).run_if(town));
        app.add_systems(Update, first_dirty.in_set(Phase::React).run_if(town));
    }
}

/// The dirty money that makes the first telling.
pub const TELL_AT: i64 = 500;
/// Who tells the player: a man they already know from the robbery calls.
const TELLER: &str = "Bertrand Loom";
/// The map mark of the nearest business for sale.
pub const FOR_SALE: &str = "laundry/for-sale";

/// The part of the city a business stands in, as the laundry names it.
fn district(counter: Vec2) -> &'static str {
    if counter.x >= LARKHAVEN { "Larkhaven" } else { "Port Wren" }
}

/// The businesses the player does not own yet, cheapest first, with their name and the door to walk to.
fn for_sale(holdings: &Holdings) -> Vec<(&'static str, &'static str, Vec2)> {
    oc_economy::estate::BUSINESSES
        .iter()
        .filter(|b| !holdings.0.tills.contains_key(b.shop))
        .filter_map(|b| {
            let shop = SHOPS.iter().find(|s| s.id == b.shop)?;
            crate::ways::way(b.shop)?;
            Some((shop.id, shop.name, shop.counter))
        })
        .collect()
}

/// The first time dirty money is carried, the phone tells the player how it is washed, once (saved in `told_first`). From then on
/// the nearest business for sale has a $ on the map, until any front is bought.
fn first_dirty(
    mut laundering: ResMut<Laundering>,
    wallet: Res<Wallet>,
    holdings: Res<Holdings>,
    mut blips: ResMut<Blips>,
    desk: Option<ResMut<oc_missions::plugin::Desk>>,
    player: Query<&Body, With<Player>>,
) {
    if !fronts_of(&holdings).is_empty() {
        blips.0.remove(FOR_SALE);
        return;
    }
    let l = &mut laundering.0;
    let sale = for_sale(&holdings);
    if !l.told_first
        && wallet.dirty >= TELL_AT
        && let (Some(mut desk), Some((_, name, at))) = (desk, sale.first())
    {
        desk.phone.inbox.add(
            TELLER,
            format!("That money smells. Buy a small business and wash it there. The {name} in {} is for sale.", district(*at)),
        );
        l.told_first = true;
    }
    if !l.told_first {
        blips.0.remove(FOR_SALE);
        return;
    }
    let me = player.single().map_or(sale.first().map_or(Vec2::ZERO, |s| s.2), |b| Vec2::new(b.at.x, b.at.z));
    if let Some((_, _, at)) = sale.iter().min_by(|a, b| a.2.distance(me).total_cmp(&b.2.distance(me))) {
        blips.0.insert(FOR_SALE.into(), Blip { at: Vec3::new(at.x, 0.0, at.y), icon: BlipIcon::Cash, far: false });
    } else {
        blips.0.remove(FOR_SALE);
    }
}

/// A patrol officer close by, with reason to stop the player (one or two stars) and no gun held on anybody: E pays them on the spot,
/// at the price the books show. Nothing here is a chase; the officer may refuse, and then nothing is taken.
fn bribe_here(
    player: Query<&Body, With<Player>>,
    officers: Query<(Entity, &Body, &Person)>,
    held: Option<Res<Held>>,
    mut laundering: ResMut<Laundering>,
    mut wallet: ResMut<Wallet>,
    mut wanted: ResMut<Wanted>,
    mut prompt: ResMut<Prompt>,
    mut pressed: ResMut<Pressed>,
    mut asked: ResMut<Asked>,
    clock: Res<Clock>,
    mut notice: MessageWriter<Notice>,
    mut say: MessageWriter<Say>,
    mut bribed: MessageWriter<oc_contract::Bribed>,
    mut told: Local<bool>,
) {
    let Ok(me) = player.single() else { return };
    if !(1..=2).contains(&wanted.stars) || held.is_some_and(|h| h.threatens()) {
        *told = false;
        return;
    }
    let near = officers
        .iter()
        .filter(|(_, _, p)| matches!(p.role, Role::Officer))
        .map(|(e, b, _)| (e, b.at.distance(me.at)))
        .filter(|(_, d)| *d < 3.0)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    let Some((officer, _)) = near else {
        *told = false;
        return;
    };
    // An officer who has said no today is not asked again, on the spot or in handcuffs.
    if asked.today(officer.to_bits(), clock.day) {
        return;
    }
    let price = crate::police::Officer::Patrol.price();
    let odds = crate::police::Officer::Patrol.odds(u32::from(wanted.stars));
    let line = format!("E  PAY THE OFFICER ${price}  ({odds})");
    if !*told {
        *told = true;
        info!("bribe: a patrol officer {officer:?} is within 3 m, {} star(s), the price is ${price}", wanted.stars);
    }
    prompt.offer(40, line.clone());
    if !pressed.takes(Action::Interact, &prompt, &line) {
        return;
    }
    info!("bribe: E pressed for the officer {officer:?}");
    let l = &mut laundering.0;
    let Some(front) = l.fronts.iter().max_by_key(|f| f.heat).map(|f| f.id.clone()) else { return };
    l.dirty = wallet.dirty;
    match l.bribe(crate::police::Officer::Patrol, &front, officer.to_bits() as u32, u32::from(wanted.stars), wallet.funds()) {
        Ok(b) => {
            if b.outcome == crate::Outcome::Refused {
                asked.record(officer.to_bits(), clock.day);
            }
            // A paid officer takes the money and the star with it: nobody is looking for the player for this.
            if b.outcome == crate::Outcome::Paid {
                wanted.stars = 0;
                wanted.squared_at = Some(clock.seconds);
                say.write(Say { who: "Officer".into(), text: "I never saw you.".into(), seconds: 2.0, kind: Spoken::Street });
                notice.write(Notice { text: format!("-{}", dollars(price)), big: false, answer: true });
                bribed.write(oc_contract::Bribed { who: officer });
            }
            wallet.take(b.clean);
            wallet.dirty = l.dirty;
            settle(&b.events, l, &mut wallet, &mut wanted, &mut notice);
        }
        Err(r) => {
            wallet.dirty = l.dirty;
            notice.write(Notice { text: r.text(), big: false, answer: true });
        }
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
            // A front with no way on foot to its door is not offered.
            crate::ways::way(id)?;
            let shop = SHOPS.iter().find(|s| s.id == id)?;
            let place = district(shop.counter);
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
        Event::Halted { front, heat } => {
            format!("The bookkeeper stopped {}: its heat is {heat}. Its routes go to another front.", name_of(l, front))
        }
        Event::Produced { .. } | Event::Idle { .. } | Event::Wages { .. } | Event::Burned { .. } | Event::Sent { .. } => return None,
        Event::Washed { front, dirty, clean, loss } => {
            format!(
                "{}: {} washed, {} on the account. The wash kept {}.",
                name_of(l, front),
                dollars(*dirty),
                dollars(*clean),
                dollars(*loss)
            )
        }
        Event::Put { front, dirty, clean, loss } => format!(
            "{}: {} put through the books. {} is in the till, paid out tomorrow. The wash kept {}.",
            name_of(l, front),
            dollars(*dirty),
            dollars(*clean),
            dollars(*loss)
        ),
        Event::Paid { front, clean } => format!("{}: {} from the till is on the account.", name_of(l, front), dollars(*clean)),
        Event::Stopped { front, dirty } => {
            format!("A patrol stopped a courier for {}. The bag, {}, is gone.", name_of(l, front), dollars(*dirty))
        }
        Event::Rival { front, dirty } => format!("A rival took a courier's bag for {}: {}.", name_of(l, front), dollars(*dirty)),
        Event::Returned { from, dirty } => {
            format!("A courier never reached the front. {} went back to {}.", dollars(*dirty), name_of(l, from))
        }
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
        // No dirty stock in the back room, nothing to name: the money in the player's pocket is taken on the arrest, not here.
        Event::Seized { front, dirty: 0, clean } => format!("The police took {} of the till at {}.", dollars(*clean), name_of(l, front)),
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
        Event::Back { name, lost, .. } => {
            if *lost > 0 {
                format!("The group is back at {name}, and has it. The {} in the pool is gone.", dollars(*lost))
            } else {
                format!("The group is back at {name}, and has it.")
            }
        }
        Event::Searched { dirty } => {
            format!("An officer searched you. The {} in your pocket is gone, and you have a star more.", dollars(*dirty))
        }
    })
}

/// Pays and does what the events ask, and says them: the account for washed money, the wallet for wages, the books and bribes, the
/// stars, and the notices. Seized till money is taken out of the economy by the caller, which holds the tills.
pub fn settle(events: &[Event], l: &Laundry, wallet: &mut Wallet, wanted: &mut Wanted, notice: &mut MessageWriter<Notice>) {
    for e in events {
        match e {
            Event::Washed { clean, .. } => wallet.account += clean,
            Event::Paid { clean, .. } => wallet.account += clean,
            Event::Wages { amount } => wallet.take(*amount),
            Event::Stars { n } => wanted.stars = (u32::from(wanted.stars) + n).min(5) as u8,
            _ => {}
        }
        if let Some(text) = words(l, e) {
            notice.write(Notice { text, big: false, answer: false });
        }
    }
}

/// Runs the hours since the last frame, and does what each event asks: the account, the stars, the tills and the notices.
fn clock_steps(
    mut laundering: ResMut<Laundering>,
    mut clockwork: ResMut<Clockwork>,
    clock: Res<Clock>,
    mut tills: ResMut<Holdings>,
    mut wanted: ResMut<Wanted>,
    mut wallet: ResMut<Wallet>,
    mut notice: MessageWriter<Notice>,
    mut paid_dirty: MessageReader<Dirty>,
    mut heat_in: MessageReader<Heat>,
    mut bag_in: MessageReader<BagAction>,
    mut outbound: ResMut<Outbound>,
    at_doors: Res<AtDoors>,
    crew_back: Res<CrewBack>,
) {
    let now = i64::from(clock.day) * 24 + clock.hour.clamp(0.0, 23.0).floor() as i64;
    let last = clockwork.last.unwrap_or(now);
    clockwork.last = Some(now);
    let l = &mut laundering.0;
    // Dirty money that a crime paid goes into the purse first, and into the books as made.
    for paid in paid_dirty.read() {
        wallet.dirty += paid.amount;
        l.books.made += paid.amount;
    }
    // Heat that a crime or a complaint puts on the hottest place; the rules below decide what it brings.
    for add in heat_in.read() {
        if let Some(f) = l.fronts.iter_mut().max_by_key(|f| f.heat) {
            f.heat = (f.heat + add.amount).clamp(0, 100);
        }
    }
    l.dirty = wallet.dirty;
    // The fronts follow the businesses: a bought one comes in, a sold one goes with its routes.
    let fronts = fronts_of(&tills);
    let gone = l.set_fronts(&fronts);
    let sight =
        Sight { stars: u32::from(wanted.stars), crew_at_door: at_doors.0.clone(), crew_back: crew_back.0.clone(), ..Sight::default() };
    let mut events = gone;
    // What the world did to the couriers' bags since the last frame. The purse is written back at the end of this step.
    for action in bag_in.read() {
        match action.what {
            BagWhat::Delivered => events.extend(l.deliver(action.bag)),
            BagWhat::Returned => events.extend(l.return_bag(action.bag)),
            BagWhat::Ground => l.drop_bag(action.bag),
            BagWhat::PickedUp => {
                l.pick_up(action.bag);
            }
            BagWhat::Lost => {
                l.lose_bag(action.bag);
            }
        }
    }
    // A raid whose officers are back in their cars leaves at once, not at the next hour.
    events.extend(l.raid_back(&sight));
    for t in (last + 1)..=now.min(last + MOST_HOURS) {
        let hour = t.rem_euclid(24);
        if hour == 0 {
            events.extend(l.day(&sight));
        }
        events.extend(l.hour(hour as u8, &sight));
    }
    for e in &events {
        match e {
            Event::Idle { from, to, why } => info!("laundry: run {from} -> {to} did not start: {why:?} (hour {now})"),
            Event::Sent { from, to, dirty, courier, .. } => {
                info!("laundry: run {from} -> {to} started, ${dirty}, courier {courier} (hour {now})")
            }
            Event::Raid { front, stage } => info!("laundry: raid at {front}, stage {stage:?} (hour {now})"),
            _ => {}
        }
    }
    outbound.0.extend(events.iter().filter(|e| matches!(e, Event::Sent { .. } | Event::Raid { .. })).cloned());
    for e in &events {
        if let Event::Seized { front, clean, .. } = e
            && let Some(till) = tills.0.tills.get_mut(front)
        {
            *till = (*till - clean).max(0);
        }
    }
    settle(&events, l, &mut wallet, &mut wanted, &mut notice);
    wallet.dirty = l.dirty;
}

/// The app row on the phone, while the player has a place or a front. Only its own row: the other apps are written by others.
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
    if apps.0.iter().filter(|a| a.id == APP).cloned().collect::<Vec<_>>() != want {
        apps.put(&[APP], want);
    }
}

/// One row of a page: the text, what is at the right, the note, and what choosing it does.
type Row = (String, String, String, Act);

fn text(t: impl Into<String>, right: impl Into<String>, note: impl Into<String>, act: Act) -> Row {
    (t.into(), right.into(), note.into(), act)
}

/// The rows of the page now open.
fn rows(l: &Laundry, screen: &Screen, presence: &Presence) -> Vec<Row> {
    match screen {
        Screen::Home => home(l),
        Screen::From => {
            let mut rows: Vec<Row> = l
                .places
                .iter()
                .filter(|p| p.owned)
                .map(|p| {
                    text(
                        &p.name,
                        dollars(p.pool),
                        "Routes start here: the pool is what the courier takes.",
                        Act::Go(Screen::To(p.id.clone())),
                    )
                })
                .collect();
            if rows.is_empty() {
                rows.push(text("Nothing yet", "", "Take a criminal place over first.", Act::Note));
            }
            rows
        }
        Screen::To(from) => {
            let mut rows: Vec<Row> = l
                .fronts
                .iter()
                .map(|f| {
                    text(
                        &f.name,
                        format!("heat {}", f.heat),
                        "Where the money is washed.",
                        Act::Go(Screen::Hour(from.clone(), f.id.clone())),
                    )
                })
                .collect();
            if rows.is_empty() {
                rows.push(text("No business yet", "", "Own a business and it can be a front.", Act::Note));
            }
            rows
        }
        Screen::Hour(from, to) => {
            let mut rows = vec![text(
                "Yourself, when you like",
                "",
                "You drive it. No set hour.",
                Act::Plan { from: from.clone(), to: to.clone(), hours: Vec::new(), courier: None },
            )];
            for c in &l.couriers {
                let soon = if c.ready(l.day) { "" } else { "starts tomorrow" };
                for hour in [10u8, 18] {
                    rows.push(text(
                        format!("Courier {} at {hour}:00", c.id),
                        soon,
                        "A courier drives it by itself at that hour, once a day.",
                        Act::Plan { from: from.clone(), to: to.clone(), hours: vec![hour], courier: Some(c.id) },
                    ));
                }
            }
            if l.couriers.is_empty() {
                rows.push(text("No courier", "", "Hire one on the first page: a courier runs at 10 or 18.", Act::Note));
            }
            rows
        }
        Screen::Places => {
            let there = presence.hideout.as_deref();
            let mut rows: Vec<Row> = l
                .places
                .iter()
                .filter(|p| !p.owned)
                .map(|p| {
                    let note = if !l.is_cleared(&p.id) {
                        "Somebody still holds it. Drive them out first: it is marked on the map.".to_string()
                    } else if there != Some(p.id.as_str()) {
                        "Cleared. Go there to take it over.".to_string()
                    } else {
                        "Key money from the dirty purse, fit-out from clean money.".to_string()
                    };
                    text(format!("{} ({})", p.name, p.group), format!("key {}", dollars(p.key)), note, Act::Take(p.id.clone()))
                })
                .collect();
            if rows.is_empty() {
                rows.push(text("All taken", "", "You run every criminal place there is.", Act::Note));
            }
            rows
        }
        Screen::Fronts => {
            let mut rows: Vec<Row> = l
                .fronts
                .iter()
                .map(|f| {
                    let note =
                        format!("Room today {}. Heat {}. Clean money tomorrow: {}.", dollars(f.room(l.day)), f.heat, dollars(f.till));
                    text(&f.name, dollars(f.till), note, Act::Go(Screen::Put(f.id.clone())))
                })
                .collect();
            if rows.is_empty() {
                rows.push(text("No business yet", "", "Own a business and it can be a front.", Act::Note));
            }
            rows
        }
        Screen::Put(front) => {
            let room = l.front(front).map_or(0, |f| f.room(l.day));
            let name = name_of(l, front);
            let paid = format!("{name}. Clean money is paid out tomorrow, less 30 %.");
            let dirty = l.dirty;
            // A row that cannot be done says why, and does nothing when chosen.
            let put = |label: &str, amount: i64| {
                if room <= 0 {
                    text(label, "", "No more room today. It is back tomorrow.", Act::Note)
                } else if dirty <= 0 {
                    text(label, "", "The dirty purse is empty.", Act::Note)
                } else if dirty < amount {
                    text(label, "", format!("Not enough dirty money in the purse: {} there.", dollars(dirty)), Act::Note)
                } else {
                    text(label, "", paid.clone(), Act::Put(front.clone(), amount))
                }
            };
            vec![
                put("Put $100 through the books", 100),
                put("Put $500 through the books", 500),
                if room <= 0 {
                    text("Put all that fits", "", "No more room today. It is back tomorrow.", Act::Note)
                } else if dirty <= 0 {
                    text("Put all that fits", "$0", "The dirty purse is empty.", Act::Note)
                } else {
                    text(
                        "Put all that fits",
                        dollars(dirty.min(room)),
                        format!("{name}. The room left today is {}.", dollars(room)),
                        Act::Put(front.clone(), 0),
                    )
                },
            ]
        }
        Screen::Officers => vec![
            text(
                "Patrol officer",
                dollars(crate::police::Officer::Patrol.price()),
                "Refused a tenth of the time, more with stars. Twice in a day, he reports you.",
                Act::Pay(Officer::Patrol),
            ),
            text(
                "Detective",
                dollars(crate::police::Officer::Detective.price()),
                "Only when the heat is 60. Refused a fifth of the time: then +20 heat and a star.",
                Act::Pay(Officer::Detective),
            ),
            text(
                "Chief",
                dollars(crate::police::Officer::Chief.price()),
                "Only after two warrants, or the mission. Heat 0 everywhere, and no raid for five days.",
                Act::Pay(Officer::Chief),
            ),
        ],
        Screen::Routes => {
            let mut rows = Vec::new();
            for (i, r) in l.routes.iter().enumerate() {
                let who = match r.courier {
                    Some(id) => format!("courier {id}"),
                    None => "you".to_string(),
                };
                let hours = if r.hours.is_empty() { "any time".to_string() } else { format!("{:?}:00", r.hours) };
                rows.push(text(
                    format!("{} to {}", name_of(l, &r.from), name_of(l, &r.to)),
                    who,
                    format!("{hours}. Choose to drive it yourself now."),
                    Act::Drive(i),
                ));
                rows.push(text(
                    format!("Stop {} to {}", name_of(l, &r.from), name_of(l, &r.to)),
                    "",
                    "Takes the route off the list.",
                    Act::Stop(i),
                ));
            }
            if rows.is_empty() {
                rows.push(text("No routes", "", "Plan one from the first page.", Act::Note));
            }
            rows
        }
    }
}

/// The first page: the purse, the couriers, what can be done to each place and front, and the ways to go on.
fn home(l: &Laundry) -> Vec<Row> {
    let mut rows = Vec::new();
    if l.fronts.is_empty() {
        rows.push(text("No business yet.", "", "Businesses for sale have a $ on the map.", Act::Note));
    }
    rows.extend([
        text("Dirty purse", dollars(l.dirty), "Dirty money cannot go in the account. Wash it at a business you own.", Act::Note),
        text("Put through the books", "", "Clean money from the dirty purse, at a business you own.", Act::Go(Screen::Fronts)),
        text("Hire a courier", "$60 a day", "A courier runs a route from a place to a business, and is paid every day.", Act::Hire),
        text("Plan a route", "", "From a place you run to a business you own.", Act::Go(Screen::From)),
        text("Routes", format!("{}", l.routes.len()), "The routes you have planned.", Act::Go(Screen::Routes)),
        text("Take a place over", "", "Once its hideout is cleared, and you are there.", Act::Go(Screen::Places)),
        text("Pay an officer", "", "Pays the officer for the business with the most heat.", Act::Go(Screen::Officers)),
    ]);
    for c in &l.couriers {
        rows.push(text(format!("Let go of courier {}", c.id), "", "They stop at once.", Act::LetGo(c.id)));
    }
    for p in l.places.iter().filter(|p| p.owned) {
        rows.push(text(format!("Empty {}", p.name), dollars(p.pool), "Moves the pool into the dirty purse.", Act::Empty(p.id.clone())));
        rows.push(text(
            format!("Guard at {}", p.name),
            if p.guard { "on" } else { "off" },
            "A guard keeps the group out when it comes back. $150 a day, clean money.",
            Act::Guard(p.id.clone(), !p.guard),
        ));
    }
    for f in &l.fronts {
        rows.push(text(
            format!("Burn the books at {}", f.name),
            format!("heat {}", f.heat),
            "$500 of clean money, and the heat goes to 60. Only while a warrant is out.",
            Act::Burn(f.id.clone()),
        ));
    }
    rows
}

/// Does what a row asks, with the wallet's clean money where a price is paid. Returns the events to say, and a line to say when
/// there is nothing else to say (a refusal, or a plain answer).
fn act(act: Act, l: &mut Laundry, wallet: &mut Wallet, wanted: &Wanted, presence: &Presence) -> (Vec<Event>, Option<String>) {
    let sight = Sight { stars: u32::from(wanted.stars), ..Sight::default() };
    let refused = |r: Refusal| (Vec::new(), Some(r.text()));
    let said = |text: String| (Vec::new(), Some(text));
    match act {
        Act::Note | Act::Go(_) => (Vec::new(), None),
        Act::Hire => {
            let id = l.hire_courier();
            said(format!("Courier {id} starts tomorrow, at $60 a day."))
        }
        Act::LetGo(id) => {
            l.let_go(id);
            said(format!("Courier {id} has gone."))
        }
        Act::Put(front, amount) => {
            let amount = if amount == 0 { i64::MAX } else { amount };
            match l.wash_from_purse(&front, amount) {
                Ok(events) => (events, None),
                Err(r) => refused(r),
            }
        }
        Act::Empty(id) => match l.empty_pool(&id) {
            Ok(amount) => said(format!("{} moved into the dirty purse.", dollars(amount))),
            Err(r) => refused(r),
        },
        Act::Guard(id, on) => match l.guard(&id, on) {
            Ok(()) if on => said(format!("A guard is posted at {}.", name_of(l, &id))),
            Ok(()) => said(format!("The guard is off at {}.", name_of(l, &id))),
            Err(r) => refused(r),
        },
        Act::Burn(front) => {
            if wallet.funds() < crate::books::BURN_PRICE {
                return refused(Refusal::Short { need: crate::books::BURN_PRICE, have: wallet.funds() });
            }
            match l.burn(&front) {
                Ok(events) => {
                    wallet.take(crate::books::BURN_PRICE);
                    (events, None)
                }
                Err(r) => refused(r),
            }
        }
        Act::Take(id) => {
            if !l.is_cleared(&id) {
                return refused(Refusal::NotCleared);
            }
            if presence.hideout.as_deref() != Some(id.as_str()) {
                return said("Go to the hideout first, and take it over there.".into());
            }
            match l.take_over(&id, true, wallet.funds()) {
                Ok(deal) => {
                    wallet.take(deal.clean);
                    (deal.events, None)
                }
                Err(r) => refused(r),
            }
        }
        Act::Pay(officer) => {
            let Some(front) = l.fronts.iter().max_by_key(|f| f.heat).map(|f| f.id.clone()) else {
                return said("No business to pay for yet.".into());
            };
            match l.bribe(officer, &front, PATROL_ID, u32::from(wanted.stars), wallet.funds()) {
                Ok(b) => {
                    wallet.take(b.clean);
                    (b.events, None)
                }
                Err(r) => refused(r),
            }
        }
        Act::Plan { from, to, hours, courier } => match l.plan(&from, &to, &hours, courier) {
            Ok(_) => said(format!("The route from {} to {} is planned.", name_of(l, &from), name_of(l, &to))),
            Err(r) => refused(r),
        },
        Act::Drive(i) => (l.run(i, true, &sight), None),
        Act::Stop(i) => {
            l.unplan(i);
            said("The route is stopped.".into())
        }
    }
}

/// The Books: opening, moving, choosing and going back. Choosing a row does what it says; a row that opens a page only opens it.
#[allow(clippy::too_many_arguments)]
/// At the counter of a business the player owns, with dirty money in the purse: E puts what fits through the books.
fn put_here(
    player: Query<&Body, With<Player>>,
    mut laundering: ResMut<Laundering>,
    mut wallet: ResMut<Wallet>,
    mut wanted: ResMut<Wanted>,
    mut prompt: ResMut<Prompt>,
    mut pressed: ResMut<Pressed>,
    mut notice: MessageWriter<Notice>,
) {
    let Ok(me) = player.single() else { return };
    let me = Vec2::new(me.at.x, me.at.z);
    let l = &mut laundering.0;
    l.dirty = wallet.dirty;
    let Some((id, name, room)) = l
        .fronts
        .iter()
        .find(|f| SHOPS.iter().any(|s| s.id == f.id && s.counter.distance(me) < 3.0))
        .map(|f| (f.id.clone(), f.name.clone(), f.room(l.day).min(l.dirty)))
    else {
        return;
    };
    if room <= 0 {
        return;
    }
    let line = format!("E  PUT {} THROUGH THE BOOKS  ({name})", dollars(room));
    prompt.offer(35, line.clone());
    if !pressed.takes(Action::Interact, &prompt, &line) {
        return;
    }
    match l.wash_from_purse(&id, room) {
        Ok(events) => {
            wallet.dirty = l.dirty;
            settle(&events, l, &mut wallet, &mut wanted, &mut notice);
        }
        Err(r) => {
            wallet.dirty = l.dirty;
            notice.write(Notice { text: r.text(), big: false, answer: true });
        }
    }
}

fn the_books(
    mut opened: MessageReader<AppOpened>,
    mut back: MessageWriter<BackToPhone>,
    mut laundering: ResMut<Laundering>,
    mut screen: ResMut<Screen>,
    mut book: ResMut<Book>,
    presence: Res<Presence>,
    (mut wallet, mut wanted): (ResMut<Wallet>, ResMut<Wanted>),
    mut menu: ResMut<Menu>,
    mut pressed: ResMut<Pressed>,
    (mut play, mut notice): (MessageWriter<PlaySound>, MessageWriter<Notice>),
) {
    if opened.read().any(|a| a.id == APP) && menu.owner.is_empty() {
        *menu = Menu { owner: OWNER.into(), title: "The Books".into(), chosen: 0, ..Menu::default() };
        *screen = Screen::Home;
        pressed.focus = Focus::Menu;
        pressed.just.clear();
    }
    if menu.owner != OWNER {
        return;
    }
    if pressed.now(Action::Back) {
        pressed.just.clear();
        play.write(PlaySound { name: "menu-back".into(), at: None, volume: 0.6, pitch: 1.0 });
        if *screen != Screen::Home {
            *screen = Screen::Home;
            menu.chosen = 0;
        } else {
            *menu = Menu::default();
            pressed.focus = Focus::Game;
            back.write(BackToPhone { id: APP.into() });
            return;
        }
    }
    let l = &mut laundering.0;
    // The purse is the wallet's: the rules see it for the time of this frame, and it is written back after.
    l.dirty = wallet.dirty;
    let list = rows(l, &screen, &presence);
    let n = list.len().max(1);
    let mut chosen = menu.chosen.min(n - 1);
    if pressed.now(Action::Down) || pressed.now(Action::Up) {
        chosen = (chosen + if pressed.now(Action::Down) { 1 } else { n - 1 }) % n;
        play.write(PlaySound { name: "menu-move".into(), at: None, volume: 0.6, pitch: 1.0 });
    }
    if pressed.now(Action::Accept) {
        pressed.just.clear();
        match book.acts.get(chosen).cloned().unwrap_or(Act::Note) {
            Act::Go(next) => {
                *screen = next;
                chosen = 0;
            }
            other => {
                let (events, said) = act(other, l, &mut wallet, &wanted, &presence);
                settle(&events, l, &mut wallet, &mut wanted, &mut notice);
                if let Some(text) = said {
                    notice.write(Notice { text, big: false, answer: false });
                }
            }
        }
    }
    wallet.dirty = l.dirty;
    // The rows are made again after anything was done, so that the page shows what is now true.
    let list = rows(l, &screen, &presence);
    book.acts = list.iter().map(|r| r.3.clone()).collect();
    menu.note = list.get(chosen).map(|r| r.2.clone()).unwrap_or_default();
    // A courier who is not ready yet starts tomorrow: that row is greyed.
    let greyed = |act: &Act| matches!(act, Act::Plan { courier: Some(id), .. } if l.courier(*id).is_some_and(|c| !c.ready(l.day)));
    menu.rows = list.into_iter().map(|(text, right, _, act)| MenuRow { text, right, greyed: greyed(&act) }).collect();
    menu.chosen = chosen.min(menu.rows.len().saturating_sub(1));
}

fn saves(
    mut saving: MessageReader<Saving>,
    mut restored: MessageReader<Restored>,
    mut parts: ResMut<SaveParts>,
    mut laundering: ResMut<Laundering>,
    mut clockwork: ResMut<Clockwork>,
) {
    if saving.read().count() > 0
        && let Ok(v) = serde_json::to_value(&laundering.0)
    {
        parts.0.insert(KEY.into(), v);
    }
    if restored.read().count() > 0 {
        laundering.0 = parts.0.get(KEY).and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        // A run under way counts as delivered; a bag on the ground goes back to its place. The notices of that are not shown.
        laundering.0.restore_bags();
        clockwork.last = None;
    }
}

#[cfg(test)]
mod first_dirty_tests {
    use super::*;

    fn app() -> App {
        let mut app = App::new();
        app.init_resource::<Laundering>().init_resource::<Wallet>().init_resource::<Holdings>().init_resource::<Blips>();
        app.init_resource::<oc_missions::plugin::Desk>();
        app.add_systems(Update, first_dirty);
        app.world_mut().spawn((Player, Body { at: Vec3::new(0.0, 0.0, 0.0), ..default() }));
        app
    }

    fn told(app: &App) -> usize {
        app.world().resource::<oc_missions::plugin::Desk>().phone.inbox.0.iter().filter(|m| m.from == TELLER).count()
    }

    #[test]
    fn the_first_dirty_money_is_told_once_and_marks_a_business_for_sale() {
        let mut app = app();
        app.world_mut().resource_mut::<Wallet>().dirty = 499;
        app.update();
        assert_eq!((told(&app), app.world().resource::<Blips>().0.contains_key(FOR_SALE)), (0, false), "not yet");
        app.world_mut().resource_mut::<Wallet>().dirty = 500;
        app.update();
        assert_eq!(told(&app), 1, "told at $500");
        let message = app.world().resource::<oc_missions::plugin::Desk>().phone.inbox.0[0].text.clone();
        assert_eq!(message, "That money smells. Buy a small business and wash it there. The Barber in Port Wren is for sale.");
        assert!(app.world().resource::<Blips>().0.contains_key(FOR_SALE), "the nearest business for sale has a $");
        // Spent and carried again: not told a second time.
        app.world_mut().resource_mut::<Wallet>().dirty = 0;
        app.update();
        app.world_mut().resource_mut::<Wallet>().dirty = 900;
        app.update();
        assert_eq!(told(&app), 1, "once only");
    }

    #[test]
    fn a_game_loaded_after_the_telling_is_not_told_again() {
        let mut first = app();
        first.world_mut().resource_mut::<Wallet>().dirty = 600;
        first.update();
        let saved = serde_json::to_string(&first.world().resource::<Laundering>().0).unwrap();
        let mut loaded = app();
        loaded.world_mut().insert_resource(Laundering(serde_json::from_str(&saved).unwrap()));
        loaded.world_mut().resource_mut::<Wallet>().dirty = 900;
        loaded.update();
        assert_eq!(told(&loaded), 0, "the loaded game does not get the message again");
        assert!(loaded.world().resource::<Blips>().0.contains_key(FOR_SALE), "but the $ is back on the map after a load");
    }

    #[test]
    fn buying_a_front_takes_the_mark_away() {
        let mut app = app();
        app.world_mut().resource_mut::<Wallet>().dirty = 600;
        app.update();
        app.world_mut().resource_mut::<Holdings>().0.tills.insert("barber".into(), 300);
        app.update();
        assert!(!app.world().resource::<Blips>().0.contains_key(FOR_SALE));
    }
}

#[cfg(test)]
mod put_rows_tests {
    use super::*;

    /// A front of ours (the Volt) with the given dirty money in the purse.
    fn with_front(dirty: i64) -> Laundry {
        let mut l = Laundry::default();
        l.set_fronts(&[crate::fronts::Business { id: "volt".into(), name: "Volt".into(), place: "Port Wren".into(), takings: 2000 }]);
        l.dirty = dirty;
        l
    }

    fn put_page(l: &Laundry) -> Vec<Row> {
        rows(l, &Screen::Put("volt".into()), &Presence::default())
    }

    #[test]
    fn a_put_row_with_too_little_dirty_money_says_so_and_does_nothing() {
        let rows = put_page(&with_front(50));
        assert_eq!(rows[0].3, Act::Note, "$100 is not offered");
        assert!(rows[0].2.starts_with("Not enough dirty money"), "{}", rows[0].2);
        assert_eq!(rows[2].3, Act::Put("volt".into(), 0), "all that fits still works");
    }

    #[test]
    fn an_empty_purse_says_so_on_every_put_row() {
        let rows = put_page(&with_front(0));
        assert!(rows.iter().all(|r| r.3 == Act::Note), "{rows:?}");
        assert_eq!(rows[0].2, "The dirty purse is empty.");
    }

    #[test]
    fn a_full_front_says_no_more_room_today_and_does_nothing() {
        let mut l = with_front(1200);
        let front = l.fronts.iter_mut().find(|f| f.id == "volt").expect("ours");
        front.washed = front.capacity();
        let rows = put_page(&l);
        assert!(rows.iter().all(|r| r.3 == Act::Note), "{rows:?}");
        assert!(rows.iter().all(|r| r.2.starts_with("No more room today")), "{rows:?}");
    }

    #[test]
    fn a_purse_with_enough_money_offers_the_amounts() {
        let rows = put_page(&with_front(1200));
        assert_eq!(rows[0].3, Act::Put("volt".into(), 100));
        assert_eq!(rows[1].3, Act::Put("volt".into(), 500));
        assert_eq!(rows[2].3, Act::Put("volt".into(), 0));
    }
}
