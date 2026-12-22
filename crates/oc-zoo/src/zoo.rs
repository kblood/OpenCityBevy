//! The whole zoo: animals, people, gates and what the player can do, one step after the other.

use crate::{
    Luck, ahead,
    batch::{Batch, Eye, Item, Shapes, Thing},
    beasts::{Fauna, dishes},
    build::Gate,
    day::*,
    flat,
    layout::*,
    left, lift,
    people::{COUNTER, Cast, Folks, Job, SNACKS},
    tasks::*,
    toward,
    wants::{Hero, News, Senses, Snapped},
};
use glam::{Vec2, Vec3};
use oc_city::collide::{Obb, World};

/// All gates: three at the entrance, and one for each pen.
pub const GATES: usize = 3 + PENS_MANY;
const PENS_MANY: usize = 17;
/// The solids of the gates have numbers from here on.
pub const GATE_KEYS: u32 = 200;
/// Every so many days some get out, while the player is so near to the gate and does not see it happen.
const EVERY: u32 = 3;
const FLEE_NEAR: f32 = 150.0;
/// How near one has to be to do something, and to read.
const REACH: f32 = 2.3;

/// What the key does now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    Ticket,
    Snack,
    Round,
    Lure,
    TipOut,
}

pub struct Zoo {
    pub fauna: Fauna,
    pub folks: Folks,
    pub tasks: Tasks,
    /// How far each gate is open.
    gates: [f32; GATES],
    luck: Luck,
    /// The feeding that was served last.
    served: (u32, usize),
    pub offer: Option<(Deed, String)>,
    /// What stands on the board in front of the player.
    pub reads: Option<&'static str>,
}

fn gate(i: usize) -> Gate {
    match i {
        0 => Gate::Wide,
        1 => Gate::Bar,
        2 => Gate::Grille,
        i => Gate::Pen(i - 3),
    }
}

impl Zoo {
    pub fn new(seed: u64) -> Zoo {
        Zoo {
            fauna: Fauna::new(seed),
            folks: Folks::new(seed ^ 0x51),
            tasks: Tasks::default(),
            gates: [0.0; GATES],
            luck: Luck(seed ^ 0xA7),
            served: (u32::MAX, 0),
            offer: None,
            reads: None,
        }
    }

    pub fn think(&mut self, s: &Senses, dt: f32, news: &mut Vec<News>) {
        if self.tasks.tick(s, dt, news) {
            self.fauna.recall();
        }
        self.flees(s, news);
        self.serves(s);
        let first = news.len();
        self.fauna.advance(s, dt, news);
        for i in first..news.len() {
            match news[i] {
                News::Home(kind, brought) => self.tasks.comes_home(kind, brought, s.day, news),
                News::Stole => {
                    news.push(News::Pay { amount: -10, why: "A monkey" });
                    news.push(News::Tell("A MONKEY HAS YOUR TEN DOLLARS. IT IS THINKING ABOUT WHAT TO BUY.".into()));
                }
                News::Returned => {
                    news.push(News::Pay { amount: 9, why: "Refund from a monkey" });
                    news.push(News::Tell("THE MONKEY THROWS NINE DOLLARS BACK. ONE IS THE FEE.".into()));
                }
                _ => {}
            }
        }
        let near = |p: &Vec2| s.hero.map_or(1e9, |h| flat(h.at).distance_squared(*p));
        let strays = self.fauna.strays().map(|b| b.1.place());
        let cast = Cast {
            loose: self.tasks.loose.is_some(),
            paid: self.tasks.admitted(s.day),
            stray: strays.min_by(|a, b| near(a).total_cmp(&near(b))),
        };
        self.folks.think(s, &cast, dt, news);
        self.swings(s, dt);
        self.offers(s);
    }

    /// Now and then somebody has left the gates open, if the player is there to do something about it.
    fn flees(&mut self, s: &Senses, news: &mut Vec<News>) {
        let there = s.hero.is_some_and(|h| !h.busy && !h.hunted && flat(h.at).distance(GATE) < FLEE_NEAR);
        let day = s.day % EVERY == 1 && self.tasks.fled != Some(s.day) && !self.tasks.is_barred(s.day);
        let time = (9.0..17.0).contains(&s.hour) && s.rain < 0.35;
        if there && day && time && self.tasks.round.is_none() && self.fauna.may_go(s) {
            self.lets_out(s.day, news);
        }
    }
    /// The gates were open.
    pub fn lets_out(&mut self, day: u32, news: &mut Vec<News>) {
        if self.tasks.loose.is_none() {
            self.fauna.let_out();
            self.tasks.opens(day, self.fauna.strays().count(), news);
        }
    }

    /// Food by the clock.
    fn serves(&mut self, s: &Senses) {
        if let Some(m) = serving(s.hour)
            && self.served != (s.day, m.pen)
        {
            self.served = (s.day, m.pen);
            self.fauna.meals[m.pen] = (m.hour + LASTS - s.hour) * 120.0;
        }
    }

    /// The gates go where they should.
    fn swings(&mut self, s: &Senses, dt: f32) {
        let hero = s.hero.map(|h| flat(h.at));
        // Whoever is in may always go out.
        let leaves = hero.is_some_and(|p| p.y < STILE.y - 0.2 && p.distance(STILE) < 3.4);
        let comes = hero.is_some_and(|p| p.distance(STILE) < 3.4) && self.tasks.admitted(s.day) && is_open(s.hour);
        let ours = self.folks.at_stile();
        let mut open = [false; GATES];
        open[0] = self.fauna.strays().next().is_some() || s.called || self.lets_through(s);
        open[1] = leaves || comes || ours;
        open[2] = (7.4..GONE).contains(&s.hour) || leaves || ours;
        for (_, b, stray) in self.fauna.strays() {
            let home = b.place().distance(PENS[b.pen].gate_out()) < 13.0;
            open[3 + b.pen] |= stray.leg > 0 || home && (stray.led || stray.shy > 0.0);
        }
        for (now, open) in self.gates.iter_mut().zip(open) {
            *now = toward(*now, if open { 1.0 } else { 0.0 }, dt * 1.6);
        }
    }

    /// Whether the wide gate is open for somebody on wheels or hooves: always on the way out, and never shut on anybody.
    fn lets_through(&self, s: &Senses) -> bool {
        let rides = s.hero.filter(|h| h.seated).is_some_and(|h| {
            let p = flat(h.at);
            let out = inside(GROUNDS, p, -0.5) && p.distance(GATE) < 14.0;
            // A horse has no wheels, and its rider a ticket.
            out || h.on_foot && p.distance(GATE) < 8.0 && self.tasks.admitted(s.day) && is_open(s.hour)
        });
        let between = |p: Vec2, half: f32| p.x > WIDE[0] - 1.0 && p.x < WIDE[2] + 1.0 && (p.y - GATE.y).abs() < half + 0.6;
        let stands = || s.hero.is_some_and(|h| between(flat(h.at), 0.4)) || s.cars.iter().any(|c| between(c.at, c.half));
        rides || self.gates[0] >= 0.5 && stands()
    }

    /// What the key does here, and what there is to read.
    fn offers(&mut self, s: &Senses) {
        (self.offer, self.reads) = (None, None);
        let Some(h) = s.hero.filter(|h| h.on_foot) else { return };
        let p = flat(h.at);
        let near = |to: Vec2| p.distance(to) < REACH;
        let paid = self.tasks.admitted(s.day);
        let open = is_open(s.hour);
        let barred = self.tasks.is_barred(s.day);
        let part = self.tasks.part(s.day);
        // Somebody has to be there to hand it over; with all of them out, whoever is in the yard helps themselves.
        let feed = near(COUNTER) && self.folks.staff_near(COUNTER, 13.0) || near(BUCKETS);
        if !h.busy {
            self.offer = if self.tasks.loose.is_some() && !self.tasks.bucket() && !barred && feed {
                Some((Deed::Lure, "E  TAKE A BUCKET OF FEED".into()))
            } else if open && !paid && !barred && near(COUNTER) && self.folks.serves(Job::Tickets) {
                Some((Deed::Ticket, format!("E  BUY A TICKET  ${PRICE}")))
            } else if open && !paid && !barred && inside(GROUNDS, p, 0.0) && self.folks.staff_near(p, REACH) {
                Some((Deed::Ticket, format!("E  BUY A TICKET AFTER ALL  ${PRICE}")))
            } else if open && near(SNACKS) && !h.whole && self.folks.serves(Job::Cafe) {
                Some((Deed::Snack, format!("E  FRIED DOUGH  ${SNACK}")))
            } else if self.tasks.stop().is_some_and(near) {
                Some((Deed::TipOut, "E  TIP OUT THE FEED".into()))
            } else if (7.5..19.0).contains(&s.hour)
                && near(BUCKETS)
                && !self.tasks.bucket()
                && self.tasks.loose.is_none()
                && !barred
                && part.is_some()
                && self.folks.staff_near(BUCKETS, 12.0)
            {
                Some((Deed::Round, "E  TAKE A FEEDING ROUND".into()))
            } else {
                None
            };
        }
        self.reads = if near(COUNTER) && !open {
            Some("CLOSED. OPENS AT 8. THE NIGHT WATCHMAN IS AWAKE, WHATEVER IT LOOKS LIKE.")
        } else if near(COUNTER) && barred {
            Some("THERE IS A PICTURE OF YOU BESIDE THE TILL. IT IS NOT A KIND ONE.")
        } else if near(SNACKS) && open && h.whole {
            Some("FRIED DOUGH $6, FOR THOSE WHO NEED IT. YOU LOOK FINE.")
        } else if near(BUCKETS) && part.is_none() && !self.tasks.bucket() {
            Some("ALL FED FOR TODAY. ONE MORE BUCKET AND THEY ROLL.")
        } else {
            let boards = PENS.iter().filter(|q| near(q.sign())).map(|q| q.facts[(s.day as usize + s.hour as usize) % q.facts.len()]);
            boards.chain(SIGNS.iter().filter(|g| near(g.at)).map(|g| g.text)).next()
        };
    }

    /// The key was pressed for what we offer.
    pub fn does(&mut self, s: &Senses, news: &mut Vec<News>) {
        let Some((deed, _)) = self.offer.take() else { return };
        match deed {
            Deed::Ticket => self.tasks.buys(s, news),
            Deed::Snack => self.tasks.eats(s, news),
            Deed::Round => self.tasks.sets_out(s.day, &mut self.luck, news),
            Deed::Lure => self.tasks.takes_lure(news),
            Deed::TipOut => {
                if let Some(pen) = self.tasks.tips_out(news) {
                    self.fauna.meals[pen] = self.fauna.meals[pen].max(30.0);
                    news.push(News::Sound { name: "splash", at: lift(PENS[pen].server(), 0.5), volume: 0.4, pitch: 0.8 });
                }
            }
        }
    }

    /// The player took a picture. `walls`: all that is solid now, the city's houses and the animals too.
    pub fn snapped(&mut self, shot: &Snapped, walls: &World, s: &Senses, news: &mut Vec<News>) {
        if let Some(kind) = self.fauna.framed(shot, walls) {
            self.tasks.snaps(kind, s, news);
        }
    }

    /// Something flies from one place to another. `by`: the player did it.
    pub fn shot(&mut self, from: Vec3, to: Vec3, by: bool, s: &Senses, news: &mut Vec<News>) {
        if let Some(i) = self.fauna.hit(from, to)
            && self.fauna.strike(i, flat(from), news)
            && by
        {
            self.wronged(i, s, news);
        }
    }
    /// A fist or a bat: the big ones mind, the small ones run.
    pub fn blow(&mut self, h: &Hero, s: &Senses, news: &mut Vec<News>) {
        let from = h.at + Vec3::Y * 0.9;
        let Some(i) = self.fauna.hit(from, from + lift(ahead(h.yaw) * 1.3, 0.0)) else { return };
        let big = self.fauna.list[i].kind().is_big();
        let minds = if big { self.fauna.provoke(i) } else { self.fauna.strike(i, flat(from), news) };
        if minds {
            self.wronged(i, s, news);
        }
    }
    /// A vehicle drives into one of them. It lies there for a while, and nothing worse.
    pub fn rams(&mut self, at: Vec2, velocity: Vec2, half: Vec3, by: bool, s: &Senses, news: &mut Vec<News>) {
        let way = velocity.normalize_or_zero();
        if velocity.length() > 4.0
            && let Some(i) = self.fauna.under(at, way, half)
            && self.fauna.strike(i, at, news)
            && by
        {
            self.wronged(i, s, news);
        }
    }
    fn wronged(&mut self, i: usize, s: &Senses, news: &mut Vec<News>) {
        let at = self.fauna.list[i].place();
        self.folks.object(at, news);
        self.tasks.harms(s.day, news);
    }
    pub fn bang(&mut self, at: Vec2, reach: f32) {
        self.fauna.bang(at, reach);
        self.folks.bang(at, reach);
    }

    /// The player is far away: everything here ends.
    pub fn leave(&mut self, news: &mut Vec<News>) {
        if self.fauna.forget() {
            news.push(News::Pay { amount: 9, why: "Refund from a monkey" });
        }
        self.tasks.leave(news);
        self.folks.leave();
        (self.offer, self.reads) = (None, None);
    }

    /// What is solid now and moves: shut gates near by, and big animals.
    pub fn solids(&self, near: Vec2) -> Vec<(u32, Obb)> {
        let shut = (0..GATES).filter(|i| self.gates[*i] < 0.5 && flat(gate(*i).stands().0).distance(near) < 60.0);
        let mut all = self.fauna.bulk(near);
        all.extend(shut.map(|i| (GATE_KEYS + i as u32, gate(i).solid())));
        all
    }

    pub fn draw(&self, shapes: &Shapes, eye: &Eye, hero: Option<&Hero>, out: &mut Batch) {
        self.fauna.draw(shapes, eye, out);
        for (i, open) in self.gates.iter().enumerate() {
            out.gate(gate(i), *open, eye);
        }
        self.items(eye.time, hero, |i| shapes.item(&i, eye, out));
    }

    /// Food on the ground and in the air, and the buckets in people's hands.
    pub fn items(&self, time: f32, hero: Option<&Hero>, mut put: impl FnMut(Item)) {
        let thrower = self.folks.thrower();
        for (pen, secs) in self.fauna.meals.iter().enumerate().filter(|m| *m.1 > 0.0) {
            let thing = food(pen);
            let all: Vec<_> = dishes(pen).collect();
            for (at, yaw) in &all {
                put(Item { thing, at: *at, yaw: *yaw });
            }
            // One after the other flies from the keeper's hand.
            let part = (time / 1.8).fract() / 0.55;
            if part < 1.0
                && *secs > 5.0
                && let Some(f) = thrower.filter(|f| f.at.distance(PENS[pen].server()) < 2.0)
            {
                let to = all[(time / 1.8) as usize % all.len()].0;
                let from = lift(f.at, 1.2);
                let at = from.lerp(to, part) + Vec3::Y * 5.0 * part * (1.0 - part);
                put(Item { thing, at, yaw: time * 4.0 });
            }
        }
        let mut bucket = |at: Vec2, y: f32, yaw: f32| {
            put(Item { thing: Thing::Bucket, at: lift(at + ahead(yaw) * 0.08 - left(ahead(yaw)) * 0.36, y + 0.82), yaw });
        };
        if let Some(h) = hero.filter(|h| h.bucket && h.on_foot) {
            bucket(flat(h.at), h.at.y, h.yaw);
        }
        if let Some(f) = self.folks.list.iter().find(|f| f.job == Job::Feeder && f.up) {
            bucket(f.at, 0.0, f.yaw);
        }
    }

    /// Places for the map: a name, where, and whether it is the player's own task.
    pub fn marks(&self) -> impl Iterator<Item = (String, Vec2)> + '_ {
        let stop = self.tasks.stop().map(|p| ("zoo/goal".to_string(), p));
        // Those the keepers fetch are not the player's business any more.
        let out = self.fauna.strays().filter(|_| self.tasks.loose.is_some());
        stop.into_iter().chain(out.map(|(i, b, _)| (format!("zoo/loose/{i}"), b.place())))
    }
}

fn food(pen: usize) -> Thing {
    match pen {
        ELEPHANTS | RHINOS | KANGAROOS | TORTOISES => Thing::Hay,
        PLAIN | GORILLAS => Thing::Leaves,
        LIONS | TIGER | CROCODILES => Thing::Meat,
        HIPPOS | MONKEYS | OSTRICHES => Thing::Melon,
        _ => Thing::Fish,
    }
}
