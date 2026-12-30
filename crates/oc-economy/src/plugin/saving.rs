//! When the game is saved and loaded. Files and their rules are in `save`.

use super::*;
use crate::{
    dialog::Row,
    places,
    save::{Bad, Hero as SavedHero, SCHEMA, SLOTS, SaveFile, VERSION, Writing, save_refusal, title},
    shops,
};
use oc_platform::time::{SystemTime, UNIX_EPOCH};
use std::collections::{BTreeSet, VecDeque};

/// The slot without a file: the game is laid aside in memory, while something is played that shall not count.
const ASIDE: u8 = u8::MAX;

#[derive(Resource)]
pub struct Disk {
    store: Store,
    pub played: f64,
    /// Finished missions.
    pub missions: BTreeSet<String>,
    pub(super) on_mission: Option<String>,
    /// Wanted as soon as it is allowed.
    auto: bool,
    /// The player asked for that one, and waits for an answer.
    asked: bool,
    /// Slot, and whether to load it.
    choice: Option<(u8, bool)>,
    /// The other systems are writing their parts for this slot.
    gathering: Option<u8>,
    /// Files on their way to the disk, the oldest first: the slot, and whether the player asked for it.
    writing: VecDeque<(u8, bool, Writing)>,
    /// See [`wants::LayAside`]. Nothing is saved while it is here, and it is gone with every other load.
    aside: Option<Box<SaveFile>>,
    /// The city is a friend's: nothing of it goes into the player's own files.
    foreign: bool,
    /// The player is in that city now. Nothing is loaded into it either.
    away: bool,
    /// Friends are here, so a pause page does not stop the game, see [`Disk::share`].
    shared: bool,
    /// Somebody else is in this city now, see [`Disk::guests`].
    company: bool,
}
impl Disk {
    pub(super) fn new(store: Store) -> Disk {
        Disk {
            store,
            played: 0.0,
            missions: BTreeSet::new(),
            on_mission: None,
            auto: false,
            asked: false,
            choice: None,
            gathering: None,
            writing: VecDeque::new(),
            aside: None,
            foreign: false,
            away: false,
            shared: false,
            company: false,
        }
    }
    /// A new game: nothing played, no mission done, and no save asked for. A file on its way is still written.
    pub fn reset(&mut self) {
        let writing = std::mem::take(&mut self.writing);
        *self = Disk { writing, shared: self.shared, company: self.company, ..Disk::new(self.store.clone()) };
    }
    /// The player is a guest in a friend's city from now until a game is loaded or begun. Nothing is saved, not even what was
    /// about to be.
    pub fn visit(&mut self) {
        (self.foreign, self.away, self.auto, self.asked, self.gathering) = (true, true, false, false, None);
        self.choice = None;
    }
    /// Says whether friends are playing.
    pub fn share(&mut self, friends: bool) {
        self.shared = friends;
        self.away &= friends;
    }
    /// Says whether friends are in this city. While they are, no saved game is loaded: it would change the city under their feet.
    pub fn guests(&mut self, in_the_city: bool) {
        self.company = in_the_city;
    }
    /// Says what became of the files that are written by now. With `all` it waits for the others too, where one can: a browser stores
    /// them while the game goes on, and what is read meanwhile is the new file.
    fn tell(&mut self, all: bool, out: &mut Out) {
        let all = all && oc_platform::THREADS;
        while self.writing.front().is_some_and(|(.., w)| all || w.is_done()) {
            let Some((slot, asked, writing)) = self.writing.pop_front() else { return };
            match writing.wait() {
                Ok(()) if !asked => out.note("Autosaved", false),
                Ok(()) => out.answer(if slot == 0 { "Game saved".to_string() } else { format!("Game saved · {}", title(slot)) }, false),
                Err(e) => {
                    warn!("save: {e}");
                    if asked { out.answer("Save failed", false) } else { out.note("Save failed", false) }
                }
            }
        }
    }
    /// Whether the game lies aside in memory: what is played now does not count.
    pub fn laid_aside(&self) -> bool {
        self.aside.is_some()
    }
    /// Nothing may be saved.
    fn held(&self) -> bool {
        self.on_mission.is_some() || self.laid_aside() || self.foreign
    }
    /// Never in the way of a slot that somebody has chosen; it is asked for again.
    fn set_aside(&mut self, order: wants::LayAside) {
        use wants::LayAside::*;
        match order {
            Keep if self.choice.is_none() => self.choice = Some((ASIDE, false)),
            Back if self.choice.is_none() && self.laid_aside() => self.choice = Some((ASIDE, true)),
            Drop => {
                self.aside = None;
                self.choice = self.choice.filter(|c| c.0 != ASIDE);
                self.gathering = self.gathering.filter(|&slot| slot != ASIDE);
            }
            _ => {}
        }
    }
    pub(super) fn autosave(&mut self) {
        self.auto = !self.foreign;
    }
    /// The slots to choose from, with the reason why it cannot be now.
    pub(super) fn rows(&self, load: bool, stars: u8) -> Vec<Row> {
        let no = if load { None } else { save_refusal(self.gathering.is_some(), stars, self.held()) };
        (u8::from(!load)..SLOTS).map(|slot| slot_row(slot, load, &self.store, no)).collect()
    }
    pub(super) fn choose(&mut self, slot: u8, load: bool) {
        self.choice = (slot < SLOTS).then_some((slot, load));
    }
}

/// Missions done, and when to save by itself.
pub(super) fn watch(mut disk: ResMut<Disk>, mut started: MessageReader<MissionStarted>, mut ended: MessageReader<MissionEnded>) {
    if let Some(m) = started.read().last() {
        disk.on_mission = Some(m.id.clone());
    }
    for e in ended.read() {
        if disk.on_mission.as_deref() == Some(e.id.as_str()) {
            disk.on_mission = None;
        }
        if e.won && !disk.laid_aside() {
            disk.missions.insert(e.id.clone());
            disk.autosave();
        }
    }
}

/// Whoever leaves the game waits for the last file.
pub(super) fn leave(mut exits: MessageReader<AppExit>, mut disk: ResMut<Disk>, mut out: Out) {
    if exits.read().count() > 0 {
        disk.tell(true, &mut out);
    }
}

/// Orders from the pause menu and from other systems, and what became of the files.
pub(super) fn requests(
    mut asked: MessageReader<SaveRequest>,
    (mut slots, mut aside): (MessageReader<wants::SaveSlot>, MessageReader<wants::LayAside>),
    (mut disk, mut desk): (ResMut<Disk>, ResMut<Desk>),
    (mut menu, mut pressed): (ResMut<Menu>, ResMut<Pressed>),
    wanted: Res<Wanted>,
    mut out: Out,
) {
    disk.tell(false, &mut out);
    for s in slots.read() {
        disk.choose(s.slot, s.load);
    }
    for &order in aside.read() {
        disk.set_aside(order);
    }
    for r in asked.read() {
        if pressed.focus == Focus::Paused || disk.shared && pressed.focus == Focus::Menu {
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
        Ok(f) => row.note(format!("Day {} {} · {}", f.day + 1, shops::clock(f.hour), f.summary())).refused(no),
        // Nothing is lost there, so nothing is asked.
        Err(Bad::Missing) => Row { label: format!("{} (empty)", row.label), ..row.easy() }.refused(if load { Some("Empty") } else { no }),
        Err(Bad::OtherVersion) => row.note("From another version").refused(if load { Some("From another version") } else { no }),
        Err(Bad::Broken(_)) => row.note("Cannot be read").refused(if load { Some("Cannot be loaded") } else { no }),
    }
}

/// The player, to be read and to be put back as he was.
type Living = (&'static Body, &'static mut Person, &'static mut Health, Option<&'static Seated>, Has<Dead>);

/// Saving takes two frames: the others write their parts, then the file goes to the disk on another thread. Loading takes one.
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
        if slot == ASIDE {
            disk.aside = Some(Box::new(file));
            return;
        }
        let writing = disk.store.write_aside(slot, file);
        disk.writing.push_back((slot, asked, writing));
        return;
    }

    let busy = ferry.busy() || dead;
    let Some((slot, load)) = disk.choice.take() else {
        if disk.auto {
            if let Some(why) = save_refusal(busy, wanted.stars, disk.held()) {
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
    if disk.away {
        return out.answer("The host keeps the saved game", false);
    }
    if !load {
        if disk.foreign {
            return out.answer("The host keeps the saved game", false);
        }
        match save_refusal(busy, wanted.stars, disk.held()) {
            // Whoever asked sees that it does not come.
            Some(_) if slot == ASIDE => {}
            Some(why) => out.answer(why, false),
            None => {
                disk.gathering = Some(slot);
                saving.write(Saving);
            }
        }
        return;
    }
    let back = slot == ASIDE;
    if disk.company && !back {
        return out.answer("No loading while friends are in. Close to friends first.", false);
    }
    if busy {
        if back {
            disk.choice = Some((slot, load));
            return;
        }
        return out.answer("Can't load now", false);
    }
    let read = if back {
        disk.aside.take().map(|file| *file).ok_or(Bad::Missing)
    } else {
        // A save just before is told of before the load.
        disk.tell(true, &mut out);
        disk.store.read(slot)
    };
    let file = match read {
        Ok(file) => file,
        Err(_) if back => return,
        Err(Bad::Missing) => return out.answer(format!("{} is empty", title(slot)), false),
        Err(bad) => {
            warn!("save: {} refused: {bad:?}", title(slot));
            return out.answer(format!("{} cannot be loaded", title(slot)), false);
        }
    };
    disk.foreign = false;
    if desk.open.is_some() {
        desk.shut(&mut menu, &mut pressed);
    }
    for car in &mine {
        cars::doom(&mut commands, &mut release, car);
    }
    garaged.out.clear();
    garaged.brought.clear();
    garaged.wrecks.clear();
    garaged.fleet = Fleet::tidy(file.cars);
    wallet.cash = file.cash;
    (person.seed, health.armour) = (file.player.look, file.player.armour);
    health.now = file.player.health.min(health.full);
    ferry.send(file.player.at, file.player.yaw);
    // A save that was still to come when the game was laid aside comes now.
    let auto = disk.auto && back;
    (disk.played, disk.on_mission, disk.auto, disk.asked, disk.aside) = (file.played, None, auto, false, None);
    disk.missions = file.missions.into_iter().collect();
    parts.0 = file.parts;
    clear.write(wants::ClearWanted);
    set_clock.write(wants::SetClock { day: file.day, hour: file.hour });
    restored.write(Restored);
    if !back {
        out.answer("Loaded", false);
    }
}
