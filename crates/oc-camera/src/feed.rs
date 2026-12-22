//! Windowsill: what strangers in the city post about what really just happened. A few posts for each event, some seconds late,
//! and never the same thing twice in a short time. The clock is the game's.

use crate::{
    draw::Drawing,
    lines::{NAMES, Topic, about, fill},
    luck::Luck,
    scene::{Sight, so_far},
    snap::Snap,
};
use std::{collections::VecDeque, sync::Arc};

/// Older posts are forgotten.
pub const MOST: usize = 40;
/// Pictures of the real scene are kept in this many posts; older ones show a drawn one instead.
pub const MOST_SNAPS: usize = 8;
/// Posts that wait for their moment.
const MOST_WAITING: usize = 16;
/// The same topic comes up again only after so many seconds.
const COOL: f64 = 90.0;
/// Somebody posts about nothing this often, in seconds.
const IDLE: (f32, f32) = (80.0, 170.0);

#[derive(Clone, Debug, PartialEq)]
pub enum Picture {
    None,
    /// Made up from this.
    Drawn(Drawing, u64),
    /// Of the real scene.
    Snap(Arc<Snap>),
    /// The player's picture of this number.
    Own(u32),
}

#[derive(Clone, Debug)]
pub struct Post {
    pub id: u32,
    pub who: String,
    pub text: String,
    pub picture: Picture,
    pub at: f64,
    /// What it gets in the end.
    pub hearts: u32,
    pub topic: Option<Topic>,
    /// Answers: how many seconds after the post, who, what.
    pub answers: Vec<(f64, &'static str, String)>,
}

impl Post {
    pub fn hearts_at(&self, now: f64) -> u32 {
        so_far(self.hearts, now - self.at)
    }
    /// The answers that have come in, the newest last.
    pub fn answers_at(&self, now: f64) -> impl Iterator<Item = &(f64, &'static str, String)> {
        self.answers.iter().filter(move |a| now - self.at >= a.0)
    }
    /// `now`, `4 min`, `2 h`.
    pub fn age(&self, now: f64) -> String {
        let minutes = ((now - self.at).max(0.0) / 60.0) as u32;
        match minutes {
            0 => "now".into(),
            1..60 => format!("{minutes} min"),
            _ => format!("{} h", minutes / 60),
        }
    }
}

struct Waiting {
    due: f64,
    topic: Topic,
    text: String,
    picture: Picture,
}

pub struct Feed {
    /// The newest first.
    pub posts: VecDeque<Post>,
    pub unread: usize,
    waiting: Vec<Waiting>,
    last: Vec<(Topic, f64)>,
    /// Lines used not long ago.
    recent: VecDeque<&'static str>,
    luck: Luck,
    next: u32,
    idle: f64,
}

impl Default for Feed {
    fn default() -> Feed {
        Feed::new(1)
    }
}

impl Feed {
    pub fn new(seed: u64) -> Feed {
        Feed {
            posts: VecDeque::new(),
            unread: 0,
            waiting: Vec::new(),
            last: Vec::new(),
            recent: VecDeque::new(),
            luck: Luck::of(&[seed, 0xFEED]),
            next: 1,
            idle: 0.0,
        }
    }

    fn line(&mut self, from: &'static [&'static str]) -> &'static str {
        let mut line = from[self.luck.below(from.len())];
        for _ in 0..8 {
            if !self.recent.contains(&line) {
                break;
            }
            line = from[self.luck.below(from.len())];
        }
        self.recent.push_front(line);
        self.recent.truncate(70);
        line
    }

    /// Something happened, on the street `place`; `what` is the animal, if it was one. Returns whether anybody will post about it.
    pub fn happened(&mut self, topic: Topic, now: f64, place: &str, what: &str) -> bool {
        if self.last.iter().any(|(t, at)| *t == topic && now - at < COOL && now >= *at) {
            return false;
        }
        self.last.retain(|(t, _)| *t != topic);
        self.last.push((topic, now));
        let many = match topic {
            Topic::Chase | Topic::Blackout | Topic::Animal | Topic::Blast => 3,
            Topic::Crash | Topic::Robbery | Topic::Storm => 2,
            _ => 1,
        };
        let mut due = now;
        for n in 0..many {
            due += f64::from(self.luck.between(4.0, 12.0));
            // Not everybody has the phone out in time.
            let picture = if n == 0 || self.luck.unit() < 0.4 { self.drawing(topic, what) } else { Picture::None };
            self.wait(due, topic, place, what, picture);
        }
        true
    }

    /// Somebody filmed it: posted without a cooldown, for there is a picture.
    pub fn filmed(&mut self, now: f64, place: &str, snap: Option<Arc<Snap>>) {
        let due = now + f64::from(self.luck.between(8.0, 16.0));
        let picture = snap.map_or_else(|| self.drawing(Topic::Filmed, ""), Picture::Snap);
        self.wait(due, Topic::Filmed, place, "", picture);
    }

    fn drawing(&mut self, topic: Topic, what: &str) -> Picture {
        Drawing::of(topic, what).map_or(Picture::None, |d| Picture::Drawn(d, u64::from(self.luck.roll())))
    }

    fn wait(&mut self, due: f64, topic: Topic, place: &str, what: &str, picture: Picture) {
        if self.waiting.len() < MOST_WAITING {
            let line = self.line(topic.lines());
            let text = fill(line, place, what, &mut self.luck);
            self.waiting.push(Waiting { due, topic, text, picture });
        }
    }

    /// The player's own picture. Its hearts and answers come in with the time.
    pub fn own(&mut self, now: f64, number: u32, sight: Sight, place: &str, hearts: u32) {
        let (says, answers) = about(sight);
        let line = self.line(says);
        let text = fill(line, place, "", &mut self.luck);
        let many = if hearts > 60 { 3 } else { 1 + usize::from(hearts > 20) }.min(answers.len());
        let first = self.luck.below(answers.len());
        let mut after = 0.0;
        let answers = (0..many)
            .map(|n| {
                after += f64::from(self.luck.between(12.0, 45.0));
                let who = NAMES[self.luck.below(NAMES.len())];
                (after, who, fill(answers[(first + n) % answers.len()], place, "", &mut self.luck))
            })
            .collect();
        self.push(Post { id: 0, who: "You".into(), text, picture: Picture::Own(number), at: now, hearts, topic: None, answers });
    }

    /// A picture the player deleted goes from the feed, too.
    pub fn deleted(&mut self, number: u32) {
        self.posts.retain(|p| p.picture != Picture::Own(number));
    }

    fn push(&mut self, mut post: Post) {
        post.id = self.next;
        self.next += 1;
        self.posts.push_front(post);
        self.posts.truncate(MOST);
        let old = self.posts.iter_mut().filter(|p| matches!(p.picture, Picture::Snap(_))).skip(MOST_SNAPS);
        for p in old {
            p.picture = Picture::Drawn(Drawing::Police, u64::from(p.id));
        }
    }

    /// Posts whose time has come. Returns how many are new.
    pub fn step(&mut self, now: f64, place: &str) -> usize {
        if self.idle == 0.0 || self.idle > now + f64::from(IDLE.1) {
            // At the start, and when an older game was loaded.
            self.idle = now + f64::from(self.luck.between(10.0, 40.0));
        }
        if now >= self.idle {
            self.idle = now + f64::from(self.luck.between(IDLE.0, IDLE.1));
            let picture = if self.luck.unit() < 0.3 { self.drawing(Topic::Idle, "") } else { Picture::None };
            self.wait(now, Topic::Idle, place, "", picture);
        }
        let mut new = 0;
        while let Some(i) = self.waiting.iter().position(|w| w.due <= now) {
            let w = self.waiting.remove(i);
            let luck = &mut self.luck;
            let who = NAMES[luck.below(NAMES.len())].to_string();
            let hearts = (luck.between(1.0, 9.0) * luck.between(1.0, 9.0)) as u32;
            let hearts = if matches!(w.picture, Picture::Snap(_)) { hearts + 40 } else { hearts };
            let post = Post { id: 0, who, text: w.text, picture: w.picture, at: w.due, hearts, topic: Some(w.topic), answers: Vec::new() };
            self.push(post);
            new += 1;
        }
        self.unread = (self.unread + new).min(MOST);
        new
    }

    /// Another game was loaded: what happened did not happen.
    pub fn clear(&mut self) {
        let luck = self.luck;
        *self = Feed { luck, next: self.next, ..Feed::new(1) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chase_is_posted_late_a_few_times_and_not_again_at_once() {
        let mut feed = Feed::new(3);
        assert!(feed.happened(Topic::Chase, 100.0, "Pier Road", ""));
        assert!(!feed.happened(Topic::Chase, 130.0, "Pier Road", ""));
        assert!(feed.happened(Topic::Crash, 130.0, "Pier Road", ""), "another topic is not held up");
        assert_eq!(feed.step(100.5, "Pier Road"), 0, "nobody types that fast");
        for s in 0..60 {
            feed.step(101.0 + f64::from(s), "Pier Road");
        }
        let of = |t| feed.posts.iter().filter(|p| p.topic == Some(t)).count();
        assert_eq!((of(Topic::Chase), of(Topic::Crash)), (3, 2));
        assert!(feed.unread >= 5 && feed.posts.iter().all(|p| p.at <= 160.0));
        let mut again = Feed::new(3);
        again.happened(Topic::Chase, 100.0, "Pier Road", "");
        again.step(140.0, "Pier Road");
        let text = |f: &Feed| f.posts.iter().rev().find(|p| p.topic == Some(Topic::Chase)).unwrap().text.clone();
        assert_eq!(text(&again), text(&feed), "the same seed, the same posts");
    }

    #[test]
    fn everything_has_a_cap() {
        let mut feed = Feed::new(9);
        let snap = Arc::new(Snap::new(4, 4));
        for n in 0..4000 {
            let now = f64::from(n);
            for t in Topic::ALL {
                feed.happened(t, now, "Quay", "a goat");
            }
            feed.filmed(now, "Quay", Some(snap.clone()));
            feed.step(now, "Quay");
            assert!(feed.waiting.len() <= MOST_WAITING && feed.posts.len() <= MOST);
        }
        assert_eq!(feed.posts.len(), MOST);
        assert!(feed.posts.iter().filter(|p| matches!(p.picture, Picture::Snap(_))).count() <= MOST_SNAPS);
        assert!(Arc::strong_count(&snap) <= 1 + MOST_SNAPS + MOST_WAITING);
        feed.clear();
        assert!(feed.posts.is_empty() && feed.unread == 0);
    }

    #[test]
    fn the_players_picture_gets_hearts_and_answers_with_the_time() {
        let mut feed = Feed::new(5);
        feed.own(1000.0, 7, Sight::Chase, "Quay", 120);
        let post = &feed.posts[0];
        assert_eq!((post.hearts_at(1000.0), post.hearts_at(3000.0)), (0, 120));
        assert_eq!((post.answers_at(1001.0).count(), post.answers_at(1200.0).count()), (0, 3));
        assert_eq!((post.age(1010.0), post.age(1000.0 + 250.0), post.age(9000.0)), ("now".into(), "4 min".into(), "2 h".into()));
        feed.deleted(7);
        assert!(feed.posts.is_empty());
    }
}
