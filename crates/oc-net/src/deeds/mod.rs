//! What the players do to each other and to each other's things: the game's own messages become words, and words become the game's own
//! messages. What came from the net is remembered by its message id and never sent back.
//!
//! A thing is named by its [`NetId`]: [`Numbered`] on the game entity, and [`Kept`] and [`ShownPerson`] on its mirror say who keeps it
//! and whose person it is.

mod harm;
mod purse;
mod seats;
mod shared;
mod talk;
#[cfg(test)]
mod tests;

use crate::{
    protocol::{Choices, HostChoices, Kept, NetId, Rules, ShownPerson, Word},
    seam::{self, HeardWord, Installs, Numbered, SendWord, Side, alone},
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::*;
use std::collections::{BTreeMap, HashSet};

pub use purse::{NEW_PURSE, PURSES};
pub use talk::{Chat, Chatted};

/// How many stars each of the others has, by player number. Those with none are left out.
#[derive(Resource, Clone, Debug, Default)]
pub struct TheirStars(pub BTreeMap<u8, u8>);

/// The ids of the messages that came from the net, until whoever sends on has passed them by.
#[derive(Resource, Default)]
struct Echo {
    hurt: HashSet<usize>,
    crash: HashSet<usize>,
    shot: HashSet<usize>,
    effect: HashSet<usize>,
    sound: HashSet<usize>,
    voice: HashSet<usize>,
    say: HashSet<usize>,
}

/// From names to entities and back.
#[derive(SystemParam)]
struct Names<'w, 's> {
    side: Res<'w, Side>,
    numbered: Query<'w, 's, (Entity, &'static Numbered)>,
    mirrors: Query<'w, 's, (&'static NetId, Option<&'static Kept>, Option<&'static ShownPerson>)>,
    owners: Query<'w, 's, &'static Owner>,
    me: Query<'w, 's, Entity, With<Player>>,
}
impl Names<'_, '_> {
    fn number(&self) -> u8 {
        match *self.side {
            Side::Guest(n) => n,
            _ => 0,
        }
    }
    fn me(&self) -> Option<Entity> {
        self.me.iter().next()
    }
    fn entity(&self, id: NetId) -> Option<Entity> {
        self.numbered.iter().find(|n| n.1.0 == id).map(|n| n.0)
    }
    fn id(&self, e: Entity) -> Option<NetId> {
        self.numbered.get(e).ok().map(|n| n.1.0)
    }
    /// Another machine keeps it.
    fn afar(&self, e: Entity) -> bool {
        self.owners.get(e).is_ok_and(|o| o.0 == AFAR)
    }
    fn keeper(&self, id: NetId) -> Option<u8> {
        self.mirrors.iter().find(|m| *m.0 == id && m.1.is_some()).and_then(|m| m.1).map(|k| k.0)
    }
    /// The keeper of a thing that another machine keeps, with its name.
    fn theirs(&self, e: Entity) -> Option<(NetId, u8)> {
        let id = self.id(e).filter(|_| self.afar(e))?;
        self.keeper(id).filter(|k| *k != self.number()).map(|k| (id, k))
    }
    /// The person of a player, as this machine shows or keeps them.
    fn person_of(&self, number: u8) -> Option<Entity> {
        if number == self.number() {
            return self.me();
        }
        let id = self.mirrors.iter().find(|m| m.2.is_some_and(|p| p.player == Some(number))).map(|m| *m.0)?;
        self.entity(id)
    }
    /// Is this somebody's own person?
    fn player(&self, e: Entity) -> bool {
        self.me.contains(e)
            || self.id(e).is_some_and(|id| self.mirrors.iter().any(|m| *m.0 == id && m.2.is_some_and(|p| p.player.is_some())))
    }
}

fn word(out: &mut MessageWriter<SendWord>, to: Option<u8>, what: Word) {
    out.write(SendWord { to, what });
}

/// Adds the messages of the contract that are read or written here, so that the part also stands by itself.
fn messages(app: &mut App) {
    app.add_message::<Hurt>().add_message::<Crash>().add_message::<Fired>().add_message::<Effect>();
    app.add_message::<PlaySound>().add_message::<Utter>().add_message::<Say>().add_message::<Notice>();
    app.add_message::<GetIn>().add_message::<GetOut>().add_message::<Pay>();
    app.add_message::<Chat>().add_message::<Chatted>();
}

/// Another game, or none: nothing of the last one is kept.
fn forget(mut commands: Commands) {
    commands.insert_resource(Echo::default());
    commands.insert_resource(Installs::default());
    commands.insert_resource(TheirStars::default());
    commands.insert_resource(seats::Seats::default());
    commands.insert_resource(shared::Shared::default());
    commands.insert_resource(talk::Heard::default());
}

/// Everything here runs only while friends play together.
pub struct DeedsPlugin;

impl Plugin for DeedsPlugin {
    fn build(&self, app: &mut App) {
        seam::add(app);
        messages(app);
        app.init_resource::<TheirStars>().init_resource::<Echo>().init_resource::<Aloud>().init_resource::<SaveParts>();
        app.init_resource::<seats::Seats>().init_resource::<shared::Shared>().init_resource::<talk::Heard>();
        app.init_resource::<Choices>().init_resource::<HostChoices>();
        app.add_systems(Update, forget.run_if(resource_changed::<Side>).before(Phase::Input));
        app.add_systems(
            Update,
            (
                (shared::settle, harm::shield, harm::hear, seats::hear, talk::hear, shared::hear, purse::hear).chain().in_set(Phase::Think),
                shared::follow.after(Phase::Think).before(Phase::Move),
                shared::goal.after(Phase::React).before(Phase::Show),
                (harm::tell, seats::tell, talk::tell, talk::stars, talk::host_says, shared::tell, shared::score, shared::settle)
                    .chain()
                    .in_set(Phase::Show),
            )
                .run_if(not(alone))
                .run_if(resource_exists::<Clock>),
        );
    }
}
