//! Lightyear, in a small Bevy app of its own.
//!
//! It is built when a game is opened or joined and dropped at the end. So with `Side::Alone` there is nothing that could run, and
//! the library's clocks and fixed steps never touch the game's. Only this file names Lightyear.

use super::parcel::Parcel;
use super::{Conditioner, MemoryHub};
use bevy::app::SubApp;
use bevy::prelude::*;
use lightyear::crossbeam::CrossbeamIo;
use lightyear::prelude::client::{ClientPlugins, NetcodeClient, NetcodeConfig as ClientNetcode};
use lightyear::prelude::server::{ClientOf, NetcodeConfig as ServerNetcode, NetcodeServer, ServerPlugins, ServerUdpIo, Start};
use lightyear::prelude::*;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

/// Without an answer for so long, the other side is gone. Long, because a game may stand still while it loads a new district or its
/// window is dragged.
const TIMEOUT_SECONDS: i32 = 20;
/// So long a token to get in is good: a host that stands still for a while must still take it.
const TOKEN_SECONDS: i32 = 90;
/// Netcode only tells our game apart from others on the same port. Versions are told apart by our own greeting, in plain words.
const GAME: u64 = 0x4f43_434f_4f50_0001;
/// Not a secret: friends play together.
const KEY: [u8; 32] = *b"opencity-friends-in-one-city-key";

/// Reliable and in order: everything that must arrive.
struct Sure;
/// May be lost or overtaken: places and the roster.
struct Loose;

/// Bytes and packets on the wire, without the 28 bytes of each UDP/IP header.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct WireStats {
    pub sent_bytes: u64,
    pub received_bytes: u64,
    pub sent_packets: u64,
    pub received_packets: u64,
}

#[derive(Resource, Default)]
struct Inbox(Vec<(Entity, Parcel)>);

pub struct Net {
    /// A `SubApp` rather than an `App`, which could not leave the thread it was made on.
    app: SubApp,
    /// The server, or the client's connection.
    main: Entity,
    hosting: bool,
    conditioner: Option<Conditioner>,
    memory: Option<MemoryHub>,
}

/// How the guest's connection stands.
pub enum State {
    Trying,
    Up,
    Denied,
    Down,
}

fn app(hosting: bool) -> SubApp {
    let tick_duration = Duration::from_secs_f64(1.0 / 30.0);
    let mut app = App::new();
    app.set_error_handler(bevy::ecs::error::warn);
    app.add_plugins(bevy::app::TaskPoolPlugin::default());
    if hosting {
        app.add_plugins(ServerPlugins { tick_duration });
    } else {
        app.add_plugins(ClientPlugins { tick_duration });
    }
    let reliable = ReliableSettings { rtt_resend_min_delay: Duration::from_millis(120), ..default() };
    app.add_channel::<Sure>(ChannelSettings { mode: ChannelMode::OrderedReliable(reliable), ..default() })
        .add_direction(NetworkDirection::Bidirectional);
    app.add_channel::<Loose>(ChannelSettings { mode: ChannelMode::UnorderedUnreliable, ..default() })
        .add_direction(NetworkDirection::Bidirectional);
    app.register_message::<Parcel>().add_direction(NetworkDirection::Bidirectional);
    app.init_resource::<Inbox>().init_resource::<WireStats>();
    // The library empties its receivers at the end of the frame, so they are read here.
    app.add_systems(Update, collect);
    app.add_systems(PreUpdate, count_received.after(LinkSystems::Receive).before(ConnectionSystems::Receive));
    app.add_systems(PostUpdate, count_sent.after(ConnectionSystems::Send).before(LinkSystems::Send));
    app.finish();
    app.cleanup();
    std::mem::take(app.main_mut())
}

fn collect(mut inbox: ResMut<Inbox>, mut links: Query<(Entity, &mut MessageReceiver<Parcel>)>) {
    for (link, mut receiver) in &mut links {
        inbox.0.extend(receiver.receive().map(|parcel| (link, parcel)));
    }
}

fn count_sent(mut stats: ResMut<WireStats>, mut links: Query<&mut Link>) {
    for mut link in &mut links {
        for _ in 0..link.send.len() {
            if let Some(packet) = link.send.pop() {
                stats.sent_bytes += packet.len() as u64;
                stats.sent_packets += 1;
                link.send.push(packet);
            }
        }
    }
}

fn count_received(mut stats: ResMut<WireStats>, mut links: Query<&mut Link>) {
    for mut link in &mut links {
        for _ in 0..link.recv.len() {
            if let Some(packet) = link.recv.pop() {
                stats.received_bytes += packet.len() as u64;
                stats.received_packets += 1;
                link.recv.push_raw(packet);
            }
        }
    }
}

fn conditioned(c: Conditioner) -> RecvLinkConditioner {
    RecvLinkConditioner::new(LinkConditionerConfig { incoming_latency: c.delay, incoming_jitter: c.jitter, good_loss: c.loss, ..default() })
}

/// Where a host listens: the whole network, or with `local` this machine only, which Windows asks nobody about.
fn listening(port: u16, local: bool) -> SocketAddr {
    SocketAddr::new(IpAddr::V4(if local { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED }), port)
}

/// A guest's own end: on this machine only when the host is, for the same reason.
fn own_end(server: SocketAddr) -> SocketAddr {
    let ip = match (server.ip().is_loopback(), server.is_ipv4()) {
        (true, true) => IpAddr::V4(Ipv4Addr::LOCALHOST),
        (true, false) => IpAddr::V6(Ipv6Addr::LOCALHOST),
        (false, true) => IpAddr::V4(Ipv4Addr::UNSPECIFIED),
        (false, false) => IpAddr::V6(Ipv6Addr::UNSPECIFIED),
    };
    SocketAddr::new(ip, 0)
}

impl Net {
    pub fn host(port: u16, local: bool, conditioner: Option<Conditioner>, memory: Option<MemoryHub>) -> Result<Net, String> {
        let address = listening(port, local);
        if memory.is_none() {
            // Asked first, because the library has no way to say that the port is taken.
            std::net::UdpSocket::bind(address).map_err(|e| format!("Cannot open UDP port {port}: {e}. Is another game open on it?"))?;
        }
        let mut app = app(true);
        let server = NetcodeServer::new(ServerNetcode {
            protocol_id: GAME,
            private_key: KEY,
            client_timeout_secs: TIMEOUT_SECONDS,
            // More than may play, so that the next one can be told why not.
            max_clients: 8,
            server_addr_check: false,
            ..default()
        });
        let world = app.world_mut();
        let main = if let Some(hub) = &memory {
            hub.open();
            world.spawn((server, Endpoint::default(), Linked)).id()
        } else {
            world.spawn((server, LocalAddr(address), ServerUdpIo)).id()
        };
        // This also starts the socket.
        world.trigger(Start { entity: main });
        Ok(Net { app, main, hosting: true, conditioner, memory })
    }

    pub fn join(server: SocketAddr, conditioner: Option<Conditioner>, memory: Option<MemoryHub>) -> Result<Net, String> {
        let mut app = app(false);
        let id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_nanos() as u64)
            ^ (u64::from(std::process::id()) << 40)
            ^ (&app as *const SubApp as u64);
        let netcode = NetcodeClient::new(
            Authentication::Manual { server_addr: server, client_id: id.max(1), private_key: KEY, protocol_id: GAME },
            ClientNetcode { client_timeout_secs: TIMEOUT_SECONDS, token_expire_secs: TOKEN_SECONDS, ..default() },
        )
        .map_err(|e| format!("Cannot connect: {e}"))?;
        let link = Link::default().with_conditioner(conditioner.map(conditioned));
        let world = app.world_mut();
        let main = if let Some(hub) = &memory {
            let (mine, theirs) = CrossbeamIo::new_pair();
            hub.knock(mine.clone(), theirs);
            world.spawn((netcode, link, mine)).id()
        } else {
            world.spawn((netcode, link, LocalAddr(own_end(server)), UdpIo::default())).id()
        };
        world.trigger(Connect { entity: main });
        world.flush();
        Ok(Net { app, main, hosting: false, conditioner, memory })
    }

    /// Receives what has come and sends what waits.
    pub fn pump(&mut self) {
        if self.hosting
            && let Some(hub) = &self.memory
        {
            for io in hub.arrivals() {
                let link = Link::default().with_conditioner(self.conditioner.map(conditioned));
                let world = self.app.world_mut();
                let entity = world.spawn((LinkOf { endpoint: self.main }, link, io)).id();
                world.trigger(LinkStart { entity });
            }
        }
        self.app.update();
        // Links which the socket made itself.
        if let (true, Some(c)) = (self.hosting, self.conditioner) {
            let world = self.app.world_mut();
            let mut links = world.query_filtered::<&mut Link, With<LinkOf>>();
            for mut link in links.iter_mut(world) {
                if link.recv.conditioner.is_none() {
                    link.recv.conditioner = Some(conditioned(c));
                }
            }
        }
    }

    pub fn received(&mut self) -> Vec<(Entity, Parcel)> {
        std::mem::take(&mut self.app.world_mut().resource_mut::<Inbox>().0)
    }

    pub fn stats(&self) -> WireStats {
        *self.app.world().resource::<WireStats>()
    }

    /// The host's connected guests.
    pub fn links(&mut self) -> Vec<Entity> {
        let world = self.app.world_mut();
        let mut query = world.query_filtered::<Entity, (With<ClientOf>, With<Connected>)>();
        query.iter(world).collect()
    }

    /// The guest's connection.
    pub fn state(&self) -> State {
        let main = self.app.world().entity(self.main);
        if main.contains::<Connected>() {
            State::Up
        } else if let Some(gone) = main.get::<Disconnected>() {
            if format!("{:?}", gone.reason).contains("ConnectionDenied") { State::Denied } else { State::Down }
        } else {
            State::Trying
        }
    }

    /// The guest's own connection, to send to.
    pub fn up(&self) -> Entity {
        self.main
    }

    pub fn send(&mut self, link: Entity, parcel: Parcel) {
        let loose = matches!(parcel, Parcel::Places { .. } | Parcel::Here { .. } | Parcel::Roster { .. });
        if let Some(mut sender) = self.app.world_mut().get_mut::<MessageSender<Parcel>>(link) {
            if loose {
                sender.send::<Loose>(parcel);
            } else {
                sender.send::<Sure>(parcel);
            }
        }
    }

    /// Keeps the connection going until what waits has arrived, also if a packet of it is lost on the way, and then drops it.
    ///
    /// The library's own disconnect is not sent: the other side may read it in the same frame as the last words, and would then
    /// throw the connection away before reading them. `Bye` comes after the words on the same channel; if it is lost all the
    /// same, silence says it a few seconds later.
    pub fn close(mut self) {
        let world = self.app.world_mut();
        let mut links = world.query_filtered::<&Link, With<Connected>>();
        let slowest = links.iter(world).map(|l| l.stats.rtt).max();
        if let Some(rtt) = slowest {
            let linger = (rtt * 3 + Duration::from_millis(200)).min(Duration::from_millis(700));
            let start = std::time::Instant::now();
            while start.elapsed() < linger {
                self.app.update();
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A player's own game is open to the network, or nobody could join a friend; a test's and a script's is not.
    #[test]
    fn who_can_reach_the_sockets() {
        let settings = crate::wire::WireSettings::default();
        assert_eq!(listening(5000, settings.local), "0.0.0.0:5000".parse().unwrap());
        assert_eq!(listening(5000, true), "127.0.0.1:5000".parse().unwrap());
        for (server, own) in
            [("127.0.0.1:5000", "127.0.0.1:0"), ("[::1]:5000", "[::1]:0"), ("192.168.1.9:5000", "0.0.0.0:0"), ("[fd00::9]:5000", "[::]:0")]
        {
            assert_eq!(own_end(server.parse().unwrap()), own.parse().unwrap(), "{server}");
        }
    }
}
