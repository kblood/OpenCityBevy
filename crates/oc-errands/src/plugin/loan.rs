//! What somebody lends to the player: it stands ready at its own place. The city parks its cars there too, so those give way: long
//! before when the player does not see it, and after a moment all the same.

use super::menus::Craft;
use super::*;
use crate::people::{Favour, PEOPLE};
use oc_city::collide::{Plan, rects};

/// Who the cars belong to that stand parked all over the city.
const PARKED: &str = "economy";
/// Room is made from this many metres on: before the city parks its cars.
const PREPARES: f32 = 170.0;
/// So many seconds a parked car waits for the player to look away.
const LOOKS_AWAY: f64 = 3.0;
/// Half the width and half the length of a place. The next one at a kerb is six metres on.
const PLACE: Vec2 = Vec2::new(1.2, 2.5);
const HAS_IT: &str = "But you have it already. Look where you left it.";
const TAKEN: &str = "Something stands in its place. Move that first.";

/// A craft as the query finds it: the last says that it is a boat or an aircraft.
type Found<'a> = (Entity, &'a Body, &'a Vehicle, &'a Owner, bool);

/// What is lent, and where it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lent {
    model: &'static str,
    paint: u32,
    pub at: Vec2,
    yaw: f32,
}
impl Lent {
    pub fn of(favour: Favour) -> Option<Lent> {
        let Favour::Lend(model, paint, at, yaw) = favour else { return None };
        Some(Lent { model, paint, at: at.into(), yaw })
    }
    /// Whether it reaches into the place, or a boat lies too near.
    fn is_met_by(&self, (_, body, _, _, off_road): &Found) -> bool {
        let at = flat(body.at);
        if *off_road {
            return at.distance(self.at) < 4.0;
        }
        rects(plan(at, body.yaw, Vec2::new(body.half.x, body.half.z)), plan(self.at, self.yaw, PLACE)).is_some()
    }
}
fn plan(at: Vec2, yaw: f32, half: Vec2) -> Plan {
    let way = Vec2::new(yaw.sin(), yaw.cos());
    (at, Vec2::new(way.y, -way.x), way, half)
}

/// One of the city's parked cars, which nobody has taken.
fn is_parked((_, _, v, owner, _): &Found) -> bool {
    owner.0 == PARKED && v.keeper == Keeper::Civilian && v.seats.iter().all(Option::is_none)
}

/// Whether the player could see a car vanish. Far off nobody notices.
fn sees(view: &View, town: &Town, car: &Body) -> bool {
    let nose = Vec3::new(car.yaw.sin(), 0.0, car.yaw.cos()) * car.half.z;
    let point = |p: Vec3| {
        let to = p + Vec3::Y * 1.2 - view.eye;
        let off = to.length();
        off < 6.0 || to.dot(view.forward) > 0.45 * off && town.solids.sweep(view.eye, to / off, off, 0.1) > off - 2.0
    };
    view.eye.distance(car.at) < 110.0 && [car.at, car.at + nose, car.at - nose].into_iter().any(point)
}

/// The player asks for it. It comes as soon as its place is free; the city's parked cars are no reason to refuse.
pub(super) fn lend(
    g: &mut Errands,
    new: Lent,
    now: f64,
    crafts: &Query<Craft, Without<Player>>,
    commands: &mut Commands,
) -> Result<(), &'static str> {
    let old = g.loan.and_then(|e| crafts.get(e).ok());
    if let Some((_, body, v, owner, _)) = old
        && (owner.0 != OWNER || v.seats.iter().any(Option::is_some) || flat(body.at).distance(new.at) < 12.0)
    {
        return Err(HAS_IT);
    }
    // Whoever only drives by is gone in a moment.
    let stays = |c: &Found| !is_parked(c) && !g.giving_way.contains(&c.0) && c.1.velocity.length() < 1.0;
    if crafts.iter().any(|c| new.is_met_by(&c) && stays(&c)) {
        return Err(TAKEN);
    }
    if g.coming.is_some() {
        return Err(HAS_IT);
    }
    if let Some((e, ..)) = old {
        commands.entity(e).try_despawn();
    }
    (g.loan, g.coming) = (None, Some((new, now)));
    Ok(())
}

/// Makes room, and brings what was asked for.
pub(super) fn stands_ready(
    mut errands: ResMut<Errands>,
    (story, clock, town, view): (Res<Story>, Res<Clock>, Res<Town>, Res<View>),
    player: Query<&Body, With<Player>>,
    crafts: Query<Craft, Without<Player>>,
    mut commands: Commands,
    mut tell: Tell,
) {
    let (g, now) = (&mut *errands, clock.seconds);
    // They have to be ours before we may take them away.
    g.giving_way.retain(|&car| match crafts.get(car) {
        Ok(c) if c.3.0 == OWNER => {
            commands.entity(car).try_despawn();
            false
        }
        Ok(c) => is_parked(&c),
        Err(_) => false,
    });
    let (new, since) = match g.coming {
        Some((new, since)) => (new, Some(since)),
        None => {
            if now < g.room {
                return;
            }
            g.room = now + EVERY;
            let Ok(me) = player.single().map(|b| flat(b.at)) else { return };
            if g.loan.is_some_and(|e| crafts.contains(e)) {
                return;
            }
            let ready = |p: &&Person| life::refuses(p, &g.ledger, &story.quests, hours(&clock)).is_none();
            let mut lent = PEOPLE.iter().copied().filter(ready).filter_map(|p| Lent::of(p.favour));
            let Some(next) = lent.find(|l| l.at.distance(me) < PREPARES) else { return };
            (next, None)
        }
    };
    let mut free = true;
    for c in crafts.iter().filter(|c| new.is_met_by(c)) {
        free = false;
        let late = since.is_some_and(|since| now - since > LOOKS_AWAY);
        if is_parked(&c) && !g.giving_way.contains(&c.0) && (late || !sees(&view, &town, c.1)) {
            tell.release.write(Release { entity: c.0, to: OWNER });
            g.giving_way.push(c.0);
        }
    }
    if free && since.is_some() {
        let entity = commands.spawn_empty().id();
        tell.car.write(MakeCar {
            entity,
            owner: OWNER,
            model: new.model.into(),
            paint: new.paint,
            keeper: Keeper::Story,
            at: Vec3::new(new.at.x, 0.2, new.at.y),
            yaw: new.yaw,
            motion: Motion::Free,
        });
        (g.loan, g.coming) = (Some(entity), None);
    }
}
