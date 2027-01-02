//! What there is only one of, and the host keeps it: time, weather, the purse, the goal and the mission's marks. A guest shows them.
//!
//! A guest's own shops and hospital change its `Wallet` as they do alone. The difference from what the host last said goes to the
//! host as [`Word::Pay`], so nothing on the guest has to be stood aside for money.

use super::*;
use crate::{
    protocol::{NO_PURSE, SharedState},
    seam::{Came, Friends, Installs, Scoreboard},
};

/// At least and at most so long between two states.
const SOON: f32 = 0.2;
const EVERY: f32 = 1.0;
/// The guest's clock catches up by this share of its own pace, and jumps only when it is farther off than this.
const HURRY: f64 = 0.1;
const JUMP: f64 = 5.0;
/// Blips of the mission: its keys begin so.
const MISSIONS: &str = "missions/";

#[derive(Resource, Default)]
pub(super) struct Shared {
    /// The guest: the latest from the host.
    state: Option<SharedState>,
    /// The guest: what the host's clock and hour of all days will be by now.
    clock: f64,
    hours: f64,
    /// The hour of all days as this left it in the last frame, to see how far the sky has moved it since.
    left: f64,
    /// The guest: the purse as the host and this machine's own payments left it.
    purse: Option<(i64, i64, i64)>,
    /// Why this machine last paid or was paid.
    why: String,
    fresh: bool,
    goal: bool,
    /// The host: what was last sent to each player, and how long ago.
    sent: [Option<SharedState>; 4],
    since: [f32; 4],
    /// The host: the score as last sent, and how long ago.
    score: Scoreboard,
    scored: f32,
}

fn hours(day: u32, hour: f32) -> f64 {
    f64::from(day) * 24.0 + f64::from(hour)
}

fn icon(name: &str) -> BlipIcon {
    use BlipIcon::*;
    let all = [Mission, Goal, Shop, Garage, Police, Enemy, Car, Air, Event, Bus, Find, Home, Work, Sport, Bicycle, Fuel, Cash];
    all.into_iter().find(|i| format!("{i:?}") == name).unwrap_or(Goal)
}

/// What changes at once worth telling: the small drift of clock and air is left to the once-a-second state.
fn changed(a: &SharedState, b: &SharedState) -> bool {
    a.day != b.day
        || a.rules != b.rules
        || a.cash != b.cash
        || a.account != b.account
        || a.dirty != b.dirty
        || a.goal != b.goal
        || a.count != b.count
        || a.blips != b.blips
        || a.weather.iter().zip(b.weather).any(|(a, b)| (a - b).abs() > 0.1)
}

/// The guest tells the host what its own machine has taken out of the purse, put into it, or moved between cash and account.
pub(super) fn settle(
    side: Res<Side>,
    wallet: Option<Res<Wallet>>,
    mut shared: ResMut<Shared>,
    mut paid: MessageReader<Pay>,
    mut send: MessageWriter<SendWord>,
) {
    if let Some(last) = paid.read().last() {
        shared.why.clone_from(&last.why);
    }
    let (Side::Guest(_), Some(wallet), Some((cash, account, dirty))) = (*side, wallet, shared.purse) else { return };
    let (less, saved) = (cash - wallet.cash, wallet.account - account);
    let amount = less + account - wallet.account;
    shared.purse = Some((wallet.cash, wallet.account, wallet.dirty));
    if wallet.dirty != dirty {
        word(&mut send, Some(0), Word::Dirty { amount: wallet.dirty - dirty });
    }
    // Out of one and into the other: a cash machine.
    let moved = if less.signum() == saved.signum() { less.signum() * less.abs().min(saved.abs()) } else { 0 };
    if moved != 0 {
        word(&mut send, Some(0), Word::Banked { amount: moved });
    }
    if amount != 0 {
        word(&mut send, Some(0), Word::Pay { amount, why: shared.why.clone() });
    }
}

pub(super) fn hear(
    mut heard: MessageReader<HeardWord>,
    side: Res<Side>,
    mut shared: ResMut<Shared>,
    mut wallet: Option<ResMut<Wallet>>,
    mut rules: ResMut<Rules>,
    mut host: ResMut<HostChoices>,
    mut score: ResMut<Scoreboard>,
    mut send: MessageWriter<SendWord>,
) {
    for h in heard.read() {
        if h.from != 0 || !matches!(*side, Side::Guest(_)) {
            continue;
        }
        match &h.what {
            Word::Shared(state) => {
                (shared.clock, shared.hours) = (state.clock, hours(state.day, state.hour));
                if let Some(wallet) = &mut wallet {
                    if state.cash == NO_PURSE {
                        let (cash, account, dirty) = (wallet.cash, wallet.account, wallet.dirty);
                        word(&mut send, Some(0), Word::Brings { cash, account, dirty });
                    } else {
                        (wallet.cash, wallet.account, wallet.dirty) = (state.cash, state.account, state.dirty);
                        shared.purse = Some((state.cash, state.account, state.dirty));
                    }
                }
                rules.set_if_neq(state.rules);
                if matches!(*side, Side::Guest(_)) {
                    host.set_if_neq(HostChoices(Some(Choices { season: state.season, snow: state.snow })));
                }
                shared.state = Some((**state).clone());
                shared.fresh = true;
            }
            Word::Score { rows, seconds_left } => *score = Scoreboard { rows: rows.clone(), seconds_left: *seconds_left },
            _ => {}
        }
    }
}

/// The guest's time and weather, after its own sky has moved them on.
pub(super) fn follow(side: Res<Side>, mut shared: ResMut<Shared>, mut clock: ResMut<Clock>, weather: Option<ResMut<Weather>>) {
    let Side::Guest(_) = *side else { return };
    let shared = &mut *shared;
    let Some(state) = &shared.state else { return };
    let dt = f64::from(clock.dt);
    let now = hours(clock.day, clock.hour);
    // How far this machine's sky went in this frame: the host's has gone as far.
    let step = if shared.fresh { 0.0 } else { (now - shared.left).clamp(0.0, 1.0) };
    if !shared.fresh {
        shared.clock += dt;
        shared.hours += step;
    }
    shared.fresh = false;

    let off = shared.clock - clock.seconds;
    clock.seconds += if off.abs() > JUMP { off } else { off.clamp(-HURRY * dt, HURRY * dt) };

    // Five seconds of the game in hours, by the pace of this sky.
    let jump = if step > 0.0 && dt > 0.0 { JUMP * step / dt } else { 0.1 };
    let off = shared.hours - now;
    let then = if off.abs() > jump { shared.hours } else { now + off.clamp(-HURRY * step, HURRY * step) };
    shared.left = then;
    clock.day = (then / 24.0).floor() as u32;
    clock.hour = (then - f64::from(clock.day) * 24.0) as f32;

    if let Some(mut weather) = weather {
        let [rain, fog, cloud, wet, x, z, snow, cover, cold] = state.weather;
        *weather = Weather { rain, fog, cloud, wet, wind: Vec2::new(x, z), snow, cover, cold };
    }
}

/// The host's goal and mission marks on the guest's screen and map.
pub(super) fn goal(side: Res<Side>, mut shared: ResMut<Shared>, goal: Option<ResMut<Goal>>, blips: Option<ResMut<Blips>>) {
    let Side::Guest(_) = *side else { return };
    let shared = &mut *shared;
    let Some(state) = &shared.state else { return };
    // Without a goal of the host's, one of the guest's own stays; the host's last one is taken away once.
    if let Some(mut goal) = goal
        && (!state.goal.is_empty() || std::mem::take(&mut shared.goal))
    {
        shared.goal = !state.goal.is_empty();
        *goal = Goal { text: state.goal.clone(), seconds_left: state.seconds_left, count: state.count };
    }
    if let Some(mut blips) = blips {
        blips.0.retain(|key, _| !key.starts_with(MISSIONS));
        for (key, at, name, far) in &state.blips {
            blips.0.insert(key.clone(), Blip { at: *at, icon: icon(name), far: *far });
        }
    }
}

pub(super) fn tell(
    side: Res<Side>,
    time: Res<Time<Real>>,
    mut shared: ResMut<Shared>,
    mut came: MessageReader<Came>,
    (rules, friends, installs, parts): (Res<Rules>, Res<Friends>, Res<Installs>, Res<SaveParts>),
    (clock, weather, wallet, goal, blips): (Res<Clock>, Option<Res<Weather>>, Option<Res<Wallet>>, Option<Res<Goal>>, Option<Res<Blips>>),
    choices: Res<Choices>,
    mut send: MessageWriter<SendWord>,
) {
    let came: Vec<u8> = came.read().map(|c| c.number).collect();
    if *side != Side::Host {
        return;
    }
    let w = weather.map(|w| *w).unwrap_or_default();
    let goal = goal.map(|g| g.clone()).unwrap_or_default();
    let marks = blips.iter().flat_map(|b| b.0.iter()).filter(|(key, _)| key.starts_with(MISSIONS));
    let state = SharedState {
        clock: clock.seconds,
        day: clock.day,
        hour: clock.hour,
        weather: [w.rain, w.fog, w.cloud, w.wet, w.wind.x, w.wind.y, w.snow, w.cover, w.cold],
        season: choices.season,
        snow: choices.snow,
        rules: *rules,
        cash: 0,
        account: 0,
        dirty: 0,
        goal: goal.text,
        seconds_left: goal.seconds_left,
        count: goal.count,
        blips: marks.map(|(key, b)| (key.clone(), b.at, format!("{:?}", b.icon), b.far)).collect(),
    };
    // Everybody is told their own purse.
    for friend in friends.0.iter().filter(|f| (1..4).contains(&f.number)) {
        let n = usize::from(friend.number);
        let purse = if rules.shared_purse {
            wallet.as_deref().copied().unwrap_or_default()
        } else {
            let name = purse::key(&installs, friend.number, &friend.name);
            if purse::known(&parts, &name) { purse::of(&parts, &name) } else { Wallet { cash: NO_PURSE, ..default() } }
        };
        let state = SharedState { cash: purse.cash, account: purse.account, dirty: purse.dirty, ..state.clone() };
        shared.since[n] += time.delta_secs();
        let since = shared.since[n];
        let news = since >= SOON && shared.sent[n].as_ref().is_none_or(|s| changed(s, &state));
        if came.contains(&friend.number) || news || since >= EVERY {
            shared.since[n] = 0.0;
            shared.sent[n] = Some(state.clone());
            word(&mut send, Some(friend.number), Word::Shared(Box::new(state)));
        }
    }
}

/// The host's score line, when its rows change, once a second while the time runs, and to whoever comes.
pub(super) fn score(
    side: Res<Side>,
    time: Res<Time<Real>>,
    mut shared: ResMut<Shared>,
    mut came: MessageReader<Came>,
    score: Res<Scoreboard>,
    mut send: MessageWriter<SendWord>,
) {
    let newcomer = came.read().count() > 0 && !score.rows.is_empty();
    if *side != Side::Host {
        return;
    }
    shared.scored += time.delta_secs();
    let due = shared.score != *score && (shared.score.rows != score.rows || shared.scored >= EVERY);
    if due || newcomer {
        (shared.scored, shared.score) = (0.0, score.clone());
        word(&mut send, None, Word::Score { rows: score.rows.clone(), seconds_left: score.seconds_left });
    }
}
