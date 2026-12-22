//! Joins the rules to the game. In `Phase::Think` the crickets, Odile, ramps and trials; in `Phase::React` the counting and the
//! save; in `Phase::Show` the statistics page.
//!
//! What it costs: twice a second it looks through forty crickets, fifteen ramps and seven courses; each frame it only reads the
//! player, the car and the few things that are near, and nothing goes through all entities.

mod race;
mod seek;
mod tally;
#[cfg(test)]
mod tests;

use crate::{
    book::Book,
    jumps::Watch,
    trials::Run,
    wants::{Beside, Facts, GATES, Gate, Given, Launch, Pace, Page, Scene},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::*;

/// The owner of Odile and of the car she gives away.
pub(crate) const US: &str = "finds";

/// Add it after core's own plugin, so that the contract's messages and resources are there.
pub struct FindsPlugin;
impl Plugin for FindsPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Launch>()
            .add_message::<Given>()
            .init_resource::<Facts>()
            .init_resource::<Pace>()
            .init_resource::<Beside>()
            .init_resource::<Scene>()
            .init_resource::<Page>()
            .init_resource::<Book>()
            .init_resource::<Now>()
            .add_systems(
                Update,
                (seek::look_round, seek::hands, seek::odile, race::jumps, race::trials)
                    .chain()
                    .in_set(Phase::Think)
                    .run_if(resource_exists::<Town>),
            )
            .add_systems(Update, (tally::law, tally::fetched, tally::save, tally::restore).chain().in_set(Phase::React))
            .add_systems(Update, tally::page.in_set(Phase::Show));
    }
}

/// What is so just now, and not saved.
#[derive(Resource, Default)]
pub(crate) struct Now {
    /// Seconds until the next look round.
    look: f32,
    /// Where the player was at the last one.
    was: Vec3,
    /// Seconds until the nearest cricket chirps again, and how often one has.
    chirp: f32,
    chirps: u32,
    /// What the map shows, a bit each: crickets, ramps, trials and Odile.
    marks: [u64; 4],
    odile: Option<Entity>,
    /// She talks until then.
    talks: f64,
    car: Option<Entity>,
    watch: Watch,
    /// Which way the camera looks at the jump that is on, if it is worth a look.
    show: Option<f32>,
    run: Option<Run>,
    crimes: Vec<(CrimeKind, f64)>,
    menu: bool,
}

type Me = (Entity, &'static Body, Option<&'static Seated>);

/// The player, if alive, and their keys.
#[derive(SystemParam)]
pub(crate) struct Mine<'w, 's> {
    clock: Res<'w, Clock>,
    pressed: ResMut<'w, Pressed>,
    prompt: ResMut<'w, Prompt>,
    facts: Res<'w, Facts>,
    me: Query<'w, 's, Me, (With<Player>, Without<Dead>)>,
    cars: Query<'w, 's, (&'static Body, &'static Vehicle, Option<&'static OffRoad>), Without<Player>>,
}
impl Mine<'_, '_> {
    /// The key E for this offer: it does what the line says, and nobody else hears it.
    fn takes(&mut self, rank: u8, text: impl Into<String>) -> bool {
        let text = text.into();
        self.prompt.offer(rank, text.clone());
        // Somebody else may have offered something of the same rank before.
        let yes =
            self.prompt.rank == rank && self.prompt.text == text && self.pressed.focus == Focus::Game && self.pressed.now(Action::Interact);
        if yes {
            self.pressed.just.retain(|a| *a != Action::Interact);
        }
        yes
    }
    fn at(&self) -> Option<Vec3> {
        self.me.single().ok().map(|m| m.1.at)
    }
    /// What the player drives, sails or flies.
    fn drives(&self) -> Option<(Entity, &Body, &Vehicle, Option<OffRoad>)> {
        let seat = self.me.single().ok()?.2.filter(|s| s.seat == 0)?;
        let (body, vehicle, off) = self.cars.get(seat.car).ok()?;
        Some((seat.car, body, vehicle, off.copied()))
    }
}

/// What we tell the player.
#[derive(SystemParam)]
pub(crate) struct Tell<'w> {
    notice: MessageWriter<'w, Notice>,
    say: MessageWriter<'w, Say>,
    sound: MessageWriter<'w, PlaySound>,
    pay: MessageWriter<'w, Pay>,
}
impl Tell<'_> {
    fn note(&mut self, text: impl Into<String>, big: bool) {
        self.notice.write(Notice { text: text.into(), big, answer: false });
    }
    fn line(&mut self, who: &str, text: impl Into<String>) {
        let text = text.into();
        let seconds = 1.6 + text.len() as f32 * 0.055;
        self.say.write(Say { who: who.into(), text, seconds, kind: Spoken::Mission });
    }
    fn pay(&mut self, amount: i64, why: &str) {
        if amount != 0 {
            self.pay.write(Pay { amount, why: why.into() });
        }
    }
}
