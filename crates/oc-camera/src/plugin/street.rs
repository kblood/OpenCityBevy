//! What happens in the city, for the feed; who is filmed, and who films.

use super::{Desk, Filmer, For, flat, hand::thing_of};
use crate::{
    lines::{FEED, Temper, Topic, WITNESS},
    luck::Luck,
    people::{FILMERS, NEXT, REACH, SCARED, films, takes, temper},
    scene::{Judged, Shot, Thing, judge},
    wants::*,
};
use bevy::{ecs::system::SystemParam, prelude::*};
use oc_contract::*;

/// Nobody posts about what is further away than this from the player.
const NEAR: f32 = 150.0;
/// Between two looks round.
const LOOK: f32 = 0.5;
/// Who is nearer than this notices that they are filmed.
const NOTICES: f32 = 14.0;
/// A hit this hard is worth a post, in metres a second.
const HARD: f32 = 9.0;
/// Two people and as many who only turn their heads.
const MOST_TURNED: usize = 3;

// ---- who is where -------------------------------------------------------------------------------------------------------

type PersonParts = (Entity, &'static Person, &'static Body, &'static Act, Option<&'static Pastime>, Has<Seated>, Has<Dead>);

/// Everybody and every vehicle, for the rare moments when somebody looks.
#[derive(SystemParam)]
pub struct Folk<'w, 's> {
    people: Query<'w, 's, PersonParts, Without<Player>>,
    cars: Query<'w, 's, (&'static Body, &'static Vehicle, Option<&'static OffRoad>)>,
}

impl Folk<'_, '_> {
    /// What is in a picture.
    pub fn judge(&self, shot: &Shot, wild: &Wildlife, town: &Town) -> Judged {
        let mut things = Vec::new();
        let mut add = |thing: Thing, at: Vec3| {
            if at.distance_squared(shot.eye) < 260.0 * 260.0 {
                things.push((thing, at));
            }
        };
        wild.0.iter().for_each(|(_, at)| add(Thing::Animal, *at + Vec3::Y * 0.5));
        for (_, person, body, act, _, seated, dead) in &self.people {
            if !seated {
                let thing = thing_of(person.role, dead, act);
                add(thing, body.at + Vec3::Y * if thing == Thing::Down { 0.3 } else { 1.3 });
            }
        }
        for (body, car, off) in &self.cars {
            let thing = match off {
                _ if car.on_fire => Thing::Burning,
                _ if car.shape <= 0.02 => Thing::Wreck,
                Some(OffRoad::Boat) => Thing::Boat,
                Some(OffRoad::Horse) => Thing::Animal,
                Some(OffRoad::Aircraft) if body.at.y > 5.0 => Thing::Flyer,
                _ if car.siren || car.keeper == Keeper::Police && car.seats[0].is_some() => Thing::Police,
                _ => Thing::Car,
            };
            add(thing, body.at + Vec3::Y * 1.2);
        }
        // The nearest first, for only so many are looked at closely.
        things.sort_by(|a, b| a.1.distance_squared(shot.eye).total_cmp(&b.1.distance_squared(shot.eye)));
        judge(shot, &things, |at| clear(town, shot.eye, at))
    }
}

fn clear(town: &Town, from: Vec3, to: Vec3) -> bool {
    let way = to - from;
    let far = way.length();
    // A little short of it, or a car would hide itself.
    far < 0.5 || town.solids.sweep(from, way / far, far - 0.4, 0.0) >= far - 0.45
}

// ---- news ---------------------------------------------------------------------------------------------------------------

/// The sky and the police as they were at the last look, to see what is new.
#[derive(Default)]
pub struct Sky {
    known: bool,
    wet: bool,
    fog: bool,
    hour: f32,
    stars: u8,
    chased: bool,
    /// When lightning struck last.
    bolt: Option<f64>,
    setback: f64,
}
impl Sky {
    pub fn bolt_ago(&self, now: f64) -> f64 {
        self.bolt.map_or(f64::MAX, |at| (now - at).abs())
    }

    /// What has changed since the last look.
    fn news(&mut self, hour: f32, weather: &Weather, stars: u8, now: f64) -> Vec<Topic> {
        let mut news = Vec::new();
        let passed = |at: f32| self.hour < at && hour >= at && hour - self.hour < 1.0;
        if self.known {
            news.extend([(6.4, Topic::Dawn), (19.1, Topic::Dusk), (23.2, Topic::Night)].into_iter().filter(|h| passed(h.0)).map(|h| h.1));
            if !self.wet && weather.rain > 0.3 {
                news.push(Topic::Rain);
            }
            if self.wet && weather.rain < 0.05 {
                news.push(Topic::Clear);
            }
            if !self.fog && weather.fog > 0.5 {
                news.push(Topic::Fog);
            }
        }
        if stars >= 2 && self.stars < 2 {
            self.chased = true;
            news.push(Topic::Chase);
        }
        if stars == 0 {
            // Lost, not caught.
            if std::mem::take(&mut self.chased) && now - self.setback > 20.0 {
                news.push(Topic::Escape);
            }
        }
        self.wet = if self.wet { weather.rain >= 0.05 } else { weather.rain > 0.3 };
        self.fog = if self.fog { weather.fog > 0.2 } else { weather.fog > 0.5 };
        (self.known, self.hour, self.stars) = (true, hour, stars);
        news
    }
}

#[derive(SystemParam)]
pub struct News<'w, 's> {
    crashes: MessageReader<'w, 's, Crash>,
    fired: MessageReader<'w, 's, Fired>,
    alarms: MessageReader<'w, 's, Alarm>,
    crimes: MessageReader<'w, 's, Crime>,
    setbacks: MessageReader<'w, 's, Setback>,
    seen: MessageReader<'w, 's, Seen>,
    bolts: MessageReader<'w, 's, Bolt>,
    restored: MessageReader<'w, 's, Restored>,
}

/// Crimes that make people hold up their phones.
fn spectacular(kind: CrimeKind) -> bool {
    use CrimeKind::*;
    matches!(kind, Robbery | CarJacking | Murder | OfficerHurt | OfficerKilled | ShotFired | HitAndRun)
}

pub fn listen(
    mut news: News,
    clock: Res<Clock>,
    street: Res<Street>,
    town: Res<Town>,
    folk: Folk,
    player: Query<(Entity, &Body), With<Player>>,
    mut commands: Commands,
    (mut filmed, mut take, mut say, mut notice): (MessageWriter<Filmed>, MessageWriter<Take>, MessageWriter<Say>, MessageWriter<Notice>),
    mut desk: ResMut<Desk>,
) {
    if news.restored.read().count() > 0 {
        let desk = &mut *desk;
        desk.feed.clear();
        desk.filmers.drain(..).for_each(|f| stop_filming(&mut commands, f.who));
        desk.turned.clear();
        desk.cheers.clear();
        desk.taking.retain(|t| !matches!(t.1, For::Stranger(_)));
        (desk.sky, desk.gaze, desk.filmed, desk.last_shot) = Default::default();
        // The phone goes down with the next frame's keys.
        desk.up = None;
        news.crashes.clear();
        news.fired.clear();
        news.alarms.clear();
        news.crimes.clear();
        news.setbacks.clear();
        news.seen.clear();
        news.bolts.clear();
        return;
    }
    let Ok((me, body)) = player.single() else { return };
    let (at, now) = (body.at, clock.seconds);
    let near = |p: Vec3| p.distance_squared(at) < NEAR * NEAR;
    let place = &street.0;
    if news.crashes.read().any(|c| c.speed > HARD && near(c.at)) {
        desk.feed.happened(Topic::Crash, now, place, "");
    }
    if news.fired.read().any(|f| near(f.from)) {
        desk.feed.happened(Topic::Shots, now, place, "");
    }
    if news.alarms.read().any(|a| a.kind == AlarmKind::Blast && near(a.at)) {
        desk.feed.happened(Topic::Blast, now, place, "");
    }
    for s in news.setbacks.read() {
        desk.sky.setback = now;
        desk.feed.happened(if s.arrested { Topic::Arrest } else { Topic::Hospital }, now, place, "");
    }
    for s in news.seen.read() {
        // The whole city sees a blackout and the sky, an animal only those who are near.
        if near(s.at) || !matches!(s.topic, Topic::Animal) {
            desk.feed.happened(s.topic, now, place, &s.what);
        }
    }
    if news.bolts.read().count() > 0 {
        desk.sky.bolt = Some(now);
        desk.feed.happened(Topic::Storm, now, place, "");
    }
    for crime in news.crimes.read() {
        if near(crime.at) {
            match crime.kind {
                CrimeKind::Robbery | CrimeKind::Burglary => _ = desk.feed.happened(Topic::Robbery, now, place, ""),
                CrimeKind::CarTheft | CrimeKind::CarJacking => _ = desk.feed.happened(Topic::CarTaken, now, place, ""),
                _ => {}
            }
        }
        if crime.by != me || !spectacular(crime.kind) || now - desk.filmed < NEXT && now >= desk.filmed {
            continue;
        }
        desk.acts += 1;
        let acts = desk.acts;
        let head = at + Vec3::Y * 1.5;
        let mut standing: Vec<(f32, Entity, u32, Vec3)> = folk
            .people
            .iter()
            .filter(|(who, person, _, act, pastime, seated, dead)| {
                let free = person.role == Role::Civilian && **act == Act::Move && pastime.is_none() && !seated && !dead;
                free && Some(*who) != crime.victim
            })
            .map(|(who, person, body, ..)| (body.at.distance(at), who, person.seed, body.at))
            .filter(|(away, _, seed, _)| films(*seed, acts, *away))
            .collect();
        standing.sort_by(|a, b| a.0.total_cmp(&b.0));
        // A look costs little, but there may be a whole market square. They see who did it, and what was done.
        let deed = crime.at + Vec3::Y;
        let seeing = standing.iter().take(8).filter(|(.., feet)| {
            let eyes = *feet + Vec3::Y * 1.6;
            eyes.distance(deed) < REACH.1 && clear(&town, eyes, head) && clear(&town, eyes, deed)
        });
        let room = FILMERS.saturating_sub(desk.filmers.len());
        for (n, (_, who, seed, _)) in seeing.take(room).enumerate() {
            let (seconds, calls) = takes(*seed);
            commands.entity(*who).try_insert(Pastime::Film { both: seed % 2 == 0 });
            desk.filmers.push(Filmer { who: *who, until: now + seconds });
            filmed.write(Filmed { who: *who, crime: *crime, calls_in_seconds: calls });
            desk.filmed = now;
            if n == 0 {
                let line = WITNESS[Luck::of(&[u64::from(*seed), u64::from(acts)]).below(WITNESS.len())];
                say.write(Say { who: "Passer-by".into(), text: line.into(), seconds: 2.5, kind: Spoken::Street });
                notice.write(Notice { text: "Somebody films you. Get close and they stop.".into(), big: false, answer: false });
                // One picture is enough: of what is on the screen at this moment.
                desk.take(For::Stranger(place.clone()), &mut take);
            }
        }
    }
}

fn stop_filming(commands: &mut Commands, who: Entity) {
    if let Ok(mut who) = commands.get_entity(who) {
        who.try_remove::<Pastime>();
    }
}

// ---- twice a second -----------------------------------------------------------------------------------------------------

pub fn look_round(
    (clock, street, town, weather, wanted, lens): (Res<Clock>, Res<Street>, Res<Town>, Res<Weather>, Res<Wanted>, Res<Lens>),
    folk: Folk,
    player: Query<&Body, With<Player>>,
    mut commands: Commands,
    mut stopped: MessageWriter<StoppedFilming>,
    (mut say, mut notice): (MessageWriter<Say>, MessageWriter<Notice>),
    mut desk: ResMut<Desk>,
) {
    let desk = &mut *desk;
    desk.wait -= clock.dt;
    if desk.wait > 0.0 {
        return;
    }
    desk.wait = LOOK;
    let now = clock.seconds;
    let Ok(me) = player.single() else { return };

    for topic in desk.sky.news(clock.hour, &weather, wanted.stars, now) {
        desk.feed.happened(topic, now, &street.0, "");
    }
    let new = desk.feed.step(now, &street.0);
    if new > 0 && !desk.told && desk.feed.posts.iter().take(new).any(|p| p.topic.is_some_and(|t| t != Topic::Idle)) {
        desk.told = true;
        notice.write(Notice { text: format!("The city talks about it: {FEED}, on your phone"), big: false, answer: false });
    }
    if let Some(i) = desk.cheers.iter().position(|c| c.0 <= now) {
        let (_, number) = desk.cheers.remove(i);
        if let Some(post) = desk.feed.posts.iter().find(|p| p.picture == crate::feed::Picture::Own(number)) {
            let hearts = post.hearts_at(now);
            if hearts >= 5 {
                notice.write(Notice { text: format!("{hearts} hearts so far for your picture on {FEED}"), big: false, answer: false });
            }
        }
    }

    // Those who film.
    desk.turned.retain(|t| {
        let stays = t.until > now && t.until < now + 10.0;
        if !stays && folk.people.get(t.who).is_ok_and(|p| matches!(p.3, Act::Block | Act::Talk)) {
            // The crowd does this by itself, but not everybody in the street belongs to it.
            commands.entity(t.who).try_insert(Act::Move);
        }
        stays
    });
    let mut i = 0;
    while i < desk.filmers.len() {
        let Filmer { who, until } = desk.filmers[i];
        let person = folk.people.get(who).ok();
        let steady = person.is_some_and(|(_, _, body, act, _, seated, dead)| {
            !dead && !seated && matches!(act, Act::Move | Act::Talk) && body.at.distance(me.at) > SCARED
        });
        if steady && now < until && until < now + 30.0 {
            i += 1;
            continue;
        }
        desk.filmers.swap_remove(i);
        stop_filming(&mut commands, who);
        // Whoever rings the police instead tells them just the same.
        let rings = person.is_some_and(|p| *p.3 == Act::CallPhone && !p.5 && !p.6);
        if !steady && !rings {
            stopped.write(StoppedFilming { who });
        }
    }

    // Those who are filmed.
    let looks = desk.up.as_ref().filter(|up| !up.own).and(lens.0);
    let mut target = None;
    if let Some(at) = looks {
        let ahead = crate::pose::ahead(at.yaw, at.pitch);
        let middle = |body: &Body| {
            let to = body.at + Vec3::Y * 1.4 - at.eye;
            let away = to.length();
            (away < NOTICES).then(|| (to / away.max(0.1)).dot(ahead)).filter(|dot| *dot > 0.96)
        };
        let seen = folk.people.iter().filter(|p| !p.5 && !p.6 && *p.3 != Act::Limp);
        let best = seen.filter_map(|p| Some((middle(p.2)?, p))).max_by(|a, b| a.0.total_cmp(&b.0));
        target = best.map(|b| b.1).filter(|p| clear(&town, at.eye, p.2.at + Vec3::Y * 1.4));
    }
    let Some(who) = desk.gaze.look(target.map(|t| t.0.to_bits()), now) else { return };
    let Some((entity, person, _, act, ..)) = target.filter(|t| t.0.to_bits() == who) else { return };
    let mind = temper(person.role == Role::Officer, person.role == Role::Criminal, person.seed);
    let lines = mind.lines();
    let text = lines[Luck::of(&[u64::from(person.seed), now.to_bits()]).below(lines.len())];
    let name = match mind {
        Temper::Officer => "Officer",
        Temper::Criminal => "Shady type",
        _ => "Passer-by",
    };
    say.write(Say { who: name.into(), text: text.into(), seconds: 2.5, kind: Spoken::Street });
    // Only the crowd's own people turn round; the others have work to do.
    if person.role == Role::Civilian && *act == Act::Move && desk.turned.len() < MOST_TURNED {
        desk.turned.push(Filmer { who: entity, until: now + if mind == Temper::Busy { 0.6 } else { 2.2 } });
        // Hands before the face, or a word to the camera.
        commands.entity(entity).try_insert(if mind == Temper::Shy { Act::Block } else { Act::Talk });
    }
}

// ---- how they stand -----------------------------------------------------------------------------------------------------

/// The player holds the phone up and looks where it looks; those who film, or mind it, stand and look at the player.
pub fn stance(
    clock: Res<Clock>,
    turned: Res<Turned>,
    mut commands: Commands,
    mut player: Query<(Entity, &Body, &mut Walk, Option<&Pastime>), With<Player>>,
    mut people: Query<(&Body, &mut Walk), Without<Player>>,
    mut desk: ResMut<Desk>,
) {
    if clock.dt == 0.0 {
        return;
    }
    let desk = &mut *desk;
    let Ok((me, body, mut walk, pastime)) = player.single_mut() else { return };
    match &desk.up {
        Some(up) => {
            walk.face = Some(turned.yaw);
            let film = Pastime::Film { both: !up.own };
            if desk.pastime.is_none() {
                desk.pastime = Some(pastime.copied());
            }
            if pastime != Some(&film) {
                commands.entity(me).try_insert(film);
            }
        }
        None => {
            if let Some(before) = desk.pastime.take() {
                match before {
                    Some(before) => _ = commands.entity(me).try_insert(before),
                    None => _ = commands.entity(me).try_remove::<Pastime>(),
                }
            }
        }
    }
    for one in desk.filmers.iter().chain(&desk.turned) {
        if let Ok((their, mut walk)) = people.get_mut(one.who) {
            let to = flat(body.at - their.at);
            walk.way = Vec2::ZERO;
            walk.face = Some(to.x.atan2(to.y));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sky_and_the_stars_are_news_once() {
        let mut sky = Sky::default();
        let dry = Weather::default();
        let wet = Weather { rain: 0.8, ..dry };
        assert_eq!(sky.news(6.3, &wet, 0, 100.0), [], "how it was at the start is no news");
        assert_eq!(sky.news(6.5, &dry, 0, 101.0), [Topic::Dawn, Topic::Clear]);
        assert_eq!(sky.news(6.6, &wet, 3, 102.0), [Topic::Rain, Topic::Chase]);
        assert_eq!(sky.news(6.7, &wet, 4, 103.0), []);
        assert_eq!(sky.news(6.8, &Weather { rain: 0.2, ..dry }, 1, 104.0), [], "the police still look");
        assert_eq!(sky.news(6.9, &wet, 0, 105.0), [Topic::Escape], "and it never stopped raining");
        sky.news(7.0, &wet, 2, 106.0);
        sky.setback = 110.0;
        assert_eq!(sky.news(7.1, &wet, 0, 111.0), [], "caught is not escaped");
        assert_eq!(sky.news(23.9, &wet, 0, 112.0), [], "a jump in time is no evening");
    }
}
