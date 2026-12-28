//! Time together: the friend sits beside the player on the big wheel, gets into the cab with them, has the same to eat, carries a box
//! of fish, and has a few rounds to spare.
//!
//! Cost: a few comparisons in a frame, and only while a friend is there.

use super::*;
use oc_citylife::wants as fair;
use oc_economy::wants as economy;
use oc_leisure::wants as fun;
use oc_missions::wants::Along;

/// So near the player they ride with them and eat with them.
const NEAR: f32 = 14.0;
const TABLE: f32 = 7.0;
/// So near they carry the fish.
const HELPS_WITH: f32 = 30.0;
/// Seconds for a plate, and for handing something over, and when the other has it.
const EATS: f64 = 4.3;
pub(super) const HANDS_OVER: f64 = 0.95;
const HAS_IT: f64 = 0.45;

/// Something that takes them a moment, during which they stand still.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Moment {
    Eats,
    /// Rounds for the player, who reaches out for them; and whether they have them.
    Hands {
        got: bool,
    },
}

/// Tells the others who is with the player.
pub(super) fn is_there(
    p: Res<Partner>,
    (mut company, mut along, mut helps, mut table): (ResMut<fair::Company>, ResMut<Along>, ResMut<fun::Helps>, ResMut<economy::Table>),
    player: Query<(&Body, Has<Seated>), With<Player>>,
    folk: Query<(&Body, Has<Seated>, Has<Dead>), Without<Player>>,
) {
    let there = p.follows().zip(player.single().ok()).and_then(|(who, (me, seated))| {
        let (body, rides, dead) = folk.get(who).ok()?;
        (!dead).then(|| (who, body.at.distance(me.at), !seated && !rides))
    });
    company.set_if_neq(fair::Company(there.filter(|t| t.2 && t.1 < NEAR).map(|t| t.0)));
    table.set_if_neq(economy::Table(there.is_some_and(|t| t.2 && t.1 < TABLE)));
    along.set_if_neq(Along(there.map(|t| t.0)));
    helps.set_if_neq(fun::Helps(there.is_some_and(|t| t.1 < HELPS_WITH)));
}

/// What they say on the wheel, and that it does the friendship good.
pub(super) fn rides_with(
    mut p: ResMut<Partner>,
    (clock, shared): (Res<Clock>, Res<fair::Shared>),
    (mut talk, mut high): (MessageWriter<Say>, Local<bool>),
) {
    let p = &mut *p;
    let Some(n) = &mut p.now else { return *high = false };
    let was = std::mem::replace(&mut n.aboard, shared.aboard == Some(n.who));
    let (i, day) = (n.friend, clock.day + 1);
    let [top, end] = FRIENDS[i].wheel;
    if shared.high && !std::mem::replace(&mut *high, shared.high) {
        say(&mut talk, i, top);
    }
    // Only a ride that went over the top was one.
    if was && !n.aboard && std::mem::take(&mut *high) {
        n.walker = default();
        say(&mut talk, i, end);
        if p.bonds[i].rode != day {
            p.bonds[i].rode = day;
            p.bond(i, 3);
        }
    }
}

/// They have the same as the player, and hand over what they were asked for.
pub(super) fn has_the_same(
    mut commands: Commands,
    mut p: ResMut<Partner>,
    (clock, sitting): (Res<Clock>, Res<Sitting>),
    mut eats: MessageReader<economy::Eats>,
    player: Query<(Entity, &Body), With<Player>>,
    mut folk: Query<(&Body, &mut Health, Has<Seated>), Without<Player>>,
    (mut talk, mut give): (MessageWriter<Say>, MessageWriter<GiveWeapon>),
) {
    let ate = eats.read().last().is_some();
    let (p, now) = (&mut *p, clock.seconds);
    let follows = p.follows();
    let (Ok((me, my)), Some(n)) = (player.single(), &mut p.now) else { return };
    let i = n.friend;
    if let Some((what, until)) = &mut n.moment {
        let Ok((body, mut health, rides)) = folk.get_mut(n.who) else { return };
        // A fight, a car or the way home come first.
        let broken = follows.is_none() || rides || body.at.distance(my.at) > TABLE * 2.0;
        if let Moment::Hands { got } = what
            && !*got
            && !broken
            && now > *until - HANDS_OVER + HAS_IT
        {
            *got = true;
            give.write(GiveWeapon { who: me, weapon: "ammo".into(), rounds: 0 });
        }
        if broken || now > *until {
            if *what == Moment::Eats {
                health.now = health.full;
            } else {
                commands.entity(me).try_remove::<Pastime>();
            }
            commands.entity(n.who).try_remove::<Pastime>();
            n.moment = None;
        }
        return;
    }
    let near = follows.is_some_and(|who| folk.get(who).is_ok_and(|(b, _, rides)| !rides && b.at.distance(my.at) < TABLE));
    if ate && near && !n.aboard && !sitting.has(n.who) {
        n.moment = Some((Moment::Eats, now + EATS));
        commands.entity(n.who).try_insert(Pastime::Meal { table: false });
        say(&mut talk, i, FRIENDS[i].eats);
        let day = clock.day + 1;
        if p.bonds[i].ate != day {
            p.bonds[i].ate = day;
            p.bond(i, 2);
        }
    }
}
