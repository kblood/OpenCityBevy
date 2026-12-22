//! The player's hand on the mouse or the stick, before anybody else hears of it: the weapon wheel takes the look while it is open,
//! and the glass on a gun and the help for a pad slow it down.

use super::*;
use crate::{
    arsenal,
    wants::{FieldView, WheelView},
    wheel::{Choice, FIELDS, Wheel},
};
use oc_contract::Action;

/// The key for the next weapon opens the wheel when it is held this long: a pad has no button left for it.
const LONG: f64 = 0.3;

#[derive(Resource)]
pub struct Hand {
    wheel: Option<Wheel>,
    /// Since when the key for the next weapon is down.
    since: Option<f64>,
    /// How fast the view turns while the aim is on somebody, from `aim::drag`.
    pub drag: f32,
}
impl Default for Hand {
    fn default() -> Self {
        Hand { wheel: None, since: None, drag: 1.0 }
    }
}

type Me<'w, 's> = Query<'w, 's, (&'static mut Combatant, &'static Body, Option<&'static Seated>, Has<Dead>, Has<HandsFull>), With<Player>>;

pub fn turn(
    clock: Res<Clock>,
    unarmed: Res<Unarmed>,
    away: Res<trip::Away>,
    mut keys: ResMut<Pressed>,
    mut hand: ResMut<Hand>,
    mut scope: ResMut<Scope>,
    mut shown: ResMut<WheelNow>,
    mut me: Me,
    mut out: Out,
) {
    let now = clock.seconds;
    let Ok((mut f, body, seated, dead, busy)) = me.single_mut() else { return };
    let able = keys.focus == Focus::Game && !dead && !busy && !unarmed.0 && !away.is_away() && !f.down(now);
    if !able {
        (hand.wheel, hand.since) = (None, None);
        scope.set_if_neq(Scope(None));
        shown.set_if_neq(WheelNow(None));
        return;
    }
    // A press begins anew: the wheel of a mouse sends one for every notch.
    hand.since = match hand.since {
        _ if !keys.is(Action::NextWeapon) => None,
        Some(since) if !keys.now(Action::NextWeapon) => Some(since),
        _ => Some(now),
    };
    let open = keys.is(Action::Wheel) || hand.since.is_some_and(|t| now - t >= LONG);

    if open {
        let mut wheel = hand.wheel.unwrap_or_else(|| Wheel::open(&f.arms));
        let step = i32::from(keys.now(Action::NextWeapon)) - i32::from(keys.now(Action::LastWeapon));
        wheel.turn(&f.arms, keys.look, step);
        hand.wheel = Some(wheel);
        keys.look = Vec2::ZERO;
        let ours =
            |a: &Action| matches!(a, Action::Fire | Action::Aim | Action::Melee | Action::Reload | Action::LastWeapon | Action::NextWeapon);
        // The key that holds the wheel open stays down, or it would close at once; a held one steps nothing.
        keys.down.retain(|a| !ours(a) || *a == Action::NextWeapon);
        keys.just.retain(|a| !ours(a));
        shown.set_if_neq(WheelNow(Some(view(&wheel, &f.arms))));
        scope.set_if_neq(Scope(None));
        return;
    }
    if let Some(wheel) = hand.wheel.take() {
        shown.set_if_neq(WheelNow(None));
        let held = f.arms.held().map(|c| c.weapon.id);
        let next = match wheel.choice(&f.arms) {
            Choice::Keep => held,
            Choice::Hands => None,
            // In a seat only what fits out of the window.
            Choice::Weapon(id) => find(id).filter(|w| seated.is_none() || w.one_handed()).map_or(held, |w| Some(w.id)),
        };
        if next != held {
            f.arms.draw(next, now);
            (f.raised, f.press_until, f.stowed) = (0.0, 0.0, None);
            out.sound("weapon_draw", body.at, 0.5);
        }
    }

    // The glass: only with the gun all the way up, and only while the key is held.
    let glass = f.arms.held().and_then(|c| arsenal::zoom(c.weapon.id));
    let through = glass.filter(|_| seated.is_none() && keys.is(Action::Aim) && f.raised > 0.9 && f.blind.is_none());
    scope.set_if_neq(Scope(through));
    let slow = through.map_or(1.0, arsenal::slow) * if keys.is(Action::Aim) { hand.drag } else { 1.0 };
    if slow < 1.0 && keys.look != Vec2::ZERO {
        keys.look *= slow;
    }
}

fn view(wheel: &Wheel, arms: &Arms) -> WheelView {
    let mut fields = [None; FIELDS];
    for (at, field) in fields.iter_mut().enumerate() {
        *field = wheel.shown(arms, at).map(|(c, of)| FieldView {
            id: c.weapon.id,
            name: c.weapon.name,
            loaded: c.rounds.loaded,
            spare: c.rounds.spare,
            thrown: c.weapon.thrown().is_some(),
            silenced: c.parts.silencer,
            of,
        });
    }
    WheelView { at: wheel.at, fields }
}
