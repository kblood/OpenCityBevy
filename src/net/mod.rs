//! Joins playing together to the game: what the menus ask of the net, what they show of it, who fills which street, and what a
//! guest must not touch. The plan is in `docs/COOP.md`. Alone none of it does anything.

mod baggage;
mod homing;
mod loose;
mod marks;
mod newcomer;
pub use newcomer::Newcomer;
mod things;
mod twins;

use crate::game::Game;
use bevy::prelude::*;
use oc_contract::{Body, Fixture, Notice, Owner, Person, PlayGroup, Player, SaveRequest, Seated, Teleport, Town, Turf, Vehicle, View};
use oc_economy::{plugin::Disk, wants::SaveSlot};
use oc_hud::{
    party::{Party, PartyOrder, PartyPlayer, PartyState},
    settings::Settings,
    wants::{AtTitle, NewGame, SaveBook},
};
use oc_net::{
    deeds::{Chat, DeedsPlugin, TheirStars},
    mirrors::{MirrorsPlugin, MirrorsSystems},
    protocol::{Mode, Rules, Word},
    puppets::PuppetsPlugin,
    seam::{self, Came, Cut, Friends, GiveMoney, HeardWord, Join, Leave, Open, Scoreboard, SendWord, Side, Went},
};
use oc_people::plugin::Pavement;
use oc_sky::wants::Told;

/// The port of an open game, unless another is asked for.
pub const PORT: u16 = 47800;
/// How many metres nearer a player with a lower number counts, so that two who are as near do not both fill a place, nor neither.
const EDGE: f32 = 5.0;
/// How many metres to the side of the host a guest comes in, and each further one as much again.
const BESIDE: f32 = 2.0;
/// So many seconds without a word, and the player is told.
#[cfg(not(target_arch = "wasm32"))]
const SLOW: f64 = 3.0;
/// Said when the game with the host is over and the wire has no reason of its own.
const CLOSED: &str = "The host has closed the game";
/// Those who stand at a post of their own on every machine, so that no copy of them is sent. All of these crates' people do.
const AT_POSTS: [&str; 11] = ["economy", "leisure", "gators", "sealife", "wilds", "zoo", "horses", "air", "birds", "hunting", "wildlife"];

/// What the command line asked for.
#[derive(Resource, Clone, Debug, Default)]
pub struct NetAsk {
    /// Open the game on this port.
    pub host: Option<u16>,
    /// Join this address.
    pub join: Option<String>,
    pub name: Option<String>,
    /// An opened game is reached from this machine only: a script's, unless it asks for the network with `--lan`.
    pub local: bool,
}

pub struct NetPlugin;

impl Plugin for NetPlugin {
    fn build(&self, app: &mut App) {
        seam::add(app);
        app.add_plugins((
            MirrorsPlugin,
            PuppetsPlugin,
            DeedsPlugin,
            baggage::BaggagePlugin,
            marks::MarksPlugin,
            things::ThingsPlugin,
            loose::LoosePlugin,
            homing::HomingPlugin,
            newcomer::NewcomerPlugin,
        ));
        app.add_message::<Teleport>().add_message::<SaveSlot>();
        #[cfg(not(target_arch = "wasm32"))]
        app.add_plugins(oc_net::wire::WirePlugin).add_systems(Update, slow.run_if(not(seam::alone)));
        #[cfg(not(target_arch = "wasm32"))]
        {
            app.world_mut().resource_mut::<oc_net::wire::WireSettings>().game = env!("CARGO_PKG_VERSION").into();
            app.add_systems(PreUpdate, reach);
        }
        app.add_systems(Update, baggage::holds.run_if(not(seam::alone)).before(MirrorsSystems).after(oc_contract::Phase::Show));
        app.add_systems(Update, twins::one_of_two.run_if(not(seam::alone)).after(oc_contract::Phase::Show).before(MirrorsSystems));
        app.init_resource::<Party>().init_resource::<NetAsk>().add_message::<PartyOrder>();
        app.world_mut().resource_mut::<Party>().available = cfg!(not(target_arch = "wasm32"));
        app.add_systems(PreUpdate, (turf.run_if(not(seam::alone)), no_turf.run_if(seam::alone).run_if(resource_exists::<Turf>)));
        app.add_systems(
            Update,
            (asked, orders, news, show, rules, guest, welcome.run_if(not(seam::alone)))
                .chain()
                // What leaves must be seen by the mirrors in the same frame, or what they hand over is never sent.
                .before(MirrorsSystems),
        );
        // After the game has made its people of this frame, and before the mirrors look: one seen unmarked is sent, and stands
        // twice on the other machine until the mark takes it away again.
        app.add_systems(Update, posts.run_if(not(seam::alone)).after(oc_contract::Phase::Show).before(MirrorsSystems));
    }
}

/// How far an opened game is reached, as the command line asked.
#[cfg(not(target_arch = "wasm32"))]
fn reach(ask: Res<NetAsk>, mut wire: ResMut<oc_net::wire::WireSettings>) {
    if wire.local != ask.local {
        wire.local = ask.local;
    }
}

/// The nearest player's machine fills a place.
fn turf(mut commands: Commands, (side, just): (Res<Side>, Res<newcomer::Newcomer>), friends: Res<Friends>, me: Query<&Body, With<Player>>) {
    let Ok(body) = me.single() else { return };
    let mine = number(*side);
    let others = friends.0.iter().filter(|f| f.number != mine).map(|f| (f.at, if f.number < mine { EDGE } else { -EDGE }));
    commands.insert_resource(Turf { me: body.at, others: others.collect() });
    // Those whose surroundings overlap with ours, as the host has it, and whether one of them is the master.
    // A guest who has only just come is put down beside the host, and follows it before the host has had time to say so.
    let grouped = friends.0.iter().find(|f| f.number == mine).map_or(mine, |f| f.group);
    let master = if just.follows(*side) { 0 } else { grouped };
    let mates = friends.0.iter().filter(|f| f.number != mine && f.group == master);
    let (mates, looks) = mates.map(|f| (f.at, f.look)).unzip();
    commands.insert_resource(PlayGroup { mates, looks, follows: master != mine });
}

fn no_turf(mut commands: Commands) {
    commands.remove_resource::<Turf>();
    commands.remove_resource::<PlayGroup>();
}

/// This machine's player's number.
fn number(side: Side) -> u8 {
    match side {
        Side::Guest(n) => n,
        _ => 0,
    }
}

/// So many frames of the city go by before the command line is carried out: the first ones build much and take long.
const SETTLED: u32 = 30;

/// Carries out the command line, once the city is there and its frames run.
fn asked(
    mut ask: ResMut<NetAsk>,
    (town, me, game, mut frames): (Option<Res<Town>>, Query<(), With<Player>>, Option<Res<Game>>, Local<u32>),
    settings: Option<ResMut<Settings>>,
    mut title: ResMut<AtTitle>,
    book: Option<Res<SaveBook>>,
    (mut orders, mut save, mut new_game): (MessageWriter<PartyOrder>, MessageWriter<SaveRequest>, MessageWriter<NewGame>),
) {
    let (Some(mut settings), false) = (settings, ask.host.is_none() && ask.join.is_none() && ask.name.is_none()) else { return };
    if town.is_none() || me.is_empty() || game.is_some_and(|g| !g.ready) || *frames < SETTLED {
        *frames += u32::from(town.is_some() && !me.is_empty());
        return;
    }
    if let Some(name) = ask.name.take() {
        settings.player_name = name;
    }
    if let Some(address) = ask.join.take() {
        settings.join_address = address;
        orders.write(PartyOrder::Join);
    } else if ask.host.is_some() {
        // The port stays in `ask` until the order is carried out.
        if title.0 {
            title.0 = false;
            if book.is_some_and(|b| b.slots.iter().any(|s| s.good)) {
                save.write(SaveRequest { load: true });
            } else {
                new_game.write(NewGame);
            }
        }
        orders.write(PartyOrder::Open);
    }
}

/// What the player asked for in the menus.
#[allow(clippy::too_many_arguments)]
fn orders(
    mut asked: MessageReader<PartyOrder>,
    mut ask: ResMut<NetAsk>,
    settings: Option<Res<Settings>>,
    (side, mut party): (Res<Side>, ResMut<Party>),
    mut rules: ResMut<Rules>,
    mut title: ResMut<AtTitle>,
    (mut open, mut join, mut leave, mut give): (MessageWriter<Open>, MessageWriter<Join>, MessageWriter<Leave>, MessageWriter<GiveMoney>),
    mut chat: MessageWriter<Chat>,
    mut keep: MessageWriter<SaveSlot>,
) {
    for order in asked.read() {
        let name = settings.as_ref().map_or_else(String::new, |s| s.player_name.clone());
        match *order {
            PartyOrder::Say(ref text) => {
                chat.write(Chat(text.clone()));
            }
            PartyOrder::Open if *side == Side::Alone => {
                party.port = ask.host.take().unwrap_or(PORT);
                party.trouble.clear();
                open.write(Open { port: party.port, name });
            }
            PartyOrder::Join if *side == Side::Alone => {
                let address = settings.as_ref().map_or_else(String::new, |s| s.join_address.trim().to_owned());
                if !address.is_empty() {
                    party.trouble.clear();
                    party.state = PartyState::Looking;
                    // A game being played is put away first: the money and all else are there again after the visit.
                    if !title.0 {
                        keep.write(SaveSlot { slot: 0, load: false });
                    }
                    join.write(Join { address, name });
                }
            }
            PartyOrder::Leave => {
                if matches!(*side, Side::Guest(_)) {
                    title.0 = true;
                }
                if party.state == PartyState::Looking {
                    party.state = PartyState::Alone;
                }
                leave.write(Leave);
            }
            PartyOrder::SharedPurse(on) if !matches!(*side, Side::Guest(_)) => rules.shared_purse = on,
            PartyOrder::FriendlyFire(on) if !matches!(*side, Side::Guest(_)) => rules.friendly_fire = on,
            // There is only one so far.
            PartyOrder::NextMode => {}
            PartyOrder::Give { to, amount } => {
                give.write(GiveMoney { to, amount });
            }
            _ => {}
        }
    }
}

/// Who came and went, and the end of a game.
#[allow(clippy::too_many_arguments)]
fn news(
    (mut came, mut went, mut cut): (MessageReader<Came>, MessageReader<Went>, MessageReader<Cut>),
    (side, friends): (Res<Side>, Res<Friends>),
    mut party: ResMut<Party>,
    mut title: ResMut<AtTitle>,
    (mut names, mut was_title, mut was_guest): (Local<Vec<(u8, String)>>, Local<bool>, Local<bool>),
    mut leave: MessageWriter<Leave>,
    mut notice: MessageWriter<Notice>,
) {
    let mut say = |text: String| {
        notice.write(Notice { text, big: false, answer: false });
    };
    for c in came.read() {
        names.retain(|n| n.0 != c.number);
        names.push((c.number, c.name.clone()));
        if c.number != number(*side) {
            say(format!("{} has come.", c.name));
        }
    }
    for w in went.read() {
        if let Some(at) = names.iter().position(|n| n.0 == w.number) {
            say(format!("{} has gone.", names.remove(at).1));
        }
    }
    for f in &friends.0 {
        if !names.iter().any(|n| n.0 == f.number) {
            names.push((f.number, f.name.clone()));
        }
    }
    for c in cut.read() {
        let guest = *was_guest || matches!(*side, Side::Guest(_));
        if !guest && party.state != PartyState::Looking {
            continue;
        }
        party.trouble = if c.why.is_empty() { CLOSED.into() } else { c.why.clone() };
        party.state = PartyState::Alone;
        say(party.trouble.clone());
        if guest {
            (title.0, *was_guest) = (true, false);
        }
    }
    // Going to the title page leaves the others.
    if title.0 && !*was_title && *side != Side::Alone {
        leave.write(Leave);
    }
    *was_title = title.0;
    if let Side::Guest(_) = *side {
        *was_guest = true;
    } else if title.0 {
        *was_guest = false;
    }
}

/// Copies what the menus and maps show.
fn show(
    side: Res<Side>,
    friends: Res<Friends>,
    rules: Res<Rules>,
    scores: Res<Scoreboard>,
    stars: Res<TheirStars>,
    mut party: ResMut<Party>,
    ask: Res<NetAsk>,
) {
    let state = match *side {
        Side::Host => PartyState::Open,
        Side::Guest(_) => PartyState::Joined,
        Side::Alone if party.state == PartyState::Looking => PartyState::Looking,
        Side::Alone => PartyState::Alone,
    };
    let mine = number(*side);
    let players = if *side == Side::Alone {
        Vec::new()
    } else {
        let player = |f: &oc_net::protocol::Friend| PartyPlayer {
            number: f.number,
            name: f.name.clone(),
            ping: f.ping,
            at: f.at,
            me: f.number == mine,
            stars: stars.0.get(&f.number).copied().unwrap_or(0),
        };
        friends.0.iter().map(player).collect()
    };
    let addresses = match state {
        // A game that only this machine hears can still be joined from it.
        PartyState::Open if ask.local => vec!["127.0.0.1".into()],
        PartyState::Open if party.state != PartyState::Open => local_addresses(),
        PartyState::Open => party.addresses.clone(),
        _ => Vec::new(),
    };
    let mode = match rules.mode {
        Mode::Free => "Free",
    };
    let now = Party {
        state,
        players,
        addresses,
        shared_purse: rules.shared_purse,
        friendly_fire: rules.friendly_fire,
        mode: mode.into(),
        scores: scores.rows.clone(),
        seconds_left: scores.seconds_left.map(|s| s.max(0.0).ceil() as u32),
        ..party.clone()
    };
    party.set_if_neq(now);
}

/// The addresses of this machine that others may reach: the one on the home network, and one on a network like Tailscale. Asking
/// which way a packet would go sends none.
fn local_addresses() -> Vec<String> {
    let mut found = Vec::new();
    for far in ["192.168.255.255:9", "10.255.255.255:9", "100.100.100.100:9", "192.0.2.1:9"] {
        let way = std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| s.connect(far).and_then(|()| s.local_addr()));
        if let Ok(address) = way {
            let ip = address.ip();
            if !ip.is_loopback() && !ip.is_unspecified() && !found.contains(&ip.to_string()) {
                found.push(ip.to_string());
            }
        }
    }
    found
}

/// Tells everybody when the host changes the rules.
fn rules(side: Res<Side>, rules: Res<Rules>, mut last: Local<Option<Rules>>, mut notice: MessageWriter<Notice>) {
    if *side == Side::Alone {
        *last = None;
        return;
    }
    let before = last.replace(*rules);
    let Some(before) = before else { return };
    let mut say = |text: &str| {
        notice.write(Notice { text: text.into(), big: false, answer: false });
    };
    if before.shared_purse != rules.shared_purse {
        say(if rules.shared_purse { "One purse for everybody now." } else { "Everybody has their own money now." });
    }
    if before.friendly_fire != rules.friendly_fire {
        say(if rules.friendly_fire { "Friends can hurt each other now. Mind how you go." } else { "Friends cannot be hurt now." });
    }
}

/// Keeps a guest's own saved games out of harm, and starts the city for one who joins from the title page.
fn guest(
    side: Res<Side>,
    friends: Res<Friends>,
    disk: Option<ResMut<Disk>>,
    mut title: ResMut<AtTitle>,
    mut was: Local<bool>,
    sky: Option<ResMut<Told>>,
) {
    let guest = matches!(*side, Side::Guest(_));
    // The hour and the weather are the host's.
    if let Some(mut sky) = sky
        && sky.0 != guest
    {
        sky.0 = guest;
    }
    if let Some(mut disk) = disk {
        if guest {
            disk.visit();
        }
        disk.share(*side != Side::Alone);
        disk.guests(*side == Side::Host && friends.0.len() > 1);
    }
    if guest && !*was {
        title.0 = false;
    }
    *was = guest;
}

/// The host says where it stands, and whoever has just come is put down beside it. A guest also says which installation it is.
fn welcome(
    side: Res<Side>,
    mut came: MessageReader<Came>,
    mut heard: MessageReader<HeardWord>,
    me: Query<(Entity, &Body), With<Player>>,
    (town, streets, cars, people): (Option<Res<Town>>, Option<Res<Pavement>>, Query<&Body, With<Vehicle>>, Query<&Body, With<Person>>),
    settings: Option<ResMut<Settings>>,
    mut told: Local<bool>,
    (mut send, mut teleport): (MessageWriter<SendWord>, MessageWriter<Teleport>),
    (view, mut newcomer): (Option<Res<View>>, ResMut<newcomer::Newcomer>),
) {
    let Ok((me, body)) = me.single() else { return };
    let came: Vec<u8> = came.read().map(|c| c.number).collect();
    match *side {
        Side::Host => {
            *told = false;
            heard.clear();
            for you in came.into_iter().filter(|&n| n != 0) {
                let beside = Quat::from_rotation_y(body.yaw) * Vec3::X;
                let taken: Vec<(Vec3, f32)> = (cars.iter().map(|c| (c.at, Vec2::new(c.half.x, c.half.z).length() + 0.5)))
                    .chain(people.iter().map(|p| (p.at, 0.8)))
                    .collect();
                let at = town.as_deref().map_or(body.at + beside * BESIDE * f32::from(you), |town| {
                    // Out of the host's picture, if there is such a place: nobody is to appear before their eyes.
                    let behind = |p: Vec2| view.as_deref().is_some_and(|v| (Vec3::new(p.x, v.eye.y, p.y) - v.eye).dot(v.forward) < 0.0);
                    free_spot(town, streets.as_deref(), body.at, beside, you, &taken, &behind)
                });
                send.write(SendWord { to: Some(you), what: Word::Welcome { you, at, yaw: body.yaw } });
            }
        }
        Side::Guest(_) => {
            if let (false, Some(mut settings)) = (*told, settings) {
                *told = true;
                if settings.install == 0 {
                    settings.install = random();
                }
                send.write(SendWord { to: Some(0), what: Word::Install(settings.install) });
            }
            for h in heard.read().filter(|h| h.from == 0) {
                if let Word::Welcome { at, yaw, .. } = h.what {
                    teleport.write(Teleport { who: me, at, yaw });
                    // The street there needs a moment; the screen stays dark for it.
                    newcomer.begin();
                }
            }
        }
        Side::Alone => *told = false,
    }
}

/// A place on its feet near the host: nothing solid there, no car or person, at much the same height, and off the road if
/// there is such a place. Where none is found, beside the host.
fn free_spot(
    town: &Town,
    streets: Option<&Pavement>,
    host: Vec3,
    beside: Vec3,
    you: u8,
    taken: &[(Vec3, f32)],
    behind: &dyn Fn(Vec2) -> bool,
) -> Vec3 {
    let height = |p: Vec2| town.solids.ground(p, host.y + 0.6, 0.0);
    let level = height(Vec2::new(host.x, host.z));
    let free = |p: Vec2, floor: f32| {
        (floor - level).abs() < 1.0
            && town.solids.has_room(p, 0.5, floor + 0.3, floor + 1.8)
            && !taken.iter().any(|(at, room)| Vec2::new(at.x, at.z).distance(p) < *room && (at.y - floor).abs() < 3.0)
    };
    for (unseen, road_too) in [(true, false), (true, true), (false, false), (false, true)] {
        for far in [BESIDE, 3.0, 4.5, 6.0, 9.0, 14.0, 20.0] {
            for turn in 0..16 {
                // Each guest begins the round at a place of their own.
                let angle = (turn + usize::from(you) * 3) as f32 * std::f32::consts::TAU / 16.0;
                let way = Quat::from_rotation_y(angle) * beside * far;
                let p = Vec2::new(host.x + way.x, host.z + way.z);
                let floor = height(p);
                if free(p, floor) && (!unseen || behind(p)) && (road_too || streets.is_none_or(|s| !s.0.on_road(p, 0.3))) {
                    return Vec3::new(p.x, floor, p.y);
                }
            }
        }
    }
    host + beside * BESIDE * f32::from(you)
}

/// A number that no other installation is likely to have; the standard library seeds every such state anew.
fn random() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    std::collections::hash_map::RandomState::new().build_hasher().finish().max(1)
}

/// Says so, once, when nothing has come from somebody in the game for some seconds: they are loading, or the line is bad.
#[cfg(not(target_arch = "wasm32"))]
fn slow(world: &mut World, mut told: Local<bool>) {
    let Some(silence) = oc_net::wire::silence(world) else {
        *told = false;
        return;
    };
    if silence > SLOW && !*told {
        *told = true;
        world.write_message(Notice { text: "The connection is slow.".into(), big: false, answer: false });
    } else if silence < 1.0 {
        *told = false;
    }
}

/// Marks those at their posts, whom every machine has for itself.
fn posts(mut commands: Commands, people: Query<(Entity, &Person, &Owner, Has<Seated>), (Without<Fixture>, Without<Player>)>) {
    for (entity, person, owner, seated) in &people {
        let at_post = match owner.0 {
            // The clerk at the bus stand, and the skippers of the ferries.
            "transit" => person.seed == 0xc1e4 || (0xfe88..0xfe98).contains(&person.seed),
            "farm" => !seated,
            "guards" => true,
            other => AT_POSTS.contains(&other),
        };
        if at_post {
            commands.entity(entity).try_insert(Fixture);
        }
    }
}

#[cfg(test)]
mod tests;
