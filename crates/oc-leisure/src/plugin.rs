//! Lends the games the player's keys, camera, purse and hands, and puts them into the city.
//!
//! While a game runs the keys are its own ([`Focus::Play`]): the city goes on, but nobody else hears the player. It ends with the
//! same key that began it, and by itself when the player is hurt, wanted, carried off, or somebody opens a menu.
//!
//! Cost: far from every place only the distances to ten points are looked at. A game costs its own small step; at most
//! [`MOST_PROPS`] things are drawn, and the cabinet's picture is painted thirty times a second only while it is played.

mod app;
mod courier;
mod darts;
mod games;
mod keepers;
mod mugs;
mod pool;
mod sea;
mod stall;
mod tables;
mod tennis;
#[cfg(test)]
mod tests;

use crate::{
    Chance, ahead, arcade, build, courier as parcels,
    fish::{self, Bait, Fishing, RODS, SPECIES, Spot, Waters},
    flat,
    golf::{self, Golf},
    hoops::{self, Hoops},
    lights::{self, Lights},
    places::{self, CABINETS, Fun, PIERS, PLAYS},
    range::{self, Range, STAND},
    records::{Book, ORDER, Order},
    tennis as rules,
    toss::{self, Toss},
    wants::{
        self, AppShut, Blocks, Courts, FriendGoes, Hips, Laden, Lamps, MarkMap, Match, Mate, OnPhone, OpenApp, Partner, Picture, Playing,
        Prop,
    },
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::*;
use std::f32::consts::{FRAC_PI_2, PI};

/// Our key among the owners, menus and saves.
pub const OWNER: &str = "leisure";
/// Prompts of ours are over shop counters and below missions.
const RANK: u8 = 18;
/// Just over the boat's own "get off".
const BOAT_RANK: u8 = 6;
/// The boat with a sail: ahead and back are its sheet.
const SLOOP: &str = "tern_sloop";
pub const BAIT: i64 = 2;
pub const COIN: i64 = 1;
pub const FEE: i64 = 5;
/// What each of the two puts down for a game of pool.
pub const STAKE: i64 = 10;
/// Within this of the park or the range its moving things are shown.
const SEEN: f32 = 150.0;
pub const MOST_PROPS: usize = 96;

pub struct LeisurePlugin;
impl Plugin for LeisurePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Blocks>()
            .add_message::<OpenApp>()
            .add_message::<AppShut>()
            .add_message::<MarkMap>()
            .add_message::<wants::Parcel>()
            .add_message::<wants::Friendly>()
            .init_resource::<wants::Friend>()
            .init_resource::<wants::Helps>()
            .init_resource::<wants::FriendGoes>()
            .init_resource::<wants::Doors>()
            .init_resource::<wants::Arms>()
            .init_resource::<wants::Fade>()
            .init_resource::<wants::Errand>()
            .init_resource::<OnPhone>()
            .init_resource::<Lamps>()
            .init_resource::<Playing>()
            .init_resource::<Laden>()
            .init_resource::<Hips>()
            .init_resource::<Courts>()
            .init_resource::<Match>()
            .init_resource::<Partner>()
            .init_resource::<Leisure>()
            .add_systems(Update, hold.after(Phase::Input).before(Phase::Think))
            .add_systems(
                Update,
                (settle, keepers::work, app::serve, courier::run, offer, sea::tow, stall::serve, games::play, mugs::drink, sea::show)
                    .chain()
                    .in_set(Phase::Think)
                    .run_if(resource_exists::<Town>),
            )
            .add_systems(Update, stand.after(Phase::Think).before(Phase::Move).run_if(resource_exists::<Town>))
            .add_systems(Update, (props, lamps, marks, sea::marks, app::on_phone).in_set(Phase::React).run_if(resource_exists::<Town>))
            // Saving also happens while the game is paused.
            .add_systems(Update, (save, seen).chain().in_set(Phase::Show));
    }
}

pub(crate) enum Game {
    Fish(Fishing),
    /// A pot goes down or comes up.
    Pot(sea::Work),
    Hoops(Hoops),
    Toss(Toss),
    /// And who plays along.
    Golf(Golf, Option<Box<golf::Rival>>),
    Range(Range),
    Lights(Lights),
    /// Which cabinet, and what runs in it.
    Arcade(usize, Box<dyn arcade::Cabinet>),
    Tennis(Box<tennis::Set>),
    Pool(Box<pool::Table>),
    Darts(Box<darts::Match>),
    Table(Box<tables::Seat>),
    Mugs(Box<mugs::Bench>),
}

/// A game that runs.
pub(crate) struct Session {
    pub game: Game,
    /// Where it began.
    start: Vec3,
    boat: Option<Entity>,
    /// Turn the view first: the way, how far up, and the seconds left for it.
    face: Option<(f32, f32, f32)>,
    /// Where the player should stand, and the way they look.
    spot: Option<(Vec2, f32)>,
    /// The way somebody in a boat has turned on their seat.
    faces: Option<f32>,
    /// Seconds they have been on the way there.
    waited: f32,
    /// Seconds into a cut to the next hole, while one goes on: see `golf`.
    cut: Option<f32>,
    /// Seconds the other player has been at it.
    idle: f32,
    /// What the player's body does.
    pose: Act,
    word: Word,
    /// What came of the whole game.
    result: Option<String>,
    /// When that was, on `time`.
    ended: f32,
    /// The best result before this game.
    best: Option<u32>,
    time: f32,
    /// Seconds since the last throw, stroke or shot.
    since: f32,
    /// Until the reel clicks or the picture is painted again.
    tick: f32,
    sway: Vec2,
    painted: u32,
    /// The last fish went into the box.
    kept: bool,
}
impl Session {
    fn new(game: Game, start: Vec3, boat: Option<Entity>) -> Session {
        Session {
            game,
            start,
            boat,
            face: None,
            spot: None,
            faces: None,
            waited: 0.0,
            cut: None,
            idle: 0.0,
            pose: Act::Move,
            word: Word::default(),
            result: None,
            ended: 0.0,
            best: None,
            time: 0.0,
            since: 9.0,
            tick: 0.0,
            sway: Vec2::ZERO,
            painted: 0,
            kept: false,
        }
    }
}

/// A word on what just happened, and how long it still shows.
#[derive(Default)]
struct Word {
    text: String,
    left: f32,
}
impl Word {
    fn say(&mut self, text: impl Into<String>) {
        (self.text, self.left) = (text.into(), 2.2);
    }
}

/// The pavement's height at our places, before anything of ours stood there.
#[derive(Clone, Copy, Default)]
struct Floors {
    golf: f32,
    arcade: f32,
    court: f32,
    toss: f32,
    pool: f32,
    tables: f32,
    range: f32,
}

#[derive(Resource)]
pub struct Leisure {
    pub book: Book,
    pub(crate) session: Option<Session>,
    chance: Chance,
    floors: Floors,
    /// Everything of ours that moves or shines, as of this frame.
    scene: Vec<(Prop, Transform)>,
    posts: [keepers::Post; places::KEEPERS.len()],
    /// Which of the keepers plays against the player, and where they go for it.
    rival: Option<(usize, pool::Goal)>,
    /// The player's friend, while the game that runs is against them.
    mate: Option<Mate>,
    /// The fish buyer's menu is open, with its last word.
    desk: Option<stall::Desk>,
    /// The page on the phone.
    app: Option<app::App>,
    /// The trawler's net, while it is not on deck.
    pub(crate) towed: Option<sea::Towed>,
    /// The prompt we asked for in this frame, and whether the last one was the one on the screen.
    offered: String,
    shown: bool,
    /// The act we last put on the player.
    posed: Option<Act>,
    /// The cabinet's last picture.
    picture: Option<Picture>,
    /// A drink that somebody owes the player: what it does for their health.
    drink: f32,
    /// The parcel on its way, and the shop the last one went to.
    pub(crate) run: Option<parcels::Run>,
    sent: String,
}
impl Default for Leisure {
    fn default() -> Self {
        Leisure {
            book: Book::default(),
            session: None,
            chance: Chance(0x1e15_07e5),
            floors: Floors::default(),
            scene: Vec::with_capacity(MOST_PROPS),
            posts: Default::default(),
            rival: None,
            mate: None,
            desk: None,
            app: None,
            towed: None,
            offered: String::new(),
            shown: false,
            posed: None,
            picture: None,
            drink: 0.0,
            run: None,
            sent: String::new(),
        }
    }
}
impl Leisure {
    fn show(&mut self, prop: Prop, at: Transform) {
        if self.scene.len() < MOST_PROPS {
            self.scene.push((prop, at));
        }
    }
    fn ask(&mut self, prompt: &mut Prompt, rank: u8, text: impl Into<String>) {
        self.offered = text.into();
        prompt.offer(rank, self.offered.as_str());
    }
}

/// Whether the player could read our prompt. Only then its key is ours: somebody more urgent may ask after us.
fn seen(mut l: ResMut<Leisure>, prompt: Res<Prompt>) {
    if l.shown || !l.offered.is_empty() {
        l.shown = !l.offered.is_empty() && prompt.text == l.offered;
        l.offered.clear();
    }
}

/// The player, for everything here.
type Hero = (Entity, &'static Body, &'static Act, Option<&'static Seated>, Has<Dead>);

#[derive(SystemParam)]
struct Out<'w> {
    pay: MessageWriter<'w, Pay>,
    notice: MessageWriter<'w, Notice>,
    sound: MessageWriter<'w, PlaySound>,
    effect: MessageWriter<'w, Effect>,
    teleport: MessageWriter<'w, Teleport>,
    friendly: MessageWriter<'w, wants::Friendly>,
    fade: ResMut<'w, wants::Fade>,
}
impl Out<'_> {
    /// A game against a friend is over, and nobody pays: what is said of it.
    fn friendly(&mut self, mate: &Mate, won: bool) -> String {
        self.friendly.write(wants::Friendly { won });
        self.tell(if won { "won" } else { "lost" }, 0.6, 1.0);
        if won { "You win.".into() } else { format!("{} wins.", mate.name) }
    }
    fn play(&mut self, name: &str, at: Vec3, volume: f32, pitch: f32) {
        self.sound.write(PlaySound { name: name.into(), at: Some(at), volume, pitch });
    }
    /// In the player's head.
    fn tell(&mut self, name: &str, volume: f32, pitch: f32) {
        self.sound.write(PlaySound { name: name.into(), at: None, volume, pitch });
    }
    fn pay(&mut self, amount: i64, why: &str) {
        if amount != 0 {
            self.pay.write(Pay { amount, why: why.into() });
        }
    }
    fn note(&mut self, text: impl Into<String>) {
        self.notice.write(Notice { text: text.into(), big: false, answer: true });
    }
}

fn ground(town: &Town, p: Vec2) -> f32 {
    town.solids.ground(p, 1.2, 0.05)
}
/// On the ground's plane, at a height.
fn over(p: Vec2, y: f32) -> Vec3 {
    Vec3::new(p.x, y, p.y)
}
fn caught(act: &Act) -> bool {
    matches!(act, Act::HandsUp | Act::Cuffed | Act::Limp)
}

/// The keys belong to the running game, after a pause as before it. A menu of somebody else ends the game.
fn hold(mut pressed: ResMut<Pressed>, menu: Res<Menu>, mut l: ResMut<Leisure>, mut ours: Local<bool>, mut fade: ResMut<wants::Fade>) {
    if l.session.is_none() && !*ours {
        return;
    }
    let free = menu.owner.is_empty();
    match pressed.focus {
        // The HUD's pause page is open.
        Focus::Paused => return,
        Focus::Game | Focus::Play if free => {}
        _ => {
            l.session = None;
            fade.set_if_neq(wants::Fade(0.0));
        }
    }
    if l.session.is_some() {
        (pressed.focus, *ours) = (Focus::Play, true);
    } else if std::mem::take(&mut *ours) && pressed.focus == Focus::Play {
        pressed.focus = if free { Focus::Game } else { Focus::Menu };
        pressed.just.clear();
    }
}

/// A new city gets its park, range, stall and signs.
fn settle(mut l: ResMut<Leisure>, town: Res<Town>, mut blocks: MessageWriter<Blocks>) {
    if !town.is_changed() {
        return;
    }
    let floor = |p: Vec2| ground(&town, p);
    // The same points as in `build::all`.
    l.floors = Floors {
        golf: floor(golf::COURSE),
        arcade: floor(places::ARCADE),
        court: floor(places::COURT),
        toss: floor(toss::STAND),
        pool: floor(places::POOL),
        tables: floor(places::TABLES_AT),
        range: floor(Vec2::new(STAND.x, STAND.z)),
    };
    l.session = None;
    for (key, built) in build::all(floor) {
        blocks.write(Blocks { key, blocks: built });
    }
}

type Boats<'w, 's> = Query<'w, 's, (&'static Body, &'static OffRoad, &'static Vehicle), Without<Player>>;

/// Tells what one can do here, and begins it.
fn offer(
    mut l: ResMut<Leisure>,
    (mut pressed, mut prompt, mut menu): (ResMut<Pressed>, ResMut<Prompt>, ResMut<Menu>),
    (town, wallet, wanted, clock): (Res<Town>, Res<Wallet>, Res<Wanted>, Res<Clock>),
    (held, laden, courts, friend, helps): (Res<Held>, Res<Laden>, Res<Courts>, Res<wants::Friend>, Res<wants::Helps>),
    (player, view): (Query<Hero, With<Player>>, Res<View>),
    boats: Boats,
    mut out: Out,
) {
    if l.book.helped != helps.0 {
        l.book.helped = helps.0;
    }
    if !l.offered.is_empty()
        || l.session.is_some()
        || l.desk.is_some()
        || l.app.is_some()
        || pressed.focus != Focus::Game
        || !menu.owner.is_empty()
        || held.aiming
        || laden.0
    {
        return;
    }
    let Ok((_, body, act, seated, dead)) = player.single() else { return };
    if dead || caught(act) {
        return;
    }
    if let Some(seated) = seated {
        let Ok((boat, OffRoad::Boat, vehicle)) = boats.get(seated.car) else { return };
        let calm = seated.seat == 0 && boat.velocity.length() < 1.5 && wanted.stars == 0;
        let pot = l.pot_near(flat(body.at));
        let any = l.book.rod || l.book.pots > 0 || pot.is_some();
        if !any || l.towed.is_some() || !calm || places::water(&town.solids, flat(boat.at)).is_none() {
            return;
        }
        let lake = places::in_lake(flat(boat.at));
        // An empty pot is left where it is as long as there is a rod.
        let pot = pot.filter(|i| !l.book.rod || l.book.set[*i].holds(crate::sea::hours(clock.day, clock.hour)) > 0);
        if pot.is_some() || !l.book.rod {
            if pot.is_none() && (lake || l.book.pots == 0) {
                return;
            }
            let text = pot.map_or("SET A POT".into(), |i| l.pot_hint(i, &clock));
            l.ask(&mut prompt, BOAT_RANK, format!("{{reload}}  {text} · {{enter}}  GET OFF"));
            if l.shown && pressed.now(Action::Reload) {
                let work = match pot {
                    Some(i) => Some(l.haul(i, &town, &clock, &mut out)),
                    None => l.sink(body.at, crate::yaw_of(flat(view.forward)), &town, &clock, true, None),
                };
                match work {
                    Some(work) => {
                        l.session = Some(Session::new(Game::Pot(work), body.at, Some(seated.car)));
                        begin(&mut pressed);
                    }
                    None => out.note("A pot needs open water, away from the others"),
                }
            }
            return;
        }
        let sheet = if vehicle.model == SLOOP { " · UP AND DOWN: SAIL" } else { "" };
        l.ask(&mut prompt, BOAT_RANK, format!("{{reload}}  FISH · {{enter}}  GET OFF{sheet}"));
        if l.shown && pressed.now(Action::Reload) {
            let waters = if lake { Waters::Lake } else { Waters::Bay };
            l.session =
                Some(Session::new(Game::Fish(Fishing::new(Spot { waters, pier: None }, l.book.tackle())), body.at, Some(seated.car)));
            begin(&mut pressed);
        }
        return;
    }

    let court = courts.0.iter().find(|c| c.holds(body.at));
    let Some(fun) = places::near(body.at).map(|n| n.0).or(court.map(|c| Fun::Tennis(c.id))) else { return };
    // The same against a friend, who wants no money.
    let versus = friend.0.and_then(|m| Some((m, fun.for_two()?)));
    let court = court.filter(|_| matches!(fun, Fun::Tennis(_)));
    let mut set = court.and_then(|c| tennis::Set::new(c, body.at, l.level(), None));
    let nobody = matches!(fun, Fun::Tennis(_)) && set.is_none();
    if nobody && versus.is_none() {
        l.ask(&mut prompt, RANK, "Nobody to play with now");
        return;
    }
    if wanted.stars > 0 {
        l.ask(&mut prompt, RANK, "Not with the police after you");
        return;
    }
    let staffed = !nobody && l.staffed(fun);
    if !staffed && versus.is_none() {
        l.ask(&mut prompt, RANK, "Nobody is here");
        return;
    }
    let mut text = if staffed { l.tells(fun) } else { String::new() };
    if let Some((mate, _)) = versus {
        let name = mate.name.to_uppercase();
        text += &if staffed { format!(" · {{reload}}  AGAINST {name}") } else { format!("{{reload}}  PLAY AGAINST {name}") };
    }
    let pot = l.pot_near(flat(body.at)).filter(|_| matches!(fun, Fun::Pier(_)));
    if let Some(i) = pot {
        text += &format!(" · {{reload}}  {}", l.pot_hint(i, &clock));
    }
    l.ask(&mut prompt, RANK, text);
    if let (Some(i), Fun::Pier(pier)) = (pot, fun)
        && l.shown
        && pressed.now(Action::Reload)
    {
        let mut s = Session::new(Game::Pot(l.haul(i, &town, &clock, &mut out)), body.at, None);
        s.spot = Some((flat(PIERS[pier].at), PIERS[pier].yaw));
        l.session = Some(s);
        begin(&mut pressed);
        return;
    }
    let mate = versus.filter(|_| pressed.now(Action::Reload));
    if !l.shown || mate.is_none() && !(staffed && pressed.now(Action::Interact)) {
        return;
    }
    l.mate = mate.map(|m| m.0);
    let fun = mate.map_or(fun, |m| m.1);
    if let (Some((mate, _)), Some(court)) = (mate, court) {
        set = tennis::Set::new(court, body.at, l.level(), Some(mate.who));
    }
    if fun == Fun::Stall {
        l.desk = Some(stall::Desk::default());
        (menu.owner, pressed.focus) = (OWNER.into(), Focus::Menu);
        pressed.just.clear();
        return;
    }
    let price = l.price(fun);
    if wallet.funds() < price {
        out.note(format!("You need ${price}"));
        out.tell("menu-denied", 0.6, 1.0);
        return;
    }
    out.pay(-price, why(fun));
    let face = set.as_ref().map(tennis::Set::view);
    let game = set.map_or_else(|| l.fresh(fun), |set| Game::Tennis(Box::new(set)));
    let mut s = Session::new(game, body.at, None);
    match fun {
        Fun::Hoops => s.face = Some((crate::yaw_of(flat(hoops::RIM) - hoops::SPOTS[0]), 0.0, 1.2)),
        Fun::Arcade(i) => s.spot = Some((CABINETS[i] + Vec2::Y * PLAYS, PI)),
        Fun::Range => {
            s.spot = Some((Vec2::new(STAND.x, STAND.z), PI));
            s.face = Some((PI, 0.0, 1.5));
        }
        Fun::Lights => {
            s.spot = Some((Vec2::new(lights::STAND.x, lights::STAND.z), PI));
            s.face = Some((crate::yaw_of(Vec2::new(STAND.x - lights::STAND.x, -16.0)), 0.0, 1.5));
        }
        Fun::HoopsDuel => s.face = Some((crate::yaw_of(flat(hoops::RIM) - hoops::SPOTS[0]), 0.0, 1.2)),
        Fun::Toss => {
            s.spot = Some((toss::STAND, PI));
            s.face = Some((PI, -0.1, 1.2));
        }
        Fun::Golf | Fun::GolfDuel => {
            s.face = Some(games::TEE_VIEW);
            s.waited = games::WALK;
        }
        Fun::Pier(i) => {
            s.spot = Some((flat(PIERS[i].at), PIERS[i].yaw));
            s.face = Some((PIERS[i].yaw, -0.12, 1.2));
        }
        Fun::Tennis(_) => s.face = face,
        Fun::Pool => s.face = Some(pool::VIEW),
        Fun::Darts => s.face = Some(l.first_look()),
        Fun::Table(i) => {
            s.spot = Some((places::TABLES[i] + places::PLAYER, PI));
            s.face = Some(tables::view(i));
        }
        Fun::Mugs => {
            s.spot = Some((places::MUGS + Vec2::Y * places::MUGS_END, PI));
            s.face = Some(mugs::view(false));
        }
        Fun::Stall => {}
    }
    l.session = Some(s);
    begin(&mut pressed);
}

fn begin(pressed: &mut Pressed) {
    pressed.focus = Focus::Play;
    pressed.just.clear();
}

fn why(fun: Fun) -> &'static str {
    match fun {
        Fun::Hoops | Fun::HoopsDuel => "Basketball",
        Fun::Toss => "Crates",
        Fun::Arcade(_) => "Arcade",
        Fun::Range | Fun::Lights => "Air-gun range",
        Fun::Golf | Fun::GolfDuel => "Mini golf",
        Fun::Pier(_) => "Bait and a lent rod",
        Fun::Stall => "Fish",
        Fun::Tennis(_) => "Tennis",
        Fun::Pool => "Pool",
        Fun::Darts => "Darts",
        Fun::Table(_) => "The highest card",
        Fun::Mugs => "Mug on the table",
    }
}

impl Leisure {
    fn price(&self, fun: Fun) -> i64 {
        match fun {
            _ if self.mate.is_some() => 0,
            Fun::Arcade(_) => COIN,
            Fun::Range | Fun::Golf | Fun::GolfDuel | Fun::Darts | Fun::Table(2) => FEE,
            Fun::Pool => STAKE,
            Fun::Pier(_) if !self.book.rod => BAIT,
            _ => 0,
        }
    }
    fn fresh(&mut self, fun: Fun) -> Game {
        match fun {
            // A set of tennis is made where its court is known.
            Fun::Hoops | Fun::Stall | Fun::Tennis(_) => Game::Hoops(Hoops::default()),
            Fun::Arcade(i) => Game::Arcade(i, (arcade::TITLES[i].new)(self.chance.roll().into())),
            Fun::Range => Game::Range(Range::default()),
            Fun::Lights => Game::Lights(Lights::new(&mut self.chance)),
            Fun::HoopsDuel => Game::Hoops(Hoops::duel(0.35 + 0.5 * self.against(1, self.wins("hoops-duel")))),
            Fun::Toss => Game::Toss(Toss::new(&mut self.chance)),
            Fun::Golf => Game::Golf(Golf::default(), None),
            Fun::GolfDuel => {
                Game::Golf(Golf::default(), Some(Box::new(golf::Rival::new(0.1 + 0.8 * self.against(2, self.wins("golf-duel"))))))
            }
            Fun::Pool => {
                let skill = self.skill();
                Game::Pool(Box::new(pool::Table::new(&mut self.chance, skill)))
            }
            Fun::Darts => Game::Darts(Box::new(darts::Match::new(self.darts_skill()))),
            Fun::Table(i) => {
                let skill = self.against(3, tables::skill(self.book.best(tables::GAMES[i].0).unwrap_or(0)));
                Game::Table(Box::new(tables::Seat::new(i, skill, &mut self.chance)))
            }
            Fun::Mugs => Game::Mugs(Box::new(mugs::Bench::new(0.1 + 0.8 * self.against(3, self.wins("mugs"))))),
            Fun::Pier(i) => Game::Fish(Fishing::new(Spot { waters: PIERS[i].waters, pier: Some(i) }, self.book.tackle())),
        }
    }
    /// How good the other one is: a friend as they are, by the kind of game, or the regular as good as the player made them.
    fn against(&self, kind: usize, regular: f32) -> f32 {
        self.mate.map_or(regular, |m| m.skill[kind])
    }
    /// How far the player has come against somebody, from 0 to 1.
    fn wins(&self, game: &str) -> f32 {
        (self.book.best(game).unwrap_or(0) as f32 / 6.0).min(1.0)
    }
    /// The one line before one begins.
    fn tells(&self, fun: Fun) -> String {
        let best = |game: &str| self.book.best(game).map_or(String::new(), |b| format!(" · best {b}"));
        let won = |game: &str| self.book.best(game).map_or(String::new(), |n| format!(" · {n} won"));
        match fun {
            Fun::Hoops => format!("{{interact}}  SHOOT TEN BALLS{}", best("hoops")),
            Fun::Arcade(i) => {
                let t = &arcade::TITLES[i];
                format!("{{interact}}  {} · ${COIN}{}", t.name, best(t.key))
            }
            Fun::Range => format!("{{interact}}  AIR-GUN RANGE · ${FEE}{}", best("range")),
            Fun::Lights => format!("{{interact}}  FOLLOW THE LIGHTS{}", best("lights")),
            Fun::HoopsDuel => format!("{{interact}}  SHOOT AGAINST THEM{}", won("hoops-duel")),
            Fun::GolfDuel => format!("{{interact}}  GOLF AGAINST THEM FOR ${FEE}{}", won("golf-duel")),
            Fun::Mugs => format!("{{interact}}  MUG ON THE TABLE{}", won("mugs")),
            Fun::Toss => format!("{{interact}}  BALLS INTO CRATES{}", best("toss")),
            Fun::Golf => format!("{{interact}}  SIX HOLES · ${FEE}{}", best("golf")),
            Fun::Pier(_) if self.book.basket.len() >= self.book.room() => "{interact}  FISH · the box is full, sell on the quay".into(),
            Fun::Pier(_) if self.book.rod => "{interact}  FISH".into(),
            Fun::Pier(_) => format!("{{interact}}  FISH · bait and a lent rod ${BAIT}"),
            Fun::Stall => "{interact}  FISH BUYER · rods and bait".into(),
            Fun::Pool => {
                let won = self.book.best("pool").map_or(String::new(), |n| format!(" · {n} won"));
                format!("{{interact}}  POOL FOR ${STAKE}{won}")
            }
            Fun::Darts => {
                let won = self.book.best("darts").map_or(String::new(), |n| format!(" · {n} won"));
                format!("{{interact}}  DARTS FOR ${FEE}{won}")
            }
            Fun::Table(i) => {
                let (key, name) = tables::GAMES[i];
                let won = self.book.best(key).map_or(String::new(), |n| format!(" · {n} won"));
                let price = if i == 2 { format!(" FOR ${FEE}") } else { String::new() };
                format!("{{interact}}  {name}{price}{won}")
            }
            Fun::Tennis(_) => {
                let won = self.book.best("tennis").map_or(String::new(), |n| format!(" · {n} won"));
                format!("{{interact}}  PLAY TENNIS TO {}{won}", rules::POINTS)
            }
        }
    }
}

/// Moves the player's body to where the game wants it, and gives it the pose. Core has already set its own wish for this frame.
/// A boat they fish from is held where it is: it drops anchor as soon as it is slow enough.
fn stand(
    mut l: ResMut<Leisure>,
    mut player: Query<(&Body, &mut Walk, &mut Act, Has<Seated>), With<Player>>,
    mut boats: Query<(&Body, &Vehicle, &mut Pedals), Without<Player>>,
) {
    if l.session.is_none() && l.posed.is_none() {
        return;
    }
    if let Some((s, boat)) = l.session.as_ref().and_then(|s| Some((s, s.boat?)))
        && let Ok((body, vehicle, mut pedals)) = boats.get_mut(boat)
    {
        // The sheet is let out first, or the sail pulls on.
        let sails = vehicle.model == SLOOP && s.time < 1.3 && flat(body.velocity).length() > 0.3;
        *pedals = Pedals { drive: if sails { -1.0 } else { 0.0 }, steer: 0.0, handbrake: true };
    }
    let Ok((body, mut walk, mut act, seated)) = player.single_mut() else { return };
    let ours = l.posed == Some(*act);
    let Some(s) = l.session.as_ref().filter(|_| !seated) else {
        // Whoever changed the act meanwhile keeps it.
        if ours && !seated {
            *act = Act::Move;
        }
        l.posed = None;
        return;
    };
    if let Some((spot, face)) = s.spot {
        let way = spot - flat(body.at);
        let far = way.length();
        let speed = if far > 0.08 { (far * 5.0).min(if far > 2.0 { 4.2 } else { 2.4 }) } else { 0.0 };
        *walk = Walk { way: way.normalize_or_zero(), speed, face: Some(face), jump: false };
    }
    let pose = s.pose;
    if ours || *act == Act::Move {
        if *act != pose {
            *act = pose;
        }
        l.posed = Some(pose);
    }
}

/// Moves our things to where the scene has them. An entity is kept for later when its thing is gone.
fn props(
    mut commands: Commands,
    l: Res<Leisure>,
    mut pool: Local<Vec<(Prop, Entity, bool)>>,
    mut drawn: Query<(&mut Transform, &mut Visibility), With<Prop>>,
) {
    if pool.is_empty() && l.scene.is_empty() {
        return;
    }
    pool.iter_mut().for_each(|p| p.2 = false);
    for (prop, at) in &l.scene {
        match pool.iter().position(|p| p.0 == *prop && !p.2) {
            Some(i) => {
                if let Ok((mut now, mut visible)) = drawn.get_mut(pool[i].1) {
                    pool[i].2 = true;
                    now.set_if_neq(*at);
                    visible.set_if_neq(Visibility::Visible);
                } else {
                    // It went with an old city.
                    pool.swap_remove(i);
                }
            }
            None => pool.push((*prop, commands.spawn((*prop, *at, Visibility::Visible)).id(), true)),
        }
    }
    for p in pool.iter().filter(|p| !p.2) {
        if let Ok((_, mut visible)) = drawn.get_mut(p.1) {
            visible.set_if_neq(Visibility::Hidden);
        }
    }
}

/// Whether the lamps burn, as the city's own do.
fn is_dark(hour: f32) -> bool {
    (hour - 12.0).abs() > 6.8
}
fn lamps(clock: Res<Clock>, town: Res<Town>, mut lamps: ResMut<Lamps>, mut were: Local<Option<bool>>) {
    let dark = is_dark(clock.hour);
    if *were == Some(dark) && !town.is_changed() {
        return;
    }
    *were = Some(dark);
    let hung = |(at, reach): (Vec3, f32)| (at + Vec3::Y * ground(&town, flat(at)), reach);
    lamps.0 = if dark { places::lamps().into_iter().map(hung).collect() } else { Vec::new() };
}

/// Our places on the map. A loaded game may have cleared them.
fn marks(mut blips: ResMut<Blips>) {
    if blips.0.contains_key("leisure/golf") {
        return;
    }
    blips.0.extend(places::marks().into_iter().map(|(key, at)| (key, Blip { at, icon: BlipIcon::Shop, far: false })));
}

fn save(
    mut l: ResMut<Leisure>,
    mut saving: MessageReader<Saving>,
    mut restored: MessageReader<Restored>,
    mut setback: MessageReader<Setback>,
    mut parts: ResMut<SaveParts>,
) {
    if setback.read().count() > 0 {
        (l.session, l.towed, l.run) = (None, None, None);
    }
    if saving.read().count() > 0 {
        parts.0.insert(OWNER.into(), l.book.write());
    }
    if restored.read().count() > 0 {
        l.book = parts.0.get(OWNER).map(Book::read).unwrap_or_default();
        (l.session, l.towed, l.run) = (None, None, None);
    }
}
