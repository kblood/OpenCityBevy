//! The `friend wire` step's numbers: bytes a second each way (UDP payload) and the ping, into the log.

use bevy::prelude::*;

#[cfg(not(target_arch = "wasm32"))]
#[derive(Resource)]
struct Mark(oc_net::wire::WireStats);

#[cfg(not(target_arch = "wasm32"))]
pub fn mark(world: &mut World) {
    let now = oc_net::wire::stats(world);
    world.insert_resource(Mark(now));
}

#[cfg(not(target_arch = "wasm32"))]
pub fn report(world: &mut World, seconds: f32) {
    let now = oc_net::wire::stats(world);
    let was = world.get_resource::<Mark>().map(|m| m.0).unwrap_or_default();
    let per = |a: u64, b: u64| a.saturating_sub(b) as f32 / seconds;
    let ping: Vec<u32> = world.resource::<oc_hud::party::Party>().players.iter().filter(|p| !p.me).map(|p| p.ping).collect();
    info!(
        "wire over {seconds} s: sent {:.0} B/s in {:.0} packets/s, received {:.0} B/s in {:.0} packets/s, ping {ping:?} ms",
        per(now.sent_bytes, was.sent_bytes),
        per(now.sent_packets, was.sent_packets),
        per(now.received_bytes, was.received_bytes),
        per(now.received_packets, was.received_packets),
    );
}

#[cfg(target_arch = "wasm32")]
pub fn mark(_: &mut World) {}
#[cfg(target_arch = "wasm32")]
pub fn report(_: &mut World, _: f32) {}
