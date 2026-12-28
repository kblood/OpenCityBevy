//! Lends the player a side of a court: one of the two who play there makes room, the other plays on against the player.

use super::{
    games::{Now, at, before},
    *,
};
use crate::{
    tennis::{BEST, News, POINTS, RACKET, SWING, Side, Stage, Tennis, WIDE},
    turn_to,
    wants::{Camera, Court, Grip, Turn},
};
use glam::vec3;

/// Within the fence, from the middle of the court.
const FENCE: Vec2 = Vec2::new(8.7, 17.6);
/// So far the player may run to the side, back and towards the net.
const ASIDE: f32 = 6.2;
const BEHIND: f32 = 15.5;
const FRONT: f32 = 1.0;
/// The prize, once a day, and after how many wins the rivals are as good as they get.
const PRIZE: i64 = 15;
const MASTER: f32 = 8.0;

impl Court {
    /// To the left and ahead of whoever stands in the middle and looks along `yaw`.
    fn own(&self, p: Vec3) -> Vec2 {
        let d = flat(p - self.at);
        let on = ahead(self.yaw);
        Vec2::new(d.dot(Vec2::new(on.y, -on.x)), d.dot(on))
    }
    pub(super) fn holds(&self, p: Vec3) -> bool {
        let own = self.own(p);
        own.x.abs() < FENCE.x && own.y.abs() < FENCE.y && (p.y - self.at.y).abs() < 2.0
    }
}

impl Leisure {
    /// How good the next rival is.
    pub(super) fn level(&self) -> f32 {
        self.against(1, (self.book.best("tennis").unwrap_or(0) as f32 / MASTER).min(1.0)) * 0.8
    }
}

/// A match on a court.
pub(crate) struct Set {
    rules: Tennis,
    /// The court as seen from the player's side, and which side that is.
    court: Court,
    side: u8,
    /// Who came along with the player, if it is against them.
    mate: Option<Entity>,
}
impl Set {
    /// Against one of those who play there, or against somebody the player brings.
    pub(super) fn new(court: &Court, player: Vec3, level: f32, mate: Option<Entity>) -> Option<Set> {
        if mate.is_none() {
            court.players?;
        }
        let side = (court.own(player).y > 0.0) as u8;
        let court = Court { yaw: court.yaw + PI * side as f32, ..*court };
        Some(Set { rules: Tennis::new(level), court, side, mate })
    }
    pub(super) fn again(&mut self, level: f32) {
        self.rules = Tennis::new(level);
    }
    pub(super) fn view(&self) -> (f32, f32, f32) {
        (self.court.yaw, -0.27, 1.4)
    }
    /// The one who plays on, as long as both are there.
    pub(super) fn rival(&self, courts: &Courts) -> Option<Entity> {
        if self.mate.is_some() {
            return self.mate;
        }
        let court = courts.0.iter().find(|c| c.id == self.court.id)?;
        Some(court.players?[1 - self.side as usize])
    }
    fn city(&self, p: Vec2) -> Vec2 {
        let on = ahead(self.court.yaw);
        flat(self.court.at) + Vec2::new(on.y, -on.x) * p.x + on * p.y
    }
    fn place(&self, p: Vec3) -> Vec3 {
        over(self.city(Vec2::new(p.x, p.z)), self.court.at.y + p.y)
    }
}

/// How the player holds the racket.
#[derive(Clone, Copy, PartialEq)]
enum Stroke {
    Fore,
    Back,
    /// Over the head.
    High,
}
/// Both palms and the way the racket points, from -1 far back over 0 at the ball to 1.
fn arms(stroke: Stroke, p: f32) -> ([Vec3; 2], Vec3) {
    let through = |back: Vec3, meets: Vec3, over: Vec3| if p < 0.0 { meets.lerp(back, -p) } else { meets.lerp(over, p) };
    // Out to the side where the ball is met, and round with the arm.
    let round = |hand: Vec3, side: f32| {
        let a = hand.z.atan2(hand.x * side + 0.2) + 0.93;
        vec3(a.cos() * side, 0.2, a.sin()).normalize()
    };
    match stroke {
        Stroke::Fore => {
            let right = through(vec3(-0.55, 1.0, -0.2), vec3(-0.5, 0.95, 0.4), vec3(0.25, 1.35, 0.4));
            ([vec3(0.36, 1.12, 0.3), right], round(right, 1.0))
        }
        Stroke::Back => {
            let right = through(vec3(0.28, 1.05, 0.12), vec3(0.18, 1.02, 0.44), vec3(-0.42, 1.3, 0.34));
            ([right + vec3(0.09, 0.02, -0.05), right], round(right, -1.0))
        }
        Stroke::High => {
            let right = through(vec3(-0.32, 1.62, -0.12), vec3(-0.22, 1.98, 0.24), vec3(0.12, 1.08, 0.46));
            let way = through(vec3(0.1, -0.5, -0.8), vec3(-0.05, 1.0, 0.15), vec3(0.3, -0.7, 0.7));
            ([vec3(0.3, 1.25, 0.3), right], way.normalize_or(Vec3::Y))
        }
    }
}

pub(super) fn play(
    l: &mut Leisure,
    s: &mut Session,
    now: &Now,
    rival: &Body,
    show: &mut Playing,
    out: &mut Out,
) -> Option<(Turn, Option<Grip>)> {
    let Game::Tennis(set) = &mut s.game else { return None };
    let (me, other) = (set.court.own(now.body.at), set.court.own(rival.at));
    let mut keys = now.keys;
    keys.aim = turn_to(set.court.yaw, now.keys.aim);

    let mut news = Vec::new();
    set.rules.step(&keys, me, other, now.dt, &mut l.chance, &mut news);
    for n in news {
        match n {
            News::Hit(_, p) => out.play("volley", set.place(p), 0.9, 1.5),
            News::Bounce(p) => out.play("ball", set.place(p), 0.35, 1.7),
            News::Net(p) => out.play("net", set.place(p), 0.9, 0.9),
            News::Fault => s.word.say("Fault. One more service."),
            News::Point(Side::Me, why) => {
                s.word.say(format!("{why}! Your point."));
                out.tell("menu-yes", 0.5, 1.0);
            }
            News::Point(Side::Rival, why) => s.word.say(format!("{why}. Their point.")),
            News::Over(won) => {
                let [mine, theirs] = set.rules.points;
                let mut text = format!("{} {mine} to {theirs}.", if won { "You win" } else { "You lose" });
                if let Some(mate) = &l.mate {
                    out.friendly(mate, won);
                } else if won {
                    let wins = l.book.best("tennis").unwrap_or(0) + 1;
                    l.book.note("tennis", wins, false);
                    if l.book.pays("tennis", now.clock.day) {
                        out.pay(PRIZE, "A win at tennis");
                        text += &format!(" The loser pays ${PRIZE}.");
                    }
                    out.tell("won", 0.6, 1.0);
                } else {
                    out.tell("lost", 0.6, 1.0);
                }
                s.result = Some(text);
            }
        }
        if matches!(n, News::Fault | News::Point(..)) {
            s.face = Some(set.view());
        }
    }
    let game = &set.rules;

    // The player runs where they like on their own side, and always faces the net.
    let way = Vec2::new(-now.keys.step.x, now.keys.step.y);
    let to = game.place().unwrap_or(me + way.clamp_length_max(1.0) * 2.4);
    let to = Vec2::new(to.x.clamp(-ASIDE, ASIDE), to.y.clamp(-BEHIND, -FRONT));
    s.spot = Some((set.city(to), set.court.yaw));

    let serves = game.held() == Some(Side::Me);
    let (stroke, p) = match game.swing {
        _ if serves => (Stroke::High, game.charge.on().then(|| -game.charge.power())),
        None => (Stroke::Fore, None),
        Some(age) => {
            let p = if age < BEST { age / BEST - 1.0 } else { ((age - BEST) / (SWING - BEST)).min(1.0) };
            let stroke = match game.stage {
                Stage::Rally if game.is_service() => Stroke::High,
                // On the side where the ball will be, until it has been met.
                _ if game.is_left(me) => Stroke::Back,
                _ => Stroke::Fore,
            };
            (stroke, Some(p))
        }
    };
    let ready = [vec3(0.10, 1.05, 0.35), vec3(-0.10, 1.0, 0.32)];
    let (mut hands, mut points) = p.map_or((ready, vec3(-0.5, 0.5, 0.7).normalize()), |p| arms(stroke, p));
    if serves {
        // The ball goes up with the left hand.
        let up = game.charge.power();
        hands[0] = vec3(0.22, 1.1 + 0.75 * up, 0.36);
        if p.is_none() {
            (hands[1], points) = (vec3(-0.24, 1.05, 0.3), vec3(-0.2, 0.6, 0.8).normalize());
        }
    }
    let yaw = now.body.yaw;
    let turned = Quat::from_rotation_y(yaw) * Quat::from_rotation_arc(Vec3::NEG_Y, points);
    let racket = at(before(now.body.at, yaw, hands[1])).with_rotation(turned);
    show.hands = Some(Grip { at: hands, yaw, fists: true, bent: false });

    let ball = match game.held() {
        Some(Side::Me) => before(now.body.at, yaw, hands[0] + Vec3::Y * 0.1),
        Some(Side::Rival) => before(rival.at, rival.yaw, vec3(0.36, 1.2, 0.32)),
        None => set.place(game.ball.at),
    };
    // Far off it would be less than a dot of the picture.
    let grown = 1.0 + now.view.eye.distance(ball) / 12.0;
    let mark = game.mark().map(|p| set.city(p));
    let aims = (serves || mark.is_some()).then(|| {
        let from = if serves { me } else { me - Vec2::X * RACKET.x };
        let deep = if serves { crate::tennis::SHORT - 0.6 } else { 8.9 };
        let x = from.x + keys.aim.clamp(-0.75, 0.75).tan() * (deep - from.y);
        set.city(Vec2::new(x.clamp(-WIDE - 2.0, WIDE + 2.0), deep))
    });
    let floor = set.court.at.y;

    let [mine, theirs] = game.points;
    show.title = format!("Tennis to {POINTS} · {mine} to {theirs}");
    show.text = match game.stage {
        _ if s.word.left > 0.0 => s.word.text.clone(),
        Stage::Serve(_) if serves && other.distance(game.goal) > 0.6 => "They are on their way to their side.".into(),
        Stage::Serve(_) if serves => "Look where it shall go. Hold {fire}, let go on green to serve.".into(),
        Stage::Serve(_) => "They serve. Be ready behind the line.".into(),
        _ => "Run to the ring. {fire} just before the ball is there. With {aim} held it is a short one.".into(),
    };
    if serves && game.charge.on() {
        show.bar = Some(("POWER", game.charge.power(), game.is_right()));
    }
    // From behind the baseline one sees all the way to the fence, so the picture stays there when the player runs back.
    let from = set.city(Vec2::new(me.x, me.y.max(-crate::tennis::BASE)));
    show.camera = Some(Camera { anchor: over(from, now.body.at.y + 2.5), back: 10.6, fov: 46.0 });
    let turn = Turn {
        id: set.court.id,
        side: set.side,
        goal: set.city(game.goal),
        pace: game.pace,
        arm: game.arm(),
        guest: set.mate.is_some(),
        looks: set.court.yaw + PI,
    };
    // Those who play there have a racket of their own; a friend is lent one.
    let theirs = set.mate.map(|_| {
        let (hands, points) = turn.arm.map_or((ready, vec3(-0.5, 0.5, 0.7).normalize()), |p| arms(Stroke::Fore, p));
        let turned = Quat::from_rotation_y(rival.yaw) * Quat::from_rotation_arc(Vec3::NEG_Y, points);
        let racket = at(before(rival.at, rival.yaw, hands[1])).with_rotation(turned);
        (racket, Grip { at: hands, yaw: rival.yaw, fists: true, bent: false })
    });

    l.show(Prop::Racket, racket);
    if let Some((racket, _)) = theirs {
        l.show(Prop::Racket, racket);
    }
    l.show(Prop::TennisBall, at(ball).with_scale(Vec3::splat(grown)));
    if let Some(p) = mark {
        l.show(Prop::Spot, at(over(p, floor)));
    }
    if let Some(p) = aims {
        l.show(Prop::Spot, at(over(p, floor)).with_scale(Vec3::new(1.6, 1.0, 1.6)));
    }
    Some((turn, theirs.map(|t| t.1)))
}
