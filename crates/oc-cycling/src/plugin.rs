//! Puts the bicycles at the stands while the player is near, and lets go of the one that somebody rides away on.
//!
//! What it costs is bounded: six places are looked over twice a second, and there are never more than [`MOST`] bicycles of ours. A
//! bicycle that stands sleeps. Nothing is saved: who comes back another time finds the stands full again.

#[cfg(test)]
mod tests;

use crate::{
    stands::{SLOTS, STANDS, blocks, filled},
    wants::Blocks,
};
use bevy::prelude::*;
use oc_contract::*;

pub const OWNER: &str = "cycling";
/// The stands are so far apart that two at most are near at once.
pub const MOST: usize = 6;
/// Seconds between two looks.
const EVERY: f64 = 0.5;
/// From here on bicycles stand there, and from there on they are taken away again.
const NEAR: f32 = 90.0;
const FAR: f32 = 130.0;
/// So near one reads what the green ones are for.
const READS: f32 = 7.0;

/// Add it after core's own plugin, so that the contract's messages and resources are there.
pub struct CyclingPlugin;
impl Plugin for CyclingPlugin {
    fn build(&self, app: &mut App) {
        let town = resource_exists::<Town>;
        app.add_message::<Blocks>().init_resource::<Cycling>();
        app.add_systems(Update, stand_there.in_set(Phase::Think).run_if(town));
        app.add_systems(Update, (ridden_away, start_again).chain().in_set(Phase::React).run_if(town));
    }
}

#[derive(Resource, Default)]
pub struct Cycling {
    /// The hoops stand, and the marks are on the map.
    built: bool,
    /// The bicycles of each stand that the player is near.
    out: [Option<[Option<Entity>; SLOTS.len()]>; STANDS.len()],
    look: f64,
}

fn stand_there(
    mut commands: Commands,
    mut cycling: ResMut<Cycling>,
    (clock, town): (Res<Clock>, Res<Town>),
    player: Query<(&Body, Has<Seated>), With<Player>>,
    owners: Query<&Owner>,
    mut blips: ResMut<Blips>,
    (mut build, mut make, mut hint): (MessageWriter<Blocks>, MessageWriter<MakeCar>, MessageWriter<Hint>),
    turf: Option<Res<Turf>>,
    standing: Query<&Body, With<Vehicle>>,
) {
    let ground = |p: Vec2| town.solids.ground(p, 1.0, 0.0);
    if !cycling.built {
        cycling.built = true;
        for s in &STANDS {
            let y = ground(s.at.into());
            build.write(Blocks { key: format!("cycling/{}", s.id), blocks: blocks(s, y) });
            if s.hire {
                let blip = Blip { at: Vec3::new(s.at[0], y, s.at[1]), icon: BlipIcon::Bicycle, far: false };
                blips.0.insert(format!("cycling/{}", s.id), blip);
            }
        }
    }
    // The clock goes back when a game is loaded.
    if (0.0..EVERY).contains(&(clock.seconds - cycling.look)) {
        return;
    }
    cycling.look = clock.seconds;
    let Ok((body, seated)) = player.single() else { return };
    let here = Vec2::new(body.at.x, body.at.z);
    for (i, s) in STANDS.iter().enumerate() {
        let d = here.distance(s.at.into());
        if d > FAR && !Turf::friend_within(turf.as_deref(), s.at.into(), FAR) {
            for e in cycling.out[i].take().into_iter().flatten().flatten() {
                if owners.get(e).is_ok_and(|o| o.0 == OWNER) {
                    commands.entity(e).try_despawn();
                }
            }
        } else if d < NEAR && cycling.out[i].is_none() && Turf::fills_flat(turf.as_deref(), s.at.into()) {
            let day = filled(i, clock.day);
            cycling.out[i] = Some(std::array::from_fn(|slot| {
                let b = day[slot]?;
                let p = s.point(SLOTS[slot], 0.0);
                // A friend who was here before has brought theirs, and they show on this machine.
                if turf.is_some() && standing.iter().any(|body| Vec2::new(body.at.x - p.x, body.at.z - p.y).length() < 0.6) {
                    return None;
                }
                let entity = commands.spawn_empty().id();
                make.write(MakeCar {
                    entity,
                    owner: OWNER,
                    model: b.model.into(),
                    paint: b.paint,
                    keeper: if b.private { Keeper::Civilian } else { Keeper::Nobody },
                    at: Vec3::new(p.x, ground(p), p.y),
                    yaw: s.yaw,
                    motion: Motion::Still,
                });
                Some(entity)
            }));
        }
        if s.hire && d < READS && !seated {
            let text = "Green ones are for everybody. {enter} gets on; leave it anywhere.";
            hint.write(Hint { id: "bicycle-stand".into(), title: "Bicycles".into(), text: text.into() });
        }
    }
}

/// Whoever gets on takes it along: it is core's from then on, and its place stays empty until the player has been away.
fn ridden_away(mut got_in: MessageReader<GotIn>, mut cycling: ResMut<Cycling>, mut release: MessageWriter<Release>) {
    for g in got_in.read() {
        if let Some(place) = cycling.out.iter_mut().flatten().flatten().find(|p| **p == Some(g.car)) {
            *place = None;
            release.write(Release { entity: g.car, to: "core" });
        }
    }
}

/// Another game was loaded: the stands are filled anew.
fn start_again(mut restored: MessageReader<Restored>, mut cycling: ResMut<Cycling>, owners: Query<&Owner>, mut commands: Commands) {
    if restored.read().count() == 0 {
        return;
    }
    for e in std::mem::take(&mut cycling.out).into_iter().flatten().flatten().flatten() {
        if owners.get(e).is_ok_and(|o| o.0 == OWNER) {
            commands.entity(e).try_despawn();
        }
    }
}
