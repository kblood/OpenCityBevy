//! The wire: opening and joining a game, and carrying the seam's words and the mirrors between the machines.
//!
//! The host is a star's middle: guests talk to it alone, and it passes on what is between two of them. Add [`WirePlugin`], write
//! [`Open`], [`Join`] or [`Leave`], and read [`Side`](crate::seam::Side). The mirrors part must have written this frame's mirrors
//! before [`WireSystems::Send`] runs (it is in `PostUpdate`); the copies of the others' are there from [`WireSystems::Receive`] on.

mod mirror;
mod net;
mod parcel;
mod session;

pub use net::WireStats;

use crate::protocol::PROTOCOL;
use crate::seam::{self, Join, Leave, Open};
use bevy::ecs::message::MessageCursor;
use bevy::prelude::*;
use lightyear::crossbeam::CrossbeamIo;
use session::Session;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

pub const DEFAULT_PORT: u16 = 47800;

/// A bad connection made on purpose, for tests: what comes in is delayed and partly lost.
#[derive(Clone, Copy, Debug, Default)]
pub struct Conditioner {
    pub delay: Duration,
    pub jitter: Duration,
    /// 0 to 1.
    pub loss: f32,
}

#[derive(Default)]
struct Hub {
    open: bool,
    arrivals: Vec<CrossbeamIo>,
    /// Every end ever made. A UDP socket only goes quiet when the other side closes, and so must these.
    ends: Vec<CrossbeamIo>,
}

/// Connections inside one program instead of the network, for tests: give the same one to every `App`.
#[derive(Clone, Default)]
pub struct MemoryHub(Arc<Mutex<Hub>>);

impl MemoryHub {
    fn hub(&self) -> std::sync::MutexGuard<'_, Hub> {
        self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
    fn open(&self) {
        *self.hub() = Hub { open: true, ..default() };
    }
    /// Without an open game nobody answers.
    fn knock(&self, mine: CrossbeamIo, theirs: CrossbeamIo) {
        let mut hub = self.hub();
        hub.ends.extend([mine, theirs.clone()]);
        if hub.open {
            hub.arrivals.push(theirs);
        }
    }
    fn arrivals(&self) -> Vec<CrossbeamIo> {
        std::mem::take(&mut self.hub().arrivals)
    }
}

/// Read when a game is opened or joined. The game has no need to touch it.
#[derive(Resource, Clone)]
pub struct WireSettings {
    pub protocol: u32,
    /// The version of the game, as a player knows it: for the sentence that turns away another one.
    pub game: String,
    pub conditioner: Option<Conditioner>,
    pub memory: Option<MemoryHub>,
    /// So many seconds a guest goes on trying before giving up: a host may be slow to open, on a slow disk.
    pub trying: f64,
    /// A host listens on this machine only: for tests and scripts. A player's game never sets it.
    pub local: bool,
}

impl Default for WireSettings {
    fn default() -> Self {
        Self { protocol: PROTOCOL, game: String::new(), conditioner: None, memory: None, trying: 180.0, local: false }
    }
}

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum WireSystems {
    /// In `PreUpdate`.
    Receive,
    /// In `PostUpdate`.
    Send,
}

/// The lock is only there to make this an ordinary resource, which may be reached from any thread; nothing waits for it.
#[derive(Resource, Default)]
struct Wire(Mutex<Option<Session>>);

impl Wire {
    fn peek(&self) -> MutexGuard<'_, Option<Session>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn take(world: &mut World) -> Option<Session> {
    world.resource_mut::<Wire>().peek().take()
}

fn put_back(world: &mut World, session: Option<Session>) {
    *world.resource_mut::<Wire>().peek() = session;
}

/// Where the reading of the requests has come to.
#[derive(Resource, Default)]
struct Requests {
    open: MessageCursor<Open>,
    join: MessageCursor<Join>,
    leave: MessageCursor<Leave>,
}

/// Seconds since anything came from the one in the game who has been silent the longest. `None` while nobody else is in.
pub fn silence(world: &World) -> Option<f64> {
    world.get_resource::<Wire>().and_then(|w| w.peek().as_ref().and_then(Session::silence))
}

/// Bytes on the wire in the game that runs now.
pub fn stats(world: &World) -> WireStats {
    world.get_resource::<Wire>().and_then(|w| w.peek().as_ref().map(Session::stats)).unwrap_or_default()
}

pub struct WirePlugin;

impl Plugin for WirePlugin {
    fn build(&self, app: &mut App) {
        seam::add(app);
        app.init_resource::<WireSettings>()
            .init_resource::<Requests>()
            .init_resource::<Wire>()
            .add_systems(PreUpdate, receive.in_set(WireSystems::Receive).run_if(wanted))
            .add_systems(PostUpdate, send.in_set(WireSystems::Send).run_if(playing))
            .add_systems(Last, quit.run_if(playing.and_then(on_message::<AppExit>)));
    }
}

fn playing(wire: Res<Wire>) -> bool {
    wire.peek().is_some()
}

/// Alone and not asked for anything, nothing runs.
fn wanted(wire: Res<Wire>, open: Res<Messages<Open>>, join: Res<Messages<Join>>, leave: Res<Messages<Leave>>) -> bool {
    wire.peek().is_some() || !open.is_empty() || !join.is_empty() || !leave.is_empty()
}

fn receive(world: &mut World) {
    let mut session = take(world);
    let (leave, open, join) = world.resource_scope(|world, mut requests: Mut<Requests>| {
        (
            requests.leave.read(world.resource::<Messages<Leave>>()).count() > 0,
            requests.open.read(world.resource::<Messages<Open>>()).last().cloned(),
            requests.join.read(world.resource::<Messages<Join>>()).last().cloned(),
        )
    });
    if (leave || open.is_some() || join.is_some())
        && let Some(mut old) = session.take()
    {
        old.end(world);
    }
    if let Some(open) = open {
        session = Session::open(world, open.port, &open.name);
    } else if let Some(join) = join {
        session = Some(Session::join(world, &join.address, &join.name));
    }
    if session.as_mut().is_some_and(|s| !s.receive(world)) {
        session = None;
    }
    put_back(world, session);
}

fn send(world: &mut World) {
    let mut session = take(world);
    if let Some(session) = &mut session {
        session.send(world);
    }
    put_back(world, session);
}

fn quit(world: &mut World) {
    if let Some(mut session) = take(world) {
        session.end(world);
    }
}
