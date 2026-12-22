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

#[cfg(test)]
mod tests {
    use super::*;
    use oc_finds::{
        book::{Book, Missions},
        crickets::COUNT,
        ramps::RAMPS,
        trials::{COURSES, Medal},
    };
    use oc_hud::canvas::{cut, width};
    use std::collections::HashSet;

    /// The most there can be to tell, on the smallest picture, which is also that of the largest letters. It scrolls.
    #[test]
    fn one_page_tells_all_once_and_nothing_is_cut() {
        let mut book = Book { found: (1 << COUNT) - 1, crimes: 1_234, ..Default::default() };
        book.jumps = (0..RAMPS.len() as u8).map(|k| (k, 123.4)).collect();
        book.times = (0u8..).zip(&COURSES).map(|(k, c)| (k, c.time(Medal::Silver) - 0.1)).collect();
        let tally = Tally { seconds: 1e6, way: [1e6; 5], fastest: 70.0, earned: 12_345_678, spent: 12_345_678, ..Default::default() };
        let mut app = App::new();
        app.insert_resource(Pressed { focus: Focus::Paused, ..Default::default() })
            .insert_resource(Page(book.page(Missions { done: 100, of: 100 })))
            .insert_resource(tally)
            .init_resource::<Record>()
            .add_systems(Update, record);
        app.update();
        let rows = &app.world().resource::<Record>().0;
        let names: HashSet<&str> = rows.iter().map(|r| r.0.as_str()).collect();
        assert!(names.len() == rows.len() && names.contains("Tin crickets") && names.contains("At the wheel") && names.contains("Arrests"));
        // As the HUD's sheet shares out a row of 240 dots.
        let room = 220;
        for (left, right) in rows {
            assert_eq!(&cut(right, room * 6 / 10), right, "{left}");
            assert_eq!(&cut(left, room - width(right) - 6), left, "{right}");
        }
    }
}
