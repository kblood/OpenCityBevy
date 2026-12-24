//! Joins the rules to the game. `plugin/hand.rs` is the phone in the player's hand and photo mode, `plugin/street.rs` what
//! happens in the city and who films it.
//!
//! What it costs: nothing is looked up for every person every frame. Events are read as they come, the rest runs twice a second;
//! people are gone through only when a picture is taken, a crime is done, or, twice a second, while the camera is up.

mod hand;
mod street;
#[cfg(test)]
mod tests;

use crate::{
    album::{Album, Note},
    app::{App as Pages, Which},
    draw::Drawing,
    feed::{Feed, Picture},
    people::Gaze,
    pose::Free,
    snap::Snap,
    wants::*,
};
use bevy::prelude::*;
use oc_contract::*;
use oc_platform::thread::JoinHandle;
use std::sync::Arc;

/// This crate's name as the owner of a menu.
pub const OWNER: &str = "camera";

/// Reads the keys: after `Phase::Input`, before anything of the game, also while it is paused. Core puts the view back before it
/// and copies [`ToPhone`] after it.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Hands;
/// Turns the player and those who film. Core writes [`Turned`] before it.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Stance;
/// Writes [`Lens`] for the phone in the hand. Core runs it when the bodies have moved, and places the view after it.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Aim;

pub struct CameraPlugin;
impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<OpenApp>()
            .add_message::<ToPhone>()
            .add_message::<Bolt>()
            .add_message::<Seen>()
            .add_message::<Filmed>()
            .add_message::<StoppedFilming>()
            .add_message::<Take>()
            .add_message::<Taken>()
            .init_resource::<Apps>()
            .init_resource::<PhoneUp>()
            .init_resource::<HandsBusy>()
            .init_resource::<Folder>()
            .init_resource::<Street>()
            .init_resource::<Wildlife>()
            .init_resource::<Turned>()
            .init_resource::<Lens>()
            .init_resource::<Levers>()
            .init_resource::<OnPage>()
            .init_resource::<Finder>()
            .init_resource::<Desk>();
        app.configure_sets(Update, Hands.after(Phase::Input).before(Phase::Think))
            .configure_sets(Update, Stance.after(Phase::Think).before(Phase::Move))
            .configure_sets(Update, Aim.after(Phase::Think).before(Phase::Contact));
        let on = resource_exists::<Town>;
        app.add_systems(Startup, open_album)
            .add_systems(Update, (hand::develop, hand::hands).chain().in_set(Hands).run_if(on))
            .add_systems(Update, street::stance.in_set(Stance).run_if(on))
            .add_systems(Update, hand::aim.in_set(Aim).run_if(on))
            .add_systems(Update, (street::listen, street::look_round, hand::open).chain().in_set(Phase::React).run_if(on))
            .add_systems(Update, tell.in_set(Phase::Show).run_if(on));
    }
}

/// What a picture that is being taken is for.
enum For {
    /// The player's album.
    Album(Note),
    /// Photo mode: a file for the player.
    File,
    /// Posted by somebody who films the player on this street.
    Stranger(String),
}

/// The phone's camera is up.
#[derive(Default)]
struct Up {
    lens: usize,
    own: bool,
    /// Leaning in with the aim button.
    lean: bool,
}

/// Photo mode is on.
struct Photo {
    free: Free,
    bare: bool,
    /// How long the key of a dial has been held.
    held: f32,
    /// How long the last picture has been on its way from the screen.
    asked: f32,
    note: String,
}

struct Filmer {
    who: Entity,
    until: f64,
}

#[derive(Resource, Default)]
struct Desk {
    album: Album,
    feed: Feed,
    pages: Pages,
    up: Option<Up>,
    photo: Option<Photo>,
    /// A picture was just taken: counts down from 1.
    flash: f32,
    /// Under the camera's picture for some seconds.
    note: (String, f64),
    /// The player's health in the last frame.
    health: f32,
    /// What the player did for the time before: put back when the phone goes down.
    pastime: Option<Option<Pastime>>,

    taking: Vec<(u32, For)>,
    /// The number of the last [`Take`].
    taken: u32,
    last_shot: f64,
    writing: Option<JoinHandle<Result<String, String>>>,

    gaze: Gaze,
    filmers: Vec<Filmer>,
    /// Turned to the camera for a moment.
    turned: Vec<Filmer>,
    /// Crimes so far, and when the last one was filmed.
    acts: u32,
    filmed: f64,
    /// Seconds until the next look round.
    wait: f32,
    sky: street::Sky,
    /// Posts that are worth a word when their hearts have come: when, and which picture.
    cheers: Vec<(f64, u32)>,
    /// The player has been told about the feed.
    told: bool,

    /// What the open page shows, and whether as large as it goes.
    which: Which,
    large: bool,
    /// The drawn picture shown last.
    drawn: Option<(Drawing, u64, Arc<Snap>)>,
}

impl Desk {
    /// Asks for a picture of the screen. One that never came makes room.
    fn take(&mut self, what: For, take: &mut MessageWriter<Take>) {
        if self.taking.len() >= 4 {
            self.taking.remove(0);
        }
        self.taken += 1;
        self.taking.push((self.taken, what));
        take.write(Take(self.taken));
    }

    fn drawn(&mut self, what: Drawing, seed: u64) -> Arc<Snap> {
        if let Some((d, s, snap)) = &self.drawn
            && (*d, *s) == (what, seed)
        {
            return snap.clone();
        }
        let snap = Arc::new(what.draw(seed));
        self.drawn = Some((what, seed, snap.clone()));
        snap
    }

    /// The picture for a page, with a number that differs from every other picture's.
    fn picture(&mut self, which: Which) -> Option<(u64, Arc<Snap>)> {
        let kept = |album: &mut Album, n: u32| album.picture(n).map(|p| (u64::from(n), p));
        match which {
            Which::None => None,
            Which::Kept(n) => kept(&mut self.album, n),
            Which::Post(id) => match self.feed.posts.iter().find(|p| p.id == id)?.picture.clone() {
                Picture::None => None,
                Picture::Own(n) => kept(&mut self.album, n),
                Picture::Snap(snap) => Some((1 << 40 | u64::from(id), snap)),
                Picture::Drawn(what, seed) => Some((1 << 41 | u64::from(id), self.drawn(what, seed))),
            },
        }
    }
}

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

fn open_album(folder: Res<Folder>, mut desk: ResMut<Desk>) {
    if let Some(folder) = &folder.0 {
        desk.album = Album::open(&folder.join("photos"));
    }
}

/// The rows on the phone, and the picture of the open page.
fn tell(
    menu: Res<Menu>,
    busy: Res<HandsBusy>,
    clock: Res<Clock>,
    mut apps: ResMut<Apps>,
    mut on_page: ResMut<OnPage>,
    mut finder: ResMut<Finder>,
    player: Query<Has<Seated>, With<Player>>,
    mut desk: ResMut<Desk>,
    mut shown: Local<Option<(u32, usize, usize, bool, bool)>>,
) {
    let desk = &mut *desk;
    let seated = player.single().unwrap_or(false);
    let newest = desk.feed.posts.front().map_or(0, |p| p.id);
    let now = (newest, desk.feed.unread, desk.album.len(), seated, busy.0);
    // The rows change seldom, so they are written seldom.
    if *shown != Some(now) {
        *shown = Some(now);
        let kept = format!("{} / {}", desk.album.len(), crate::album::MOST);
        let why =
            if seated { Some("Not at the wheel. Get out first.") } else { busy.0.then_some("You need your hands for something else.") };
        let row = |id, name, right: String, note: &str| AppRow { id, name, right, note: note.into(), why: None };
        let unread = if desk.feed.unread > 0 { format!("{} new", desk.feed.unread) } else { String::new() };
        let note = desk.feed.posts.front().map_or("What the city talks about.".into(), |p| format!("{}: {}", p.who, p.text));
        apps.0 = vec![
            AppRow { why: why.map(Into::into), ..row(hand::CAMERA, "Camera", String::new(), "Hold up the phone and take a picture.") },
            row(hand::PICTURES, "Pictures", kept, "What you kept. The oldest goes when it is full."),
            row(hand::FEED, crate::lines::FEED, unread, &note),
        ];
    }
    let which = if menu.owner == OWNER { desk.which } else { Which::None };
    let large = desk.large;
    match desk.picture(which) {
        Some((stamp, picture)) => {
            if on_page.stamp != stamp || on_page.large != large || on_page.picture.is_none() {
                *on_page = OnPage { picture: Some(picture), stamp, large };
            }
        }
        None if on_page.picture.is_some() => *on_page = OnPage::default(),
        None => {}
    }
    finder.set_if_neq(Finder(hand::frame(desk, clock.seconds)));
}
