//! The phone in the player's hand: the camera, the pages of our apps, and photo mode.

use super::{Desk, For, OWNER, Photo, Up, flat, street::Folk};
use crate::{
    album::{MOST, Note, SIZE, put},
    app::{Facts, Key, Order, Page},
    pose::{self, BLURS, Free, LEAN, LENSES, in_hand},
    scene::{Judged, Shot, Thing, hearts},
    snap::Snap,
    wants::*,
};
use bevy::prelude::*;
use oc_contract::*;
use oc_platform::{exists, fs, thread};
use std::{path::Path, sync::Arc};

// The ids of the rows on the phone.
pub const CAMERA: &str = "camera";
pub const PICTURES: &str = "pictures";
pub const FEED: &str = "feed";

/// Between two pictures.
const PAUSE: f64 = 0.6;
/// Width by height of the player's pictures.
const WIDE: f32 = SIZE.0 as f32 / SIZE.1 as f32;
/// So many seconds after the shot a picture from photo mode is given up: it was lost, as when the window changed its size.
const LOST: f32 = 3.0;
/// The least height of a picture from photo mode, in dots.
const TALL: u32 = 1080;

/// While the phone is up these keys belong to it, or do nothing.
const OURS: [Action; 16] = [
    Action::Fire,
    Action::Aim,
    Action::Melee,
    Action::Block,
    Action::Cover,
    Action::Reload,
    Action::NextWeapon,
    Action::LastWeapon,
    Action::Run,
    Action::Jump,
    Action::Interact,
    Action::EnterCar,
    Action::Phone,
    Action::RadioNext,
    Action::LookBehind,
    Action::Camera,
];

fn click(sound: &mut MessageWriter<PlaySound>, name: &str, pitch: f32) {
    sound.write(PlaySound { name: name.into(), at: None, volume: 0.6, pitch });
}

/// One of our apps was chosen on the phone, which has just closed.
pub fn open(
    mut open: MessageReader<OpenApp>,
    busy: Res<HandsBusy>,
    clock: Res<Clock>,
    player: Query<(Has<Seated>, Has<Dead>), With<Player>>,
    mut pressed: ResMut<Pressed>,
    mut menu: ResMut<Menu>,
    mut desk: ResMut<Desk>,
) {
    let Some(OpenApp(id)) = open.read().last() else { return };
    let Ok((seated, dead)) = player.single() else { return };
    // Somebody else was quicker.
    if dead || !menu.owner.is_empty() || pressed.focus != Focus::Game {
        return;
    }
    let page = match id.as_str() {
        PICTURES => Page::Pictures,
        FEED => Page::Feed,
        CAMERA if !seated && !busy.0 => {
            desk.up = Some(Up::default());
            return;
        }
        _ => return,
    };
    desk.pages.start(page);
    pressed.focus = Focus::Menu;
    draw(&mut desk, &mut menu, clock.seconds);
}

/// The open page into the menu. False when there is none.
fn draw(desk: &mut Desk, menu: &mut Menu, now: f64) -> bool {
    let shown = desk.pages.show(&Facts { album: &desk.album, feed: &desk.feed, now });
    let Some(shown) = shown else { return false };
    (desk.which, desk.large) = (shown.picture, shown.large);
    if desk.pages.page() == Some(Page::Feed) {
        desk.feed.unread = 0;
    }
    let rows = shown.rows.into_iter().map(|r| MenuRow { text: r.text, right: r.right, greyed: r.greyed }).collect();
    *menu = Menu { owner: OWNER.into(), title: shown.title, rows, chosen: shown.chosen, note: shown.note, beside: false };
    true
}

fn close(desk: &mut Desk, menu: &mut Menu, pressed: &mut Pressed) {
    desk.pages.close();
    if menu.owner == OWNER {
        *menu = Menu::default();
        if pressed.focus == Focus::Menu {
            pressed.focus = Focus::Game;
        }
    }
}

type Me = (&'static Body, &'static Health, &'static Act, Has<Seated>, Has<Dead>);

pub fn hands(
    (time, clock, town, street): (Res<Time<Real>>, Res<Clock>, Res<Town>, Res<Street>),
    (levers, view, turned, busy): (Res<Levers>, Res<View>, Res<Turned>, Res<HandsBusy>),
    (weather, wanted, wild): (Res<Weather>, Res<Wanted>, Res<Wildlife>),
    folk: Folk,
    player: Query<Me, With<Player>>,
    (mut pressed, mut menu): (ResMut<Pressed>, ResMut<Menu>),
    (mut lens, mut phone_up): (ResMut<Lens>, ResMut<PhoneUp>),
    (mut take, mut phone, mut sound, mut notice): (
        MessageWriter<Take>,
        MessageWriter<ToPhone>,
        MessageWriter<PlaySound>,
        MessageWriter<Notice>,
    ),
    mut desk: ResMut<Desk>,
) {
    let desk = &mut *desk;
    let real = time.delta_secs().min(0.1);
    desk.flash = (desk.flash - real * 5.0).max(0.0);
    if levers.on {
        photo_mode(desk, &levers, &view, &turned, &clock, &town, real, &mut lens, &mut take, &mut sound);
        return;
    }
    if desk.photo.take().is_some() {
        lens.set_if_neq(Lens(None));
    }
    // The pause menu, or a loading game: everything waits.
    if pressed.focus == Focus::Paused {
        lower(desk, &mut lens, &mut phone_up);
        return;
    }
    let Ok((body, health, act, seated, dead)) = player.single() else { return };
    let hurt = health.now < desk.health - 0.5;
    desk.health = health.now;

    // The pages.
    if desk.pages.page().is_some() {
        if menu.owner != OWNER || pressed.focus != Focus::Menu || hurt || dead {
            close(desk, &mut menu, &mut pressed);
        } else {
            turn_pages(desk, &mut menu, &mut pressed, clock.seconds, &street, seated || busy.0, &mut phone, &mut sound, &mut notice);
            return;
        }
    }

    // The camera.
    let able = pressed.focus == Focus::Game && menu.owner.is_empty() && !hurt && !dead && !seated && !busy.0;
    if desk.up.is_none() || !able || !matches!(act, Act::Move | Act::Talk) {
        lower(desk, &mut lens, &mut phone_up);
        return;
    }
    phone_up.set_if_neq(PhoneUp(true));
    let now = |a: Action| pressed.now(a);
    if now(Action::Phone) {
        lower(desk, &mut lens, &mut phone_up);
        pressed.just.clear();
        pressed.down.clear();
        phone.write(ToPhone(CAMERA));
        return;
    }
    let Some(up) = &mut desk.up else { return };
    let before = up.lens;
    if now(Action::LastWeapon) {
        up.lens = (up.lens + 1).min(LENSES.len() - 1);
    }
    if now(Action::NextWeapon) {
        up.lens = up.lens.saturating_sub(1);
    }
    if now(Action::Reload) {
        up.own = !up.own;
        up.lens = 0;
    }
    if up.lens != before || now(Action::Reload) {
        click(&mut sound, "menu.move", 1.2);
    }
    up.lean = pressed.is(Action::Aim) && !up.own;
    let fov = field(up).to_radians();
    let own = up.own;
    let shoots = now(Action::Fire) && (clock.seconds - desk.last_shot >= PAUSE || clock.seconds < desk.last_shot);
    pressed.just.retain(|a| !OURS.contains(a));
    pressed.down.retain(|a| !OURS.contains(a));
    // The nearer the picture, the slower the hand.
    pressed.look *= fov / LENSES[0].to_radians();

    if shoots {
        let (eye, forward) = match lens.0 {
            Some(at) => (at.eye, pose::ahead(at.yaw, at.pitch)),
            None => (body.at + Vec3::Y * 1.6, pose::ahead(turned.yaw, turned.pitch)),
        };
        let shot = Shot {
            eye,
            forward,
            fov,
            wide: WIDE,
            hour: clock.hour,
            rain: weather.rain,
            fog: weather.fog,
            cloud: weather.cloud,
            stars: wanted.stars,
            height: eye.y,
            own,
            lightning: desk.sky.bolt_ago(clock.seconds) < 0.8,
        };
        let judged = folk.judge(&shot, &wild, &town);
        let Judged { sights, worth, shut } = judged;
        let note = Note { place: street.0.clone(), day: clock.day, hour: clock.hour, sights, worth, shut, hearts: None };
        desk.take(For::Album(note), &mut take);
        desk.last_shot = clock.seconds;
        desk.flash = 1.0;
        click(&mut sound, "camera_shutter", 1.0);
    }
}

/// The field of view of the phone, in degrees.
fn field(up: &Up) -> f32 {
    LENSES[up.lens] * if up.lean { LEAN } else { 1.0 }
}

fn lower(desk: &mut Desk, lens: &mut ResMut<Lens>, phone_up: &mut ResMut<PhoneUp>) {
    desk.up = None;
    lens.set_if_neq(Lens(None));
    phone_up.set_if_neq(PhoneUp(false));
}

fn turn_pages(
    desk: &mut Desk,
    menu: &mut Menu,
    pressed: &mut Pressed,
    now: f64,
    street: &Street,
    no_camera: bool,
    phone: &mut MessageWriter<ToPhone>,
    sound: &mut MessageWriter<PlaySound>,
    notice: &mut MessageWriter<Notice>,
) {
    let from = if matches!(desk.pages.page(), Some(Page::Feed | Page::Post(_) | Page::LookPost(_))) { FEED } else { PICTURES };
    if pressed.now(Action::Phone) {
        close(desk, menu, pressed);
        return;
    }
    // The mouse may have chosen another row.
    desk.pages.point(menu.chosen);
    let keys = [
        (Action::Up, Key::Up),
        (Action::Down, Key::Down),
        (Action::Left, Key::Left),
        (Action::Right, Key::Right),
        (Action::Accept, Key::Accept),
        (Action::Back, Key::Back),
    ];
    let key = keys.into_iter().find(|(a, _)| pressed.now(*a)).map(|k| k.1);
    let order = key.and_then(|key| desk.pages.press(key, &Facts { album: &desk.album, feed: &desk.feed, now }));
    if let Some(key) = key {
        click(sound, if matches!(key, Key::Accept | Key::Back) { "menu.choose" } else { "menu.move" }, 1.0);
        pressed.just.clear();
    }
    match order {
        Some(Order::Phone) => {
            close(desk, menu, pressed);
            phone.write(ToPhone(from));
            return;
        }
        Some(Order::Camera) => {
            close(desk, menu, pressed);
            if no_camera {
                notice.write(Notice { text: "Not now: you need your hands for something else.".into(), big: false, answer: false });
            } else {
                desk.up = Some(Up::default());
            }
            return;
        }
        Some(Order::Delete(n)) => {
            desk.album.delete(n);
            desk.feed.deleted(n);
            desk.cheers.retain(|c| c.1 != n);
        }
        Some(Order::Post(n)) => {
            if let Some(kept) = desk.album.get(n) {
                let note = kept.note.clone();
                let all = hearts(note.worth, desk.album.repeats(&note), u64::from(n));
                let place = if note.place.is_empty() { &street.0 } else { &note.place };
                desk.feed.own(now, n, note.sights.first().copied().unwrap_or(crate::scene::Sight::Street), place, all);
                if let Err(e) = desk.album.posted(n, all) {
                    warn!("photo {n}: {e}");
                }
                desk.cheers.push((now + 45.0, n));
                desk.cheers.truncate(MOST);
                notice.write(Notice { text: format!("Your picture is on {}", crate::lines::FEED), big: false, answer: false });
            }
        }
        None => {}
    }
    if !draw(desk, menu, now) {
        close(desk, menu, pressed);
    }
}

/// Where the phone in the hand looks from, once the player has moved.
pub fn aim(turned: Res<Turned>, town: Res<Town>, player: Query<&Body, With<Player>>, desk: Res<Desk>, mut lens: ResMut<Lens>) {
    let (Some(up), Ok(body)) = (&desk.up, player.single()) else { return };
    if desk.photo.is_some() {
        return;
    }
    let sweep = |from, way, far| town.solids.sweep(from, way, far, 0.12);
    let (eye, way) = in_hand(body.at, turned.yaw, turned.pitch, up.own, sweep);
    let (yaw, pitch) = pose::angles(way);
    lens.0 = Some(LensAt { eye, yaw, pitch, tilt: 0.0, fov: field(up).to_radians(), hour: None, filter: 0, sharp: None });
}

fn photo_mode(
    desk: &mut Desk,
    levers: &Levers,
    view: &View,
    turned: &Turned,
    clock: &Clock,
    town: &Town,
    dt: f32,
    lens: &mut ResMut<Lens>,
    take: &mut MessageWriter<Take>,
    sound: &mut MessageWriter<PlaySound>,
) {
    desk.up = None;
    if desk.photo.is_none() {
        desk.taking.retain(|t| !matches!(t.1, For::File));
    }
    let photo = desk.photo.get_or_insert_with(|| Photo {
        free: Free::new(view.eye, view.forward, turned.fov.to_degrees(), clock.hour),
        bare: false,
        held: 0.0,
        asked: 0.0,
        note: String::new(),
    });
    if desk.taking.iter().any(|t| matches!(t.1, For::File)) {
        photo.asked += dt;
        if photo.asked > LOST {
            desk.taking.retain(|t| !matches!(t.1, For::File));
            photo.note = "That picture was lost. Take it again.".into();
        }
    } else {
        photo.asked = 0.0;
    }
    let solids = &town.solids;
    photo.free.step(
        &levers.moves,
        dt,
        |at| solids.ground(flat(at), at.y, 0.1),
        |from, way, far, thick| solids.sweep(from, way, far, thick),
    );
    if levers.row != 0 {
        photo.free.choose(levers.row);
    }
    if levers.tap != 0 {
        photo.free.turn(levers.tap as f32);
        photo.held = 0.0;
    } else if levers.held != 0 && photo.free.smooth() {
        photo.held += dt;
        if photo.held > 0.35 {
            photo.free.turn(levers.held as f32 * dt * 7.0);
        }
    }
    if levers.reset {
        photo.free.reset();
    }
    if levers.hide {
        photo.bare = !photo.bare;
    }
    let r = photo.free.now;
    let (fov, tilt, filter) = (r.fov.to_radians(), r.tilt.to_radians(), r.filter as u8);
    let sharp = (r.blur > 0).then_some((r.focus, BLURS[r.blur].1));
    lens.set_if_neq(Lens(Some(LensAt { eye: r.eye, yaw: r.yaw, pitch: r.pitch, tilt, fov, hour: Some(r.hour), filter, sharp })));
    if levers.shoot {
        if desk.writing.is_none() && !desk.taking.iter().any(|t| matches!(t.1, For::File)) {
            desk.take(For::File, take);
            desk.flash = 1.0;
            click(sound, "camera_shutter", 1.0);
        } else if let Some(photo) = &mut desk.photo {
            photo.note = "One moment, the last picture is still being saved.".into();
        }
    }
}

/// The pictures that have come from the screen, and the files that are written.
pub fn develop(
    mut taken: MessageReader<Taken>,
    clock: Res<Clock>,
    folder: Res<Folder>,
    mut notice: MessageWriter<Notice>,
    mut desk: ResMut<Desk>,
) {
    for Taken { id, snap } in taken.read() {
        let Some(i) = desk.taking.iter().position(|t| t.0 == *id) else { continue };
        match desk.taking.remove(i).1 {
            For::Album(note) => {
                let (name, shut) = (note.name(), note.shut);
                let (_, written) = desk.album.add(snap.shrink(SIZE.0, SIZE.1), note);
                let end = match written {
                    Err(e) => {
                        warn!("a photo is not on the disk: {e}");
                        "  Not on the disk: gone when you quit."
                    }
                    Ok(()) if shut => "  Not one to post.",
                    Ok(()) => "",
                };
                desk.note = (format!("Kept: {name}  {} / {MOST}{end}", desk.album.len()), clock.seconds + 3.0);
            }
            For::Stranger(place) => {
                let small = Arc::new(snap.shrink(crate::draw::W, crate::draw::H));
                desk.feed.filmed(clock.seconds, &place, Some(small));
            }
            For::File => match &folder.0 {
                None => say(&mut desk, "There is no folder to save it in.".into()),
                Some(folder) => {
                    let (folder, snap, when) = (folder.join("pictures"), snap.clone(), (clock.day, clock.hour));
                    let write = thread::Builder::new().name("picture".into());
                    match write.spawn(move || save(&folder, &snap, when)) {
                        Ok(job) => desk.writing = Some(job),
                        Err(e) => say(&mut desk, format!("Not saved: {e}")),
                    }
                }
            },
        }
    }
    if desk.writing.as_ref().is_some_and(|job| job.is_finished())
        && let Some(job) = desk.writing.take()
    {
        let text = match job.join() {
            Ok(Ok(file)) if cfg!(target_arch = "wasm32") => format!("Saved as {file}, with your downloads."),
            Ok(Ok(file)) => format!("Saved as pictures/{file}, beside your saved games."),
            Ok(Err(e)) => format!("Not saved: {e}"),
            Err(_) => "Not saved.".into(),
        };
        if desk.photo.is_none() {
            notice.write(Notice { text: text.clone(), big: false, answer: false });
        }
        say(&mut desk, text);
    }
}

fn say(desk: &mut Desk, text: String) {
    if let Some(photo) = &mut desk.photo {
        photo.note = text;
    }
}

/// Writes the large picture under a name that is still free, and returns it.
fn save(folder: &Path, snap: &Snap, (day, hour): (u32, f32)) -> Result<String, String> {
    fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let bytes = snap.enlarge(TALL.div_ceil(snap.h.max(1)).clamp(1, 8)).png("")?;
    let minutes = (hour.rem_euclid(24.0) * 60.0) as u32;
    let name = |n: u32| format!("opencity-day{day}-{:02}{:02}-{n}.png", minutes / 60, minutes % 60);
    let free = (1..10_000).map(name).find(|n| !exists(folder.join(n))).ok_or("the folder is full")?;
    put(&folder.join(&free), &bytes)?;
    Ok(free)
}

/// What stands around the picture while a camera is up.
pub fn frame(desk: &Desk, now: f64) -> Option<Frame> {
    let flash = (desk.flash * 4.0).ceil() as u8;
    if let Some(photo) = &desk.photo {
        if photo.bare {
            return Some(Frame { flash, bare: true, ..Frame::default() });
        }
        return Some(Frame {
            title: "Photo mode".into(),
            right: String::new(),
            rows: photo.free.dials().into_iter().map(|(name, value)| (name.into(), value)).collect(),
            chosen: photo.free.dial,
            hint: [
                "WASD, Q, E: move  Mouse: look  Wheel: zoom  Arrows: change  Space: picture  H: hide  R: reset  Esc: back".into(),
                "Sticks: move, look  {zoom-out}, {zoom-in}: down, up  Pad up, down: change  {accept}: picture  {clear}: hide  {legend}: reset  {cancel}: back".into(),
            ],
            note: photo.note.clone(),
            flash,
            bare: false,
        });
    }
    let up = desk.up.as_ref()?;
    let full = desk.album.len() == MOST && now >= desk.note.1;
    Some(Frame {
        title: if up.own { "You".into() } else { pose::times(up.lens) },
        right: format!("{} / {MOST}", desk.album.len()),
        rows: Vec::new(),
        chosen: 0,
        hint: std::array::from_fn(|_| {
            let zoom = if up.own { "" } else { "  {last-weapon}, {next-weapon}: zoom" };
            format!("{{fire}}: picture{zoom}  {{reload}}: turn round  {{phone}}: put away")
        }),
        note: if full {
            "Full: the oldest picture goes.".into()
        } else if now < desk.note.1 {
            desk.note.0.clone()
        } else {
            String::new()
        },
        flash,
        bare: false,
    })
}

/// How a body is seen by a camera.
pub fn thing_of(role: Role, dead: bool, act: &Act) -> Thing {
    match (role, dead || matches!(act, Act::Limp)) {
        (_, true) => Thing::Down,
        (Role::Officer, _) => Thing::Police,
        _ => Thing::Person,
    }
}
