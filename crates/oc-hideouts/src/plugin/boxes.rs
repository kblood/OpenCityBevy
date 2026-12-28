//! Boxes that go in and out of cars by hand, and those that others find for the player.

use super::*;
use crate::layout::What as Kind;

/// Names of boxes that do not come from a hideout.
const OTHERS: [&str; 17] = [
    "toolbox",
    "box of car radios",
    "box of spare parts",
    "crate of wine",
    "bag of groceries",
    "bag of clothes",
    "suitcase",
    "sports bag",
    "set of golf clubs",
    "tennis racket",
    "camera bag",
    "laptop",
    "tent",
    "set of drills",
    "box of parcels",
    "case of fishing gear",
    "courier parcel",
];

/// The name as this crate keeps it.
fn known(name: &str) -> &'static str {
    let goods = LAYOUTS.iter().flat_map(|l| l.loot.iter()).filter(|x| x.what == Kind::Goods).map(|x| x.name);
    goods.chain(OTHERS).find(|n| *n == name).unwrap_or("box of goods")
}

pub(super) fn haul(
    mut gangs: ResMut<Gangs>,
    mut asked: MessageReader<Haul>,
    me: Query<Entity, With<Player>>,
    mut shown: ResMut<Boxes>,
    mut commands: Commands,
) {
    let g = &mut *gangs;
    let Ok(me) = me.single() else { return };
    let had = g.carried;
    for m in asked.read() {
        match m {
            Haul::Handed => g.carried = None,
            Haul::Into(car) => g.stowed.extend(g.carried.take().map(|load| (*car, load))),
            Haul::OutOf(car) if g.carried.is_none() && g.dragged.is_none() => {
                g.carried = g.stowed.iter().rposition(|s| s.0 == *car).map(|i| g.stowed.remove(i).1);
            }
            Haul::New { car: Some(car), name, worth } => g.stowed.push((*car, Load { name: known(name), worth: *worth })),
            Haul::New { car: None, name, worth } if g.carried.is_none() => g.carried = Some(Load { name: known(name), worth: *worth }),
            Haul::Over { from, to: Some(to) } => g.stowed.iter_mut().filter(|s| s.0 == *from).for_each(|s| s.0 = *to),
            Haul::Over { from, to: None } => g.stowed.retain(|s| s.0 != *from),
            _ => {}
        }
    }
    if g.carried != had {
        match g.carried {
            Some(load) => _ = commands.entity(me).try_insert(Carries { what: load.name }),
            None => _ = commands.entity(me).try_remove::<Carries>(),
        }
    }
    let carried = shown.carried.as_ref().map(|c| (c.0.as_str(), c.1));
    let stowed = shown.stowed.iter().map(|s| (s.0, s.1.as_str(), s.2));
    if carried != g.carried.map(|c| (c.name, c.worth)) || !stowed.eq(g.stowed.iter().map(|s| (s.0, s.1.name, s.1.worth))) {
        shown.carried = g.carried.map(|c| (c.name.into(), c.worth));
        shown.stowed = g.stowed.iter().map(|s| (s.0, s.1.name.into(), s.1.worth)).collect();
    }
}
