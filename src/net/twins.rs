//! Two machines may each have made the car of one parking place: the economy's parked cars, and the cars core keeps round the
//! start. One of the two goes, and both machines say the same one: an empty
//! copy gives way to an occupied one, else the player with the higher number gives way. A machine only ever removes its own car.

use crate::{core::CORE, doors::Entering};
use bevy::prelude::*;
use oc_contract::{Body, GetIn, Owner, Player, Seated, Vehicle};
use oc_economy::plugin::Parked;
use oc_net::{
    mirrors::NET,
    seam::{Numbered, Side},
};

/// So near two cars are the same car, and so slow they stand.
const SAME: f32 = 1.0;
const STILL: f32 = 0.1;
/// So long a key pressed on the copy that goes counts for the one that stays.
const PRESSED: f32 = 5.0;

type Cars<'w, 's> = Query<'w, 's, (Entity, &'static Body, &'static Vehicle, &'static Owner, Option<&'static Numbered>, Has<Parked>)>;

fn empty(v: &Vehicle) -> bool {
    v.seats.iter().all(Option::is_none)
}

/// My car at a parking place and a friend's copy of the like car in the same spot: the one that goes, and the one that stays.
fn pairs(cars: &Cars, me: u8) -> Vec<(Entity, Entity)> {
    let theirs: Vec<_> = cars.iter().filter(|c| c.3.0 == NET && c.1.velocity.length() < STILL).collect();
    let mine = cars.iter().filter(|c| c.3.0 != NET && (c.5 || c.3.0 == CORE) && c.1.velocity.length() < STILL);
    mine.filter_map(|(own, body, v, ..)| {
        let (other, _, o, _, id, _) =
            theirs.iter().find(|t| t.2.model == v.model && t.2.paint == v.paint && t.1.at.distance(body.at) < SAME)?;
        let maker = id.as_ref()?.0.maker;
        match (empty(v), empty(o)) {
            (true, false) => Some((own, *other)),
            (false, true) => Some((*other, own)),
            (true, true) if me > maker => Some((own, *other)),
            (true, true) => Some((*other, own)),
            (false, false) => None,
        }
    })
    .collect()
}

pub(super) fn one_of_two(
    mut commands: Commands,
    (side, time): (Res<Side>, Res<Time>),
    cars: Cars,
    player: Query<(Entity, Option<&Entering>, Has<Seated>), With<Player>>,
    mut get_in: ParamSet<(MessageReader<GetIn>, MessageWriter<GetIn>)>,
    // The car my person pressed for last, the press, and how long ago; and the press to repeat in the next frame.
    (mut pressed, mut again): (Local<Option<(GetIn, f32)>>, Local<Option<GetIn>>),
) {
    let Ok((who, entering, seated)) = player.single() else { return };
    if let Some(press) = again.take() {
        get_in.p1().write(press);
    }
    for g in get_in.p0().read().filter(|g| g.who == who) {
        *pressed = Some((*g, 0.0));
    }
    if let Some(p) = pressed.as_mut() {
        p.1 += time.delta_secs();
    }
    if seated || pressed.is_some_and(|p| p.1 > PRESSED) {
        *pressed = None;
    }
    let me = match *side {
        Side::Guest(n) => n,
        _ => 0,
    };
    for (goes, stays) in pairs(&cars, me) {
        if let Some((press, _)) = *pressed
            && press.car == goes
        {
            // Whoever walked to it walks to the other one.
            if entering.is_some_and(|e| e.car == goes) {
                commands.entity(who).try_remove::<Entering>();
            }
            // As it was pressed: a passenger's press pulls nobody out.
            *again = Some(GetIn { car: stays, ..press });
            *pressed = None;
        }
        if cars.get(goes).is_ok_and(|c| c.3.0 != NET) {
            commands.entity(goes).try_despawn();
        }
    }
}
