//! What a script needs to watch the police deal with somebody else than the player: `case ...`, see `play.rs`.

use super::{story::place_near, *};
use oc_police::wants::{Answer, Cases, Deed, InHand, Outcome, Rehearsal, Report, Stage, at_station};
use oc_rescue::wants::Stretcher;

/// Whom the script has put there, and when they were last reported.
#[derive(Default)]
pub(super) struct Put {
    who: Option<Entity>,
    told: f64,
    /// Since when nobody is in the hands of the police.
    idle: f32,
    /// The police have no cars.
    carless: bool,
}

#[derive(SystemParam)]
pub(super) struct Desk<'w, 's> {
    commands: Commands<'w, 's>,
    cases: Res<'w, Cases>,
    rehearsal: ResMut<'w, Rehearsal>,
    report: MessageWriter<'w, Report>,
    put: Local<'s, Put>,
    beds: Query<'w, 's, (&'static Body, &'static Stretcher)>,
}

fn deed(word: &str) -> Option<Deed> {
    Some(match word {
        "small" => Deed::Small,
        "driving" => Deed::Driving,
        "theft" => Deed::Theft,
        "robbery" => Deed::Robbery,
        _ => return None,
    })
}
fn outcome(word: &str) -> Option<Outcome> {
    Some(match word {
        "warning" => Outcome::Warning,
        "fine" => Outcome::Fine,
        "let-go" => Outcome::LetGo,
        "arrest" => Outcome::Arrest,
        _ => return None,
    })
}
fn answer(word: &str) -> Answer {
    match word {
        "argues" => Answer::Argues,
        "runs" => Answer::Runs,
        "fights" => Answer::Fights,
        _ => Answer::Complies,
    }
}
/// How far a case is, in the word of a script.
fn stage(word: &str) -> Option<Stage> {
    let all = [
        Stage::Approach,
        Stage::Order,
        Stage::Argue,
        Stage::Flight,
        Stage::Fight,
        Stage::Yield,
        Stage::Talk,
        Stage::Write,
        Stage::Cuffs,
        Stage::Medics,
        Stage::Treated,
        Stage::Aid,
        Stage::Led,
        Stage::Loads,
        Stage::Waits,
        Stage::Rides,
    ];
    all.into_iter().find(|s| format!("{s:?}").eq_ignore_ascii_case(word))
}

/// Whether a place shows a stretcher from its side.
fn beside(bed: &Body, from: Vec2) -> bool {
    let way = (from - flat(bed.at)).normalize_or_zero();
    way.dot(Vec2::new(bed.yaw.sin(), bed.yaw.cos())).abs() < 0.6
}

impl Desk<'_, '_> {
    /// Whether the step is done, and whether it went well.
    pub fn go(&mut self, play: &mut Play, w: &World, (send, hands): (&mut Send, &mut Hands), words: &[&str], first: bool) -> Option<bool> {
        let word = |i: usize| words.get(i).copied().unwrap_or("");
        let number = |i: usize, otherwise: f32| word(i).parse::<f32>().unwrap_or(otherwise);
        let (t, now) = (play.t, w.clock.seconds);
        // The one that `put` was for, not somebody else whom a patrol stops meanwhile.
        let what = (word(1) == "put").then(|| deed(word(2))).flatten();
        let ours = |c: &&InHand| what.map_or_else(|| self.put.who.is_none_or(|who| who == c.who), |what| what == c.deed);
        let case = self.cases.0.iter().find(ours).copied();
        self.put.idle = if first || case.is_some() { 0.0 } else { self.put.idle + w.dt };
        // Where they are, or the car they sit in.
        let spot = case.and_then(|c| w.people.iter().find(|p| p.id == c.who)).map(|p| {
            let car = p.seated.and_then(|s| w.cars.iter().find(|c| c.id == s.car));
            car.map_or((p.at, 0.3), |c| (c.at, c.half.z))
        });
        if first || t % 5.0 < w.dt {
            let of = |c: InHand| format!("{:?}, at {:?}", c.stage, spot.map(|s| flat(s.0).round()));
            println!("{now:7.1}  CASE {}", case.map_or("none".into(), of));
        }
        // Beside them all the way: set down so near again whenever they are twice as far away.
        if let ("until" | "look", Some((at, long))) = (word(1), spot) {
            let far = number(4 - usize::from(word(1) == "look"), 0.0);
            if far > 0.0 && at.distance(w.me.at) > far * 2.0 {
                let body = Body { at, half: Vec3::new(0.3, 0.9, long), ..default() };
                if let Some((p, yaw)) = watch::place_near(&w.game.solids, &body, far) {
                    send.teleport.write(Teleport { who: w.me.id, at: Vec3::new(p.x, at.y + 0.3, p.y), yaw });
                }
            }
        }
        if self.put.carless {
            // Whoever drives one goes with it. The crew of the case is on foot by then.
            for c in w.cars.iter().filter(|c| c.vehicle.keeper == Keeper::Police && w.me.seated.is_none_or(|s| s.car != c.id)) {
                for e in c.vehicle.seats.iter().flatten().chain([&c.id]) {
                    self.commands.entity(*e).try_despawn();
                }
            }
        }
        match word(1) {
            "nocars" => {
                self.put.carless = word(2) != "off";
                Some(true)
            }
            "put" => {
                let Some(what) = deed(word(2)) else { return Some(false) };
                if first {
                    let check = Some(what).filter(|d| !d.crime());
                    *self.rehearsal = Rehearsal { answer: Some(answer(word(4))), outcome: outcome(word(3)), caught: Some(true), check };
                    self.put.who = None;
                }
                if let Some(c) = case.filter(|c| c.stage != Stage::Approach) {
                    self.put.who = Some(c.who);
                    self.rehearsal.check = None;
                    return Some(true);
                }
                let patrol = |c: &&Wagon| c.vehicle.keeper == Keeper::Police && c.vehicle.seats[0].is_some() && !c.vehicle.siren;
                let near = w.cars.iter().filter(patrol).any(|c| c.at.distance(w.me.at) < 110.0);
                if what.crime() && near && self.cases.0.is_empty() && now - self.put.told > 20.0 {
                    if let Some(who) = self.put.who {
                        if let Some(there) = w.people.iter().find(|p| p.id == who && !p.dead) {
                            self.tell(w, who, what, there.at);
                        }
                    } else if let Some(at) = place_near(w, w.me.at) {
                        let entity = self.commands.spawn_empty().id();
                        let at = Vec3::new(at.x, 0.3, at.y);
                        send.person.write(MakePerson { entity, owner: "script", role: Role::Criminal, seed: 41, at, yaw: 0.0 });
                        self.put.who = Some(entity);
                        self.put.told = now - 19.0;
                    }
                }
                let over = t > number(5, 100.0);
                if over {
                    self.rehearsal.check = None;
                }
                over.then_some(false)
            }
            // So much of their full health is left, as after a fight.
            "hurt" => {
                let share = number(2, 0.4);
                if let Some(mut them) = case.and_then(|c| self.commands.get_entity(c.who).ok()) {
                    them.queue_silenced(move |mut e: EntityWorldMut| {
                        if let Some(mut health) = e.get_mut::<Health>() {
                            health.now = health.full * share;
                        }
                    });
                    return Some(true);
                }
                Some(false)
            }
            // Set down at the side of a stretcher as soon as somebody lies on one, and looks at it. With "bed", an empty one will do.
            "stretcher" | "bed" => {
                let far = |b: &&Body| b.at.distance(w.me.at);
                let beds = self.beds.iter().filter(|b| b.1.loaded || word(1) == "bed").map(|b| b.0);
                let Some(bed) = beds.min_by(|a, b| far(a).total_cmp(&far(b))) else {
                    return (t > number(3, 5.0)).then_some(false);
                };
                if play.part == 0.0 {
                    let far = number(2, 3.0);
                    // Whoever pushes it, or walks beside it, does not stand before it.
                    let open = |p: Vec2| {
                        let way = flat(bed.at) - p;
                        let before = |m: &Man| {
                            let d = flat(m.at) - p;
                            let along = d.dot(way.normalize_or_zero());
                            m.id != w.me.id && (-0.5..way.length() - 0.5).contains(&along) && d.length_squared() - along * along < 0.5
                        };
                        beside(bed, p) && !w.people.iter().any(before)
                    };
                    if let Some((p, yaw)) = watch::place_from(&w.game.solids, bed, bed.at.y, far, open) {
                        send.teleport.write(Teleport { who: w.me.id, at: Vec3::new(p.x, bed.at.y + 0.3, p.y), yaw });
                        play.part = t + 0.3;
                    }
                    return (t > number(3, 5.0)).then_some(false);
                }
                let off = play.look(w, hands, bed.at + Vec3::Y);
                (t > play.part && off < 0.1 || t > play.part + 1.0).then_some(true)
            }
            // Set down some metres from them, with a clear view.
            "upto" => {
                let Some((at, long)) = spot else { return (t > 3.0).then_some(false) };
                let body = Body { at, half: Vec3::new(0.3, 0.9, long), ..default() };
                let place = watch::place_near(&w.game.solids, &body, number(2, 7.0));
                if let Some((p, yaw)) = place {
                    send.teleport.write(Teleport { who: w.me.id, at: Vec3::new(p.x, at.y + 0.3, p.y), yaw });
                    return Some(true);
                }
                (t > 3.0).then_some(false)
            }
            "until" => {
                let wanted = stage(word(2));
                let door = word(2) == "door";
                if wanted.is_none() && !door {
                    return Some(false);
                }
                if let Some((at, _)) = spot {
                    play.look(w, hands, at + Vec3::Y);
                }
                let there = door && spot.is_some_and(|s| at_station(flat(s.0)));
                if there || case.is_some_and(|c| Some(c.stage) == wanted) {
                    return Some(true);
                }
                (t > number(3, 60.0) || self.put.idle > 3.0).then_some(false)
            }
            "look" => {
                if let Some((at, _)) = spot {
                    play.look(w, hands, at + Vec3::Y);
                }
                (t > number(2, 1.0)).then_some(spot.is_some())
            }
            "over" => {
                if let Some((at, _)) = spot {
                    play.look(w, hands, at + Vec3::Y);
                }
                if self.put.idle > 1.0 {
                    *self.rehearsal = Rehearsal::default();
                    return Some(true);
                }
                (t > number(2, 90.0)).then_some(false)
            }
            _ => Some(false),
        }
    }

    fn tell(&mut self, w: &World, by: Entity, what: Deed, at: Vec3) {
        self.put.told = w.clock.seconds;
        let kind = if what == Deed::Robbery { CrimeKind::Robbery } else { CrimeKind::CarTheft };
        self.report.write(Report { who: w.me.id, crime: Crime { kind, by, victim: None, at }, calls_in_seconds: 0.0 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stretcher_is_looked_at_from_its_side() {
        let bed = Body { at: Vec3::new(5.0, 0.0, 5.0), yaw: std::f32::consts::FRAC_PI_2, ..default() };
        let seen = [(5.0, 8.0), (6.0, 2.0), (8.0, 5.0), (2.0, 5.5)].map(|(x, z)| beside(&bed, Vec2::new(x, z)));
        assert_eq!(seen, [true, true, false, false]);
    }

    #[test]
    fn a_script_can_name_every_stage_and_outcome() {
        assert!(["yield", "write", "led", "loads", "rides"].iter().all(|w| stage(w).is_some()) && stage("dances").is_none());
        assert!(["warning", "fine", "let-go", "arrest"].iter().all(|w| outcome(w).is_some()));
        assert!(["small", "driving", "theft", "robbery"].iter().all(|w| deed(w).is_some()));
    }
}
