//! Joins the rules to the game through `oc-contract`.

mod cars;
mod counter;
mod estate;
mod keepers;
mod living;
mod parked;
mod pockets;
mod safe;
mod saving;
#[cfg(test)]
mod tests;
mod trial;

pub use cars::{offer, papers};
pub use estate::Holdings;
pub use living::Living;
pub use parked::{Blare, Parked};
pub use pockets::Pockets;
pub use safe::{Ask as SafeAsk, Held as SafeHeld, Safes, Said as SafeSaid, What as SafeWhat};
pub use saving::Disk;

use crate::{
    buildings,
    dialog::{Answer, Dialog},
    garage::{Fleet, GARAGES, Place},
    house::{Does, HOUSES},
    money,
    places::{Bay, flat},
    respray,
    save::Store,
    shops::SHOPS,
    wants,
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::*;

/// Our name in [`Owner`], [`Menu`] and the map marks.
pub const OWNER: &str = "economy";

/// Shops, robbery, cars for sale, garages, the tow lot, parked cars and saves. It may be added before or after the other plugins.
#[derive(Default)]
pub struct EconomyPlugin {
    /// Where the saves go; `None` is the user's normal data folder.
    pub saves: Option<Store>,
}

/// Turn off to let somebody else park the cars at the kerbs.
#[derive(Resource, Clone, Copy, Debug)]
pub struct ParkCars(pub bool);

impl Plugin for EconomyPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<wants::Blocks>()
            .add_message::<wants::ClearWanted>()
            .add_message::<wants::Fix>()
            .add_message::<wants::Workshop>()
            .add_message::<wants::Registered>()
            .add_message::<wants::SetClock>()
            .add_message::<wants::Witnessed>()
            .add_message::<wants::SaveSlot>()
            .add_message::<wants::LayAside>()
            .add_message::<wants::FetchCar>()
            .add_message::<wants::CarFetched>()
            .add_message::<safe::Ask>()
            .add_message::<safe::Said>()
            .init_resource::<safe::Safes>()
            .add_message::<wants::Dress>()
            .add_message::<wants::Cabinet>()
            .add_message::<wants::Eats>()
            .init_resource::<wants::Dark>()
            .init_resource::<wants::Table>()
            .init_resource::<Living>()
            .init_resource::<Pockets>()
            .init_resource::<wants::Masked>()
            .insert_resource(Wallet { cash: money::STARTING_CASH, ..default() })
            .insert_resource(ParkCars(true))
            .insert_resource(saving::Disk::new(self.saves.clone().unwrap_or_else(Store::usual)))
            .init_resource::<SaveParts>()
            .init_resource::<Garaged>()
            .init_resource::<Holdings>()
            .init_resource::<wants::FreshFood>()
            .add_message::<wants::StoreFood>()
            .init_resource::<estate::Round>()
            .init_resource::<wants::StoryEnd>()
            .init_resource::<wants::Stalls>()
            .init_resource::<wants::GunParts>()
            .init_resource::<wants::Boot>()
            .init_resource::<wants::Looked>()
            .add_message::<wants::Sold>()
            .add_message::<wants::Ring>()
            .add_message::<wants::LiftSold>()
            .add_message::<wants::Fenced>()
            .init_resource::<wants::Fence>()
            .init_resource::<wants::Ajar>()
            .init_resource::<wants::Lift>()
            .init_resource::<wants::BackRooms>()
            .init_resource::<wants::Covered>()
            .add_message::<wants::Takings>()
            .add_message::<wants::SafeOpened>()
            .init_resource::<wants::Rebate>()
            .init_resource::<Desk>()
            .init_resource::<Ferry>()
            .init_resource::<cars::Lot>()
            .init_resource::<cars::Shutters>()
            .init_resource::<cars::Bays>()
            .init_resource::<keepers::Staff>()
            .init_resource::<parked::Kerbs>()
            .add_systems(
                Update,
                (
                    // A save is written before anything else happens in its frame, and a loaded one is in place for the rest.
                    (saving::run, estate::restore, pockets::restore, build, estate::marks, estate::days.run_if(not(oc_net::seam::guest)))
                        .chain(),
                    counter::keys,
                    counter::open,
                    (pockets::shelves, pockets::eats, pockets::walks_out).chain(),
                    (estate::doors, safe::doors, living::things).chain(),
                    cars::bays,
                    (counter::trade, cars::deal, estate::deals, safe::deals, living::chosen).chain(),
                    (safe::said, safe::refresh, safe::models, safe::sale_marks).chain(),
                    (counter::show, counter::lays_out).chain(),
                    cars::fleet,
                    cars::fetch,
                    estate::aircraft,
                    (cars::lot, cars::wear, cars::straight, trial::offer, trial::drive, trial::back).chain(),
                    (cars::shutters, living::leaves).chain(),
                    cars::leave,
                    keepers::staff,
                    keepers::stickups,
                    parked::park,
                    parked::blare,
                )
                    .chain()
                    .in_set(Phase::Think)
                    .run_if(resource_exists::<Town>),
            )
            .add_systems(
                Update,
                ((pay, from_account).chain(), estate::save, pockets::save, saving::watch, parked::broken_into, cars::taken, cars::yours)
                    .in_set(Phase::React),
            )
            .add_systems(Update, living::live.after(Phase::Think).before(Phase::Move).run_if(resource_exists::<Town>))
            // These run while the game is paused, too.
            .add_systems(Update, (saving::requests, counter::slots).chain().in_set(Phase::Show))
            .add_systems(Last, saving::leave);
    }
}

/// The player's own cars, and which of them have a body in the world now.
#[derive(Resource, Default)]
pub struct Garaged {
    pub fleet: Fleet,
    out: std::collections::HashSet<u32>,
    /// Somebody else left these at the kerb for him: they are not towed for that. Until he drives them.
    brought: std::collections::HashSet<u32>,
    /// The names of the last ones that were wrecked, and are his no more.
    wrecks: Vec<String>,
}
impl Garaged {
    /// The names of the last cars he has lost for good, the newest last.
    pub fn wrecks(&self) -> &[String] {
        &self.wrecks
    }
    /// Somebody gave him this car: from now on it is his like one he bought. The answer goes onto the car, and the car to [`OWNER`].
    pub fn give(&mut self, v: &Vehicle, at: Vec3, yaw: f32) -> Mine {
        let id = self.fleet.add(&v.model, v.paint, v.shape, Place::Street { at, yaw });
        self.out.insert(id);
        Mine(id)
    }
}

/// This car is number N of the player's own.
#[derive(Component, Clone, Copy, Debug)]
pub struct Mine(pub u32);
/// On those of his cars that he bought or had registered. One he stole and keeps is not among them. Written by this crate.
#[derive(Component, Clone, Copy, Debug)]
pub struct Yours;
/// A car on the dealer's stand N.
#[derive(Component, Clone, Copy, Debug)]
pub struct OnStand(pub usize);
/// To be removed as soon as nobody sits in it and it is ours.
#[derive(Component, Clone, Copy, Debug)]
struct Doomed;
/// Ours, but nothing holds it: removed when it is empty and far away.
#[derive(Component, Clone, Copy, Debug)]
struct Loose;
/// He has sold it to the dealer, who does not buy it twice. It stands in the bay until he has turned his back on it.
#[derive(Component, Clone, Copy, Debug)]
struct Sold;

/// Takes the player out of a car and puts him somewhere, which needs more than one frame.
#[derive(Resource, Default)]
struct Ferry {
    to: Option<(Vec3, f32)>,
    /// How many frames ago he was asked to get out.
    asked: Option<u8>,
}
impl Ferry {
    fn send(&mut self, at: Vec3, yaw: f32) {
        *self = Ferry { to: Some((at, yaw)), asked: None };
    }
    fn busy(&self) -> bool {
        self.to.is_some()
    }
}

/// What a menu of ours is about.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Counter {
    /// Index into [`SHOPS`].
    Shop(usize),
    Respray(Entity),
    Sell(Entity),
    /// The door of one of the homes: index into [`HOMES`](crate::estate::HOMES).
    Home(usize),
    /// The money box of one of the homes, by its id.
    Safe(&'static str),
    /// A thing in one of the [`HOUSES`].
    Thing(usize, Does),
    /// The lift on the roof of the tower.
    Roof,
    /// The save slots.
    Slots {
        load: bool,
    },
}

/// The menu that is open.
#[derive(Resource, Default)]
struct Desk {
    open: Option<(Counter, Dialog)>,
    /// A row bought this frame, for the system that deals with it.
    bought: Option<(Counter, String)>,
    /// What is bought in the gun shop goes into the boot.
    to_car: bool,
    /// Closed this frame: the same key press must not open it again.
    just_shut: bool,
}
impl Desk {
    fn show(&mut self, what: Counter, dialog: Dialog, menu: &mut Menu, pressed: &mut Pressed) {
        draw(&dialog, 0, menu);
        self.open = Some((what, dialog));
        // Over a paused game it stays paused.
        if pressed.focus == Focus::Game {
            pressed.focus = Focus::Menu;
        }
        // The press that opened it chooses nothing.
        pressed.just.clear();
    }
    fn shut(&mut self, menu: &mut Menu, pressed: &mut Pressed) {
        self.open = None;
        self.just_shut = true;
        if menu.owner == OWNER {
            *menu = Menu::default();
            pressed.focus = Focus::Game;
        }
    }
    /// Moves, asks, buys or shuts by the keys of this frame.
    fn drive(&mut self, menu: &mut Menu, pressed: &mut Pressed, cash: i64, sound: &mut MessageWriter<PlaySound>) {
        let Some((what, dialog)) = &mut self.open else { return };
        dialog.point(menu.chosen);
        let step = pressed.now(Action::Down) as i32 - pressed.now(Action::Up) as i32;
        let answer = if pressed.now(Action::Back) {
            dialog.back()
        } else if pressed.now(Action::Accept) {
            dialog.accept(cash)
        } else {
            dialog.step(step)
        };
        let name = match &answer {
            Answer::Nothing => return,
            Answer::Moved => "menu-move",
            Answer::Confirm => "menu-choose",
            Answer::Refused => "menu-denied",
            Answer::Buy(_) => "menu-yes",
            Answer::Closed => "menu-back",
        };
        sound.write(PlaySound { name: name.into(), at: None, volume: 0.6, pitch: 1.0 });
        match answer {
            Answer::Buy(id) => self.bought = Some((*what, id)),
            Answer::Closed => self.shut(menu, pressed),
            _ => {}
        }
    }
}

fn draw(dialog: &Dialog, cash: i64, menu: &mut Menu) {
    menu.owner = OWNER.into();
    menu.title.clone_from(&dialog.title);
    menu.rows.clear();
    menu.rows.extend(dialog.rows().iter().map(|r| MenuRow { text: r.label.clone(), right: r.price_text(), greyed: r.why(cash).is_some() }));
    menu.chosen = dialog.index();
    menu.note = dialog.note();
}

/// The player, as this crate sees him.
type Hero = (Entity, &'static Body, &'static Person, &'static Health, Option<&'static Seated>, Has<Dead>);

/// The small things nearly every system says.
#[derive(SystemParam)]
struct Out<'w> {
    notice: MessageWriter<'w, Notice>,
    sound: MessageWriter<'w, PlaySound>,
}
impl Out<'_> {
    fn note(&mut self, text: impl Into<String>, big: bool) {
        self.notice.write(Notice { text: text.into(), big, answer: false });
    }
    /// What came of something the player just did.
    fn answer(&mut self, text: impl Into<String>, big: bool) {
        self.notice.write(Notice { text: text.into(), big, answer: true });
    }
    fn play(&mut self, name: &str, at: Vec3) {
        self.sound.write(PlaySound { name: name.into(), at: Some(at), volume: 1.0, pitch: 1.0 });
    }
}

/// The height of the ground at a point, on pavements too.
fn ground(town: &Town, p: Vec2) -> f32 {
    town.solids.ground(p, 1.0, 0.0)
}
fn grounded(town: &Town, p: Vec2) -> Vec3 {
    Vec3::new(p.x, ground(town, p), p.y)
}

/// Sets up what stands on empty ground, and the marks on the map.
fn build(town: Res<Town>, mut done: Local<bool>, mut blocks: MessageWriter<wants::Blocks>, mut blips: ResMut<Blips>) {
    if std::mem::replace(&mut *done, true) {
        return;
    }
    for (key, list) in buildings::all(|p| ground(&town, p)) {
        blocks.write(wants::Blocks { key: format!("{OWNER}/{key}"), blocks: list });
    }
    for g in &GARAGES {
        let list = buildings::shutter(g, ground(&town, g.point(0.0, 1.0)), 0.0);
        blocks.write(wants::Blocks { key: format!("{OWNER}/shutter/{}", g.id), blocks: list });
    }
    for h in HOUSES.iter().filter(|h| h.built.is_some()) {
        blocks.write(wants::Blocks { key: living::leaf_key(h), blocks: h.door(0.0) });
    }
    let mut mark = |key: &str, p: Vec2, icon| {
        blips.0.insert(format!("{OWNER}/{key}"), Blip { at: grounded(&town, p), icon, far: false });
    };
    for shop in &SHOPS {
        if crate::estate::serves(shop) && !shop.kind.is_stall() {
            mark(shop.id, shop.counter, BlipIcon::Shop);
        }
    }
    for works in respray::all() {
        mark(works.key, works.bay.at, BlipIcon::Shop);
    }
    for g in GARAGES.iter().filter(|g| !g.with_home) {
        mark(g.id, g.door, BlipIcon::Garage);
    }
}

/// The only place where other systems' money comes and goes.
fn pay(mut asked: MessageReader<Pay>, mut wallet: ResMut<Wallet>, mut out: Out) {
    for p in asked.read() {
        let before = wallet.funds();
        if p.amount < 0 {
            wallet.take(-p.amount);
        } else {
            wallet.cash = money::pay(wallet.cash, p.amount);
        }
        let change = wallet.funds() - before;
        if change != 0 && !p.why.is_empty() {
            let sign = if change > 0 { "+" } else { "" };
            out.note(format!("{sign}{} · {}", money::dollars(change), p.why), false);
        }
    }
}

/// Says it when the account paid, whoever took the money.
fn from_account(mut wallet: ResMut<Wallet>, mut out: Out) {
    if wallet.drawn > 0 {
        let paid = std::mem::take(&mut wallet.drawn);
        out.note(format!("{} from your account · {} left", money::dollars(paid), money::dollars(wallet.account)), false);
    }
}

/// The car the player drives, when it stands or rolls in a bay.
fn driven_in(bay: &Bay, body: &Body) -> bool {
    bay.holds(flat(body.at))
}
