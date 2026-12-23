//! Joins the missions to the economy, which owns the saves and the player's cars: the game is laid aside while a finished mission is
//! played again, and one of the player's own cars is set down for whoever brings it.

use crate::core::Between;
use bevy::prelude::*;
use oc_contract::*;
use oc_economy::{
    dealer::name_of,
    garage::OwnedCar,
    plugin::{Disk, Garaged},
    wants as economy,
};
use oc_missions::{
    plugin::MISSIONS,
    wants::{CarFetched, FetchCar, Kept, Memory, OwnCar, OwnCars, Stands},
};

pub struct ReplayJoin;
impl Plugin for ReplayJoin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (kept, cars, fetched).in_set(Between::Begin)).add_systems(Update, (memory, fetch).in_set(Between::Answer));
    }
}

fn memory(mut asked: MessageReader<Memory>, mut aside: MessageWriter<economy::LayAside>) {
    aside.write_batch(asked.read().map(|m| match m {
        Memory::Keep => economy::LayAside::Keep,
        Memory::Back => economy::LayAside::Back,
        Memory::Drop => economy::LayAside::Drop,
    }));
}
fn kept(disk: Option<Res<Disk>>, mut kept: ResMut<Kept>) {
    kept.set_if_neq(Kept(disk.is_some_and(|d| d.laid_aside())));
}

/// Twice a second is enough for the phone.
fn cars(garaged: Option<Res<Garaged>>, clock: Res<Clock>, mut look: Local<f64>, mut own: ResMut<OwnCars>) {
    let Some(garaged) = garaged.filter(|_| !(0.0..0.5).contains(&(clock.seconds - *look))) else { return };
    *look = clock.seconds;
    let stands = |c: &OwnedCar| c.stands().map_or(Stands::Towed, |(at, _)| Stands::At(at));
    let his = garaged.fleet.cars.iter().map(|c| OwnCar { id: c.id, name: name_of(&c.model), stands: stands(c) });
    let lost = garaged.wrecks().iter().map(|name| OwnCar { id: 0, name: name.clone(), stands: Stands::Wrecked });
    own.set_if_neq(OwnCars(his.chain(lost).collect()));
}

fn fetch(mut asked: MessageReader<FetchCar>, mut fetch: MessageWriter<economy::FetchCar>) {
    let to = |f: &FetchCar| f.driven.then_some(MISSIONS);
    fetch.write_batch(asked.read().map(|f| economy::FetchCar { id: f.car, at: f.at, yaw: f.yaw, to: to(f) }));
}
fn fetched(mut there: MessageReader<economy::CarFetched>, mut fetched: MessageWriter<CarFetched>) {
    fetched.write_batch(there.read().map(|f| CarFetched { car: f.id, body: f.body }));
}
