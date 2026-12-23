//! People speak: from what happens, and from the words on the screen, to a voice where the person stands. The rules are in
//! [`crate::voices`].

use super::{Bank, Studio, part, radio_names};
use crate::desk::{Clip, OPEN};
use crate::drive::Make;
use crate::mix::Place;
use crate::stage::Spec;
use crate::steps;
use crate::synth::Chance;
use crate::voices::{self, Floor, Moment, Rank, Strip, Voice, Wish};
use crate::wants::{Group, Hum, Speaks};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use oc_contract::*;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

/// How far people are looked at who may say something by themselves.
const NEAR: f32 = 45.0;
/// Seconds between two looks round.
const LOOK: f32 = 0.25;
/// A strip nobody needed for this many seconds is dropped, and the least needed when there are more than so many.
const UNUSED: f64 = 60.0;
const STRIPS: usize = 10;

#[derive(Resource)]
pub(super) struct Talk {
    pub floor: Floor,
    cabinet: Cabinet,
    dice: Chance,
    /// Seconds of play; stands still in a pause.
    now: f64,
    look: f32,
    /// Everybody who has spoken keeps their voice.
    known: HashMap<Entity, (&'static Voice, f32)>,
    /// Until when a mission's lines are on the screen: nobody chats into them.
    lines: f64,
    /// Until when people scream, and where from.
    fright: (f64, Vec3),
    /// The last crime that others may have seen.
    crime: f64,
    /// Those who have told the police of it.
    called: HashSet<Entity>,
    /// When the next scream, look at a weapon, cry at a crime and greeting may come.
    scream: f64,
    armed: f64,
    shocked: f64,
    hello: f64,
    /// Whom the player talks with, since when, and the last words.
    partner: Option<(Entity, f64)>,
    note: String,
    owner: String,
}
impl Default for Talk {
    fn default() -> Talk {
        Talk {
            floor: Floor::default(),
            cabinet: Cabinet::default(),
            dice: Chance(2211),
            now: 0.0,
            look: 0.0,
            known: HashMap::new(),
            lines: 0.0,
            fright: (0.0, Vec3::ZERO),
            crime: -100.0,
            called: HashSet::new(),
            scream: 0.0,
            armed: 0.0,
            shocked: 0.0,
            hello: 8.0,
            partner: None,
            note: String::new(),
            owner: String::new(),
        }
    }
}

// ---- the recordings, when they are needed -------------------------------------------------------------------------------

/// The strips that are there or on their way, cut into their lines.
#[derive(Default)]
struct Cabinet(HashMap<&'static str, Shelf>);

struct Shelf {
    lines: Option<Vec<Arc<Clip>>>,
    used: f64,
}

impl Cabinet {
    /// Whether a strip is there. If not, it is fetched.
    fn has(&mut self, strip: &'static Strip, now: f64, bank: &mut Bank, server: Option<&AssetServer>) -> bool {
        if let Some(server) = server
            && !self.0.contains_key(strip.file)
        {
            bank.load(strip.file, server);
        }
        let shelf = self.0.entry(strip.file).or_insert(Shelf { lines: None, used: now });
        shelf.used = now;
        if shelf.lines.is_none()
            && let Some(long) = bank.clip(strip.file)
        {
            shelf.lines = Some(strip.lines.iter().map(|l| cut(&long, l.from, l.frames)).collect());
            bank.forget(&[strip.file], &[]);
        }
        shelf.lines.is_some()
    }

    fn line(&mut self, strip: &'static Strip, line: usize, now: f64) -> Option<Arc<Clip>> {
        let shelf = self.0.get_mut(strip.file)?;
        shelf.used = now;
        shelf.lines.as_ref()?.get(line).cloned()
    }

    /// Drops what nobody needed for a while.
    fn tidy(&mut self, now: f64, bank: &mut Bank) {
        let mut ages: Vec<f64> = self.0.values().map(|s| now - s.used).collect();
        ages.sort_by(f64::total_cmp);
        let oldest = ages.get(STRIPS).copied().unwrap_or(UNUSED).min(UNUSED);
        self.0.retain(|file, shelf| {
            // What is spoken or fetched right now stays, however many there are.
            let stays = now - shelf.used < oldest.max(2.0);
            if !stays && shelf.lines.is_none() {
                bank.forget(&[*file], &[]);
            }
            stays
        });
    }
}

/// One line of a strip. The silence that stands in for every file in a muted game is not cut.
pub(super) fn cut(long: &Arc<Clip>, from: usize, frames: usize) -> Arc<Clip> {
    let end = (from + frames).min(long.samples.len());
    if from + frames / 2 >= end || long.channels != 1 {
        return long.clone();
    }
    Arc::new(Clip { samples: long.samples[from..end].to_vec(), channels: 1, rate: long.rate })
}

// ---- those who speak ----------------------------------------------------------------------------------------------------

type Folk = (
    Entity,
    &'static Body,
    &'static Person,
    Option<&'static Act>,
    Option<&'static Speaks>,
    Option<&'static Owner>,
    Option<&'static Seated>,
    Option<&'static Dead>,
    Option<&'static Pastime>,
    Has<Cast>,
);
/// What a query for [`Folk`] gives.
type Seen<'a> = (
    Entity,
    &'a Body,
    &'a Person,
    Option<&'a Act>,
    Option<&'a Speaks>,
    Option<&'a Owner>,
    Option<&'a Seated>,
    Option<&'a Dead>,
    Option<&'a Pastime>,
    bool,
);

/// What counts about somebody who may speak.
#[derive(Clone, Copy)]
struct Soul {
    who: Entity,
    feet: Vec3,
    ahead: Vec3,
    speed: f32,
    role: Role,
    owner: &'static str,
    act: Act,
    seat: Option<u8>,
    /// Since when they are dead.
    dead: Option<f64>,
    jogs: bool,
    cast: bool,
    seed: u32,
    looks: Speaks,
    loudspeaker: bool,
}
impl Soul {
    fn of((who, body, person, act, speaks, owner, seated, dead, pastime, cast): Seen) -> Soul {
        Soul {
            who,
            feet: body.at,
            ahead: Vec3::new(body.yaw.sin(), 0.0, body.yaw.cos()),
            speed: body.velocity.length(),
            role: person.role,
            owner: owner.map_or("", |o| o.0),
            act: act.copied().unwrap_or_default(),
            seat: seated.map(|s| s.seat),
            dead: dead.map(|d| d.since),
            jogs: pastime == Some(&Pastime::Jog),
            cast,
            seed: person.seed,
            looks: speaks.copied().unwrap_or_else(|| Speaks::guess(person.seed)),
            loudspeaker: false,
        }
    }

    /// A vehicle or an aircraft that speaks through its loudspeaker.
    fn loudspeaker(who: Entity, at: Vec3, owner: &'static str) -> Soul {
        let seed = who.to_bits() as u32;
        Soul {
            who,
            feet: at,
            ahead: Vec3::Z,
            speed: 0.0,
            role: Role::Officer,
            owner,
            act: Act::Move,
            seat: None,
            dead: None,
            jogs: false,
            cast: false,
            seed,
            looks: Speaks::guess(seed),
            loudspeaker: true,
        }
    }

    fn mouth(&self) -> Vec3 {
        self.feet + Vec3::Y * mouth(self.seat.is_some(), self.looks.size)
    }
    fn soldier(&self) -> bool {
        self.owner == "army"
    }
    fn police(&self) -> bool {
        self.role == Role::Officer && !self.soldier()
    }
    /// Has a voice at all, and their wits about them.
    fn awake(&self) -> bool {
        self.dead.is_none() && self.act != Act::Limp && !self.cast
    }
    fn walks(&self) -> bool {
        self.awake() && self.seat.is_none()
    }
    fn citizen(&self) -> bool {
        self.role == Role::Civilian
    }
    fn faces(&self, at: Vec3) -> bool {
        (at - self.feet).with_y(0.0).normalize_or_zero().dot(self.ahead) > 0.5
    }
    fn far(&self, at: Vec3) -> f32 {
        self.feet.distance(at)
    }
}

fn mouth(seated: bool, size: f32) -> f32 {
    if seated { 1.15 } else { 1.6 * size }
}

/// Everybody but the player.
type Others<'w, 's> = Query<'w, 's, Folk, Without<Player>>;

fn nearest(people: &Others, to: Vec3, reach: f32, fits: impl Fn(&Soul) -> bool) -> Option<Soul> {
    let near = people.iter().filter(|p| p.1.at.distance_squared(to) < reach * reach).map(Soul::of).filter(fits);
    near.min_by(|a, b| a.far(to).total_cmp(&b.far(to)))
}

impl Talk {
    /// Lets somebody say something, as soon as the rules allow it.
    fn ask(&mut self, soul: &Soul, cue: Cue, rank: Rank) {
        // A last cry is heard, but no word after it.
        let can = if cue == Cue::Pain { !soul.cast } else { soul.awake() };
        if !can || steps::depth(soul.mouth()) > 0.1 {
            return;
        }
        let uniform = soul.role == Role::Officer || soul.soldier();
        let (voice, pitch) = *self.known.entry(soul.who).or_insert_with(|| voices::voice_of(soul.looks, soul.seed, uniform));
        self.floor.ask(Wish {
            who: soul.who.to_bits(),
            cue,
            rank,
            at: soul.mouth(),
            loudspeaker: soul.loudspeaker,
            voice,
            pitch,
            soldier: soul.soldier(),
            until: self.now + rank.patience(),
        });
    }

    fn chance(&mut self, of: f32) -> bool {
        self.dice.unit() < of
    }

    /// From now plus something between two times.
    fn after(&mut self, from: f64, to: f64) -> f64 {
        self.now + from + (to - from) * self.dice.unit() as f64
    }
}

#[derive(SystemParam)]
pub(super) struct Told<'w, 's> {
    utter: MessageReader<'w, 's, Utter>,
    say: MessageReader<'w, 's, Say>,
    hurt: MessageReader<'w, 's, Hurt>,
    died: MessageReader<'w, 's, Died>,
    alarm: MessageReader<'w, 's, Alarm>,
    got_in: MessageReader<'w, 's, GotIn>,
    crime: MessageReader<'w, 's, Crime>,
}
impl Told<'_, '_> {
    fn clear(&mut self) {
        self.utter.clear();
        self.say.clear();
        self.hurt.clear();
        self.died.clear();
        self.alarm.clear();
        self.got_in.clear();
        self.crime.clear();
    }
}

/// What the player and the city are doing.
#[derive(SystemParam)]
pub(super) struct State<'w> {
    clock: Res<'w, Clock>,
    weather: Res<'w, Weather>,
    menu: Res<'w, Menu>,
    held: Res<'w, Held>,
    wanted: Res<'w, Wanted>,
    filming: Option<Res<'w, Filming>>,
}

type PoliceCars<'w, 's> = Query<'w, 's, (Entity, &'static Body, &'static Vehicle)>;
type Rotors<'w, 's> = Query<'w, 's, (Entity, &'static Body, &'static Hum, Option<&'static Owner>), Without<Vehicle>>;

/// What happened in this frame, and what is on the screen, becomes wishes to speak.
pub(super) fn overhear(
    studio: Res<Studio>,
    mut talk: ResMut<Talk>,
    mut told: Told,
    state: State,
    others: Others,
    me: Query<Folk, With<Player>>,
    cars: PoliceCars,
    rotors: Rotors,
) {
    let talk = &mut *talk;
    if state.filming.as_ref().is_some_and(|f| f.on) {
        // A film has its own words, and they are read.
        told.clear();
        talk.floor.hush();
        return;
    }
    if studio.paused {
        return;
    }
    talk.now += studio.dt as f64;
    let (now, ear) = (talk.now, studio.ear.at);
    let soul = |who: Entity| others.get(who).or_else(|_| me.get(who)).ok().map(Soul::of);

    // Whoever says who speaks and what is believed. A caption beside it is theirs: it only says how much the words matter.
    let says: Vec<&Say> = told.say.read().collect();
    let mut taken = vec![false; says.len()];
    for u in told.utter.read() {
        let who = soul(u.who).or_else(|| {
            let car = cars.get(u.who).ok().map(|c| Soul::loudspeaker(u.who, c.1.at, "police"));
            car.or_else(|| rotors.get(u.who).ok().map(|r| Soul::loudspeaker(u.who, r.1.at, r.3.map_or("police", |o| o.0))))
        });
        let open = |k: &usize| !taken[*k] && says[*k].kind != Spoken::Mission;
        let beside = (0..says.len()).filter(open).find(|k| meant(says[*k]) == Some(u.what));
        let beside = beside.or_else(|| (0..says.len()).filter(open).find(|k| who.is_some_and(|who| may_say(&says[*k].who, &who))));
        if let Some(k) = beside {
            taken[k] = true;
        }
        if let Some(who) = who {
            talk.ask(&who, u.what, beside.map_or(Rank::of(u.what), |k| weight(says[k], u.what)));
        }
    }
    for h in told.hurt.read().filter(|h| h.amount > 0.0) {
        let alive = |s: &Soul| s.dead.is_none_or(|since| state.clock.seconds - since < 0.5);
        if let Some(who) = soul(h.who).filter(alive) {
            talk.ask(&who, Cue::Pain, Rank::Fright);
        }
    }
    for d in told.died.read() {
        if let Some(fallen) = soul(d.who).filter(Soul::police)
            && let Some(other) = nearest(&others, fallen.feet, 25.0, |s| s.police() && s.walks() && s.who != d.who)
        {
            talk.ask(&other, Cue::OfficerDown, Rank::Fright);
        }
    }
    for a in told.alarm.read() {
        if matches!(a.kind, AlarmKind::Gunshot | AlarmKind::Blast) && a.at.distance(ear) < a.reach.min(80.0) {
            talk.fright = (now + 2.5, a.at);
        }
    }
    for g in told.got_in.read() {
        if let Some(who) = g.pulled_out.and_then(soul).filter(Soul::citizen) {
            talk.ask(&who, Cue::Carjacked, Rank::Fright);
        }
    }
    for c in told.crime.read() {
        use CrimeKind::*;
        if !matches!(c.kind, CarJacking | Assault | Murder | OfficerHurt | OfficerKilled | HitAndRun | Robbery) {
            continue;
        }
        talk.crime = now;
        if now < talk.shocked || !talk.chance(0.6) {
            continue;
        }
        let saw = |s: &Soul| s.citizen() && s.walks() && Some(s.who) != c.victim && s.who != c.by && s.faces(c.at);
        if let Some(witness) = nearest(&others, c.at, 18.0, saw) {
            talk.shocked = talk.after(6.0, 12.0);
            talk.ask(&witness, Cue::Shocked, Rank::Shout);
        }
    }
    for (s, taken) in says.into_iter().zip(taken) {
        if s.kind == Spoken::Mission {
            talk.lines = talk.lines.max(now) + s.seconds as f64;
        } else if !taken && let Some((who, cue, rank)) = speaker(s, talk.partner, ear, now, &others, &cars, &rotors) {
            talk.ask(&who, cue, rank);
        }
    }

    chat(talk, &state, ear, &others);
    // A car that goes by an arm's length away is over before the next look round.
    if let Some((car, _)) = studio.ride
        && let Ok((_, body, _)) = cars.get(car)
        && body.velocity.length() > 7.0
    {
        let missed = |s: &Soul| s.citizen() && s.walks() && (s.feet.y - body.at.y).abs() < 1.5;
        if let Some(walker) = nearest(&others, body.at, 2.8, missed) {
            talk.ask(&walker, Cue::NearMiss, Rank::Shout);
        }
    }
}

/// What a caption means, when an [`Utter`] may stand beside it. A loudspeaker in the air or on the water is found by its name.
fn meant(say: &Say) -> Option<Cue> {
    match say.who.as_str() {
        "Officer" | "Soldier" | "Guard" | "Patrol" | "Loudspeaker" => voices::caption(true, &say.text),
        "Driver" | "Their friend" | "Passer-by" | "Mugger" | "Shady type" | "Car thief" => voices::caption(false, &say.text),
        "Air unit" | "Patrol boat" | "Dispatch" | "City Radio" | "Car owner" => None,
        _ => voices::guard(&say.text),
    }
}

/// Whether the name on a caption may be this one's.
fn may_say(name: &str, s: &Soul) -> bool {
    match name {
        "Patrol" | "Loudspeaker" => s.loudspeaker,
        "Officer" => s.police(),
        "Soldier" | "Guard" => s.soldier() && !s.loudspeaker,
        "Driver" | "Their friend" | "Passer-by" | "Mugger" | "Shady type" | "Car thief" => {
            matches!(s.role, Role::Civilian | Role::Criminal) && s.owner != "hideouts"
        }
        "Air unit" | "Patrol boat" | "Dispatch" | "City Radio" | "Car owner" => false,
        _ => s.role == Role::Shopkeeper || s.role == Role::Criminal && s.owner == "hideouts",
    }
}

/// How much the words of a caption matter.
fn weight(say: &Say, cue: Cue) -> Rank {
    match (say.who.as_str(), say.kind) {
        ("Officer" | "Soldier" | "Guard" | "Air unit" | "Patrol boat", Spoken::Force) => Rank::Force,
        ("Officer" | "Soldier" | "Guard" | "Air unit" | "Patrol boat", Spoken::Warning) => Rank::Order,
        // Meant for somebody else.
        ("Officer" | "Soldier" | "Guard" | "Air unit" | "Patrol boat", _) => Rank::of(cue).min(Rank::Shout),
        _ => Rank::of(cue),
    }
}

/// Who has the words of a caption, what they mean and how much they matter. The caption has only a name on it: it is the nearest
/// person of that kind.
fn speaker(
    say: &Say,
    partner: Option<(Entity, f64)>,
    ear: Vec3,
    now: f64,
    people: &Others,
    cars: &PoliceCars,
    rotors: &Rotors,
) -> Option<(Soul, Cue, Rank)> {
    let text = say.text.as_str();
    let ordered = || voices::caption(true, text).map(|cue| (cue, weight(say, cue)));
    let spoken = || voices::caption(false, text).map(|cue| (cue, Rank::of(cue)));
    let find = |reach: f32, fits: &dyn Fn(&Soul) -> bool| nearest(people, ear, reach, fits);
    let passer = |s: &Soul| s.walks() && matches!(s.role, Role::Civilian | Role::Criminal);
    let (who, (cue, rank)) = match say.who.as_str() {
        "Officer" => {
            let meant = ordered()?;
            (find(80.0, &|s| s.police() && s.walks()).or_else(|| find(80.0, &|s| s.police() && s.awake()))?, meant)
        }
        "Soldier" => {
            let meant = ordered()?;
            (find(90.0, &|s| s.soldier() && s.walks()).or_else(|| find(90.0, &|s| s.soldier() && s.awake()))?, meant)
        }
        "Air unit" => {
            let meant = ordered()?;
            let ours = rotors.iter().filter(|r| r.2.sound == "rotor" && r.3.is_none_or(|o| o.0 != "army"));
            let (at, who) = closest(ours.map(|r| (r.1.at, r.0)), ear)?;
            (Soul::loudspeaker(who, at, "police"), meant)
        }
        "Patrol boat" => {
            let meant = ordered()?;
            let boats = cars.iter().filter(|c| c.2.keeper == Keeper::Police && Make::of(&c.2.model) == Make::Boat);
            let (at, who) = closest(boats.map(|c| (c.1.at, c.0)), ear)?;
            (Soul::loudspeaker(who, at, "police"), meant)
        }
        "Driver" => {
            let meant = spoken()?;
            (find(25.0, &|s| s.awake() && s.seat == Some(0))?, meant)
        }
        "Lookout" => {
            let meant = spoken()?;
            (find(NEAR, &|s| s.walks() && s.role == Role::Criminal)?, meant)
        }
        "Their friend" => {
            let meant = spoken()?;
            let first = find(15.0, &passer)?.who;
            (find(15.0, &|s| passer(s) && s.who != first)?, meant)
        }
        "Passer-by" | "Mugger" | "Shady type" => {
            let meant = spoken()?;
            // The last words of a talk come when its menu has just closed.
            let friend = partner.filter(|(_, last)| now - last < 1.5).and_then(|(who, _)| people.get(who).ok()).map(Soul::of);
            (friend.filter(|s| s.walks() && s.far(ear) < 8.0).or_else(|| find(18.0, &passer))?, meant)
        }
        // Radios and somebody at a window, whose words are only read, and those who always say themselves who speaks.
        "Dispatch" | "City Radio" | "Car owner" | "Patrol" | "Loudspeaker" | "Guard" | "Car thief" => return None,
        // The names of shops and of the groups that hold a hideout.
        name => {
            if radio_names().iter().any(|n| n == name) {
                return None;
            }
            let keeper = |s: &Soul| s.walks() && s.role == Role::Shopkeeper;
            let guard = |s: &Soul| s.walks() && s.role == Role::Criminal && s.owner == "hideouts";
            if let Some(meant) = spoken()
                && let Some(who) = find(8.0, &keeper)
            {
                (who, meant)
            } else {
                let who = find(NEAR, &guard)?;
                let cue = voices::guard(text)?;
                (who, (cue, Rank::of(cue)))
            }
        }
    };
    Some((who, cue, rank))
}

fn closest(them: impl Iterator<Item = (Vec3, Entity)>, to: Vec3) -> Option<(Vec3, Entity)> {
    them.min_by(|a, b| a.0.distance_squared(to).total_cmp(&b.0.distance_squared(to)))
}

/// The one the player talks with, whose words stand in the menu, and whoever stands behind a counter.
fn chat(talk: &mut Talk, state: &State, ear: Vec3, others: &Others) {
    let menu = &*state.menu;
    let opened = talk.owner != menu.owner;
    if opened {
        talk.owner.clone_from(&menu.owner);
    }
    match menu.owner.as_str() {
        "chat" => {
            if opened {
                talk.partner = nearest(others, ear, 5.0, |s| s.citizen() && s.walks()).map(|s| (s.who, talk.now));
            }
            let words = talk.note != menu.note;
            if words {
                talk.note.clone_from(&menu.note);
            }
            let Some((who, last)) = &mut talk.partner else { return };
            *last = talk.now;
            // A greeting says nothing about the answers: "Good day. Can I help you?" is no farewell.
            let cue = if opened { Some(Cue::Yes) } else { voices::caption(false, &menu.note).filter(|_| words) };
            if let (Some(cue), Ok(who)) = (cue, others.get(*who)) {
                talk.ask(&Soul::of(who), cue, Rank::Talk);
            }
        }
        "economy" if opened => {
            if let Some(keeper) = nearest(others, ear, 6.0, |s| s.role == Role::Shopkeeper && s.act == Act::Move) {
                talk.ask(&keeper, Cue::ShopHello, Rank::Talk);
            }
        }
        _ => {}
    }
}

/// People have something to say by themselves, a few times a minute; those who may speak do.
pub(super) fn speak(
    mut studio: ResMut<Studio>,
    mut talk: ResMut<Talk>,
    state: State,
    server: Option<Res<AssetServer>>,
    others: Others,
    me: Query<Folk, With<Player>>,
    places: Query<(&Body, Has<Seated>, Option<&Dead>)>,
) {
    let (studio, talk) = (&mut *studio, &mut *talk);
    if studio.paused || state.filming.as_ref().is_some_and(|f| f.on) {
        return;
    }
    let (now, ear) = (talk.now, studio.ear.at);
    let me = me.iter().next().map(Soul::of);
    talk.look -= studio.dt;
    if talk.look <= 0.0 {
        talk.look = LOOK;
        let near: Vec<Soul> = others.iter().filter(|p| p.1.at.distance_squared(ear) < NEAR * NEAR).map(Soul::of).collect();
        if let Some(me) = &me {
            look_round(talk, &state, me, &near);
        }
        fetch(talk, ear, near, &mut studio.bank, server.as_deref());
        talk.known.retain(|who, _| places.contains(*who));
        talk.called.retain(|who| places.contains(*who));
    }

    // On the phone only what cannot wait is heard, and nobody chats while a mission's words are to be read.
    let phone = state.menu.owner == "phone" || me.is_some_and(|m| m.act == Act::CallPhone);
    let least = if phone {
        Rank::Order
    } else if now < talk.lines {
        Rank::Talk
    } else {
        Rank::Small
    };
    talk.floor.follow(|s| {
        let (body, seated, dead) = places.get(Entity::from_bits(s.wish.who)).ok()?;
        let speaks = dead.is_none() || s.wish.cue == Cue::Pain;
        // The middle of a cabin or a boat; people have their mouth further up.
        let up = if s.wish.loudspeaker { 1.0 } else { mouth(seated, 1.0) };
        speaks.then_some(body.at + Vec3::Y * up)
    });
    let Talk { floor, cabinet, dice, .. } = talk;
    let moment = Moment { now, hour: state.clock.hour, ear, least };
    floor.step(&moment, dice, |strip| cabinet.has(strip, now, &mut studio.bank, server.as_deref()));
    for s in &floor.speeches {
        let Some(clip) = cabinet.line(s.strip, s.line, now) else { continue };
        let (near, reach) = voices::reach(s.wish.cue, s.wish.loudspeaker);
        let spec = Spec {
            rank: if s.wish.rank >= Rank::Shout { 3 } else { 2 },
            gain: if s.wish.rank >= Rank::Order { 1.15 } else { 1.0 },
            pitch: s.wish.pitch,
            place: Some(Place::new(s.wish.at, near, reach)),
            cutoff: if s.wish.loudspeaker { 3800.0 } else { OPEN },
            from: (now - s.since) as f32 * s.wish.pitch,
            ..Spec::new(s.text(), clip, Group::Voices)
        };
        studio.stage.hold((s.wish.who, part::VOICE), spec, 0.08);
    }
}

/// What people say without being asked, by what they see.
fn look_round(talk: &mut Talk, state: &State, me: &Soul, near: &[Soul]) {
    let now = talk.now;
    let closest = |reach: f32, fits: &dyn Fn(&Soul) -> bool| {
        let them = near.iter().filter(|s| s.far(me.feet) < reach && fits(s));
        them.min_by(|a, b| a.far(me.feet).total_cmp(&b.far(me.feet))).copied()
    };
    // Shots or a blast: those who run or duck scream, one after the other.
    let (until, from) = talk.fright;
    if now < until && now > talk.scream {
        let fled = |s: &&Soul| {
            let flees = matches!(s.act, Act::Cower | Act::HandsUp) || s.speed > 2.4 && !s.jogs;
            s.citizen() && s.walks() && flees && s.far(from) < 60.0
        };
        let them: Vec<Soul> = near.iter().filter(fled).copied().collect();
        if !them.is_empty() {
            let who = them[talk.dice.roll() as usize % them.len()];
            let cue = if talk.chance(0.7) { Cue::Panic } else { Cue::Help };
            talk.scream = talk.after(0.4, 1.6);
            talk.ask(&who, cue, Rank::Fright);
        }
    }
    // Whoever takes out a phone after a crime does not call a friend.
    talk.called.retain(|who| near.iter().any(|s| s.who == *who && s.act == Act::CallPhone));
    if now - talk.crime < 20.0
        && let Some(caller) = closest(20.0, &|s| s.citizen() && s.walks() && s.act == Act::CallPhone && !talk.called.contains(&s.who))
    {
        talk.called.insert(caller.who);
        talk.ask(&caller, Cue::CallsPolice, Rank::Talk);
    }
    if state.held.harms() && me.seat.is_none() {
        let aimed = state.held.threatens();
        if now > talk.armed
            && let Some(who) =
                closest(8.0, &|s| s.citizen() && s.walks() && (s.act == Act::HandsUp || s.faces(me.feet) && s.act == Act::Move))
        {
            talk.armed = talk.after(12.0, 25.0);
            let cue = if aimed && who.act == Act::HandsUp { Cue::Surrenders } else { Cue::Armed };
            talk.ask(&who, cue, Rank::Shout);
        }
    } else if now > talk.hello && state.wanted.stars == 0 && state.menu.owner.is_empty() && me.seat.is_none() && me.speed < 3.0 {
        let greets =
            |s: &Soul| s.citizen() && s.walks() && s.act == Act::Move && !s.jogs && s.speed < 2.0 && s.faces(me.feet) && me.faces(s.feet);
        if let Some(who) = closest(4.5, &greets) {
            talk.hello = talk.after(25.0, 60.0);
            let cue = if state.weather.rain > 0.25 && talk.chance(0.4) { Cue::Rain } else { Cue::Hello };
            talk.ask(&who, cue, Rank::Small);
        }
    }
}

/// Fetches the voices of the nearest people before they are needed, the loud lines from further away, and drops what is not.
fn fetch(talk: &mut Talk, ear: Vec3, mut near: Vec<Soul>, bank: &mut Bank, server: Option<&AssetServer>) {
    near.retain(Soul::awake);
    near.sort_by(|a, b| a.far(ear).total_cmp(&b.far(ear)));
    let (mut loud, mut calm): (Vec<&'static Strip>, Vec<&'static Strip>) = (vec![], vec![]);
    for s in near {
        let uniform = s.role == Role::Officer || s.soldier();
        let voice = talk.known.get(&s.who).map_or_else(|| voices::voice_of(s.looks, s.seed, uniform).0, |k| k.0);
        let [shouts, talks] = &voice.strips;
        if loud.len() < 4 && !loud.iter().any(|l| l.file == shouts.file) {
            loud.push(shouts);
        }
        if calm.len() < 2 && s.far(ear) < 10.0 && !calm.iter().any(|l| l.file == talks.file) {
            calm.push(talks);
        }
        if loud.len() == 4 && s.far(ear) >= 10.0 {
            break;
        }
    }
    for strip in loud.into_iter().chain(calm) {
        talk.cabinet.has(strip, talk.now, bank, server);
    }
    talk.cabinet.tidy(talk.now, bank);
}
