//! What two can do that one cannot: the friend keeps a gun on the keeper while the player is at the safe, carries a part of what was
//! stolen, wants their half of the money, and leads the police away. Whoever is caught at that can be bailed out. And between two
//! jobs the two of them sit on a bench together.
//!
//! Cost: one look at the people round the player ten times a second, and only while a friend is there.

use super::{super::rob::Robberies, super::sitting::Sitting, *};
use oc_citylife::wants as fair;
use oc_economy::wants as economy;
use oc_leisure::wants as fun;
use oc_police::wants as police;

/// So near the player a keeper with their hands up is one the two of them rob.
const ROBS: f32 = 12.0;
/// They let go of the keeper when the player is that far away with the money.
const COVERS: f32 = 22.0;
/// So far away, and out of sight, nobody follows the friend's car any more with their eyes.
const OUT_OF_SIGHT: f32 = 95.0;
/// Seconds they lead the police round after that, and how fast they get away.
const DANCE: f64 = 32.0;
const DANCES: f32 = 17.0;
/// Seconds they look for a way to the car.
const TO_CAR: f64 = 30.0;
/// The officers get to hear of it so often.
const NEWS: f64 = 2.5;
pub(super) const BAIL: i64 = 120;
/// Seconds on a bench until they know each other better, once a day.
const SITS: f32 = 40.0;

/// The friend leads the police round somewhere else.
pub(super) struct Dance {
    friend: usize,
    at: Vec3,
    way: Vec2,
    until: f64,
    told: f64,
    /// The bail, if they do not get away.
    caught: Option<i64>,
}
/// While they are still there and on their way to the car, or in it.
#[derive(Default)]
pub(super) struct Lure {
    since: f64,
    told: f64,
    cheered: bool,
}
impl Lure {
    pub fn new(since: f64) -> Lure {
        Lure { since, ..default() }
    }
}

/// How likely they are to be caught.
fn risk(stars: u8, points: i32, gift: Gift) -> f32 {
    let theirs = if gift == Gift::Drives { 0.4 } else { 1.0 };
    (0.14 * f32::from(stars) - 0.005 * points as f32).clamp(0.04, 0.65) * theirs
}
/// Their half of it.
pub(super) fn half(take: i64) -> i64 {
    take / 2
}
/// How much closer one gets by paying that.
pub(super) fn thanks(share: i64) -> i32 {
    3 + (share / 150).clamp(0, 6) as i32
}

/// Whoever works beside the player hears what came of it, and carries some.
pub(super) fn takings(
    mut p: ResMut<Partner>,
    mut rob: ResMut<Robberies>,
    mut takings: MessageReader<economy::Takings>,
    mut arrested: MessageReader<police::Arrested>,
    player: Query<(Entity, Has<Dead>), With<Player>>,
    (mut talk, mut was): (MessageWriter<Say>, Local<bool>),
) {
    let more: i64 = takings.read().map(|t| t.0).sum();
    let Ok((me, dead)) = player.single() else { return arrested.clear() };
    let caught = arrested.read().filter(|a| a.who == me).count() > 0;
    let lost = std::mem::take(&mut p.lost);
    let there = p.now.as_ref().is_some_and(|n| matches!(n.order, Order::Follow | Order::Wait));
    if (there || *was || lost) && rob.helped(there, lost) {
        say(&mut talk, p.chosen_friend(), "They got what I carried for us. Sorry.");
    }
    *was = there;
    let Some(n) = &mut p.now else { return };
    if dead || caught {
        n.take = 0;
    } else if there && n.down.is_none() {
        n.take += more;
    }
}

/// The friend holds the keeper of a shop at gunpoint whom the player robs, until the player is away.
pub(super) fn covers(
    mut p: ResMut<Partner>,
    (clock, mut covered): (Res<Clock>, ResMut<economy::Covered>),
    player: Query<(&Body, Has<Seated>, Has<Dead>), With<Player>>,
    folk: Query<(Entity, &Person, &Body, &Act, Has<Dead>), Without<Player>>,
    seated: Query<(), With<Seated>>,
    (mut talk, mut looked): (MessageWriter<Say>, Local<f64>),
) {
    let Ok((my, rides, dead)) = player.single() else { return };
    let mut kept = None;
    if let Some(n) = &mut p.now {
        let can = n.order == Order::Follow && n.foe.is_none() && n.down.is_none() && !dead && !rides && !seated.contains(n.who);
        if let Some(keeper) = n.keeps {
            let stays = can && folk.get(keeper).is_ok_and(|k| !k.4 && k.2.at.distance(my.at) < COVERS);
            if !stays {
                n.keeps = None;
                if can {
                    say(&mut talk, n.friend, "Time to go!");
                }
            } else if let (Ok(k), Ok(f)) = (folk.get(keeper), folk.get(n.who)) {
                kept = (matches!(f.3, Act::Aim(_)) && k.2.at.distance(f.2.at) < SHOOTS).then_some(keeper);
            }
        } else if can && clock.seconds > *looked {
            *looked = clock.seconds + 0.1;
            let robbed = |k: &(Entity, &Person, &Body, &Act, bool)| {
                k.1.role == Role::Shopkeeper && !k.4 && *k.3 == Act::HandsUp && k.2.at.distance(my.at) < ROBS
            };
            let near = folk.get(n.who).is_ok_and(|f| f.2.at.distance(my.at) < 20.0);
            if let Some(k) = folk.iter().find(robbed).filter(|_| near) {
                n.keeps = Some(k.0);
                say(&mut talk, n.friend, "I'll watch them. Get the money!");
            }
        }
    }
    covered.set_if_neq(economy::Covered(kept));
}

/// They drive off with the horn on and the police behind them, and ring when it is over.
pub(super) fn lures(
    mut commands: Commands,
    mut p: ResMut<Partner>,
    (town, clock, view, wanted): (Res<Town>, Res<Clock>, Res<View>, Res<Wanted>),
    player: Query<&Body, With<Player>>,
    folk: Query<(&Body, Has<Seated>), Without<Player>>,
    (mut decoy, mut talk): (MessageWriter<police::Decoy>, MessageWriter<Say>),
) {
    let Ok(my) = player.single() else { return };
    let (p, now) = (&mut *p, clock.seconds);
    if let Some(d) = &mut p.dance {
        d.at += Vec3::new(d.way.x, 0.0, d.way.y) * DANCES * clock.dt;
        if now > d.told {
            d.told = now + NEWS;
            decoy.write(police::Decoy(d.at));
        }
        if now > d.until || wanted.stars == 0 {
            let Dance { friend, caught, .. } = *d;
            p.dance = None;
            match caught.filter(|_| wanted.stars > 0) {
                Some(bail) => {
                    (p.bonds[friend].bail, p.bonds[friend].away) = (bail, hours(&clock) + 48.0);
                    say(&mut talk, friend, "They got me. Bail me out, will you?");
                }
                None => {
                    p.bond(friend, 4);
                    say(&mut talk, friend, "Lost them all. Ring me when you need me.");
                }
            }
        }
    }
    let Some(n) = p.now.as_mut().filter(|n| n.order == Order::Lure) else { return };
    let Ok((body, rides)) = folk.get(n.who) else { return };
    let since = now - n.lure.since;
    if !rides {
        if n.down.is_none() && since > TO_CAR {
            n.order = Order::Follow;
            say(&mut talk, n.friend, "I can't get to the car!");
        }
        return;
    }
    if now > n.lure.told {
        n.lure.told = now + NEWS;
        decoy.write(police::Decoy(body.at));
    }
    if !std::mem::replace(&mut n.lure.cheered, true) {
        say(&mut talk, n.friend, "Hey! Over here! Catch me if you can!");
    }
    if body.at.distance(my.at) > OUT_OF_SIGHT && !seen(&town, &view, body.at) {
        let (friend, who, take) = (n.friend, n.who, n.take);
        let way = (flat(body.at) - flat(my.at)).normalize_or(Vec2::X);
        let caught = p.dice.between(0.0, 1.0) < risk(wanted.stars, p.bonds[friend].points, FRIENDS[friend].gift);
        p.dance = Some(Dance {
            friend,
            at: body.at,
            way,
            until: now + DANCE,
            told: now + NEWS,
            caught: caught.then_some(BAIL * i64::from(wanted.stars.max(1))),
        });
        p.bonds[friend].owed += half(take);
        p.now = None;
        commands.entity(who).despawn();
    }
}

/// Some time on a bench does a friendship good.
pub(super) fn sits_with(
    mut p: ResMut<Partner>,
    (clock, sitting): (Res<Clock>, Res<Sitting>),
    (mut talk, mut time): (MessageWriter<Say>, Local<f32>),
) {
    if !sitting.together() {
        *time = 0.0;
        return;
    }
    let Some(friend) = p.now.as_ref().map(|n| n.friend) else { return };
    let was = *time;
    *time += clock.dt;
    let passed = |t: f32| was < t && *time >= t;
    let day = clock.day + 1;
    let first = p.bonds[friend].day != day;
    let [begins, middle, ends] = FRIENDS[friend].says;
    if passed(4.0) {
        say(&mut talk, friend, begins);
    } else if passed(20.0) && first {
        say(&mut talk, friend, middle);
    } else if passed(SITS) && first {
        p.bonds[friend].day = day;
        p.bond(friend, 3);
        say(&mut talk, friend, ends);
    }
}

/// So near the player they are asked for a game, and so long they go on with one that has begun.
const ASKED: f32 = 14.0;
/// The games for fun learn who is there to play against, and we learn where they are to go.
pub(super) fn plays_with(
    mut p: ResMut<Partner>,
    clock: Res<Clock>,
    (mut friend, goes, shared): (ResMut<fun::Friend>, Res<fun::FriendGoes>, Res<fair::Shared>),
    mut over: MessageReader<fun::Friendly>,
    player: Query<(&Body, Has<Seated>), With<Player>>,
    folk: Query<(&Body, Has<Seated>, Has<Dead>), Without<Player>>,
    mut talk: MessageWriter<Say>,
) {
    let p = &mut *p;
    let who = p.follows();
    // To a game, or up to the big wheel.
    let goes = goes.0.or(shared.goes.map(|to| (to, std::f32::consts::FRAC_PI_2, 3.0)));
    let runs = goes.is_some();
    let ready = who.zip(player.single().ok()).filter(|(who, (me, seated))| {
        // A course of golf is long, and so is a court.
        let far = if runs { 60.0 } else { ASKED };
        !seated && folk.get(*who).is_ok_and(|(b, rides, dead)| !rides && !dead && b.at.distance(me.at) < far)
    });
    let Some(n) = &mut p.now else {
        friend.set_if_neq(fun::Friend(None));
        return;
    };
    let f = &FRIENDS[n.friend];
    friend.set_if_neq(fun::Friend(ready.map(|(who, _)| fun::Mate { who, name: f.name, skill: f.games })));
    if ready.is_none() || !runs {
        if n.plays.take().is_some() {
            n.walker = default();
        }
    } else {
        n.plays = goes;
    }
    let i = n.friend;
    if let Some(end) = over.read().last() {
        let line = f.after[usize::from(!end.won)];
        say(&mut talk, i, line);
        let day = clock.day + 1;
        if p.bonds[i].played != day {
            p.bonds[i].played = day;
            p.bond(i, 3);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_friend_who_knows_the_player_well_gets_away_more_often() {
        assert!(risk(4, 0, Gift::None) > risk(1, 0, Gift::None) && risk(4, 80, Gift::None) < risk(4, 0, Gift::None));
        assert!(risk(5, 0, Gift::Drives) < risk(3, 0, Gift::None));
        assert!(risk(0, 100, Gift::Drives) > 0.0 && risk(5, -20, Gift::None) < 0.7);
    }

    #[test]
    fn halves_are_fair_and_a_large_one_is_worth_more() {
        assert_eq!((half(301), half(0)), (150, 0));
        assert!(thanks(1000) > thanks(40) && thanks(1_000_000) < 10);
    }

    /// Whoever was left without their half does not come before they have it.
    #[test]
    fn debts_and_bail_come_before_a_new_job() {
        let mut p = Partner::default();
        p.bonds[1].owed = 200;
        (p.bonds[2].bail, p.bonds[2].away) = (240, 48.0);
        let picks = |cash| rows(&p, false, 1.0, &Offer { cash, ..default() }).into_iter().map(|r| (r.0, r.1.greyed)).collect::<Vec<_>>();
        assert_eq!(
            picks(500),
            [(Pick::Ring(0), false), (Pick::Settle(1), false), (Pick::Bail(2), false), (Pick::Ring(3), false), (Pick::Ring(4), false)]
        );
        assert_eq!(
            picks(100),
            [(Pick::Ring(0), false), (Pick::Settle(1), true), (Pick::Bail(2), true), (Pick::Ring(3), false), (Pick::Ring(4), false)]
        );
    }
}
