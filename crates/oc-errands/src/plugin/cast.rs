//! Who is about: they come where nobody sees it, stand and do what they do at this hour, mind what happens near them, and go.

use super::*;
use crate::{
    people::{Does, Looks as Wear, PEOPLE, Spot},
    scenes::{self, Scene},
};

/// They come within this many metres and go beyond that; and nobody comes or goes nearer than `UNSEEN` in plain sight.
const COMES: f32 = 95.0;
const GOES: f32 = 125.0;
const UNSEEN: f32 = 62.0;
/// Behind the camera nobody is seen from here on.
const BEHIND: f32 = 26.0;
/// Farther than this in half a second, and the player has just arrived.
const LEAP: f32 = 60.0;
/// So near they show that they have something to ask.
const LIT: f32 = 32.0;
/// So near they are on the map.
const NEAR: f32 = 75.0;
/// So near they call out to somebody they have not met.
const HAILS: f32 = 9.0;
pub(super) const SEA: f32 = -2.0;

/// One of ours with a body.
#[derive(Debug)]
pub(crate) struct Out {
    pub who: Entity,
    pub at: Vec2,
    yaw: f32,
    /// In a mission, since when.
    pub lent: Option<f64>,
    /// Runs from the player until then; cowers until then.
    flees: f64,
    cowers: f64,
    /// They have said their word to the player on this visit.
    pub said: bool,
}
impl Out {
    pub fn is_calm(&self, now: f64) -> bool {
        self.lent.is_none() && now > self.flees && now > self.cowers
    }
}

#[derive(SystemParam)]
pub(crate) struct Ground<'w, 's> {
    town: Res<'w, Town>,
    view: Res<'w, View>,
    commands: Commands<'w, 's>,
    person: MessageWriter<'w, MakePerson>,
    blocks: MessageWriter<'w, Blocks>,
}
impl Ground<'_, '_> {
    /// On the ground, or on the water.
    fn stand(&self, [x, z]: [f32; 2]) -> Vec3 {
        let p = Vec2::new(x, z);
        let y = self.town.solids.ground(p, 1.2, 0.0);
        Vec3::new(x, y.max(SEA), z)
    }
    /// Whether somebody there may come or go without a wonder.
    fn unseen(&self, p: Vec2) -> bool {
        let to = p - flat(self.view.eye);
        let off = to.length();
        off > UNSEEN || off > BEHIND && to.dot(flat(self.view.forward).normalize_or_zero()) < 0.0
    }
    fn brings(&mut self, seed: u32, wear: Wear, at: [f32; 2], yaw: f32, does: Does) -> Out {
        let mut entity = self.commands.spawn(Looks(wear));
        if let Some(pastime) = pastime(does) {
            entity.insert(pastime);
        }
        let who = entity.id();
        self.person.write(MakePerson { entity: who, owner: OWNER, role: Role::Civilian, seed, at: self.stand(at), yaw });
        Out { who, at: at.into(), yaw, lent: None, flees: 0.0, cowers: 0.0, said: false }
    }
    fn build(&mut self, scene: &Scene, on: bool) {
        let block = |b: &scenes::Brick| {
            let size = Vec3::from_array(b.size);
            Block { centre: self.stand(b.at) + Vec3::Y * (b.up + size.y / 2.0), size, yaw: b.yaw, colour: b.colour, solid: b.solid }
        };
        let blocks = if on { scene.bricks.iter().map(block).collect() } else { Vec::new() };
        self.blocks.write(Blocks { key: format!("errands/loot/{}", scene.id), blocks });
    }
}

pub(super) fn pastime(does: Does) -> Option<Pastime> {
    match does {
        Does::Film => Some(Pastime::Film { both: true }),
        Does::Eats => Some(Pastime::Meal { table: false }),
        Does::Guitar => Some(Pastime::Guitar),
        Does::Umbrella => Some(Pastime::Umbrella { colour: 2 }),
        Does::Stand | Does::Call => None,
    }
}

type Bodies<'w, 's> = Query<'w, 's, (&'static Body, &'static Owner, Has<Dead>, Option<&'static Seated>), Without<Player>>;

/// Twice a second: who and what should be there, and who can go.
pub(super) fn come_and_go(
    mut errands: ResMut<Errands>,
    (story, clock): (Res<Story>, Res<Clock>),
    player: Query<&Body, With<Player>>,
    bodies: Bodies,
    mut blips: ResMut<Blips>,
    mut get_out: MessageWriter<GetOut>,
    mut row: ResMut<PhoneRow>,
    mut st: Ground,
) {
    let g = &mut *errands;
    // Whoever comes back from a mission is ours again.
    for out in g.out.values_mut() {
        if let (Some(since), Ok((body, owner, _, seated))) = (out.lent, bodies.get(out.who))
            && owner.0 == OWNER
            && clock.seconds > since + 1.0
        {
            (out.lent, out.at, out.yaw, out.said) = (None, flat(body.at), body.yaw, true);
            if seated.is_some() {
                get_out.write(GetOut { who: out.who, dive: false });
            }
        }
    }
    if clock.seconds < g.look {
        return;
    }
    g.look = clock.seconds + EVERY;
    let Ok(me) = player.single().map(|b| flat(b.at)) else { return };
    let (now, done) = (hours(&clock), &story.quests.done);
    let fresh = g.last.replace(me).is_none_or(|l| l.distance(me) > LEAP);
    let playing = story.playing.as_ref().map(|(id, goal)| (id.as_str(), *goal));
    let busy_with = playing.and_then(|(id, _)| who_asks(id));

    // Bodies that are gone, taken by somebody else, or dead: those are cleared away by others.
    g.out.retain(|_, o| bodies.get(o.who).is_ok_and(|b| o.lent.is_some() || b.1.0 == OWNER && !b.2));
    g.extras.retain(|_, o| bodies.get(o.who).is_ok_and(|b| b.1.0 == OWNER && !b.2));

    for p in PEOPLE {
        let spot = p.spot(clock.hour, done);
        let away = g.ledger.get(p.id).is_away(now) || busy_with == Some(p);
        let gap = Vec2::from(spot.at).distance(me);
        match g.out.get(p.id) {
            Some(o) if o.lent.is_some() => {}
            Some(o) => {
                let there = o.at.distance(spot.at.into()) < 2.0 && !away;
                let off = o.at.distance(me);
                if off > GOES || !there && (fresh || off > 6.0) && st.unseen(o.at) {
                    st.commands.entity(o.who).try_despawn();
                    g.out.remove(p.id);
                }
            }
            None if !away && gap < COMES && (fresh || st.unseen(spot.at.into())) && g.out.len() + g.extras.len() < MOST => {
                let out = st.brings(p.seed, p.looks, spot.at, spot.yaw, spot.does);
                g.out.insert(p.id, out);
            }
            None => {}
        }
        mark(g, p, spot, &story, gap, away, &mut blips, &st);
    }

    for scene in scenes::all() {
        let gap = Vec2::from(scene.at).distance(me);
        let on = scene.is_on(done, playing);
        let during = matches!(scene.when, scenes::When::During(..) | scenes::When::Until(..));
        let stands = g.built.contains(scene.id);
        // Boxes may stand while they are far: they cost nothing. They only come and go where nobody looks, or as a goal asks.
        if on && !stands && gap < 400.0 && (fresh || during || gap > UNSEEN || st.unseen(scene.at.into())) {
            st.build(scene, true);
            g.built.insert(scene.id);
        } else if stands && (gap > 450.0 || !on && (during || st.unseen(scene.at.into()))) {
            st.build(scene, false);
            g.built.remove(scene.id);
        }
        for (i, e) in scene.folk.iter().enumerate() {
            let (key, gap) = ((scene.id, i), Vec2::from(e.at).distance(me));
            let here = g.extras.get(&key).map(|o| (o.who, o.at));
            match here {
                Some((who, at)) if gap > GOES || !on && st.unseen(at) => {
                    st.commands.entity(who).try_despawn();
                    g.extras.remove(&key);
                }
                None if on && gap < COMES && (fresh || during || st.unseen(e.at.into())) && g.out.len() + g.extras.len() < MOST => {
                    let out = st.brings(e.seed, e.looks, e.at, e.yaw, e.does);
                    g.extras.insert(key, out);
                }
                _ => {}
            }
        }
    }
    let (right, note) = Page::front(&g.facts(&story, &clock));
    row.set_if_neq(PhoneRow { right, note });
}

/// On the map: whoever is near and not yet known, or has something to ask, and whoever the player was told of and has not met.
#[expect(clippy::too_many_arguments)]
fn mark(g: &Errands, p: &Person, spot: &Spot, story: &Story, gap: f32, away: bool, blips: &mut Blips, st: &Ground) {
    let key = format!("errands/{}", p.id);
    let life = g.ledger.get(p.id);
    let asks = life::next_quest(p, &g.ledger, &story.quests).is_some();
    let lent = g.out.get(p.id).is_some_and(|o| o.lent.is_some());
    if !away && !lent && (life.told && !life.met || gap < NEAR && (asks || !life.met)) {
        blips.0.insert(key, Blip { at: st.stand(spot.at), icon: BlipIcon::Find, far: false });
    } else {
        blips.0.remove(&key);
    }
}

/// Every frame, for the few who are there: they stand, look, cower, run, and call out once.
pub(super) fn keep(
    mut errands: ResMut<Errands>,
    (story, clock, held, view): (Res<Story>, Res<Clock>, Res<Held>, Res<View>),
    player: Query<&Body, With<Player>>,
    mut people: Query<(&Body, &mut Walk, &mut Act), Without<Player>>,
    mut marks: ResMut<Marks>,
    mut alarms: MessageReader<Alarm>,
    mut tell: Tell,
) {
    let g = &mut *errands;
    let now = clock.seconds;
    let alarms: Vec<Alarm> = alarms.read().filter(|a| !matches!(a.kind, AlarmKind::Siren | AlarmKind::Horn)).copied().collect();
    let Ok(me) = player.single().copied() else { return };
    let talks = g.talk.as_ref().map(|o| o.who);
    let mut lit = Vec::new();
    let ours = g.out.iter_mut().map(|(id, o)| (people::find(id), None, o));
    let extras = g.extras.iter_mut().map(|((scene, i), o)| (None, scenes::all().find(|s| s.id == *scene).map(|s| &s.folk[*i]), o));
    for (p, extra, out) in ours.chain(extras).filter(|o| o.2.lent.is_none()) {
        let Ok((body, mut walk, mut act)) = people.get_mut(out.who) else { continue };
        let (at, to) = (flat(body.at), flat(me.at) - flat(body.at));
        let gap = to.length();
        if alarms.iter().any(|a| flat(a.at).distance(at) < a.reach.min(45.0)) {
            out.cowers = now + 7.0;
        }
        // Held at gunpoint: hands up, and it is not forgotten.
        let aimed = held.threatens() && gap < 12.0 && {
            let line = body.at + Vec3::Y * 1.2 - view.eye;
            let along = line.dot(view.forward);
            along > 0.0 && (line - view.forward * along).length() < 0.6
        };
        if aimed && now > out.cowers {
            if let Some(p) = p {
                g.ledger.of(p).deed(life::Deed::Threat, hours(&clock));
            }
            out.cowers = now + 7.0;
        }
        let does = p.map(|p| p.spot(clock.hour, &story.quests.done).does).or(extra.map(|e| e.does));
        let (way, speed, face, what) = if now < out.flees {
            (-to.normalize_or_zero(), 4.6, None, Act::Move)
        } else if aimed {
            (Vec2::ZERO, 0.0, Some(to.x.atan2(to.y)), Act::HandsUp)
        } else if now < out.cowers {
            (Vec2::ZERO, 0.0, Some(out.yaw), Act::Cower)
        } else if talks == Some(out.who) {
            (Vec2::ZERO, 0.0, Some(to.x.atan2(to.y)), Act::Talk)
        } else {
            let face = if gap < 4.0 { to.x.atan2(to.y) } else { out.yaw };
            (Vec2::ZERO, 0.0, Some(face), if does == Some(Does::Call) { Act::CallPhone } else { Act::Move })
        };
        *walk = Walk { way, speed, face, jump: false };
        if *act != what {
            *act = what;
        }
        if now < out.flees {
            out.at = at;
            continue;
        }
        if !out.is_calm(now) || talks.is_some() {
            continue;
        }
        // A word for whoever comes by, once on each visit.
        if gap < HAILS && !out.said && me.velocity.length() < 7.0 && !story.quests.busy {
            out.said = true;
            g.turn += 1;
            match (p, extra) {
                (Some(p), _) if !g.ledger.get(p.id).met => tell.say(p.first(), p.hail),
                (None, Some(e)) => tell.say(e.name, e.says[g.turn % e.says.len()]),
                _ => {}
            }
        }
        if let Some(p) = p
            && gap < LIT
            && !story.quests.busy
            && (life::next_quest(p, &g.ledger, &story.quests).is_some() || !g.ledger.get(p.id).met)
        {
            lit.push(body.at + Vec3::Y * 2.0);
        }
    }
    marks.set_if_neq(Marks(lit));
}

/// Somebody hurt one of ours, or worse.
pub(super) fn harm(
    mut errands: ResMut<Errands>,
    (story, clock): (Res<Story>, Res<Clock>),
    player: Query<Entity, With<Player>>,
    (mut hurts, mut deaths): (MessageReader<Hurt>, MessageReader<Died>),
    mut notice: MessageWriter<Notice>,
) {
    let (g, now) = (&mut *errands, hours(&clock));
    let me = player.single().ok();
    for h in hurts.read().filter(|h| h.amount > 0.0) {
        if let Some(o) = g.extras.values_mut().find(|o| o.who == h.who) {
            o.flees = clock.seconds + 9.0;
        }
        let Some((id, o)) = g.out.iter_mut().find(|(_, o)| o.who == h.who) else { continue };
        if o.lent.is_some() {
            continue;
        }
        let first = clock.seconds > o.flees;
        o.flees = clock.seconds + 9.0;
        if first
            && h.by.is_some()
            && h.by == me
            && let Some(p) = people::find(id)
        {
            g.ledger.of(p).deed(life::Deed::Hurt, now);
        }
    }
    for d in deaths.read() {
        g.extras.retain(|_, o| o.who != d.who);
        let Some(id) = g.out.iter().find(|(_, o)| o.who == d.who).map(|(id, _)| *id) else { continue };
        let Some(p) = people::find(id) else { continue };
        let by_player = d.by.is_some() && d.by == me;
        let quest = story.playing.as_ref().filter(|(id, _)| who_asks(id) == Some(p)).map(|(id, _)| id.clone());
        match quest {
            // The mission is lost, and may be tried again with them.
            Some(quest) => {
                g.out.remove(id);
                g.fallen = Some((p, quest, by_player, clock.seconds));
            }
            None => g.bury(p, by_player, now, &mut notice),
        }
    }
}
