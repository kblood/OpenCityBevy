//! The player's hand on the mouse or the stick, before anybody else hears of it: the weapon wheel takes the look while it is open,
//! and the glass on a gun and the help for a pad slow it down.

use super::*;
use crate::{
    arsenal,
    sight::Breath,
    wants::{BreathView, Breathing, FieldView, WheelView},
    weapons::Weapon,
    wheel::{Choice, FIELDS, Wheel, by_key},
};
use oc_contract::{
    Action, Chose, Entry, RingOffers,
    ring::{GROUP_GUNS, GROUP_LARGE, GROUP_MELEE, GROUP_THROW},
};

/// The key for the next weapon opens the wheel when it is held this long: a pad has no button left for it.
const LONG: f64 = 0.3;

#[derive(Resource)]
pub struct Hand {
    wheel: Option<Wheel>,
    /// Since when the key for the next weapon is down.
    since: Option<f64>,
    /// How fast the view turns while the aim is on somebody, from `aim::drag`.
    pub drag: f32,
    breath: Breath,
}
impl Default for Hand {
    fn default() -> Self {
        Hand { wheel: None, since: None, drag: 1.0, breath: Breath::default() }
    }
}

type Me<'w, 's> = Query<'w, 's, (&'static mut Combatant, &'static Body, Option<&'static Seated>, Has<Dead>, Has<HandsFull>), With<Player>>;

pub fn turn(
    clock: Res<Clock>,
    unarmed: Res<Unarmed>,
    away: Res<trip::Away>,
    mut keys: ResMut<Pressed>,
    mut hand: ResMut<Hand>,
    (mut scope, mut breathing): (ResMut<Scope>, ResMut<Breathing>),
    mut shown: ResMut<WheelNow>,
    mut me: Me,
    mut out: Out,
    mut notice: MessageWriter<Notice>,
) {
    let now = clock.seconds;
    let Ok((mut f, body, seated, dead, busy)) = me.single_mut() else { return };
    let able = keys.focus == Focus::Game && !dead && !busy && !unarmed.0 && !away.is_away() && !f.down(now);
    if !able {
        (hand.wheel, hand.since) = (None, None);
        hand.breath.rest(clock.dt);
        scope.set_if_neq(Scope(None));
        breathing.set_if_neq(Breathing(None));
        shown.set_if_neq(WheelNow(None));
        return;
    }
    if keys.now(Action::Headlights) && seated.is_none() && f.arms.held().is_some_and(|c| c.parts.lamp) {
        f.lamp_off = !f.lamp_off;
        out.sound("click", body.at, 0.5);
    }
    // A press begins anew: the wheel of a mouse sends one for every notch.
    hand.since = match hand.since {
        _ if !keys.is(Action::NextWeapon) => None,
        Some(since) if !keys.now(Action::NextWeapon) => Some(since),
        _ => Some(now),
    };
    // With the one ring (F6) on, the old wheel never opens: the ring takes Tab and the hold, and the number keys stay as they were.
    let open = !oc_contract::ring::trial() && (keys.is(Action::Wheel) || hand.since.is_some_and(|t| now - t >= LONG));

    let number = keys.just.iter().find_map(|a| if let Action::Weapon(key) = a { Some(*key) } else { None });

    if open {
        let mut wheel = hand.wheel.unwrap_or_else(|| Wheel::open(&f.arms));
        if let Some(key) = number {
            wheel.press(&f.arms, key);
        }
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
        hand.breath.rest(clock.dt);
        scope.set_if_neq(Scope(None));
        breathing.set_if_neq(Breathing(None));
        return;
    }
    // In a seat only what fits out of the window.
    let fits = |w: &Weapon| seated.is_none() || w.one_handed();
    let choice = match (hand.wheel.take(), number) {
        (Some(wheel), _) => {
            shown.set_if_neq(WheelNow(None));
            Some(wheel.choice(&f.arms))
        }
        (None, Some(key)) => {
            let choice = by_key(&f.arms, key, fits);
            if choice == Choice::Keep {
                let there = by_key(&f.arms, key, |_| true) != Choice::Keep;
                let text = if there { "Not out of the window" } else { "You carry none of those" };
                notice.write(Notice { text: text.into(), big: false, answer: true });
            }
            Some(choice)
        }
        (None, None) => None,
    };
    if let Some(choice) = choice {
        let held = f.arms.held().map(|c| c.weapon.id);
        let next = match choice {
            Choice::Keep => held,
            Choice::Hands => None,
            Choice::Weapon(id) => find(id).filter(|w| fits(w)).map_or(held, |w| Some(w.id)),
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
    if through.is_some() {
        // The hand is never quite still. The key to run is free meanwhile: nobody runs while they aim.
        let turn = hand.breath.step(keys.is(Action::Run), keys.step != Vec2::ZERO, clock.dt);
        out.turn.write(TurnView { yaw: turn.x, pitch: turn.y });
        // In steps, so that the HUD draws it anew only now and then.
        let left = (hand.breath.left * 40.0).ceil() / 40.0;
        breathing.set_if_neq(Breathing(Some(BreathView { left, held: hand.breath.held })));
    } else {
        hand.breath.rest(clock.dt);
        breathing.set_if_neq(Breathing(None));
    }
}

/// The group of the ring a weapon's field is in (F6): guns, large guns, melee, throwables.
fn group_of(field: usize) -> &'static str {
    match field {
        1 => GROUP_MELEE,
        7 => GROUP_THROW,
        4..=6 => GROUP_LARGE,
        _ => GROUP_GUNS,
    }
}

/// The weapons the player carries, as leaves of the one ring (F6), and the hands on the top ring. A weapon in a car's window is
/// greyed when it is not one-handed. The one in the hand is lit.
pub fn offer_weapons(me: Query<(&Combatant, Option<&Seated>), With<Player>>, mut offers: ResMut<RingOffers>) {
    let Ok((f, seated)) = me.single() else { return };
    let held = f.arms.held().map(|c| c.weapon.id);
    offers.offer(Entry::top("weapon:hands", "Hands").lit(held.is_none()));
    for field in 1..FIELDS {
        for c in Wheel::lie(&f.arms, field) {
            let w = c.weapon;
            let mut e = Entry::within(group_of(field), format!("weapon:{}", w.id), w.name)
                .state(format!("{} / {}", c.rounds.loaded, c.rounds.spare))
                .lit(held == Some(w.id));
            if seated.is_some() && !w.one_handed() {
                e = e.disabled();
            }
            offers.offer(e);
        }
    }
}

/// Draws the weapon that the ring chose (F6), as the wheel drew it: the hands, or a weapon that fits here.
pub fn take_weapon(mut chose: MessageReader<Chose>, clock: Res<Clock>, mut me: Me, mut out: Out) {
    let now = clock.seconds;
    let Ok((mut f, body, seated, dead, busy)) = me.single_mut() else {
        chose.read().for_each(drop);
        return;
    };
    for c in chose.read() {
        let Some(id) = c.key.strip_prefix("weapon:") else { continue };
        if dead || busy {
            continue;
        }
        let held = f.arms.held().map(|c| c.weapon.id);
        let fits = |w: &Weapon| seated.is_none() || w.one_handed();
        let next = match id {
            "hands" => None,
            _ => find(id).filter(|w| fits(w)).map_or(held, |w| Some(w.id)),
        };
        if next != held {
            f.arms.draw(next, now);
            (f.raised, f.press_until, f.stowed) = (0.0, 0.0, None);
            out.sound("weapon_draw", body.at, 0.5);
        }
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

#[cfg(test)]
mod ring_tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn the_fields_go_to_their_groups_and_the_weapons_are_offered_there() {
        assert_eq!(group_of(1), GROUP_MELEE);
        assert_eq!(group_of(2), GROUP_GUNS);
        assert_eq!(group_of(3), GROUP_GUNS);
        assert_eq!(group_of(5), GROUP_LARGE);
        assert_eq!(group_of(6), GROUP_LARGE);
        assert_eq!(group_of(7), GROUP_THROW);

        let mut app = App::new();
        app.init_resource::<RingOffers>();
        let mut f = Combatant::default();
        f.arms.give(find("pistol").expect("a pistol"), 12);
        f.arms.give(find("rifle").expect("a rifle"), 30);
        app.world_mut().spawn((Player, f));
        app.world_mut().run_system_once(offer_weapons).expect("runs");
        let offers = app.world().resource::<RingOffers>().clone();
        let pistol = offers.find("weapon:pistol").expect("the pistol is on the ring");
        assert_eq!(pistol.place, GROUP_GUNS);
        assert!(pistol.enabled && pistol.state.contains(" / "), "state: {:?}", pistol.state);
        assert_eq!(offers.find("weapon:rifle").expect("the rifle").place, GROUP_LARGE);
        assert!(offers.find("weapon:hands").expect("the hands").lit, "nothing in the hand: the hands are lit");
    }
}
