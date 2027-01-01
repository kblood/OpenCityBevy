//! The games at the tables: four in a row, pairs, and the highest card, against somebody across the table.

use crate::{Chance, pool::Side};
use glam::{Vec2, Vec3, vec3};

pub const COLUMNS: usize = 7;
pub const ROWS: usize = 6;
/// Metres from one hole of the rack to the next, and how high its lowest edge is over the table.
pub const HOLE: f32 = 0.085;
pub const FOOT: f32 = 0.04;
pub const PAIRS: usize = 9;
/// Cards of the highest card that lie on the table, and how many rounds one must win.
pub const HAND: usize = 5;
pub const ROUNDS: u32 = 2;

fn other(side: Side) -> Side {
    if side == Side::Me { Side::Rival } else { Side::Me }
}

// ---- four in a row ------------------------------------------------------------------------------------------------------

/// Columns of discs, from below.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Four(pub [[Option<Side>; ROWS]; COLUMNS]);
impl Four {
    pub fn free(&self, column: usize) -> Option<usize> {
        self.0[column].iter().position(Option::is_none)
    }
    pub fn put(&mut self, column: usize, side: Side) -> Option<usize> {
        let row = self.free(column)?;
        self.0[column][row] = Some(side);
        Some(row)
    }
    fn windows() -> impl Iterator<Item = [(usize, usize); 4]> {
        const WAYS: [(i32, i32); 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];
        (0..COLUMNS as i32).flat_map(move |c| {
            (0..ROWS as i32).flat_map(move |r| {
                WAYS.into_iter().filter_map(move |(x, y)| {
                    let (c3, r3) = (c + 3 * x, r + 3 * y);
                    let fits = c3 < COLUMNS as i32 && (0..ROWS as i32).contains(&r3);
                    fits.then(|| [0, 1, 2, 3].map(|k| ((c + k * x) as usize, (r + k * y) as usize)))
                })
            })
        })
    }
    /// Four of one side beside each other.
    pub fn line(&self) -> Option<(Side, [(usize, usize); 4])> {
        Four::windows().find_map(|w| {
            let first = self.0[w[0].0][w[0].1]?;
            w.iter().all(|(c, r)| self.0[*c][*r] == Some(first)).then_some((first, w))
        })
    }
    pub fn full(&self) -> bool {
        (0..COLUMNS).all(|c| self.free(c).is_none())
    }
    /// How good it looks for a side: what it has in places where four still fit, less what the other has.
    fn looks(&self, side: Side) -> i32 {
        const WORTH: [i32; 5] = [0, 1, 5, 25, 10_000];
        Four::windows()
            .map(|w| {
                let of = |s: Side| w.iter().filter(|(c, r)| self.0[*c][*r] == Some(s)).count();
                match (of(side), of(other(side))) {
                    (n, 0) => WORTH[n],
                    (0, n) => -WORTH[n],
                    _ => 0,
                }
            })
            .sum()
    }
    /// How good it is for a side whose turn it is, looking so many turns ahead.
    fn value(&mut self, side: Side, ahead: u32, mut low: i32, high: i32) -> i32 {
        if let Some((winner, _)) = self.line() {
            // Sooner is better.
            let far = 100_000 + ahead as i32;
            return if winner == side { far } else { -far };
        }
        if ahead == 0 || self.full() {
            return self.looks(side);
        }
        for column in [3, 2, 4, 1, 5, 0, 6] {
            let Some(row) = self.put(column, side) else { continue };
            let v = -self.value(other(side), ahead - 1, -high, -low);
            self.0[column][row] = None;
            low = low.max(v);
            if low >= high {
                break;
            }
        }
        low
    }
    /// The best column for a side, looking so many turns ahead.
    pub fn think(&self, side: Side, ahead: u32) -> usize {
        let mut board = self.clone();
        let mut best = (i32::MIN, 3);
        for column in [3, 2, 4, 1, 5, 0, 6] {
            let Some(row) = board.put(column, side) else { continue };
            let v = -board.value(other(side), ahead, -1_000_000, 1_000_000);
            board.0[column][row] = None;
            if v > best.0 {
                best = (v, column);
            }
        }
        best.1
    }
}

// ---- cards --------------------------------------------------------------------------------------------------------------

/// A card of the 52: thirteen of each suit, the ace last.
pub fn rank(card: u8) -> u8 {
    card % 13 + 2
}
pub fn suit(card: u8) -> u8 {
    card / 13 % 4
}
/// Different cards from one pack.
fn deal(chance: &mut Chance, n: usize) -> Vec<u8> {
    let mut pack: Vec<u8> = (0..52).collect();
    shuffle(&mut pack, chance);
    pack.truncate(n);
    pack
}
fn shuffle(cards: &mut [u8], chance: &mut Chance) {
    for i in (1..cards.len()).rev() {
        cards.swap(i, (chance.unit() * (i + 1) as f32) as usize);
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    pub face: u8,
    pub open: bool,
    /// How far it is turned over, from 0 on its face to 1.
    pub turned: f32,
    /// Who took it.
    pub taken: Option<Side>,
    /// The rival remembers it.
    known: bool,
}
impl Card {
    fn new(face: u8) -> Card {
        Card { face, open: false, turned: 0.0, taken: None, known: false }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Four,
    Pairs,
    High,
}
pub const KINDS: [Kind; 3] = [Kind::Four, Kind::Pairs, Kind::High];

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    /// A disc fell, or a card was turned: which column or card.
    Put(Side, usize),
    /// Two alike, or a round won; it is still their turn after a pair.
    Good(Side),
    /// Two that are not alike, or two cards as high as each other.
    Nothing,
    Turn(Side),
    Over(Option<Side>),
}

/// A game at a table.
#[derive(Clone, Debug)]
pub struct Table {
    pub kind: Kind,
    pub four: Four,
    /// The discs in the order they were put: the column, the row and the seconds since.
    pub discs: Vec<(Side, usize, usize, f32)>,
    pub cards: Vec<Card>,
    /// What lies open this turn; for the highest card the player's and the rival's.
    pub shown: Vec<usize>,
    /// Pairs taken or rounds won.
    pub won: [u32; 2],
    pub turn: Side,
    /// Who drew first in this round.
    first: Side,
    /// None: nobody has won.
    pub over: Option<Option<Side>>,
    wait: f32,
    skill: f32,
}
impl Table {
    /// `skill` is 0 to 1. The player begins.
    pub fn new(kind: Kind, skill: f32, chance: &mut Chance) -> Table {
        let cards = match kind {
            Kind::Four => Vec::new(),
            Kind::Pairs => {
                let one = deal(chance, PAIRS);
                let mut two = [one.clone(), one].concat();
                shuffle(&mut two, chance);
                two.into_iter().map(Card::new).collect()
            }
            Kind::High => deal(chance, HAND).into_iter().map(Card::new).collect(),
        };
        Table {
            kind,
            four: Four::default(),
            discs: Vec::with_capacity(COLUMNS * ROWS),
            cards,
            shown: Vec::with_capacity(2),
            won: [0; 2],
            turn: Side::Me,
            first: Side::Me,
            over: None,
            wait: 0.5,
            skill,
        }
    }
    pub fn ready(&self) -> bool {
        self.over.is_none() && self.wait <= 0.0 && self.shown.len() < 2
    }
    /// How many columns or cards there are to choose from, taken or not.
    pub fn places(&self) -> usize {
        if self.kind == Kind::Four { COLUMNS } else { self.cards.len() }
    }
    pub fn can(&self, i: usize) -> bool {
        match self.kind {
            Kind::Four => i < COLUMNS && self.four.free(i).is_some(),
            _ => self.cards.get(i).is_some_and(|c| !c.open && c.taken.is_none()),
        }
    }
    /// Where a place is, from the middle of the table's top: right, up, and towards the player.
    pub fn at(&self, i: usize) -> Vec3 {
        match self.kind {
            Kind::Four => vec3((i as f32 - 3.0) * HOLE, FOOT + (ROWS as f32 + 0.6) * HOLE, 0.0),
            Kind::Pairs => vec3(((i % 6) as f32 - 2.5) * 0.135, 0.0, ((i / 6) as f32 - 1.0) * 0.185),
            Kind::High => vec3((i as f32 - 2.0) * 0.15, 0.0, 0.0),
        }
    }
    pub fn hole(column: usize, row: usize) -> Vec3 {
        vec3((column as f32 - 3.0) * HOLE, FOOT + (row as f32 + 0.5) * HOLE, 0.0)
    }
    /// The place nearest to a point of the table that can still be chosen.
    pub fn nearest(&self, p: Vec2) -> Option<usize> {
        let far = |i: &usize| {
            let at = self.at(*i);
            // Every height is over the same column.
            Vec2::new(at.x - p.x, if self.kind == Kind::Four { 0.0 } else { at.z - p.y }).length()
        };
        (0..self.places()).filter(|i| self.can(*i)).min_by(|a, b| far(a).total_cmp(&far(b)))
    }
    /// Where a place lies on the table, as the pointer sees it: right, and towards the player.
    pub fn spot(&self, i: usize) -> Vec2 {
        let at = self.at(i);
        Vec2::new(at.x, at.z)
    }
    /// The place that can still be chosen and lies next in direction `dir` (right, left, away or towards the player) from place
    /// `from`: straight on counts most, and a place off to the side only when nothing lies straight that way.
    pub fn beside(&self, from: usize, dir: Vec2) -> Option<usize> {
        let dir = dir.normalize_or_zero();
        let start = self.spot(from);
        let score = |i: usize| {
            let d = self.spot(i) - start;
            let along = d.dot(dir);
            (along, along + 2.0 * (d - dir * along).length())
        };
        (0..self.places()).filter(|i| *i != from && self.can(*i) && score(*i).0 > 1e-3).min_by(|a, b| score(*a).1.total_cmp(&score(*b).1))
    }

    /// Whoever's turn it is chooses a column or a card.
    pub fn choose(&mut self, i: usize, chance: &mut Chance, news: &mut Vec<News>) -> bool {
        if !self.ready() || !self.can(i) {
            return false;
        }
        news.push(News::Put(self.turn, i));
        if self.kind == Kind::Four {
            let row = self.four.put(i, self.turn).unwrap_or(0);
            self.discs.push((self.turn, i, row, 0.0));
            self.wait = 0.75;
            return true;
        }
        let keeps = chance.unit() < 0.3 + 0.65 * self.skill;
        let card = &mut self.cards[i];
        (card.open, card.known) = (true, card.known || keeps);
        self.shown.push(i);
        self.wait = if self.shown.len() == 2 { 1.5 } else { 0.5 };
        if self.kind == Kind::High && self.shown.len() == 1 {
            self.turn = other(self.turn);
            news.push(News::Turn(self.turn));
        }
        true
    }
    /// What the rival would choose.
    pub fn think(&self, chance: &mut Chance) -> Option<usize> {
        let free: Vec<usize> = (0..self.places()).filter(|i| self.can(*i)).collect();
        let any = |of: &[usize], chance: &mut Chance| of.get((chance.unit() * of.len() as f32) as usize).copied();
        match self.kind {
            // A bad player does not always look.
            Kind::Four if chance.unit() > 0.6 + 0.4 * self.skill => any(&free, chance),
            Kind::Four => Some(self.four.think(Side::Rival, 1 + (self.skill * 3.9) as u32)),
            Kind::High => any(&free, chance),
            Kind::Pairs => {
                let face = |i: usize| self.cards[i].face;
                let known: Vec<usize> = free.iter().copied().filter(|i| self.cards[*i].known).collect();
                let sure = match self.shown.first() {
                    Some(open) => known.iter().copied().find(|i| face(*i) == face(*open)),
                    None => known.iter().copied().find(|i| known.iter().any(|j| j != i && face(*i) == face(*j))),
                };
                let new: Vec<usize> = free.iter().copied().filter(|i| !self.cards[*i].known).collect();
                sure.or_else(|| any(&new, chance)).or_else(|| any(&free, chance))
            }
        }
    }

    pub fn step(&mut self, dt: f32, chance: &mut Chance, news: &mut Vec<News>) {
        for d in &mut self.discs {
            d.3 += dt;
        }
        for c in &mut self.cards {
            let to = f32::from(c.open);
            c.turned += (to - c.turned).clamp(-4.0 * dt, 4.0 * dt);
        }
        let waited = self.wait > 0.0;
        self.wait -= dt;
        if self.over.is_some() || !waited || self.wait > 0.0 {
            return;
        }
        let was = self.turn;
        match (self.kind, &self.shown[..]) {
            (Kind::Four, _) if self.discs.is_empty() => return,
            (Kind::Four, _) => {
                self.over = match self.four.line() {
                    Some((winner, _)) => Some(Some(winner)),
                    None => self.four.full().then_some(None),
                };
                self.turn = other(was);
            }
            (Kind::Pairs, &[a, b]) => {
                let alike = self.cards[a].face == self.cards[b].face;
                for i in [a, b] {
                    self.cards[i].taken = alike.then_some(was);
                    self.cards[i].open = alike;
                }
                if alike {
                    self.won[was as usize] += 1;
                    news.push(News::Good(was));
                } else {
                    self.turn = other(was);
                    news.push(News::Nothing);
                }
                self.shown.clear();
                if self.won.iter().sum::<u32>() as usize == PAIRS {
                    let [me, rival] = self.won;
                    self.over = Some(Some(if me > rival { Side::Me } else { Side::Rival }));
                }
                self.wait = 0.4;
            }
            (Kind::High, &[a, b]) => {
                let (x, y) = (rank(self.cards[a].face), rank(self.cards[b].face));
                if x == y {
                    news.push(News::Nothing);
                } else {
                    let winner = if x > y { self.first } else { other(self.first) };
                    self.won[winner as usize] += 1;
                    news.push(News::Good(winner));
                    self.over = (self.won[winner as usize] == ROUNDS).then_some(Some(winner));
                }
                if self.over.is_none() {
                    self.first = other(self.first);
                    self.turn = self.first;
                    self.cards = deal(chance, HAND).into_iter().map(Card::new).collect();
                    self.shown.clear();
                    self.wait = 0.8;
                }
            }
            _ => return,
        }
        match self.over {
            Some(end) => news.push(News::Over(end)),
            None if self.turn != was || self.kind == Kind::High => news.push(News::Turn(self.turn)),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 30.0;

    /// The keys only ever move the pointer from place to place: every place must be reachable from every other.
    #[test]
    fn every_place_is_reached_from_any_other_by_the_keys() {
        let mut chance = Chance(7);
        for kind in KINDS {
            let table = Table::new(kind, 0.5, &mut chance);
            let n = table.places();
            for start in 0..n {
                let mut seen = vec![false; n];
                seen[start] = true;
                let mut queue = vec![start];
                while let Some(from) = queue.pop() {
                    for dir in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                        if let Some(next) = table.beside(from, dir).filter(|next| !seen[*next]) {
                            seen[next] = true;
                            queue.push(next);
                        }
                    }
                }
                assert!(seen.iter().all(|s| *s), "{kind:?}: from {start} the keys reach only {seen:?}");
            }
        }
    }

    #[test]
    fn four_beside_each_other_are_seen_every_way() {
        assert_eq!(Four::windows().count(), 69);
        for (moves, wins) in [
            (&[0, 1, 0, 1, 0, 1, 0][..], true),
            (&[0, 0, 1, 1, 2, 2, 3], true),
            (&[0, 1, 1, 2, 2, 3, 2, 3, 3, 6, 3], true),
            (&[0, 1, 2, 3], false),
        ] {
            let (mut b, mut side) = (Four::default(), Side::Me);
            for m in moves {
                assert!(b.line().is_none());
                b.put(*m, side).unwrap();
                side = other(side);
            }
            assert_eq!(b.line().map(|l| l.0), wins.then_some(Side::Me));
        }
        // It wins where it can, and stands in the way where it must.
        let mut b = Four::default();
        (0..3).for_each(|c| _ = b.put(c, Side::Me));
        assert_eq!((b.think(Side::Rival, 1), b.think(Side::Me, 1)), (3, 3));
        (0..3).for_each(|_| _ = b.put(6, Side::Rival));
        assert_eq!(b.think(Side::Rival, 1), 6);
    }

    /// Both sides play by themselves; gives who won.
    fn game(kind: Kind, skills: [f32; 2], seed: u64) -> Option<Side> {
        let mut chance = Chance(seed);
        let (mut t, mut news) = (Table::new(kind, 0.0, &mut chance), Vec::new());
        for _ in 0..30 * 900 {
            if let Some(end) = t.over {
                assert_eq!(news.last(), Some(&News::Over(end)));
                assert!(!t.ready());
                return end;
            }
            t.skill = skills[t.turn as usize];
            if t.ready() {
                // The hand at the table thinks for the rival; for the player the sides change.
                let choice = match (kind, t.turn) {
                    (Kind::Four, Side::Me) if chance.unit() < 0.6 + 0.4 * t.skill => {
                        Some(t.four.think(Side::Me, 1 + (t.skill * 3.9) as u32))
                    }
                    (Kind::Four, Side::Me) => t.nearest(Vec2::new(chance.unit() - 0.5, 0.0)),
                    _ => t.think(&mut chance),
                };
                assert!(t.choose(choice.expect("something is left"), &mut chance, &mut news));
            }
            t.step(DT, &mut chance, &mut news);
        }
        panic!("{kind:?} never ends")
    }

    #[test]
    fn every_game_ends_and_the_better_one_wins_more_often() {
        let wins = |kind: Kind, skills: [f32; 2], n: u64| (0..n).filter(|s| game(kind, skills, *s) == Some(Side::Me)).count();
        let (good, bad) = (wins(Kind::Four, [0.6, 0.0], 30), wins(Kind::Four, [0.0, 0.6], 30));
        assert!(good >= 22 && bad <= 12, "{good} and {bad}");
        // Whatever is chosen, a card is as good as another.
        let even = wins(Kind::High, [0.0; 2], 400);
        assert!((150..250).contains(&even), "{even}");
    }

    #[test]
    fn pairs_go_on_as_long_as_one_finds_them() {
        let mut chance = Chance(4);
        let (mut t, mut news) = (Table::new(Kind::Pairs, 1.0, &mut chance), Vec::new());
        let two = |t: &Table, alike: bool| {
            let left: Vec<usize> = (0..18).filter(|i| t.can(*i)).collect();
            let b = left[1..].iter().copied().find(|b| (t.cards[*b].face == t.cards[left[0]].face) == alike).unwrap();
            [left[0], b]
        };
        let turn = |t: &mut Table, chosen: [usize; 2], chance: &mut Chance, news: &mut Vec<News>| {
            for i in chosen {
                while !t.ready() {
                    t.step(DT, chance, news);
                }
                assert!(t.choose(i, chance, news) && !t.can(i) && !t.choose(i, chance, news));
            }
            (0..60).for_each(|_| t.step(DT, chance, news));
        };
        let chosen = two(&t, true);
        turn(&mut t, chosen, &mut chance, &mut news);
        assert_eq!((t.won, t.turn, t.can(chosen[0])), ([1, 0], Side::Me, false));
        let chosen = two(&t, false);
        turn(&mut t, chosen, &mut chance, &mut news);
        assert_eq!((t.won, t.turn, t.can(chosen[0])), ([1, 0], Side::Rival, true));
        assert!(t.cards[chosen[0]].turned == 0.0 && news.contains(&News::Nothing));
        // The nearest one is chosen, but never one that is gone.
        for i in (0..18).filter(|i| t.can(*i)) {
            assert_eq!(t.nearest(Vec2::new(t.at(i).x + 0.02, t.at(i).z - 0.02)), Some(i));
        }
        for seed in 0..12 {
            assert!(game(Kind::Pairs, [0.5; 2], seed).is_some());
        }
    }
}
