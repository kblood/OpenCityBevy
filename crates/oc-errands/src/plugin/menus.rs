//! The talk and the phone's page: the keys and the menu are the player's, the words come from the rules.

use super::*;
use crate::{
    life::Deed,
    people::Favour,
    phone::Press,
    talk::{Ask, Come},
};

/// How every hint of ours begins: with it in the last picture, the key is meant for us.
pub(super) const HINT: &str = "E  TALK TO ";
/// As every talk in the street.
const RANK: u8 = 1;
const REACH: f32 = 2.4;
/// How far off the talk is over.
const APART: f32 = 4.0;
/// The player stands.
const STANDS: f32 = 0.9;
type Hero<'a> = (Entity, &'a Body, Has<Seated>, Has<Dead>, &'a mut Health);
type Craft<'a> = (Entity, &'a Body, &'a Vehicle, &'a Owner, Has<OffRoad>);
/// The nearest car that a friend can mend.
const HEARS: f32 = 9.0;

/// Nothing solid between the player's eyes and somebody's chest. `me`: the player's feet.
fn clear(town: &Town, me: Vec3, them: Vec2) -> bool {
    let to = Vec3::new(them.x, town.solids.ground(them, 1.2, 0.0).max(cast::SEA) + 1.2, them.y);
    let from = me + Vec3::Y * 1.5;
    let off = from.distance(to);
    off < 0.5 || town.solids.sweep(from, (to - from) / off, off, 0.1) > off - 0.4
}

/// The keys and what they steer.
#[derive(SystemParam)]
pub(super) struct Desk<'w> {
    menu: ResMut<'w, Menu>,
    pressed: ResMut<'w, Pressed>,
    prompt: ResMut<'w, Prompt>,
    held: Res<'w, Held>,
    wanted: Res<'w, Wanted>,
}
impl Desk<'_> {
    fn close(&mut self) {
        if self.menu.owner == OWNER {
            *self.menu = Menu::default();
            self.pressed.focus = Focus::Game;
        }
        // The same press opens nothing else.
        self.pressed.just.clear();
    }
    fn open(&mut self) {
        self.pressed.focus = Focus::Menu;
        self.pressed.just.clear();
    }
    fn draw(&mut self, title: &str, rows: Vec<MenuRow>, chosen: usize, note: &str) {
        *self.menu = Menu { owner: OWNER.into(), title: title.into(), rows, chosen, note: note.into() };
    }
    fn arrows(&self) -> Option<bool> {
        self.pressed.now(Action::Down).then_some(true).or(self.pressed.now(Action::Up).then_some(false))
    }
}

fn draw(talk: &Talk, facts: &Facts, desk: &mut Desk) {
    let row = |a: &Ask| {
        let (text, right, greyed) = talk.text(*a, facts);
        MenuRow { text: text.into(), right: right.into(), greyed }
    };
    let rows = talk.rows(facts).iter().map(row).collect();
    desk.draw(talk.who.name, rows, talk.chosen, &talk.note);
}

pub(super) fn talking(
    mut errands: ResMut<Errands>,
    (story, clock, town): (Res<Story>, Res<Clock>, Res<Town>),
    mut desk: Desk,
    mut player: Query<Hero, With<Player>>,
    crafts: Query<Craft, Without<Player>>,
    mut commands: Commands,
    mut tell: Tell,
) {
    let g = &mut *errands;
    let Ok((me, body, seated, dead, mut health)) = player.single_mut() else { return };
    let (body, now) = (*body, clock.seconds);
    let busy = seated || dead || desk.wanted.stars > 0;

    let Some(mut open) = g.talk.take() else {
        if busy || desk.held.aiming || desk.pressed.focus != Focus::Game || !desk.menu.owner.is_empty() || body.velocity.length() > STANDS {
            return;
        }
        let near = |o: &Out| o.at.distance(flat(body.at));
        let calm = g.out.iter().filter(|(_, o)| o.is_calm(now) && near(o) < REACH && clear(&town, body.at, o.at));
        let Some((id, out)) = calm.min_by(|a, b| near(a.1).total_cmp(&near(b.1))) else { return };
        let Some(p) = people::find(id) else { return };
        desk.prompt.offer(RANK, format!("{HINT}{}", p.first().to_uppercase()));
        if !g.hinted || !desk.pressed.now(Action::Interact) {
            return;
        }
        let who = out.who;
        g.turn += 1;
        let talk = Talk::new(p, &g.facts(&story, &clock), g.turn);
        g.ledger.of(p).met = true;
        tell.click("menu-choose");
        draw(&talk, &g.facts(&story, &clock), &mut desk);
        desk.open();
        g.talk = Some(Open { talk, who });
        return;
    };

    let p = open.talk.who;
    let here = g.out.get(p.id).is_some_and(|o| o.who == open.who && o.is_calm(now) && o.at.distance(flat(body.at)) < APART);
    if busy || !here || desk.menu.owner != OWNER {
        desk.close();
        return;
    }
    let come = if let Some(down) = desk.arrows() {
        tell.click("menu-move");
        open.talk.step(down, &g.facts(&story, &clock));
        Come::Stays
    } else if desk.pressed.now(Action::Back) {
        tell.click("menu-back");
        open.talk.leave()
    } else if desk.pressed.now(Action::Accept) {
        tell.click("menu-choose");
        open.talk.take(&g.facts(&story, &clock))
    } else {
        g.talk = Some(open);
        return;
    };
    match come {
        Come::Stays => {}
        Come::Bye => return desk.close(),
        Come::Tells(other) => {
            g.ledger.of(other).told = true;
            let at = other.spot(clock.hour, &story.quests.done).at;
            tell.mark.write(MarkMap(at.into()));
        }
        Come::Sorry => {
            let life = g.ledger.of(p);
            life.deed(Deed::Sorry, hours(&clock));
        }
        Come::Begins(quest) => {
            tell.release.write(Release { entity: open.who, to: "missions" });
            tell.begin.write(Begin { quest, who: open.who });
            commands.entity(open.who).try_remove::<Pastime>();
            if let Some(o) = g.out.get_mut(p.id) {
                o.lent = Some(now);
            }
            return desk.close();
        }
        Come::Does(favour, place) => {
            let done = does(g, p, favour, place, (me, &mut health), hours(&clock), &crafts, &mut commands, &mut tell);
            match done {
                Ok(true) => return desk.close(),
                Ok(false) => {}
                Err(why) => open.talk.note = why.into(),
            }
        }
    }
    draw(&open.talk, &g.facts(&story, &clock), &mut desk);
    g.talk = Some(open);
}

/// Does somebody's favour. True when the talk is over with it.
#[expect(clippy::too_many_arguments)]
fn does(
    g: &mut Errands,
    p: &'static Person,
    favour: Favour,
    place: Option<usize>,
    (me, health): (Entity, &mut Health),
    now: f64,
    crafts: &Query<Craft, Without<Player>>,
    commands: &mut Commands,
    tell: &mut Tell,
) -> Result<bool, &'static str> {
    let mut over = false;
    match favour {
        Favour::Breath | Favour::Rebate(_) | Favour::Clothes(_) => return Ok(false),
        Favour::Calm => _ = tell.favour.write(Favoured::Calm),
        Favour::Mend => return Err("Where is it? Stand next to it and ring me."),
        Favour::Patch => health.now = health.full,
        Favour::Bed => {
            health.now = health.full;
            // Until seven o'clock.
            tell.favour.write(Favoured::Hours((31.0 - now.rem_euclid(24.0) as f32).rem_euclid(24.0).max(1.0)));
            over = true;
        }
        Favour::Ride(places) => {
            let Some((name, at, yaw)) = place.and_then(|n| places.get(n)) else { return Ok(false) };
            tell.teleport.write(Teleport { who: me, at: Vec3::from_array(*at), yaw: *yaw });
            tell.favour.write(Favoured::Hours(0.4));
            tell.notice(*name);
            over = true;
        }
        Favour::Lend(model, paint, [x, z], yaw) => {
            let spot = Vec2::new(x, z);
            if let Some((e, body, v, owner, _)) = g.loan.and_then(|e| crafts.get(e).ok()) {
                if owner.0 != OWNER || v.seats.iter().any(Option::is_some) || flat(body.at).distance(spot) < 12.0 {
                    return Err("But you have it already. Look where you left it.");
                }
                commands.entity(e).try_despawn();
            } else if crafts.iter().any(|(_, b, ..)| flat(b.at).distance(spot) < 4.0) {
                return Err("Something stands in its place. Move that first.");
            }
            let entity = commands.spawn_empty().id();
            let at = Vec3::new(x, 0.2, z);
            tell.car.write(MakeCar {
                entity,
                owner: OWNER,
                model: model.into(),
                paint,
                keeper: Keeper::Story,
                at,
                yaw,
                motion: Motion::Free,
            });
            tell.mark.write(MarkMap(spot));
            g.loan = Some(entity);
        }
    }
    g.ledger.of(p).used = life::day_of(now);
    Ok(over)
}

pub(super) fn phone(
    mut errands: ResMut<Errands>,
    (story, clock): (Res<Story>, Res<Clock>),
    mut opened: MessageReader<OpenPhone>,
    mut back: MessageWriter<ToPhone>,
    mut desk: Desk,
    mut player: Query<Hero, With<Player>>,
    crafts: Query<Craft, Without<Player>>,
    mut commands: Commands,
    mut tell: Tell,
) {
    let g = &mut *errands;
    let begins = opened.read().count() > 0 && desk.menu.owner.is_empty();
    if begins {
        g.page = Some(Page::default());
        desk.open();
    }
    let Some(mut page) = g.page.take() else { return };
    let Ok((me, body, _, dead, mut health)) = player.single_mut() else { return };
    if dead || !begins && desk.menu.owner != OWNER {
        return desk.close();
    }
    let rows = page.rows(&g.facts(&story, &clock), clock.hour);
    let mut note = None;
    if let Some(down) = desk.arrows() {
        tell.click("menu-move");
        page.chosen = (page.chosen + if down { 1 } else { rows.len() - 1 }) % rows.len();
    } else if desk.pressed.now(Action::Back) {
        tell.click("menu-back");
        let Some(p) = page.of.take() else {
            desk.close();
            back.write(ToPhone);
            return;
        };
        let list = Page::default().rows(&g.facts(&story, &clock), clock.hour);
        page.chosen = list.iter().position(|r| r.does == Press::Open(p)).unwrap_or(0);
    } else if desk.pressed.now(Action::Accept) {
        tell.click("menu-choose");
        match rows[page.chosen.min(rows.len() - 1)].does {
            Press::Nothing => {}
            Press::Open(p) => page = Page { of: Some(p), chosen: 0 },
            Press::Mark(p) => {
                tell.mark.write(MarkMap(p.spot(clock.hour, &story.quests.done).at.into()));
                note = Some("Marked on your map.".to_string());
            }
            Press::Ring(p) => {
                let facts = g.facts(&story, &clock);
                let no = life::refuses(p, facts.ledger, facts.quests, facts.now).flatten();
                note = Some(match (no, p.favour) {
                    (Some(no), _) => no.into(),
                    (None, Favour::Calm) if desk.wanted.stars == 0 => "\"Nobody is after you. Save it for when they are.\"".into(),
                    (None, Favour::Calm) if desk.wanted.stars > 2 || desk.wanted.seen => {
                        "\"With that many of them looking at you? Get out of their sight first. Two stars, no more.\"".into()
                    }
                    (None, Favour::Mend) => {
                        let far = |c: &(Entity, &Body, &Vehicle, &Owner, bool)| c.1.at.distance(body.at);
                        let near = crafts.iter().filter(|c| !c.4 && far(c) < HEARS);
                        let car = near.min_by(|a, b| far(a).total_cmp(&far(b))).map(|c| c.0);
                        match car {
                            Some(e) => {
                                tell.favour.write(Favoured::Mend(e));
                                g.ledger.of(p).used = life::day_of(hours(&clock));
                                format!("\"{}\"", p.favour_lines[1])
                            }
                            None => "\"I can't hear an engine. Stand next to the car.\"".into(),
                        }
                    }
                    (None, favour) => {
                        let done = does(g, p, favour, None, (me, &mut health), hours(&clock), &crafts, &mut commands, &mut tell);
                        format!("\"{}\"", done.err().unwrap_or(p.favour_lines[1]))
                    }
                });
            }
        }
    }
    let rows = page.rows(&g.facts(&story, &clock), clock.hour);
    page.chosen = page.chosen.min(rows.len() - 1);
    // What they said stays until the next key.
    let note = note.or_else(|| (desk.pressed.just.is_empty() && !begins).then(|| desk.menu.note.clone()));
    let note = note.unwrap_or_else(|| rows[page.chosen].note.clone());
    let lines = rows.iter().map(|r| MenuRow { text: r.text.clone(), right: r.right.clone(), greyed: r.greyed }).collect();
    desk.draw(page.title(), lines, page.chosen, &note);
    g.page = Some(page);
}
