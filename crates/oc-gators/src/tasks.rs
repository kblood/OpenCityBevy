//! The trapper's work. By day a stray to bring back alive: let it run until it is out of breath, tape its snout, carry it, and let
//! it go in the marsh. By night eyes to count from a boat with its lights on. And there is a price on a picture of the old giant.

use crate::{
    mind::{Does, Gator},
    pack::{Pack, STRAYS},
    places::{Kind, MAUD, Part, SITES, dry_spot, lets_go, put_down},
    wants::{Hero, News, Senses, Told},
};
use glam::{Vec2, Vec3};
use oc_beasts::luck::{ahead, flat, lift};
use oc_city::{
    collide::World,
    outland::{LANDING, marsh},
};
use serde::{Deserialize, Serialize};
use std::f32::consts::FRAC_PI_2;

/// At the trapper's the prompt is as urgent as any other; at a stray it goes before most.
const TALK: u8 = 8;
const AT_IT: u8 = 9;
/// So many different pairs of eyes.
pub const EYES: usize = 7;
const COUNT_PAY: i64 = 190;
const PHOTO_PAY: i64 = 150;
/// How far a boat's lamps find eyes, and how near the giant must be in a picture.
const LAMP: f32 = 48.0;
const PICTURE: f32 = 42.0;
/// The stray is there from here on.
const COMES: f32 = 150.0;
const GOES: f32 = 210.0;

/// All that is saved.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Done {
    pub caught: u32,
    /// The giant has been photographed.
    pub giant: bool,
    /// The last days on which a stray came home and eyes were counted: once a day is enough.
    pub stray_day: Option<u32>,
    pub count_day: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Leg {
    /// It lies where it was reported, or somewhere on the way with tape round its snout.
    Waits(Option<Vec3>),
    Carried,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    None,
    Stray {
        site: usize,
        leg: Leg,
    },
    /// `night`: the day on which it began.
    Count {
        seen: Vec<u32>,
        night: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    Talk,
    Tape,
    Carry,
    PutDown,
    LetGo,
}

#[derive(Clone, Debug)]
pub struct Tasks {
    pub done: Done,
    pub job: Job,
    /// Which line comes next.
    said: usize,
}
impl Default for Tasks {
    fn default() -> Tasks {
        Tasks::new(Done::default())
    }
}

pub fn is_night(hour: f32) -> bool {
    !(5.0..21.0).contains(&hour)
}

/// A night begins on one day and ends on the next.
fn night(s: &Senses) -> u32 {
    if s.hour < 12.0 { s.day.saturating_sub(1) } else { s.day }
}

/// Things she says when there is no work.
const SMALL_TALK: [&str; 5] = [
    "Rule one: it isn't angry, it's hungry. Rule two: that's worse.",
    "They sprint like a horse, for as long as a sneeze. Fifteen metres. Be sixteen metres away.",
    "If it hisses, it's being polite. The ones that don't hiss are under you.",
    "On the snout, if you must. Boats they hate. Fire they hate. Me they've got used to.",
    "The pale ones out by the salt water are crocodiles. Protected. Shy, too. I'd marry one.",
];

impl Tasks {
    pub fn new(done: Done) -> Tasks {
        Tasks { done, job: Job::None, said: 0 }
    }
    fn stray_id(&self) -> u32 {
        STRAYS + self.done.caught
    }
    pub fn pay_for_stray(&self) -> i64 {
        160 + 20 * (self.done.caught % 4) as i64
    }

    /// `ride` is what the player sits in: where its roof or its deck is, and its yaw.
    pub fn step(&mut self, s: &Senses, pack: &mut Pack, ride: Option<(Vec3, f32)>, told: &mut Told) {
        let id = self.stray_id();
        match &mut self.job {
            Job::None => {
                if pack.all.iter().any(|g| g.part == Part::Stray && g.here().distance(flat(s.eye)) > GOES) {
                    pack.all.retain(|g| g.part != Part::Stray);
                }
            }
            Job::Stray { site, leg } => {
                let place = &SITES[*site];
                let far = |p: Vec2| p.distance(flat(s.eye));
                match leg {
                    Leg::Waits(taped) => {
                        let at = taped.map_or(place.at, flat);
                        let there = pack.get(id).is_some();
                        if there && far(at) > GOES {
                            pack.all.retain(|g| g.id != id);
                        } else if !there && far(at) < COMES {
                            let Some(p) = taped.or_else(|| dry_spot(s.solids, at, 0.55, place.reach)) else { return };
                            pack.stray(id, 1.7 + 0.1 * (id % 4) as f32, p);
                            if let Some(g) = pack.get_mut(id).filter(|_| taped.is_some()) {
                                g.does(Does::Taped);
                            }
                        }
                    }
                    Leg::Carried => {
                        let Some(g) = pack.get_mut(id) else {
                            *leg = Leg::Waits(None);
                            return;
                        };
                        // Whoever dies or is led away has dropped it. It lies near by, or it is back where it came from.
                        if s.hero.is_none_or(|h| h.cuffed) {
                            let near = flat(g.beast.at);
                            let feet = s.hero.and_then(|h| put_down(s, h.at, h.yaw));
                            let at = feet.or_else(|| dry_spot(s.solids, near, 0.55, 8.0).filter(|p| (s.water)(flat(*p)) < p.y));
                            *leg = Leg::Waits(at);
                            told.tell(if at.is_some() {
                                "THE ALLIGATOR LIES WHERE YOU DROPPED IT · IT IS ON YOUR MAP"
                            } else {
                                "THE ALLIGATOR IS BACK WHERE YOU FOUND IT · IT IS ON YOUR MAP"
                            });
                            match at {
                                Some(at) => lies(g, at),
                                None => pack.all.retain(|g| g.id != id),
                            }
                            return;
                        }
                        // In both arms, or on the roof.
                        let Some((at, yaw)) = ride.or_else(|| s.hero.map(|h| arms(&h))) else { return };
                        g.beast.at = at;
                        g.beast.yaw = yaw;
                        g.beast.ground = None;
                    }
                }
            }
            Job::Count { seen, night: began } => {
                let boat = s.movers.iter().find(|m| m.player && m.boat && m.lamps);
                if let Some(boat) = boat {
                    let new = |g: &&Gator| {
                        g.kind == Kind::Alligator && g.id < STRAYS && g.is_out() && g.does != Does::Dead && !seen.contains(&g.id)
                    };
                    let lit = pack.all.iter().filter(new).find(|g| in_lamp(boat.at, boat.yaw, g.beast.at, LAMP));
                    if let Some(g) = lit {
                        seen.push(g.id);
                        told.sound("click", s.eye, 0.5, 1.4);
                        if seen.len() < EYES {
                            told.add(News::Reply(format!("EYES IN THE LAMP · {} OF {EYES}", seen.len())));
                        }
                    }
                }
                if seen.len() >= EYES {
                    self.done.count_day = Some(*began);
                    told.add(News::Pay { amount: COUNT_PAY, why: "counting eyes" });
                    told.add(News::Speak(
                        "Seven pairs, all looking back. Good. Money's on its way. Now come home, before one of them counts you.".into(),
                    ));
                    self.job = Job::None;
                } else if !is_night(s.hour) || night(s) != *began {
                    let found = seen.len();
                    self.done.count_day = Some(*began);
                    if found > 0 {
                        told.add(News::Pay { amount: 15 * found as i64, why: "counting eyes" });
                    }
                    told.add(News::Speak(format!("Sun's up, and that makes {found}. In daylight they have bodies. Nobody pays for that.")));
                    self.job = Job::None;
                }
            }
        }
    }

    /// What the key would do now, for the prompt.
    pub fn offer(&self, s: &Senses, pack: &Pack, maud: bool) -> Option<(u8, &'static str, Deed)> {
        let h = s.hero.filter(|h| !h.busy)?;
        if let Job::Stray { leg, .. } = self.job {
            let g = pack.get(self.stray_id());
            if leg == Leg::Carried {
                let there = lets_go(s.solids, h.at);
                let dry = || put_down(s, h.at, h.yaw).is_some();
                // Out of a boat it goes straight over the side.
                return match (there, h.on_foot) {
                    (true, _) if !h.swims => Some((AT_IT, "E  LET IT GO", Deed::LetGo)),
                    // Not where it would lie on the ground of a lake for good.
                    (false, true) if !h.swims && dry() => Some((AT_IT, "E  PUT IT DOWN", Deed::PutDown)),
                    _ => None,
                };
            }
            if let Some(g) = g.filter(|g| h.on_foot && g.beast.at.distance(h.at) < 0.5 * g.length + 1.5) {
                match g.does {
                    Does::Winded => return Some((AT_IT, "E  TAPE ITS SNOUT", Deed::Tape)),
                    Does::Taped => return Some((AT_IT, "E  PICK IT UP", Deed::Carry)),
                    _ => {}
                }
            }
        }
        (maud && h.on_foot && h.at.distance(MAUD) < 3.0).then_some((TALK, "E  TALK TO MAUD CRICKETT", Deed::Talk))
    }

    pub fn act(&mut self, deed: Deed, s: &Senses, pack: &mut Pack, told: &mut Told) {
        let id = self.stray_id();
        match deed {
            Deed::Talk => self.talk(s, told),
            Deed::Tape => {
                if let Some(g) = pack.get_mut(id) {
                    g.does(Does::Taped);
                    g.gape = 0.0;
                    told.sound("tape", g.snout(), 0.9, 1.0);
                    told.add(News::Reply("TAPED · IT CAN BITE LIKE A TRAP, BUT NOT OPEN LIKE ONE".into()));
                }
            }
            Deed::Carry => {
                if let Some(g) = pack.get_mut(id) {
                    g.does(Does::Carried);
                    self.leg(Leg::Carried);
                    told.sound("gator", g.snout(), 0.4, 1.5);
                    told.add(News::Reply("IT GOES WHERE YOU GO · ON FOOT, ON A ROOF, OR IN A BOAT, BACK TO THE MARSH".into()));
                }
            }
            Deed::PutDown => {
                let (Some(g), Some(h)) = (pack.get_mut(id), s.hero) else { return };
                let Some(at) = put_down(s, h.at, h.yaw) else { return };
                lies(g, at);
                self.leg(Leg::Waits(Some(at)));
            }
            Deed::LetGo => {
                let (Some(g), Some(h)) = (pack.get_mut(id), s.hero) else { return };
                let at = h.at;
                let pay = self.pay_for_stray();
                told.sound("tape", at, 0.6, 1.3);
                told.sound("splash", at, 0.9, 0.9);
                // Into the water it goes by itself, and is one of them from now on.
                g.does(Does::Leaves);
                let mut water = (0..24).map(|i| flat(at) + ahead(i as f32 * 0.785) * (2.0 + 3.0 * (i / 8) as f32));
                let level = oc_city::outland::SEA;
                let wet = water.find(|p| marsh(*p) && crate::places::bed(s.solids, *p, level) < level - 0.2);
                let to = wet.unwrap_or(flat(at));
                told.add(News::Splash { at: lift(to, level), size: 1.3 });
                g.beast.at = lift(to, level);
                g.home = crate::places::Home { bank: at, water: to, level, leash: 26.0 };
                g.part = Part::Plain;
                // It has had enough of people, and does not come ashore while they are here.
                g.rest = 900.0;
                self.done.caught += 1;
                self.done.stray_day = Some(s.day);
                self.job = Job::None;
                told.add(News::Pay { amount: pay, why: "stray alligator" });
                told.add(News::Speak(match self.done.caught {
                    1 => "Alive, and with all your fingers? I'll have to think of a new speech.".into(),
                    2 => "That's two. They'll start asking for you by name. In hisses, but still.".into(),
                    n => format!("{n} home safe. It won't thank you. I just did, that's all you get."),
                }));
            }
        }
    }
    fn leg(&mut self, new: Leg) {
        if let Job::Stray { leg, .. } = &mut self.job {
            *leg = new;
        }
    }

    fn talk(&mut self, s: &Senses, told: &mut Told) {
        let mut says = |text: String| told.add(News::Speak(text));
        match &self.job {
            Job::Stray { site, leg: Leg::Waits(None) } => {
                says(format!(
                    "Still there. {} Let it chase you till it's puffed out, then tape, then lift. In that order.",
                    SITES[*site].says
                ));
                return;
            }
            Job::Stray { .. } => {
                says("Don't bring it to me. Bring it to the water. Any green water out here will do.".into());
                return;
            }
            Job::Count { seen, .. } => {
                says(format!("{} of {EYES}. Lights on, slowly, along the banks. Two red dots make one alligator.", seen.len()));
                return;
            }
            Job::None => {}
        }
        if is_night(s.hour) {
            if self.done.count_day != Some(night(s)) {
                self.job = Job::Count { seen: Vec::new(), night: night(s) };
                says(format!(
                    "Good hour for it. Take a boat, put the lamps on, and count eyes: {EYES} pairs, no eye twice. My boat's by the stage. Bring back the seat."
                ));
                told.tell("COUNT ALLIGATORS' EYES BY BOAT, WITH YOUR LIGHTS ON");
                return;
            }
        } else if self.done.stray_day != Some(s.day) {
            let site = self.done.caught as usize % SITES.len();
            self.job = Job::Stray { site, leg: Leg::Waits(None) };
            says(format!(
                "{} I pay ${} for it alive. Let it chase you till it's puffed out, tape the snout, bring it home.",
                SITES[site].says,
                self.pay_for_stray()
            ));
            told.tell(SITES[site].map);
            return;
        } else if !self.done.giant && self.said.is_multiple_of(2) {
            self.said += 1;
            says(format!(
                "Nothing today. But if you own a camera: the Landlord lies on the hummock east of here. Everybody pays him in the end. I pay ${PHOTO_PAY} for his picture."
            ));
            return;
        }
        says(SMALL_TALK[self.said % SMALL_TALK.len()].into());
        self.said += 1;
    }

    /// The player has taken a picture from here. A wall with him behind it is no picture of him.
    pub fn snapped(&mut self, solids: &World, eye: Vec3, forward: Vec3, pack: &Pack, told: &mut Told) {
        if self.done.giant {
            return;
        }
        let fits = |g: &Gator| {
            let to = g.beast.at + Vec3::Y * 0.4 - eye;
            let (far, way) = (to.length(), to.normalize_or_zero());
            let ahead = g.part == Part::Landlord && g.is_out() && far < PICTURE && way.dot(forward) > 0.88;
            // As far as the near end of him.
            ahead && solids.sweep(eye, way, far, 0.05) > far - g.length * 0.4
        };
        if pack.all.iter().any(fits) {
            self.done.giant = true;
            told.add(News::Pay { amount: PHOTO_PAY, why: "picture of the Landlord" });
            told.add(News::Speak("That's him. He's lost weight. No, he hasn't. That goes on my wall, and the money on yours.".into()));
        }
    }

    /// Where the map shows the stray, or the way home for it.
    pub fn mark(&self, pack: &Pack) -> Option<Vec2> {
        let Job::Stray { site, leg } = &self.job else { return None };
        Some(match leg {
            Leg::Carried => Vec2::new(LANDING.at.x + 14.0, LANDING.at.y - 14.0),
            Leg::Waits(Some(at)) => flat(*at),
            Leg::Waits(None) => pack.get(self.stray_id()).map_or(SITES[*site].at, |g| g.here()),
        })
    }
}

/// With tape round its snout, on the ground.
fn lies(g: &mut Gator, at: Vec3) {
    (g.beast.at, g.home.bank, g.home.water) = (at, at, flat(at));
    g.does(Does::Taped);
}

/// Across the chest, its head to the left.
fn arms(h: &Hero) -> (Vec3, f32) {
    (h.at + Vec3::Y * 1.02 + lift(ahead(h.yaw), 0.0) * 0.4, h.yaw + FRAC_PI_2)
}

/// Whether two lamps at the front of something light up a place.
pub fn in_lamp(from: Vec3, yaw: f32, at: Vec3, reach: f32) -> bool {
    let d = flat(at) - flat(from);
    let far = d.length();
    far < reach && d.dot(ahead(yaw)) > 0.8 * far
}
