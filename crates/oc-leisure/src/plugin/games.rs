//! Plays the running game: the player's keys go in, and what is to be seen, heard and paid comes out.

use super::*;
use crate::{
    Keys, fish,
    fish::{HIGH, SLACK, Stage},
    golf::HOLES,
    hoops::{BALLS, RIM},
    lights::Lamp,
    range::{BOARDS, PELLETS, ROUNDS},
    turn_to,
    wants::{Camera, Grip, Picture},
    yaw_of,
};

/// A little more than a cabinet's picture needs.
const PAINT: f32 = 1.0 / 30.0;
/// Further than this from where it began, a game on the spot ends; one that leads about, much later.
const ON_THE_SPOT: f32 = 5.0;
const ABOUT: f32 = 70.0;
/// Whoever cannot get to their place by then is helped, but once.
const PATIENCE: f32 = 4.0;
const HELPED: f32 = 1000.0;
/// A boat that goes faster than this is no place to fish from.
const DRIFTS: f32 = 3.0;
/// How high the hips of somebody standing are, less the thighs under the hands of somebody sitting.
const STANDING: f32 = 0.87;
/// Seconds a ball takes from the chest to over the head.
const LIFT: f32 = 0.12;
/// Radians a second that A and D turn the aim.
const FINE: f32 = 0.55;
const LEAVE: &str = "{interact}: leave";
const AGAIN: &str = "{fire}: once more   {interact}: leave";

/// All that a game may look at in a frame.
pub(super) struct Now<'a> {
    pub keys: Keys,
    /// Sideways and up with the keys, the mouse or a stick, as parts of full speed.
    pub stick: Vec2,
    me: Entity,
    pub body: &'a Body,
    pub view: &'a View,
    pub clock: &'a Clock,
    town: &'a Town,
    /// In a boat, see [`Hips`].
    hips: f32,
    /// The aim key, this very frame.
    aim_now: bool,
    pub dt: f32,
}
impl Now<'_> {
    /// How much higher than standing somebody aboard holds things.
    pub fn lift(&self) -> f32 {
        self.hips - STANDING
    }
}

/// Where somebody stands who putts from `ball` along `aim`: the ball before their feet, the hole to their left.
fn beside(ball: Vec2, aim: f32) -> (Vec2, f32) {
    let face = aim - FRAC_PI_2;
    (ball - ahead(face) * 0.6, face)
}
pub(super) const TEE_VIEW: (f32, f32, f32) = (PI, -0.32, 1.4);
/// Straight to a hole's tee. Every hole runs north from there.
pub(super) fn to_tee(who: Entity, hole: usize, floor: f32) -> Teleport {
    Teleport { who, at: over(beside(HOLES[hole].tee, PI).0, floor + build::FELT), yaw: PI }
}

/// A thing one metre long along +z, laid from one place to another.
pub(super) fn stretch(from: Vec3, to: Vec3) -> Transform {
    let way = to - from;
    let long = way.length().max(0.01);
    let turned = Quat::from_rotation_y(way.x.atan2(way.z)) * Quat::from_rotation_x(-(way.y / long).clamp(-1.0, 1.0).asin());
    Transform { translation: from, rotation: turned, scale: Vec3::new(1.0, 1.0, long) }
}
/// From somebody's own frame, which is to the left, up and ahead of their feet, to the city.
pub(super) fn before(feet: Vec3, yaw: f32, p: Vec3) -> Vec3 {
    feet + Quat::from_rotation_y(yaw) * p
}
/// Both fists on something long that lies from one place to another in the player's own frame, so far from its start.
pub(super) fn grip(yaw: f32, from: Vec3, to: Vec3, fists: [f32; 2], bent: bool) -> Grip {
    let way = (to - from).normalize_or(Vec3::Y);
    Grip { at: fists.map(|far| from + way * far), yaw, fists: true, bent }
}
pub(super) fn at(place: Vec3) -> Transform {
    Transform::from_translation(place)
}
/// The fishing line in pieces, each a little less than a dot of the picture at its own distance from the eye. In one piece it would be
/// a beam right before the camera, or nothing far out.
pub(super) fn thread(l: &mut Leisure, from: Vec3, to: Vec3, eye: Vec3) {
    let pieces = (from.distance(to) / 2.0).ceil().clamp(1.0, 14.0);
    let joint = |i: f32| from.lerp(to, i / pieces);
    for i in 0..pieces as usize {
        let (a, b) = (joint(i as f32), joint(i as f32 + 1.0));
        let way = b - a;
        let near = a + way * ((eye - a).dot(way) / way.length_squared().max(1e-6)).clamp(0.0, 1.0);
        let thick = (near.distance(eye) * 0.003).clamp(0.001, 0.12);
        let piece = stretch(a, b);
        l.show(Prop::Line, piece.with_scale(Vec3::new(thick, thick, piece.scale.z)));
    }
}

/// A fish by its nose on the hook, its side to the eye. It struggles less and less.
fn hung(catch: &fish::Catch, hook: Vec3, eye: Vec3, time: f32) -> Transform {
    let flat_one = matches!(catch.species().name, "Flounder" | "Turbot" | "Halibut");
    let up = if flat_one { Mat3::from_cols(Vec3::NEG_X, Vec3::Z, Vec3::Y) } else { Mat3::from_cols(Vec3::Z, Vec3::X, Vec3::Y) };
    let round = yaw_of(flat(eye - hook)) + 0.35 * (time * 1.3).sin();
    let swing = Quat::from_rotation_y(round) * Quat::from_rotation_z(0.12 * (time * 9.0).sin());
    let long = catch.length();
    let middle = hook - swing * Vec3::Y * long * 0.5;
    Transform { translation: middle, rotation: swing * Quat::from_mat3(&up), scale: Vec3::splat(long) }
}

pub(super) fn play(
    mut l: ResMut<Leisure>,
    (clock, town, view, wallet, wanted, hips): (Res<Clock>, Res<Town>, Res<View>, Res<Wallet>, Res<Wanted>, Res<Hips>),
    (mut pressed, mut playing, mut matched, mut partner, courts): (
        ResMut<Pressed>,
        ResMut<Playing>,
        ResMut<Match>,
        ResMut<Partner>,
        Res<Courts>,
    ),
    player: Query<Hero, With<Player>>,
    (boats, people): (Boats, Query<&Body, (With<Person>, Without<Player>)>),
    mut hurts: MessageReader<Hurt>,
    mut out: Out,
) {
    let l = &mut *l;
    l.scene.clear();
    if matched.0.is_some() {
        matched.0 = None;
    }
    if partner.0.is_some() {
        partner.0 = None;
    }
    l.rival = None;
    let mut beside = None;
    let Ok((me, body, act, seated, dead)) = player.single() else {
        l.session = None;
        hurts.clear();
        return;
    };
    rest(l, body, &clock);
    let hurt = hurts.read().any(|h| h.who == me && h.amount > 0.0);
    let Some(mut s) = l.session.take() else {
        if playing.on {
            *playing = Playing::default();
        }
        return;
    };
    let reach = if matches!(s.game, Game::Golf(_) | Game::Hoops(_) | Game::Tennis(_) | Game::Pool(_) | Game::Darts(_)) {
        ABOUT
    } else {
        ON_THE_SPOT
    };
    // The other player may be frightened away.
    let rival = match &s.game {
        Game::Tennis(set) => set.rival(&courts),
        Game::Pool(_) | Game::Darts(_) => l.posts[places::RIVAL].who(),
        Game::Table(_) => l.posts[places::HOST].who(),
        _ => None,
    };
    let rival = rival.and_then(|e| Some((e, people.get(e).ok()?)));
    let alone = matches!(s.game, Game::Tennis(_) | Game::Pool(_) | Game::Darts(_) | Game::Table(_)) && rival.is_none();
    if alone {
        let stake = match &s.game {
            Game::Table(t) if t.which == 2 => FEE,
            Game::Pool(_) => STAKE,
            Game::Darts(_) => FEE,
            _ => 0,
        };
        if s.result.is_none() {
            out.pay(stake, "Your stake");
        }
        out.note("Nobody is left to play with");
    }
    let gone = alone
        || match s.boat {
            Some(boat) => {
                let drifts = boats.get(boat).is_ok_and(|(b, ..)| flat(b.velocity).length() > DRIFTS);
                drifts || seated.is_none_or(|s| s.car != boat)
            }
            None => seated.is_some() || body.at.distance(s.start) > reach,
        };
    let left = pressed.now(Action::Interact) || pressed.now(Action::EnterCar);
    if left || gone || hurt || dead || caught(act) || wanted.stars > 0 {
        pressed.focus = Focus::Game;
        pressed.just.clear();
        *playing = Playing::default();
        if left {
            out.tell("menu-back", 0.5, 1.0);
        }
        return;
    }

    let dt = clock.dt;
    s.time += dt;
    s.since += dt;
    s.word.left -= dt;
    s.tick -= dt;
    const MAIN: [Action; 3] = [Action::Fire, Action::Jump, Action::Handbrake];
    let keys = Keys {
        main: MAIN.iter().any(|a| pressed.is(*a)),
        main_now: MAIN.iter().any(|a| pressed.now(*a)),
        steady: pressed.is(Action::Aim),
        other_now: pressed.now(Action::Reload),
        step: pressed.step,
        aim: yaw_of(flat(view.forward)),
    };
    let stick = pressed.step + pressed.look * Vec2::new(0.4, -0.4) / dt.max(0.001);
    let mut now =
        Now { keys, stick, me, body, view: &view, clock: &clock, town: &town, hips: hips.0, aim_now: pressed.now(Action::Aim), dt };

    let mut show = Playing { on: true, hint: LEAVE.into(), ..default() };
    if let Some((to, up, left)) = &mut s.face {
        *left -= dt;
        let off = Vec2::new(turn_to(keys.aim, *to), *up - view.forward.y.clamp(-1.0, 1.0).asin());
        show.turn = off * (6.0 * dt).min(1.0);
        if *left <= 0.0 || off.length() < 0.02 {
            s.face = None;
        }
    } else if !matches!(s.game, Game::Arcade(..) | Game::Tennis(_) | Game::Table(_)) {
        show.turn.x = -keys.step.x * FINE * dt;
    }
    if let Some((spot, _)) = s.spot {
        s.waited = if spot.distance(flat(body.at)) < 0.3 { 0.0 } else { s.waited + dt };
    }

    // Not by the very press that ended the last one.
    if s.result.is_some() && keys.main_now && s.time - s.ended > 0.8 {
        again(l, &mut s, &now, wallet.funds(), &mut out);
        now.keys.main_now = false;
    }
    let was_over = s.result.is_some();
    let mut on = true;
    match s.game {
        Game::Fish(_) => fishing(l, &mut s, &now, &mut show, &mut out),
        Game::Pot(_) => on = sea::work(l, &mut s, &now, &mut show, &mut out),
        Game::Hoops(_) => hoops(l, &mut s, &now, &mut show, &mut out),
        Game::Golf(_) => golf(l, &mut s, &now, &mut show, &mut out),
        Game::Range(_) => range(l, &mut s, &now, &mut show, &mut out),
        Game::Lights(_) => follow(l, &mut s, &now, &mut show, &mut out),
        Game::Arcade(..) => arcade(l, &mut s, &now, &mut show, &mut out),
        Game::Tennis(_) => {
            matched.0 = rival.and_then(|r| tennis::play(l, &mut s, &now, r.1, &mut show, &mut out));
        }
        Game::Pool(_) | Game::Darts(_) | Game::Table(_) => {
            let (keeper, play) = match s.game {
                Game::Pool(_) => (places::RIVAL, pool::play as fn(&mut _, &mut _, &_, &_, &mut _, &mut _) -> _),
                Game::Darts(_) => (places::RIVAL, darts::play as _),
                _ => (places::HOST, tables::play as _),
            };
            if let Some((who, body)) = rival
                && let Some((goal, hands)) = play(l, &mut s, &now, body, &mut show, &mut out)
            {
                l.rival = Some((keeper, goal));
                beside = Some((who, hands));
            }
        }
    }
    if !on {
        pressed.focus = Focus::Game;
        pressed.just.clear();
        *playing = Playing::default();
        return;
    }
    if !was_over {
        s.ended = s.time;
    }
    if let Some(result) = &s.result {
        show.text.clone_from(result);
        show.hint = AGAIN.into();
        show.bar = None;
    }
    *playing = show;
    if beside.is_some() {
        partner.0 = beside;
    }
    l.session = Some(s);
}

/// What moves or shines when nobody plays.
fn rest(l: &mut Leisure, body: &Body, clock: &Clock) {
    let p = flat(body.at);
    let running = |l: &Leisure, f: fn(&Game) -> bool| l.session.as_ref().is_some_and(|s| f(&s.game));
    if p.distance(places::ARCADE) < SEEN {
        if let Some(door) = &HOLES[4].door {
            // Before the mill's south wall; the lowest sail ends just over the felt.
            let hub = over(door.centre + Vec2::Y * 0.2, l.floors.golf + build::FELT + 2.05);
            l.show(Prop::Sails, at(hub).with_rotation(Quat::from_rotation_z(golf::sails(clock.seconds))));
        }
        for (i, c) in CABINETS.into_iter().enumerate() {
            l.show(Prop::Screen(i as u8), at(over(c + Vec2::Y * 0.085, l.floors.arcade + 1.36)));
        }
        if !running(l, |g| matches!(g, Game::Hoops(_))) {
            l.show(Prop::Basketball, at(over(hoops::SPOTS[0] + Vec2::new(0.5, -0.3), l.floors.court + hoops::BALL)));
        }
    }
    if p.distance(places::POOL) < 45.0 && !running(l, |g| matches!(g, Game::Pool(_))) {
        l.racked();
    }
    if p.distance(places::TABLES_AT) < 30.0 {
        let busy = l.session.as_ref().and_then(|s| if let Game::Table(t) = &s.game { Some(t.which) } else { None });
        tables::idle(l, busy);
    }
    if p.distance(places::POOL) < 45.0 {
        let hangs = at(places::BOARD + Vec3::Y * l.floors.pool);
        l.show(Prop::DartBoard, hangs.with_rotation(Quat::from_rotation_y(FRAC_PI_2)));
    }
    if p.distance(Vec2::new(STAND.x, STAND.z)) < SEEN && !running(l, |g| matches!(g, Game::Range(_) | Game::Lights(_))) {
        boards(l, &range::resting(), [Lamp::Off; BOARDS]);
    }
}

fn boards(l: &mut Leisure, all: &[range::Board], lamps: [Lamp; BOARDS]) {
    let floor = Vec3::Y * l.floors.range;
    // The lamps hang still over the places where the boards rest.
    for (b, lamp) in range::resting().iter().zip(lamps) {
        l.show(Prop::Lamp(lamp), at(b.at + floor + Vec3::Y * 0.6));
    }
    for b in all {
        // It falls back, away from the shooter.
        let foot = b.at + floor - Vec3::Y * 0.31;
        l.show(Prop::Target, at(foot).with_rotation(Quat::from_rotation_x((b.up - 1.0) * 1.45)));
        if let Some((x, y)) = b.hole.filter(|_| b.up > 0.95) {
            l.show(Prop::Hole, at(b.at + floor + Vec3::new(x, y, 0.03)));
        }
    }
}

/// The same game once more, for the same money.
fn again(l: &mut Leisure, s: &mut Session, now: &Now, cash: i64, out: &mut Out) {
    let level = l.level();
    if let Game::Tennis(set) = &mut s.game {
        set.again(level);
        (s.result, s.word.left) = (None, 0.0);
        return;
    }
    let fun = match &s.game {
        Game::Hoops(_) => Fun::Hoops,
        Game::Golf(_) => Fun::Golf,
        Game::Range(_) => Fun::Range,
        Game::Lights(_) => Fun::Lights,
        Game::Arcade(i, _) => Fun::Arcade(*i),
        Game::Pool(_) => Fun::Pool,
        Game::Darts(_) => Fun::Darts,
        Game::Table(t) => Fun::Table(t.which),
        Game::Fish(_) | Game::Pot(_) | Game::Tennis(_) => return,
    };
    let price = l.price(fun);
    if cash < price {
        s.result = Some(format!("Another go is ${price}, and you do not have it."));
        out.tell("menu-denied", 0.6, 1.0);
        return;
    }
    out.pay(-price, why(fun));
    s.game = l.fresh(fun);
    (s.result, s.best, s.waited, s.since) = (None, None, 0.0, 9.0);
    s.word.left = 0.0;
    if fun == Fun::Pool {
        s.face = Some(pool::VIEW);
    }
    if fun == Fun::Darts {
        s.face = Some(l.first_look());
    }
    if fun == Fun::Golf {
        s.face = Some(TEE_VIEW);
        out.teleport.write(to_tee(now.me, 0, l.floors.golf));
    }
}

/// Writes a finished game into the book, pays its prize once a day, and says so.
fn finish(l: &mut Leisure, game: &str, result: u32, fewer: bool, prize: Option<i64>, day: u32, out: &mut Out) -> String {
    let had = l.book.best(game);
    let mut text = match (l.book.note(game, result, fewer), had) {
        (_, None) => String::new(),
        (true, _) => " Your best so far!".to_owned(),
        (false, Some(best)) => format!(" Your best is {best}."),
    };
    match prize {
        Some(money) if l.book.pays(game, day) => {
            out.pay(money, "A prize");
            out.tell("won", 0.6, 1.0);
            text += &format!(" You win ${money}.");
        }
        Some(_) => {
            out.tell("won", 0.5, 1.0);
            text += " Today's prize is yours already.";
        }
        None => out.tell("menu-yes", 0.6, 1.0),
    }
    text
}

fn splash(place: Vec3, size: f32, out: &mut Out) {
    out.effect.write(Effect { kind: Fx::Splash, at: place, way: Vec3::Y, size });
}

// ---- fishing ------------------------------------------------------------------------------------------------------------

fn fishing(l: &mut Leisure, s: &mut Session, now: &Now, show: &mut Playing, out: &mut Out) {
    let Game::Fish(game) = &mut s.game else { return };
    let aboard = s.boat.is_some();
    let fire = if aboard { "{car-fire}" } else { "{fire}" };
    let place = now.body.at;
    let water = |p: Vec2| places::water(&now.town.solids, p);
    if matches!(game.stage, Stage::Ready) {
        if now.keys.other_now && l.book.worms + l.book.squid > 0 {
            l.book.change_bait();
            out.tell("menu-move", 0.5, 1.0);
        }
        game.bait = l.book.bait;
        if now.aim_now && l.book.pots > 0 && game.spot.waters != Waters::Lake {
            let (spot, bay) = (game.spot, game.spot.waters == Waters::Bay);
            match l.sink(place, now.keys.aim, now.town, now.clock, bay, Some(spot)) {
                Some(work) => {
                    s.game = Game::Pot(work);
                    // It begins with the next frame; the rod is laid down.
                    return;
                }
                None => {
                    s.word.say("A pot needs open water, away from the others.");
                    out.tell("menu-denied", 0.6, 1.0);
                }
            }
        }
    }
    let news = game.step(&now.keys, place, now.clock.hour, water, now.dt, &mut l.chance);

    // With the line out they face the float, wherever the player looks.
    let toward = if game.is_out() { yaw_of(flat(game.float - place)) } else { now.keys.aim };
    if let Some(spot) = &mut s.spot {
        spot.1 = toward;
    }

    let up = match &game.stage {
        // Swung back over the shoulder while the throw is charged.
        Stage::Ready => 0.9 + 1.1 * game.charge.power(),
        Stage::Flying(_) => 0.4,
        Stage::Waiting(..) => 0.55,
        Stage::Bite(_) => 0.5,
        Stage::Fight(f) => 0.7 + 0.35 * f.tension.min(1.0),
        Stage::Landed(..) | Stage::Lost(..) => 0.9,
    };
    // At the right hip, and up beside the head for the throw. Aboard it goes by the seat, and they turn on that.
    let back = if matches!(game.stage, Stage::Ready) { game.charge.power() } else { 0.0 };
    let mut from = Vec3::new(-0.09, 1.10, 0.31).lerp(Vec3::new(-0.17, 1.30, 0.31), back);
    let mut yaw = now.body.yaw;
    if aboard {
        from.y += now.lift();
        let faces = s.faces.get_or_insert(yaw);
        *faces += turn_to(*faces, toward) * (14.0 * now.dt).min(1.0);
        yaw = *faces;
    }
    // Aboard the camera is straight behind them: the rod points past the float on the right, or it would hide it.
    // What they caught hangs beside them, where one can look at it.
    let past = match game.stage {
        Stage::Landed(..) => 0.55,
        _ if aboard && game.is_out() => 0.28,
        _ => 0.0,
    };
    let to = from + Quat::from_rotation_y(-past) * Vec3::new(0.0, up.sin(), up.cos()) * 2.4;
    show.hands = Some(grip(yaw, from, to, [-0.08, 0.14], false));
    let (hand, tip) = (before(place, yaw, from), before(place, yaw, to));
    let float = match game.stage {
        // As far down as the biggest leave room for.
        Stage::Landed(catch, _) => tip - Vec3::Y * (tip.y - place.y - 0.2 - catch.length()).clamp(0.3, 1.2),
        _ => game.float_at(tip),
    };
    l.show(Prop::Rod, stretch(hand, tip));
    thread(l, tip, float, now.view.eye);
    if let Stage::Landed(catch, _) = game.stage {
        l.show(Prop::Fish(catch.kind as u8), hung(&catch, float, now.view.eye, s.time));
    } else if !matches!(game.stage, Stage::Fight(_)) {
        l.show(Prop::Float, at(float).with_scale(Vec3::splat(fish::grown(tip.distance(float)))));
    }

    match news {
        Some(fish::News::Thrown) => out.play("cast", hand, 1.0, 1.0),
        Some(fish::News::Splash(p)) => {
            splash(p, 0.3, out);
            out.play("plop", p, 1.0, 1.0);
        }
        Some(fish::News::Twitch(p)) => out.play("plop", p, 0.4, 1.25),
        Some(fish::News::Bite(p)) => {
            l.book.eaten();
            splash(p, 0.5, out);
            out.play("plop", p, 1.0, 0.85);
        }
        Some(fish::News::Hooked) => out.play("stroke", place, 0.6, 1.1),
        Some(fish::News::Runs) => splash(float, 0.6, out),
        Some(fish::News::Landed(catch)) => {
            let record = sea::noted(&mut l.book, &catch, out);
            s.kept = l.book.keep(catch);
            splash(float, 0.7, out);
            out.tell(if record { "won" } else { "menu-yes" }, 0.5, 1.0);
        }
        Some(fish::News::LetGo(_)) => {
            if s.kept {
                l.book.basket.pop();
            }
            s.kept = false;
            splash(over(flat(tip), game.float.y), 0.4, out);
            out.play("splash", place, 0.4, 1.3);
            s.word.say("Off it swims.");
        }
        Some(fish::News::Lost(_)) => out.tell("menu-denied", 0.5, 0.9),
        None => {}
    }

    show.title = format!("Fishing · box {} of {BOX}", l.book.basket.len());
    show.text = match &game.stage {
        Stage::Ready if s.word.left > 0.0 => s.word.text.clone(),
        Stage::Ready => {
            let mut text = format!("Hold {fire}, let go to throw.");
            if l.book.worms + l.book.squid > 0 {
                let left = l.book.left(l.book.bait).map_or(String::new(), |n| format!(", {n} left"));
                text += &format!(" {{reload}}: bait ({}{left})", l.book.bait.name());
            }
            if l.book.pots > 0 && game.spot.waters != Waters::Lake {
                text += &format!(" {{aim}}: set a pot ({} left)", l.book.pots);
            }
            if text.ends_with("throw.") {
                text += " Far out swim the big ones.";
            }
            text
        }
        Stage::Flying(_) => String::from("Out it goes."),
        Stage::Waiting(..) => format!("When the float goes under, press {fire} at once."),
        Stage::Bite(_) => format!("NOW! {fire}"),
        Stage::Fight(f) if f.runs => format!("It runs! Let go of {fire}. {:.0} m", f.far),
        Stage::Fight(f) => format!("Hold {fire} to reel it in. {:.0} m", f.far),
        Stage::Landed(c, _) if s.kept => {
            format!("{}, {:.1} kg, worth ${}. {{reload}}: let it go", c.species().name, c.kg, c.worth())
        }
        Stage::Landed(c, _) => format!("{}, {:.1} kg. The box is full, so it goes back.", c.species().name, c.kg),
        Stage::Lost(why, _) => (*why).into(),
    };
    show.bar = match &game.stage {
        Stage::Ready if game.charge.on() => Some(("THROW", game.charge.power(), true)),
        Stage::Fight(f) => {
            if s.tick <= 0.0 && (now.keys.main || f.runs) {
                s.tick = if f.runs { 0.09 } else { 0.17 };
                out.play("reel", place, 0.6, 1.0 + 0.6 * f.tension);
            }
            Some(("LINE", f.tension.min(1.0), (SLACK..HIGH).contains(&f.tension)))
        }
        _ => None,
    };
}

// ---- basketball ---------------------------------------------------------------------------------------------------------

fn hoops(l: &mut Leisure, s: &mut Session, now: &Now, show: &mut Playing, out: &mut Out) {
    let Game::Hoops(game) = &mut s.game else { return };
    let floor = Vec3::Y * l.floors.court;
    let spot = game.spot();
    let straight = yaw_of(flat(RIM) - spot);
    let ready = s.waited == 0.0 && spot.distance(flat(now.body.at)) < 0.3;
    if s.waited > PATIENCE {
        s.waited = 0.0;
        out.teleport.write(Teleport { who: now.me, at: over(spot, l.floors.court), yaw: straight });
    }
    let mut news = Vec::new();
    game.step(&now.keys, ready, now.dt, &mut news);
    let mut word = None;
    for n in news {
        match n {
            hoops::News::Thrown => {
                s.since = 0.0;
                out.play("whoosh", now.body.at, 0.35, 0.9);
            }
            hoops::News::Knock(p) => out.play("rim", p + floor, 0.8, 1.0),
            hoops::News::Floor(p) => out.play("ball", p + floor, 0.9, 1.0),
            hoops::News::Basket(points, clean) => {
                out.play("net", RIM + floor, 1.0, if clean { 1.1 } else { 1.0 });
                word = Some(match (points, clean) {
                    (3, true) => "Three, and nothing but net!",
                    (3, false) => "Three points!",
                    (_, true) => "Nothing but net!",
                    _ => "It is in!",
                });
            }
            hoops::News::Missed => word = Some("Missed."),
            hoops::News::Spot(p) => s.face = Some((yaw_of(flat(RIM) - p), 0.0, 1.4)),
            hoops::News::Over(points) => {
                let prize = (points >= hoops::GOOD).then_some(10);
                let more = finish(l, "hoops", points, false, prize, now.clock.day, out);
                s.result = Some(format!("{points} points.{more}"));
            }
        }
    }
    let spot = game.spot();
    s.spot = Some((spot, if game.shot.is_some() { straight } else { now.keys.aim }));
    // Between both hands before the chest; then they go up with it, and stay there for a moment.
    let low = 1.32 - 0.25 * game.charge.power();
    let held = before(now.body.at, now.body.yaw, Vec3::new(0.0, low, 0.36));
    let lift = if game.shot.is_some() { (s.since / LIFT).min(1.0) } else { 0.0 };
    let ball = game.shot.as_ref().map_or(held, |shot| held.lerp(shot.at + floor, lift));
    if game.shot.is_none() || s.since < 0.45 {
        let palm = |side: f32| Vec3::new(0.125 * side, low, 0.34).lerp(Vec3::new(0.12 * side, 1.88, 0.28), lift);
        show.hands = Some(Grip { at: [palm(1.0), palm(-1.0)], yaw: now.body.yaw, fists: false, bent: false });
    }
    show.title = format!("Ball {} of {BALLS} · {} points", (game.thrown + 1).min(BALLS), game.points);
    show.text = if game.worth() == 3 {
        "Worth three. Hold {fire}, let go on green.".into()
    } else {
        "Face the hoop. Hold {fire}, let go on green.".into()
    };
    if game.charge.on() {
        show.bar = Some(("POWER", game.charge.power(), game.is_right()));
    }
    show.cross = true;
    show.camera = Some(Camera { anchor: now.body.at + Vec3::Y * 2.2, back: 3.4, fov: 60.0 });
    if let Some(word) = word {
        s.word.say(word);
    }
    if s.word.left > 0.0 {
        show.text.clone_from(&s.word.text);
    }
    l.show(Prop::Basketball, at(ball));
}

// ---- mini golf ----------------------------------------------------------------------------------------------------------

fn golf(l: &mut Leisure, s: &mut Session, now: &Now, show: &mut Playing, out: &mut Out) {
    let Game::Golf(game) = &mut s.game else { return };
    let felt = l.floors.golf + build::FELT;
    let high = |p: Vec2| over(p, felt + golf::BALL);
    let still = !game.rolls() && game.done.is_none();
    let (stand, face) = beside(game.ball, now.keys.aim);
    // The mill may be in the way: after a while one is put there, or if there is no room, putts from where one is.
    if still && (PATIENCE..HELPED).contains(&s.waited) {
        s.waited = HELPED;
        let room = now.town.solids.slide(stand, 0.34, felt + 0.35, felt + 1.76).0;
        if room.distance(stand) < 0.05 {
            out.teleport.write(Teleport { who: now.me, at: over(stand, felt), yaw: face });
        }
    }
    let ready = still && (stand.distance(flat(now.body.at)) < 0.35 || s.waited > PATIENCE);
    let mut news = Vec::new();
    game.step(&now.keys, ready, now.clock.seconds, now.dt, &mut news);
    let mut word = None;
    for n in news {
        match n {
            golf::News::Struck(power) => {
                (s.since, s.waited) = (0.0, 0.0);
                out.play("putt", now.body.at, 0.5 + 0.5 * power, 1.0);
            }
            golf::News::Knock(p, speed) => out.play("step_wood", high(p), (speed * 0.2).clamp(0.1, 0.7), 1.4),
            golf::News::Splash(p) => {
                splash(high(p), 0.4, out);
                out.play("splash", high(p), 0.5, 1.3);
                word = Some("Into the water: one stroke more.".to_owned());
            }
            golf::News::Sunk(strokes, par) => {
                out.tell("cup", 0.8, 1.0);
                word = Some(match (strokes, strokes as i32 - par as i32) {
                    (1, _) => "A hole in one!".into(),
                    (n, ..0) => format!("In after {n}, under par!"),
                    (n, 0) => format!("In after {n}, par."),
                    (n, over) => format!("In after {n}, {over} over par."),
                });
            }
            golf::News::PickedUp => {
                out.tell("menu-denied", 0.5, 1.0);
                word = Some("Enough. On to the next one.".into());
            }
            golf::News::Next(hole) => {
                (s.waited, s.word.left) = (0.0, 0.0);
                s.face = Some(TEE_VIEW);
                out.teleport.write(to_tee(now.me, hole, l.floors.golf));
            }
            golf::News::Over(total) => {
                let par = golf::par();
                let prize = (total <= par).then_some(15);
                let more = finish(l, "golf", total, true, prize, now.clock.day, out);
                s.result = Some(format!("{total} strokes, par is {par}.{more}"));
            }
        }
    }
    let hole = &HOLES[game.hole];
    let still = !game.rolls() && game.done.is_none() && !game.over;
    let aim = now.keys.aim;
    if still {
        s.spot = Some(beside(game.ball, aim));
    } else if let Some(spot) = &mut s.spot {
        // Whoever has putted stays where they are and looks after the ball.
        *spot = (flat(now.body.at), face);
    }
    let ball = high(game.ball);
    if game.done.is_none() {
        l.show(Prop::GolfBall, at(ball));
    }
    let way = over(ahead(aim), 0.0);
    let power = game.charge.power();
    if still && ready {
        l.show(Prop::Guide, stretch(ball - Vec3::Y * 0.03, ball - Vec3::Y * 0.03 + way * (1.0 + 2.0 * power)));
    }
    if !game.over {
        let (yaw, feet) = (now.body.yaw, now.body.at);
        let putts = still && ready || s.since < 1.0;
        let (from, to) = if putts {
            // Back with the power, and through the ball after the stroke; the hole is to the left.
            let swing = if s.since < 0.35 { 0.5 } else { -0.1 - 0.8 * power };
            (Vec3::new(swing * 0.1, 0.93, 0.33), Vec3::new(swing, felt + 0.04 - feet.y + swing * swing * 0.6, 0.6))
        } else {
            // Carried on the way.
            (Vec3::new(-0.05, 1.05, 0.30), Vec3::new(0.2, 0.42, 0.85))
        };
        show.hands = Some(grip(yaw, from, to, [0.05, 0.13], putts));
        l.show(Prop::Club, stretch(before(feet, yaw, from), before(feet, yaw, to)));
    }

    let against = game.against_par();
    let sum = if game.card.is_empty() { String::new() } else { format!(" · {against:+}") };
    show.title = format!("{} {} · par {}{sum}", game.hole + 1, hole.name, hole.par);
    if let Some(word) = word {
        s.word.say(word);
    }
    show.text = if s.word.left > 0.0 {
        s.word.text.clone()
    } else if game.strokes == 0 {
        hole.word.into()
    } else {
        format!("Stroke {}.", game.strokes + u8::from(still))
    };
    if game.charge.on() {
        show.bar = Some(("POWER", power, true));
    }
    show.hint = "Hold {fire}: putt   {interact}: leave".into();
    show.camera = Some(Camera { anchor: ball + Vec3::Y * 0.9, back: 3.6, fov: 58.0 });
}

// ---- the range ----------------------------------------------------------------------------------------------------------

/// How the muzzle wanders, in radians.
fn wander(time: f32) -> Vec2 {
    Vec2::new((time * 1.3).sin() + 0.5 * (time * 2.9 + 1.0).sin(), (time * 1.7 + 2.0).sin()) * 0.0075
}

fn range(l: &mut Leisure, s: &mut Session, now: &Now, show: &mut Playing, out: &mut Out) {
    let Game::Range(game) = &mut s.game else { return };
    let floor = Vec3::Y * l.floors.range;
    let mut news = Vec::new();
    game.step(now.keys.main_now, now.view.eye - floor, now.view.forward, now.dt, &mut l.chance, &mut news);
    let mut word = None;
    for n in news {
        match n {
            range::News::Shot => shot(&mut s.since, now, show, out),
            range::News::Hit(p, points) => {
                out.play("plate", p + floor, 1.0, 0.9 + points as f32 * 0.02);
                word = Some(if points == 10 { "Ten! Right in the middle.".to_owned() } else { format!("{points}.") });
            }
            range::News::Dust(p) => {
                out.effect.write(Effect { kind: Fx::Dust, at: p + floor, way: Vec3::Z, size: 0.4 });
                word = Some("Beside it.".into());
            }
            range::News::Round(round, points) => word = Some(format!("Round {}: {points} points.", round + 1)),
            range::News::Begins(_) => out.tell("whistle", 0.35, 1.1),
            range::News::Over(total) => {
                let more = finish(l, "range", total, false, range::prize(total), now.clock.day, out);
                s.result = Some(format!("{total} points.{more}"));
            }
        }
    }
    let (name, tells, seconds) = ROUNDS[game.round];
    show.title = format!("Round {} of 3 · {name}", game.round + 1);
    show.text = if game.pause > 0.0 {
        format!("{tells} Get ready.")
    } else {
        format!("{} of {PELLETS} pellets · {} points. {{aim}}: steady", game.pellets, game.total())
    };
    if let Some(word) = word {
        s.word.say(word);
    }
    if s.word.left > 0.6 {
        show.text.clone_from(&s.word.text);
    }
    if game.pause <= 0.0 && !game.over {
        show.bar = Some(("TIME", game.left / seconds, game.left > 6.0));
    }
    let all = game.boards;
    sights(s, now, show);
    boards(l, &all, [Lamp::Off; BOARDS]);
}

fn shot(since: &mut f32, now: &Now, show: &mut Playing, out: &mut Out) {
    *since = 0.0;
    show.turn.y += 0.008;
    out.play("air_rifle", now.body.at + Vec3::Y * 1.4, 1.0, 1.0);
}

/// Over the sights of the air gun, which wanders.
fn sights(s: &mut Session, now: &Now, show: &mut Playing) {
    show.cross = true;
    show.tool = "rifle";
    let sway = wander(s.time) * if now.keys.steady { 0.3 } else { 1.0 };
    show.turn += sway - s.sway;
    s.sway = sway;
    let yaw = now.keys.aim;
    let right = Vec3::new(-yaw.cos(), 0.0, yaw.sin());
    show.camera =
        Some(Camera { anchor: now.body.at + Vec3::Y * 1.62 + right * 0.42, back: 0.9, fov: if now.keys.steady { 26.0 } else { 48.0 } });
    let pitch = now.view.forward.y.clamp(-1.0, 1.0).asin();
    s.pose = if s.since < 0.12 { Act::Fire(pitch) } else { Act::Aim(pitch) };
    if let Some(spot) = &mut s.spot {
        spot.1 = yaw;
    }
}

/// The boards in the order of their lamps.
fn follow(l: &mut Leisure, s: &mut Session, now: &Now, show: &mut Playing, out: &mut Out) {
    let Game::Lights(game) = &mut s.game else { return };
    let floor = Vec3::Y * l.floors.range;
    let mut news = Vec::new();
    game.step(now.keys.main_now, now.view.eye - floor, now.view.forward, now.dt, &mut l.chance, &mut news);
    for n in news {
        match n {
            lights::News::Lit(_) => out.tell("arcade_good", 0.4, 0.9),
            lights::News::Go => out.tell("whistle", 0.35, 1.1),
            lights::News::Shot => shot(&mut s.since, now, show, out),
            lights::News::Hit(p) => out.play("plate", p + floor, 1.0, 1.1),
            lights::News::Wrong(p) => {
                out.play("plate", p + floor, 1.0, 0.8);
                out.tell("arcade_bad", 0.6, 1.0);
            }
            lights::News::Dust(p) => {
                out.effect.write(Effect { kind: Fx::Dust, at: p + floor, way: Vec3::Z, size: 0.4 });
            }
            lights::News::Round(_) => out.tell("arcade_level", 0.6, 1.0),
            lights::News::Over(total) => {
                let more = finish(l, "lights", total, false, lights::prize(total), now.clock.day, out);
                s.result = Some(match total {
                    lights::ALL => format!("Every board in its order!{more}"),
                    _ => format!("{total} of {} boards.{more}", lights::ALL),
                });
            }
        }
    }
    show.title = format!("Follow the lights · round {} of {}", game.round + 1, lights::ROUNDS.len());
    show.text = match game.left() {
        None => "Remember which lamps light, and in which order.".into(),
        Some(_) => format!("Hit the boards in the same order: {} of {}. {{aim}}: steady", game.hit, game.order.len()),
    };
    show.bar = game.left().map(|left| ("TIME", left, left > 0.25));
    let (all, lamps) = (game.boards, game.lamps());
    sights(s, now, show);
    boards(l, &all, lamps);
}

// ---- the cabinet --------------------------------------------------------------------------------------------------------

fn arcade(l: &mut Leisure, s: &mut Session, now: &Now, show: &mut Playing, out: &mut Out) {
    let Game::Arcade(which, game) = &mut s.game else { return };
    let title = &arcade::TITLES[*which];
    let best = *s.best.get_or_insert_with(|| l.book.best(title.key).unwrap_or(0));
    let mut news = Vec::new();
    game.step(now.stick.clamp(Vec2::NEG_ONE, Vec2::ONE), now.keys.main, now.dt, &mut news);
    if s.tick <= 0.0 || s.painted == 0 {
        s.tick = PAINT;
        s.painted += 1;
        let dots = std::sync::Arc::new(game.draw(best));
        l.picture = Some(Picture { width: arcade::WIDE as u32, height: arcade::HIGH as u32, count: s.painted, dots });
    }
    for n in news {
        match n {
            arcade::News::Good(_) => out.tell("arcade_good", 0.8, 1.0),
            arcade::News::Bad => out.tell("arcade_bad", 0.8, 1.0),
            arcade::News::Crash => out.tell("arcade_crash", 0.9, 1.0),
            arcade::News::Level(_) => out.tell("arcade_level", 0.9, 1.0),
            arcade::News::Over(score) => {
                // The last picture says that it is over.
                s.tick = 0.0;
                let prize = (score >= title.good).then_some(5);
                let more = finish(l, title.key, score, false, prize, now.clock.day, out);
                s.result = Some(format!("{score} points.{more}"));
            }
        }
    }
    show.picture.clone_from(&l.picture);
    show.title = title.name.into();
    show.text = title.help.into();
    // The mouse plays, and shall not leave the player looking elsewhere.
    s.face = Some((PI, -0.05, 1.0));
    if s.waited == 0.0 {
        let hands = [Vec3::new(0.18, 1.14, 0.46), Vec3::new(-0.16, 1.07, 0.46)];
        show.hands = Some(Grip { at: hands, yaw: now.body.yaw, fists: true, bent: false });
    }
}
