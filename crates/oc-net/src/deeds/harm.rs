//! Harm and crashes between what two machines keep. Whoever keeps the victim takes the health off; a car that hits somebody speaks
//! for itself (see `oc-combat`'s hurts).

use super::*;
use std::collections::HashMap;

/// Both machines may see the same crash: one of them within this long is enough.
const SAME_CRASH: f64 = 1.0;

/// When this machine's car last crashed into theirs, whoever saw it.
#[derive(Default)]
pub(super) struct Crashes(HashMap<(Entity, Entity), f64>);
impl Crashes {
    /// True if this pair has not been told of a moment ago.
    fn fresh(&mut self, pair: (Entity, Entity), now: f64) -> bool {
        self.0.retain(|_, at| (now - *at).abs() < SAME_CRASH);
        self.0.insert(pair, now).is_none()
    }
}

/// Friends do not hurt each other unless they have said so.
fn spared(names: &Names, rules: &Rules, who: Entity, by: Option<Entity>) -> bool {
    !rules.friendly_fire && by.is_some_and(|by| by != who && names.player(by) && names.player(who))
}

/// Marks the others' own persons while nobody can hurt them, so that trying is no crime either.
pub(super) fn shield(mut commands: Commands, names: Names, rules: Res<Rules>, marked: Query<(), With<Shielded>>) {
    for (e, _) in &names.numbered {
        let spare = !rules.friendly_fire && names.afar(e) && names.player(e);
        if spare != marked.contains(e) {
            if spare {
                commands.entity(e).try_insert(Shielded);
            } else {
                commands.entity(e).try_remove::<Shielded>();
            }
        }
    }
}

pub(super) fn hear(
    mut heard: MessageReader<HeardWord>,
    names: Names,
    rules: Res<Rules>,
    clock: Res<Clock>,
    mut echo: ResMut<Echo>,
    mut crashed: Local<Crashes>,
    mut out: ParamSet<(MessageWriter<Hurt>, MessageWriter<Crash>, MessageReader<Crash>)>,
) {
    // What this machine saw itself in the last frame counts first.
    let seen: Vec<Crash> = out.p2().read().copied().collect();
    for c in seen {
        let Some(other) = c.other else { continue };
        let pair = if names.afar(c.car) { (other, c.car) } else { (c.car, other) };
        if names.afar(pair.1) && !names.afar(pair.0) {
            crashed.fresh(pair, clock.seconds);
        }
    }
    for h in heard.read() {
        match h.what {
            Word::Hurt { who, by, amount, how, at, push } => {
                let Some(who) = names.entity(who).filter(|e| !names.afar(*e)) else { continue };
                let by = by.and_then(|by| names.entity(by));
                if !spared(&names, &rules, who, by) {
                    echo.hurt.insert(out.p0().write(Hurt { who, by, amount, how, at, push }).id);
                }
            }
            Word::Crash { car, other, speed, at } => {
                let (Some(theirs), Some(mine)) = (names.entity(car), names.entity(other)) else { continue };
                if !names.afar(mine) && crashed.fresh((mine, theirs), clock.seconds) {
                    echo.crash.insert(out.p1().write(Crash { car: mine, other: Some(theirs), speed, at }).id);
                }
            }
            _ => {}
        }
    }
}

pub(super) fn tell(
    names: Names,
    rules: Res<Rules>,
    mut echo: ResMut<Echo>,
    mut hurts: MessageReader<Hurt>,
    mut crashes: MessageReader<Crash>,
    mut send: MessageWriter<SendWord>,
) {
    for (h, id) in hurts.read_with_id() {
        // A fall is the keeper's own to see.
        if echo.hurt.remove(&id.id) || h.how == Harm::Fall || spared(&names, &rules, h.who, h.by) {
            continue;
        }
        let Some((who, keeper)) = names.theirs(h.who) else { continue };
        let by = h.by.and_then(|by| names.id(by));
        word(&mut send, Some(keeper), Word::Hurt { who, by, amount: h.amount, how: h.how, at: h.at, push: h.push });
    }
    for (c, id) in crashes.read_with_id() {
        if echo.crash.remove(&id.id) {
            continue;
        }
        let Some(other) = c.other else { continue };
        // Core puts the faster one first, whosever it is.
        let (mine, theirs) = if names.afar(c.car) { (other, c.car) } else { (c.car, other) };
        let Some((other, keeper)) = names.theirs(theirs) else { continue };
        let Some(car) = names.id(mine).filter(|_| !names.afar(mine)) else { continue };
        word(&mut send, Some(keeper), Word::Crash { car, other, speed: c.speed, at: c.at });
    }
}
