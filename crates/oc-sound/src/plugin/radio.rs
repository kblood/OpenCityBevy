//! The radio of the car the player sits in: its dial, its programme and its hosts, who have heard what the player did.

use super::{RADIO, Studio, voices::cut};
use crate::desk::{Clip, OPEN};
use crate::hosts::{self, Deed, Gossip, Memory, Now, Part};
use crate::radio::{self, News, Station};
use crate::stage::Spec;
use crate::synth::Chance;
use crate::wants::{Bulletin, Group, RadioNews, RadioNow};
use bevy::prelude::*;
use oc_contract::*;
use oc_platform::time::{SystemTime, UNIX_EPOCH};
use std::{collections::HashMap, sync::Arc};

/// A blast further from the player than this is somebody else's news, and a bump slower than this is none.
const BLAST: f32 = 250.0;
const KNOCK: f32 = 6.0;

/// What the stations have heard of the player.
#[derive(Resource, Default)]
pub(super) struct Gossips(pub Gossip);

/// Listens to what the player does, whether a radio is on or not.
pub(super) fn hear(
    studio: Res<Studio>,
    wanted: Option<Res<Wanted>>,
    mut gossip: ResMut<Gossips>,
    mut setbacks: MessageReader<Setback>,
    mut missions: MessageReader<MissionEnded>,
    mut crashes: MessageReader<Crash>,
    mut alarms: MessageReader<Alarm>,
    mut crimes: MessageReader<Crime>,
) {
    let (gossip, now) = (&mut gossip.0, studio.now);
    for crash in crashes.read() {
        if crash.speed > KNOCK && studio.ride.is_some_and(|(car, _)| car == crash.car) {
            gossip.knock(now);
        }
    }
    for alarm in alarms.read() {
        if alarm.kind == AlarmKind::Blast && alarm.at.distance(studio.ear.at) < BLAST {
            gossip.heard(Deed::Blast, now);
        }
    }
    for crime in crimes.read().filter(|c| Some(c.by) == studio.player) {
        match crime.kind {
            CrimeKind::CarTheft | CrimeKind::CarJacking => gossip.heard(Deed::CarTaken, now),
            CrimeKind::Robbery => gossip.heard(Deed::Robbery, now),
            _ => {}
        }
    }
    for mission in missions.read() {
        gossip.heard(if mission.won { Deed::JobDone } else { Deed::JobLost }, now);
    }
    if let Some(wanted) = wanted {
        gossip.stars(wanted.stars, now);
    }
    for setback in setbacks.read() {
        gossip.setback(setback.arrested, now);
    }
}

#[derive(Default)]
pub(super) struct Receiver {
    stations: Vec<Station>,
    /// Each car keeps its station.
    dials: HashMap<Entity, Option<usize>>,
    car: Option<Entity>,
    /// When the present station was tuned in.
    since: f64,
    memory: Memory,
    /// The last break of each station: which it was, and what is said in it.
    breaks: HashMap<usize, (u64, Vec<Part>)>,
    /// The station and break, and the part of it, whose words were on the screen last.
    said: Option<(usize, u64, usize)>,
    /// The station and line that is spoken.
    voice: Option<(usize, usize, Arc<Clip>)>,
    news: News,
}

pub(super) fn play(
    mut studio: ResMut<Studio>,
    clock: Res<Clock>,
    weather: Res<Weather>,
    pressed: Res<Pressed>,
    cars: Query<&Vehicle>,
    server: Option<Res<AssetServer>>,
    mut gossip: ResMut<Gossips>,
    mut shown: ResMut<RadioNow>,
    mut notices: MessageWriter<Notice>,
    mut says: MessageWriter<Say>,
    (mut told, mut sought, mut restored): (MessageReader<RadioNews>, MessageReader<Bulletin>, MessageReader<Restored>),
    mut set: Local<Receiver>,
) {
    let (studio, set) = (&mut *studio, &mut *set);
    if restored.read().count() > 0 {
        // The stories waiting to be told belong to the game that was just left.
        told.clear();
        sought.clear();
        gossip.0 = Gossip::default();
        set.news = News::default();
        set.memory = Memory::default();
        set.breaks.clear();
        (set.said, set.voice) = (None, None);
    } else {
        told.read().for_each(|n| set.news.add(n.clone()));
        sought.read().for_each(|b| set.news.sought.clone_from(&b.0));
    }
    if set.stations.is_empty() {
        set.stations = radio::stations();
    }
    let (next, last) = (pressed.now(Action::RadioNext), pressed.now(Action::RadioLast));
    let car = studio.ride.filter(|_| studio.radio).map(|(car, _)| car);
    let entered = car.is_some() && car != set.car;
    set.car = car;
    let Some(car) = car else {
        // A radio key in a car with its engine off says why it is quiet, rather than doing nothing. Starting the engine is a game
        // within the game, which has the keys (Focus::Play), so the key counts there too.
        if studio.cold && (next || last) && matches!(pressed.focus, Focus::Game | Focus::Play) {
            notices.write(Notice { text: "The radio needs the engine on.".into(), big: false, answer: true });
        }
        off(studio, set, &mut shown);
        return;
    };
    if set.dials.len() > 64 {
        set.dials.retain(|e, _| *e == car);
    }
    let count = set.stations.len();
    let first = (Chance(cars.get(car).map_or(0, |v| v.own as u64)).roll() as usize) % count;
    let dial = set.dials.entry(car).or_insert(Some(first));
    let turned = pressed.focus == Focus::Game && (next || last);
    if turned {
        *dial = if next { radio::turn(*dial, count) } else { radio::turn_back(*dial, count) };
        studio.play("static", None, 1.0, 1.0);
    }
    let dial = *dial;
    if turned || entered {
        set.since = studio.now;
        set.news.tuned();
        let text = dial.map(|i| format!("{} {}", set.stations[i].frequency, set.stations[i].name));
        if let Some(text) = text.or_else(|| turned.then(|| "Radio off".into())) {
            notices.write(Notice { text, big: false, answer: turned });
        }
    }
    let Some(index) = dial else {
        off(studio, set, &mut shown);
        return;
    };

    let station = &set.stations[index];
    let wall = studio.wall.unwrap_or_else(|| SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs_f64());
    let now = station.on_air(wall);
    let next = station.on_air(wall + now.left + 0.05);
    let host = hosts::host(&station.id);
    let key = |air: &radio::OnAir| format!("radio/{}", if air.talk { &station.bed } else { &station.tracks[air.track].file });
    let strip = host.map(|h| format!("radio/{}", h.file)).unwrap_or_default();
    let keys = [key(&now), key(&next)];
    if let Some(server) = &server {
        studio.bank.load(&keys[0], server);
        // A track takes a moment to decode, so the next part is made ready in time.
        if now.left < 12.0 {
            studio.bank.load(&keys[1], server);
        }
        if !strip.is_empty() {
            studio.bank.load(&strip, server);
        }
    }
    studio.bank.forget(&["radio/"], &[&keys[0], &keys[1], &strip]);

    let song = &station.tracks[now.track].title;
    let music = if now.talk { 0.0 } else { now.left as f32 };
    let quiet = studio.now > studio.talk + 1.0;
    let mut words = set.news.step(&station.id, music, quiet, if studio.paused { 0.0 } else { studio.dt });
    if words.is_some() {
        studio.play("jingle", None, 1.0, 1.0);
    }
    let title = if set.news.on() {
        "News".into()
    } else if now.talk {
        String::new()
    } else {
        song.clone()
    };
    shown.set_if_neq(RadioNow { station: station.name.clone(), frequency: station.frequency.clone(), title, colour: station.colour() });

    // The hiss of tuning covers the first quarter of a second.
    let come = ((studio.now - set.since) as f32 - 0.25) / 0.35;
    let gain = station.gain * 0.8 * come.clamp(0.0, 1.0) * if studio.paused { 0.3 } else { 1.0 };
    let cutoff = if studio.paused { 900.0 } else { OPEN };
    let mut hold = |key: (u64, u8), name: &'static str, clip: Arc<Clip>, gain: f32, from: f32, fade: f32| {
        let spec = Spec { rank: 4, gain, cutoff, from, always: true, ..Spec::new(name, clip, Group::Music) };
        studio.stage.hold(key, spec, fade);
    };
    if come > 0.0
        && let Some(clip) = studio.bank.clip(&keys[0])
    {
        hold((RADIO + index as u64, now.part as u8), "radio", clip, gain * set.news.level(), now.at as f32, 0.5);
    }
    if let Some(host) = host.filter(|_| now.talk) {
        if set.breaks.get(&index).is_none_or(|(part, _)| *part != now.part) {
            let sky = hosts::sky(weather.rain, weather.fog, weather.cloud);
            let facts =
                Now { clock: studio.now, hour: clock.hour, sky, was: song, next: &station.next(&now).title, seconds: station.pause as f32 };
            // Whoever tunes in later than this may have missed the news of the player, so it is kept for the next break.
            let (mut nothing, late) = (Gossip::default(), now.at > 1.5);
            let gossip = if late { &mut nothing } else { &mut gossip.0 };
            let mut dice = Chance(now.part ^ ((index as u64) << 40));
            set.breaks.insert(index, (now.part, set.memory.talk(station, host, &facts, gossip, &mut dice)));
        }
        let parts = &set.breaks[&index].1;
        let at = now.at as f32;
        let speaks = |p: &Part| (p.at..p.at + host.lines[p.line].seconds()).contains(&at);
        if let Some(i) = parts.iter().position(speaks) {
            let Part { line, at: start } = parts[i];
            let text = &host.lines[line];
            // The words are shown as they are spoken, but not those of a sentence that is nearly over.
            if set.said != Some((index, now.part, i)) && at - start < 1.0 && !studio.paused {
                set.said = Some((index, now.part, i));
                words = Some((text.text.clone(), (text.seconds() + 0.3).max(2.0)));
            }
            if set.voice.as_ref().is_none_or(|(s, l, _)| (*s, *l) != (index, line)) {
                set.voice = studio.bank.clip(&strip).map(|long| (index, line, cut(&long, text.from, text.frames)));
            }
            if come > 0.0
                && let Some((.., clip)) = &set.voice
            {
                hold((RADIO + index as u64, now.part as u8), "host", clip.clone(), gain, at - start, 0.05);
            }
        }
    }
    if let Some((text, seconds)) = words {
        studio.talk = studio.talk.max(studio.now + seconds as f64);
        says.write(Say { who: station.name.clone(), text, seconds, kind: Spoken::Street });
    }
}

fn off(studio: &mut Studio, set: &mut Receiver, shown: &mut ResMut<RadioNow>) {
    set.news.cut();
    set.voice = None;
    shown.set_if_neq(RadioNow::default());
    studio.bank.forget(&["radio/"], &[]);
}
