//! The statistics page shows what the tally counted.

use bevy::prelude::*;
use oc_contract::*;
use oc_hud::wants::Record;
use oc_tally::Tally;

/// Written once when the game is paused: nothing is counted after that.
pub fn record(pressed: Res<Pressed>, tally: Res<Tally>, mut record: ResMut<Record>, mut paused: Local<bool>) {
    let now = pressed.focus == Focus::Paused;
    if now && !*paused {
        record.0 = tally.rows();
    }
    *paused = now;
}
