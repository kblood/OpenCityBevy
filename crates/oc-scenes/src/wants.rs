//! What this crate offers and needs beyond `oc-contract`, and who answers it.

use crate::{
    film::{Frame, Pose},
    scene::{Card, Part},
};
use bevy::prelude::*;

// ---- anyone writes, this crate answers ----------------------------------------------------------------------------------

/// Play a sequence, by its file's name, as soon as no menu is open and the player is alive. Several wait in a line.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct Roll(pub String);

/// Play a sequence from its second `at`, with the cast, camera, light and music as they are at that second. The same rules as
/// [`Roll`]; `at` is clamped to the length of the film.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct Seek {
    pub id: String,
    pub at: f32,
}

/// One picture from the middle of every shot of a sequence, each held for a moment, with no sound and no music, and no
/// [`Rolled`] for it. The shots are numbered from 0 in the file, as in [`Showing::shot`]. Needs the sequences on, as [`Roll`] does.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct Stills(pub String);

/// It is over, or was left out. Never hang a rule on `skipped`.
#[derive(Message, Clone, Debug, PartialEq)]
pub struct Rolled {
    pub id: String,
    pub skipped: bool,
}

// ---- core writes, before `Direct` ---------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Version {
    #[default]
    Full,
    Short,
    Off,
}

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Levers {
    /// The skip key is down.
    pub skip: bool,
    /// The pause menu is open over the film.
    pub paused: bool,
    /// Nothing is in the way of a film: no menu, and the player is alive.
    pub free: bool,
    /// Over the title page: there is no game to end in.
    pub title: bool,
    /// Another game was begun or loaded: nothing of the old one plays on.
    pub stop: bool,
    pub version: Version,
    /// Where the player stands, for the place `me`.
    pub me: Vec3,
}

/// Everybody whom [`Showing::cast`] names is made, and so are the passers-by. Core sets it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CastReady(pub bool);

// ---- this crate writes, in `Direct` --------------------------------------------------------------------------------------

/// The film's part of this frame.
#[derive(Resource, Clone, Debug, Default)]
pub struct Showing {
    /// A film has the screen and the keys, from the black before it to the black after it.
    pub on: bool,
    /// The game stands still.
    pub frozen: bool,
    pub id: String,
    /// The running number of the film, and of the shot in it: whoever is new in the picture jumps there.
    pub number: u32,
    pub shot: usize,
    /// It is one picture from [`Stills`]: no sound, no music, and it ends after a moment.
    pub still: bool,
    /// How many pictures of [`Stills`] are still to come, this one included.
    pub stills: usize,
    /// Who plays, by [`Who::Cast`](crate::film::Who); and the most cars and people that any shot adds.
    pub cast: Vec<Part>,
    pub crowd: [usize; 2],
    /// Everybody in the shot, once the picture is the film's.
    pub poses: Vec<Pose>,
    pub picture: Option<Picture>,
    /// How far the film has moved in this frame, seconds; 0 while the pause menu is open.
    pub dt: f32,
    /// Its own second.
    pub t: f32,
    pub seconds: f32,
    /// 0 to 1, over everything. It goes back to 0 when the game has the picture again.
    pub black: f32,
    pub line: String,
    pub card: Option<(Card, f32)>,
    /// How much of the skip ring is full, and whether to say which key it is.
    pub ring: f32,
    pub hint: bool,
    /// A lasting sound that plays all the while.
    pub music: Option<String>,
    /// What is heard from now on.
    pub sounds: Vec<(String, Option<Vec3>)>,
}

/// What the camera sees with.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picture {
    pub eye: Vec3,
    pub look: Vec3,
    /// Radians from top to bottom.
    pub lens: f32,
    pub hour: Option<f32>,
    pub weather: Option<String>,
    /// How far it has flown to the game's own camera, 0 to 1.
    pub home: f32,
    /// This shot ends in the game: the city's own people are in it, `left` seconds before the place where they really are.
    pub live: bool,
    pub left: f32,
}
impl Picture {
    pub(crate) fn of(frame: &Frame, left: f32, title: bool) -> Picture {
        Picture {
            eye: frame.eye,
            look: frame.look,
            lens: frame.lens,
            hour: frame.hour,
            weather: frame.weather.map(Into::into),
            home: if title { 0.0 } else { frame.home },
            live: frame.homing && !title,
            left,
        }
    }
}

/// `live-film <seconds>` (a debug look): the director films the nearest pair who talk, or else the nearest person walking, with the
/// city's own solids. **Play writes it**; the scenes show it.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct LiveFilmOrder {
    pub seconds: f32,
}

/// The two who talk with each other now, if any. **Core writes it** from the street's pairs.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct TalkingPair(pub Option<(Entity, Entity)>);
