//! When the game is saved and loaded. Files and their rules are in `save`.

use super::*;
use crate::{
    dialog::Row,
    places,
    save::{Bad, Hero as SavedHero, SCHEMA, SLOTS, SaveFile, VERSION, save_refusal, title},
    shops,
};
use std::{
    collections::BTreeSet,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Resource)]
pub struct Disk {
    store: Store,
    pub played: f64,
    /// Finished missions.
    pub missions: BTreeSet<String>,
    pub(super) on_mission: bool,
    /// Wanted as soon as it is allowed.
    auto: bool,
    /// The player asked for that one, and waits for an answer.
    asked: bool,
    /// Slot, and whether to load it.
    choice: Option<(u8, bool)>,
    /// The other systems are writing their parts for this slot.
    gathering: Option<u8>,
}
impl Disk {
    pub(super) fn new(store: Store) -> Disk {
        Disk { store, played: 0.0, missions: BTreeSet::new(), on_mission: false, auto: false, asked: false, choice: None, gathering: None }
    }
    /// A new game: nothing played, no mission done, and no save on its way.
    pub fn reset(&mut self) {
        *self = Disk::new(self.store.clone());
    }
    pub(super) fn autosave(&mut self) {
        self.auto = true;
    }
    /// The slots to choose from, with the reason why it cannot be now.
    pub(super) fn rows(&self, load: bool, stars: u8) -> Vec<Row> {
        let no = if load { None } else { save_refusal(self.gathering.is_some(), stars, self.on_mission) };
        (u8::from(!load)..SLOTS).map(|slot| slot_row(slot, load, &self.store, no)).collect()
    }
    pub(super) fn choose(&mut self, slot: u8, load: bool) {
        self.choice = (slot < SLOTS).then_some((slot, load));
    }
}

/// Missions done, and when to save by itself.
pub(super) fn watch(mut disk: ResMut<Disk>, mut started: MessageReader<MissionStarted>, mut ended: MessageReader<MissionEnded>) {
    for _ in started.read() {
        disk.on_mission = true;
    }
    for e in ended.read() {
        disk.on_mission = false;
        if e.won {
            disk.missions.insert(e.id.clone());
            disk.autosave();
        }
    }
}

/// Orders from the pause menu and from other systems.
pub(super) fn requests(
    mut asked: MessageReader<SaveRequest>,
    mut slots: MessageReader<wants::SaveSlot>,
    (mut disk, mut desk): (ResMut<Disk>, ResMut<Desk>),
    (mut menu, mut pressed): (ResMut<Menu>, ResMut<Pressed>),
    wanted: Res<Wanted>,
    mut out: Out,
) {
    for s in slots.read() {
        disk.choose(s.slot, s.load);
    }
    for r in asked.read() {
        if pressed.focus == Focus::Paused {
            let rows = disk.rows(r.load, wanted.stars);
            let name = if r.load { "Load game" } else { "Save game" };
            desk.show(Counter::Slots { load: r.load }, Dialog::new(name, rows), &mut menu, &mut pressed);
        } else if !r.load {
            disk.autosave();
            disk.asked = true;
        } else {
            match disk.store.newest() {
                Some((slot, _)) => disk.choose(slot, true),
                None => out.answer("No saved game", false),
            }
        }
    }
}

fn slot_row(slot: u8, load: bool, store: &Store, no: Option<&str>) -> Row {
    let label = format!("{} {}", if load { "Load" } else { "Save to" }, title(slot));
    let row = Row::new(slot.to_string(), label, 0);
    match store.read(slot) {
        Ok(f) => row.note(format!("Day {} {} · {}", f.day, shops::clock(f.hour), f.summary())).refused(no),
        Err(Bad::Missing) => row.note("Empty").refused(if load { Some("Empty") } else { no }),
        Err(Bad::OtherVersion) => row.note("From another version").refused(if load { Some("From another version") } else { no }),
        Err(Bad::Broken(_)) => row.note("Cannot be read").refused(if load { Some("Cannot be loaded") } else { no }),
    }
}

/// The player, to be read and to be put back as he was.
type Living = (&'static Body, &'static mut Person, &'static mut Health, Option<&'static Seated>, Has<Dead>);

/// Saving takes two frames: the others write their parts, then the file is written. Loading takes one.
pub(super) fn run(
    mut commands: Commands,
    (mut disk, mut desk, mut ferry): (ResMut<Disk>, ResMut<Desk>, ResMut<Ferry>),
    (mut menu, mut pressed): (ResMut<Menu>, ResMut<Pressed>),
    (mut wallet, mut garaged, mut parts): (ResMut<Wallet>, ResMut<Garaged>, ResMut<SaveParts>),
    (clock, wanted, town, filming): (Res<Clock>, Res<Wanted>, Res<Town>, Option<Res<Filming>>),
    mut player: Query<Living, With<Player>>,
    cars: Query<&Body, With<Vehicle>>,
    mine: Query<Entity, With<Mine>>,
    (mut saving, mut restored): (MessageWriter<Saving>, MessageWriter<Restored>),
    (mut clear, mut set_clock, mut release): (MessageWriter<wants::ClearWanted>, MessageWriter<wants::SetClock>, MessageWriter<Release>),
    mut out: Out,
) {
    // The seconds of a sequence are not the game's.
    if !filming.is_some_and(|f| f.on) {
        disk.played += clock.dt as f64;
    }
    let Ok((body, mut person, mut health, seated, dead)) = player.single_mut() else { return };

    if let Some(slot) = disk.gathering.take() {
        let asked = slot > 0 || std::mem::take(&mut disk.asked);
        // In a car he is saved as standing beside it.
        let at = seated.and_then(|s| cars.get(s.car).ok()).map_or(body.at, |car| counter::beside(&town, car));
        let hero = SavedHero { at, yaw: body.yaw, health: health.now.max(1.0), armour: health.armour.max(0.0), look: person.seed };
        let file = SaveFile {
            schema: SCHEMA.into(),
            version: VERSION,
            saved: SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()),
            played: disk.played,
            day: clock.day,
            hour: clock.hour.rem_euclid(24.0),
            place: places::district(flat(at)).into(),
            player: hero,
            cash: wallet.cash,
            cars: garaged.fleet.cars.clone(),
            missions: disk.missions.iter().cloned().collect(),
            parts: parts.0.clone(),
        };
        match disk.store.write(slot, &file) {
            Ok(()) if !asked => out.note("Autosaved", false),
            Ok(()) => out.answer(if slot == 0 { "Game saved".to_string() } else { format!("Game saved · {}", title(slot)) }, false),
            Err(e) => {
                warn!("save: {e}");
                if asked { out.answer("Save failed", false) } else { out.note("Save failed", false) }
            }
        }
        return;
    }

    let busy = ferry.busy() || dead;
    let Some((slot, load)) = disk.choice.take() else {
        if disk.auto {
            if let Some(why) = save_refusal(busy, wanted.stars, disk.on_mission) {
                // It is saved as soon as it can be; whoever asked for it is told now.
                if std::mem::take(&mut disk.asked) {
                    out.answer(why, false);
                }
            } else {
                (disk.auto, disk.gathering) = (false, Some(0));
                saving.write(Saving);
            }
        }
        return;
    };
    if !load {
        match save_refusal(busy, wanted.stars, disk.on_mission) {
            Some(why) => out.answer(why, false),
            None => {
                disk.gathering = Some(slot);
                saving.write(Saving);
            }
        }
        return;
    }
    if busy {
        return out.answer("Can't load now", false);
    }
    let file = match disk.store.read(slot) {
        Ok(file) => file,
        Err(Bad::Missing) => return out.answer(format!("{} is empty", title(slot)), false),
        Err(bad) => {
            warn!("save: {} refused: {bad:?}", title(slot));
            return out.answer(format!("{} cannot be loaded", title(slot)), false);
        }
    };
    if desk.open.is_some() {
        desk.shut(&mut menu, &mut pressed);
    }
    for car in &mine {
        cars::doom(&mut commands, &mut release, car);
    }
    garaged.out.clear();
    garaged.fleet = Fleet::tidy(file.cars);
    wallet.cash = file.cash;
    (person.seed, health.armour) = (file.player.look, file.player.armour);
    health.now = file.player.health.min(health.full);
    ferry.send(file.player.at, file.player.yaw);
    (disk.played, disk.on_mission, disk.auto, disk.asked) = (file.played, false, false, false);
    disk.missions = file.missions.into_iter().collect();
    parts.0 = file.parts;
    clear.write(wants::ClearWanted);
    set_clock.write(wants::SetClock { day: file.day, hour: file.hour });
    restored.write(Restored);
    out.answer("Loaded", false);
}
