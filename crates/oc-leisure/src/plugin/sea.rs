//! Pots and the trawler's net in the city: setting, towing and hauling, and what of it is seen on the water.

use super::{
    games::{Now, at, before, grip, stretch, thread},
    *,
};
use crate::{
    fish::Catch,
    sea::{APART, Caught, HOLD, Net, POTS, Pot, REACH, TOW, TRAWLER, TRAWLS, hours},
    turn_to,
    wants::Grip,
    yaw_of,
};

/// Buoys and nets further off are not drawn.
const FAR: f32 = 220.0;
/// Seconds to let a pot down, and to bring one up.
const WORK: f32 = 3.4;
/// Floats along the net's edge, and how wide it opens, in metres.
const CORKS: usize = 7;
const WIDE: f32 = 9.0;

/// Somebody lets a pot down or brings one up. What comes of it is in the book from the start: whoever leaves loses only the sight.
pub(crate) struct Work {
    pot: Vec2,
    level: f32,
    sets: bool,
    time: f32,
    /// What was in it.
    up: Vec<Catch>,
    /// They fished here, and go on with it.
    then: Option<Spot>,
}

/// The net of a boat, and where its middle swims.
pub(crate) struct Towed {
    pub net: Net,
    boat: Entity,
    trail: Vec2,
}

fn now_of(clock: &Clock) -> f64 {
    hours(clock.day, clock.hour)
}

impl Leisure {
    /// The nearest pot of theirs from here.
    pub(super) fn pot_near(&self, p: Vec2) -> Option<usize> {
        let far = |i: &usize| self.book.set[*i].at.distance(p);
        (0..self.book.set.len()).filter(|i| far(i) < REACH).min_by(|a, b| far(a).total_cmp(&far(b)))
    }
    pub(super) fn pot_hint(&self, i: usize, clock: &Clock) -> String {
        match self.book.set[i].holds(now_of(clock)) {
            0 => "TAKE UP THE EMPTY POT".into(),
            n => format!("HAUL THE POT · {n} in it"),
        }
    }

    /// Takes a pot out of the water: its place in it, and the work to be seen.
    pub(super) fn haul(&mut self, i: usize, town: &Town, clock: &Clock, out: &mut Out) -> Work {
        let pot = self.book.set.remove(i);
        self.book.pots += 1;
        let up = pot.haul(now_of(clock), &mut self.chance);
        let level = places::water(&town.solids, pot.at).unwrap_or(places::SEA);
        let mut kept = 0;
        for c in &up {
            if self.book.heaviest.contains_key(c.species().name) {
                self.book.landed(*c);
            } else {
                noted(&mut self.book, c, out);
            }
            kept += self.book.keep(*c) as usize;
        }
        if kept < up.len() {
            out.note("Your box is full. The others crawl back into the sea.");
        }
        Work { pot: pot.at, level, sets: false, time: 0.0, up, then: None }
    }

    /// Sets a pot before them, if there is open sea and no other pot.
    pub(super) fn sink(&mut self, feet: Vec3, aim: f32, town: &Town, clock: &Clock, bay: bool, then: Option<Spot>) -> Option<Work> {
        // As far out as they can throw it, where it is seen past the edge they stand on.
        let spots = (6..=16).rev().map(|i| flat(feet) + ahead(aim) * i as f32 * 0.5);
        let (pot, level) = spots
            .filter(|p| !places::in_lake(*p) && self.book.set.iter().all(|other| other.at.distance(*p) > APART))
            .find_map(|p| Some((p, places::water(&town.solids, p)?)))?;
        self.book.pots = self.book.pots.checked_sub(1)?;
        self.book.set.push(Pot { at: pot, since: now_of(clock), bay });
        Some(Work { pot, level, sets: true, time: 0.0, up: Vec::new(), then })
    }
}

/// Writes a catch into the book, and says when it is a new one or a heavier one. True for either.
pub(super) fn noted(book: &mut Book, catch: &Catch, out: &mut Out) -> bool {
    let name = catch.species().name;
    let new = !book.heaviest.contains_key(name);
    let record = book.landed(*catch);
    if new {
        out.note(format!("New in your catch book: {name} · {} of {}", book.kinds(), SPECIES.len()));
        if book.kinds() == SPECIES.len() {
            out.pay(stall::WHOLE_BOOK, "The whole catch book");
        }
    } else if record {
        out.note(format!("Your heaviest: {name}, {:.1} kg", catch.kg));
    }
    record
}

/// A frame of that work. False when it is done.
pub(super) fn work(l: &mut Leisure, s: &mut Session, now: &Now, show: &mut Playing, out: &mut Out) -> bool {
    let Game::Pot(w) = &mut s.game else { return false };
    let first = w.time == 0.0;
    let was = w.time;
    w.time += now.dt;
    let passed = |t: f32| was < t && w.time >= t;
    let place = now.body.at;
    let toward = yaw_of(w.pot - flat(place));
    if let Some(spot) = &mut s.spot {
        spot.1 = toward;
    }
    let mut yaw = now.body.yaw;
    let mut lift = 0.0;
    if s.boat.is_some() {
        lift = now.lift();
        let faces = s.faces.get_or_insert(yaw);
        *faces += turn_to(*faces, toward) * (14.0 * now.dt).min(1.0);
        yaw = *faces;
    }
    if first && !w.sets {
        out.play("reel", place, 0.5, 0.7);
    }

    // 1 in the hands, 0 at the water beside them.
    let k = (w.time / WORK).min(1.0);
    let height = if w.sets { 1.0 - ((k - 0.2) / 0.4).clamp(0.0, 1.0) } else { ((k - 0.25) / 0.5).clamp(0.0, 1.0) };
    // In the end it is held to the side, where one sees what is in it.
    let aside = if w.sets { 0.0 } else { ((w.time - WORK * 0.8) / 0.7).clamp(0.0, 1.0) * -0.55 };
    let held = before(place, yaw, Vec3::new(aside, 0.8 + lift, 0.75 + 0.3 * aside));
    // Over the edge first, then down.
    let beside = if s.boat.is_some() { 1.7 } else { 1.5 };
    let foot = over(flat(place) + ahead(yaw) * beside, w.level - 0.6);
    let edge = Vec3::new(foot.x, held.y, foot.z);
    let pot = if height > 0.8 { edge.lerp(held, (height - 0.8) * 5.0) } else { foot.lerp(edge, height / 0.8) };
    if passed(WORK * if w.sets { 0.5 } else { 0.3 }) {
        splash(over(flat(foot), w.level), 0.6, out);
        out.play("splash", foot, 0.4, 1.1);
    }

    // Hand over hand on the rope; with the pot at the hands both hold that.
    let near = height > 0.9;
    let pull = (w.time * 5.0).sin() * 0.14;
    show.hands = Some(if near {
        Grip { at: [0.24f32, -0.24].map(|x| Vec3::new(x + aside, 1.0 + lift, 0.62 + 0.3 * aside)), yaw, fists: true, bent: false }
    } else {
        let (from, to) = (Vec3::new(0.0, 1.0 + lift, 0.5), Vec3::new(0.0, 1.3 + lift, 0.42));
        grip(yaw, from, to, [0.1 + pull, 0.1 - pull], false)
    });
    let hand = before(place, yaw, Vec3::new(0.0, 1.05 + lift, 0.5));
    // While it sinks its buoy goes out to its place; to haul it that came in first.
    let slid = if w.sets { ((k - 0.55) / 0.3).clamp(0.0, 1.0) } else { 1.0 - (k / 0.25).min(1.0) };
    let buoy = over(flat(foot).lerp(w.pot, slid), w.level);
    let turned = Quat::from_rotation_y(yaw);
    if w.sets && height <= 0.0 {
        thread(l, buoy, hand.lerp(buoy, ((k - 0.85) / 0.15).clamp(0.0, 1.0)), now.view.eye);
    } else if !w.sets && height <= 0.0 {
        thread(l, hand, buoy, now.view.eye);
    } else {
        l.show(Prop::Pot, at(pot).with_rotation(turned));
        if !near {
            thread(l, hand, pot + Vec3::Y * 0.4, now.view.eye);
        }
        for (i, c) in w.up.iter().enumerate().take(3) {
            let inside = pot + turned * Vec3::new(0.0, 0.08 + 0.1 * i as f32, 0.0);
            let round = turned * Quat::from_rotation_y(1.2 + 1.9 * i as f32);
            l.show(Prop::Fish(c.kind as u8), Transform { translation: inside, rotation: round, scale: Vec3::splat(c.length()) });
        }
    }
    if slid > 0.0 {
        l.show(Prop::Buoy, at(buoy));
    }

    show.title = if w.sets { "Setting a pot" } else { "Hauling a pot" }.into();
    show.text = match (w.sets, k > 0.7) {
        (true, _) => "Down it goes. Come back in a few hours.".into(),
        (false, false) => "Hand over hand.".into(),
        (false, true) if w.up.is_empty() => "Nothing in it yet.".into(),
        (false, true) => w.up.iter().map(|c| format!("{}, {:.1} kg", c.species().name, c.kg)).collect::<Vec<_>>().join(" · "),
    };
    // Time to look at what came up.
    let end = if w.sets { WORK } else { WORK + 2.5 };
    if w.time < end {
        return true;
    }
    if let Some(spot) = w.then {
        s.game = Game::Fish(Fishing::new(spot, l.book.tackle()));
        s.word.say(format!("The pot lies there. Pots left: {}", l.book.pots));
        return true;
    }
    false
}

fn splash(place: Vec3, size: f32, out: &mut Out) {
    out.effect.write(Effect { kind: Fx::Splash, at: place, way: Vec3::Y, size });
}

/// The net behind the trawler, while somebody is at its wheel.
pub(super) fn tow(
    mut l: ResMut<Leisure>,
    (pressed, mut prompt, menu): (Res<Pressed>, ResMut<Prompt>, Res<Menu>),
    (town, clock, wanted): (Res<Town>, Res<Clock>, Res<Wanted>),
    player: Query<Hero, With<Player>>,
    boats: Boats,
    mut out: Out,
) {
    let l = &mut *l;
    let wheel = player.single().ok().and_then(|(_, _, _, seated, dead)| seated.filter(|s| s.seat == 0 && !dead)).map(|s| s.car);
    if l.towed.is_none() && wheel.is_none() {
        return;
    }
    let ours = l.session.is_none() && l.desk.is_none() && pressed.focus == Focus::Game && menu.owner.is_empty();
    let pulls = l.shown && pressed.now(Action::Reload);
    let Some(t) = &mut l.towed else {
        let Some((boat, (body, _, vehicle))) = wheel.and_then(|b| Some((b, boats.get(b).ok()?))) else { return };
        let speed = flat(body.velocity).length();
        let trail = astern(body, TOW);
        let free = !places::in_lake(trail) && places::water(&town.solids, trail).is_some();
        let trawls = vehicle.model == TRAWLER && (TRAWLS.0..=TRAWLS.1 + 1.0).contains(&speed) && free;
        if !ours || !trawls || wanted.stars > 0 || l.book.hold.len() >= HOLD {
            return;
        }
        l.ask(&mut prompt, BOAT_RANK, "{reload}  LET OUT THE NET");
        if pulls {
            out.play("splash", over(trail, places::SEA), 0.6, 0.8);
            l.towed = Some(Towed { net: Net::default(), boat, trail });
        }
        return;
    };
    let Ok((body, ..)) = boats.get(t.boat) else {
        l.towed = None;
        return;
    };
    let speed = flat(body.velocity).length();
    // It follows the stern as a trailer does.
    let stern = astern(body, 0.0);
    t.trail = stern + (t.trail - stern).normalize_or(-ahead(body.yaw)) * (TOW * t.net.out).max(0.5);
    let steered = wheel == Some(t.boat);
    // Over dry land, or with nobody at the wheel, it comes in by itself.
    if !steered || t.net.is_out() && places::water(&town.solids, t.trail).is_none() {
        t.net.hauls = true;
    }
    let room = HOLD - l.book.hold.len().min(HOLD);
    let news = t.net.step(speed, room, clock.hour, clock.dt, &mut l.chance);
    let n = t.net.fish.len();
    let hint = match (&news, t.net.hauls) {
        (_, true) => String::new(),
        _ if !t.net.is_out() => "THE NET GOES OUT".into(),
        _ if n >= room => format!("{{reload}}  HAUL THE NET · {n} fish, no more room"),
        _ if speed > TRAWLS.1 => format!("{{reload}}  HAUL THE NET · {n} fish · TOO FAST"),
        _ if speed < TRAWLS.0 => format!("{{reload}}  HAUL THE NET · {n} fish · TOO SLOW"),
        _ => format!("{{reload}}  HAUL THE NET · {n} fish"),
    };
    match news {
        Some(Caught::One) => out.play("plop", over(t.trail, places::SEA), 0.8, 0.8),
        Some(Caught::Full) => out.tell("menu-yes", 0.5, 1.0),
        Some(Caught::In) => {
            let fish = std::mem::take(&mut t.net.fish);
            l.towed = None;
            let kg: f32 = fish.iter().map(|c| c.kg).sum();
            out.note(match fish.len() {
                0 => "The net is on deck, and empty".into(),
                n => format!("The net is on deck: {n} fish, {kg:.0} kg. The fish buyer takes them"),
            });
            l.book.hold.extend(fish);
            return;
        }
        None => {}
    }
    if pulls && t.net.is_out() {
        t.net.hauls = true;
        out.play("reel", over(stern, body.at.y + 1.0), 0.8, 0.6);
    } else if ours && steered && !hint.is_empty() {
        l.ask(&mut prompt, BOAT_RANK, hint);
    }
}

/// So far behind the middle of the stern.
fn astern(body: &Body, far: f32) -> Vec2 {
    flat(body.at) - ahead(body.yaw) * (body.half.z + far)
}

/// Buoys and net on the water. The scene of this frame has been begun by the games.
pub(super) fn show(mut l: ResMut<Leisure>, view: Res<View>, clock: Res<Clock>, boats: Boats) {
    if l.book.set.is_empty() && l.towed.is_none() {
        return;
    }
    let l = &mut *l;
    let eye = flat(view.eye);
    let bob = |n: f32| 0.05 * (clock.seconds as f32 * 1.7 + n * 1.9).sin();
    // The one in the hands is shown by the work itself.
    let busy = l.session.as_ref().and_then(|s| if let Game::Pot(w) = &s.game { Some(w.pot) } else { None });
    for i in 0..l.book.set.len() {
        let pot = l.book.set[i].at;
        if pot.distance(eye) < FAR && busy != Some(pot) {
            let lean = Quat::from_rotation_x(bob(i as f32) * 2.0);
            l.show(Prop::Buoy, at(over(pot, places::SEA + bob(i as f32))).with_rotation(lean));
        }
    }
    let Some((boat, trail, out)) = l.towed.as_ref().map(|t| (t.boat, t.trail, t.net.out)) else { return };
    let Ok((body, ..)) = boats.get(boat) else { return };
    if out < 0.05 || trail.distance(eye) > FAR {
        return;
    }
    let back = (trail - astern(body, 0.0)).normalize_or(-ahead(body.yaw));
    let side = Vec2::new(back.y, -back.x);
    let place = |x: f32| {
        // A bow, its ends nearer to the boat.
        let p = trail + side * x * WIDE * 0.5 * out - back * x * x * 3.0 * out;
        over(p, places::SEA + bob(x * 3.0))
    };
    let ends = [-1.0f32, 1.0].map(|x| {
        let from = before(body.at, body.yaw, Vec3::new(0.0, 1.1, -body.half.z * 0.92)) + over(side * x * body.half.x * 0.6, 0.0);
        (from, place(x))
    });
    for (from, to) in ends {
        let (thick, line) = (0.035, stretch(from, to));
        l.show(Prop::Line, line.with_scale(Vec3::new(thick, thick, line.scale.z)));
    }
    let corks = (0..CORKS).map(|i| place(i as f32 * 2.0 / (CORKS - 1) as f32 - 1.0)).collect::<Vec<_>>();
    for pair in corks.windows(2) {
        let line = stretch(pair[0], pair[1]);
        l.show(Prop::Line, line.with_scale(Vec3::new(0.05, 0.05, line.scale.z)));
    }
    for p in corks {
        l.show(Prop::Float, at(p).with_scale(Vec3::splat(4.0)));
    }
}

/// Every pot has its mark on the map.
pub(super) fn marks(l: Res<Leisure>, mut blips: ResMut<Blips>) {
    for (i, key) in ["leisure/pot-0", "leisure/pot-1", "leisure/pot-2", "leisure/pot-3"].into_iter().enumerate().take(POTS) {
        let place = l.book.set.get(i).map(|p| over(p.at, places::SEA));
        let there = blips.0.get(key).map(|b| b.at);
        match place {
            Some(at) if there != Some(at) => _ = blips.0.insert(key.into(), Blip { at, icon: BlipIcon::Find, far: false }),
            None if there.is_some() => _ = blips.0.remove(key),
            _ => {}
        }
    }
}
