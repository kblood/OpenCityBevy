//! The wire over real UDP on this machine, with the settings the game uses: a host that stands still just after opening, a guest
//! who knocks before the game is open, and one who goes and comes back. No window and no sound. These take their time.

#![cfg(feature = "wire")]

use bevy::prelude::*;
use oc_net::seam::{Friends, Join, Leave, Open, Side};
use oc_net::wire::{WirePlugin, WireSettings};
use std::time::{Duration, Instant};

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((bevy::app::TaskPoolPlugin::default(), WirePlugin));
    // On this machine only: Windows asks the person at it about every new program that listens to the network.
    app.world_mut().resource_mut::<WireSettings>().local = true;
    app
}

/// A port that was free just now.
fn port() -> u16 {
    std::net::UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
}

fn open(app: &mut App, port: u16) {
    app.world_mut().write_message(Open { port, name: "Hanne".into() });
}

fn join(app: &mut App, port: u16) {
    app.world_mut().write_message(Join { address: format!("127.0.0.1:{port}"), name: "Guest".into() });
}

fn side(app: &App) -> Side {
    *app.world().resource::<Side>()
}

fn friends(app: &App) -> usize {
    app.world().resource::<Friends>().0.len()
}

/// Goes on with these, and only these, for so long.
fn run(apps: &mut [&mut App], seconds: f32) {
    let start = Instant::now();
    while start.elapsed().as_secs_f32() < seconds {
        apps.iter_mut().for_each(|a| a.update());
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[track_caller]
fn until_both(host: &mut App, guest: &mut App, seconds: f32, what: &str, done: impl Fn(&App, &App) -> bool) {
    let start = Instant::now();
    while !done(host, guest) {
        assert!(start.elapsed().as_secs_f32() < seconds, "never: {what}; host {:?}, guest {:?}", side(host), side(guest));
        run(&mut [host, guest], 0.05);
    }
}

fn both_in(host: &App, guest: &App) -> bool {
    side(guest) == Side::Guest(1) && friends(host) == 2 && friends(guest) == 2
}

#[test]
fn a_host_that_stands_still_for_half_a_minute_after_opening_is_still_reached() {
    let (mut host, mut guest, port) = (app(), app(), port());
    open(&mut host, port);
    host.update();
    join(&mut guest, port);
    run(&mut [&mut guest], 30.0);
    assert_eq!(side(&guest), Side::Alone, "nobody has answered yet");
    until_both(&mut host, &mut guest, 30.0, "the guest gets in", both_in);
    // Nothing of the earlier attempts is left as a third player.
    run(&mut [&mut host, &mut guest], 25.0);
    assert!(both_in(&host, &guest), "host {}, guest {}", friends(&host), friends(&guest));
}

#[test]
fn a_guest_who_comes_before_the_game_is_open_gets_in() {
    let (mut host, mut guest, port) = (app(), app(), port());
    join(&mut guest, port);
    run(&mut [&mut guest], 15.0);
    open(&mut host, port);
    until_both(&mut host, &mut guest, 30.0, "the guest gets in", both_in);
}

#[test]
fn a_guest_who_goes_and_comes_back_is_let_in_again() {
    let (mut host, mut guest, port) = (app(), app(), port());
    open(&mut host, port);
    host.update();
    join(&mut guest, port);
    until_both(&mut host, &mut guest, 15.0, "the guest gets in", both_in);
    guest.world_mut().write_message(Leave);
    until_both(&mut host, &mut guest, 30.0, "the guest has gone", |h, g| side(g) == Side::Alone && friends(h) == 1);
    join(&mut guest, port);
    until_both(&mut host, &mut guest, 15.0, "the guest is back", both_in);
}
