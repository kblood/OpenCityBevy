//! What makes the police work together, beside what each car and officer does alone. The rules are in the plain modules of this
//! crate; here they meet the game. All of it costs something only while there are stars: a handful of officers and cars, with the
//! costly looks (walls, places, witnesses) made a few times a second.

pub mod cars;
pub mod crews;
pub mod deals;
pub mod dogs;
pub mod street;

use super::{BOAT, CRAFT, CarSeen, Cop, Mark, Police, extras, know, observe, officers, units};
use crate::{
    ahead,
    describe::{self, Look, Word},
    dog::Trail,
    flat, nav,
    perch::Step,
    places::{Beat, Kind, Place, Places, REACH},
    sight::{Hint, dark},
    wants::{self, Room, Rooms},
    wrap, yaw_of,
};
use bevy::prelude::*;
use oc_city::{collide::World as Solids, export::City};
use oc_contract::{Blip, BlipIcon, Blips, Body, Clock, Dead, Keeper, Notice, Pay, Phase, Seated, Town, Wanted, Weather};

/// So dark that officers take out their torches, and how far and how wide they shine.
const TORCH: f32 = 0.3;
const BEAM: f32 = 20.0;
const WIDE: f32 = 0.42;
/// The road class of alleys.
const ALLEY: u8 = 4;
/// The radio describes a suspect this long after the description was new.
const DESCRIBES: f64 = 3.6;

/// A cloud of the tactical team's smoke.
#[derive(Clone, Copy, Debug)]
pub struct Cloud {
    at: Vec3,
    size: f32,
    from: f64,
    until: f64,
    /// Its next puff, and which one that is.
    puff: f64,
    puffs: u32,
}

/// Everything the police remember for their tactics.
#[derive(Default)]
pub struct Tactics {
    pub pack: cars::Pack,
    pub crews: crews::Crews,
    pub dog: dogs::Kennel,
    pub beat: Beat,
    street: street::Street,
    pub deal: deals::Deal,
    clouds: Vec<Cloud>,
    /// Where the player walked.
    trail: Trail,
    /// What the player looks like now, and what the police were told.
    worn: Look,
    word: Word,
    /// What the last caller saw.
    reported: Option<Look>,
    calls: usize,
    stars: u8,
    /// The description fitted a moment ago, and the radio has passed on the one from then.
    fitted: bool,
    said: f64,
    /// When an officer last saw the player.
    seen_at: f64,
    placed: bool,
    places: Places,
    rooms: Vec<Room>,
}
impl Tactics {
    /// The hunt is over. The places stay, and so does what has to be put back.
    pub fn stand_down(&mut self) {
        self.pack = cars::Pack::default();
        self.crews.stand_down();
        self.dog = dogs::Kennel::default();
        self.street.stand_down();
        self.deal.stand_down();
        self.beat.forget();
        self.word.forget();
        (self.reported, self.calls, self.stars) = (None, 0, 0);
    }

    /// Whether the suspect still looks as the police were told.
    pub fn known(&self, now: f64) -> bool {
        self.word.fits(&self.worn, now)
    }
    /// What somebody at `at` goes by: only what the radio has already told them.
    pub fn hint(&self, hint: Hint, at: Vec3, now: f64) -> Hint {
        Hint { fits: hint.fits && self.word.reached(flat(at), now), ..hint }
    }

    /// Where an officer looks next: an alley, a bin, a parked car or a door near the last known place.
    pub fn place(&mut self, solids: &Solids, cars: &[CarSeen], number: u32, feet: Vec3, middle: Vec2, now: f64) -> Option<Vec2> {
        let parked = cars.iter().filter(|c| c.velocity.length() < 0.2 && c.keeper != Keeper::Police);
        let parked = parked.map(|c| Place { at: c.plan.at - ahead(c.plan.yaw) * (c.plan.half.y + 0.8), kind: Kind::Car });
        let doors = self.rooms.iter().flat_map(|r| &r.doors).map(|d| Place { at: flat(*d), kind: Kind::Door });
        let near = parked.chain(doors).filter(|q| q.at.distance(middle) < REACH);
        let all = self.places.near(middle, REACH).chain(near).filter(|q| nav::stands(solids, feet.y, q.at, &[]));
        self.beat.next(number, flat(feet), all, now).map(|q| q.at)
    }
}

/// How dark it is where the player stands, for an officer who may shine a torch on them.
pub fn torchlit(body: &Body, mark: &Mark, dark: f32) -> f32 {
    let to = flat(mark.at) - flat(body.at);
    let lit = dark > TORCH && to.length() < BEAM && wrap(yaw_of(to) - body.yaw).abs() < WIDE;
    if lit { 0.0 } else { dark }
}

pub struct TacticsPlugin;
impl Plugin for TacticsPlugin {
    fn build(&self, app: &mut App) {
        let think = (
            begin.after(observe).before(know::callers),
            (crews::dress, crews::plain, cars::pack).chain().after(units::dispatch).before(units::plan),
            (crews::aid, crews::team, street::street, dogs::dogs).chain().after(officers::act).before(officers::cuff),
            (dogs::holds, deals::deals).chain().after(officers::cuff),
        );
        let show = (marks.after(extras::blips), torches, smoke_out, out_of_reach, described_now);
        app.init_resource::<Rooms>()
            .init_resource::<wants::GasOut>()
            .init_resource::<wants::SmokeOut>()
            .init_resource::<wants::OutOfReach>()
            .init_resource::<wants::Described>()
            .init_resource::<wants::Lenient>()
            .init_resource::<wants::TeamSmoke>()
            .add_message::<Pay>()
            .add_message::<oc_contract::Release>()
            .add_systems(Update, think.in_set(Phase::Think).run_if(resource_exists::<Town>))
            .add_systems(Update, dogs::run.in_set(Phase::Move).run_if(resource_exists::<Town>))
            .add_systems(Update, show.in_set(Phase::Show).run_if(resource_exists::<Town>));
    }
}

/// Alleys and bins of the whole city.
fn places(city: &City) -> Places {
    let mut out = Places::default();
    for tile in &city.tiles {
        for r in tile.roads.iter().filter(|r| r.kind == ALLEY) {
            out.alley(Vec2::new(r.x0, r.z0), Vec2::new(r.x1, r.z1));
        }
        for b in tile.props.iter().filter(|p| p.kind == "bin") {
            out.add(Place { at: Vec2::new(b.x, b.z) + ahead(b.yaw) * 0.9, kind: Kind::Bin });
        }
    }
    out
}

/// Whether somebody is seen in a boat, in an aircraft or on a horse.
fn off_road(look: &Look) -> bool {
    look.car.as_ref().is_some_and(|c| c.model.starts_with(BOAT) || c.model.starts_with(CRAFT))
}

/// What the radio says of a suspect.
pub(super) fn described(look: &Look) -> Option<String> {
    if let Some(car) = &look.car {
        if off_road(look) {
            // An aircraft is described well enough by being one.
            return car.model.starts_with(BOAT).then(|| "Suspect is in a boat.".into());
        }
        let colour = describe::colour(car.paint);
        return Some(format!("Suspect drives {} {colour} car.", article(colour)));
    }
    let worn = look.clothes?;
    let (top, legs) = (describe::colour(worn.top.0), describe::colour(worn.legs.0));
    Some(format!("Suspect wears {} {top} top and {legs} trousers.", article(top)))
}
fn article(word: &str) -> &'static str {
    if word.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" }
}

/// Puts the smoke into the picture of this frame, follows the player's steps, and keeps the description up to date with what
/// somebody really saw.
fn begin(
    clock: Res<Clock>,
    town: Res<Town>,
    weather: Option<Res<Weather>>,
    rooms: Res<Rooms>,
    wanted: Res<Wanted>,
    mut police: ResMut<Police>,
    mut smoke: ResMut<wants::TeamSmoke>,
    mut out: super::Out,
) {
    let p = &mut *police;
    let now = clock.seconds;
    let stars = p.level.stars();
    let t = &mut p.tactics;
    if !t.placed {
        (t.placed, t.places) = (true, places(&town.city));
    }
    if rooms.is_changed() {
        t.rooms.clone_from(&rooms.0);
    }
    // Not later than one just thrown either: an older game may have been loaded.
    t.clouds.retain(|c| c.until > now && c.until <= now + crate::squad::LASTS);
    let thick = t.clouds.iter().filter(|c| c.from <= now).map(|c| (c.at + Vec3::Y, c.size));
    smoke.set_if_neq(wants::TeamSmoke(thick.collect()));
    p.smokes.extend_from_slice(&smoke.0);
    let Some(mark) = p.mark.as_ref().filter(|m| !m.dead) else {
        t.trail.clear();
        return;
    };
    if mark.car.is_none() && !mark.swims && !mark.flies {
        t.trail.walk(flat(mark.at), now, weather.map_or(0.0, |w| w.rain));
    } else if !t.trail.is_empty() {
        t.trail.clear();
    }
    t.worn.clothes = mark.wears;
    if t.worn.car != mark.look {
        t.worn.car.clone_from(&mark.look);
    }
    let calls = p.level.calls().len();
    if calls > t.calls {
        t.reported = Some(t.worn.clone());
    }
    t.calls = calls;
    if stars == 0 || p.level.identified() && wanted.seen {
        t.seen_at = now;
    }
    if stars > 0 && p.level.identified() && wanted.seen {
        t.word.saw(&t.worn, flat(mark.at), now);
    } else if stars > t.stars {
        let look = t.reported.take().unwrap_or_else(|| t.worn.clone());
        t.word.saw(&look, flat(p.level.last_known().unwrap_or(mark.at)), now);
    }
    t.stars = stars;
    let fits = t.word.fits(&t.worn, now);
    if stars > 0 && t.fitted && !fits {
        // The wardrobe itself says so when it is for the clothes.
        if t.word.faded(now) {
            out.notice.write(Notice { text: "THE POLICE NO LONGER KNOW WHAT YOU LOOK LIKE".into(), big: false, answer: false });
        }
    }
    t.fitted = fits;
    let since = t.word.since();
    if stars > 0 && t.said != since && now - since > DESCRIBES && now >= p.next_shout && now >= p.quiet_until {
        t.said = since;
        // Nobody asks for the car they left when they are out on the water.
        let told = t.word.look().filter(|l| l.car.is_none() || off_road(l) || !off_road(&t.worn));
        if let Some(text) = told.and_then(described) {
            p.next_shout = now + 2.0;
            out.radio(&text);
        }
    }
}

/// The dog on the map, for a player who has to know from where it comes.
fn marks(police: Res<Police>, blips: Option<ResMut<Blips>>, dogs: Query<&Body, With<wants::Dog>>) {
    let (Some(mut blips), Some(mark)) = (blips, &police.mark) else { return };
    if police.level.stars() == 0 {
        return;
    }
    if let Some(body) = dogs.iter().find(|b| b.at.distance(mark.at) < 120.0) {
        blips.0.insert("police:dog".into(), Blip { at: body.at, icon: BlipIcon::Police, far: false });
    }
}

fn described_now(clock: Res<Clock>, police: Res<Police>, mut out: ResMut<wants::Described>) {
    let mut now = wants::Described::default();
    if let Some(mark) = police.mark.as_ref().filter(|_| police.level.stars() > 0) {
        let t = &police.tactics;
        now.known = police.level.fits(&mark.suspect()) && t.known(clock.seconds);
        now.signs = describe::signs(police.level.goes_by(), &t.worn);
        if t.word.faded(clock.seconds) {
            now.signs.iter_mut().for_each(|s| s.fits = false);
        }
    }
    out.set_if_neq(now);
}

fn smoke_out(police: Res<Police>, mut out: ResMut<wants::SmokeOut>) {
    out.set_if_neq(wants::SmokeOut(!police.tactics.clouds.is_empty()));
}

fn out_of_reach(police: Res<Police>, mut out: ResMut<wants::OutOfReach>) {
    out.set_if_neq(wants::OutOfReach(police.perch.now() == Step::Stun));
}

/// Torches in the hands of officers on foot, at night.
fn torches(mut commands: Commands, clock: Res<Clock>, cops: Query<(Entity, Has<wants::Torch>, Has<Dead>, Has<Seated>), With<Cop>>) {
    let night = dark(clock.hour) > TORCH;
    for (who, has, dead, seated) in &cops {
        let wants = night && !dead && !seated;
        if wants && !has {
            commands.entity(who).try_insert(wants::Torch);
        } else if has && !wants {
            commands.entity(who).try_remove::<wants::Torch>();
        }
    }
}
