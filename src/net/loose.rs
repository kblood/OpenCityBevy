//! What lies about: a dropped weapon, notes or a vest is seen by all, and who walks over one that another player's machine has asks for
//! it and gets it. The couriers' duffel bag is only seen: the errand is its own player's, so nobody else can take it.

use crate::join::laundry_bag::LaundryBag;
use bevy::{platform::collections::HashSet, prelude::*};
use oc_combat::{
    pickups::{self, Loot},
    wants::Pickup,
};
use oc_contract::{Body, Cast, Clock, Dead, Owner, Phase, Player, Seated};
use oc_net::{
    mirrors::{Baggage, MirrorsSystems, NET, Thing},
    protocol::{Kept, NetId, SeenBy, ThingKind, Word},
    puppets::Puppet,
    seam::{self, Numbered, SendWord},
};
use serde_json::Value;

const BAG: &str = "bag";

pub(super) struct LoosePlugin;

impl Plugin for LoosePlugin {
    /// After [`MirrorsPlugin`](oc_net::mirrors::MirrorsPlugin), which makes the registry.
    fn build(&self, app: &mut App) {
        app.world_mut().resource_mut::<Baggage>().add("pickup", pack, unpack);
        app.add_systems(Update, write.run_if(not(seam::alone)).after(Phase::Show).before(MirrorsSystems));
        app.add_systems(Update, (draw, ask).run_if(not(seam::alone)).after(Phase::React).before(Phase::Show));
        // The same frame it is given away, so that the giver cannot walk over it as well.
        app.add_systems(Last, given_away.run_if(not(seam::alone)));
    }
}

/// The figures' name for what lies there, as the game draws its own.
fn name(loot: &Loot) -> &str {
    match loot {
        Loot::Cash(_) => "notes",
        Loot::Rounds(_) => "rounds",
        Loot::Armour => "vest",
        Loot::Weapon(id, _) => id,
    }
}

type Lying<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static Transform, Option<&'static Pickup>, Option<&'static Owner>, Option<&'static Thing>, Has<LaundryBag>),
    (Without<Puppet>, Or<(With<Pickup>, With<LaundryBag>)>),
>;

/// A [`Thing`] on what lies here. The boxes laid out by the start never time out and every machine lays its own: they are not told of.
pub(super) fn write(mut commands: Commands, lying: Lying) {
    for (entity, place, pickup, owner, was, bag) in &lying {
        if owner.is_some_and(|o| o.0 == NET) {
            continue;
        }
        let name = match pickup {
            Some(p) if p.until.is_some() => name(&p.loot),
            _ if bag => BAG,
            _ => continue,
        };
        let now = Thing { at: place.translation, yaw: 0.0, kind: ThingKind::Loose(name.into()), tie: None };
        if was != Some(&now) {
            let mut it = commands.entity(entity);
            it.try_insert(now);
            if bag {
                it.try_insert_if_new(Cast);
            }
        }
    }
}

/// Another's loose thing is drawn here, and has no [`Pickup`]: walking over it takes nothing.
pub(super) fn draw(mut commands: Commands, things: Query<(Entity, &Thing), (With<Puppet>, Changed<Thing>)>) {
    for (entity, thing) in &things {
        let ThingKind::Loose(name) = &thing.kind else { continue };
        let mut it = commands.entity(entity);
        it.try_insert((Transform::from_translation(thing.at), oc_figures::wants::Loose(name.clone())));
        if name == BAG {
            it.try_insert(oc_figures::wants::Airborne);
        }
    }
}

/// On a thing of ours that is another's now.
pub(super) fn given_away(mut commands: Commands, given: Query<(Entity, &Owner), With<Pickup>>) {
    for (entity, owner) in &given {
        if owner.0 == NET {
            commands.entity(entity).try_remove::<Pickup>();
        }
    }
}

/// The player walks over another's: its keeper is asked for it, once until the player has stepped off it again.
pub(super) fn ask(
    me: Query<&Body, (With<Player>, Without<Dead>, Without<Seated>, Without<Puppet>)>,
    things: Query<(&Thing, &Numbered), With<Puppet>>,
    mirrors: Query<(&NetId, &Kept), Without<SeenBy>>,
    mut asked: Local<HashSet<NetId>>,
    mut words: MessageWriter<SendWord>,
) {
    let me = me.single().ok().map(|b| b.at);
    let mut over: HashSet<NetId> = HashSet::default();
    for (thing, number) in &things {
        let ThingKind::Loose(name) = &thing.kind else { continue };
        if name == BAG || !me.is_some_and(|at| pickups::in_reach(at, thing.at)) {
            continue;
        }
        let what = number.0;
        over.insert(what);
        if asked.contains(&what) {
            continue;
        }
        if let Some((_, keeper)) = mirrors.iter().find(|m| *m.0 == what) {
            asked.insert(what);
            words.write(SendWord { to: Some(keeper.0), what: Word::Want { what } });
        }
    }
    asked.retain(|what| over.contains(what));
}

/// What is in it and how long it has left.
fn pack(world: &World, thing: Entity) -> Option<Value> {
    let pickup = world.get::<Pickup>(thing)?;
    let left = pickup.until? - world.get_resource::<Clock>()?.seconds;
    serde_json::to_value((&pickup.loot, left)).ok()
}

fn unpack(world: &mut World, thing: Entity, value: Option<&Value>) {
    let Some((loot, left)) = value.and_then(|v| serde_json::from_value::<(Loot, f64)>(v.clone()).ok()) else { return };
    let (Some(at), Some(now)) = (world.get::<Thing>(thing).map(|t| t.at), world.get_resource::<Clock>().map(|c| c.seconds)) else {
        return;
    };
    info!("coop: {loot:?} at {at:.1} is this machine's now");
    world.entity_mut(thing).insert((Pickup { loot, until: Some(now + left) }, Transform::from_translation(at)));
}
