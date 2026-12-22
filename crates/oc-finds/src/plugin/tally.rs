//! Counts what the player does, keeps it in the save, and writes the page about it.

use super::*;

const KEY: &str = "finds";
/// Farther than this in one frame is no way anybody went, in metres.
const JUMP: f32 = 8.0;
/// The same crime again within so many seconds is still the same one.
const SAME: f64 = 10.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Means {
    Foot,
    Road,
    Boat,
    Air,
}

pub(crate) fn ways(mut now: ResMut<Now>, mut book: ResMut<Book>, mine: Mine) {
    if mine.clock.dt <= 0.0 {
        return;
    }
    let here = mine.me.single().ok().map(|(_, body, seated)| {
        let car = seated.and_then(|s| mine.cars.get(s.car).ok());
        match car {
            None => (body.at, Means::Foot),
            Some((car, _, None)) => (car.at, Means::Road),
            Some((car, _, Some(OffRoad::Boat))) => (car.at, Means::Boat),
            Some((car, _, Some(OffRoad::Aircraft))) => (car.at, Means::Air),
        }
    });
    let last = std::mem::replace(&mut now.last, here);
    let (Some((from, was)), Some((to, means))) = (last, here) else { return };
    let went = if means == Means::Air { from.distance(to) } else { crate::flat(from).distance(crate::flat(to)) };
    // Below that somebody only stands, or was set down somewhere.
    if was != means || !(0.002..JUMP).contains(&went) {
        return;
    }
    let went = f64::from(went);
    let t = &mut book.bypass_change_detection().tally;
    match means {
        Means::Foot => t.foot += went,
        Means::Road => t.car += went,
        Means::Boat => t.boat += went,
        Means::Air => t.air += went,
    }
}

pub(crate) fn law(
    (mut now, mut book): (ResMut<Now>, ResMut<Book>),
    mine: Mine,
    mut crimes: MessageReader<Crime>,
    mut setbacks: MessageReader<Setback>,
    mut pay: MessageReader<Pay>,
) {
    if crimes.is_empty() && setbacks.is_empty() && pay.is_empty() {
        return;
    }
    let t = &mut book.tally;
    let seconds = mine.clock.seconds;
    let me = mine.me.single().ok().map(|m| m.0);
    for c in crimes.read().filter(|c| Some(c.by) == me) {
        match now.crimes.iter_mut().find(|k| k.0 == c.kind) {
            Some(known) => {
                t.crimes += u32::from(seconds > known.1 + SAME);
                known.1 = seconds;
            }
            None => {
                t.crimes += 1;
                now.crimes.push((c.kind, seconds));
            }
        }
    }
    for s in setbacks.read() {
        if s.arrested {
            t.arrests += 1;
        } else {
            t.hospital += 1;
        }
    }
    t.earned += pay.read().map(|p| p.amount.max(0)).sum::<i64>();
}

/// The player drives Odile's car away: it is theirs like any other.
pub(crate) fn fetched(
    (mut now, mut book): (ResMut<Now>, ResMut<Book>),
    mut got_in: MessageReader<GotIn>,
    player: Query<(), With<Player>>,
    mut release: MessageWriter<Release>,
) {
    for g in got_in.read() {
        if now.car == Some(g.car) && player.contains(g.who) {
            now.car = None;
            book.car = true;
            release.write(Release { entity: g.car, to: "core" });
        }
    }
}

/// Nothing is written for a player who has done nothing yet.
pub(crate) fn save(mut asked: MessageReader<Saving>, book: Res<Book>, mut parts: ResMut<SaveParts>) {
    if asked.read().count() == 0 {
        return;
    }
    let book = book.rounded();
    if book == Book::default() {
        parts.0.remove(KEY);
        return;
    }
    match serde_json::to_value(&book) {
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

/// Written once when a menu opens. Nobody reads it while the game goes on.
pub(crate) fn page(mut now: ResMut<Now>, book: Res<Book>, pressed: Res<Pressed>, facts: Res<Facts>, mut page: ResMut<Page>) {
    let menu = pressed.focus != Focus::Game;
    if menu && !std::mem::replace(&mut now.menu, menu) {
        page.0 = book.page(facts.missions);
    }
    now.menu = menu;
}
