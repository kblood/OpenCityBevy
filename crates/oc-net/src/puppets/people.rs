//! What a puppet person does: what they look like and hold, and getting in and out with the usual motions.

use super::{Follow, FriendName, Mirror, NET, unseen};
use crate::{mirrors::Known, protocol::NetId, seam::Friends};
use bevy::prelude::*;
use oc_contract::*;
use oc_figures::{
    looks::Diver,
    wants::{Wears, Wields},
};
use std::collections::HashSet;

/// Farther than this from a door they walk there first; `GetIn` itself is not answered much farther away.
pub(super) const REACH: f32 = 8.0;
/// A seat not reached after this long is taken at once, if nobody here can see it.
pub(super) const PATIENCE: f32 = 3.0;
/// A request that was not answered is made again.
const AGAIN: f32 = 0.5;
/// So long what somebody else asked core to do with them counts, while their keeper does not say it yet.
const GRACE: f32 = 8.0;

/// A car's number and a seat, or on foot.
type Sat = Option<(NetId, u8)>;

/// The weapon ids seen so far: the figures want them for ever.
#[derive(Resource, Default)]
pub(super) struct Weapons(HashSet<&'static str>);
impl Weapons {
    fn keep(&mut self, id: &str) -> &'static str {
        if let Some(known) = self.0.get(id) {
            return known;
        }
        let new: &'static str = if id.is_empty() { "" } else { Box::leak(id.to_owned().into_boxed_str()) };
        self.0.insert(new);
        new
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Doing {
    /// Where the keeper has them.
    #[default]
    Follow,
    /// On foot to a car that is far off.
    Walking,
    /// Asked to get in; core walks and climbs.
    Boarding,
    Sitting,
    /// Asked to get out.
    Alighting,
    /// Knocked over here, by something of this machine's: they get up by themselves.
    Down,
}

/// On a puppet person.
#[derive(Component, Default)]
pub(super) struct Ways {
    pub(super) doing: Doing,
    since: f32,
    /// How long the seat has been other than the keeper says.
    waited: f32,
    again: f32,
    want: Option<(NetId, u8)>,
    hidden: bool,
    /// Has been here on foot or in a seat. One who was made to sit in a car and has not sat yet has not been seen at all.
    met: bool,
    /// Asked of core by somebody else (the keeper of a car, who was asked by their player), and for how much longer it counts.
    asked: Option<(Sat, f32)>,
    /// Where they sat last frame: core may have them out of it already when we hear who asked.
    sat: Sat,
}
impl Ways {
    /// Do they go where the keeper's places say?
    pub(super) fn led(&self) -> bool {
        self.doing == Doing::Follow && self.asked.is_none()
    }
}

/// Somebody else may ask core to seat them or to put them out before their keeper's mirror says so (`deeds`). That then counts as
/// what they do, so that they are neither put out again nor put back. Our own requests always say what the mirror says.
pub(super) fn overhear(
    mut get_in: MessageReader<GetIn>,
    mut get_out: MessageReader<GetOut>,
    known: Res<Known>,
    mirrors: Query<Mirror>,
    mut people: Query<(&Follow, &mut Ways)>,
) {
    let said = |follow: &Follow| mirrors.get(follow.mirror).ok().and_then(|m| m.4).map(|p| p.seat);
    let hear = |ways: &mut Ways, what: Sat| {
        if ways.asked.is_none_or(|a| a.0 != what) {
            ways.asked = Some((what, GRACE));
        }
    };
    for g in get_in.read() {
        if let Ok((follow, mut ways)) = people.get_mut(g.who)
            && let Some(car) = known.id(g.car)
            && said(follow).is_some_and(|s| s != Some((car, g.seat)))
        {
            hear(&mut ways, Some((car, g.seat)));
        }
    }
    for g in get_out.read() {
        // We put somebody out only when the mirror says otherwise than where they sit.
        if let Ok((follow, mut ways)) = people.get_mut(g.who)
            && said(follow).is_some_and(|s| s.is_some() && s == ways.sat)
        {
            hear(&mut ways, None);
        }
    }
}

type Dressed = (
    Entity,
    &'static Follow,
    &'static mut Person,
    &'static mut Owner,
    Option<&'static mut Health>,
    Option<&'static mut Wields>,
    Option<&'static Pastime>,
    (Option<&'static FriendName>, Option<&'static Wears>, Option<&'static Diver>, Option<&'static OnLead>),
    Has<Dead>,
    Has<Ways>,
);

pub(super) fn dress(
    mut commands: Commands,
    clock: Res<Clock>,
    friends: Res<Friends>,
    mut weapons: ResMut<Weapons>,
    mirrors: Query<Mirror>,
    mut people: Query<Dressed>,
) {
    for (who, follow, mut person, mut owner, health, wields, pastime, (name, wears, diver, lead), dead, ways) in &mut people {
        let Some(shown) = mirrors.get(follow.mirror).ok().and_then(|m| m.4) else { continue };
        // A crowd that was handed one of them, say after a car was taken, does not keep them. Any other owner has taken them over.
        if owner.0 == "people" {
            owner.0 = NET;
        } else if owner.0 != NET {
            continue;
        }
        if (person.role, person.seed) != (shown.role, shown.seed) {
            (person.role, person.seed) = (shown.role, shown.seed);
        }
        let mut e = commands.entity(who);
        if !ways {
            e.try_insert(Ways::default());
        }
        // The keeper takes the health off; what hits here is told to them and not kept.
        if let Some(mut health) = health {
            let now = if shown.dead { 0.0 } else { health.full };
            if health.now != now {
                health.now = now;
            }
        }
        if shown.dead && !dead {
            e.try_insert(Dead { since: clock.seconds, by: None });
        } else if !shown.dead && dead {
            e.try_remove::<Dead>();
        }
        match shown.pastime {
            Some(p) if pastime != Some(&p) => _ = e.try_insert(p),
            None if pastime.is_some() => _ = e.try_remove::<Pastime>(),
            _ => {}
        }
        match shown.lead {
            Some(l) if lead != Some(&l) => _ = e.try_insert(l),
            None if lead.is_some() => _ = e.try_remove::<OnLead>(),
            _ => {}
        }
        let held = Wields(weapons.keep(&shown.holds));
        match wields {
            Some(mut w) => _ = w.set_if_neq(held),
            None => _ = e.try_insert(held),
        }
        if let Some(player) = shown.player {
            let said = friends.0.iter().find(|f| f.number == player).map(|f| f.name.clone());
            let new = FriendName { player, name: said.unwrap_or_else(|| format!("Friend {player}")) };
            if name != Some(&new) {
                e.try_insert(new);
            }
            // The clothes of a friend are their own, not what the seed would give.
            match shown.wears.as_deref() {
                Some(&looks) if wears.map(|w| w.0) != Some(looks) => _ = e.try_insert(Wears(looks)),
                None if wears.is_some() => _ = e.try_remove::<Wears>(),
                _ => {}
            }
            match shown.diver {
                Some(d) if diver != Some(&d) => _ = e.try_insert(d),
                None if diver.is_some() => _ = e.try_remove::<Diver>(),
                _ => {}
            }
        }
    }
}

/// The door of a seat, near enough to walk to: core finds the real one.
fn door(car: &Body, seat: u8) -> Vec3 {
    let (sin, cos) = car.yaw.sin_cos();
    let side = if seat.is_multiple_of(2) { 1.0 } else { -1.0 };
    let ahead = if seat >= 2 { -0.6 } else { 0.3 };
    car.at + Vec3::new(cos, 0.0, -sin) * side * (car.half.x + 0.5) + Vec3::new(sin, 0.0, cos) * ahead
}

type Acting = (
    Entity,
    &'static Follow,
    &'static mut Ways,
    &'static Body,
    &'static mut Act,
    &'static mut Walk,
    &'static mut Motion,
    Option<&'static Seated>,
    Option<&'static mut Visibility>,
    &'static Owner,
);

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Asks<'w> {
    get_in: MessageWriter<'w, GetIn>,
    get_out: MessageWriter<'w, GetOut>,
    teleport: MessageWriter<'w, Teleport>,
}

pub(super) fn act(
    time: Res<Time<Real>>,
    view: Option<Res<View>>,
    known: Res<Known>,
    mirrors: Query<Mirror>,
    cars: Query<&Body, With<Vehicle>>,
    mut people: Query<Acting, With<Person>>,
    mut asks: Asks,
) {
    let dt = time.delta_secs();
    let view = view.as_deref();
    for (who, follow, mut ways, body, mut act, mut walk, mut motion, seated, visibility, owner) in &mut people {
        if owner.0 != NET {
            continue;
        }
        let Some(shown) = mirrors.get(follow.mirror).ok().and_then(|m| m.4) else { continue };
        // What the keeper says, unless somebody has asked core for something the keeper has not said yet.
        if let Some((what, left)) = &mut ways.asked {
            *left -= dt;
            if *what == shown.seat || *left <= 0.0 {
                ways.asked = None;
            }
        }
        let want = ways.asked.map_or(shown.seat, |a| a.0);
        let car = want.and_then(|(id, _)| known.entity(id)).and_then(|e| cars.get(e).ok().map(|b| (e, b)));
        let settled = match (want, seated) {
            (None, None) => true,
            (Some((_, seat)), Some(s)) => car.is_some_and(|c| c.0 == s.car) && seat == s.seat,
            _ => false,
        };
        ways.waited = if settled || want != ways.want { 0.0 } else { ways.waited + dt };
        ways.want = want;
        ways.sat = seated.and_then(|s| known.id(s.car).map(|id| (id, s.seat)));
        ways.since += dt;
        ways.again -= dt;
        ways.met |= want.is_none() || seated.is_some() || ways.waited > PATIENCE;
        // Seated in a car whose mirror is not here: nothing to show them in yet. And one who was made along with their car does not
        // stand in the road while it rolls on: they are not seen until they sit in it.
        let new = !ways.met;
        let hidden = want.is_some() && seated.is_none() && (car.is_none() || new);
        if hidden != ways.hidden
            && let Some(mut visibility) = visibility
        {
            *visibility = if hidden { Visibility::Hidden } else { Visibility::Inherited };
            ways.hidden = hidden;
        }
        let limp = if shown.dead { Act::Limp } else { shown.act };
        let under_way = ways.since < 3.0;
        let next = match (want, seated, car) {
            (_, Some(_), _) if !settled => Doing::Alighting,
            (_, Some(_), _) => Doing::Sitting,
            // Core still plays the way out, or in.
            (None, None, _) if ways.doing == Doing::Alighting && *act == Act::GetOut && under_way => Doing::Alighting,
            (None, None, _) if ways.doing == Doing::Boarding && *act == Act::GetIn && under_way => Doing::Boarding,
            (Some(_), None, Some(_)) if new => Doing::Boarding,
            (Some((_, seat)), None, Some((_, car))) => {
                let far = body.at.distance(door(car, seat));
                let reach = if ways.doing == Doing::Boarding { REACH + 2.0 } else { REACH };
                if far > reach && ways.asked.is_none() { Doing::Walking } else { Doing::Boarding }
            }
            _ if *act == Act::Limp && limp != Act::Limp => Doing::Down,
            _ => Doing::Follow,
        };
        if next != ways.doing {
            (ways.doing, ways.since, ways.again) = (next, 0.0, 0.0);
            *walk = Walk::default();
        }
        if !matches!(next, Doing::Follow | Doing::Sitting) {
            motion.set_if_neq(Motion::Free);
        }
        match next {
            Doing::Follow => {
                *walk = Walk::default();
                act.set_if_neq(limp);
            }
            Doing::Sitting => {
                let sits = if matches!(limp, Act::Move | Act::GetIn | Act::GetOut) { Act::Sit } else { limp };
                act.set_if_neq(sits);
            }
            Doing::Alighting => {
                if seated.is_some() && ways.again <= 0.0 {
                    asks.get_out.write(GetOut { who, dive: shown.act == Act::Limp });
                    ways.again = AGAIN;
                }
            }
            Doing::Walking => {
                if let (Some((_, seat)), Some((_, car))) = (want, car) {
                    let to = door(car, seat) - body.at;
                    *walk = Walk { way: Vec2::new(to.x, to.z).normalize_or_zero(), speed: 3.5, face: None, jump: false };
                }
            }
            Doing::Boarding => {
                if let (Some((_, seat)), Some((car, at))) = (want, car)
                    && ways.again <= 0.0
                {
                    if new {
                        asks.teleport.write(Teleport { who, at: at.at, yaw: at.yaw });
                    }
                    asks.get_in.write(GetIn { who, car, seat, force: false });
                    ways.again = AGAIN;
                }
            }
            Doing::Down => {}
        }
        if ways.waited > PATIENCE && unseen(body.at, view) && car.is_none_or(|(_, c)| unseen(c.at, view)) {
            match (next, want, car) {
                // Into the car, and core seats whoever stands in one at once.
                (Doing::Walking | Doing::Boarding, Some((_, seat)), Some((car, at))) => {
                    asks.teleport.write(Teleport { who, at: at.at, yaw: at.yaw });
                    asks.get_in.write(GetIn { who, car, seat, force: false });
                }
                (Doing::Alighting, ..) => {
                    let at = follow.track.at(follow.play.0.unwrap_or_default()).map_or(body.at, |p| p.at);
                    asks.teleport.write(Teleport { who, at, yaw: body.yaw });
                }
                _ => {}
            }
            ways.waited = PATIENCE - AGAIN;
        }
    }
}
