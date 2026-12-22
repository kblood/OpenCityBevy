//! The statistics page: first what finds knows is left to do, then what the tally counted.

use bevy::prelude::*;
use oc_contract::*;
use oc_finds::wants::Page;
use oc_hud::wants::Record;
use oc_tally::Tally;

/// Written when the game is paused, and once more if finds wrote its lines a moment later: nothing is counted after that.
pub fn record(pressed: Res<Pressed>, (page, tally): (Res<Page>, Res<Tally>), mut record: ResMut<Record>, mut paused: Local<bool>) {
    let now = pressed.focus == Focus::Paused;
    if now && (!*paused || page.is_changed()) {
        record.0 = page.0.iter().cloned().chain(tally.rows()).collect();
    }
    *paused = now;
}
