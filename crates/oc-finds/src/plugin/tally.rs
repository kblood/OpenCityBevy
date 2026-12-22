//! Counts crimes, keeps the book in the save, and writes the page about it.

use super::*;

const KEY: &str = "finds";
/// The same crime again within so many seconds is still the same one.
const SAME: f64 = 10.0;

/// Arrests, money and ways are the tally's.
pub(crate) fn law(
    (mut now, mut book): (ResMut<Now>, ResMut<Book>),
    clock: Res<Clock>,
    me: Query<Entity, With<Player>>,
    mut crimes: MessageReader<Crime>,
) {
    let (me, seconds) = (me.single().ok(), clock.seconds);
    for c in crimes.read().filter(|c| Some(c.by) == me) {
        match now.crimes.iter_mut().find(|k| k.0 == c.kind) {
            Some(known) => {
                if seconds > known.1 + SAME {
                    book.crimes += 1;
                }
                known.1 = seconds;
            }
            None => {
                book.crimes += 1;
                now.crimes.push((c.kind, seconds));
            }
        }
    }
}

/// The player drives Odile's car away: it is theirs like any other.
pub(crate) fn fetched(
    (mut now, mut book): (ResMut<Now>, ResMut<Book>),
    mut got_in: MessageReader<GotIn>,
    player: Query<(), With<Player>>,
    (mut release, mut given): (MessageWriter<Release>, MessageWriter<Given>),
) {
    for g in got_in.read() {
        if now.car == Some(g.car) && player.contains(g.who) {
            now.car = None;
            book.car = true;
            release.write(Release { entity: g.car, to: "core" });
            given.write(Given(g.car));
        }
    }
}

/// Nothing is written for a player who has done nothing yet.
pub(crate) fn save(mut asked: MessageReader<Saving>, book: Res<Book>, mut parts: ResMut<SaveParts>) {
    if asked.read().count() == 0 {
        return;
    }
    if *book == Book::default() {
        parts.0.remove(KEY);
        return;
    }
    match serde_json::to_value(&*book) {
        Ok(v) => drop(parts.0.insert(KEY.into(), v)),
        Err(e) => error!("finds: not saved: {e}"),
    }
}

pub(crate) fn restore(
    mut told: MessageReader<Restored>,
    parts: Res<SaveParts>,
    (mut book, mut now, mut scene, mut blips): (ResMut<Book>, ResMut<Now>, ResMut<Scene>, ResMut<Blips>),
) {
    if told.read().count() == 0 {
        return;
    }
    let part = parts.0.get(KEY).map(|v| serde_json::from_value::<Book>(v.clone()));
    *book = match part {
        Some(Ok(book)) => book.checked(),
        Some(Err(e)) => {
            warn!("finds: its part of the save is not readable: {e}");
            Book::default()
        }
        None => Book::default(),
    };
    // Odile stays, and so does the car if it is still to be fetched; all else begins anew.
    let (odile, car) = (now.odile, now.car);
    *now = Now { odile, car, ..default() };
    *scene = Scene::default();
    blips.0.retain(|key, _| !key.starts_with("finds."));
}

/// Written once when the game is paused. Nobody reads it while the game goes on.
pub(crate) fn page(mut now: ResMut<Now>, book: Res<Book>, pressed: Res<Pressed>, facts: Res<Facts>, mut page: ResMut<Page>) {
    let menu = pressed.focus == Focus::Paused;
    if menu && !std::mem::replace(&mut now.menu, menu) {
        page.0 = book.page(facts.missions);
    }
    now.menu = menu;
}
