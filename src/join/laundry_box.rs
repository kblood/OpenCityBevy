//! The money boxes of the homes and garages he owns, joined to the laundry: each box holds the dirty money of its stash. The economy
//! shows the choice at a box (E, see `oc_economy::plugin::Safes`); this file keeps the stashes in step with the homes he owns, and
//! does what is chosen. The money moves between the purse (the wallet) and the stash, and nowhere else.

use bevy::prelude::*;
use oc_contract::{Phase, Wallet};
use oc_economy::{
    estate::HOMES,
    money::dollars,
    plugin::{SafeAsk, SafeHeld, SafeSaid, SafeWhat, Safes},
    strongbox::CAPACITY,
};
use oc_laundry::{plugin::Laundering, stash::STASH_CAPACITY};

pub struct LaundryBoxJoin;
impl Plugin for LaundryBoxJoin {
    fn build(&self, app: &mut App) {
        // The box is the laundry's stash, so its capacity is the stash's: checked here, where both are in sight.
        assert_eq!(CAPACITY, STASH_CAPACITY, "the money box holds what a stash holds");
        let ready = resource_exists::<Laundering>.and_then(resource_exists::<Safes>).and_then(resource_exists::<Wallet>);
        app.add_systems(Update, (keep, asks).chain().in_set(Phase::React).run_if(ready));
    }
}

/// Every home he owns with a box has its stash, and the boxes show what they hold.
fn keep(mut safes: ResMut<Safes>, mut laundering: ResMut<Laundering>, wallet: Res<Wallet>) {
    safes.on = true;
    let l = &mut laundering.0;
    l.dirty = wallet.dirty;
    let owned = safes.owned.clone();
    for id in &owned {
        let name = HOMES.iter().find(|h| h.id == *id).map_or(*id, |h| h.name);
        l.open_stash(id, name);
    }
    safes.boxes = owned
        .iter()
        .filter_map(|id| {
            let pool = l.stashes.iter().find(|s| s.id == *id)?.pool;
            Some((*id, SafeHeld { pool, room: STASH_CAPACITY - pool, purse: l.dirty }))
        })
        .collect();
}

/// What he chose at a box, done with the laundry's rules: the answer goes on the choice.
fn asks(
    mut asks: MessageReader<SafeAsk>,
    mut said: MessageWriter<SafeSaid>,
    mut laundering: ResMut<Laundering>,
    mut wallet: ResMut<Wallet>,
) {
    for ask in asks.read() {
        let l = &mut laundering.0;
        l.dirty = wallet.dirty;
        let done = match ask.what {
            SafeWhat::Put(n) => l.deposit(ask.id, n).map(|put| format!("Put in {}.", dollars(put))),
            SafeWhat::PutAll => l.deposit(ask.id, i64::MAX).map(|put| format!("Put in {}.", dollars(put))),
            SafeWhat::TakeAll => l.withdraw(ask.id, i64::MAX).map(|taken| format!("Taken out {}.", dollars(taken))),
        };
        wallet.dirty = l.dirty;
        let text = match done {
            Ok(words) => {
                let pool = l.stashes.iter().find(|s| s.id == ask.id).map_or(0, |s| s.pool);
                format!("{words} The box holds {}.", dollars(pool))
            }
            Err(refusal) => refusal.text(),
        };
        said.write(SafeSaid { id: ask.id, text });
    }
}
