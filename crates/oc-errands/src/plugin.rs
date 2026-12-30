//! Joins the rules to the game: who of them is about, what they do when something happens near them, the talk, the phone's page, and
//! what stands in the city because of a quest.
//!
//! What it costs is bounded: twelve people and some thirty scenes are looked over twice a second, at most [`MOST`] of our people have a
//! body at once, and only those cost something every frame. Boxes are sent when they change, never while they stand.

mod cast;
mod loan;
mod menus;
#[cfg(test)]
mod tests;

use crate::{
    life::{self, Ledger},
    people::{self, Person, who_asks},
    phone::Page,
    talk::{Facts, Talk},
    wants::*,
};
use bevy::{ecs::system::SystemParam, prelude::*};
use cast::Out;
use oc_contract::*;
use std::collections::BTreeMap;

/// The owner of our people, the menu's owner, and the key of our part of the save.
pub const OWNER: &str = "errands";
/// Of the pages on the phone, which look like the rest of it.
pub const PAGES: &str = "people";
/// So many of ours at once, with those of the scenes.
const MOST: usize = 8;
/// Seconds between two looks at who and what should be there.
const EVERY: f64 = 0.5;
/// Seconds after which whoever fell during a mission is dead for good: as long as it may still be tried again.
const LATE: f64 = 100.0;

/// Add it after core's own plugin, so that the contract's messages and resources are there.
pub struct ErrandsPlugin;
impl Plugin for ErrandsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Begin>().add_message::<Blocks>().add_message::<Favoured>().add_message::<MarkMap>();
        app.add_message::<OpenPhone>().add_message::<ToPhone>();
        app.init_resource::<Story>()
            .init_resource::<Marks>()
            .init_resource::<Gifts>()
            .init_resource::<PhoneRow>()
            .init_resource::<Errands>()
            .init_resource::<Talking>();
        let town = resource_exists::<Town>;
        app.add_systems(
            Update,
            (cast::come_and_go, cast::keep, menus::talking, publish_talk, menus::phone, loan::stands_ready)
                .chain()
                .in_set(Phase::Think)
                .run_if(town),
        );
        app.add_systems(Update, (missions, cast::harm, saves).chain().in_set(Phase::React).run_if(town));
        app.add_systems(Update, look_back.in_set(Phase::Show));
    }
}

/// Who the player talks with now, for the figures to look at.
fn publish_talk(errands: Res<Errands>, mut talking: ResMut<Talking>) {
    talking.set_if_neq(Talking(errands.talk.as_ref().map(|o| o.who)));
}

/// Everything that this crate keeps.
#[derive(Resource, Default)]
pub struct Errands {
    pub(crate) ledger: Ledger,
    /// Those who have a body now, by their id; and those of the scenes, by the scene and their place in it.
    pub(crate) out: BTreeMap<&'static str, Out>,
    pub(crate) extras: BTreeMap<(&'static str, usize), Out>,
    /// The scenes whose boxes stand.
    pub(crate) built: std::collections::BTreeSet<&'static str>,
    pub(crate) talk: Option<Open>,
    pub(crate) page: Option<Page>,
    /// The hint in the last picture was ours, so the key is meant for us.
    hinted: bool,
    look: f64,
    /// Where the player was at the last look.
    last: Option<Vec2>,
    /// Whoever fell while they were in a mission: the player's doing, and since when.
    fallen: Option<(&'static Person, String, bool, f64)>,
    /// Somebody's thing that the player has borrowed.
    loan: Option<Entity>,
    /// What they asked for, and when: it comes once its place is free.
    coming: Option<(loan::Lent, f64)>,
    /// The city's parked cars that core was asked to hand over, to be taken away.
    giving_way: Vec<Entity>,
    /// When to look for the next of those.
    room: f64,
    turn: usize,
}
pub(crate) struct Open {
    talk: Talk,
    who: Entity,
}

/// Hours since the game began.
fn hours(clock: &Clock) -> f64 {
    f64::from(clock.day) * 24.0 + f64::from(clock.hour)
}
fn flat(p: Vec3) -> Vec2 {
    Vec2::new(p.x, p.z)
}
impl Errands {
    fn facts<'a>(&'a self, story: &'a Story, clock: &Clock) -> Facts<'a> {
        Facts { ledger: &self.ledger, quests: &story.quests, now: hours(clock) }
    }
    /// They are not coming back: no quest, no favour, and their light goes out. What they had set up in the city stays.
    fn bury(&mut self, p: &'static Person, by_player: bool, now: f64, notice: &mut MessageWriter<Notice>) {
        let life = self.ledger.of(p);
        if by_player {
            life.gone = true;
            life.tried.clear();
        } else {
            life.away = now + life::HEALS;
        }
        if life.known() {
            let text = if by_player { format!("{} is dead", p.name) } else { format!("{} is in hospital", p.name) };
            notice.write(Notice { text, big: false, answer: false });
        }
        self.out.remove(p.id);
    }
}

#[derive(SystemParam)]
pub(crate) struct Tell<'w> {
    say: MessageWriter<'w, Say>,
    notice: MessageWriter<'w, Notice>,
    sound: MessageWriter<'w, PlaySound>,
    mark: MessageWriter<'w, MarkMap>,
    begin: MessageWriter<'w, Begin>,
    release: MessageWriter<'w, Release>,
    teleport: MessageWriter<'w, Teleport>,
    car: MessageWriter<'w, MakeCar>,
    favour: MessageWriter<'w, Favoured>,
}
impl Tell<'_> {
    fn say(&mut self, who: &str, text: &str) {
        let seconds = 1.6 + text.len() as f32 * 0.045;
        self.say.write(Say { who: who.into(), text: text.into(), seconds, kind: Spoken::Street });
    }
    fn click(&mut self, name: &str) {
        self.sound.write(PlaySound { name: name.into(), at: None, volume: 0.6, pitch: 1.0 });
    }
    fn notice(&mut self, text: impl Into<String>) {
        self.notice.write(Notice { text: text.into(), big: false, answer: false });
    }
}

/// Quests begin and end: who has a part in one, what they think of it, and what the player has from it.
fn missions(
    mut errands: ResMut<Errands>,
    (story, clock): (Res<Story>, Res<Clock>),
    (mut started, mut ended): (MessageReader<MissionStarted>, MessageReader<MissionEnded>),
    mut gifts: ResMut<Gifts>,
    mut commands: Commands,
    mut tell: Tell,
) {
    let (errands, now) = (&mut *errands, hours(&clock));
    for m in started.read() {
        // They are back with the second try.
        if errands.fallen.take_if(|f| f.1 == m.id).is_some() {
            continue;
        }
        if let Some((p, _, by_player, _)) = errands.fallen.take() {
            errands.bury(p, by_player, now, &mut tell.notice);
        }
        let Some(p) = who_asks(&m.id) else { continue };
        errands.ledger.of(p).tried = m.id.clone();
        // The mission has brought its own one: there is only one of them.
        if let Some(out) = errands.out.get(p.id).filter(|o| o.lent.is_none()) {
            commands.entity(out.who).try_despawn();
            errands.out.remove(p.id);
        }
    }
    for m in ended.read().filter(|m| m.won) {
        let Some(p) = who_asks(&m.id) else { continue };
        let mut done = story.quests.done.clone();
        done.insert(m.id.clone());
        errands.ledger.of(p).met = true;
        errands.ledger.won(p, &m.id, &done, now);
        if p.is_done(&done) {
            tell.notice(format!("{} · {}", p.name, p.favour.text()));
        }
    }
    if let Some((p, _, by_player, _)) = errands.fallen.take_if(|f| clock.seconds > f.3 + LATE) {
        errands.bury(p, by_player, now, &mut tell.notice);
    }
    let (lungs, rebate) = life::gifts(&errands.ledger, &story.quests, now);
    gifts.set_if_neq(Gifts { lungs, rebate });
}

fn saves(
    mut errands: ResMut<Errands>,
    mut parts: ResMut<SaveParts>,
    (mut saving, mut restored): (MessageReader<Saving>, MessageReader<Restored>),
    mut commands: Commands,
) {
    if restored.read().count() > 0 {
        for out in errands.out.values().chain(errands.extras.values()).filter(|o| o.lent.is_none()) {
            commands.entity(out.who).try_despawn();
        }
        let (built, giving_way) = (std::mem::take(&mut errands.built), std::mem::take(&mut errands.giving_way));
        let ledger = Ledger::load(parts.0.get(OWNER));
        *errands = Errands { ledger, built, giving_way, loan: errands.loan, ..Errands::default() };
    }
    if saving.read().count() > 0 {
        parts.0.insert(OWNER.into(), errands.ledger.save());
    }
}

/// Whose hint the player reads, now that all have offered theirs.
fn look_back(prompt: Res<Prompt>, mut errands: ResMut<Errands>) {
    let ours = prompt.text.starts_with(menus::HINT);
    if errands.hinted != ours {
        errands.hinted = ours;
    }
}

/// By name, for the tests of the whole game.
pub fn person(id: &str) -> Option<&'static Person> {
    people::find(id)
}
