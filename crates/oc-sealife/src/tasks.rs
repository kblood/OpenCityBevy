//! What one can do for the animals, or with them: the biologist's list of the reef, an old net to cut open, and the whale trip.

use crate::{
    geo::flat,
    kinds::Kind::{self, *},
    life::{Life, Sighted},
    places::{APPROACH, BERTH, by_the_water, on_beach, round_reef},
    senses::{News, Senses, Told},
};
use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

pub const FALK: &str = "Dr. Ines Falk";
pub const HALM: &str = "Tove Halm";
pub const RADIO: &str = "Harbour radio";
pub const FARE: i64 = 30;
const EACH: i64 = 20;
/// So many kinds are enough for the report; all of them are worth more.
const ENOUGH: u32 = 10;
const BONUS: [i64; 2] = [250, 400];
const FREED: [i64; 2] = [60, 200];
/// Over what the boats beside them offer: "steal" would hide them, and E would do nothing.
const PEOPLE: u8 = 23;
/// How near the camera must be to a fish.
const LENS: f32 = 10.0;
/// Seconds with the knife: a turtle's net, a whale's.
const CUT: [f32; 2] = [3.5, 8.0];

/// The kinds on the list.
pub fn list() -> impl Iterator<Item = Kind> {
    Kind::all().filter(|k| k.facts().reef)
}

/// What is saved: only what is done.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Done {
    /// Has the camera.
    pub asked: bool,
    /// Photographed, one bit for each kind.
    pub seen: u64,
    /// So many of them are paid for, and so many extra payments were made.
    pub paid: u32,
    pub bonus: u8,
    pub freed: u32,
    /// The last day on which somebody was let go: one a day.
    pub day: Option<u32>,
    pub trips: u32,
}
impl Done {
    pub fn count(&self) -> u32 {
        self.seen.count_ones()
    }
    /// Who hangs in an old net on a day. Two days out of three somebody does.
    pub fn net(&self, day: u32) -> Option<Kind> {
        match day % 3 {
            _ if self.day == Some(day) => None,
            0 => Some(Turtle),
            1 => Some(Whale),
            _ => None,
        }
    }
}

/// What the key would do now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Deed {
    Talk,
    Photo(Sighted),
    /// Held down.
    Cut(Kind),
    Book,
    Chat,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Leg {
    Ashore,
    /// Paid; the passenger is not aboard yet.
    Boarding(f32),
    Out,
    Watch(f32),
    Home(f32),
}

/// How things stand on the whale boat.
#[derive(Clone, Copy, Debug, Default)]
pub struct Aboard {
    pub boat: Vec2,
    pub speed: f32,
    pub skipper: bool,
    pub player: bool,
    /// The player has the helm: that is no trip any more.
    pub robbed: bool,
    /// The skipper lives, and is still one of ours.
    pub fit: bool,
}

/// Where the skipper steers: to, share of the throttle, and how near is near enough.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Steer {
    pub to: Vec2,
    pub pace: f32,
    pub stop: f32,
}

#[derive(Clone, Debug)]
pub struct Trip {
    pub leg: Leg,
    /// Seconds without the passenger.
    alone: f32,
    said: u8,
}

pub struct Tasks {
    pub done: Done,
    pub trip: Trip,
    /// The whale boat lies at its place, afloat, with its bow to the sea.
    pub ready: bool,
    /// How far the net is cut, in seconds.
    pub cut: f32,
    /// The camera winds on.
    winds: f32,
    /// The day whose net is known.
    pub called: Option<u32>,
    lines: usize,
}
impl Default for Tasks {
    fn default() -> Tasks {
        Tasks::new(Done::default())
    }
}

/// Where to look for a kind, as the biologist puts it.
fn hint(kind: Kind) -> &'static str {
    match kind {
        Damsel => "Damselfish. Blue, tiny, furious. They hang over the tops of the rocks.",
        Angel => "Angelfish. Yellow and blue, flat as a plate, and they know they look good.",
        Wrasse => "The parrot wrasse. Green and pink. You will think your camera is broken.",
        Anthias => "Anthias. The orange cloud over the biggest rock.",
        Grouper => "A grouper. Brown, grumpy, near the bottom. Like my old professor.",
        Landlord => "And the Landlord. An old grouper as long as a sofa. He has more hooks in his lip than I have degrees.",
        Barracuda => "Barracuda. It will come and stare at you. Stare back.",
        Ray => "A stingray. Look for two eyes in the sand. Then do not step there.",
        Moray => "A moray, in a hole at the foot of a rock. The open mouth is only breathing.",
        Octopus => "An octopus. If you do not see one, one sees you. It sits on top of the rocks and pretends to be them.",
        Turtle => "A sea turtle. It has to go up for air, just like you, only with more dignity.",
        Lobster => "A lobster. By day it stays in at the foot of the rocks. It comes out at night, like the rest of the harbour.",
        Crab => "A crab. The beach behind the mole counts as well.",
        Starfish => "A starfish. The only one on the list that waits for you.",
        Seahorse => "Seahorses. They hold on to the sea fans. Look close.",
        ReefShark => "A reef shark. It keeps its distance, so be quick. And no, it does not want you.",
        _ => "",
    }
}

impl Tasks {
    pub fn new(done: Done) -> Tasks {
        let trip = Trip { leg: Leg::Ashore, alone: 0.0, said: 0 };
        Tasks { done, trip, ready: true, cut: 0.0, winds: 0.0, called: None, lines: 0 }
    }

    /// Once a frame: who is in a net today, and that people hear of it.
    pub fn step(&mut self, s: &Senses, life: &mut Life, dt: f32, told: &mut Told) {
        self.winds -= dt;
        let net = self.done.net(s.day);
        if (net == Some(Turtle)) != life.turtle_netted {
            life.catch(net == Some(Turtle), s);
        }
        if (net == Some(Whale)) != life.pod.netted().is_some() {
            life.pod.catch(net == Some(Whale));
        }
        let free = s.hero.is_some_and(|h| !h.busy);
        if let Some(kind) = net
            && self.called != Some(s.day)
            && free
            && (7.0..20.0).contains(&s.hour)
            && by_the_water(s.eye.at)
        {
            self.called = Some(s.day);
            let lines = match kind {
                Whale => {
                    ["A young whale lies in an old net in the outer bay.", "The others wait beside it. Bring a boat, a knife and patience."]
                }
                _ => [
                    "A turtle hangs in an old net under the yellow buoy at the reef.",
                    "It cannot come up by itself. Who has a diving mask?",
                ],
            };
            told.speak_twice(RADIO, lines);
        }
    }

    /// What can be done here now, with the rank of the prompt. `falk` and `halm` are where those two stand.
    pub fn offer(&self, s: &Senses, life: &Life, falk: Option<Vec3>, halm: Option<Vec3>) -> Option<(u8, String, Deed)> {
        let h = s.hero.filter(|h| !h.busy)?;
        let near = |who: Option<Vec3>| h.on_foot && !h.swims && who.is_some_and(|w| w.distance(h.at) < 2.3);
        if near(falk) {
            return Some((PEOPLE, "E  TALK TO DR. FALK".into(), Deed::Talk));
        }
        if near(halm) {
            let open = self.trip.leg == Leg::Ashore && self.sails(s).is_none();
            return Some(if open {
                (PEOPLE, format!("E  WHALE TRIP  ${FARE}"), Deed::Book)
            } else {
                (PEOPLE, "E  TALK TO TOVE HALM".into(), Deed::Chat)
            });
        }
        if h.swims
            && let Some((kind, at)) = life.in_need()
        {
            let me = h.at + Vec3::Y * 0.9;
            let gap = match life.pod.netted() {
                Some(w) => {
                    let (a, b, round) = w.trunk();
                    let way = b - a;
                    let on = a + way * ((me - a).dot(way) / way.length_squared()).clamp(0.0, 1.0);
                    on.distance(me) - round
                }
                None => at.distance(me) - 0.4,
            };
            if gap < 1.9 {
                let share = (self.cut / CUT[usize::from(kind == Whale)] * 100.0) as u32;
                let text = if share == 0 { "HOLD E  CUT THE NET".into() } else { format!("HOLD E  CUT THE NET  {}%", share / 5 * 5) };
                return Some((24, text, Deed::Cut(kind)));
            }
        }
        // Crabs and starfish are on the beach, too.
        let there = if h.swims { s.under() } else { h.on_foot && on_beach(flat(h.at)) };
        if self.done.asked && there && self.winds <= 0.0 {
            let seen = life.sight(s, LENS, &|k| k.facts().reef && self.done.seen & k.bit() == 0)?;
            return Some((21, format!("E  PHOTOGRAPH THE {}", seen.kind.title().to_uppercase()), Deed::Photo(seen)));
        }
        None
    }

    /// Why no boat goes out now.
    fn sails(&self, s: &Senses) -> Option<&'static str> {
        if !(7.0..19.0).contains(&s.hour) {
            Some("Not in the dark. The whales manage without light. I do not.")
        } else if s.rain > 0.65 {
            Some("In this weather? You would only see your own breakfast.")
        } else if !self.ready {
            Some("Not now. The boat is not lying as it should, and I do not sail before it does. Ask me again in a minute.")
        } else {
            None
        }
    }

    /// The key was pressed on an offer.
    pub fn act(&mut self, deed: Deed, s: &Senses, cash: i64, told: &mut Told) {
        match deed {
            Deed::Talk => self.report(s, told),
            Deed::Photo(seen) => {
                self.winds = 0.9;
                self.done.seen |= seen.kind.bit();
                told.add(News::Photo { kind: seen.kind, at: seen.at });
                let all = list().count();
                let count = self.done.count();
                told.add(News::Reply(format!("{}  {count} OF {all}", seen.kind.title().to_uppercase())));
                if count == ENOUGH {
                    told.add(News::Tell("Enough for Dr. Falk's report. She is on the south pontoon.".into()));
                } else if count as usize == all {
                    told.add(News::Tell("That is every kind on the list. Dr. Falk will not believe it.".into()));
                }
            }
            // The net takes time: see `hold`.
            Deed::Cut(_) => {}
            Deed::Book => {
                if cash < FARE {
                    told.add(News::Reply(format!("THE TRIP IS ${FARE}")));
                    told.speak(HALM, "The whales are free. The diesel is not.", 3.5);
                    return;
                }
                told.add(News::Pay { amount: -FARE, why: "whale trip" });
                told.speak(HALM, "Hop in when I am at the wheel. If it is small and grey and has a letter on it, it is a buoy.", 5.0);
                self.trip = Trip { leg: Leg::Boarding(75.0), alone: 0.0, said: 0 };
            }
            Deed::Chat => {
                let busy = "Get in, then. The whales will not come up the pontoon.";
                told.speak(HALM, self.sails(s).filter(|_| self.trip.leg == Leg::Ashore).unwrap_or(busy), 4.0);
            }
        }
    }

    /// The key is held on the net, or let go of. True once it is open.
    pub fn hold(&mut self, kind: Option<Kind>, s: &Senses, life: &mut Life, dt: f32, told: &mut Told) -> bool {
        let Some(kind) = kind else {
            self.cut = (self.cut - 0.4 * dt).max(0.0);
            return false;
        };
        let whale = usize::from(kind == Whale);
        let before = self.cut;
        self.cut += dt;
        if (before / 0.7).floor() != (self.cut / 0.7).floor() {
            told.sound("stroke", s.eye.at, 0.5, 1.4);
        }
        if self.cut < CUT[whale] {
            return false;
        }
        self.cut = 0.0;
        self.done.freed += 1;
        self.done.day = Some(s.day);
        if kind == Whale {
            life.pod.catch(false);
        } else {
            life.catch(false, s);
        }
        told.add(News::Pay { amount: FREED[whale], why: "reef fund" });
        told.add(News::Reply("FREE".into()));
        let lines = match kind {
            Whale => ["The young one is under way again. The reef fund pays you.", "The whales only look. It was a long look, though."],
            _ => ["That turtle will be older than all of us one day.", "The reef fund says thank you, in money."],
        };
        told.speak_twice(RADIO, lines);
        true
    }

    /// With the biologist: she explains, she pays, or she tells where to look.
    fn report(&mut self, s: &Senses, told: &mut Told) {
        let done = &mut self.done;
        if !done.asked {
            done.asked = true;
            told.speak_twice(
                FALK,
                [
                    "You dive? Good. I count what lives on the reef, and water scares me.",
                    "Take my camera to the yellow buoy, straight east. Bring me sixteen kinds.",
                ],
            );
            told.add(News::Tell(format!("Dr. Falk's camera: under water, E takes a picture. ${EACH} for each kind.")));
            return;
        }
        let (count, all) = (done.count(), list().count() as u32);
        let new = count.saturating_sub(done.paid);
        let extra: i64 = if done.bonus < 2 && count == all {
            // Whoever brings all at once gets both.
            BONUS[done.bonus as usize..].iter().sum()
        } else if done.bonus < 1 && count >= ENOUGH {
            BONUS[0]
        } else {
            0
        };
        if new > 0 {
            told.add(News::Pay { amount: EACH * i64::from(new) + extra, why: "reef survey" });
            done.paid = count;
            let text = if count == all {
                done.bonus = 2;
                "All sixteen. Even the Landlord. I shall name something after you. Something small, with legs."
            } else if extra > 0 {
                done.bonus = 1;
                "That makes a report. The ministry will put it in a drawer, but it will be a good drawer."
            } else if new > 3 {
                "Sharp, and in colour. You have done this before, or you hold your breath out of spite."
            } else {
                "Good, that one was missing. Here is your money. Yes, it is damp. Everything here is."
            };
            told.speak(FALK, text, 6.0);
            return;
        }
        if count == all {
            told.speak(
                FALK,
                if done.net(s.day).is_some() {
                    "The list is done. But there is a net out there today, and the radio sounds worried."
                } else {
                    "The list is done. Go and look at them without a camera. They are better that way."
                },
                5.0,
            );
            return;
        }
        // The next one that is missing, another one each time.
        let missing: Vec<Kind> = list().filter(|k| done.seen & k.bit() == 0).collect();
        self.lines += 1;
        told.speak(FALK, hint(missing[self.lines % missing.len()]), 5.5);
    }

    /// The whale boat goes its way. Gives where to steer, and nothing while it lies at the pontoon.
    pub fn sail(&mut self, a: &Aboard, life: &Life, dt: f32, told: &mut Told) -> Option<Steer> {
        let trip = &mut self.trip;
        let pod = &life.pod;
        if trip.leg == Leg::Ashore {
            return None;
        }
        if a.robbed {
            told.speak(HALM, "That is my boat! And that was my good jacket!", 4.0);
            trip.leg = Leg::Ashore;
            return None;
        }
        // Nobody to sail it: shot, or in the water with everybody else.
        let boards = matches!(trip.leg, Leg::Boarding(_));
        if !(if boards { a.fit } else { a.skipper }) {
            if boards {
                told.add(News::Pay { amount: FARE, why: "whale trip" });
            }
            trip.leg = Leg::Ashore;
            return None;
        }
        // Whoever is in the water with the young whale's net gets the time it takes.
        trip.alone = if a.player { 0.0 } else { trip.alone + dt * if pod.netted().is_some() { 0.2 } else { 1.0 } };
        let far = a.boat.distance(pod.middle());
        let quits = trip.alone > 20.0 && matches!(trip.leg, Leg::Out | Leg::Watch(_));
        if quits {
            told.speak(HALM, "Passenger overboard, and quite on purpose. I am going home.", 4.0);
            trip.leg = Leg::Home(0.0);
        }
        trip.leg = match trip.leg {
            Leg::Boarding(_) if a.skipper && a.player => {
                told.speak(HALM, "There are three of them out there. When you see a cloud where no cloud should be, that is breath.", 6.0);
                Leg::Out
            }
            Leg::Boarding(left) if left < dt => {
                told.add(News::Pay { amount: FARE, why: "whale trip" });
                told.speak(HALM, "Changed your mind? Here is your money. The whales will take it personally.", 4.5);
                Leg::Ashore
            }
            Leg::Boarding(left) => Leg::Boarding(left - dt),
            Leg::Out if far < 78.0 => {
                told.speak(HALM, "There! I cut the engine down. We watch, we do not chase.", 4.5);
                Leg::Watch(85.0)
            }
            Leg::Watch(left) => {
                let next = [60.0, 32.0].get(usize::from(trip.said)).is_some_and(|at| left < *at);
                if next {
                    let line = [
                        "The big one is a grandmother. She has been coming here since before the harbour had a crane.",
                        "When the tail comes up, she goes deep. When the nose comes up, hold on to your hat.",
                    ][usize::from(trip.said)];
                    trip.said += 1;
                    told.speak(HALM, line, 5.5);
                }
                if left < dt && a.player {
                    self.done.trips += 1;
                    told.speak(HALM, "That was that. Nobody ever says much on the way back.", 4.5);
                    Leg::Home(0.0)
                } else {
                    Leg::Watch((left - dt).max(0.0))
                }
            }
            Leg::Home(so_far) => {
                let tied = a.boat.distance(BERTH) < 6.0 && a.speed < 1.2;
                if tied {
                    told.speak(HALM, "Home. Mind the gap, it is wet.", 3.5);
                }
                // Something is in the way for good: then it ends out here, and the next boat is a new one.
                if tied || so_far > 400.0 { Leg::Ashore } else { Leg::Home(so_far + dt) }
            }
            other => other,
        };
        match trip.leg {
            Leg::Ashore => None,
            Leg::Boarding(_) => Some(Steer { to: a.boat, pace: 0.0, stop: 30.0 }),
            // Somebody is in the water: it waits, for nobody swims as fast as a whale.
            Leg::Out | Leg::Watch(_) if !a.player => Some(Steer { to: a.boat, pace: 0.0, stop: 30.0 }),
            // Out along the pontoon first: another boat may lie beside it.
            Leg::Out => {
                let clear = a.boat.x > APPROACH.x - 12.0;
                Some(Steer {
                    to: if clear { round_reef(a.boat, pod.view()) } else { APPROACH },
                    pace: if clear { 0.8 } else { 0.35 },
                    stop: 8.0,
                })
            }
            Leg::Watch(_) => Some(Steer { to: pod.view(), pace: 0.3, stop: 9.0 }),
            Leg::Home(_) => {
                let near = a.boat.distance(APPROACH);
                let inside = a.boat.x < APPROACH.x + 6.0 && (a.boat.y - BERTH.y).abs() < 16.0;
                Some(if inside {
                    Steer { to: BERTH, pace: 0.22, stop: 3.0 }
                } else {
                    Steer { to: round_reef(a.boat, APPROACH), pace: if near < 70.0 { 0.35 } else { 0.8 }, stop: 4.0 }
                })
            }
        }
    }
}

/// Where the net of today is, once the radio has told of it.
pub fn net_mark(tasks: &Tasks, life: &Life, day: u32) -> Option<Vec2> {
    life.in_need().filter(|_| tasks.called == Some(day)).map(|(_, at)| flat(at))
}
