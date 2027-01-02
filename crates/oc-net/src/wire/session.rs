//! One open or joined game, from the start to the end of it.

use super::mirror::Mirrors;
use super::net::{Net, State, WireStats};
use super::parcel::Parcel;
use super::{DEFAULT_PORT, WireSettings};
use crate::protocol::{Friend, MOST_GUESTS, Word};
use crate::seam::{Came, Cut, Friends, HeardWord, SendWord, Side, Went};
use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;
use oc_contract::{Notice, Turf, View};
use std::net::{SocketAddr, ToSocketAddrs};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver};
use std::time::Instant;

/// The host's sentence to a guest whose game is another one. Its first words stay, so that a guest can tell it apart.
fn another_version(host: &str, yours: &str) -> String {
    let host = if host.is_empty() { "another one" } else { host };
    format!("Not the same version of OpenCity. The host has {host}; you have {yours}. Both must have the same.")
}

/// All that a host knows of another game is the protocol it speaks. Protocol 1 was spoken up to 0.5.86, 2 by 0.5.87 only.
fn older_or_newer(theirs: u32, ours: u32) -> &'static str {
    match theirs {
        1 => "0.5.86 or earlier",
        2 => "0.5.87",
        3 => "0.5.88 or 0.5.89",
        4 => "0.5.90",
        5 => "0.5.91",
        6 => "0.5.92",
        t if t < ours => "an older one",
        _ => "a newer one",
    }
}

/// A host of 0.5.86 or earlier speaks of protocols, and one before this game cannot know its version: the guest, who does, says it.
fn plainly(why: String, game: &str) -> String {
    if game.is_empty() {
        return why;
    }
    if why.contains("theirs speaks protocol 1,") {
        return format!("Not the same version of OpenCity. The host has 0.5.86 or earlier; you have {game}. Both must have the same.");
    }
    let yours = format!("you have {game}.");
    why.replace("you have a newer one.", &yours).replace("you have an older one.", &yours)
}

const EVERY: f64 = 0.5;
/// So long one attempt at reaching the host may take. Then a new one is made, with a new token: the host may have stood still.
const ATTEMPT: f64 = 10.0;
/// And so long for the answer to our greeting, on a connection that is up.
const ANSWER: f64 = 30.0;
/// So long we try, all attempts together, before we say that there is no answer.
/// No more than this of a frame counts towards those times: a machine that stands still has not been kept waiting by the host.
const COUNTED: f64 = 1.0;
const NAME: usize = 24;

struct Peer {
    link: Entity,
    number: u8,
    name: String,
    ping: u32,
    at: Vec3,
    yaw: f32,
    look: f32,
    /// When something last came from them.
    heard: f64,
}

/// How long we have been at reaching the host.
#[derive(Default)]
struct Patience {
    server: Option<SocketAddr>,
    /// Of this attempt, of all of them, and the clock when last counted.
    attempt: f64,
    all: f64,
    counted: f64,
}
impl Patience {
    fn count(&mut self, now: f64) {
        let more = (now - self.counted).clamp(0.0, COUNTED);
        self.counted = now;
        self.attempt += more;
        self.all += more;
    }
}

enum Stage {
    /// Looking the name up, which may take a while.
    Resolving(Mutex<Receiver<Result<SocketAddr, String>>>),
    Connecting,
    /// Connected; our greeting is sent.
    Greeting,
    /// In the game, with this number.
    In(u8),
}

enum Part {
    Host {
        peers: Vec<Peer>,
    },
    Guest {
        stage: Stage,
        address: String,
        /// The host's clock reading in the last roster, and when it came.
        stamp: Option<(f64, f64)>,
        patience: Patience,
        /// When something last came from the host.
        heard: f64,
    },
}

/// Why a game is over.
struct Over(Option<String>);

pub struct Session {
    net: Option<Net>,
    part: Part,
    name: String,
    mirrors: Mirrors,
    words: MessageCursor<SendWord>,
    started: Instant,
    told_last: f64,
}

fn trimmed(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).take(NAME).collect()
}

/// `address` or `address:port`, names too.
fn resolve(address: &str) -> Result<SocketAddr, String> {
    let address = address.trim();
    let cannot = || format!("Cannot find the computer \"{address}\". Check the address.");
    let found: Vec<SocketAddr> = address
        .to_socket_addrs()
        .or_else(|_| {
            let bare = address.trim_start_matches('[').trim_end_matches(']');
            (bare, DEFAULT_PORT).to_socket_addrs()
        })
        .map_err(|_| cannot())?
        .collect();
    // The host listens on IPv4.
    found.iter().find(|a| a.is_ipv4()).or(found.first()).copied().ok_or_else(cannot)
}

/// Where there is somebody to tell.
fn say(world: &mut World, text: String) {
    if let Some(mut notices) = world.get_resource_mut::<Messages<Notice>>() {
        notices.write(Notice { text, big: false, answer: false });
    }
}

fn write_word(world: &mut World, from: u8, what: Word) {
    world.write_message(HeardWord { from, what });
}

fn word_cursor(world: &World) -> MessageCursor<SendWord> {
    world.resource::<Messages<SendWord>>().get_cursor_current()
}

impl Session {
    fn new(world: &mut World, net: Option<Net>, part: Part, name: &str) -> Session {
        Session {
            net,
            part,
            name: trimmed(name),
            mirrors: Mirrors::new(),
            words: word_cursor(world),
            started: Instant::now(),
            told_last: -EVERY,
        }
    }

    pub fn open(world: &mut World, port: u16, name: &str) -> Option<Session> {
        let settings = world.resource::<WireSettings>().clone();
        match Net::host(port, settings.local, settings.conditioner, settings.memory) {
            Ok(net) => {
                let part = Part::Host { peers: Vec::new() };
                let session = Session::new(world, Some(net), part, name);
                *world.resource_mut::<Side>() = Side::Host;
                world.resource_mut::<Friends>().0 = vec![friend(0, &session.name, 0, Vec3::ZERO, 0.0)];
                Some(session)
            }
            Err(why) => {
                world.write_message(Cut { why });
                None
            }
        }
    }

    pub fn join(world: &mut World, address: &str, name: &str) -> Session {
        let (tell, hear) = mpsc::channel();
        if world.resource::<WireSettings>().memory.is_some() {
            let _ = tell.send(Ok(SocketAddr::from(([127, 0, 0, 1], DEFAULT_PORT))));
        } else {
            let address = address.to_string();
            std::thread::spawn(move || tell.send(resolve(&address)));
        }
        let stage = Stage::Resolving(Mutex::new(hear));
        let part = Part::Guest { stage, address: address.trim().to_string(), stamp: None, patience: Patience::default(), heard: 0.0 };
        Session::new(world, None, part, name)
    }

    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn me(&self) -> Option<u8> {
        match &self.part {
            Part::Host { .. } => Some(0),
            Part::Guest { stage: Stage::In(me), .. } => Some(*me),
            Part::Guest { .. } => None,
        }
    }

    /// Seconds since something last came from the one in the game who has been silent the longest, if anybody is in it with us.
    pub fn silence(&self) -> Option<f64> {
        let heard = match &self.part {
            Part::Host { peers } => peers.iter().map(|p| p.heard).reduce(f64::min),
            Part::Guest { stage: Stage::In(_), heard, .. } => Some(*heard),
            Part::Guest { .. } => None,
        };
        heard.map(|heard| (self.now() - heard).max(0.0))
    }

    pub fn stats(&self) -> WireStats {
        self.net.as_ref().map_or_default(Net::stats)
    }

    /// Takes in what has come. `false` when the game is over.
    pub fn receive(&mut self, world: &mut World) -> bool {
        let over = match self.part {
            Part::Host { .. } => {
                self.receive_host(world);
                None
            }
            Part::Guest { .. } => self.receive_guest(world).err(),
        };
        match over {
            Some(Over(why)) => {
                self.end(world);
                if let Some(why) = why {
                    world.write_message(Cut { why });
                }
                false
            }
            None => true,
        }
    }

    fn receive_host(&mut self, world: &mut World) {
        let now = self.now();
        let WireSettings { protocol, game, .. } = world.resource::<WireSettings>().clone();
        let Some(net) = &mut self.net else { return };
        net.pump();
        let Part::Host { peers } = &mut self.part else {
            return;
        };
        let mut left = Vec::new();
        for (link, parcel) in net.received() {
            let from = peers.iter_mut().find(|p| p.link == link).map(|p| {
                p.heard = now;
                p.number
            });
            match (parcel, from) {
                (Parcel::Hello { protocol: theirs, name }, None) => {
                    let free = (1..=MOST_GUESTS).find(|n| peers.iter().all(|p| p.number != *n));
                    let why = match free {
                        _ if theirs != protocol => Some(another_version(&game, older_or_newer(theirs, protocol))),
                        None => Some(format!("The game is full: {} are playing already.", MOST_GUESTS + 1)),
                        Some(_) => None,
                    };
                    let (Some(number), None) = (free, &why) else {
                        net.send(link, Parcel::Refuse { why: why.unwrap_or_default() });
                        continue;
                    };
                    let name = trimmed(&name);
                    let mut others = vec![(0, self.name.clone())];
                    others.extend(peers.iter().map(|p| (p.number, p.name.clone())));
                    net.send(link, Parcel::Admit { you: number, others });
                    for p in peers.iter() {
                        net.send(p.link, Parcel::Came { number, name: name.clone() });
                    }
                    world.write_message(Came { number, name: name.clone() });
                    peers.push(Peer { link, number, name, ping: 0, at: Vec3::ZERO, yaw: 0.0, look: 0.0, heard: now });
                }
                (Parcel::Bye, Some(from)) => left.push(from),
                (Parcel::Here { at, yaw, look, echo, held }, Some(from)) => {
                    if let Some(p) = peers.iter_mut().find(|p| p.number == from) {
                        (p.at, p.yaw, p.look) = (at, yaw, look);
                        if echo > 0.0 {
                            p.ping = ((now - echo - f64::from(held)).max(0.0) * 1000.0) as u32;
                        }
                    }
                }
                (Parcel::Word { to, what, .. }, Some(from)) => {
                    if to.is_none_or(|t| t == 0) {
                        write_word(world, from, what.clone());
                    }
                    for p in peers.iter().filter(|p| p.number != from) {
                        if to.is_none_or(|t| t == p.number) {
                            let what = what.clone();
                            net.send(p.link, Parcel::Word { to, from, what });
                        }
                    }
                }
                (mut parcel, Some(sender)) => {
                    let to = match &mut parcel {
                        Parcel::Show { to, from, .. } | Parcel::Gone { to, from, .. } | Parcel::Places { to, from, .. } => {
                            *from = sender;
                            *to
                        }
                        _ => continue,
                    };
                    for p in peers.iter().filter(|p| p.number != sender) {
                        if to & (1 << p.number) != 0 {
                            net.send(p.link, parcel.clone());
                        }
                    }
                    if to & 1 != 0 {
                        apply(&mut self.mirrors, world, parcel, now);
                    }
                }
                _ => {}
            }
        }
        let links = net.links();
        left.extend(peers.iter().filter(|p| !links.contains(&p.link)).map(|p| p.number));
        for number in left {
            let Some(i) = peers.iter().position(|p| p.number == number) else {
                continue;
            };
            peers.remove(i);
            for p in peers.iter() {
                net.send(p.link, Parcel::Went { number });
            }
            self.mirrors.drop_player(world, number);
            world.resource_mut::<Friends>().0.retain(|f| f.number != number);
            world.write_message(Went { number });
        }
    }

    fn receive_guest(&mut self, world: &mut World) -> Result<(), Over> {
        let now = self.now();
        let settings = world.resource::<WireSettings>().clone();
        let Part::Guest { stage, address, stamp, patience, heard } = &mut self.part else {
            return Ok(());
        };
        let no_answer = || Over(Some(format!("No answer from {address}. Is the game open there, and does its UDP port get through?")));
        if let Stage::Resolving(hear) = stage {
            let found = hear.get_mut().ok().and_then(|hear| hear.try_recv().ok());
            match found {
                Some(Ok(server)) => {
                    let net = Net::join(server, settings.conditioner, settings.memory.clone()).map_err(|why| Over(Some(why)))?;
                    self.net = Some(net);
                    *stage = Stage::Connecting;
                    *patience = Patience { server: Some(server), counted: now, ..default() };
                }
                Some(Err(why)) => return Err(Over(Some(why))),
                None => return Ok(()),
            }
        }
        let Some(net) = &mut self.net else {
            return Ok(());
        };
        net.pump();
        for (_, parcel) in net.received() {
            *heard = now;
            match parcel {
                Parcel::Admit { you, others } => {
                    *stage = Stage::In(you);
                    *world.resource_mut::<Side>() = Side::Guest(you);
                    let mut friends: Vec<Friend> = others.iter().map(|(n, name)| friend(*n, name, 0, Vec3::ZERO, 0.0)).collect();
                    friends.push(friend(you, &self.name, 0, Vec3::ZERO, 0.0));
                    world.resource_mut::<Friends>().0 = friends;
                    for (number, name) in others {
                        world.write_message(Came { number, name });
                    }
                }
                Parcel::Refuse { why } => return Err(Over(Some(plainly(why, &settings.game)))),
                Parcel::Bye => return Err(Over(Some("The host closed the game.".into()))),
                Parcel::Came { number, name } => {
                    world.resource_mut::<Friends>().0.push(friend(number, &name, 0, Vec3::ZERO, 0.0));
                    world.write_message(Came { number, name });
                }
                Parcel::Went { number } => {
                    self.mirrors.drop_player(world, number);
                    world.resource_mut::<Friends>().0.retain(|f| f.number != number);
                    world.write_message(Went { number });
                }
                Parcel::Roster { stamp: theirs, mut friends } => {
                    if stamp.is_none_or(|(last, _)| theirs > last) {
                        *stamp = Some((theirs, now));
                        // Who has come or gone is told reliably; a late roster must not undo that.
                        let known = &mut world.resource_mut::<Friends>().0;
                        for f in known.iter_mut() {
                            if let Some(i) = friends.iter().position(|n| n.number == f.number) {
                                *f = friends.swap_remove(i);
                            }
                        }
                        // The host measures each guest's line and none to itself: on a guest's page the host's row is the guest's own.
                        if let Stage::In(me) = *stage
                            && let Some(mine) = known.iter().find(|f| f.number == me).map(|f| f.ping)
                            && let Some(host) = known.iter_mut().find(|f| f.number == 0)
                        {
                            host.ping = mine;
                        }
                    }
                }
                Parcel::Word { from, what, .. } => write_word(world, from, what),
                parcel => apply(&mut self.mirrors, world, parcel, now),
            }
        }
        patience.count(now);
        let mut again = false;
        match (net.state(), &*stage) {
            (State::Up, Stage::Connecting) => {
                let protocol = settings.protocol;
                let name = self.name.clone();
                net.send(net.up(), Parcel::Hello { protocol, name });
                *stage = Stage::Greeting;
                patience.attempt = 0.0;
            }
            (State::Up | State::Trying, _) => {}
            (_, Stage::In(_)) => {
                return Err(Over(Some("The connection to the host was lost.".into())));
            }
            (State::Denied, _) => {
                return Err(Over(Some("The host would not let you in. The game may be full.".into())));
            }
            (State::Down, _) => again = patience.attempt > 1.0,
        }
        if !matches!(stage, Stage::In(_)) {
            if patience.all > settings.trying {
                return Err(no_answer());
            }
            let most = if matches!(stage, Stage::Greeting) { ANSWER } else { ATTEMPT };
            if (again || patience.attempt > most)
                && let Some(server) = patience.server
            {
                // The old one is dropped without a word; the host forgets it when it has been silent long enough.
                let net = Net::join(server, settings.conditioner, settings.memory).map_err(|why| Over(Some(why)))?;
                self.net = Some(net);
                *stage = Stage::Connecting;
                patience.attempt = 0.0;
                say(world, format!("Still trying to reach {address}."));
            }
        }
        Ok(())
    }

    /// Says what there is to say.
    pub fn send(&mut self, world: &mut World) {
        let now = self.now();
        let words: Vec<SendWord> = self.words.read(world.resource::<Messages<SendWord>>()).cloned().collect();
        let Some(me) = self.me() else {
            // Not in yet: keep the greeting going.
            if let Some(net) = &mut self.net {
                net.pump();
            }
            return;
        };
        if self.net.is_none() {
            return;
        }
        let own = self.mirrors.own_player(world, me).or_else(|| world.get_resource::<Turf>().map(|t| (t.me, 0.0))).unwrap_or_default();
        let look = world.get_resource::<View>().map_or(own.1, |v| v.forward.x.atan2(v.forward.z));
        let others: Vec<(u8, Vec3)> = {
            let mut friends = world.resource_mut::<Friends>();
            if let Part::Host { peers } = &self.part {
                let before: Vec<(u8, u8)> = friends.0.iter().map(|f| (f.number, f.group)).collect();
                friends.0 = std::iter::once(Friend { look, ..friend(0, &self.name, 0, own.0, own.1) })
                    .chain(peers.iter().map(|p| Friend { look: p.look, ..friend(p.number, &p.name, p.ping, p.at, p.yaw) }))
                    .collect();
                let at: Vec<(u8, Vec3)> = friends.0.iter().map(|f| (f.number, f.at)).collect();
                for (f, master) in friends.0.iter_mut().zip(crate::groups::groups(&at, &before)) {
                    f.group = master;
                }
            } else if let Some(mine) = friends.0.iter_mut().find(|f| f.number == me) {
                (mine.at, mine.yaw, mine.look) = (own.0, own.1, look);
            }
            friends.0.iter().filter(|f| f.number != me).map(|f| (f.number, f.at)).collect()
        };
        let present = others.iter().fold(0u8, |all, (n, _)| all | (1 << n));
        let out = self.mirrors.outgoing(world, me, present, &others, now);
        let friends = world.resource::<Friends>().0.clone();
        let Some(net) = &mut self.net else { return };
        let tell = now - self.told_last >= EVERY;
        if tell {
            self.told_last = now;
        }
        match &self.part {
            Part::Host { peers } => {
                let each = |net: &mut Net, parcels: Vec<Parcel>| {
                    for parcel in parcels {
                        let (Parcel::Show { to, .. } | Parcel::Gone { to, .. } | Parcel::Places { to, .. }) = &parcel else {
                            continue;
                        };
                        let to = *to;
                        for p in peers.iter().filter(|p| to & (1 << p.number) != 0) {
                            net.send(p.link, parcel.clone());
                        }
                    }
                };
                each(net, out.shows);
                each(net, out.places);
                for SendWord { to, what } in words {
                    for p in peers.iter().filter(|p| to.is_none_or(|t| t == p.number)) {
                        let what = what.clone();
                        net.send(p.link, Parcel::Word { to, from: 0, what });
                    }
                }
                each(net, out.gones);
                if tell {
                    for p in peers {
                        let friends = friends.clone();
                        net.send(p.link, Parcel::Roster { stamp: now, friends });
                    }
                }
            }
            Part::Guest { stamp, .. } => {
                let host = net.up();
                for parcel in out.shows.into_iter().chain(out.places) {
                    net.send(host, parcel);
                }
                for SendWord { to, what } in words {
                    if to != Some(me) {
                        net.send(host, Parcel::Word { to, from: me, what });
                    }
                }
                for parcel in out.gones {
                    net.send(host, parcel);
                }
                if tell {
                    let (echo, held) = stamp.map_or((0.0, 0.0), |(s, came)| (s, (now - came) as f32));
                    let (at, yaw) = own;
                    net.send(host, Parcel::Here { at, yaw, look, echo, held });
                }
            }
        }
        net.pump();
    }

    /// The end of it, on this side: copies go, the others are told, everybody else has gone.
    pub fn end(&mut self, world: &mut World) {
        // Words still waiting go first: somebody who leaves may just have handed something over.
        self.send(world);
        let me = self.me();
        self.mirrors.clear(world);
        self.goodbye();
        let friends = std::mem::take(&mut world.resource_mut::<Friends>().0);
        for f in friends {
            if Some(f.number) != me {
                world.write_message(Went { number: f.number });
            }
        }
        *world.resource_mut::<Side>() = Side::Alone;
    }

    fn goodbye(&mut self) {
        let Some(mut net) = self.net.take() else {
            return;
        };
        match &self.part {
            Part::Host { peers } => {
                for p in peers {
                    net.send(p.link, Parcel::Bye);
                }
            }
            Part::Guest { .. } => net.send(net.up(), Parcel::Bye),
        }
        net.close();
    }
}

/// Also when the program ends without asking.
impl Drop for Session {
    fn drop(&mut self) {
        self.goodbye();
    }
}

fn friend(number: u8, name: &str, ping: u32, at: Vec3, yaw: f32) -> Friend {
    Friend { number, name: name.to_string(), ping, at, yaw, group: number, look: yaw }
}

fn apply(mirrors: &mut Mirrors, world: &mut World, parcel: Parcel, now: f64) {
    match parcel {
        Parcel::Show { from, id, kept, place, person, vehicle, thing, .. } => {
            mirrors.show(world, from, id, kept, place, person, vehicle, thing)
        }
        Parcel::Gone { from, id, .. } => mirrors.gone(world, from, id),
        Parcel::Places { from, bytes, .. } => mirrors.places(world, from, &bytes, now),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The very words of a host of 0.5.86, as a guest of today shows them.
    #[test]
    fn an_old_hosts_refusal_names_both_versions() {
        let old = "The host runs a different version of the game (theirs speaks protocol 1, yours 2). \
                   Update so that both are the same.";
        let shown = plainly(old.into(), "0.5.87");
        assert!(shown.contains("The host has 0.5.86 or earlier; you have 0.5.87."), "{shown}");
        assert_eq!(plainly("The game is full.".into(), "0.5.87"), "The game is full.");
    }

    /// Both ways between 0.5.87, which speaks protocol 2, and the next: the guest reads both versions.
    #[test]
    fn a_guest_reads_both_versions_whichever_is_older() {
        // A host of 0.5.87 refuses a newer guest in these words; the guest puts its own version in.
        let shown = plainly(another_version("0.5.87", "a newer one"), "0.5.88");
        assert!(shown.contains("The host has 0.5.87; you have 0.5.88."), "{shown}");
        // A newer host knows protocol 2 by name, and a guest of 0.5.87 shows the sentence as it comes.
        let shown = another_version("0.5.88", older_or_newer(2, 3));
        assert!(shown.contains("The host has 0.5.88; you have 0.5.87."), "{shown}");
    }
}
