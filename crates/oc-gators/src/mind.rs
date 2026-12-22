//! What one of them does. The order never changes: it lies or floats, it comes nearer, it warns, and only then it lunges.

use crate::{
    places::{Home, Kind, Part, bed},
    wants::{Hero, News, Senses, Told},
};
use glam::{Vec2, Vec3};
use oc_beasts::{
    Beast, Build, Pose,
    luck::{Luck, ahead, flat, left, lift, toward, turn, yaw_of},
};

/// It hisses for so long at least before it lunges, on land and in the water.
pub const WARNS: f32 = 1.9;
pub const GAPES: f32 = 2.4;
/// It has the player in its eye for so long before it may gape at them in the water.
pub const LOOKS: f32 = 4.0;
/// On land it is done after so many metres.
pub const RUNS: f32 = 15.0;
/// A run through the water.
const DASHES: f32 = 9.0;
const FAST: f32 = 6.0;
const FAST_WET: f32 = 5.0;
pub const BITE: f32 = 15.0;
/// While it holds on, each second.
pub const WRINGS: f32 = 3.0;
/// So many presses of the key, or so many seconds, and it lets go.
pub const PRESSES: u32 = 7;
pub const HOLDS: f32 = 6.0;
/// Farther away than this it has nobody by the leg any more.
pub const REACH: f32 = 5.0;
/// So long it tries to get past something on its way home.
const GIVES_UP: f32 = 16.0;
/// Whoever is smaller than this is afraid of people.
const GROWN: f32 = 1.8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Does {
    /// Lies on the bank.
    Basks,
    /// On land, mouth open.
    Warns,
    /// Down the bank into the water; in a hurry or not.
    Slides(bool),
    Floats,
    /// Drifts nearer with only its eyes out.
    Stalks,
    /// In the water, mouth open.
    Gapes,
    /// The short fast run, on land or in the water.
    Lunges,
    /// Has the player.
    Holds,
    /// Out of breath on land.
    Winded,
    /// Away, under water.
    Leaves,
    Climbs,
    /// After a fish or a duck that sits there.
    Hunts(Vec2),
    /// Shot in the season.
    Dead,
    /// The trapper's stray, with tape round its snout.
    Taped,
    Carried,
}
use Does::*;

#[derive(Clone, Copy, Debug)]
pub struct Gator {
    pub id: u32,
    pub kind: Kind,
    pub part: Part,
    pub length: f32,
    pub beast: Beast,
    pub does: Does,
    /// Seconds since it began that.
    pub t: f32,
    pub home: Home,
    /// Shots that hit it, how long until they are healed, and blows on the snout just now.
    pub wounds: u8,
    pub heals: f32,
    pub blows: u8,
    /// How far the mouth is open, 0 to 1.
    pub gape: f32,
    /// How far the back is over the water; below 0 it is under.
    pub show: f32,
    /// How often it has run after somebody: a stray gets tired of it.
    pub runs: u8,
    /// The hunt has it, and says where it is; or it is out of sight in a boot.
    pub hauled: bool,
    pub hidden: bool,
    /// Shot by the player: it lies there until the hunt says that it is gone.
    pub prize: bool,
    /// How long somebody has stood too near.
    close: f32,
    /// Until it goes for somebody again, until it speaks to them again, and until it hisses again.
    pub rest: f32,
    words: f32,
    call: f32,
    ran: f32,
    /// Where it is on its way to.
    goal: Vec2,
    /// On the way back to its water: how near it came, and how long it has come no nearer.
    nearest: f32,
    stuck: f32,
}

/// How near it lets somebody come on land before it warns.
pub fn wary(length: f32, part: Part) -> f32 {
    if part == Part::Mother { 11.0 } else { 4.6 + 0.6 * length }
}
/// How near is too near.
pub fn strikes(length: f32, part: Part) -> f32 {
    if part == Part::Mother { 5.6 } else { 2.2 + 0.45 * length }
}

impl Gator {
    pub fn new(id: u32, kind: Kind, part: Part, length: f32, home: Home, wet: bool, luck: &mut Luck) -> Gator {
        let inward = home.water - flat(home.bank);
        // Its tail toward the water, more or less.
        let yaw = yaw_of(-inward) + luck.between(-0.8, 0.8);
        let mut beast = Beast::new(home.bank, yaw, luck);
        beast.size = length / crate::model::LENGTH;
        beast.put(Pose::Lie);
        let mut g = Gator {
            id,
            kind,
            part,
            length,
            beast,
            does: Basks,
            t: luck.between(0.0, 30.0),
            home,
            wounds: 0,
            heals: 0.0,
            blows: 0,
            gape: 0.0,
            show: 0.022 * length,
            runs: 0,
            hauled: false,
            hidden: false,
            prize: false,
            close: 0.0,
            rest: 0.0,
            words: 0.0,
            call: 0.0,
            ran: 0.0,
            goal: home.water,
            nearest: f32::MAX,
            stuck: 0.0,
        };
        if wet {
            (g.does, g.beast.at, g.beast.ground) = (Floats, lift(home.water, home.level + g.show), None);
            g.beast.put(Pose::Swim);
        }
        g
    }
    pub fn does(&mut self, what: Does) {
        if self.does != what {
            (self.does, self.t, self.close) = (what, 0.0, 0.0);
            (self.ran, self.nearest, self.stuck) = (0.0, f32::MAX, 0.0);
        }
    }
    pub fn here(&self) -> Vec2 {
        flat(self.beast.at)
    }
    pub fn snout(&self) -> Vec3 {
        self.beast.at + lift(ahead(self.beast.yaw), 0.0) * self.length * 0.45 + Vec3::Y * 0.12
    }
    /// It is going for the player, or has them.
    pub fn attacks(&self) -> bool {
        matches!(self.does, Lunges | Holds) || self.does == Gapes && self.t > GAPES
    }
    pub fn in_water(&self) -> bool {
        matches!(self.does, Floats | Stalks | Gapes | Leaves | Hunts(_) | Holds) || self.beast.pose == Pose::Swim
    }
    /// To be seen from above: not under water.
    pub fn is_out(&self) -> bool {
        self.show > -0.08 || !self.in_water()
    }
    /// Lies still on land, so that others can bump into it.
    pub fn is_solid(&self) -> bool {
        matches!(self.does, Basks | Warns | Winded | Taped | Dead) && !self.in_water() && !self.hauled && self.length > 1.2
    }
    fn is_stray(&self) -> bool {
        self.part == Part::Stray
    }

    /// Has had enough: a blow on the snout, a boat, a flare, a shot.
    pub fn flees(&mut self, luck: &mut Luck) {
        if matches!(self.does, Dead | Taped | Carried) {
            return;
        }
        self.rest = self.rest.max(luck.between(26.0, 40.0));
        self.blows = 0;
        if self.is_stray() {
            // It has nowhere to go.
            self.does(Winded);
        } else if self.in_water() {
            self.does(Leaves);
        } else if !matches!(self.does, Slides(_)) {
            self.does(Slides(true));
        } else {
            self.does = Slides(true);
        }
    }

    pub fn hisses(&mut self, luck: &mut Luck, told: &mut Told) {
        if self.call <= 0.0 {
            self.call = luck.between(2.3, 3.6);
            told.sound("gator", self.snout(), 0.85, (1.32 - 0.13 * self.length).clamp(0.72, 1.2) * luck.between(0.95, 1.05));
        }
    }
    fn warns(&mut self, words: &str, told: &mut Told) {
        if self.words <= 0.0 {
            self.words = 14.0;
            told.tell(words);
        }
    }

    /// Somebody shoots at it: whether it is said now, and not once for every bullet.
    pub fn is_news(&mut self) -> bool {
        let now = self.words <= 0.0;
        if now {
            self.words = 8.0;
        }
        now
    }

    /// Whether this swimmer, wader, or somebody at the water's edge is worth a look, and how far away they are.
    fn prey(&self, s: &Senses) -> Option<(Hero, f32)> {
        let h = s.hero.filter(|h| h.on_foot && !h.busy && self.rest <= 0.0 && !self.is_stray())?;
        let p = flat(h.at);
        let far = p.distance(self.here());
        let wet = s.is_wet(&h);
        let reach = match (self.kind, self.length > GROWN) {
            // The small ones and the shy ones only look.
            (Kind::Alligator, false) => return None,
            (Kind::Crocodile, _) => {
                if wet {
                    9.0
                } else {
                    return None;
                }
            }
            _ if wet => 22.0,
            _ => 13.0,
        };
        // Up on a pier or a deck nobody is reached, and not in another water either.
        let low = h.at.y < self.home.level + 0.75;
        (low && far < reach && p.distance(self.home.water) < self.home.leash + 4.0).then_some((h, far))
    }

    /// One step. Call [`Beast::keep`] before.
    pub fn step(&mut self, b: &Build, s: &Senses, luck: &mut Luck, told: &mut Told, dt: f32) {
        self.t += dt;
        for v in [&mut self.rest, &mut self.words, &mut self.call, &mut self.heals] {
            *v = (*v - dt).max(0.0);
        }
        if self.heals == 0.0 {
            self.wounds = 0;
        }
        let warm = s.warm();
        let here = self.here();
        if self.is_scared(s) {
            self.flees(luck);
        }
        let foot = s.hero.filter(|h| h.on_foot && (h.at.y - self.beast.at.y).abs() < 2.4);
        let far = foot.map_or(f32::MAX, |h| flat(h.at).distance(here));
        let mut open = 0.0;
        match self.does {
            Basks => {
                self.lies(b, s, dt);
                let shy = self.kind == Kind::Crocodile || self.length < GROWN;
                let near = if self.kind == Kind::Crocodile { 21.0 } else { 8.5 };
                if shy && !self.is_stray() {
                    if far < near {
                        self.does(Slides(true));
                    }
                } else if far < wary(self.length, self.part) {
                    self.does(Warns);
                }
                // Left behind somewhere on dry land, it tries again to get home.
                let strayed = !self.is_stray() && here.distance(flat(self.home.bank)) > 3.5;
                if self.does == Basks && strayed && self.t > 12.0 {
                    self.does(Slides(false));
                }
                // On a hot day the mouth stands open, and that means nothing.
                open = if s.warm() > 0.97 && (self.beast.beat * 7.0).sin() > 0.3 { 0.5 } else { 0.0 };
                if !s.sunny() && !self.is_stray() && self.part != Part::Mother && luck.often(0.03, dt) {
                    self.does(Slides(false));
                }
            }
            Warns => {
                self.lies(b, s, dt);
                open = 1.0;
                let range = wary(self.length, self.part);
                let Some(h) = foot.filter(|_| far < range * 1.25) else {
                    self.does(Basks);
                    return;
                };
                self.beast.watch(Some(flat(h.at)));
                self.beast.face(yaw_of(flat(h.at) - here), 0.7 * warm * dt);
                self.hisses(luck, told);
                self.warns(
                    match self.part {
                        Part::Mother => "SHE HAS A NEST THERE · GO BACK THE WAY YOU CAME",
                        Part::Landlord => "THE LANDLORD HAS SEEN YOU · STEP BACK, SLOWLY",
                        Part::Stray => "IT HISSES · LET IT RUN AFTER YOU UNTIL IT IS OUT OF BREATH",
                        Part::Plain => "THE ALLIGATOR WARNS YOU · STEP BACK",
                    },
                    told,
                );
                self.close = if far < strikes(self.length, self.part) { self.close + dt } else { 0.0 };
                let faces = turn(self.beast.yaw, yaw_of(flat(h.at) - here)).abs() < 0.7;
                if self.t > WARNS && self.close > 0.9 && faces && self.rest <= 0.0 && !h.busy {
                    self.goal = flat(h.at);
                    self.does(Lunges);
                    self.runs = self.runs.saturating_add(1);
                    told.sound("gator", self.snout(), 1.0, 1.25);
                }
            }
            Lunges => {
                open = 1.0;
                self.lunges(b, s, foot, far, warm, told, dt);
            }
            Holds => {
                open = 0.35;
                // Whoever is dead, under arrest or somewhere else is let go at once.
                let Some(h) = foot.filter(|h| !h.busy && far < REACH) else {
                    self.lets_go(luck, told);
                    return;
                };
                // Round the leg it has, and never over the player.
                let away = (here - flat(h.at)).normalize_or(-ahead(self.beast.yaw));
                let to = flat(h.at) + away * self.length * 0.42;
                self.beast.velocity = Vec3::ZERO;
                self.beast.face(yaw_of(-away) + 0.35 * (self.t * 7.0).sin(), 6.0 * dt);
                self.beast.roll = 0.5 * (self.t * 6.0).sin();
                self.floats_at(s, here + (to - here) * (6.0 * dt).min(1.0), 0.0, dt);
                self.beast.phase += 5.0 * dt;
                if (self.t / 0.7) as u32 != ((self.t - dt) / 0.7) as u32 {
                    told.add(News::Splash { at: lift(self.here(), self.home.level), size: 0.8 });
                }
                if self.t > HOLDS {
                    self.lets_go(luck, told);
                }
            }
            Winded => {
                self.lies(b, s, dt);
                open = 0.7 + 0.3 * (self.t * 5.0).sin();
                let rests = if self.is_stray() { 5.0 + 3.0 * f32::from(self.runs.min(3)) } else { 4.0 };
                if self.t > rests {
                    self.does(if self.is_stray() { Basks } else { Slides(false) });
                }
            }
            Slides(quick) => {
                self.beast.take(Pose::Stand);
                let speed = if quick { 2.8 } else { 0.7 } * warm * self.beast.size.sqrt();
                // Its own back was solid until now; the game needs a moment to take that away.
                if self.t > 0.15 {
                    self.goes_home(b, s, speed, dt);
                }
                if self.beast.at.y < self.home.level - 0.16 {
                    let at = lift(self.here(), self.home.level);
                    told.add(News::Splash { at, size: if quick { 0.5 + 0.3 * self.length } else { 0.4 } });
                    told.sound("splash", at, if quick { 0.7 } else { 0.35 }, 1.1 - 0.1 * self.length);
                    self.show = 0.0;
                    self.does(if quick { Leaves } else { Floats });
                } else if self.stuck > GIVES_UP {
                    // It finds no way: it stays, and tries again later.
                    self.does(Basks);
                }
            }
            Leaves => {
                let to = if self.t < 0.1 {
                    let from = s.hero.map_or(self.home.water, |h| flat(h.at));
                    let way = (here - from).normalize_or(self.home.water - here).normalize_or(Vec2::X);
                    self.goal = here + way * 11.0;
                    if self.goal.distance(self.home.water) > self.home.leash {
                        self.goal = self.home.water + (self.goal - self.home.water).normalize_or_zero() * self.home.leash * 0.8;
                    }
                    self.goal
                } else {
                    self.goal
                };
                self.swims(s, to, 2.0 * warm, -0.35, dt);
                if self.t > 7.0 {
                    self.does(Floats);
                }
            }
            Floats => {
                if self.goal.distance(here) < 1.0 || luck.often(0.02, dt) {
                    let round = ahead(luck.between(-3.1, 3.1)) * luck.between(1.0, 5.0);
                    self.goal = self.home.water + round;
                }
                let idle = (self.beast.beat + self.t * 0.12).sin() > 0.25;
                self.swims(s, self.goal, if idle { 0.0 } else { 0.3 * warm }, 0.022 * self.length, dt);
                let bank = flat(self.home.bank);
                let empty = s.hero.is_none_or(|h| flat(h.at).distance(bank) > 16.0);
                let wants_up = s.sunny() || self.part == Part::Mother;
                if self.prey(s).is_some() && self.t > 1.5 {
                    self.does(Stalks);
                    let p = lift(here, self.home.level);
                    told.sound("bubbles", p, 0.8, 1.0);
                    let wet = s.hero.is_some_and(|h| s.is_wet(&h));
                    self.warns(
                        if wet { "BUBBLES, AND TWO EYES · GET OUT OF THE WATER" } else { "SOMETHING IN THE WATER HAS TURNED TOWARDS YOU" },
                        told,
                    );
                } else if self.kind == Kind::Crocodile && far < 12.0 && self.rest <= 0.0 && self.t > 1.5 {
                    self.does(Leaves);
                } else if wants_up && empty && self.t > 14.0 && self.rest <= 0.0 && luck.often(0.05, dt) {
                    self.does(Climbs);
                }
            }
            Stalks => {
                let Some((h, far)) = self.prey(s) else {
                    self.close += dt;
                    self.swims(s, here, 0.0, 0.012 * self.length, dt);
                    if self.close > 3.0 {
                        self.does(Floats);
                    }
                    return;
                };
                self.close = 0.0;
                // It takes its time. Only who stays in the water for long is followed faster than somebody wades.
                let speed = if self.t > 14.0 && s.is_wet(&h) { 1.5 } else { 0.4 } * warm;
                self.swims(s, flat(h.at), if far > 3.4 { speed } else { 0.0 }, 0.012 * self.length, dt);
                if (self.t / 2.2) as u32 != ((self.t - dt) / 2.2) as u32 {
                    let p = lift(self.here() + ahead(self.beast.yaw) * self.length * 0.5, self.home.level);
                    told.add(News::Splash { at: p, size: 0.22 });
                    told.sound("bubbles", p, 0.55, luck.between(0.9, 1.15));
                }
                // Only from where it can reach them: a hiss is never empty.
                if self.t > LOOKS && far < 3.2 + 0.6 * self.length {
                    self.does(Gapes);
                    self.words = 0.0;
                } else if self.t > 50.0 {
                    self.rest = 20.0;
                    self.does(Floats);
                }
            }
            Gapes => {
                open = 1.0;
                let Some((h, far)) = self.prey(s).filter(|p| p.1 < 10.0) else {
                    self.does(Stalks);
                    return;
                };
                self.swims(s, flat(h.at), 0.0, 0.05 * self.length, dt);
                self.beast.face(yaw_of(flat(h.at) - here), 1.6 * dt);
                self.hisses(luck, told);
                self.warns("IT HISSES AT YOU · AWAY FROM THE WATER, NOW", told);
                if self.t > GAPES && far < 3.4 + 0.6 * self.length {
                    self.goal = flat(h.at);
                    self.does(Lunges);
                    let at = lift(here, self.home.level);
                    told.add(News::Splash { at, size: 1.2 });
                    told.sound("splash", at, 0.9, 0.9);
                } else if self.t > 9.0 {
                    // Where they stand it cannot reach them, and it does not hiss all day.
                    self.rest = 20.0;
                    self.does(Floats);
                }
            }
            Hunts(to) => {
                self.swims(s, to, 1.1 * warm, if self.t < 1.2 { 0.0 } else { -0.3 }, dt);
                if self.t > 12.0 {
                    self.does(Floats);
                }
            }
            Climbs => {
                self.beast.take(if self.beast.at.y < self.home.level - 0.25 { Pose::Swim } else { Pose::Stand });
                let bank = flat(self.home.bank);
                if bed(s.solids, here, self.home.level) < self.home.level - 0.22 {
                    self.swims(s, bank, 0.6 * warm, 0.045 * self.length, dt);
                } else {
                    self.beast.take(Pose::Stand);
                    self.beast.tread(b, s.solids, bank - here, 0.55 * warm, dt);
                }
                if here.distance(bank) < 0.6 {
                    self.does(Basks);
                } else if self.t > 80.0 || far < 9.0 && self.part != Part::Mother {
                    self.does(if self.in_water() { Floats } else { Slides(false) });
                }
            }
            Dead if self.hauled => self.beast.take(Pose::Limp),
            Dead => {
                if self.in_water() || bed(s.solids, here, self.home.level) < self.home.level - 0.3 {
                    self.beast.take(Pose::Limp);
                    self.beast.at.y = toward(self.beast.at.y, (s.water)(here) - 0.1, 0.4 * dt);
                    self.beast.velocity = Vec3::ZERO;
                } else {
                    self.beast.slump(b, s.solids, dt);
                }
            }
            Taped => self.lies(b, s, dt),
            // Whoever carries it says where it is.
            Carried => self.beast.take(Pose::Lie),
        }
        self.gape = toward(self.gape, open, 3.5 * dt);
        if self.does != Holds {
            self.beast.roll *= (1.0 - 4.0 * dt).max(0.0);
        }
    }

    /// Back to its water, as far away as it may be; round what stands in the way, first on one side and then on the other.
    fn goes_home(&mut self, b: &Build, s: &Senses, speed: f32, dt: f32) {
        let way = self.home.water - self.here();
        if way.length() < self.nearest - 0.25 {
            (self.nearest, self.stuck) = (way.length(), 0.0);
        } else {
            self.stuck += dt;
        }
        let aside = match self.stuck {
            t if t < 3.0 => 0.0,
            t if t < 7.0 => 1.3,
            t if t < 13.0 => -1.3,
            _ => 0.0,
        };
        self.beast.tread(b, s.solids, Vec2::from_angle(aside).rotate(way), speed, dt);
    }

    /// What none of them stays for: engines near by, and fire.
    fn is_scared(&self, s: &Senses) -> bool {
        if matches!(self.does, Slides(true) | Leaves | Dead | Taped | Carried) {
            return false;
        }
        let here = self.here();
        let fire = s.flames.iter().any(|f| flat(*f).distance(here) < 9.0);
        // Traffic beside a stray is nothing it could run from.
        let engine = |m: &crate::wants::Mover| m.velocity.length() > 2.2 && m.gap(here) < if m.boat { 7.5 } else { 5.0 };
        fire || !self.is_stray() && s.movers.iter().any(engine)
    }

    fn lies(&mut self, b: &Build, s: &Senses, dt: f32) {
        self.beast.take(Pose::Lie);
        self.beast.watch(None);
        self.beast.velocity = Vec3::ZERO;
        // Down to the ground, wherever it stopped; then nothing moves, and nothing is asked of the world.
        if self.t < 1.0 {
            self.beast.tread(b, s.solids, Vec2::ZERO, 0.0, dt);
        }
    }

    fn floats_at(&mut self, s: &Senses, p: Vec2, show: f32, dt: f32) {
        self.beast.take(Pose::Swim);
        self.beast.ground = None;
        self.show = toward(self.show, show, 0.22 * dt);
        let level = (s.water)(p).max(self.home.level - 0.5);
        self.beast.at = lift(p, toward(self.beast.at.y, level + self.show, 0.9 * dt));
        self.beast.pitch = toward(self.beast.pitch, 0.0, dt);
    }

    /// Toward a place, as far as the water goes.
    fn swims(&mut self, s: &Senses, to: Vec2, speed: f32, show: f32, dt: f32) {
        let here = self.here();
        let way = to - here;
        let mut p = here;
        if speed > 0.0 && way.length() > 0.4 {
            let yaw = yaw_of(way);
            self.beast.face(yaw, (0.9 + 0.5 * speed) / self.beast.size.max(0.6) * dt);
            let goes = speed * turn(self.beast.yaw, yaw).cos().max(0.15);
            let next = here + ahead(self.beast.yaw) * goes * dt;
            let level = self.home.level;
            let radius = 0.2 + 0.07 * self.length;
            // Where it is too shallow it feels its way along the shore, and trunks push it aside.
            let deep = |p: Vec2| (s.water)(p) > -50.0 && bed(s.solids, p, level) < level - 0.2;
            let side = left(ahead(self.beast.yaw)) * goes * dt;
            let open = [next, here + side, here - side].into_iter().find(|p| deep(*p) || !deep(here));
            p = open.map_or(here, |p| s.solids.slide(p, radius, level - 0.15, level + 0.3).0);
            if p.distance(here) > (goes + 1.0) * dt {
                p = here + (p - here).clamp_length_max((goes + 1.0) * dt);
            }
        }
        self.beast.velocity = lift((p - here) / dt, 0.0);
        self.beast.phase += (0.35 + 2.0 * p.distance(here) / dt / self.beast.size) * dt;
        self.beast.look = toward(self.beast.look, 0.0, dt);
        self.floats_at(s, p, show, dt);
    }

    fn lunges(&mut self, b: &Build, s: &Senses, foot: Option<Hero>, far: f32, warm: f32, told: &mut Told, dt: f32) {
        let here = self.here();
        // It aims once and corrects little: whoever jumps aside is past it.
        if let Some(h) = foot {
            let wish = flat(h.at) - self.goal;
            self.goal += wish.clamp_length_max(2.2 * warm * dt);
        }
        // Once it is past the place it does not turn round.
        let (to, on) = (self.goal - here, ahead(self.beast.yaw));
        let past = self.ran > 1.0 && to.dot(on) < 0.6;
        let way = if past { on } else { to.normalize_or(on) };
        let wet = bed(s.solids, here, self.home.level) < self.home.level - 0.22;
        let quick = if wet { FAST_WET } else { FAST } * warm;
        let before = here;
        if wet {
            self.beast.face(yaw_of(way), 3.0 * dt);
            self.swims(s, here + way * 4.0, quick, 0.09 * self.length, dt);
        } else {
            self.beast.take(Pose::Stand);
            self.beast.face(yaw_of(way), 2.0 * dt);
            let stood = self.beast.at;
            self.beast.tread(b, s.solids, ahead(self.beast.yaw), quick, dt);
            // A stray that got into deep water would lie on the ground of it for good.
            if self.is_stray() && (s.water)(self.here()) > self.beast.at.y + 0.3 {
                self.beast.at = stood;
                self.does(Winded);
                return;
            }
        }
        self.ran += self.here().distance(before);
        let most = if wet { DASHES } else { RUNS };
        let from_home = self.here().distance(flat(self.home.bank));
        let Some(h) = foot.filter(|h| !h.busy) else {
            self.does(if wet { Leaves } else { Winded });
            return;
        };
        if far < 0.5 * self.length + 0.75 {
            let push = lift((flat(h.at) - here).normalize_or(ahead(self.beast.yaw)) * 3.4, 0.0);
            told.sound("gator_snap", self.snout(), 1.0, 1.15 - 0.08 * self.length);
            if s.is_wet(&h) && !self.is_stray() {
                told.add(News::Bite { at: self.snout(), amount: BITE, push: Vec3::ZERO, last: false });
                self.does(Holds);
            } else {
                // A stray is smaller than it thinks.
                let amount = if self.is_stray() { 7.0 } else { BITE };
                told.add(News::Bite { at: self.snout(), amount, push, last: false });
                self.rest = 9.0;
                self.does(if wet { Leaves } else { Winded });
            }
        } else if self.ran > most || self.t > 4.0 || self.part == Part::Mother && from_home > 10.0 {
            self.rest = self.rest.max(4.0);
            self.does(if wet { Leaves } else { Winded });
        }
    }

    pub fn lets_go(&mut self, luck: &mut Luck, told: &mut Told) {
        self.rest = luck.between(13.0, 17.0);
        self.does(Leaves);
        let at = lift(self.here(), self.home.level);
        told.add(News::Splash { at, size: 1.4 });
        told.sound("splash", at, 1.0, 0.85);
    }
}
