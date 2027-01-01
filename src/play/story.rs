//! What a script needs to play a mission from its start to its end: straight to any mission, every step told with its time, and boats,
//! aircraft and the water with real keys.
//!
//! `clear metres s`: stands there until no officer has been this near for two seconds, and goes on after so many in any case, as one
//! who is about to take a car looks round first.

use super::{
    pilot::{self, Now},
    *,
};
use bevy::math::Vec3Swizzles;
use oc_air::{
    spec::{IDS, Spec},
    wants::FlightNow,
};
use oc_missions::wants::{AirUnit, SetWanted, StartAt, Step};
use oc_police::wants::Helicopter;

#[derive(SystemParam)]
pub(super) struct Tale<'w, 's> {
    step: Res<'w, Step>,
    gauge: Res<'w, FlightNow>,
    start: MessageWriter<'w, StartAt>,
    started: MessageReader<'w, 's, MissionStarted>,
    ended: MessageReader<'w, 's, MissionEnded>,
    says: MessageReader<'w, 's, Say>,
    meet: MessageWriter<'w, oc_encounters::wants::StartTale>,
    met: MessageReader<'w, 's, oc_encounters::wants::EncounterNews>,
    folk: Option<ResMut<'w, oc_people::plugin::People>>,
    traffic: Option<Res<'w, oc_traffic::plugin::Traffic>>,
    copters: Query<'w, 's, (&'static Body, &'static Helicopter)>,
    /// The mission sends for one.
    air: Res<'w, AirUnit>,
    heat: MessageReader<'w, 's, SetWanted>,
}
impl Tale<'_, '_> {
    /// The nearest helicopter of the police that is no wreck.
    fn copter(&self, me: Vec3) -> Option<(Vec3, Helicopter)> {
        let up = self.copters.iter().filter(|h| !h.1.wreck).map(|(b, h)| (b.at, *h));
        up.min_by(|a, b| a.0.distance(me).total_cmp(&b.0.distance(me)))
    }
}

#[derive(Default)]
pub(super) struct Told {
    step: Step,
    since: f64,
    left: Option<f32>,
    /// The mission that began last, and how the last one ended.
    began: String,
    end: Option<bool>,
    /// Those won since the last chapter: some go on into the next by themselves.
    wins: Vec<String>,
    /// The small event of the street that began last.
    met: &'static str,
    /// Where that was; its mark on the map comes only when one is near.
    met_at: Vec2,
    /// Until when the lines so far take to read, and how far they ever were behind what happens.
    read_by: f64,
    behind: f64,
    /// Metres a second upwards, one frame ago.
    climb: f32,
    /// Steps that went wrong: after some of them a story script stops, for the rest is no use.
    wrong: usize,
    /// The city did not offer the mission that comes next.
    broken: bool,
    /// When `next` last did something for the player.
    sent: f32,
    /// It plays a mission. Every other script goes on whatever went wrong.
    story: bool,
    /// It has a mission to win, so a lost one ends its drives.
    mission: bool,
    /// When the next word about the helicopter is due, and whether its crew saw the player last.
    air_at: f64,
    air_saw: bool,
    /// There were stars in this step, and then none any more.
    had_stars: bool,
    lost_stars: bool,
}

impl Told {
    pub fn of(script: &std::path::Path) -> Told {
        let name = script.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let mission = ["main-", "end-", "side-", "story-", "whole-"].iter().any(|kind| name.starts_with(kind));
        Told { story: name.starts_with("story-"), mission, ..Told::default() }
    }

    /// The mission is lost, and the script did not wait for that with `lost`.
    pub fn lost(&self) -> bool {
        self.mission && self.end == Some(false)
    }

    /// How this mission ended, if it is the one that began last.
    pub fn over(&self, id: &str) -> Option<bool> {
        if self.wins.iter().any(|w| w == id) {
            return Some(true);
        }
        self.end.filter(|_| !id.is_empty() && self.began == id)
    }

    pub fn forget(&mut self) {
        self.end = None;
        self.began.clear();
        self.wins.clear();
    }

    /// Tells of every step: how long it took, and what was left of its time.
    pub fn watch(&mut self, tale: &mut Tale, goal: &Goal, now: f64) {
        // Only these are shown however late they are.
        for s in tale.says.read().filter(|s| s.kind == Spoken::Mission) {
            let seconds = if s.seconds > 0.0 { s.seconds } else { oc_missions::run::line_seconds(&s.text) };
            let wait = (self.read_by - now).max(0.0);
            if wait > 6.0 {
                println!("{now:7.1}  LATE by {wait:.0} s: {}", s.text);
            }
            self.behind = self.behind.max(wait);
            self.read_by = self.read_by.max(now) + f64::from(seconds);
        }
        if *tale.step != self.step {
            let left = self.left.map_or(String::new(), |l| format!(" with {l:.0} s left"));
            if !self.step.mission.is_empty() {
                println!("{now:7.1}  STEP {} of {} done after {:.0} s{left}", self.step.goal + 1, self.step.of, now - self.since);
            }
            self.step.clone_from(&tale.step);
            self.since = now;
            (self.had_stars, self.lost_stars) = (false, false);
            if !self.step.mission.is_empty() {
                println!("{now:7.1}  STEP {} of {} of {} begins", self.step.goal + 1, self.step.of, self.step.mission);
            }
        }
        self.left = goal.seconds_left;
        for m in tale.met.read() {
            (self.met, self.met_at) = (if m.ended.is_none() { m.id } else { "" }, flat(m.at));
            println!("{now:7.1}  ENCOUNTER {} {} at {:.0}", m.id, m.ended.unwrap_or("begins"), m.at);
        }
        for s in tale.started.read() {
            (self.began, self.end) = (s.id.clone(), None);
        }
        for e in tale.ended.read() {
            self.end = Some(e.won);
            if e.won {
                self.wins.push(e.id.clone());
            }
            println!("{now:7.1}  the lines were at most {:.0} s behind", std::mem::take(&mut self.behind));
        }
    }

    /// During a mission: every two seconds how far off the helicopter is, at once when its crew sees the player or no longer does, and
    /// whenever the story asks for stars, above all when it has to put them back because the police lost the player.
    pub fn air(&mut self, tale: &mut Tale, me: Vec3, stars: u8, now: f64) {
        self.lost_stars |= self.had_stars && stars == 0;
        self.had_stars |= stars > 0;
        for s in tale.heat.read() {
            let into = now - self.since;
            if s.stars > 0 && std::mem::take(&mut self.lost_stars) {
                println!("{now:7.1}  AIR {into:.1} s into the step the story puts {} stars back", s.stars);
            } else {
                println!("{now:7.1}  AIR {into:.1} s into the step the story asks for {} stars", s.stars);
            }
        }
        let copter = tale.copter(me);
        let sees = copter.is_some_and(|c| c.1.sees);
        if self.step.mission.is_empty() || now < self.air_at && sees == self.air_saw || copter.is_none() && tale.air.0.is_none() {
            self.air_saw = sees;
            return;
        }
        (self.air_at, self.air_saw) = (now + 2.0, sees);
        let called = if tale.air.0.is_some() { "called" } else { "not called" };
        let Some((at, h)) = copter else {
            println!("{now:7.1}  AIR {called}, none there, {stars} stars");
            return;
        };
        let (across, up) = (flat(at).distance(flat(me)), at.y - me.y);
        let light = if h.lit { format!("light {:.0} m off", h.beam.distance(me)) } else { "no light".into() };
        let sight = if sees { "sees the player" } else { "does not see the player" };
        println!("{now:7.1}  AIR {called}, {:.0} m off ({across:.0} across, {up:.0} up), {light}, {sight}, {stars} stars", at.distance(me));
    }

    /// Every second who of the story is on their feet near by and which way they look, for steps that must stay unseen;
    /// and the nearest officer on foot.
    pub fn eyes(&self, w: &World) {
        if self.step.mission.is_empty() || w.clock.seconds % 1.0 >= f64::from(w.dt) {
            return;
        }
        let near = |p: &&Man| p.role == Role::Story && !p.dead && p.seated.is_none() && flat(p.at).distance(w.at()) < 40.0;
        let told: Vec<_> = w.people.iter().filter(near).map(|p| format!("{:.0} looks {:.0}", flat(p.at), p.yaw.to_degrees())).collect();
        if !told.is_empty() {
            println!("{:7.1}  EYES me {:.0}, {}", w.clock.seconds, w.at(), told.join(", "));
        }
        // And how much room there is to the police on foot, who can put the cuffs on.
        let foot = w.people.iter().filter(|p| p.role == Role::Officer && !p.dead && p.seated.is_none()).map(|p| flat(p.at));
        let far: Vec<_> = foot.map(|at| (at.distance(w.at()), at)).filter(|f| f.0 < 100.0).collect();
        if let Some((m, at)) = far.iter().min_by(|a, b| a.0.total_cmp(&b.0)).filter(|_| w.wanted.stars > 0) {
            println!("{:7.1}  LAW {m:.1} m off at {at:.0}, {} on foot", w.clock.seconds, far.len());
        }
    }

    /// A step of the script. `None` when it is not one of these, else whether it is done and whether it worked.
    pub fn go(
        &mut self,
        play: &mut Play,
        w: &World,
        (tale, send, hands): (&mut Tale, &mut Send, &mut Hands),
        line: &str,
        first: bool,
    ) -> Option<Option<bool>> {
        let words: Vec<&str> = line.split_whitespace().collect();
        let number = |i: usize, otherwise: f32| words.get(i).and_then(|w| w.parse::<f32>().ok()).unwrap_or(otherwise);
        let word = |i: usize| words.get(i).copied().unwrap_or("");
        let text = line.splitn(3, ' ').nth(2).unwrap_or("");
        let t = play.t;
        let to = Vec2::new(number(1, 0.0), number(2, 0.0));
        let own = w.car();
        let craft = own.filter(|c| IDS.contains(&c.vehicle.model.as_str()));
        let boat = own.filter(|c| oc_water::wants::is_boat(&c.vehicle.model));
        let gauge = tale.gauge.0.as_ref();
        let now = own.map(|c| Now {
            at: c.at,
            yaw: c.yaw,
            velocity: c.velocity,
            height: gauge.map_or(0.0, |g| g.height),
            roll: gauge.map_or(0.0, |g| g.roll),
            lift: if first { 0.0 } else { (c.velocity.y - self.climb) / w.dt.max(0.001) },
        });
        self.climb = own.map_or(0.0, |c| c.velocity.y);
        // Keys for a helm; done when there.
        let mut steer = |(keys, there): (Vec<KeyCode>, bool), most: f32| {
            hands.keys.extend(keys);
            if there { Some(true) } else { (t > most).then_some(false) }
        };
        let done = match word(0) {
            "mission" => {
                if first {
                    self.began.clear();
                    self.end = None;
                    tale.start.write(StartAt { id: word(1).into(), tags: words.iter().skip(2).map(|t| t.to_string()).collect() });
                }
                // Not at once: another mission's start may have been right here.
                if w.prompt.text.starts_with("E  START") && t > 0.5 && t % 1.0 < 0.12 {
                    hands.keys.push(KeyCode::KeyE);
                }
                if self.began == word(1) { Some(true) } else { (t > 20.0).then_some(false) }
            }
            "next" => {
                if first {
                    self.began.clear();
                    (self.end, self.wrong, self.sent) = (None, 0, 0.0);
                    self.broken = false;
                    println!("{:7.1}  NEXT {}", w.clock.seconds, word(1));
                }
                let ring = w.blips.0.get(&format!("missions/{}", word(1))).map(|b| flat(b.at));
                let there = ring.is_some_and(|r| r.distance(w.at()) < 1.5) && w.me.seated.is_none();
                if self.began == word(1) {
                    Some(!self.broken)
                } else if t > 90.0 {
                    if !std::mem::replace(&mut self.broken, true) {
                        println!("{:7.1}  NEXT {} IS NOT OFFERED, ring {ring:?}", w.clock.seconds, word(1));
                        tale.start.write(StartAt { id: word(1).into(), tags: words.iter().skip(2).map(|t| t.to_string()).collect() });
                    }
                    if w.prompt.text.starts_with("E  START") && t % 1.0 < 0.12 {
                        hands.keys.push(KeyCode::KeyE);
                    }
                    (t > 110.0).then_some(false)
                } else {
                    if w.wanted.stars > 0 && t > 15.0 && t - self.sent > 5.0 {
                        println!("{:7.1}  NEXT with {} stars, taken away", w.clock.seconds, w.wanted.stars);
                        self.sent = t;
                        send.calm.write(oc_police::wants::ClearStars);
                    } else if let Some(ring) =
                        ring.filter(|_| !there && w.wanted.stars == 0 && w.me.act != Act::Cuffed && t - self.sent > 4.0)
                    {
                        self.sent = t;
                        play.land = Some((ring, 0.0));
                    }
                    if !w.menu.owner.is_empty() && t % 2.0 < 0.1 {
                        hands.keys.push(KeyCode::Backspace);
                    } else if there && w.prompt.text.starts_with("E  START") && t % 1.0 < 0.12 {
                        hands.keys.push(KeyCode::KeyE);
                    }
                    None
                }
            }
            "encounter" => {
                if first {
                    self.met = "";
                    tale.meet.write(oc_encounters::wants::StartTale { id: word(1).into() });
                }
                if self.met == word(1) { Some(true) } else { (t > number(2, 26.0)).then_some(false) }
            }
            // To whatever it has marked on the map, and before that to where it began.
            "meet-event" => {
                let mark = w.blips.0.get("encounters/now").map(|b| flat(b.at));
                let there = mark.is_some_and(|m| m.distance(w.at()) < number(2, 2.6));
                let first_way = (!self.met.is_empty() && self.met_at.distance(w.at()) > 12.0).then_some(self.met_at);
                if let Some(to) = mark.or(first_way).filter(|_| !there) {
                    match w.me.seated {
                        Some(_) => {
                            play.skip = word(3) == "hop";
                            play.travel(w, hands, to, 13.0);
                        }
                        None => _ = play.walk(w, hands, to, word(3) == "run", 0.8),
                    }
                }
                if there || self.met.is_empty() { Some(there) } else { (t > number(1, 60.0)).then_some(false) }
            }
            // Runs after its mark until it is over, and taps E whenever the hint line has one of these words.
            "see-out" => {
                let mark = w.blips.0.get("encounters/now").map(|b| flat(b.at));
                if let Some(to) = mark.filter(|_| w.me.seated.is_none()) {
                    play.walk(w, hands, to, true, 1.2);
                }
                if text.split('|').any(|x| w.prompt.text.contains(x)) && t % 1.0 < 0.12 {
                    hands.keys.push(KeyCode::KeyE);
                }
                if self.met.is_empty() { Some(true) } else { (t > number(1, 60.0)).then_some(false) }
            }
            "over" => {
                if self.met.is_empty() {
                    Some(true)
                } else {
                    (t > number(1, 60.0)).then_some(false)
                }
            }
            // Somebody steals a car: the thief at it, or the car they drive.
            "thief" => {
                if first
                    && word(1) == "soon"
                    && let Some(folk) = &mut tale.folk
                {
                    folk.thefts.soon();
                }
                let who = tale.folk.as_ref().and_then(|f| f.thefts.thief());
                let man = who.and_then(|id| w.people.iter().find(|p| p.id.to_bits() == id)).map(|p| p.at);
                let taken = tale.traffic.as_ref().and_then(|t| t.stolen().find(|s| s.1)).map(|s| s.0);
                let car = taken.and_then(|id| w.cars.iter().find(|c| c.id == id)).map(|c| c.at);
                if first || t % 5.0 < w.dt {
                    let of =
                        |at: Option<Vec3>| at.map_or("nowhere".into(), |p| format!("at {:.0}, {:.0} m off", flat(p), p.distance(w.me.at)));
                    let does = tale.traffic.as_ref().zip(taken).map_or(String::new(), |(t, car)| format!(" that {}", t.does(car)));
                    println!("{:7.1}  THIEF on foot {}, in a car {}{does}", w.clock.seconds, of(man), of(car));
                    if let Some(folk) = tale.folk.as_mut().filter(|_| who.is_none() && taken.is_none()) {
                        println!("{:7.1}  THIEF nobody now: {}", w.clock.seconds, folk.thefts.tells(w.clock.seconds));
                        // The last one gave up, as they may: another one, for whoever waits to see them drive off.
                        if word(1) == "drives" && folk.thefts.waits(w.clock.seconds) > 5.0 {
                            folk.thefts.soon();
                        }
                    }
                }
                let so = match word(1) {
                    "soon" => who.is_some(),
                    "drives" => taken.is_some(),
                    "over" => who.is_none() && taken.is_none(),
                    "look" => {
                        if let Some(at) = man.or(car) {
                            play.look(w, hands, at + Vec3::Y);
                        }
                        t > 1.0 && (man.is_some() || car.is_some())
                    }
                    "upto" => {
                        if let Some(at) = man {
                            // From far off nobody gets there in time: set down nearer to them once.
                            let far = first && at.distance(w.me.at) > 20.0;
                            let near = if far { place_near(w, at) } else { None };
                            if let Some(p) = near {
                                let yaw = (at.x - p.x).atan2(at.z - p.y);
                                send.teleport.write(Teleport { who: w.me.id, at: Vec3::new(p.x, 0.3, p.y), yaw });
                            } else {
                                play.walk(w, hands, flat(at), true, 1.8);
                            }
                        }
                        w.prompt.text.contains("STEP IN")
                    }
                    _ => false,
                };
                if so { Some(true) } else { (t > number(2, 30.0)).then_some(false) }
            }
            // Behind the broken-down car, against it with the key held, until it is over.
            "push" => {
                let rear = |c: &Wagon| flat(c.at) - Vec2::new(c.yaw.sin(), c.yaw.cos()) * 3.1;
                let mark = w.blips.0.get("encounters/now").map_or(w.at(), |b| flat(b.at));
                if let Some(car) = w.cars.iter().min_by(|a, b| rear(a).distance(mark).total_cmp(&rear(b).distance(mark))) {
                    let off = play.look(w, hands, car.at + Vec3::Y);
                    hands.keys.push(KeyCode::KeyE);
                    if off < 0.4 {
                        hands.keys.push(KeyCode::KeyW);
                    }
                }
                if self.met.is_empty() { Some(true) } else { (t > number(1, 30.0)).then_some(false) }
            }
            "again" => {
                if first {
                    self.began.clear();
                }
                if w.prompt.text.starts_with("E  ") && [" AGAIN", "START "].iter().any(|x| w.prompt.text.contains(x)) && t % 1.0 < 0.12 {
                    hands.keys.push(KeyCode::KeyE);
                }
                if self.began.is_empty() { (t > 30.0).then_some(false) } else { Some(true) }
            }
            "reach" | "onto" | "alongside" | "hop" => {
                let there = w.goal.text.to_lowercase().contains(&text.to_lowercase());
                // In the middle of a long game the way may be any, and what is let go by here is missing for all steps that follow.
                let most = number(1, 60.0) * if play.chapter.0.is_empty() || word(0) == "reach" { 1.0 } else { 3.0 };
                if there || self.end == Some(false) {
                    Some(there)
                } else if t > most {
                    // Out of time: a car is brought to a stop first, or it rolls on into whatever is there.
                    let rolls = word(0) != "reach" && boat.is_none() && craft.is_none();
                    let rolls = rolls && t < most + 6.0 && w.car().is_some_and(|c| c.velocity.length() > 1.0);
                    if rolls {
                        hands.keys.push(KeyCode::Space);
                    }
                    (!rolls).then_some(false)
                } else {
                    if word(0) != "reach" {
                        let ours = w.blips.0.iter().filter(|(k, _)| k.starts_with("missions/goal")).map(|(_, b)| flat(b.at));
                        let next = ours.min_by(|a, b| a.distance(w.at()).total_cmp(&b.distance(w.at())));
                        if let (Some(now), Some(next), Some(_)) = (&now, next, boat) {
                            // Whoever lies still out there is not run into.
                            let (near, stop) = if word(0) == "alongside" { (15.0, true) } else { (10.0, false) };
                            hands.keys.extend(pilot::sail(now, next, near, stop).0);
                        } else if craft.is_none() {
                            play.skip = word(0) == "hop";
                            play.follow(w, hands);
                            // Fallen off a pontoon that lies across the way there: back up on it.
                            if w.prompt.text.contains("CLIMB OUT") {
                                hands.keys.push(KeyCode::Space);
                            }
                        }
                    }
                    None
                }
            }
            "won" => self.end.or((t > number(1, 30.0)).then_some(false)),
            "lost" => {
                let lost = self.end.map(|won| !won);
                if lost == Some(true) {
                    self.end = None;
                }
                lost.or((t > number(1, 30.0)).then_some(false))
            }
            "sail" => match &now {
                // With a pace for the airboat, which slides.
                Some(n) if boat.is_some() && number(4, 0.0) > 0.0 => steer(pilot::slide(n, to, number(3, 5.0), number(4, 5.0)), 60.0),
                Some(n) if boat.is_some() => steer(pilot::sail(n, to, number(3, 5.0), word(4) == "stop"), 150.0),
                _ => Some(false),
            },
            // On under way, and looks round at the helicopter until it is in the picture.
            "air-unit" => {
                if let Some(n) = now.as_ref().filter(|_| boat.is_some()) {
                    hands.keys.extend(pilot::sail(n, to, 5.0, false).0);
                }
                let there = tale.copter(w.me.at).is_some_and(|(at, _)| {
                    play.look(w, hands, at);
                    let (way, ahead) = (at - w.view.eye, w.view.forward);
                    let across = way.xz().length();
                    // From a boat nobody looks up any further.
                    let steep = if boat.is_some() { 0.5 } else { 3.0 };
                    across < 90.0 && way.y < across * steep && way.xz().dot(ahead.xz().normalize_or_zero()) > across * 0.97
                });
                if there { Some(true) } else { (t > number(3, 20.0)).then_some(false) }
            }
            // Keeps the mouse on the nearest police helicopter, as a person does, and fires while it is in the picture: with `grip aim`
            // held, the left button goes down only when the crosshair is on the hull. Ends when it lies, or after the seconds given.
            "copter" => {
                let nearest = tale.copters.iter().min_by(|a, b| a.0.at.distance(w.me.at).total_cmp(&b.0.at.distance(w.me.at)));
                if let Some(at) = nearest.filter(|(_, h)| !h.wreck).map(|(b, _)| b.at) {
                    let off = play.look(w, hands, at);
                    if off < 0.05 && t % 0.4 < 0.15 {
                        hands.buttons.push(MouseButton::Left);
                    }
                }
                // Over when it lies shot down, or the seconds are.
                let lies = nearest.is_some_and(|(_, h)| h.wreck);
                (lies || t >= number(1, 10.0)).then_some(true)
            }
            // Waits until the nearest police helicopter lies shot down; fails when the seconds are over first.
            "downed" => {
                let nearest = tale.copters.iter().min_by(|a, b| a.0.at.distance(w.me.at).total_cmp(&b.0.at.distance(w.me.at)));
                let lies = nearest.is_some_and(|(_, h)| h.wreck);
                if lies { Some(true) } else { (t >= number(1, 30.0)).then_some(false) }
            }
            "taxi" => now.map_or(Some(false), |n| {
                // Not over those who cross in front of it, but nobody stops for soldiers who shoot.
                let ahead = Vec2::new(n.yaw.sin(), n.yaw.cos());
                let right = Vec2::new(-ahead.y, ahead.x);
                // How far before it and to its right somebody on foot is.
                let place = |p: &Man| {
                    let off = flat(p.at - n.at);
                    (off.dot(ahead), off.dot(right))
                };
                let on_foot = w.people.iter().filter(|p| !p.dead && p.seated.is_none()).map(place);
                let on_foot = on_foot.filter(|(along, side)| (0.0..9.0).contains(along) && side.abs() < 2.0);
                // The same of a car that stands or drives right before the bumper, but not of the police.
                let own = w.car().map(|c| (c.id, c.half));
                let before = |c: &Wagon| {
                    let (_, half) = own.filter(|(id, _)| *id != c.id && c.vehicle.keeper != Keeper::Police)?;
                    let nose = Vec2::new(c.yaw.sin(), c.yaw.cos());
                    let wide = |way: Vec2| nose.dot(way).abs() * c.half.z + nose.perp_dot(way).abs() * c.half.x;
                    let off = flat(c.at - n.at);
                    let (along, side) = (off.dot(ahead), off.dot(right));
                    let near = along > 0.0 && along - wide(ahead) < half.z + 2.5 && side.abs() < wide(right) + half.x - 0.1;
                    (near && (c.at.y - n.at.y).abs() < 2.0).then_some((along, side))
                };
                // Up to six seconds for whoever is in the way. Who sits or stands there for longer is passed: back a little, then round.
                let passes = play.quiet > 6.0;
                let manned = |c: &&Wagon| w.people.iter().any(|m| !m.dead && m.seated.is_some_and(|s| s.car == c.id));
                let cars = w.cars.iter().filter(|c| passes || manned(c)).filter_map(before);
                let crosses = on_foot.chain(cars).min_by(|a, b| a.0.total_cmp(&b.0));
                let (goal, mut to) = (to, to);
                if craft.is_none() && number(4, 5.0) < 10.0 {
                    play.quiet = if passes || crosses.is_some() { play.quiet + w.dt } else { 0.0 };
                    match crosses {
                        Some(_) if !passes => {
                            // The horn now and then.
                            let mut keys = vec![KeyCode::Space];
                            if t % 3.0 > 2.8 {
                                keys.push(KeyCode::KeyH);
                            }
                            return steer((keys, false), 90.0);
                        }
                        _ if passes && play.quiet < 8.0 => return steer((pilot::back(&n, 1.5), false), 90.0),
                        Some((along, side)) => {
                            if along < w.car().map_or(2.4, |c| c.half.z) + 1.6 && side.abs() < 1.2 {
                                // Still right before the bumper: back once more.
                                play.quiet = 6.5;
                                return steer((vec![KeyCode::Space], false), 90.0);
                            }
                            to = n.at.xz() + ahead * along + right * (side - 2.8 * if side < 0.0 { -1.0 } else { 1.0 });
                        }
                        None if play.quiet > 9.0 => play.quiet = 0.0,
                        None => {}
                    }
                }
                let (mut keys, mut there) = pilot::taxi(craft.is_some(), &n, to, number(3, 4.0), number(4, 5.0));
                // Beside somebody is not where it was to go.
                if to != goal {
                    there = n.at.xz().distance(goal) < number(3, 4.0);
                }
                if craft.is_none() && !there {
                    // Up against something it backs off for a moment, with the wheel the other way, and tries again.
                    if play.part < 0.0 {
                        play.part += w.dt;
                        let turned = |k: &KeyCode| match k {
                            KeyCode::KeyA => Some(KeyCode::KeyD),
                            KeyCode::KeyD => Some(KeyCode::KeyA),
                            _ => None,
                        };
                        keys = keys.iter().filter_map(turned).chain(pilot::back(&n, 2.5)).collect();
                    } else if n.along().abs() > 0.3 {
                        play.part = 0.0;
                    } else {
                        play.part += w.dt;
                        if play.part > 4.0 {
                            // An empty car is passed like one that waits for too long.
                            let car = w.cars.iter().find(|c| before(c).is_some()).map(|c| c.id);
                            play.part = -2.0;
                            if car.is_some() && number(4, 5.0) < 10.0 {
                                (play.part, play.quiet) = (0.0, 6.1);
                            }
                            let ahead = w.me.at + Vec3::new(ahead.x, 0.0, ahead.y) * 2.5;
                            play.say(w.clock.seconds, format!("stands at {:.1} and backs off; {}", n.at.xz(), w.hit(car, ahead)));
                        }
                    }
                }
                steer((keys, there), 90.0)
            }),
            // What there is to choose after the landing is not chosen with the keys that fly.
            "land" if !w.menu.owner.is_empty() => Some(true),
            "fly" | "land" => match (&now, craft) {
                (Some(n), Some(c)) => {
                    let spec = Spec::built_in(&c.vehicle.model);
                    let keys = match word(0) {
                        "fly" => pilot::fly(&spec, n, Vec3::new(to.x, number(2, 0.0), number(3, 0.0)), number(4, 50.0)),
                        _ => pilot::land(&spec, n, to, number(3, 0.0).to_radians()),
                    };
                    if t % 5.0 < w.dt {
                        let told =
                            format!("at {:.0}, {:.0} m/s, {:.0} m over ground, keys {:?}", n.at, n.velocity.length(), n.height, keys.0);
                        play.say(w.clock.seconds, told);
                    }
                    steer(keys, 150.0)
                }
                _ => Some(false),
            },
            "swim" => {
                let to = Vec3::new(to.x, number(2, 0.0), number(3, 0.0));
                let way = to - w.me.at;
                let off = play.look(w, hands, w.view.eye + Vec3::new(way.x, -0.19 * way.xz().length(), way.z).normalize_or_zero() * 20.0);
                if off < 0.5 && way.xz().length() > 0.8 {
                    hands.keys.extend([KeyCode::KeyW, KeyCode::ShiftLeft]);
                }
                // Two metres under the surface, of the sea or of the lake, one has to dive.
                let deep = match oc_sealife::places::level(to.xz()) {
                    top if top > -50.0 => top,
                    _ => SEA,
                } - 2.0;
                if way.y.abs() > 0.4 && to.y < deep || way.y > 0.4 && w.me.at.y < deep {
                    hands.keys.push(if way.y > 0.0 { KeyCode::Space } else { KeyCode::KeyC });
                }
                let level = to.y > deep || way.y.abs() < 1.5;
                if way.xz().length() < number(4, 2.0) && level { Some(true) } else { (t > number(5, 90.0)).then_some(false) }
            }
            "board" => self.board(play, w, hands, word(1), number(2, 45.0)),
            // After somebody who may not notice: near enough not to lose them, too far off to be seen.
            "tail" => {
                if first {
                    play.trace.clear();
                }
                let marks = w.blips.0.iter().filter(|(k, _)| k.starts_with("missions/goal")).map(|(_, b)| flat(b.at));
                let next = marks.min_by(|a, b| a.distance(w.at()).total_cmp(&b.distance(w.at())));
                let far = next.map_or(0.0, |m| m.distance(w.at()));
                let theirs = next.and_then(|m| w.cars.iter().find(|c| flat(c.at).distance(m) < 1.0));
                match (next, theirs) {
                    // Behind their car in traffic, and set down closer when it has all of the road.
                    (Some(_), Some(car)) if now.is_some() && far > 38.0 => {
                        play.jump = Some((flat(car.at) - Vec2::new(car.yaw.sin(), car.yaw.cos()) * 14.0, car.yaw));
                    }
                    (Some(them), _) if now.is_some() && far > number(1, 24.0) => {
                        play.drive(w, hands, them, 11.0, false);
                    }
                    (Some(_), _) if now.is_some() => hands.keys.push(KeyCode::Space),
                    // On foot in their steps, for they may cut across where the pavements go round the block.
                    (Some(them), _) => {
                        if play.trace.back().is_none_or(|last| last.distance(them) > 4.0) {
                            play.trace.push_back(them);
                        }
                        if let Some(here) = play.trace.iter().rposition(|step| step.distance(w.at()) < 2.0) {
                            play.trace.drain(..=here);
                        }
                        if far > number(1, 24.0) {
                            let next = play.trace.front().copied().unwrap_or(them);
                            play.walk(w, hands, next, far > number(1, 24.0) + 12.0, 1.0);
                        }
                    }
                    _ => {}
                }
                let there = w.goal.text.to_lowercase().contains(&text.to_lowercase());
                if there || self.end == Some(false) { Some(there) } else { (t > 240.0).then_some(false) }
            }
            // Round and round through some places until the goal after the bar is there: `laps 200 22 x z x z x z | hide the truck`; with
            // `| nostars` until nobody looks for the player.
            "laps" => {
                let (way, text) = line.split_once('|').unwrap_or((line, ""));
                let all: Vec<f32> = way.split_whitespace().skip(3).filter_map(|n| n.parse().ok()).collect();
                let spots: Vec<Vec2> = all.chunks_exact(2).map(|p| Vec2::new(p[0], p[1])).collect();
                let next = spots.iter().cycle().nth(play.part as usize).filter(|_| own.is_some());
                if let Some(next) = next
                    && play.drive(w, hands, *next, number(2, 20.0), false)
                {
                    play.part += 1.0;
                    play.say(w.clock.seconds, format!("laps: past {next:.0}"));
                }
                let there = match text.trim() {
                    "nostars" => w.wanted.stars == 0,
                    text => w.goal.text.to_lowercase().contains(&text.to_lowercase()),
                };
                if there || self.end == Some(false) { Some(there) } else { (t > number(1, 120.0)).then_some(false) }
            }
            // Low behind somebody who comes to stand at this place, and asleep with them: `hush x z s`.
            "hush" => {
                let guard = |p: &&Man| p.role == Role::Criminal && !p.dead;
                let turned = |p: &&Man| {
                    let off = w.at() - flat(p.at);
                    Vec2::new(p.yaw.sin(), p.yaw.cos()).dot(off) < -0.55 * off.length()
                };
                if play.target.is_none() {
                    // Not before they have turned their back.
                    let mut there = w.people.iter().filter(guard).filter(|p| flat(p.at).distance(to) < 0.8);
                    play.target = there.find(turned).map(|p| p.id);
                }
                hands.keys.push(KeyCode::KeyC);
                let them = w.people.iter().find(|p| Some(p.id) == play.target);
                if let Some(them) = them.filter(|p| p.act != Act::Limp)
                    && play.walk(w, hands, flat(them.at), false, 1.45)
                    && play.look(w, hands, them.at + Vec3::Y * 1.2) < 0.3
                    && turned(&them)
                    && t % 0.4 < 0.1
                {
                    hands.keys.push(KeyCode::KeyV);
                }
                if them.is_some_and(|p| p.act == Act::Limp) { Some(true) } else { (t > number(3, 90.0)).then_some(false) }
            }
            // After their car by the keys alone: never set down behind it, and never out of the car at a red light.
            "trail" => {
                let marks = w.blips.0.iter().filter(|(k, _)| k.starts_with("missions/goal")).map(|(_, b)| flat(b.at));
                let next = marks.min_by(|a, b| a.distance(w.at()).total_cmp(&b.distance(w.at())));
                let over = next.map_or(0.0, |m| m.distance(w.at()) - number(2, 16.0));
                match next {
                    Some(them)
                        if over > 0.0
                            && let Some(c) = w.car() =>
                    {
                        // To where they were, until they are well on from there, and while it stands or backs out not even then: with a
                        // new place at every moment the driver would begin anew each time, and never find out that it is stuck.
                        let old = play.road_to;
                        let left = old.distance(w.at());
                        let rolls = c.velocity.dot(Vec3::new(c.yaw.sin(), 0.0, c.yaw.cos())) > 1.0;
                        let moved = old.distance(them) > 25.0 || left < 25.0;
                        let stale = left < 10.0 || moved && (rolls || w.clock.seconds - play.road_at > 8.0);
                        play.drive(w, hands, if stale { them } else { old }, (4.0 + over * 0.7).min(19.0), false);
                    }
                    _ if own.is_some() => hands.keys.push(KeyCode::Space),
                    _ => {}
                }
                if t % 5.0 < w.dt {
                    play.say(w.clock.seconds, format!("trail at {:.0}, {:.0} m behind", w.at(), over + number(2, 16.0)));
                }
                let text = line.splitn(4, ' ').nth(3).unwrap_or("").to_lowercase();
                let there = w.goal.text.to_lowercase().contains(&text);
                if there || self.end == Some(false) { Some(there) } else { (t > number(1, 120.0)).then_some(false) }
            }
            "clear" => {
                let near = |p: &&Man| p.role == Role::Officer && !p.dead && p.at.distance(w.me.at) < number(1, 60.0);
                let some = w.people.iter().filter(near).count();
                play.part = if first || some > 0 { 0.0 } else { play.part + w.dt };
                let over = t > number(2, 40.0);
                if over {
                    play.say(w.clock.seconds, format!("{some} officers still near, and on it goes"));
                }
                (over || play.part > 2.0).then_some(true)
            }
            "behind" => {
                // In when nobody who watches looks that way, and not into their arms: who runs is heard at 7 m.
                let looks = |p: &&Man| {
                    let way = to - flat(p.at);
                    let far = way.length();
                    p.role == Role::Story
                        && !p.dead
                        && far < 30.0
                        && (far < 7.6 || Vec2::new(p.yaw.sin(), p.yaw.cos()).dot(way) > -0.2 * far)
                };
                if first {
                    play.part = 0.0;
                }
                if play.part > 0.0 || !w.people.iter().any(|p| looks(&p)) {
                    play.part = 1.0;
                }
                if play.part == 0.0 {
                    hands.keys.push(KeyCode::KeyC);
                }
                let there = play.part > 0.0 && play.walk(w, hands, to, true, 0.8);
                if there { Some(true) } else { (t > number(3, 60.0)).then_some(false) }
            }
            // Along the pavement before a patrol's eyes, until it says that the player should pull over.
            "patrol" => {
                play.part = if first { 0.0 } else { play.part - w.dt };
                let lately = play.heard.iter().rev().take_while(|h| h.0 > w.clock.seconds - 4.0);
                // Whoever comes for a crime does not say please.
                let told = lately.map(|h| &h.1).any(|h| h.contains("pull over, please"));
                let graph = tale.traffic.as_ref().map(|t| &t.street.graph);
                if let Some(c) = own
                    && let Some(graph) = graph
                    && !told
                {
                    let (nose, speed) = (Vec2::new(c.yaw.sin(), c.yaw.cos()), c.velocity.length());
                    if t % 2.0 < w.dt {
                        let tell = |p: &Wagon| {
                            let driver = if p.vehicle.seats[0].is_some() { "" } else { ", nobody at the wheel" };
                            let siren = if p.vehicle.siren { ", siren" } else { "" };
                            let (far, pace) = (p.at.distance(c.at), p.velocity.length());
                            format!("{:.0}, {far:.0} m off, {pace:.0} m/s{driver}{siren}", flat(p.at))
                        };
                        let near = w.cars.iter().filter(|p| p.vehicle.keeper == Keeper::Police && p.at.distance(c.at) < 300.0);
                        let all: Vec<String> = near.map(tell).collect();
                        println!("{:7.1}  PATROL me {:.0} at {speed:.0} m/s, police cars {all:?}", w.clock.seconds, flat(c.at));
                    }
                    // Not into anybody, and not on where no patrol is left to see it.
                    let reach = c.half.z + 1.5 + speed * speed / 12.0;
                    let chest = |on: f32| c.at.with_y(c.at.y + 0.6) + Vec3::new(nose.x, 0.0, nose.y) * on;
                    let clear = free_ahead(w, c.id, flat(c.at), nose, (0.0, reach)) && w.sees(chest(0.0), chest(reach + 0.5));
                    let drives = clear && w.cars.iter().any(|p| on_its_round(&p) && p.at.distance(c.at) < 70.0);
                    if play.part <= 0.0
                        && let Some((at, way)) = before_a_patrol(w, graph)
                    {
                        println!("{:7.1}  PATROL sees the player at {at:.0}", w.clock.seconds);
                        send.teleport.write(Teleport { who: c.id, at: Vec3::new(at.x, 0.3, at.y), yaw: way.x.atan2(way.y) });
                        // If nobody says a word in this time, once more somewhere else.
                        play.part = 5.0;
                    } else if play.part > 0.6 && play.part < 4.8 && drives {
                        if speed < 6.5 {
                            hands.keys.push(KeyCode::KeyW);
                        }
                    } else {
                        hands.keys.push(KeyCode::Space);
                        if play.part < 4.8 {
                            play.part = play.part.min(0.6);
                        }
                    }
                }
                if told { Some(true) } else { (t > number(1, 90.0) || own.is_none()).then_some(false) }
            }
            // On before a patrol's eyes, whatever it calls, until there is a star for it.
            "drive-on" => {
                play.part = if first { 1.0 } else { play.part + w.dt };
                if let Some(c) = own
                    && let Some(graph) = tale.traffic.as_ref().map(|t| &t.street.graph)
                {
                    let (at, nose, speed) = (flat(c.at), Vec2::new(c.yaw.sin(), c.yaw.cos()), c.velocity.length());
                    if speed > 4.5 {
                        play.part = play.part.min(0.0);
                    }
                    let blocked = !free_ahead(w, c.id, at, nose, (0.0, 14.0));
                    let spot = if play.part > 0.4 || blocked && play.part >= 0.0 { free_lane(w, graph, c) } else { None };
                    if let Some((to, way)) = spot {
                        // Nobody flees in a queue: over to a free piece of lane. A second and a half to get going again.
                        println!("{:7.1}  DRIVE-ON from {at:.0} on to {to:.0}", w.clock.seconds);
                        send.teleport.write(Teleport { who: c.id, at: Vec3::new(to.x, 0.2, to.y), yaw: way.x.atan2(way.y) });
                        play.part = -1.5;
                    } else if blocked {
                        hands.keys.push(KeyCode::Space);
                    } else {
                        if speed < 9.0 {
                            hands.keys.push(KeyCode::KeyW);
                        }
                        if let Some((lane, s, _)) = graph.nearest(at, Some(nose), 5.0) {
                            let to = (graph.edges[lane].path.sample(s + 9.0).0 - at).normalize_or(nose);
                            let right = to.dot(oc_traffic::graph::right_of(nose));
                            if right.abs() > 0.06 {
                                hands.keys.push(if right > 0.0 { KeyCode::KeyD } else { KeyCode::KeyA });
                            }
                        }
                    }
                }
                if w.wanted.stars > 0 {
                    Some(true)
                } else {
                    (t > number(1, 40.0) || own.is_none()).then_some(own.is_some() && word(2) == "on")
                }
            }
            "bring" => {
                if let Some(c) = own {
                    send.teleport.write(Teleport { who: c.id, at: Vec3::new(to.x, 0.3, to.y), yaw: number(3, 0.0).to_radians() });
                    play.driver = Driver::default();
                }
                Some(own.is_some())
            }
            "die" => {
                play.guard = false;
                let at = w.me.at + Vec3::Y * 1.2;
                send.hurt.write(Hurt { who: w.me.id, by: None, amount: 900.0, how: Harm::Fall, at, push: Vec3::ZERO });
                Some(true)
            }
            _ => return None,
        };
        if done == Some(false) {
            play.status(w, 0, 0);
            self.wrong += 1;
            if self.story && self.wrong >= 4 {
                // This one goes away as every step that is done.
                play.steps.truncate(1);
            }
        }
        Some(done)
    }

    /// Up to a car, a boat or an aircraft, over land or through the water, and in by the key the prompt names.
    fn board(&self, play: &mut Play, w: &World, hands: &mut Hands, model: &str, most: f32) -> Option<bool> {
        let near = |c: &&Wagon| c.vehicle.model == model && c.vehicle.shape > 0.05;
        // The mission's own first, then the nearest; the car the running goal needs beats both.
        let cars: Vec<(Entity, f32, bool)> = w.cars.iter().filter(near).map(|c| (c.id, c.at.distance(w.me.at), c.told)).collect();
        let Some(id) = pick_car(&cars, w.game.reach) else { return (play.t > most).then_some(false) };
        let car = w.cars.iter().find(|c| c.id == id)?;
        if let Some(seat) = w.me.seated {
            if seat.car != car.id {
                play.leave(w, hands);
            }
            return if seat.car == car.id { Some(true) } else { (play.t > most).then_some(false) };
        }
        let far = flat(car.at).distance(w.at());
        let line = if w.prompt.beside.is_empty() { &w.prompt.text } else { &w.prompt.beside };
        let offers = (line.starts_with("F ") || line.contains("TAKE THE HELM")) && !line.contains("GET OFF");
        // Not into the one next to it: the prompt for a boat names the nearest.
        let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
        let named = plain(line);
        let other = w.cars.iter().any(|c| c.vehicle.model != model && named.contains(&plain(&c.vehicle.model)));
        if w.game.reach.map_or(offers && !other && far < car.half.z + 3.0, |c| c == car.id) {
            if play.t % 0.8 < 0.15 {
                hands.keys.push(KeyCode::KeyF);
            }
        } else if w.me.at.y < -0.6 {
            // Through the water.
            let way = (flat(car.at) - w.at()).normalize_or_zero();
            if play.look(w, hands, w.view.eye + Vec3::new(way.x, -0.19, way.y) * 20.0) < 0.5 {
                hands.keys.extend([KeyCode::KeyW, KeyCode::ShiftLeft]);
            }
        } else {
            let left = Vec2::new(car.yaw.cos(), -car.yaw.sin());
            let side = if (w.at() - flat(car.at)).dot(left) < 0.0 { -1.0 } else { 1.0 };
            let door = flat(car.at) + left * side * (car.half.x + 0.75);
            let to = if w.at().distance(door) < 0.8 { flat(car.at) } else { door };
            play.walk(w, hands, to, true, 0.3);
        }
        (play.t > most).then_some(false)
    }
}

/// Which car `board` goes for: the one the running goal needs when it is of this model; else the nearest of the mission's own, or,
/// with none of those, the nearest of all. Each entry is the car, its distance to the player, and whether a mission put it there.
pub(super) fn pick_car(cars: &[(Entity, f32, bool)], reach: Option<Entity>) -> Option<Entity> {
    if let Some(id) = reach.filter(|id| cars.iter().any(|c| c.0 == *id)) {
        return Some(id);
    }
    let by = |told: bool| cars.iter().filter(move |c| c.2 == told).min_by(|a, b| a.1.total_cmp(&b.1)).map(|c| c.0);
    by(true).or_else(|| by(false))
}

/// A free place on the pavement some steps from somebody there, with nothing solid between.
pub(super) fn place_near(w: &World, them: Vec3) -> Option<Vec2> {
    (0..32).find_map(|i| {
        let (far, way) = (if i < 16 { 14.0 } else { 10.0 }, i as f32 * std::f32::consts::TAU / 16.0);
        let at = flat(them) + Vec2::new(way.sin(), way.cos()) * far;
        let ground = w.game.solids.ground(at, 1.0, 0.0);
        let chest = |p: Vec2, up: f32| Vec3::new(p.x, ground + up, p.y);
        let free = w.people.iter().all(|p| flat(p.at).distance(at) > 1.2) && w.cars.iter().all(|c| flat(c.at).distance(at) > 4.0);
        let open = [0.4, 1.2].iter().all(|up| w.sees(chest(at, *up), chest(flat(them), *up)));
        ((0.1..0.3).contains(&ground) && free && open).then_some(at)
    })
}

/// Nobody and no other car on a strip as wide as a lane, between so many metres before a place.
fn free_ahead(w: &World, own: Entity, at: Vec2, way: Vec2, (from, to): (f32, f32)) -> bool {
    let near = |p: Vec3, wide: f32| {
        let d = flat(p) - at;
        (from..to).contains(&d.dot(way)) && d.dot(oc_traffic::graph::right_of(way)).abs() < wide
    };
    !w.cars.iter().any(|c| c.id != own && near(c.at, 2.2)) && !w.people.iter().any(|p| p.seated.is_none() && near(p.at, 1.8))
}

/// The nearest place in a lane with a free way ahead, and which way it goes: so near that the police still take it for the same drive.
fn free_lane(w: &World, graph: &oc_traffic::graph::Graph, own: &Wagon) -> Option<(Vec2, Vec2)> {
    /// They let somebody go who is 15 m further from one moment to the next.
    const HOP: f32 = 13.0;
    let me = flat(own.at);
    let lanes = graph.edges.iter().filter(|e| e.lane && !e.way);
    let spots = lanes.flat_map(|e| {
        let (s, side) = e.path.project(me);
        let steps = if side.abs() < HOP { -3..4 } else { 0..0 };
        steps.map(move |i| s + i as f32 * 4.0).filter(move |s| (3.0..e.length() - 26.0).contains(s)).map(move |s| e.path.sample(s))
    });
    let fits = |(at, way): &(Vec2, Vec2)| at.distance(me) < HOP && free_ahead(w, own.id, *at, *way, (-7.0, 24.0));
    spots.filter(fits).min_by(|a, b| a.0.distance(me).total_cmp(&b.0.distance(me)))
}

/// A police car with somebody at the wheel who is not on a call.
fn on_its_round(c: &&Wagon) -> bool {
    c.vehicle.keeper == Keeper::Police && c.vehicle.seats[0].is_some() && !c.vehicle.siren
}

/// A free piece of pavement some way ahead of a patrol car that drives along a street, and which way it goes.
fn before_a_patrol(w: &World, graph: &oc_traffic::graph::Graph) -> Option<(Vec2, Vec2)> {
    /// So far ahead of the patrol, wherever there is room first, and so long.
    const AHEAD: [f32; 4] = [28.0, 22.0, 35.0, 42.0];
    const LONG: f32 = 20.0;
    w.cars.iter().filter(|c| on_its_round(c) && c.velocity.length() > 3.0).find_map(|c| {
        let (lane, s, _) = graph.nearest(flat(c.at), Some(Vec2::new(c.yaw.sin(), c.yaw.cos())), 3.0)?;
        let lane = &graph.edges[lane];
        AHEAD.into_iter().filter(|ahead| lane.lane && lane.length() > s + ahead + LONG + 10.0).find_map(|ahead| {
            let (on, way) = lane.path.sample(s + ahead);
            let right = oc_traffic::graph::right_of(way);
            let free = |at: &Vec2| {
                let paved = |i: u8| (0.1..0.3).contains(&w.game.solids.ground(*at + way * LONG * f32::from(i) / 7.0, 1.0, 0.0));
                let high = |side: f32, on: f32| {
                    let q = *at + right * side + way * on;
                    Vec3::new(q.x, 0.8, q.y)
                };
                let near = |q: Vec3| (-6.0..LONG).contains(&(flat(q) - *at).dot(way)) && (flat(q) - *at).dot(right).abs() < 2.4;
                (0..8).all(paved)
                    && [-1.0, 0.0, 1.0].iter().all(|side| w.sees(high(*side, 0.0), high(*side, LONG)))
                    && !w.people.iter().any(|p| p.seated.is_none() && near(p.at))
                    && !w.cars.iter().any(|c| near(c.at))
            };
            let at = [1.5, 2.1, 2.7, 3.3, 3.9].map(|beside| on + right * (lane.kerbs().1 + beside)).into_iter().find(free)?;
            Some((at, way))
        })
    })
}

#[cfg(test)]
mod board_tests {
    use super::pick_car;
    use bevy::prelude::Entity;

    /// The bench van is nearer to the player than the harbour one, which the running goal needs: `board` goes for the harbour one.
    #[test]
    fn the_car_the_goal_needs_beats_a_nearer_one() {
        let bench = Entity::from_raw_u32(11).unwrap();
        let harbour = Entity::from_raw_u32(12).unwrap();
        let cars = [(bench, 3.0, true), (harbour, 9.0, true)];
        assert_eq!(pick_car(&cars, Some(harbour)), Some(harbour));
        assert_eq!(pick_car(&cars, None), Some(bench), "without a goal car, the nearest mission car");
        assert_eq!(pick_car(&cars, Some(Entity::from_raw_u32(99).unwrap())), Some(bench), "a goal car not of this model is not picked");
    }

    /// A stranger's van is nearer than the mission's: the mission's is still the one.
    #[test]
    fn a_mission_car_beats_a_nearer_stranger() {
        let stranger = Entity::from_raw_u32(21).unwrap();
        let lent = Entity::from_raw_u32(22).unwrap();
        assert_eq!(pick_car(&[(stranger, 1.0, false), (lent, 6.0, true)], None), Some(lent));
        assert_eq!(pick_car(&[(stranger, 1.0, false)], None), Some(stranger));
        assert_eq!(pick_car(&[], None), None);
    }
}
