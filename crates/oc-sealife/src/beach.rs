//! Crabs and starfish on the beach north of the mole. Which stretch has whom is a matter of the place alone: come back, and they
//! are there again.

use crate::{
    geo::{Luck, flat, lift},
    kinds::Kind::{self, Crab, Starfish},
    loner::Loner,
    places::on_beach,
    senses::Senses,
};
use glam::{IVec2, Vec2, Vec3};

const CELL: f32 = 9.0;
const NEAR: f32 = 34.0;
/// So many at most. Each has its own number, or the crabs higher up leave no room for the starfish at the water.
const CRABS: usize = 9;
const STARS: usize = 5;

/// Everybody of one cell. At night twice as many crabs are out.
fn dwellers(cell: IVec2, night: bool, s: &Senses, out: &mut Vec<Loner>) {
    let mut luck = Luck((0xBEAC_u64 << 40) ^ (u64::from(cell.x as u32) << 32) ^ u64::from(cell.y as u32));
    let corner = cell.as_vec2() * CELL;
    for i in 0..4 {
        let p = corner + Vec2::new(luck.unit(), luck.unit()) * CELL;
        let (here, seed) = (luck.often(0.3), Luck(luck.roll()));
        let ground = (s.bed)(p);
        // Crabs on damp sand, starfish where the sea just reaches.
        let kind = if (-2.2..-1.2).contains(&ground) { Crab } else { Starfish };
        let fits = kind == Crab || (-2.7..-2.0).contains(&ground);
        if (here || night && kind == Crab && i < 2) && fits && on_beach(p) {
            out.push(Loner::new(kind, lift(p, ground), 3.0, seed));
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Beach {
    pub all: Vec<Loner>,
    cells: Vec<IVec2>,
    seen: Option<IVec2>,
}

impl Beach {
    /// Looks again only when the camera has gone to another cell.
    pub fn settle(&mut self, s: &Senses) {
        let eye = flat(s.eye.at);
        let near = on_beach(Vec2::new(eye.x.clamp(620.0, 655.0), eye.y)) && (590.0..700.0).contains(&eye.x) && s.eye.at.y < 40.0;
        if !near {
            if self.seen.take().is_some() {
                *self = Beach::default();
            }
            return;
        }
        let here = (eye / CELL).floor().as_ivec2();
        if self.seen == Some(here) {
            return;
        }
        self.seen = Some(here);
        self.all.retain(|c| flat(c.at).distance(eye) < NEAR + 14.0);
        let middle = |c: IVec2| (c.as_vec2() + 0.5) * CELL;
        self.cells.retain(|c| middle(*c).distance(eye) < NEAR + 14.0);
        let round = (-4..=4).flat_map(|x| (-4..=4).map(move |z| here + IVec2::new(x, z)));
        let mut cells: Vec<IVec2> = round.filter(|c| middle(*c).distance(eye) < NEAR && !self.cells.contains(c)).collect();
        // The near ones first. A cell comes with all of its people or, for now, not at all.
        cells.sort_by(|a, b| middle(*a).distance_squared(eye).total_cmp(&middle(*b).distance_squared(eye)));
        let mut new = Vec::new();
        for cell in cells {
            new.clear();
            dwellers(cell, s.night(), s, &mut new);
            let fit = |kind: Kind, most: usize| self.all.iter().chain(&new).filter(|l| l.kind == kind).count() <= most;
            if fit(Crab, CRABS) && fit(Starfish, STARS) {
                self.cells.push(cell);
                self.all.append(&mut new);
            }
        }
    }
    pub fn nearest(&self, p: Vec3) -> Option<&Loner> {
        self.all.iter().min_by(|a, b| a.at.distance_squared(p).total_cmp(&b.at.distance_squared(p)))
    }
}
