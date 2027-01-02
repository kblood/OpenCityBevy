//! The phone in the player's hand: keys in, the [`Menu`] out, and what was chosen done.

use super::{
    Desk, PHONE, again,
    stage::{Hero, Stage},
    story, town, valet, work,
};
use crate::{
    phone::{App, Facts, Key, Order, Phone},
    wants::{AppOpened, Calling},
};
use bevy::prelude::*;
use oc_contract::*;

/// The phone listens for new work this often.
const LISTEN: f32 = 0.5;

pub fn think(desk: &mut Desk, st: &mut Stage, hero: &Hero) {
    if desk.heard.setback.is_some() {
        close(&mut desk.phone, st);
        desk.sent = None;
    }
    let hurt = hero.health < desk.health - 0.5;
    desk.health = hero.health;
    // Somebody else opened a menu, or this is no time for a phone.
    if desk.phone.open && (st.menu.owner != PHONE || hurt || hero.dead || st.held.aiming) {
        close(&mut desk.phone, st);
    }

    desk.since_ring += st.dt();
    if desk.since_ring >= LISTEN && !hero.dead && !desk.quiet {
        let since = std::mem::take(&mut desk.since_ring);
        let mut phone = std::mem::take(&mut desk.phone);
        if phone.ring(&facts(desk, st, hero, false), since) {
            st.play("phone");
        }
        if let Some(who) = phone.missed.take() {
            st.tell(format!("Missed call from {who}. Ring back from the phone, under Messages."), false);
        }
        desk.phone = phone;
    }
    desk.rings = desk.phone.call.is_some() && !engaged(desk, st);
    // Every few seconds, for whoever missed the first ring. The hint comes when everybody else has offered theirs, see `hint`.
    if desk.rings && (st.now() / 4.0).floor() != ((st.now() - f64::from(st.dt())) / 4.0).floor() {
        st.play("phone");
    }

    if !desk.phone.open {
        let back = st.back.read().last().map(|b| b.id.clone());
        if (back.is_some() || st.pressed(Action::Phone)) && st.menu.owner.is_empty() && !hero.dead && !st.held.aiming {
            desk.stops = town::stops(desk, hero);
            let mut phone = std::mem::take(&mut desk.phone);
            let facts = facts(desk, st, hero, true);
            for (who, text) in phone.take_out(&facts) {
                st.speak(&who, &text);
            }
            if let Some(app) = facts.apps.iter().find(|a| Some(&a.id) == back.as_ref()) {
                phone.point(&app.name);
            }
            st.pressed.focus = Focus::Menu;
            // The press that opened it chooses nothing.
            st.pressed.just.clear();
            st.play("click");
            draw(&mut phone, &facts, &mut st.menu);
            desk.phone = phone;
        }
        return;
    }
    if st.pressed.focus != Focus::Menu {
        return;
    }
    if st.pressed.now(Action::Phone) {
        close(&mut desk.phone, st);
        st.pressed.just.clear();
        return;
    }
    let keys = [
        (Action::Up, Key::Up),
        (Action::Down, Key::Down),
        (Action::Left, Key::Left),
        (Action::Right, Key::Right),
        (Action::Accept, Key::Accept),
        (Action::Back, Key::Back),
    ];
    let key = keys.into_iter().find(|(action, _)| st.pressed.now(*action)).map(|(_, key)| key);
    let mut phone = std::mem::take(&mut desk.phone);
    let facts = facts(desk, st, hero, true);
    phone.point_row(st.menu.chosen, &facts);
    let order = key.and_then(|key| phone.key(key, &facts));
    for (who, text) in std::mem::take(&mut phone.said) {
        st.speak(&who, &text);
    }
    if key.is_some() {
        st.play("click");
        st.pressed.just.clear();
    }
    let open = phone.open;
    draw(&mut phone, &facts, &mut st.menu);
    drop(facts);
    desk.phone = phone;
    if let Some(order) = order {
        close(&mut desk.phone, st);
        carry_out(desk, st, hero, order);
    } else if !open {
        close(&mut desk.phone, st);
    }
}

/// By now everybody has offered what they have to offer in this frame, and a call covers nothing of it.
pub fn hint(mut desk: ResMut<Desk>, mut prompt: ResMut<Prompt>, mut calling: ResMut<Calling>, clock: Res<Clock>) {
    calling.set_if_neq(Calling(desk.phone.call.as_ref().filter(|_| desk.rings && !desk.phone.open).map(|c| c.from.clone())));
    if !prompt.text.is_empty() {
        desk.hinted_at = clock.seconds;
    } else if desk.rings
        && let Some(call) = &desk.phone.call
    {
        prompt.offer(0, format!("{} calls · T  PHONE", call.from));
    }
}

/// The player cannot well answer, for a reason that the phone's pages do not know.
fn engaged(desk: &Desk, st: &Stage) -> bool {
    let film = st.filming.as_ref().is_some_and(|f| f.on);
    // The phone itself has the keys while it is out.
    let keys = st.pressed.focus != Focus::Game && st.menu.owner != PHONE;
    film || keys || desk.other_goal || st.occupied.dives || st.occupied.works
}

pub fn close(phone: &mut Phone, st: &mut Stage) {
    phone.put_away();
    if st.menu.owner == PHONE {
        *st.menu = Menu::default();
        if st.pressed.focus == Focus::Menu {
            st.pressed.focus = Focus::Game;
        }
    }
}

fn draw(phone: &mut Phone, facts: &Facts, menu: &mut Menu) {
    let screen = phone.screen(facts);
    let rows = screen.rows.into_iter().map(|(text, right, greyed)| MenuRow { text, right, greyed }).collect();
    *menu = Menu { owner: PHONE.into(), title: screen.title, rows, chosen: screen.chosen, note: screen.note, beside: false };
}

/// What the pages show. `all` adds what only an open phone needs.
fn facts<'a>(desk: &'a Desk, st: &Stage, hero: &Hero, all: bool) -> Facts<'a> {
    let mut facts = Facts {
        missions: Some(&desk.missions),
        done: desk.done.clone(),
        shut: desk.shut.clone(),
        tracked: desk.tracked.clone(),
        running: story::running(desk),
        work: desk.work.as_ref().map(|w| w.name().into()),
        wanted: st.wanted.stars > 0,
        driving: hero.drives,
        cash: st.wallet.funds(),
        cab_called: desk.cab.is_some(),
        engaged: engaged(desk, st),
        hinted: st.now() - desk.hinted_at < f64::from(LISTEN),
        replay: desk.replay.as_ref().and_then(|r| desk.missions.get(&r.id)).map(|m| m.name.clone()),
        ..default()
    };
    if all {
        let place = |p: Vec2| desk.map.district(p).to_string();
        facts.where_ = desk.missions.values().filter_map(|m| Some((m.id.clone(), place(m.start.at(&desk.map)?)))).collect();
        facts.races = desk.jobs.races.iter().map(|r| (r.name.clone(), r.fee, r.prize)).collect();
        facts.services = desk.jobs.depots.iter().map(|d| (d.service, d.name.clone())).collect();
        facts.cab = desk.stops.clone();
        // A goal that only shows the way to a job of ours is left at any time.
        let works = st.occupied.dives || st.occupied.works || desk.other_goal && desk.tracked.is_none() && desk.sent.is_none();
        facts.tied = match () {
            () if hero.car.is_some() => Some("Get out first.".into()),
            () if works => Some("Finish what you are doing first.".into()),
            () => None,
        };
        facts.cars = valet::rides(desk, st, hero);
        facts.no_cars = valet::refusal(desk, st, hero);
        let app = |a: &crate::wants::PhoneApp| App {
            id: a.id.clone(),
            name: a.name.clone(),
            right: a.right.clone(),
            note: a.note.clone(),
            why: a.why.clone(),
        };
        facts.apps = st.apps.0.iter().map(app).collect();
    }
    facts
}

fn carry_out(desk: &mut Desk, st: &mut Stage, hero: &Hero, order: Order) {
    match order {
        Order::Take(id) => {
            if let Some(m) = desk.missions.get(&id) {
                let to = m.start.at(&desk.map).unwrap_or_default();
                st.speak(m.first_name(), &format!("It starts in {}. The way is on your map.", desk.map.district(to)));
                desk.sent = None;
                desk.tracked = Some(id);
            }
        }
        Order::CallOff => desk.tracked = None,
        Order::Retry => story::try_again(desk, st, hero),
        Order::Abandon => story::abandon(desk, st),
        Order::Cab(n) => town::call(desk, st, hero, n),
        Order::SendCabAway => town::send_away(desk, st),
        Order::App(id) => _ = st.opened.write(AppOpened { id }),
        Order::PlayAgain(id) => again::start(desk, st, hero, id),
        Order::Bring(car) => valet::call(desk, st, hero, car),
        Order::Save => {
            st.save.write(SaveRequest { load: false });
        }
        Order::StopWork | Order::TaxiShift | Order::Service(_) | Order::Race(_) => {
            desk.tracked = None;
            work::order(desk, st, hero, &order);
        }
    }
}
