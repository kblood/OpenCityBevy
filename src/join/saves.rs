//! New game, and the list of saved games for the menus. The economy reads and writes the files.

use crate::game::Game;
use bevy::prelude::*;
use oc_contract::*;
use oc_economy::{
    money::STARTING_CASH,
    plugin::{Disk, Garaged, Mine},
    save::{SLOTS, Store, save_refusal, title},
    wants as economy,
};
use oc_hud::wants::{Film, LoadSlot, NewGame, SaveBook, SaveSlot};

/// The folder of the saved games.
#[derive(Resource, Clone)]
pub struct Slots(pub Store);

/// Somebody chose "New game"; it begins as soon as the player is alive.
#[derive(Resource, Default)]
pub struct Fresh(pub bool);

type Hero<'a> = (Entity, &'a mut Health, &'a mut Person, Has<Dead>);

/// The player at the first place with nothing: no cars, no missions, no weapons, and the first money. The systems forget what they
/// know as they do before loading a save: a save without their parts.
pub fn new_game(
    mut asked: MessageReader<NewGame>,
    mut fresh: ResMut<Fresh>,
    mut commands: Commands,
    game: Res<Game>,
    mut hero: Query<Hero, With<Player>>,
    mine: Query<(Entity, &Vehicle), With<Mine>>,
    (mut garaged, mut disk, mut wallet, mut parts, mut clock): (
        ResMut<Garaged>,
        ResMut<Disk>,
        ResMut<Wallet>,
        ResMut<SaveParts>,
        ResMut<Clock>,
    ),
    mut running: Local<Option<String>>,
    (mut started, mut ended): (MessageReader<MissionStarted>, ParamSet<(MessageReader<MissionEnded>, MessageWriter<MissionEnded>)>),
    (mut restored, mut clear, mut teleport, mut sky): (
        MessageWriter<Restored>,
        MessageWriter<oc_police::wants::ClearStars>,
        MessageWriter<Teleport>,
        MessageWriter<oc_sky::wants::SkyOrder>,
    ),
) {
    if let Some(m) = started.read().last() {
        *running = Some(m.id.clone());
    }
    if ended.p0().read().count() > 0 {
        *running = None;
    }
    fresh.0 |= asked.read().count() > 0;
    let Ok((me, mut health, mut person, dead)) = hero.single_mut() else { return };
    if !fresh.0 || dead {
        return;
    }
    fresh.0 = false;
    for (car, vehicle) in &mine {
        if vehicle.seats.iter().all(Option::is_none) {
            commands.entity(car).try_despawn();
        } else {
            commands.entity(car).try_remove::<Mine>();
        }
    }
    *garaged = Garaged::default();
    disk.reset();
    wallet.cash = STARTING_CASH;
    (health.now, health.armour, person.seed) = (health.full, 0.0, 1);
    // Combat empties the hands only when it finds its part.
    let bare = serde_json::json!({ "health": health.full, "armour": 0.0, "weapons": [], "held": null });
    parts.0 = [("combat".to_string(), bare)].into();
    if let Some(id) = running.take() {
        ended.p1().write(MissionEnded { id, won: false });
    }
    (clock.day, clock.hour) = (0, oc_sky::look::FIRST_HOUR);
    sky.write(oc_sky::wants::SkyOrder { hour: None, weather: Some("plan".into()), seconds: 0.0 });
    clear.write(oc_police::wants::ClearStars);
    restored.write(Restored);
    teleport.write(Teleport { who: me, at: game.places.spawn, yaw: game.places.spawn_yaw + std::f32::consts::PI });
}

pub fn load_slot(mut asked: MessageReader<LoadSlot>, mut order: MessageWriter<economy::SaveSlot>) {
    for l in asked.read() {
        if let Ok(slot) = l.0.parse() {
            order.write(economy::SaveSlot { slot, load: true });
        }
    }
}

/// The economy knows the time of a loaded game; the clock is the sky's, which reads its own part of the save. Without that part
/// this sets it.
pub fn set_clock(mut told: MessageReader<economy::SetClock>, mut clock: ResMut<Clock>) {
    for t in told.read() {
        (clock.day, clock.hour) = (t.day, t.hour.rem_euclid(24.0));
    }
}

/// Reads the slots again after a save, at the start, and when a page of the menu opens.
pub fn book(
    slots: Res<Slots>,
    mut book: ResMut<SaveBook>,
    mut saving: MessageReader<Saving>,
    mut started: MessageReader<MissionStarted>,
    mut ended: MessageReader<MissionEnded>,
    mut restored: MessageReader<Restored>,
    (pressed, wanted, film): (Res<Pressed>, Res<Wanted>, Res<Film>),
    dead: Query<(), (With<Player>, With<Dead>)>,
    // Frames until the files are read, whether the game was paused, and whether a mission runs.
    mut state: Local<(Option<u8>, bool, bool)>,
) {
    let (wait, was_paused, on_mission) = &mut *state;
    let paused = pressed.focus == Focus::Paused;
    if book.is_added() || (paused && !*was_paused) {
        *wait = Some(0);
    }
    *was_paused = paused;
    if saving.read().count() > 0 {
        // The file goes to the disk one frame after the parts.
        *wait = Some(2);
    }
    if started.read().count() > 0 {
        *on_mission = true;
    }
    if ended.read().count() + restored.read().count() > 0 {
        *on_mission = false;
    }
    // Over a sequence the choice of slots would have no room: it would wait unseen until the sequence is over.
    let refuse = save_refusal(!dead.is_empty() || film.on, wanted.stars, *on_mission).unwrap_or("");
    if book.refuse != refuse {
        book.refuse = refuse.into();
    }
    match wait {
        None => {}
        // While somebody plays, no frame waits for the disk.
        Some(0) if !paused && slots.0.is_writing() => {}
        Some(0) => {
            *wait = None;
            book.slots = read(&slots.0);
        }
        Some(n) => *n -= 1,
    }
}

/// The saved games, newest first.
pub fn read(store: &Store) -> Vec<SaveSlot> {
    let mut found: Vec<(u64, SaveSlot)> = (0..SLOTS)
        .filter_map(|slot| {
            let id = slot.to_string();
            match store.read(slot) {
                Ok(f) => {
                    let minutes = (f.hour * 60.0) as u32;
                    let text = format!("{}: day {}, {:02}:{:02}, {}", title(slot), f.day + 1, minutes / 60, minutes % 60, f.place);
                    Some((f.saved, SaveSlot { id, text, right: format!("${}", f.cash), good: true }))
                }
                Err(oc_economy::save::Bad::Missing) => None,
                Err(_) => Some((0, SaveSlot { id, text: format!("{}: cannot be read", title(slot)), right: String::new(), good: false })),
            }
        })
        .collect();
    found.sort_by_key(|(saved, _)| std::cmp::Reverse(*saved));
    found.into_iter().map(|(_, s)| s).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paused_sequence_offers_no_saving() {
        let mut app = App::new();
        let nowhere = std::env::temp_dir().join(format!("opencity-no-saves-{}", std::process::id()));
        app.insert_resource(Slots(Store::new(nowhere))).init_resource::<SaveBook>().init_resource::<Film>();
        app.init_resource::<Pressed>().init_resource::<Wanted>().add_systems(Update, book);
        app.add_message::<Saving>().add_message::<Restored>().add_message::<MissionStarted>().add_message::<MissionEnded>();
        for on in [false, true, false] {
            app.world_mut().resource_mut::<Film>().on = on;
            app.update();
            assert_eq!(app.world().resource::<SaveBook>().refuse.is_empty(), !on);
        }
    }
}
