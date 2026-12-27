//! Goods off the shelf, paying for them or not, and what is eaten out of the pocket.

use super::{living::Bite, *};
use crate::{goods, pocket::Pocket, robbery::State};

const KEY: &str = "pocket";
/// So near one stands to the place before the goods.
const REACH: f32 = 0.75;
/// No shop is larger than this, from its counter.
const LARGE: f32 = 70.0;
/// So far in front of the door somebody has left.
const OUTSIDE: f32 = -0.7;
/// A keeper sees this far across the shop.
const SEES: f32 = 32.0;
/// Seconds until they have told the police.
const CALLS: f32 = 4.0;
/// With so much health gone the way to eat is shown.
const HUNGRY: f32 = 40.0;

/// What the player carries in their pockets.
#[derive(Resource, Default)]
pub struct Pockets(pub Pocket);

pub(super) fn save(mut asked: MessageReader<Saving>, pockets: Res<Pockets>, mut parts: ResMut<SaveParts>) {
    if asked.read().count() == 0 {
        return;
    }
    match serde_json::to_value(&pockets.0) {
        Ok(v) => drop(parts.0.insert(KEY.into(), v)),
        Err(e) => error!("pocket: not saved: {e}"),
    }
}
pub(super) fn restore(mut told: MessageReader<Restored>, parts: Res<SaveParts>, mut pockets: ResMut<Pockets>) {
    if told.read().count() > 0 {
        pockets.0 = parts.0.get(KEY).and_then(|v| serde_json::from_value::<Pocket>(v.clone()).ok()).unwrap_or_default().tidy();
    }
}

/// Offers what lies before them on a shelf.
pub(super) fn shelves(
    (desk, menu, held, pockets): (Res<Desk>, Res<Menu>, Res<Held>, Res<Pockets>),
    (mut pressed, mut prompt, mut living): (ResMut<Pressed>, ResMut<Prompt>, ResMut<Living>),
    player: Query<Hero, With<Player>>,
) {
    let Ok((_, body, .., None, false)) = player.single() else { return };
    let free = desk.open.is_none() && !desk.just_shut && menu.owner.is_empty() && pressed.focus == Focus::Game;
    if !free || held.aiming || living.busy() {
        return;
    }
    let at = flat(body.at);
    for (i, shop) in SHOPS.iter().enumerate().filter(|(_, s)| s.counter.distance(at) < LARGE) {
        let Some(floor) = shop.floor() else { continue };
        let far = |s: &crate::shelves::Spot| shop.stand(floor, s).0.distance(at);
        let Some(spot) = floor.spots.iter().filter(|s| far(s) < REACH).min_by(|a, b| far(a).total_cmp(&far(b))) else { continue };
        let good = shop.good(spot);
        if pockets.0.full() {
            prompt.offer(counter::RANK, format!("{} · Your pockets are full", good.name.to_uppercase()));
            return;
        }
        let line = format!("E  TAKE · {} · {}", good.name.to_uppercase(), money::dollars(good.price));
        prompt.offer(counter::RANK, line.as_str());
        if pressed.takes(Action::Interact, &prompt, &line) {
            living.take(i, good, shop.stand(floor, spot));
        }
        return;
    }
}

/// Eats out of the pocket.
pub(super) fn eats(
    (desk, menu, held, pockets): (Res<Desk>, Res<Menu>, Res<Held>, Res<Pockets>),
    (pressed, mut prompt, mut living): (Res<Pressed>, ResMut<Prompt>, ResMut<Living>),
    player: Query<Hero, With<Player>>,
    mut out: Out,
) {
    let Ok((_, _, _, health, None, false)) = player.single() else { return };
    if desk.open.is_some() || !menu.owner.is_empty() || pressed.focus != Focus::Game || held.aiming || living.busy() {
        return;
    }
    let missing = health.full - health.now;
    let best = pockets.0.best(missing);
    if let Some((_, good, _)) = best.filter(|_| missing >= HUNGRY) {
        let does = if goods::is_medicine(good.id) { "USE" } else { "EAT" };
        prompt.offer(0, format!("G  {does} · {}", good.name.to_uppercase()));
    }
    if !pressed.now(Action::Eat) {
        return;
    }
    match best {
        None if pockets.0.items.is_empty() => out.answer("Your pockets are empty", false),
        None => out.answer("Pay for it first", false),
        Some(_) if missing < 1.0 => out.answer("You need nothing now", false),
        Some((_, good, health)) => living.eat(Bite { good: good.id, health, pocket: true }),
    }
}

/// Whoever goes out with goods that are not paid for has stolen them, and somebody may have seen it.
#[allow(clippy::too_many_arguments)]
pub(super) fn walks_out(
    (mut pockets, mut staff, clock, town): (ResMut<Pockets>, ResMut<keepers::Staff>, Res<Clock>, Res<Town>),
    player: Query<Hero, With<Player>>,
    keepers: Query<&Body, (With<Person>, Without<Dead>, Without<Player>)>,
    // Where they were last while still inside.
    mut inside: Local<Vec3>,
    (mut crimes, mut calls, mut say): (MessageWriter<Crime>, MessageWriter<wants::Witnessed>, MessageWriter<Say>),
    mut out: Out,
) {
    let Some(id) = pockets.0.unpaid().map(str::to_owned) else { return };
    let Ok((me, body, _, _, _, dead)) = player.single() else { return };
    let Some((i, shop)) = SHOPS.iter().enumerate().find(|(_, s)| s.id == id) else { return pockets.0.give_back(&id) };
    if dead {
        return pockets.0.give_back(&id);
    }
    let at = flat(body.at);
    let left = shop.counter.distance(at) > LARGE || shop.inside(at).is_none_or(|p| p.y < OUTSIDE);
    if !left {
        *inside = body.at;
        return;
    }
    let what = pockets.0.names(&id);
    let worth = pockets.0.walk_out(&id);
    let crime = Crime { kind: CrimeKind::Shoplifting, by: me, victim: None, at: *inside };
    crimes.write(crime);
    let post = &mut staff.posts[i];
    let eyes = *inside + Vec3::Y * 1.5;
    let sees = |keeper: &Entity| {
        let Ok(b) = keepers.get(*keeper) else { return false };
        let (from, way) = (b.at + Vec3::Y * 1.6, eyes - b.at - Vec3::Y * 1.6);
        let far = way.length();
        far < SEES && town.solids.sweep(from, way / far.max(0.1), far, 0.02) > far - 0.3
    };
    let calm = post.stickup.state == State::Calm && post.scared_until < clock.seconds;
    let Some(keeper) = post.keeper.filter(|_| calm).filter(sees) else {
        out.answer(format!("NOT PAID FOR · {what}"), false);
        return;
    };
    *pockets.0.owes.entry(id).or_default() += worth;
    post.phones_until = clock.seconds + f64::from(CALLS) + 1.5;
    calls.write(wants::Witnessed { who: keeper, crime, calls_in_seconds: CALLS });
    say.write(Say { who: shop.name.into(), text: "Hey! That is not paid for!".into(), seconds: 2.5, kind: Spoken::Street });
    out.answer(format!("SEEN · You owe {} {}", shop.name, money::dollars(worth)), false);
}
