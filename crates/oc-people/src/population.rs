//! How many people are about, and where they appear and vanish: never where the player can see it.

use crate::{
    crowd::Crowd,
    mind::{Deed, Doing, Id, Luck, Mind, Scene, WET},
    streets::{Streets, WIDEST, in_solid, yaw_of},
    temper::{Sort, is_night, jogging, out_walking, playtime, seen},
    trouble::Trouble,
};
pub(crate) use far::OUT;
pub use far::SEEN;
use glam::{Vec2, Vec3};
use oc_city::collide::World;
use oc_contract::{spread, watchers};

mod far;

/// People round the player on a dry noon downtown, as far as [`GONE`]. Beyond that there are fewer.
pub const FULL: f32 = 110.0;
/// The same for the low, the middle and the high quality.
pub const LEVELS: [f32; 3] = [60.0, FULL, 150.0];
/// The near ring: people appear this far off. Whoever is no farther than [`GONE`] counts as near.
const RING: (f32, f32) = (30.0, 95.0);
pub(crate) const GONE: f32 = 110.0;
/// Nobody goes so near a friend, whatever stands between: their camera looks over and round what their body cannot.
const BY_A_FRIEND: f32 = 90.0;
/// After a jump across the city there is no time to walk in from afar.
const FILL: f32 = 12.0;
const BODIES: usize = 8;
/// A body goes after so many seconds, when nobody looks. An ambulance may need over two minutes to it.
const LAIN: f64 = 180.0;
/// Nobody appears this near to trouble, and with some this near to the player only half as many people are about.
const SHY: f32 = 15.0;
const UNEASY: f32 = 25.0;
/// Seconds until an empty street is full again.
const RETURN: f32 = 60.0;
/// Seconds until the next musician comes.
const BREAK: f64 = 60.0;

/// The camera.
#[derive(Clone, Copy, Debug, Default)]
pub struct Eye {
    pub at: Vec3,
    pub forward: Vec3,
}
impl Eye {
    /// Behind the camera, behind something solid, or too far off to tell.
    pub fn misses(&self, solids: &World, p: Vec2, y: f32) -> bool {
        let to = Vec3::new(p.x, y, p.y) - self.at;
        let flat = Vec2::new(to.x, to.z);
        if flat.length() > SEEN {
            return true;
        }
        let ahead = Vec2::new(self.forward.x, self.forward.z).normalize_or_zero();
        if flat.length() > 4.0 && flat.normalize().dot(ahead) < 0.4 {
            return true;
        }
        [0.9, 1.7].into_iter().all(|height| {
            let to = to + Vec3::Y * height;
            let length = to.length().max(0.01);
            solids.sweep(self.at, to / length, length, 0.0) < length - 0.4
        })
    }
}

pub fn wanted(streets: &Streets, at: Vec2, hour: f32, rain: f32) -> usize {
    (FULL * streets.busy(at) * out_walking(hour, rain)).round() as usize
}
/// Out to rob somebody.
pub fn criminals(hour: f32, crowd: usize) -> usize {
    if crowd < 20 {
        0
    } else if is_night(hour) {
        3
    } else {
        2
    }
}

/// Somebody new for the street.
#[derive(Clone, Copy, Debug)]
pub struct Birth {
    pub seed: u32,
    pub criminal: bool,
    pub at: Vec2,
    pub y: f32,
    pub yaw: f32,
    pub link: u32,
    pub jogs: bool,
    /// Plays at this stage.
    pub plays: Option<u16>,
}

pub struct Population {
    /// How many are about where and when it is fullest: one of [`LEVELS`].
    pub full: f32,
    /// Where the other players are, when friends play together. Alone none.
    pub friends: Vec<Vec3>,
    /// Those of them whose surroundings overlap with ours, which makes one group. Alone or apart none.
    pub mates: Vec<Vec3>,
    /// Which way the cameras of the mates look.
    pub looks: Vec<f32>,
    /// Another of the group is its master: nobody is made here, and nobody goes for being one too many.
    pub follows: bool,
    /// Passers-by near the group whom other machines keep. They are part of the crowd all the same.
    pub theirs: Vec<Vec2>,
    /// Who was taken away within [`GONE`] of a friend, and why: for the log.
    pub told: Vec<String>,
    luck: Luck,
    next: f64,
    /// Fill the street at once until then.
    fill: f64,
    last: Option<Vec2>,
    /// Pavements within the ring, and where the player was when they were listed.
    around: Vec<u32>,
    /// The same for the far band.
    afar: Vec<u32>,
    /// The ring that newcomers are placed in.
    band: (f32, f32),
    listed: Option<Vec2>,
    /// The share of the usual people that are about: it falls at once with trouble, and rises slowly when that is over.
    share: f32,
    shared: f64,
    music_at: f64,
}
impl Population {
    pub fn new(seed: u64) -> Population {
        Population {
            full: FULL,
            friends: Vec::new(),
            mates: Vec::new(),
            looks: Vec::new(),
            follows: false,
            theirs: Vec::new(),
            told: Vec::new(),
            luck: Luck(seed),
            next: 0.0,
            fill: 0.0,
            last: None,
            around: Vec::new(),
            afar: Vec::new(),
            band: RING,
            listed: None,
            share: 1.0,
            shared: 0.0,
            music_at: 0.0,
        }
    }

    /// Metres from `at` to the nearest of the group: the own player at `me`, or a mate.
    fn away(&self, me: Vec2, at: Vec2) -> f32 {
        self.mates.iter().fold(me.distance(at), |d, m| d.min(Vec2::new(m.x, m.z).distance(at)))
    }

    /// Might a mate's camera see somebody appear or go there?
    fn a_mate_sees(&self, solids: &World, at: Vec2, y: f32) -> bool {
        let head = Vec3::new(at.x, y + 1.4, at.y);
        watchers(&self.mates, &self.looks, at).any(|eye| solids.is_clear(eye, head, |_| false))
    }

    /// Takes the far ones out (as [`Deed::Leaves`]) and names newcomers. The host makes them and adds their minds.
    pub fn step(&mut self, crowd: &mut Crowd, s: &Scene, streets: &Streets, eye: &Eye) -> Vec<Birth> {
        let centre = s.player.at;
        if self.last.is_none_or(|last| last.distance(centre) > 50.0) {
            (self.fill, self.next, self.music_at) = (s.now + 1.5, s.now, s.now);
        }
        self.last = Some(centre);
        if s.now < self.next {
            return Vec::new();
        }
        let filling = s.now < self.fill;
        self.next = s.now + if filling { 0.05 } else { 0.5 };
        self.list(streets, centre);
        let target = self.open(streets, centre, &crowd.trouble);
        let risen = self.share + (s.now - self.shared) as f32 / RETURN;
        (self.share, self.shared) = (if filling { target } else { target.min(risen) }, s.now);
        let usual = wanted(streets, centre, s.hour, s.rain) as f32 * self.share * spread(centre, &self.mates, RING.1);
        let want = (usual * self.full / FULL).round() as usize;
        self.leave(crowd, s, eye, want);

        // Who is far off, or was left beside a friend, does not fill this street.
        let here = |at: Vec2| self.away(centre, at) <= GONE;
        let alive = |criminal: bool| crowd.minds.iter().filter(|m| m.criminal == criminal && !m.dead() && here(m.at)).count();
        let walkers = alive(false) + self.theirs.iter().filter(|&&p| here(p)).count();
        let robbers = alive(true);
        let beyond = self.beyond(crowd, centre);
        if self.follows {
            return Vec::new();
        }
        let short = want.saturating_sub(walkers).min(if filling { 14 } else { 4 });
        let rogue = robbers < criminals(s.hour, usual.round() as usize);
        let mut births: Vec<Birth> = self.musician(crowd, s, streets, eye, filling).into_iter().collect();
        for i in 0..short + usize::from(rogue) {
            if let Some(b) = self.place(crowd, s, streets, eye, filling, &births) {
                let criminal = i >= short;
                births.push(Birth { criminal, jogs: b.jogs && !criminal, ..b });
            }
        }
        self.fill_afar((far::wanted(want), beyond), (crowd, s, streets, eye), filling, &mut births);
        births
    }

    /// How many walk in the far band.
    fn beyond(&self, crowd: &Crowd, centre: Vec2) -> usize {
        let there = |at: Vec2| (GONE..=OUT).contains(&self.away(centre, at));
        let mine = crowd.minds.iter().filter(|m| !m.criminal && !m.dead() && there(m.at)).count();
        mine + self.theirs.iter().filter(|&&p| there(p)).count()
    }

    fn leave(&mut self, crowd: &mut Crowd, s: &Scene, eye: &Eye, want: usize) {
        let mut gone: Vec<Id> = Vec::new();
        // A friend has no camera here: they see whoever is near them with nothing in between.
        let friends = &self.friends;
        // A mate's camera sees round and past what their body cannot: near them nobody goes at all.
        let beside_a_mate = |m: &Mind| self.mates.iter().any(|f| Vec2::new(f.x, f.z).distance(m.at) < GONE);
        let watched = |m: &Mind| {
            let head = Vec3::new(m.at.x, m.y + 1.4, m.at.y);
            let near = |f: &&Vec3| Vec2::new(f.x, f.z).distance(m.at) < OUT;
            friends
                .iter()
                .filter(near)
                .any(|f| Vec2::new(f.x, f.z).distance(m.at) < BY_A_FRIEND || s.solids.is_clear(*f + Vec3::Y * 1.6, head, |_| false))
        };
        let watched = |m: &Mind| watched(m) || beside_a_mate(m) || self.a_mate_sees(s.solids, m.at, m.y);
        let hidden = |m: &Mind| eye.misses(s.solids, m.at, m.y) && !watched(m);
        let mut dead: Vec<(f64, Id)> = crowd.minds.iter().filter(|m| m.dead()).map(|m| (m.since, m.id)).collect();
        dead.sort_by(|a, b| a.0.total_cmp(&b.0));
        let old = dead.len().saturating_sub(BODIES);
        for (i, (since, id)) in dead.into_iter().enumerate() {
            let m = crowd.get(id).filter(|m| i < old || s.now - since > LAIN || self.away(s.player.at, m.at) > GONE);
            gone.extend(m.filter(|m| hidden(m)).map(|m| m.id));
        }
        // Two at a time: nobody should turn round and find the street empty.
        let here = |at: Vec2| self.away(s.player.at, at) <= GONE;
        let counted = crowd.minds.iter().filter(|m| !m.dead() && !m.criminal && here(m.at)).count()
            + self.theirs.iter().filter(|&&p| here(p)).count();
        // Only the master says that there are too many.
        let over = |counted: usize, want: usize| if self.follows { 0 } else { counted.saturating_sub(want + want / 10).min(2) };
        let mut surplus = over(counted, want);
        let mut far_surplus = over(self.beyond(crowd, s.player.at), far::wanted(want));
        let mut walking: Vec<&Mind> = crowd.minds.iter().filter(|m| !m.dead()).collect();
        if !friends.is_empty() {
            // The farthest from everybody goes first.
            let away = |m: &Mind| friends.iter().fold(m.at.distance(s.player.at), |d, f| d.min(Vec2::new(f.x, f.z).distance(m.at)));
            walking.sort_by(|a, b| away(b).total_cmp(&away(a)));
        }
        for m in walking {
            let distance = self.away(s.player.at, m.at);
            let pinned = matches!(m.doing, Doing::Call | Doing::HandsUp(_) | Doing::Rob(_) | Doing::Fight(_) | Doing::Down)
                || matches!(m.doing, Doing::Breaks(_) | Doing::GetsIn(_));
            let left = if distance <= GONE { &mut surplus } else { &mut far_surplus };
            let too_many = *left > 0 && !m.criminal && m.plays.is_none() && distance > 40.0;
            let go = if pinned { distance > OUT * 1.1 } else { distance > OUT || m.stuck >= 8 || too_many };
            if go && !watched(m) && (distance > OUT * 1.1 || hidden(m)) {
                gone.push(m.id);
                *left = left.saturating_sub(1);
            }
        }
        for id in gone {
            if let Some(m) = crowd.get(id) {
                let theirs = friends.iter().map(|f| Vec2::new(f.x, f.z).distance(m.at)).fold(f32::MAX, f32::min);
                if theirs <= GONE {
                    let here = m.at.distance(s.player.at);
                    let why = match () {
                        _ if m.dead() => "a body that has lain its time",
                        _ if here > OUT => "too far from this player",
                        _ if m.stuck >= 8 => "stuck",
                        _ => "one too many",
                    };
                    self.told.push(format!("{why}, at {:.0}, {here:.0} m from this player, {theirs:.0} m from a friend", m.at));
                }
            }
            crowd.remove(id);
            crowd.deeds.push(Deed::Leaves { who: id });
        }
    }

    /// The pavements round `centre`, and round the mates when this machine fills for them.
    fn list(&mut self, streets: &Streets, centre: Vec2) {
        let mates: Vec<Vec2> = self.mates.iter().map(|m| Vec2::new(m.x, m.z)).collect();
        // The sum moves when any one of them does.
        let moved = mates.iter().fold(centre, |sum, &m| sum + m);
        if self.listed.is_some_and(|p| p.distance(moved) <= 12.0) {
            return;
        }
        self.listed = Some(moved);
        let reaches = |l: &crate::streets::Link| {
            let near = |p: Vec2| l.point(l.place(p).0.clamp(0.0, l.length), 0.0).distance(p) < RING.1;
            l.crossing.is_none() && l.length > 1.0 && (near(centre) || mates.iter().any(|&m| near(m)))
        };
        let near = streets.links.iter().enumerate().step_by(2).filter(|(_, l)| reaches(l));
        self.around = near.map(|(i, _)| i as u32).collect();
        // Any pavement that has a part in the far band: looked at loosely, [`Population::place`] asks for the exact distance.
        let far = |l: &crate::streets::Link| {
            let within = |p: Vec2| l.point(l.place(p).0.clamp(0.0, l.length), 0.0).distance(p) < SEEN;
            let beyond = |p: Vec2| [0.0, l.length].into_iter().any(|s| l.point(s, 0.0).distance(p) > GONE);
            l.crossing.is_none() && l.length > 1.0 && (within(centre) && beyond(centre))
        };
        let afar = streets.links.iter().enumerate().step_by(2).filter(|(_, l)| far(l));
        self.afar = afar.map(|(i, _)| i as u32).collect();
    }

    /// The share of those pavements that is out of trouble, and half of it with trouble near.
    fn open(&self, streets: &Streets, centre: Vec2, trouble: &Trouble) -> f32 {
        if trouble.places.is_empty() {
            return 1.0;
        }
        let (mut all, mut open) = (0.0, 0.0);
        for l in self.around.iter().map(|&i| streets.link(i)) {
            all += l.length;
            open += if trouble.around(l.point(l.length * 0.5, 0.0), 0.0).is_none() { l.length } else { 0.0 };
        }
        let uneasy = trouble.around(centre, UNEASY).is_some();
        open / f32::max(all, 1.0) * if uneasy { 0.5 } else { 1.0 }
    }

    /// Somebody with a guitar, for a stage nearby that has nobody.
    fn musician(&mut self, crowd: &Crowd, s: &Scene, streets: &Streets, eye: &Eye, filling: bool) -> Option<Birth> {
        if s.now < self.music_at || s.rain >= WET || !playtime(s.hour) {
            return None;
        }
        let nearest = if filling { FILL } else { RING.0 };
        let empty = |i: usize, at: Vec2| {
            (nearest..RING.1).contains(&at.distance(s.player.at))
                && crowd.trouble.around(at, 20.0).is_none()
                && crowd.minds.iter().all(|m| m.plays != Some(i as u16) && m.at.distance(at) > 1.0)
                && s.others.iter().all(|o| o.at.distance(at) > 1.0)
                && (filling || eye.misses(s.solids, at, s.solids.ground(at, 1.0, 0.0)))
        };
        let (i, stage) = streets.stages.iter().enumerate().find(|(i, stage)| empty(*i, stage.at))?;
        self.music_at = s.now + BREAK;
        let (at, link) = (stage.at, streets.nearest(stage.at)?.0);
        let seed = self.somebody(streets.district(at), s.hour);
        let y = s.solids.ground(at, 1.0, 0.0);
        Some(Birth { seed, criminal: false, at, y, yaw: yaw_of(stage.front), link, jogs: false, plays: Some(i as u16) })
    }

    /// Somebody of a sort that goes out there at that hour.
    pub fn somebody(&mut self, district: &str, hour: f32) -> u32 {
        let mut seed = 0;
        for _ in 0..8 {
            seed = (self.luck.unit() * 16_777_216.0) as u32;
            if self.luck.unit() < seen(Sort::of(seed), district, hour) {
                break;
            }
        }
        seed
    }

    fn place(&mut self, crowd: &Crowd, s: &Scene, streets: &Streets, eye: &Eye, filling: bool, births: &[Birth]) -> Option<Birth> {
        let centre = s.player.at;
        if self.around.is_empty() {
            return None;
        }
        // Over a group somebody new goes where there are fewest.
        let emptiest = (!self.mates.is_empty() && self.band == RING).then(|| {
            let about = |p: Vec2| {
                let mine = crowd.minds.iter().filter(|m| !m.dead() && !m.criminal).map(|m| m.at);
                let all = mine.chain(self.theirs.iter().copied()).chain(births.iter().map(|b| b.at));
                all.filter(|at| at.distance(p) < RING.1).count()
            };
            let members = std::iter::once(centre).chain(self.mates.iter().map(|m| Vec2::new(m.x, m.z)));
            members.min_by_key(|&p| about(p)).unwrap_or(centre)
        });
        for turn in 0..48 {
            let pick = (self.luck.unit() * self.around.len() as f32) as usize;
            let id = self.around[pick.min(self.around.len() - 1)] ^ u32::from(self.luck.unit() < 0.5);
            let link = streets.link(id);
            // Long pavements hold more people.
            if self.luck.unit() > link.length / 40.0 {
                continue;
            }
            let along = self.luck.between(0.0, link.length);
            let side = self.luck.between(-1.0, 1.0) * link.half_at(along);
            let ring = if filling && self.band == RING { FILL } else { self.band.0 }..=self.band.1;
            // The clear side is worked out for the whole pavement the first time: not for one that is out of the ring anyway.
            let (middle, aside) = (self.away(centre, link.point(along, 0.0)), side.abs().max(WIDEST) + 0.1);
            if middle - aside > *ring.end() || middle + aside < *ring.start() {
                continue;
            }
            let at = link.point(along, streets.clear_side(s.solids, id, along, side));
            // The cheap questions first; the sight lines cost the most.
            let crowded = |p: Vec2| p.distance_squared(at) < 2.4 * 2.4;
            // The later tries go anywhere, should there be no room where the fewest are.
            let elsewhere = turn < 32 && emptiest.is_some_and(|p| p.distance(at) > RING.1);
            if !ring.contains(&self.away(centre, at))
                || elsewhere
                || crowd.minds.iter().any(|m| crowded(m.at))
                || s.others.iter().any(|o| crowded(o.at))
                || births.iter().any(|b| crowded(b.at))
                || crowd.trouble.around(at, SHY).is_some()
                || streets.on_road(at, 0.3)
            {
                continue;
            }
            let y = s.solids.ground(at, 1.0, 0.0);
            // Not even when filling may somebody spring up before a mate, who has not jumped anywhere.
            if in_solid(s.solids, at, y) || !filling && !eye.misses(s.solids, at, y) || self.a_mate_sees(s.solids, at, y) {
                continue;
            }
            let district = streets.district(at);
            let seed = self.somebody(district, s.hour);
            let jogs = self.luck.unit() < jogging(district, s.hour, s.rain);
            return Some(Birth { seed, criminal: false, at, y, yaw: yaw_of(link.way), link: id, jogs, plays: None });
        }
        None
    }
}

/// Cash on the ground.
#[derive(Clone, Copy, Debug)]
pub struct Cash {
    pub at: Vec3,
    pub amount: i64,
    pub until: f64,
    /// The host's handle of what is drawn.
    pub shown: Id,
}
/// How long cash lies, how much of it, and how near one has to come.
const LIES: f64 = 35.0;
const PILES: usize = 20;
const PICK_UP: f32 = 1.0;

#[derive(Default)]
pub struct Piles(pub Vec<Cash>);
impl Piles {
    pub fn drop(&mut self, now: f64, at: Vec3, amount: i64, shown: Id) {
        if amount > 0 {
            self.0.push(Cash { at, amount, until: now + LIES, shown });
        }
    }
    /// Takes away what the player at `feet` picks up, and what has lain too long. Gives the dollars and what to stop drawing.
    pub fn step(&mut self, now: f64, feet: Option<Vec3>) -> (i64, Vec<Id>) {
        let (mut sum, mut gone) = (0, Vec::new());
        let mut spare = self.0.len().saturating_sub(PILES);
        self.0.retain(|c| {
            let taken = feet.is_some_and(|f| f.distance_squared(c.at) < PICK_UP * PICK_UP);
            if taken {
                sum += c.amount;
            }
            let keep = !taken && spare == 0 && now < c.until;
            spare = spare.saturating_sub(1);
            if !keep {
                gone.push(c.shown);
            }
            keep
        });
        (sum, gone)
    }
}
