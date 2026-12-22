//! The keeper with her list of offers, what the keys do at a horse and on one, and the whistle.

use super::*;
use crate::{
    breed::NAMES,
    course::{COURSE_ENTRY, RACE_ENTRY, at_start},
    mind::hiding,
    stable::{Deed, RENTED, Rent, racing, rows},
};
use moves::REACH;

pub(super) const KEEPER_NAME: &str = "Dot";
const TITLE: &str = "THE LOOSE REIN";
/// Whose prompt is shown where several have one: cars use 20 and go first, as they do for the key.
const RANK: u8 = 19;
/// A frightened horse is more urgent than what is near it.
const STEADY: u8 = 27;
/// What the keys do in the saddle, when nobody has anything better to say.
const RIDING: u8 = 9;
/// How near one stands to talk to her.
const TALKS: f32 = 2.4;
/// A horse that can hear the whistle comes by itself, others begin somewhere out of sight.
const HEARS: f32 = 110.0;
/// How long the first hint about the reins stays.
const HINT: f32 = 9.0;

/// Which horses the keeper cannot give away just now: somebody sits on them, or they are far off.
fn gone(stable: &Stable, mounts: &Mounts) -> Vec<bool> {
    let away = |slot: usize| {
        let there = stable.slots[slot].and_then(|e| mounts.get(e).ok());
        there.is_some_and(|m| m.2.seats[0].is_some() || crate::places::off_grounds(flat(m.1.horse.at)) > 20.0)
    };
    (0..HORSES).map(away).collect()
}

fn draw(stable: &Stable, page: Page, cash: i64, gone: &[bool], note: Option<&str>, menu: &mut Menu) {
    let all = rows(&stable.book, page, cash, gone);
    menu.owner = OWNER.into();
    menu.title = TITLE.into();
    menu.chosen = stable.chosen.min(all.len() - 1);
    menu.note = note.unwrap_or(all[menu.chosen].note).into();
    menu.rows = all.into_iter().map(|r| MenuRow { text: r.text, right: r.right, greyed: r.greyed }).collect();
}

fn close(stable: &mut Stable, menu: &mut Menu, pressed: &mut Pressed) {
    stable.page = None;
    if menu.owner == OWNER {
        *menu = Menu::default();
        pressed.focus = Focus::Game;
    }
    // The same press opens nothing else.
    pressed.just.clear();
}

pub(super) fn office(
    (clock, wallet, weather): (Res<Clock>, Option<Res<Wallet>>, Option<Res<Weather>>),
    mut stable: ResMut<Stable>,
    (mut menu, mut pressed, mut prompt): (ResMut<Menu>, ResMut<Pressed>, ResMut<Prompt>),
    me: Me,
    people: Query<(&Body, Has<Dead>), (With<Person>, Without<Player>, Without<Mount>)>,
    mut mounts: Mounts,
    mut commands: Commands,
    mut out: Out,
) {
    let stable = &mut *stable;
    let hero = me.single().ok();
    let cash = wallet.map_or(0, |w| w.cash);
    let talks = hero.is_some_and(|(_, body, seated, act)| {
        let there = stable.keeper.and_then(|k| people.get(k).ok());
        let near = there.is_some_and(|(k, dead)| !dead && k.at.distance(body.at) < TALKS);
        near && seated.is_none() && !matches!(act, Act::HandsUp | Act::Cuffed | Act::Limp) && stable.cower <= 0.0
    });
    let Some(page) = stable.page else {
        if !talks || pressed.focus != Focus::Game || !menu.owner.is_empty() {
            return;
        }
        prompt.offer(RANK, "E  TALK TO DOT ABOUT HORSES");
        if pressed.now(Action::Interact) {
            (stable.page, stable.chosen) = (Some(Page::Main), 0);
            let hello = match () {
                _ if night(clock.hour) => "They sleep standing. So do I.",
                _ if weather.is_some_and(|w| w.rain > WET) => "Nice weather for ducks. The horses have filed a complaint.",
                _ if stable.book.own.is_some() => "Back in one piece? Good. How is the horse?",
                _ => "Front end bites, back end kicks. The middle is what you pay for.",
            };
            let away = gone(stable, &mounts);
            draw(stable, Page::Main, cash, &away, Some(hello), &mut menu);
            out.click("menu-choose");
            pressed.focus = Focus::Menu;
            pressed.just.clear();
        }
        return;
    };
    if !talks || menu.owner != OWNER {
        close(stable, &mut menu, &mut pressed);
        return;
    }

    let away = gone(stable, &mounts);
    let all = rows(&stable.book, page, cash, &away);
    let step = pressed.now(Action::Down) as usize + (all.len() - 1) * pressed.now(Action::Up) as usize;
    if step > 0 {
        stable.chosen = (stable.chosen + step) % all.len();
        out.click("menu-move");
        draw(stable, page, cash, &away, None, &mut menu);
    }
    let mut deed = None;
    if pressed.now(Action::Back) {
        out.click("menu-back");
        deed = Some(if page == Page::Main { Deed::Close } else { Deed::Open(Page::Main) });
    } else if pressed.now(Action::Accept) {
        let row = &all[stable.chosen.min(all.len() - 1)];
        if row.greyed {
            out.click("menu-denied");
            draw(stable, page, cash, &away, Some("Hay is not paid for with looks."), &mut menu);
            return;
        }
        out.click("menu-choose");
        deed = Some(row.deed);
    }
    let Some(deed) = deed else { return };
    // Keep the money from being spent twice before the wallet knows.
    let mut show = |stable: &mut Stable, page: Page, cash: i64, note: Option<&str>| {
        if stable.page != Some(page) {
            (stable.page, stable.chosen) = (Some(page), 0);
        }
        draw(stable, page, cash, &away, note, &mut menu);
    };
    match deed {
        Deed::Open(page) => show(stable, page, cash, None),
        Deed::Tell(text) => show(stable, page, cash, Some(text)),
        Deed::Close => close(stable, &mut menu, &mut pressed),
        Deed::Rent(slot) => {
            let cost = RESIDENTS[slot].build.kind().rent;
            out.pay.write(Pay { amount: -cost, why: "HORSE FOR A DAY".into() });
            stable.book.rent = Some(Rent { slot, until: hours(&clock) + RENTED });
            whose(stable, slot, &mut mounts);
            bring(stable, slot, &mut mounts, &mut commands);
            show(stable, Page::Main, cash - cost, Some("On the way to the rail in the yard. Do not tie anything to it but the horse."));
        }
        Deed::GiveBack => {
            if let Some(rent) = stable.book.rent.take() {
                whose(stable, rent.slot, &mut mounts);
                if let Some(mut m) = stable.slots[rent.slot].and_then(|e| mounts.get_mut(e).ok()) {
                    let way = to_yard(rent.slot, m.1.horse.at);
                    if !at_home(m.1.horse.at) && crate::places::off_grounds(flat(m.1.horse.at)) <= 0.0 && in_yard(m.1.horse.at) {
                        let home: Vec<Vec2> = way.into_iter().rev().chain([flat(stall(rent.slot).0)]).collect();
                        m.1.mind.send(home, stall(rent.slot).1, true);
                    }
                }
            }
            show(stable, Page::Main, cash, Some("The horse says you were heavy, but polite."));
        }
        Deed::Buy(slot, cost) => {
            out.pay.write(Pay { amount: -cost, why: "A HORSE".into() });
            let old = stable.book.own.replace(crate::stable::Own { slot, name: None, out: None });
            stable.book.rent = stable.book.rent.filter(|r| r.slot != slot);
            for slot in old.map(|o| o.slot).into_iter().chain([slot]) {
                whose(stable, slot, &mut mounts);
            }
            bring(stable, slot, &mut mounts, &mut commands);
            out.big("YOU OWN A HORSE");
            out.click("menu-yes");
            show(stable, Page::Name, cash - cost, Some("Yours now. Give your horse a name, or keep the one on the door."));
        }
        Deed::Name(n) => {
            if let Some(own) = &mut stable.book.own {
                own.name = Some(n);
                let slot = own.slot;
                whose(stable, slot, &mut mounts);
            }
            out.tell(format!("{} IT IS", NAMES[n]), true);
            show(stable, Page::Main, cash, Some("I will have it painted on the door. In pencil."));
        }
        Deed::Bring(slot) => {
            let there = bring(stable, slot, &mut mounts, &mut commands);
            show(
                stable,
                Page::Main,
                cash,
                Some(if there { "At the rail in a minute." } else { "You are sitting on that one. Or somebody is." }),
            );
        }
    }
}

/// In front of the barn.
fn in_yard(at: Vec3) -> bool {
    (-763.0..-706.0).contains(&at.x) && (680.0..735.0).contains(&at.z)
}

/// Tells a horse whose it is now, and what it is called.
fn whose(stable: &Stable, slot: usize, mounts: &mut Mounts) {
    if let Some(mut m) = stable.slots[slot].and_then(|e| mounts.get_mut(e).ok()) {
        m.2.keeper = stable.keeper_of(slot);
        m.1.name = stable.book.name(slot);
    }
}

/// Has a horse led to the rail in the yard, from wherever it is. Not from under somebody.
fn bring(stable: &mut Stable, slot: usize, mounts: &mut Mounts, commands: &mut Commands) -> bool {
    let (post, yaw) = rail(stable.book.own.is_some_and(|o| o.slot == slot));
    let door = way_out(slot, true);
    let last = [post + Vec3::Z * 4.5, post].map(flat);
    if let Some(o) = &mut stable.book.own
        && o.slot == slot
    {
        o.out = None;
    }
    let Some(mut m) = stable.slots[slot].and_then(|e| mounts.get_mut(e).ok()) else {
        // Core knows it in the next frame; it begins in the aisle.
        let at = lift(door[1], 0.0);
        let e = stable.spawn(slot, (at, 0.0, Task::Waits), commands);
        let way: Vec<Vec2> = door[2..].iter().copied().chain(last).collect();
        commands.entity(e).entry::<Mount>().and_modify(move |mut m| m.mind.send(way, yaw, false));
        return true;
    };
    if m.2.seats[0].is_some() {
        return false;
    }
    let mut at = m.1.horse.at;
    if !at_home(at) && !in_yard(at) {
        // Fetched from where it was left.
        at = lift(door[1], 0.0);
        m.1.horse = Horse::new(m.1.looks.build, at, 0.0);
        m.4.at = at;
    }
    let way = if in_yard(at) { last.to_vec() } else { to_yard(slot, at).into_iter().chain(last).collect() };
    m.1.mind.send(way, yaw, false);
    true
}

/// The keys beside a horse and in the saddle.
pub(super) fn hands(
    (clock, weather, view, town, quiet): (Res<Clock>, Option<Res<Weather>>, Res<View>, Res<Town>, Res<Quiet>),
    (pressed, held, wallet): (Res<Pressed>, Option<Res<Held>>, Option<Res<Wallet>>),
    mut stable: ResMut<Stable>,
    mut prompt: ResMut<Prompt>,
    me: Me,
    mut mounts: Mounts,
    mut commands: Commands,
    mut get_in: MessageWriter<GetIn>,
    mut out: Out,
) {
    let stable = &mut *stable;
    let Ok((who, body, seated, act)) = me.single() else { return };
    let kept = matches!(act, Act::HandsUp | Act::Cuffed | Act::Limp);
    if kept || pressed.focus != Focus::Game {
        return;
    }
    if let Some(seated) = seated {
        stable.seated += clock.dt;
        let Ok((_, m, ..)) = mounts.get(seated.car) else { return };
        let h = &m.horse;
        if h.bolt > 0.0 || h.fright > 0.35 {
            prompt.offer(STEADY, format!("HOLD S  STEADY {}", m.name));
        } else if matches!(stable.event, Event::None)
            && let Some(event) = at_start(h)
        {
            let cash = wallet.map_or(0, |w| w.cash);
            let rain = weather.map_or(0.0, |w| w.rain);
            let (text, cost) = match &event {
                Event::Race(_) if m.slot.is_some_and(|s| s >= RIDERS) => {
                    (format!("{} IS IN THIS RACE ALREADY, WITH SOMEBODY ELSE", m.name), None)
                }
                Event::Race(_) if !racing(clock.hour, rain) => ("RACES ARE RIDDEN BY DAY, AND DRY".to_string(), None),
                Event::Race(_) => (format!("E  RACE · 3 RIVALS, 2 LAPS, ${RACE_ENTRY}"), Some(RACE_ENTRY)),
                Event::Course(_) => (format!("E  JUMP THE COURSE · 8 FENCES, ${COURSE_ENTRY}"), Some(COURSE_ENTRY)),
                Event::Trail(_) => ("E  RIDE THE TRAIL TO THE VIEW".to_string(), Some(0)),
                Event::None => return,
            };
            prompt.offer(RANK, text);
            if let Some(cost) = cost.filter(|_| pressed.now(Action::Interact)) {
                if cost > cash {
                    out.tell(format!("THAT IS ${cost}. YOU HAVE ${cash}."), true);
                    return;
                }
                if cost > 0 {
                    out.pay.write(Pay { amount: -cost, why: if cost == RACE_ENTRY { "RACE" } else { "JUMPING COURSE" }.into() });
                }
                games::begin(stable, event, &mut out);
            }
        } else if !matches!(stable.event, Event::None) && h.speed.abs() < 0.5 {
            prompt.offer(RIDING + 1, "E  GIVE UP · F  GET OFF");
            if pressed.now(Action::Interact) {
                stable.stop();
                out.tell("ENOUGH FOR TODAY", true);
            }
        } else if stable.seated < HINT {
            prompt.offer(RIDING, "HOLD W  FASTER · SPACE  JUMP · F  GET OFF");
        }
        return;
    }
    stable.seated = 0.0;

    let near = (mounts.iter())
        .filter(|m| (m.4.at.y - body.at.y).abs() < 1.5 && m.1.horse.speed.abs() < 4.0 && !matches!(m.1.horse.doing, Doing::Down(_)))
        .map(|m| (m.1.horse.gap(flat(body.at)), m.0))
        .filter(|(gap, _)| *gap < REACH)
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, car)) = near
        && let Ok((_, mut m, vehicle, ..)) = mounts.get_mut(car)
    {
        let name = m.name;
        let rider = vehicle.seats[0].is_some();
        let verb = match vehicle.keeper {
            _ if rider => "TAKE",
            Keeper::Civilian | Keeper::Police => "STEAL",
            _ => "RIDE",
        };
        let text = if rider { format!("F  {verb} {name}") } else { format!("F  {verb} {name} · E  PAT") };
        prompt.offer(RANK, text.as_str());
        let shown = prompt.text == text;
        if pressed.now(Action::EnterCar) {
            get_in.write(GetIn { who, car, seat: 0, force: true });
        } else if shown && pressed.now(Action::Interact) && !rider {
            m.horse.fright = 0.0;
            m.horse.bolt = 0.0;
            out.sound("snort", Some(m.horse.at + Vec3::Y * 1.6), 0.6, pitch(m.looks.build));
            let words = ["LEANS ON YOU", "CHECKS YOUR POCKETS", "APPROVES", "SIGHS", "BLOWS IN YOUR EAR"];
            let word = words[(clock.seconds * 3.0) as usize % words.len()];
            out.tell(format!("{name} {word}"), true);
        }
    }

    // ---- the whistle
    let bare = held.is_none_or(|h| h.weapon.is_empty());
    let whistles = pressed.is(Action::Crouch) && pressed.now(Action::Reload) && bare && !quiet.0;
    let Some(slot) = stable.book.rent.map(|r| r.slot).or(stable.book.own.map(|o| o.slot)).filter(|_| whistles) else { return };
    if clock.seconds < stable.whistled + 2.0 {
        return;
    }
    stable.whistled = clock.seconds;
    out.sound("whistle", Some(body.at + Vec3::Y * 1.6), 1.0, 1.1);
    let back = flat(view.forward).normalize_or(ahead(body.yaw));
    let hidden = || hiding(&town.solids, body.at, back, clock.seconds.to_bits());
    let name = stable.book.name(slot);
    let Some((_, mut m, vehicle, ..)) = stable.slots[slot].and_then(|e| mounts.get_mut(e).ok()) else {
        match hidden() {
            Some((at, yaw)) => _ = stable.spawn(slot, (at, yaw, Task::Comes), &mut commands),
            None => out.tell(format!("{name} CANNOT GET TO YOU HERE"), true),
        }
        return;
    };
    let at = m.horse.at;
    if vehicle.seats[0].is_some() || matches!(m.horse.doing, Doing::Down(_)) {
        out.tell(format!("{name} IS BUSY"), true);
    } else if at.distance(body.at) < HEARS && at_home(at) {
        if !at_home(body.at) {
            let way = to_yard(slot, at);
            m.mind.send(way, 0.0, false);
            m.called = true;
        }
    } else if at.distance(body.at) < HEARS {
        m.mind.set(Task::Comes);
    } else if let Some((at, yaw)) = hidden() {
        m.horse = Horse::new(m.looks.build, at, yaw);
        m.mind.set(Task::Comes);
    } else {
        out.tell(format!("{name} CANNOT GET TO YOU HERE"), true);
    }
}
