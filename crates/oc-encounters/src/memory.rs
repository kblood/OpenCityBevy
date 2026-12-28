//! Some people do not forget. They come back after a while: to say thanks, or for the other thing.

use crate::tale::Tale;
use glam::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Feeling {
    Thanks,
    Grudge,
    /// Lost to the player, and wants another go.
    Rival,
    /// Beat the player, and would do it again.
    Victor,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Known {
    pub tale: Tale,
    /// Gives the name.
    pub seed: u32,
    /// Gives the face.
    pub looks: u32,
    pub feeling: Feeling,
    /// Seconds of play until they come.
    pub wait: f32,
    /// Where it ended, when that matters: the finish of a race.
    pub place: Option<Vec2>,
}

/// So many are remembered; the oldest is forgotten first.
pub const MOST: usize = 6;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memory {
    pub known: Vec<Known>,
}

/// As it is written into a saved game.
#[derive(Serialize, Deserialize)]
struct Line {
    tale: String,
    name: u32,
    looks: u32,
    feels: Feeling,
    wait: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    place: Option<[i32; 2]>,
}

impl Memory {
    pub fn add(&mut self, known: Known) {
        // Nobody holds two feelings.
        self.known.retain(|k| k.looks != known.looks);
        if self.known.len() >= MOST {
            self.known.remove(0);
        }
        self.known.push(known);
    }
    pub fn tick(&mut self, dt: f32) {
        self.known.iter_mut().for_each(|k| k.wait = (k.wait - dt).max(0.0));
    }
    /// Who is on the way with this feeling, and has waited long enough.
    pub fn due(&self, feeling: Feeling) -> Option<&Known> {
        self.known.iter().find(|k| k.feeling == feeling && k.wait <= 0.0)
    }
    /// Who has a reason to come back in this tale.
    pub fn reason(&self, tale: Tale) -> Option<&Known> {
        match tale {
            Tale::Thanks => self.due(Feeling::Thanks),
            Tale::Grudge => self.due(Feeling::Grudge),
            Tale::Again => self.known.iter().find(|k| k.tale == Tale::Stranded && k.feeling == Feeling::Thanks && k.wait <= 0.0),
            Tale::Rematch => self.due(Feeling::Rival).or(self.due(Feeling::Victor)),
            _ => None,
        }
    }
    pub fn forget(&mut self, looks: u32) {
        self.known.retain(|k| k.looks != looks);
    }

    pub fn save(&self) -> serde_json::Value {
        let line = |k: &Known| Line {
            tale: k.tale.id().into(),
            name: k.seed,
            looks: k.looks,
            feels: k.feeling,
            wait: k.wait as u32,
            place: k.place.map(|p| p.round().as_ivec2().into()),
        };
        serde_json::json!(self.known.iter().map(line).collect::<Vec<_>>())
    }
    /// What cannot be read is forgotten.
    pub fn load(part: Option<&serde_json::Value>) -> Memory {
        let lines: Vec<Line> = part.and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let known = lines.into_iter().filter_map(|l| {
            let tale = Tale::by_id(&l.tale)?;
            Some(Known {
                tale,
                seed: l.name,
                looks: l.looks,
                feeling: l.feels,
                wait: l.wait as f32,
                place: l.place.map(|[x, z]| Vec2::new(x as f32, z as f32)),
            })
        });
        Memory { known: known.take(MOST).collect() }
    }
}
