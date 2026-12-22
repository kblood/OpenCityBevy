//! The bird book: a page for each kind, filled by looking at a bird for long enough or by taking its picture.

use crate::kinds::Kind;
use glam::Vec3;
use oc_city::collide::World;
use serde::{Deserialize, Serialize};

pub struct Page {
    /// The name of the kind, or of one of the birds that other systems have.
    pub id: &'static str,
    pub place: &'static str,
    pub note: &'static str,
}
const fn page(id: &'static str, place: &'static str, note: &'static str) -> Page {
    Page { id, place, note }
}

pub const PAGES: [Page; 23] = [
    page("sparrow", "Trees, wires and wherever somebody eats", "Lives on crumbs and other people's business"),
    page("cardinal", "In round trees, alone or in twos", "Red all over. Thinks nobody can see it"),
    page("jay", "In round trees and on lamps", "Blue, loud, and right about everything"),
    page("starling", "Roof edges; at sunset thousands, or it feels so", "Turns with all the others. Nobody knows who begins"),
    page("crow", "Roofs, and any bin with something in it", "Opens bins. Remembers who closed them"),
    page("hawk", "High and alone: a lamp, a roof, a treetop", "Where the crows shout, look one roof higher"),
    page("owl", "Asleep in a round tree by day, awake there by night", "Asks one question all night and waits for no answer"),
    page("parrot", "The slim trees in the north-east. One hears them first", "Escaped once. Has told everybody how"),
    page("hummingbird", "At the flower tubs beside the benches", "Stands still faster than others fly"),
    page("bat", "Round street lamps after sunset", "Not a bird. Marten made a page for it all the same"),
    page("duck", "The lake", "Knows exactly who has oats"),
    page("swan", "The lake, in twos", "White, silent and easily offended"),
    page("heron", "The banks of the lake", "Stands there until the fish forgets it"),
    page("cormorant", "On the mole and the piles of the harbour", "Hangs its wings out to dry like a coat"),
    page("osprey", "Over the bay near the harbour", "Two throws out of three are fish"),
    page("pelican", "The harbour", "Carries its shopping in its face"),
    page("gull", "The harbour and the beach", "Your lunch is a suggestion"),
    page("sandpiper", "Where the waves run out on the beach", "Has run from every wave so far"),
    page("spoonbill", "Shallow water in the wetland", "Pink from what it eats. It eats with a spoon"),
    page("egret", "Shallow water in the wetland", "Perfectly white in all that mud. It will not say how"),
    page("vulture", "Circling high over the open country", "Patient. Waves at nobody"),
    page("goose", "High up, in a V, morning and late afternoon", "The one in front knows the way, or says so"),
    page("pigeon", "Every pavement", "Turn a page. It is still a pigeon"),
];

pub fn page_of(id: &str) -> Option<usize> {
    PAGES.iter().position(|p| p.id == id)
}
/// A duckling is a small duck, and has no page of its own.
pub fn page_of_kind(kind: Kind) -> Option<usize> {
    page_of(if kind == Kind::Duckling { "duck" } else { kind.name() })
}
/// How near one has to be to tell what it is.
fn known(page: usize) -> f32 {
    match PAGES[page].id {
        "pigeon" => 18.0,
        "gull" => 50.0,
        "pelican" | "heron" => 75.0,
        id => Kind::named(id).map_or(30.0, |k| k.facts().known),
    }
}

/// So long one has to look, in seconds.
const LOOK: f32 = 1.3;
/// For a new page, for the first picture of a kind, for ten pages and for all of them.
pub const PAGE_PAY: i64 = 15;
pub const PICTURE_PAY: i64 = 15;
pub const TEN_PAY: i64 = 100;
pub const ALL_PAY: i64 = 600;
/// A picture of a flock is a picture of so many kinds at most.
const IN_A_PICTURE: usize = 3;

/// One bit for each page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ticks(pub u32);
impl Ticks {
    pub fn has(self, page: usize) -> bool {
        self.0 >> page & 1 == 1
    }
    /// Says whether it is new.
    fn add(&mut self, page: usize) -> bool {
        let new = !self.has(page);
        self.0 |= 1 << page;
        new
    }
    pub fn count(self) -> usize {
        self.0.count_ones() as usize
    }
    fn ids(self) -> Vec<String> {
        (0..PAGES.len()).filter(|i| self.has(*i)).map(|i| PAGES[i].id.to_string()).collect()
    }
    fn of(ids: &[String]) -> Ticks {
        Ticks(ids.iter().filter_map(|id| page_of(id)).fold(0, |all, i| all | 1 << i))
    }
}

/// What a save keeps of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeptBook {
    seen: Vec<String>,
    pictures: Vec<String>,
    paid: (usize, usize),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Book {
    pub seen: Ticks,
    pub pictures: Ticks,
    /// How many pages and pictures have been paid for.
    paid: (usize, usize),
    /// Which page is looked at, and for how long.
    gaze: (usize, f32),
}

/// Somebody looks.
#[derive(Clone, Copy, Debug)]
pub struct Gaze {
    pub eye: Vec3,
    pub forward: Vec3,
}
impl Gaze {
    /// How far a bird is and how far off the middle, in radians; nothing when it is behind.
    fn at(&self, bird: Vec3) -> Option<(f32, f32)> {
        let to = bird - self.eye;
        let far = to.length().max(0.01);
        let along = to.dot(self.forward) / far;
        (along > 0.0).then(|| (far, along.min(1.0).acos()))
    }
    fn clear(&self, solids: &World, bird: Vec3) -> bool {
        let to = bird - self.eye;
        let far = to.length();
        // What it sits on does not count.
        far < 1.0 || solids.sweep(self.eye, to / far, far, 0.02) > far - 0.8
    }
}

impl Book {
    pub fn load(kept: &KeptBook) -> Book {
        Book { seen: Ticks::of(&kept.seen), pictures: Ticks::of(&kept.pictures), paid: kept.paid, gaze: (0, 0.0) }
    }
    pub fn kept(&self) -> KeptBook {
        KeptBook { seen: self.seen.ids(), pictures: self.pictures.ids(), paid: self.paid }
    }

    /// Looks for so many seconds. Gives the page that has just been filled. Costs one ray at most.
    pub fn watch(&mut self, gaze: &Gaze, solids: &World, birds: impl Iterator<Item = (usize, Vec3)>, dt: f32) -> Option<usize> {
        let new = birds.filter(|(page, _)| !self.seen.has(*page));
        let looked = new.filter_map(|(page, at)| {
            let (far, off) = gaze.at(at)?;
            // Near ones need not be in the very middle.
            // Whoever looks at one bird goes on with it, though another one flits past.
            let rank = if page == self.gaze.0 && self.gaze.1 > 0.0 { off * 0.5 } else { off };
            (far < known(page) && off < 0.09 + 0.9 / far).then_some((page, at, rank))
        });
        // A bird that hops behind a branch for a moment is still the same bird.
        let faded = (self.gaze.1 - 0.5 * dt).max(0.0);
        let Some((page, at, _)) = looked.min_by(|a, b| a.2.total_cmp(&b.2)) else {
            self.gaze.1 = faded;
            return None;
        };
        if !gaze.clear(solids, at) {
            self.gaze.1 = faded;
            return None;
        }
        if self.gaze.0 != page {
            self.gaze = (page, 0.0);
        }
        self.gaze.1 += dt;
        (self.gaze.1 >= LOOK && self.seen.add(page)).then_some(page)
    }

    /// A picture: whatever is in it and large enough. Gives the pages it is new for.
    pub fn picture(&mut self, gaze: &Gaze, fov: f32, solids: &World, birds: impl Iterator<Item = (usize, Vec3)>) -> Vec<usize> {
        // A narrower picture reaches farther.
        let zoom = (1.0 / fov.max(0.1)).clamp(1.0, 5.0);
        let mut found: Vec<(f32, usize, Vec3)> = birds
            .filter(|(page, _)| !self.pictures.has(*page))
            .filter_map(|(page, at)| {
                let (far, off) = gaze.at(at)?;
                (far < known(page) * zoom && off < fov * 0.5).then_some((off, page, at))
            })
            .collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut new = Vec::new();
        // A few rays, in the one frame in which somebody takes a picture.
        for (_, page, at) in found.into_iter().take(24) {
            if new.len() < IN_A_PICTURE && !new.contains(&page) && gaze.clear(solids, at) {
                self.seen.add(page);
                self.pictures.add(page);
                new.push(page);
            }
        }
        new
    }

    /// What the birdwatcher owes for it by now, and pays only once.
    pub fn settle(&mut self) -> i64 {
        let (seen, pictures) = (self.seen.count(), self.pictures.count());
        let before = self.paid;
        self.paid = (seen.max(before.0), pictures.max(before.1));
        let step = |at: usize, pay: i64| if before.0 < at && seen >= at { pay } else { 0 };
        seen.saturating_sub(before.0) as i64 * PAGE_PAY
            + pictures.saturating_sub(before.1) as i64 * PICTURE_PAY
            + step(10, TEN_PAY)
            + step(PAGES.len(), ALL_PAY)
    }

    /// The next page that is still empty, going on from a number.
    pub fn missing(&self, from: usize) -> Option<usize> {
        (0..PAGES.len()).map(|i| (from + i) % PAGES.len()).find(|p| !self.seen.has(*p))
    }

    pub fn title(&self) -> String {
        format!("BIRD BOOK  {} of {}", self.seen.count(), PAGES.len())
    }
}
