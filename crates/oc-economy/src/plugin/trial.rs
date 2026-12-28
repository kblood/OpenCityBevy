//! A drive in one of the dealer's cars before it is bought: he hands over the key at its door, and looks at the clock.

use super::*;
use crate::{
    dealer::{self, TRIAL_FAR, TRIAL_SECONDS},
    shops::Kind,
};

/// So near one stands to the side of the car.
const REACH: f32 = 1.3;
/// Seconds before the end at which he is reminded.
const REMINDS: f32 = 45.0;
/// So far away he may turn his back, and somebody drives it to its stand again.
const TURNED: f32 = 14.0;

/// He has the key of this one, which stood on a stand.
#[derive(Component, Clone, Copy, Debug)]
pub struct Trial {
    since: f64,
    /// Its shape when he got the key.
    shape: f32,
    /// He has sat in it, and been off the lot.
    sat: bool,
    out: bool,
    reminded: bool,
}
/// He has tried it, and may buy it at its door. It stands somewhere on the lot.
#[derive(Component, Clone, Copy, Debug)]
pub struct Tried;

type OnLot<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static Body, &'static mut Vehicle, &'static OnStand, Has<Tried>),
    (Without<Trial>, Without<Player>, Without<cars::Fresh>),
>;

fn price(n: usize, staff: &keepers::Staff) -> i64 {
    dealer::asks(n, staff.gone[n])
}
/// Whether the dealer is at work and has time for him.
fn deals(clock: &Clock, staff: &keepers::Staff, wanted: &Wanted) -> bool {
    let (i, shop) = SHOPS.iter().enumerate().find(|(_, s)| s.kind == Kind::Dealer).expect("there is a dealer");
    let post = &staff.posts[i];
    shop.open(clock.hour) && post.keeper.is_some() && post.dead_since.is_none() && post.scared_until < clock.seconds && wanted.stars == 0
}
fn dealer_says(say: &mut MessageWriter<Say>, text: impl Into<String>) {
    let name = SHOPS.iter().find(|s| s.kind == Kind::Dealer).expect("there is a dealer").name;
    say.write(Say { who: name.into(), text: text.into(), seconds: 4.5, kind: Spoken::Street });
}

/// At the side of a car on the lot: the key for a drive, and after the drive the car itself.
pub(super) fn offer(
    mut commands: Commands,
    (desk, menu, mut pressed, mut prompt): (Res<Desk>, Res<Menu>, ResMut<Pressed>, ResMut<Prompt>),
    (clock, wanted, mut staff, mut lot): (Res<Clock>, Res<Wanted>, ResMut<keepers::Staff>, ResMut<cars::Lot>),
    (mut wallet, mut garaged, mut disk): (ResMut<Wallet>, ResMut<Garaged>, ResMut<saving::Disk>),
    player: Query<Hero, With<Player>>,
    out_now: Query<(), With<Trial>>,
    mut cars: OnLot,
    (mut get_in, mut say): (MessageWriter<GetIn>, MessageWriter<Say>),
    mut out: Out,
) {
    let Ok((hero, me, _, _, None, false)) = player.single() else { return };
    let free = desk.open.is_none() && !desk.just_shut && menu.owner.is_empty() && pressed.focus == Focus::Game;
    // One key at a time.
    if !free || !out_now.is_empty() || !deals(&clock, &staff, &wanted) || dealer::stand(2).0.distance(flat(me.at)) > 60.0 {
        return;
    }
    // Beside it, not at its nose, where the bonnet is.
    let beside = |body: &Body| {
        let at = Quat::from_rotation_y(-body.yaw) * (me.at - body.at);
        at.y.abs() < 1.5 && at.z.abs() < body.half.z * 0.75 && (at.x.abs() - body.half.x) < REACH
    };
    let near = cars.iter_mut().filter(|c| beside(c.1) && c.2.seats.iter().all(Option::is_none));
    let gap = |b: &Body| flat(b.at).distance_squared(flat(me.at));
    let Some((car, body, mut v, &OnStand(n), tried)) = near.min_by(|a, b| gap(a.1).total_cmp(&gap(b.1))) else { return };
    let (name, price) = (dealer::name_of(&v.model), price(n, &staff));
    if tried {
        let line = format!("E  BUY THE {} · {}", name.to_uppercase(), money::dollars(price));
        prompt.offer(counter::RANK, line.as_str());
        if pressed.takes(Action::Interact, &prompt, &line) {
            if !wallet.spend(price) {
                return out.answer(format!("You need {}", money::dollars(price)), false);
            }
            cars::hand_over((car, n), body, &mut v, &mut garaged, (&mut *lot, &mut *staff), &mut commands);
            commands.entity(car).try_remove::<Tried>();
            out.answer(format!("The {name} is yours"), true);
            out.play("till", body.at);
            disk.autosave();
        }
        return;
    }
    let line = format!("E  TRY THE {} · {}", name.to_uppercase(), money::dollars(price));
    prompt.offer(counter::RANK, line.as_str());
    if pressed.takes(Action::Interact, &prompt, &line) {
        v.keeper = Keeper::Player;
        commands.entity(car).try_insert(Trial { since: clock.seconds, shape: v.shape, sat: false, out: false, reminded: false });
        get_in.write(GetIn { who: hero, car, seat: 0, force: false });
        dealer_says(
            &mut say,
            format!(
                "{}. Says so on the card. Round the block and back, three minutes.",
                dealer::past(n, staff.gone[n]).card.replace(" · ", ", ")
            ),
        );
    }
}

/// While he has the key: the clock, the lot, and what happens when he does not come back.
pub(super) fn drive(
    mut commands: Commands,
    (clock, mut staff, mut lot, mut wallet): (Res<Clock>, ResMut<keepers::Staff>, ResMut<cars::Lot>, ResMut<Wallet>),
    player: Query<(Entity, &Body), With<Player>>,
    mut cars: Query<(Entity, &Body, &mut Vehicle, &OnStand, &mut Trial)>,
    (mut say, mut crime, mut release): (MessageWriter<Say>, MessageWriter<Crime>, MessageWriter<Release>),
    mut out: Out,
) {
    let Ok((hero, me)) = player.single() else { return };
    for (car, body, mut v, &OnStand(n), mut trial) in &mut cars {
        let at = flat(body.at);
        let inside = v.seats[0] == Some(hero);
        let gone = (clock.seconds - trial.since) as f32;
        let home = dealer::on_lot(at);
        (trial.sat, trial.out) = (trial.sat || inside, trial.out || !home);
        if v.shape <= 0.0 || gone > TRIAL_SECONDS || dealer::stand(2).0.distance(at) > TRIAL_FAR {
            // He keeps it, and the dealer keeps the number.
            commands.entity(car).remove::<(OnStand, Trial)>().try_insert(Loose);
            (lot.stands[n], staff.sold[n]) = (None, true);
            crime.write(Crime { kind: CrimeKind::CarTheft, by: hero, victim: None, at: body.at });
            out.note("The dealer has reported his car as stolen", false);
            continue;
        }
        if !trial.reminded && gone > TRIAL_SECONDS - REMINDS {
            trial.reminded = true;
            out.note("The dealer wants his car back", false);
        }
        // He got out, or never got in: he has walked off, or is done with it.
        let empty = v.seats.iter().all(Option::is_none);
        let left = if trial.sat { body.velocity.length() < 0.3 } else { gone > 8.0 || me.at.distance(body.at) > 8.0 };
        if !(home && empty && left) {
            continue;
        }
        let owes = dealer::scratched(n, trial.shape, v.shape);
        if owes > 0 {
            wallet.take(owes);
            out.note(format!("-{} · New dents", money::dollars(owes)), false);
            dealer_says(&mut say, "That dent was not on the card.");
        } else if trial.out {
            let bent = dealer::past(n, staff.gone[n]).bent != 0.0;
            dealer_says(
                &mut say,
                if bent { "It likes corners. Some of them. That's why it's cheap." } else { "Well? Straight as a ruler, isn't it?" },
            );
        }
        v.keeper = Keeper::Civilian;
        release.write(Release { entity: car, to: OWNER });
        let mut car = commands.entity(car);
        car.try_remove::<Trial>();
        if trial.out {
            car.try_insert(Tried);
        }
    }
}

/// Once he looks elsewhere, one that he has tried stands on its stand again.
pub(super) fn back(
    view: Res<View>,
    player: Query<&Body, With<Player>>,
    cars: Query<(Entity, &Body, &Vehicle, &OnStand, &Owner), Without<Trial>>,
    mut teleport: MessageWriter<Teleport>,
    town: Res<Town>,
) {
    let Ok(me) = player.single() else { return };
    for (car, body, v, &OnStand(n), owner) in &cars {
        let ((to, yaw), at) = (dealer::stand(n), flat(body.at));
        let away = [to, at].iter().all(|p| p.distance(flat(me.at)) > TURNED && keepers::unseen(&view, *p));
        if at.distance(to) > 0.8 && away && owner.0 == OWNER && v.seats.iter().all(Option::is_none) {
            teleport.write(Teleport { who: car, at: grounded(&town, to), yaw });
        }
    }
}
