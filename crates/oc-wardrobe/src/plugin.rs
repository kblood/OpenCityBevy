//! Joins the wardrobe to the game. Nothing here looks at anybody but the player; the cars are looked through five times a second for
//! a boot within reach, and pictures are asked for only while the page is open.

#[cfg(test)]
mod tests;

use crate::{
    closet::{Closet, On, Style},
    codes::{BONUS, FITS, Marks, PASSES, code_of, found, guise, uniform_for},
    page::{Key, Page, Room},
    pieces::{PIECES, Place, find},
    wants::*,
};
use bevy::prelude::*;
use oc_contract::*;

/// The owner of our menu, and our key in a save.
pub const US: &str = "wardrobe";
/// Over "get in", as one stands behind the car and not at a door; under whatever a mission wants.
const RANK: u8 = 23;
/// Where the boot itself opens by hand its hint has this rank and names E. Clothes then have another key in the same line.
const LID: u8 = RANK - 1;
/// Metres from the point behind a car where one stands at its boot.
const REACH: f32 = 0.9;
/// The police know who they see when the place they believe in is this near to the player, in metres.
const FOUND_OUT: f32 = 3.0;
/// Seconds from one look for a car to the next.
const LOOK: f64 = 0.2;

/// Add it after core's own plugin, so that the contract's messages and resources are there.
pub struct WardrobePlugin;
impl Plugin for WardrobePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<Open>().add_message::<AskBoot>();
        app.init_resource::<CarOnly>().init_resource::<Worn>().init_resource::<Mirror>().init_resource::<Impression>();
        app.init_resource::<Liveries>().init_resource::<Part>().init_resource::<Wardrobe>();
        app.add_systems(Update, (keys, open, boot).chain().in_set(Phase::Think));
        app.add_systems(Update, (saves, missions, advice).chain().in_set(Phase::React));
        app.add_systems(Update, tell.in_set(Phase::Show));
    }
}

/// All that this crate keeps.
#[derive(Resource, Default)]
struct Wardrobe {
    closet: Closet,
    open: Option<Opened>,
    /// Closed this frame: the same key press must not open it again.
    just_shut: bool,
    /// The uniform a mission put on the player, and the set worn before it.
    lent: Option<(On, Option<On>)>,
    /// The mission and goal of the frame before.
    part: Part,
    /// What the police look for: the clothes in which they last knew the player.
    known: Marks,
    /// The group whose clothes were noticed last.
    guise: Option<&'static str>,
    /// Behind a car of the player's.
    boot: Option<(Vec2, bool)>,
    looked: f64,
    /// The advice about clothes was given.
    advised: bool,
}

struct Opened {
    page: Page,
    /// Where the player stood, and what they looked like.
    at: Vec3,
    before: Marks,
}

impl Wardrobe {
    fn show(&mut self, room: Room, at: Vec3, hunted: bool, menu: &mut Menu, pressed: &mut Pressed) {
        let before = Marks::of(&self.closet.style.shown());
        self.open = Some(Opened { page: Page::new(room), at, before });
        pressed.focus = Focus::Menu;
        // The press that opened it chooses nothing.
        pressed.just.clear();
        self.draw(menu, hunted);
    }
    /// `hunted`: the police look for the player, and the title says whether they would know who stands in the mirror.
    fn draw(&self, menu: &mut Menu, hunted: bool) {
        let Some(o) = &self.open else { return };
        menu.owner = US.into();
        menu.title = o.page.title().into();
        if hunted {
            let (style, _) = o.page.tried(&self.closet);
            let known = Marks::of(&style.shown()).like(&self.known) >= FITS;
            menu.title += if known { " · Police know this look" } else { " · Police do not know it" };
        }
        menu.rows.clear();
        let row = |l: crate::page::Line| MenuRow { text: l.text, right: l.right, greyed: l.greyed };
        menu.rows.extend(o.page.lines(&self.closet).into_iter().map(row));
        menu.chosen = o.page.row();
        menu.note = o.page.note(&self.closet);
    }
}

/// Takes a mission's uniform off again, unless the player has changed since, and puts back the set worn before it.
fn give_back(style: &mut Style, (on, before): (On, Option<On>)) {
    if style.at(Place::Set) == Some(on) {
        style.take_off(Place::Set);
        if let Some(before) = before {
            style.wear(before);
        }
    }
}

fn blip(name: &str) -> PlaySound {
    PlaySound { name: name.into(), at: None, volume: 0.6, pitch: 1.0 }
}
fn note(text: impl Into<String>) -> Notice {
    Notice { text: text.into(), big: false, answer: false }
}

type Hero = (&'static Body, Has<Seated>, Has<Dead>, Option<&'static Act>);

/// Where the player stands, if they could change there: on foot, on their feet, and in nobody's hands.
fn at_ease(player: &Query<Hero, With<Player>>) -> Option<Vec3> {
    let (body, seated, dead, act) = player.single().ok()?;
    let held = matches!(act, Some(Act::HandsUp | Act::Cuffed | Act::Limp));
    (!seated && !dead && !held).then_some(body.at)
}

/// The open page and the keys of this frame.
fn keys(
    mut wardrobe: ResMut<Wardrobe>,
    (mut menu, mut pressed, mut mirror): (ResMut<Menu>, ResMut<Pressed>, ResMut<Mirror>),
    (wallet, wanted): (Res<Wallet>, Res<Wanted>),
    player: Query<Hero, With<Player>>,
    (mut pay, mut sound, mut notice): (MessageWriter<Pay>, MessageWriter<PlaySound>, MessageWriter<Notice>),
) {
    let w = wardrobe.bypass_change_detection();
    w.just_shut = false;
    let Some(o) = &mut w.open else {
        mirror.set_if_neq(Mirror(None));
        return;
    };
    let ours = menu.owner == US;
    let here = at_ease(&player).is_some_and(|at| at.distance(o.at) < 1.5);
    let mut leave = !ours || !here;
    if !leave {
        if menu.chosen != o.page.row() {
            o.page.choose(menu.chosen, &w.closet);
        }
        let table = [
            (Action::Back, Key::Back),
            (Action::Accept, Key::Accept),
            (Action::Up, Key::Up),
            (Action::Down, Key::Down),
            (Action::Left, Key::Left),
            (Action::Right, Key::Right),
        ];
        if let Some((_, key)) = table.into_iter().find(|(a, _)| pressed.now(*a)) {
            let deed = o.page.press(key, &mut w.closet, wallet.funds());
            if let Some(name) = deed.sound {
                sound.write(blip(name));
            }
            if let Some((price, what)) = deed.pay {
                pay.write(Pay { amount: -price, why: what.into() });
            }
            leave = deed.leave;
        }
    }
    if leave {
        let marks = Marks::of(&w.closet.style.shown());
        let changed = marks.changes(&o.before) > 0;
        w.open = None;
        w.just_shut = true;
        mirror.set_if_neq(Mirror(None));
        if ours {
            *menu = Menu::default();
            pressed.focus = Focus::Game;
        }
        if wanted.stars > 0 && !wanted.seen && changed {
            let other = marks.like(&w.known) < FITS;
            let text = if other { "They look for other clothes now" } else { "Change more than that, or they will know you" };
            notice.write(note(text));
        }
        return;
    }
    let (style, near) = o.page.tried(&w.closet);
    mirror.set_if_neq(Mirror(Some(Tried { shown: style.shown(), near })));
    w.draw(&mut menu, wanted.stars > 0);
}

/// A counter or a home asks for a page.
fn open(
    mut asked: MessageReader<Open>,
    mut wardrobe: ResMut<Wardrobe>,
    (mut menu, mut pressed, wanted): (ResMut<Menu>, ResMut<Pressed>, Res<Wanted>),
    player: Query<Hero, With<Player>>,
    mut notice: MessageWriter<Notice>,
) {
    for what in asked.read() {
        let w = wardrobe.bypass_change_detection();
        let room = match what {
            Open::Shop => Room::Shop,
            Open::Barber => Room::Barber,
            Open::Home => Room::Home,
            Open::Unmask => {
                if w.closet.style.at(Place::Mask).is_some() {
                    w.closet.style.take_off(Place::Mask);
                    notice.write(note("The mask is in your pocket"));
                }
                continue;
            }
        };
        let Some(at) = at_ease(&player) else { continue };
        if w.open.is_none() && menu.owner.is_empty() && pressed.focus == Focus::Game {
            w.show(room, at, wanted.stars > 0, &mut menu, &mut pressed);
        }
    }
}

/// Clothes are in the boot of the player's own cars, too.
fn boot(
    mut wardrobe: ResMut<Wardrobe>,
    (mut menu, mut pressed, mut prompt): (ResMut<Menu>, ResMut<Pressed>, ResMut<Prompt>),
    (clock, wanted, held): (Res<Clock>, Res<Wanted>, Res<Held>),
    player: Query<Hero, With<Player>>,
    cars: Query<(&Body, &Vehicle, Has<Together>), OnRoad>,
    mut ask: MessageWriter<AskBoot>,
) {
    let w = wardrobe.bypass_change_detection();
    let Some(me) = at_ease(&player) else { return };
    if w.open.is_some() || w.just_shut || !menu.owner.is_empty() || pressed.focus != Focus::Game || held.aiming {
        return;
    }
    let flat = |v: Vec3| Vec2::new(v.x, v.z);
    // The clock goes back when a save is loaded.
    if (clock.seconds - w.looked).abs() >= LOOK {
        w.looked = clock.seconds;
        w.boot = cars
            .iter()
            .filter(|(b, v, _)| v.keeper == Keeper::Player && !v.on_fire && b.half.x > 0.6 && (b.at.y - me.y).abs() < 1.5)
            .filter(|(b, ..)| b.velocity.length_squared() < 0.25)
            .map(|(b, _, both)| (flat(b.at) - Vec2::new(b.yaw.sin(), b.yaw.cos()) * (b.half.z + 0.5), both))
            .filter(|(p, _)| p.distance(flat(me)) < REACH + 1.0)
            .min_by(|a, b| a.0.distance(flat(me)).total_cmp(&b.0.distance(flat(me))));
    }
    let Some((_, both)) = w.boot.filter(|(p, _)| p.distance(flat(me)) < REACH) else { return };
    if both {
        let lid = prompt.rank == LID && prompt.text.starts_with("E  ");
        let asked = if lid {
            prompt.text.push_str(" · {reload}  CLOTHES AND WEAPONS");
            pressed.takes(Action::Reload, &prompt, &prompt.text)
        } else {
            prompt.offer(RANK, "E  CLOTHES AND WEAPONS");
            pressed.takes(Action::Interact, &prompt, "E  CLOTHES AND WEAPONS")
        };
        if asked {
            ask.write(AskBoot);
        }
        return;
    }
    let hunted = wanted.stars > 0 && wanted.seen;
    let ours = if prompt.rank == LID && !prompt.text.is_empty() {
        if hunted || !prompt.text.starts_with("E  ") {
            return;
        }
        prompt.text.push_str(" · {reload}  CHANGE CLOTHES");
        pressed.takes(Action::Reload, &prompt, &prompt.text)
    } else if hunted {
        prompt.offer(RANK, "The police see you: no time to change clothes");
        return;
    } else {
        prompt.offer(RANK, "E  CHANGE CLOTHES");
        pressed.takes(Action::Interact, &prompt, "E  CHANGE CLOTHES")
    };
    if ours {
        w.show(Room::Home, me, wanted.stars > 0, &mut menu, &mut pressed);
    }
}

fn saves(
    mut wardrobe: ResMut<Wardrobe>,
    mut parts: ResMut<SaveParts>,
    part: Res<Part>,
    (mut saving, mut restored): (MessageReader<Saving>, MessageReader<Restored>),
    (mut menu, mut pressed): (ResMut<Menu>, ResMut<Pressed>),
) {
    let w = wardrobe.bypass_change_detection();
    if saving.read().count() > 0 {
        // A uniform is worn for a mission, and no mission comes back with a save.
        let mut closet = w.closet.clone();
        if let Some(lent) = w.lent {
            give_back(&mut closet.style, lent);
        }
        parts.0.insert(US.into(), closet.save());
    }
    if restored.read().count() > 0 {
        if w.open.is_some() && menu.owner == US {
            *menu = Menu::default();
            pressed.focus = Focus::Game;
        }
        // The mission of the old game is still there for a frame or two; it dresses nobody any more.
        let part = part.clone();
        *w = Wardrobe { closet: Closet::load(parts.0.get(US)), part, advised: w.advised, ..Wardrobe::default() };
    }
}

/// Uniforms that missions bring, the ones they are played in, and dress codes.
fn missions(
    mut wardrobe: ResMut<Wardrobe>,
    part: Res<Part>,
    (mut started, mut ended): (MessageReader<MissionStarted>, MessageReader<MissionEnded>),
    (mut pay, mut notice): (MessageWriter<Pay>, MessageWriter<Notice>),
) {
    let w = wardrobe.bypass_change_detection();
    for m in started.read() {
        if let Some((_, text)) = code_of(&m.id) {
            notice.write(note(text));
        }
    }
    for m in ended.read() {
        if m.won && code_of(&m.id).is_some_and(|(code, _)| code.met(&w.closet.style)) {
            pay.write(Pay { amount: BONUS, why: "Dressed for the part".into() });
        }
    }
    if w.part == *part {
        return;
    }
    let was = std::mem::replace(&mut w.part, part.clone());
    if was.mission == part.mission
        && let Some(piece) = found(&part.mission, was.goal, part.goal).and_then(find)
        && w.closet.gain(piece)
    {
        notice.write(note(format!("{} · yours now, in your wardrobe and your cars", PIECES[piece].name)));
    }
    let uniform = uniform_for(&part.mission, part.goal).and_then(find).filter(|i| w.closet.owns(*i));
    match (uniform, w.lent) {
        (Some(piece), None) => {
            let (on, before) = (On { piece, colour: 0 }, w.closet.style.at(Place::Set));
            if before == Some(on) {
                return;
            }
            w.closet.style.wear(on);
            w.closet.style.take_off(Place::Mask);
            w.lent = Some((on, before));
            notice.write(note(format!("You put on: {}", PIECES[piece].name)));
        }
        (None, Some(lent)) => {
            w.lent = None;
            give_back(&mut w.closet.style, lent);
        }
        _ => {}
    }
}

/// Once: what helps against a description.
fn advice(mut wardrobe: ResMut<Wardrobe>, wanted: Res<Wanted>, car: Res<CarOnly>, mut notice: MessageWriter<Notice>) {
    if wanted.stars > 0 && !wanted.seen && !car.0 && !wardrobe.advised && wanted.last_known.is_some() {
        wardrobe.advised = true;
        notice.write(note("They look for your clothes. Change at home or behind your own car, unseen"));
    }
}

/// Tells the others what the player looks like.
fn tell(
    mut wardrobe: ResMut<Wardrobe>,
    (liveries, wanted): (Res<Liveries>, Res<Wanted>),
    player: Query<(&Body, Has<Seated>), With<Player>>,
    (mut worn, mut impression): (ResMut<Worn>, ResMut<Impression>),
    mut notice: MessageWriter<Notice>,
    mut told: Local<bool>,
) {
    let w = wardrobe.bypass_change_detection();
    let shown = w.closet.style.shown();
    if !*told || worn.0 != shown || liveries.is_changed() {
        *told = true;
        worn.set_if_neq(Worn(shown));
        let who = guise(&shown, &liveries.0).map(|(l, k)| (l.id, k.max(PASSES)));
        impression.set_if_neq(Impression { marks: Marks::of(&shown), guise: who });
    }
    // Seen is not yet known, and in a car nobody sees the clothes.
    let found_out = |at: Vec3| player.single().is_ok_and(|(body, seated)| !seated && body.at.distance(at) < FOUND_OUT);
    if wanted.stars == 0 || wanted.seen && wanted.last_known.is_some_and(found_out) {
        w.known = impression.marks;
    }
    // Not while the page is open: the clothes may be others in a moment.
    let id = impression.guise.map(|g| g.0);
    if w.open.is_none() && w.guise != id {
        w.guise = id;
        if let Some(l) = liveries.0.iter().find(|l| Some(l.id) == id) {
            notice.write(note(format!("From afar you look like one of {}", l.name.replacen("The ", "the ", 1))));
        }
    }
}
