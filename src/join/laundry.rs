//! Joins the laundry to the world: the hideouts it hears of, the hideout the player stands in, the police's sighting of the player
//! (a pocket search), and a car started at the car barn (the car barn pays for it).

use bevy::prelude::*;
use oc_contract::{Body, Notice, Phase, Player, Town, Wallet, Wanted};
use oc_hideouts::{
    layout::LAYOUTS,
    wants::{HideoutNews, What as Visit},
};
use oc_laundry::plugin::{Laundering, Presence, settle};
use oc_police::wants::Spotted;
use oc_theft::wants::{Done, What as Theft};

pub struct LaundryJoin;
impl Plugin for LaundryJoin {
    fn build(&self, app: &mut App) {
        let ready = resource_exists::<Laundering>.and_then(resource_exists::<Town>);
        app.add_systems(Update, (hear, stand, seen, stolen).chain().in_set(Phase::React).run_if(ready));
    }
}

/// A cleared hideout: its place can be taken over now.
fn hear(mut news: MessageReader<HideoutNews>, mut laundering: ResMut<Laundering>) {
    for n in news.read().filter(|n| n.what == Visit::Cleared) {
        laundering.0.cleared(&n.hideout);
    }
}

/// The hideout whose ground the player stands on, if any.
fn stand(me: Query<&Body, With<Player>>, mut presence: ResMut<Presence>) {
    let here = me.single().ok().and_then(|body| {
        LAYOUTS
            .iter()
            .find(|l| {
                let d = (body.at.xz() - l.at.xz()).abs();
                d.x <= l.half.x && d.y <= l.half.y
            })
            .map(|l| l.id.to_string())
    });
    if presence.hideout != here {
        presence.hideout = here;
    }
}

/// An officer sees the player: with more than $1,000 dirty in the pocket, the pocket is searched.
fn seen(
    mut spotted: MessageReader<Spotted>,
    mut laundering: ResMut<Laundering>,
    mut wallet: ResMut<Wallet>,
    mut wanted: ResMut<Wanted>,
    mut notice: MessageWriter<Notice>,
) {
    if spotted.read().count() == 0 {
        return;
    }
    let l = &mut laundering.0;
    l.dirty = wallet.dirty;
    let events = l.search();
    wallet.dirty = l.dirty;
    settle(&events, l, &mut wallet, &mut wanted, &mut notice);
}

/// A car is started at the car barn, while the player is there: the barn pays for it.
fn stolen(
    mut done: MessageReader<Done>,
    presence: Res<Presence>,
    mut laundering: ResMut<Laundering>,
    mut wallet: ResMut<Wallet>,
    mut wanted: ResMut<Wanted>,
    mut notice: MessageWriter<Notice>,
) {
    if presence.hideout.as_deref() != Some("car-barn") {
        return;
    }
    for _ in done.read().filter(|d| matches!(d.what, Theft::Started { .. })) {
        let l = &mut laundering.0;
        l.dirty = wallet.dirty;
        let events = l.car_taken();
        wallet.dirty = l.dirty;
        settle(&events, l, &mut wallet, &mut wanted, &mut notice);
    }
}
