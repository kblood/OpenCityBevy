//! The voices that sound now. At most [`VOICES`] at a time: when more want to, the least important and quietest give way.

use crate::desk::{Clip, Command, OPEN, Tone};
use crate::mix::{Ear, Place, hear};
use crate::wants::Group;
use glam::Vec3;
use std::sync::Arc;

pub const VOICES: usize = 40;
/// Below this a voice is not worth playing.
const SILENT: f32 = 0.002;
/// A line of sight is looked at again after this many seconds, and at most this many in one frame.
const LOOK_AGAIN: f32 = 0.25;
const LOOKS: usize = 8;

/// Who holds a lasting sound: an entity's bits, and which of its sounds.
pub type Key = (u64, u8);

#[derive(Clone, Debug)]
pub struct Spec {
    pub name: &'static str,
    pub clip: Arc<Clip>,
    pub group: Group,
    /// 0 to 4: 4 is the player's own.
    pub rank: u8,
    pub gain: f32,
    pub pitch: f32,
    pub place: Option<Place>,
    pub cutoff: f32,
    /// How much a wall takes from it: 1 all it can, 0 nothing.
    pub blocked: f32,
    pub looped: bool,
    /// Seconds into the clip to start from.
    pub from: f32,
    /// Goes on while the game is paused.
    pub always: bool,
}
impl Spec {
    pub fn new(name: &'static str, clip: Arc<Clip>, group: Group) -> Spec {
        Spec {
            name,
            clip,
            group,
            rank: 1,
            gain: 1.0,
            pitch: 1.0,
            place: None,
            cutoff: OPEN,
            blocked: 1.0,
            looped: false,
            from: 0.0,
            always: false,
        }
    }
}

struct Voice {
    id: u32,
    key: Option<Key>,
    spec: Spec,
    delay: f32,
    /// Of a sound that ends by itself.
    left: f32,
    /// Held in this frame.
    held: bool,
    playing: bool,
    /// 0 free, 1 behind a wall; eased.
    wall: f32,
    hidden: bool,
    look: f32,
    fade: f32,
}

/// What `finish` needs to know about the world.
pub struct Scene<'a> {
    pub ear: Ear,
    pub dt: f32,
    pub paused: bool,
    /// The volume of a group.
    pub level: &'a dyn Fn(Group) -> f32,
    /// Whether a wall stands between the listener and a point.
    pub hidden: &'a dyn Fn(Vec3) -> bool,
}

#[derive(Default)]
pub struct Stage {
    voices: Vec<Voice>,
    next: u32,
    paused: bool,
}

impl Stage {
    /// Plays once.
    pub fn play(&mut self, spec: Spec, delay: f32) {
        let left = spec.clip.seconds() / spec.pitch.max(0.05) + delay;
        self.add(None, spec, delay, left);
    }

    /// Keeps a sound going for this frame; stop calling and it fades out over `fade` seconds. Returns whether it is new.
    pub fn hold(&mut self, key: Key, spec: Spec, fade: f32) -> bool {
        // Under another name it is another sound: the old one fades out beside it.
        if let Some(v) = self.voices.iter_mut().find(|v| v.key == Some(key) && v.spec.name == spec.name) {
            (v.held, v.fade) = (true, fade);
            // The clip stays as it was.
            v.spec = Spec { clip: v.spec.clip.clone(), ..spec };
            return false;
        }
        self.add(Some(key), spec, 0.0, f32::INFINITY);
        self.voices.last_mut().expect("just added").fade = fade;
        true
    }

    fn add(&mut self, key: Option<Key>, spec: Spec, delay: f32, left: f32) {
        self.next = self.next.wrapping_add(1);
        self.voices.push(Voice {
            id: self.next,
            key,
            spec,
            delay,
            left,
            held: true,
            playing: false,
            wall: 0.0,
            hidden: false,
            look: 0.0,
            fade: 0.05,
        });
    }

    /// How many voices have this name, heard or still to come.
    pub fn count(&self, name: &str) -> usize {
        self.voices.iter().filter(|v| v.spec.name == name).count()
    }

    /// Whether one more with this name may begin, or the one `key` holds may go on, when there may be `most`.
    pub fn has_room(&self, name: &str, key: Option<Key>, most: u8) -> bool {
        most == u8::MAX || self.voices.iter().filter(|v| v.spec.name == name && (v.key.is_none() || v.key != key)).count() < most as usize
    }

    /// Whether `key` keeps a sound going.
    #[cfg(test)]
    pub fn holds(&self, key: Key) -> bool {
        self.voices.iter().any(|v| v.key == Some(key))
    }

    /// The names of the voices that sound now.
    pub fn names(&self) -> impl Iterator<Item = &'static str> {
        self.voices.iter().filter(|v| v.playing).map(|v| v.spec.name)
    }

    /// Ends the frame: works out every voice, picks the ones that may sound and tells the desk.
    pub fn finish(&mut self, scene: &Scene, desk: &mut Vec<Command>) {
        if scene.paused != self.paused {
            self.paused = scene.paused;
            desk.push(Command::Freeze(self.paused));
        }
        // Lasting sounds nobody held, and short ones that are over. The paused world is left as it is.
        self.voices.retain_mut(|v| {
            if self.paused && !v.spec.always {
                return true;
            }
            v.left -= scene.dt;
            let stays = if v.key.is_some() { std::mem::take(&mut v.held) } else { v.left > 0.0 };
            if !stays && v.playing && v.key.is_some() {
                desk.push(Command::Stop { id: v.id, fade: v.fade });
            }
            stays
        });

        let mut looks = 0;
        let mut order: Vec<(f32, usize, Tone)> = Vec::with_capacity(self.voices.len());
        for (i, v) in self.voices.iter_mut().enumerate() {
            if self.paused && !v.spec.always {
                continue;
            }
            if let Some(place) = v.spec.place {
                v.look -= scene.dt;
                if v.look <= 0.0 && looks < LOOKS && place.at.distance(scene.ear.at) < place.end {
                    looks += 1;
                    v.hidden = (scene.hidden)(place.at);
                    v.look = LOOK_AGAIN;
                }
                let goal = v.hidden as u8 as f32;
                v.wall = if v.playing { v.wall + (goal - v.wall) * (1.0 - (-scene.dt / 0.15).exp()) } else { goal };
            }
            let gain = v.spec.gain * (scene.level)(v.spec.group);
            let tone = hear(&scene.ear, v.spec.place, gain, v.spec.pitch, v.spec.cutoff, v.wall * v.spec.blocked);
            let loud = tone.left.max(tone.right);
            // What already sounds keeps its place against an equal, so that two voices do not take turns.
            let score = if loud < SILENT { -1.0 } else { v.spec.rank as f32 + (loud * if v.playing { 1.25 } else { 1.0 }).min(1.99) };
            order.push((score, i, tone));
        }
        order.sort_by(|a, b| b.0.total_cmp(&a.0));

        let mut lost = Vec::new();
        for (n, (score, i, tone)) in order.into_iter().enumerate() {
            let v = &mut self.voices[i];
            if n < VOICES && score >= 0.0 {
                if v.playing {
                    desk.push(Command::Set { id: v.id, tone });
                } else {
                    v.playing = true;
                    let s = &v.spec;
                    desk.push(Command::Start {
                        id: v.id,
                        clip: s.clip.clone(),
                        tone,
                        looped: s.looped,
                        from: s.from,
                        delay: v.delay,
                        soft: v.key.is_some(),
                        always: s.always,
                    });
                }
                continue;
            }
            if std::mem::take(&mut v.playing) {
                desk.push(Command::Stop { id: v.id, fade: 0.05 });
                // The desk forgets a stopped voice slowly; a new start needs a new number.
                self.next = self.next.wrapping_add(1);
                v.id = self.next;
            }
            if v.key.is_none() {
                lost.push(v.id);
            }
        }
        self.voices.retain(|v| !lost.contains(&v.id));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::{BLOCK, Desk};

    fn spec(name: &'static str, rank: u8, gain: f32) -> Spec {
        // Half a second of a steady level.
        let clip = Arc::new(Clip::new(vec![0.5; 24_000], 1, 48_000));
        Spec { rank, gain, ..Spec::new(name, clip, Group::Effects) }
    }

    fn scene(dt: f32, paused: bool) -> Scene<'static> {
        Scene { ear: Ear::default(), dt, paused, level: &|_| 1.0, hidden: &|_| false }
    }

    #[test]
    fn the_least_important_voices_give_way() {
        let (mut stage, mut desk) = (Stage::default(), Vec::new());
        for _ in 0..VOICES {
            stage.play(spec("step", 0, 0.5), 0.0);
        }
        stage.play(spec("shot", 3, 0.2), 0.0);
        stage.play(spec("whisper", 4, 0.0001), 0.0);
        assert!(stage.hold((1, 0), spec("engine", 1, 0.3), 0.1));
        stage.finish(&scene(0.016, false), &mut desk);
        let count = |stage: &Stage, name| stage.names().filter(|n| *n == name).count();
        assert_eq!(stage.names().count(), VOICES);
        assert_eq!((count(&stage, "shot"), count(&stage, "engine"), count(&stage, "whisper")), (1, 1, 0));
        assert_eq!(count(&stage, "step"), VOICES - 2);
        // A lasting sound that lost its place comes back when there is room.
        for _ in 0..VOICES {
            stage.play(spec("shot", 3, 0.5), 0.0);
        }
        stage.hold((1, 0), spec("engine", 1, 0.3), 0.1);
        stage.finish(&scene(0.016, false), &mut desk);
        assert_eq!(count(&stage, "engine"), 0);
        stage.hold((1, 0), spec("engine", 1, 0.3), 0.1);
        stage.finish(&scene(1.0, false), &mut desk);
        assert_eq!(stage.names().collect::<Vec<_>>(), ["engine"]);
    }

    #[test]
    fn a_pause_holds_the_world_but_not_the_radio() {
        let (mut stage, mut commands, mut desk) = (Stage::default(), Vec::new(), Desk::default());
        let mut frame = |stage: &mut Stage, paused| {
            stage.finish(&scene(0.05, paused), &mut commands);
            commands.drain(..).for_each(|c| desk.obey(c));
            let mut out = vec![0.0; BLOCK * 2 * 20];
            desk.render(&mut out);
            (out[out.len() - 2], desk.playing())
        };
        let radio = || Spec { looped: true, always: true, ..spec("radio", 4, 0.2) };
        stage.hold((0, 0), Spec { looped: true, ..spec("engine", 4, 0.6) }, 0.05);
        stage.hold((0, 1), radio(), 0.05);
        let (both, _) = frame(&mut stage, false);
        assert!((both - 0.4).abs() < 0.01, "{both}");
        stage.hold((0, 1), radio(), 0.05);
        let (one, voices) = frame(&mut stage, true);
        assert!((one - 0.1).abs() < 0.01 && voices == 2, "{one} {voices}");
        // Nobody holds anything any more: both fade out and leave the desk.
        frame(&mut stage, false);
        assert_eq!(frame(&mut stage, false), (0.0, 0));
    }

    #[test]
    fn a_holder_that_changes_its_sound_gets_the_new_clip() {
        let (mut stage, mut commands) = (Stage::default(), Vec::new());
        stage.hold((1, 0), spec("outboard", 1, 0.5), 0.1);
        stage.finish(&scene(0.016, false), &mut commands);
        commands.clear();
        let diesel = spec("diesel", 1, 0.5);
        assert!(stage.hold((1, 0), diesel.clone(), 0.1));
        stage.finish(&scene(0.016, false), &mut commands);
        assert!(commands.iter().any(|c| matches!(c, Command::Stop { .. })));
        assert!(commands.iter().any(|c| matches!(c, Command::Start { clip, .. } if Arc::ptr_eq(clip, &diesel.clip))));
        assert_eq!(stage.names().collect::<Vec<_>>(), ["diesel"]);
    }

    #[test]
    fn a_late_sound_starts_late_and_ends() {
        let (mut stage, mut commands, mut desk) = (Stage::default(), Vec::new(), Desk::default());
        stage.play(spec("far shot", 3, 1.0), 0.5);
        stage.finish(&scene(0.0, false), &mut commands);
        commands.drain(..).for_each(|c| desk.obey(c));
        let mut out = vec![0.0; 48_000 * 2 * 11 / 10];
        desk.render(&mut out);
        let first = out.iter().position(|s| *s != 0.0).unwrap() / 2;
        assert!((23_900..=24_001).contains(&first), "{first}");
        assert_eq!((out[out.len() - 1], desk.playing()), (0.0, 0));
        stage.finish(&scene(1.1, false), &mut commands);
        assert_eq!(stage.names().count(), 0);
    }
}
