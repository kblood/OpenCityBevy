//! Joins the shelter and the player's own dog to the game: the yard, the prompts and menus, whom the dog barks at, the save, and the
//! picture of them.

use crate::{
    breeds::dogs,
    creature::{flat, off_line},
    own::{Around, OwnDog, Word},
    plugin::{Zoo, still, think as animals},
    shelter::{self, Deed, GUESTS, Guest, Key, NAMES, Page},
    wants::{Blocks, Hero as Me, HomeDoors, Lantern, Seat, Senses, Swell},
};
use bevy::{ecs::system::SystemParam, math::Affine3A, prelude::*};
use oc_beasts::{Batch, Eye, Herd, Model, Part, STEP, Steps, herd, mesh, ring};
use oc_contract::*;

/// The owner of our menus, our part of the save, and our mark on the map.
const US: &str = "animals";
const SAVE: &str = "dog";
const MARK: &str = "animals/shelter";
/// Below the strays, which are there for a moment only; and at the shelter's door below whatever else the key does.
const RANK: u8 = 1;
const DESK_RANK: u8 = 2;
/// The yard lives while the camera is this near.
const ALIVE: f32 = 230.0;
/// Other dogs move in while nobody is so near.
const UNSEEN: f32 = 160.0;
/// Officers so near are after the player when there is a hunt.
const OFFICERS: f32 = 14.0;
/// Points of the batch: five dogs from near, the ball and the lamp.
const POINTS: usize = 13_000;
/// The material's code for what shines by itself.
const GLOW: u8 = 13;

/// What the key does now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Offer {
    Dog,
    Desk,
}

struct Open {
    page: Page,
    /// Where the player stood.
    at: Vec3,
}

#[derive(Resource, Default)]
pub struct Kennel {
    pub own: Option<OwnDog>,
    yard: Option<(Herd, Vec<Model>)>,
    guests: [Guest; GUESTS],
    /// The three days for which these guests are here.
    since: Option<u32>,
    /// The height of the ground at the door.
    ground: f32,
    open: Option<Open>,
    offered: Option<(String, Offer)>,
    steps: Steps,
    words: Vec<Word>,
    /// People near the yard, kept for its room.
    people: Vec<(Vec2, f32)>,
}

pub(crate) fn build(app: &mut App) {
    app.add_message::<Blocks>();
    app.init_resource::<Kennel>().init_resource::<HomeDoors>().init_resource::<Seat>().init_resource::<Lantern>();
    let there = resource_exists::<Town>;
    app.add_systems(Startup, make_mesh);
    app.add_systems(Update, (found, keys, live).chain().in_set(Phase::Think).after(animals).run_if(there));
    app.add_systems(Update, (press, saves).chain().in_set(Phase::React).run_if(there));
    app.add_systems(Update, show.in_set(Phase::Show).run_if(there));
}

/// A new city: the shelter is built, and marked on the map.
fn found(town: Res<Town>, mut kennel: ResMut<Kennel>, mut blips: ResMut<Blips>, mut blocks: MessageWriter<Blocks>) {
    if !town.is_changed() {
        return;
    }
    let ground = town.solids.ground(shelter::DOOR, 1.5, 0.0);
    (kennel.ground, kennel.yard, kennel.since) = (ground, None, None);
    blocks.write(Blocks { key: MARK.into(), blocks: shelter::blocks(ground) });
    let at = Vec3::new(shelter::DOOR.x, ground, shelter::DOOR.y);
    blips.0.insert(MARK.into(), Blip { at, icon: BlipIcon::Shop, far: false });
}

#[derive(SystemParam)]
struct Out<'w> {
    sounds: MessageWriter<'w, PlaySound>,
    notices: MessageWriter<'w, Notice>,
    pay: MessageWriter<'w, Pay>,
}
impl Out<'_> {
    fn tell(&mut self, words: &mut Vec<Word>) {
        for w in words.drain(..) {
            match w {
                Word::Sound { name, at, volume, pitch } => {
                    self.sounds.write(PlaySound { name: name.into(), at: Some(at), volume, pitch });
                }
                Word::Tell(text) => _ = self.notices.write(Notice { text, big: false, answer: false }),
                Word::Reply(text) => _ = self.notices.write(Notice { text, big: false, answer: true }),
            }
        }
    }
}

/// What the rules want to know of the world.
#[derive(SystemParam)]
struct Scene<'w, 's> {
    town: Res<'w, Town>,
    clock: Res<'w, Clock>,
    view: Res<'w, View>,
    weather: Option<Res<'w, Weather>>,
    swell: Res<'w, Swell>,
    zoo: Res<'w, Zoo>,
    homes: Res<'w, HomeDoors>,
    seat: Res<'w, Seat>,
    cars: Query<'w, 's, &'static Body, With<Vehicle>>,
}
impl Scene<'_, '_> {
    /// Calls `f` with the world as the dog sees it.
    fn seen<R>(&self, f: impl FnOnce(&Around) -> R) -> R {
        let water = |p: Vec2| self.swell.0.as_ref().map_or_else(|| still(p), |s| s(p));
        let s = Senses {
            solids: &self.town.solids,
            movers: &self.zoo.movers,
            hero: self.zoo.hero,
            eye: self.view.eye,
            forward: self.view.forward,
            hour: self.clock.hour,
            rain: self.weather.as_ref().map_or(0.0, |w| w.rain),
            swell: &water,
        };
        f(&Around { s, seat: seat_now(&self.seat, &self.cars), homes: &self.homes.0, shelter: shelter::DOOR })
    }
}

/// Where the free seat is now, and which way it looks.
fn seat_now(seat: &Seat, cars: &Query<&Body, With<Vehicle>>) -> Option<(Vec3, f32)> {
    let (car, off) = seat.0?;
    let body = cars.get(car).ok()?;
    Some((body.at + Quat::from_rotation_y(body.yaw) * off, body.yaw))
}

const KEYS: [(Action, Key); 6] = [
    (Action::Back, Key::Back),
    (Action::Accept, Key::Accept),
    (Action::Up, Key::Up),
    (Action::Down, Key::Down),
    (Action::Left, Key::Left),
    (Action::Right, Key::Right),
];

/// The open menu.
fn keys(mut kennel: ResMut<Kennel>, (mut menu, mut pressed, wallet): (ResMut<Menu>, ResMut<Pressed>, Res<Wallet>), w: Scene, mut out: Out) {
    let k = &mut *kennel;
    let Some(open) = &mut k.open else { return };
    let ours = menu.owner == US;
    // Hurt, dead, in cuffs, or pushed away.
    let here = w.zoo.hero.is_some_and(|h| h.on_foot && h.at.distance(open.at) < 1.5);
    let mut deed = if ours && here { Deed::Nothing } else { Deed::Leave };
    if deed == Deed::Nothing {
        if menu.chosen != open.page.row() {
            open.page.choose(menu.chosen);
        }
        if let Some((_, key)) = KEYS.into_iter().find(|(a, _)| pressed.now(*a)) {
            deed = open.page.press(key);
            let name = match deed {
                Deed::Nothing => None,
                Deed::Moved => Some("menu.move"),
                _ => Some("menu.choose"),
            };
            if let Some(name) = name {
                out.sounds.write(PlaySound { name: name.into(), at: None, volume: 0.6, pitch: 1.0 });
            }
        }
    }
    if matches!(deed, Deed::Nothing | Deed::Moved) {
        return draw(&open.page, k.own.as_ref(), wallet.cash, &mut menu);
    }
    let hero = w.zoo.hero.unwrap_or_default();
    match (deed, &mut k.own) {
        (Deed::Adopt(guest), own) => {
            let gift = shelter::gift(wallet.cash);
            if gift > 0 {
                out.pay.write(Pay { amount: -gift, why: "Gift to the animal shelter".into() });
            }
            let at = shelter::GATE - Vec2::Y * 0.7;
            let dog = OwnDog::new(guest.breed, NAMES[guest.name], Vec3::new(at.x, k.ground, at.y), std::f32::consts::PI);
            k.words.push(Word::Sound { name: "bark", at: dog.body.at, volume: 0.8, pitch: dog.kind().voice * 1.15 });
            k.words.push(Word::Reply(format!("{} IS YOUR DOG NOW", dog.name)));
            k.words.push(Word::Tell(format!("Stand still and look at {} to pet or play. Any car with a free seat will do", dog.name)));
            if let Some((herd, _)) = &mut k.yard
                && let Some(i) = k.guests.iter().position(|g| g.breed == guest.breed)
            {
                herd.all.retain(|g| usize::from(g.beast.model) != i);
            }
            *own = Some(dog);
        }
        (Deed::Stroke, Some(dog)) => dog.stroke(&mut k.words),
        (Deed::Throw, Some(dog)) => dog.throw(&hero, w.view.forward),
        (Deed::Wait, Some(dog)) if dog.comes_along() => dog.wait_here(&mut k.words),
        (Deed::Wait, Some(dog)) => dog.come(&mut k.words),
        (Deed::Home, Some(dog)) => {
            let place = w.seen(|a| dog.go_home(a));
            k.words.push(Word::Reply(format!("{} GOES HOME: {place}", dog.name)));
        }
        _ => {}
    }
    k.open = None;
    if ours {
        *menu = Menu::default();
        pressed.focus = Focus::Game;
        // The key that closed it does nothing else.
        pressed.just.clear();
    }
    out.tell(&mut k.words);
}

fn draw(page: &Page, own: Option<&OwnDog>, cash: i64, menu: &mut Menu) {
    menu.owner = US.into();
    menu.title = page.title(own.map_or("", |d| &d.name));
    menu.rows.clear();
    let rows = page.rows(cash, own.is_some_and(|d| d.comes_along()));
    menu.rows.extend(rows.into_iter().map(|(text, right, greyed)| MenuRow { text, right, greyed }));
    menu.chosen = page.row();
    menu.note = page.note().into();
}

/// Who is after the player, and what flies about.
#[derive(SystemParam)]
struct Trouble<'w, 's> {
    attacks: MessageReader<'w, 's, Attack>,
    shots: MessageReader<'w, 's, Fired>,
    hurts: MessageReader<'w, 's, Hurt>,
    alarms: MessageReader<'w, 's, Alarm>,
    whistles: MessageReader<'w, 's, Whistled>,
    wanted: Option<Res<'w, Wanted>>,
    player: Query<'w, 's, (Entity, &'static Body), With<Player>>,
    people: Query<'w, 's, (&'static Body, &'static Person), Without<Dead>>,
}
impl Trouble<'_, '_> {
    fn pass(&mut self, own: &mut Option<OwnDog>, mut yard: Option<&mut (Herd, Vec<Model>)>, eye: Vec3, words: &mut Vec<Word>) {
        let Ok((me, body)) = self.player.single() else {
            self.clear();
            return;
        };
        let chest = body.at + Vec3::Y;
        let foe = |dog: &mut OwnDog, who: Entity, words: &mut Vec<Word>| {
            if who != me
                && let Ok((b, _)) = self.people.get(who)
            {
                dog.foe(b.at, words);
            }
        };
        for a in self.attacks.read() {
            if let Some(dog) = own
                && a.target.distance(chest) < 2.5
            {
                foe(dog, a.who, words);
            }
        }
        for h in self.hurts.read().filter(|h| h.who == me) {
            if let (Some(dog), Some(by)) = (&mut *own, h.by) {
                foe(dog, by, words);
            }
        }
        for f in self.shots.read().filter(|f| f.from.distance(eye) < 200.0) {
            if let Some(dog) = own {
                dog.shot(f.from, f.to, words);
                if off_line(chest, f.from, f.to) < 3.0 {
                    foe(dog, f.by, words);
                }
            }
            if let Some((herd, models)) = &mut yard {
                if let Some(i) = herd.hit(models, f.from, f.to) {
                    let (at, model) = (herd.all[i].beast.at, &herd.all[i].beast.model);
                    let voice = 1.0 / (0.5 + models[usize::from(*model)].build.high);
                    words.push(Word::Sound { name: "yelp", at, volume: 0.9, pitch: voice.clamp(0.75, 1.5) });
                    herd.stun(i, (f.to - f.from).normalize_or_zero() * 2.0, 10.0);
                }
                herd.scare(flat(f.from), 40.0);
            }
        }
        for w in self.whistles.read().filter(|w| w.by == me) {
            if let Some(dog) = own {
                dog.whistled(w.at, w.reach, words);
            }
        }
        for a in self.alarms.read() {
            if a.kind == AlarmKind::Horn
                && let Some(dog) = own
            {
                dog.honked(a.at, words);
            }
            if a.kind != AlarmKind::Blast {
                continue;
            }
            if let Some(dog) = own {
                dog.blast(a.at, words);
            }
            if let Some((herd, _)) = &mut yard {
                herd.scare(flat(a.at), 90.0);
            }
        }
        // The police, while they are at hand.
        if let Some(dog) = own
            && self.wanted.as_ref().is_some_and(|w| w.stars > 0)
        {
            let officers = self.people.iter().filter(|(_, p)| p.role == Role::Officer);
            let far = officers.map(|(b, _)| (b.at, b.at.distance(body.at))).filter(|o| o.1 < OFFICERS);
            if let Some((at, _)) = far.min_by(|a, b| a.1.total_cmp(&b.1)) {
                dog.foe(at, words);
            }
        }
    }
    fn clear(&mut self) {
        self.attacks.clear();
        self.shots.clear();
        self.hurts.clear();
        self.alarms.clear();
        self.whistles.clear();
    }
}

/// A frame of the yard and of the player's dog, and what the key does.
fn live(
    mut kennel: ResMut<Kennel>,
    (mut prompt, mut lantern): (ResMut<Prompt>, ResMut<Lantern>),
    (pressed, menu, held): (Res<Pressed>, Res<Menu>, Option<Res<Held>>),
    w: Scene,
    mut trouble: Trouble,
    mut out: Out,
) {
    let k = &mut *kennel;
    let (eye, hour) = (w.view.eye, w.clock.hour);
    let off = flat(eye).distance(shelter::DOOR);
    let dark = !(6.5..19.0).contains(&hour);
    lantern.set_if_neq(Lantern((dark && off < 140.0).then_some(shelter::LAMP + Vec3::Y * k.ground)));

    // Who lives in the yard. They change while nobody looks.
    let days = w.clock.day / 3;
    if k.since.is_none() || k.since != Some(days) && off > UNSEEN {
        k.guests = shelter::guests(w.clock.day);
        let (mut herd, models) = shelter::yard(&k.guests, &w.town.solids, 0x7A4D ^ u64::from(days));
        // Whoever has gone home with the player is not here as well.
        if let Some(own) = &k.own {
            herd.all.retain(|g| k.guests[usize::from(g.beast.model)].breed != own.breed);
        }
        (k.yard, k.since) = (Some((herd, models)), Some(days));
    }
    let near = off < ALIVE;
    trouble.pass(&mut k.own, k.yard.as_mut().filter(|_| near), eye, &mut k.words);

    if near {
        k.people.clear();
        let close = w.zoo.movers.iter().filter(|m| !m.is_vehicle() && flat(m.at).distance(shelter::GATE) < 30.0);
        k.people.extend(close.map(|m| (flat(m.at), m.speed())));
    }
    let day = herd::Day { dark: !(6.0..21.5).contains(&hour), rain: w.weather.as_ref().is_some_and(|r| r.rain > 0.3) };
    for _ in 0..k.steps.take(w.clock.dt) {
        if let Some((herd, models)) = k.yard.as_mut().filter(|_| near) {
            herd.step(models, &w.town.solids, day, &k.people, STEP);
            // One of them has something to say to who comes by.
            let visitor = !k.people.is_empty() && !day.dark;
            if visitor && !herd.all.is_empty() && herd.luck.often(0.16, STEP) {
                let i = herd.luck.below(herd.all.len());
                let g = &herd.all[i];
                let pitch = dogs()[k.guests[usize::from(g.beast.model)].breed].voice;
                k.words.push(Word::Sound { name: "bark", at: g.beast.at + Vec3::Y * 0.4, volume: 0.6, pitch });
            }
        }
        if let Some(dog) = &mut k.own {
            w.seen(|a| dog.step(a, &mut k.words, STEP));
        }
    }
    out.tell(&mut k.words);

    // The key.
    k.offered = None;
    let hands_free = pressed.focus == Focus::Game && menu.owner.is_empty() && !held.is_some_and(|h| h.aiming);
    let Some(h) = w.zoo.hero.filter(|h| hands_free && h.on_foot && !h.swims && !h.busy) else { return };
    if let Some(text) = k.own.as_ref().and_then(|d| d.offer(&h, w.view.forward)) {
        prompt.offer(RANK, text.as_str());
        k.offered = Some((text, Offer::Dog));
    } else if shelter::is_at_desk(h.at, k.ground) {
        let text = match &k.own {
            Some(dog) => format!("ONE DOG AT A TIME · {} WOULD MIND", dog.name),
            None if !shelter::is_open(hour) => format!("THE SHELTER OPENS AT {}", shelter::OPEN.start),
            None => {
                k.offered = Some(("E  ADOPT A DOG".into(), Offer::Desk));
                "E  ADOPT A DOG".into()
            }
        };
        prompt.offer(DESK_RANK, text);
    }
}

/// The key does what the prompt says, if that is still ours.
fn press(
    mut kennel: ResMut<Kennel>,
    (mut menu, mut pressed): (ResMut<Menu>, ResMut<Pressed>),
    (prompt, zoo, view, wallet): (Res<Prompt>, Res<Zoo>, Res<View>, Res<Wallet>),
) {
    let k = &mut *kennel;
    let Some((text, what)) = &k.offered else { return };
    if pressed.focus != Focus::Game || !pressed.now(Action::Interact) || prompt.text != *text || !menu.owner.is_empty() {
        return;
    }
    let Some(hero): Option<Me> = zoo.hero else { return };
    let page = match (what, &mut k.own) {
        (Offer::Desk, _) => Page::List { guests: k.guests, row: 0 },
        (Offer::Dog, Some(dog)) if dog.wants_ball() => return dog.throw(&hero, view.forward),
        (Offer::Dog, Some(dog)) if !dog.stunned() => Page::Own { row: 0 },
        _ => return,
    };
    draw(&page, k.own.as_ref(), wallet.cash, &mut menu);
    pressed.focus = Focus::Menu;
    // The press that opened it chooses nothing.
    pressed.just.clear();
    k.open = Some(Open { page, at: hero.at });
}

/// The save has whose dog it is; where it runs just now is nobody's business.
fn saves(
    (mut saving, mut restored): (MessageReader<Saving>, MessageReader<Restored>),
    mut kennel: ResMut<Kennel>,
    mut parts: ResMut<SaveParts>,
    player: Query<&Body, With<Player>>,
) {
    if saving.read().count() > 0 {
        match &kennel.own {
            Some(d) => _ = parts.0.insert(SAVE.into(), kept(d)),
            None => _ = parts.0.remove(SAVE),
        }
    }
    if restored.read().count() > 0 {
        let at = player.single().map_or(Vec3::ZERO, |b| b.at);
        // Another game: other guests may be there, and the menu of before is of no use.
        (kennel.since, kennel.offered) = (None, None);
        kennel.own = parts.0.get(SAVE).and_then(|v| back(v, at));
    }
}

/// A dog as the save has it, and out of the save again.
fn kept(dog: &OwnDog) -> serde_json::Value {
    serde_json::json!({ "breed": dog.kind().name, "name": dog.name })
}
fn back(saved: &serde_json::Value, at: Vec3) -> Option<OwnDog> {
    let word = |key: &str| saved.get(key).and_then(|v| v.as_str());
    let breed = dogs().iter().position(|d| Some(d.name) == word("breed"))?;
    Some(OwnDog::new(breed, word("name").unwrap_or(NAMES[0]).chars().take(16).collect::<String>(), at, 0.0))
}

// ---- the picture --------------------------------------------------------------------------------------------------------

/// What [`show`] keeps from frame to frame.
#[derive(Resource)]
struct Canvas {
    mesh: Handle<Mesh>,
    batch: Batch,
    ball: Part,
    lamp: Part,
}

fn make_mesh(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let (_, mesh) = mesh::spawn(&mut commands, &mut meshes);
    let mut ball = Part::default();
    let r = 0.045;
    let rings = [(-0.95, 0.4), (-0.45, 0.95), (0.45, 0.95), (0.95, 0.4)].map(|(y, w): (f32, f32)| ring([0.0, y * r, 0.0], [w * r; 2]));
    ball.loft(&rings, 6, [0xd8492f, 0xe9e4d8, 0xb23a26]);
    let mut lamp = Part::default();
    lamp.loft(&[ring([0.0, -0.12, 0.0], [0.07; 2]), ring([0.0, 0.1, 0.0], [0.1; 2])], 6, 0xffd9a0_u32);
    lamp.verts.iter_mut().for_each(|v| v.colour[3] = GLOW);
    commands.insert_resource(Canvas { mesh, batch: Batch::new(POINTS), ball, lamp });
}

fn show(
    (view, clock, kennel): (Res<View>, Res<Clock>, Res<Kennel>),
    (seat, lantern): (Res<Seat>, Res<Lantern>),
    cars: Query<&Body, With<Vehicle>>,
    mut canvas: ResMut<Canvas>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let Canvas { mesh, batch, ball, lamp } = &mut *canvas;
    let eye = Eye { at: view.eye, forward: view.forward, time: (clock.seconds % 3600.0) as f32 };
    let share = kennel.steps.share();
    if let Some(dog) = &kennel.own {
        let mut body = dog.body.between(share);
        // In a car it is where the seat is in this very frame.
        if dog.is_seated()
            && let Some((at, yaw)) = seat_now(&seat, &cars)
        {
            (body.at, body.yaw) = (at, yaw);
        }
        batch.draw(&dog.kind().model, &body, &eye);
        if let Some(at) = dog.ball_between(share).filter(|at| eye.sees(*at, 60.0).is_some()) {
            batch.part(ball, &Affine3A::from_translation(at));
        }
    }
    if let Some((herd, models)) = kennel.yard.as_ref().filter(|(h, _)| h.is_near(view.eye, 160.0)) {
        for g in &herd.all {
            batch.draw(&models[usize::from(g.beast.model)], &g.beast.between(share), &eye);
        }
    }
    if let Some(at) = lantern.0 {
        batch.part(lamp, &Affine3A::from_translation(at));
    }
    mesh::fill(&mut meshes, mesh, batch);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_save_brings_the_dog_back() {
        let dog = OwnDog::new(5, "PIP", Vec3::ZERO, 0.0);
        let again = back(&kept(&dog), Vec3::X).unwrap();
        assert_eq!((again.breed, again.name.as_str(), again.body.at), (5, "PIP", Vec3::X));
        assert!(back(&serde_json::json!({ "breed": "GRIFFIN" }), Vec3::X).is_none());
        assert!(back(&serde_json::json!(7), Vec3::X).is_none());
    }
}
