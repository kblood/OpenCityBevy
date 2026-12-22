//! The pages "Pictures" and "Windowsill" on the phone. They look at the album and the feed and hand out an [`Order`].

use crate::{
    album::{Album, MOST},
    feed::{Feed, Picture},
    lines::FEED,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Pictures,
    /// A picture by its number.
    Kept(u32),
    /// "Delete it?"
    Sure(u32),
    /// The picture as large as it goes.
    Look(u32),
    Feed,
    /// A post by its id.
    Post(u32),
    LookPost(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// Back to the phone's own page.
    Phone,
    /// Take the camera out.
    Camera,
    Post(u32),
    Delete(u32),
}

/// Which picture a page shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Which {
    #[default]
    None,
    Kept(u32),
    Post(u32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    id: u32,
    pub text: String,
    pub right: String,
    pub greyed: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    pub title: String,
    pub rows: Vec<Row>,
    pub chosen: usize,
    pub note: String,
    pub picture: Which,
    pub large: bool,
}

// The rows of the pages that are no lists.
const TAKE: u32 = 1;
const LOOK: u32 = 2;
const POST: u32 = 3;
const DELETE: u32 = 4;
const KEEP: u32 = 5;
/// Answers to a post begin here.
const ANSWER: u32 = 100;

pub struct Facts<'a> {
    pub album: &'a Album,
    pub feed: &'a Feed,
    pub now: f64,
}

#[derive(Debug, Default)]
pub struct App {
    /// Each with the id of its chosen row.
    open: Vec<(Page, u32)>,
    /// The ids of the rows as they were last shown, and which was chosen.
    rows: Vec<u32>,
    at: usize,
}

fn count(n: u32, one: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") }
}

impl App {
    pub fn start(&mut self, page: Page) {
        *self = App { open: vec![(page, 0)], ..App::default() };
    }
    pub fn close(&mut self) {
        self.open.clear();
    }
    pub fn page(&self) -> Option<Page> {
        self.open.last().map(|o| o.0)
    }

    fn rows(&self, page: Page, f: &Facts) -> Vec<Row> {
        let row = |id, text: &str| Row { id, text: text.into(), ..Default::default() };
        match page {
            Page::Pictures if f.album.is_empty() => vec![row(TAKE, "Take the first one")],
            Page::Pictures => {
                let kept = f.album.all().iter().rev();
                kept.map(|k| Row { id: k.number, text: k.note.name().into(), right: k.note.when(), greyed: false }).collect()
            }
            Page::Kept(number) => {
                let Some(kept) = f.album.get(number) else { return Vec::new() };
                let posted = kept.note.hearts.map(|all| {
                    let post = f.feed.posts.iter().find(|p| p.picture == Picture::Own(number));
                    count(post.map_or(all, |p| p.hearts_at(f.now)), "heart")
                });
                let right = match (&posted, kept.note.shut) {
                    (Some(hearts), _) => hearts.clone(),
                    (None, true) => "not this one".into(),
                    _ => String::new(),
                };
                vec![
                    row(LOOK, "Look at it"),
                    Row { right, greyed: posted.is_some() || kept.note.shut, ..row(POST, &format!("Put it on {FEED}")) },
                    row(DELETE, "Delete"),
                ]
            }
            Page::Sure(_) => vec![row(KEEP, "Keep it"), row(DELETE, "Delete it")],
            Page::Look(_) | Page::LookPost(_) => Vec::new(),
            Page::Feed => {
                let posts = f.feed.posts.iter();
                posts
                    .map(|p| Row {
                        id: p.id,
                        text: p.who.clone(),
                        right: format!("{}, {}", count(p.hearts_at(f.now), "heart"), p.age(f.now)),
                        greyed: false,
                    })
                    .collect()
            }
            Page::Post(id) => {
                let Some(post) = f.feed.posts.iter().find(|p| p.id == id) else { return Vec::new() };
                let what = if post.picture == Picture::None { "Only words" } else { "Look at the picture" };
                let mut rows = vec![Row { right: count(post.hearts_at(f.now), "heart"), ..row(LOOK, what) }];
                rows.extend(post.answers_at(f.now).enumerate().map(|(n, a)| Row {
                    right: "answers".into(),
                    ..row(ANSWER + n as u32, a.1)
                }));
                rows
            }
        }
    }

    /// The mouse, or whoever else, chose a row of the list as it was last shown.
    pub fn point(&mut self, row: usize) {
        if let (Some(top), Some(id)) = (self.open.last_mut(), self.rows.get(row)) {
            top.1 = *id;
        }
    }

    /// What to draw now; `None` when nothing is open.
    pub fn show(&mut self, f: &Facts) -> Option<Shown> {
        // A picture that was deleted or a post that has gone closes its page.
        while let Some((page, _)) = self.open.last() {
            let there = match *page {
                Page::Kept(n) | Page::Sure(n) | Page::Look(n) => f.album.get(n).is_some(),
                Page::Post(id) | Page::LookPost(id) => f.feed.posts.iter().any(|p| p.id == id),
                Page::Pictures | Page::Feed => true,
            };
            if there {
                break;
            }
            self.open.pop();
        }
        let &(page, id) = self.open.last()?;
        let rows = self.rows(page, f);
        // Stay on the same thing when the list grows; when it is gone, on the same line.
        let chosen = rows.iter().position(|r| r.id == id).unwrap_or(if id == 0 { 0 } else { self.at }).min(rows.len().saturating_sub(1));
        self.rows = rows.iter().map(|r| r.id).collect();
        self.at = chosen;
        let id = self.rows.get(chosen).copied().unwrap_or(0);
        self.open.last_mut()?.1 = id;
        let mut out = Shown { rows, chosen, ..Shown::default() };
        match page {
            Page::Pictures => {
                out.title = format!("Pictures  {} / {MOST}", f.album.len());
                out.picture = if f.album.is_empty() { Which::None } else { Which::Kept(id) };
                out.note = match f.album.get(id) {
                    Some(k) if f.album.len() == MOST && k.number == f.album.all()[0].number => {
                        format!("{} The next picture takes the place of this one.", k.note.place)
                    }
                    Some(k) => k.note.place.clone(),
                    None => format!("No pictures yet. The best ones go on {FEED}."),
                };
            }
            Page::Kept(n) | Page::Sure(n) | Page::Look(n) => {
                let kept = f.album.get(n)?;
                out.title = if page == Page::Sure(n) { "Delete it?".into() } else { kept.note.name().into() };
                out.picture = Which::Kept(n);
                out.large = page == Page::Look(n);
                let place = if kept.note.place.is_empty() { "Somewhere" } else { &kept.note.place };
                out.note = format!("{place}. {}.", kept.note.when());
                if kept.note.shut && id == POST {
                    out.note = "Somebody is hurt in it. That is not for everybody to see.".into();
                }
            }
            Page::Feed => {
                out.title = FEED.into();
                let post = f.feed.posts.iter().find(|p| p.id == id);
                out.note = post.map_or("Nobody has posted anything yet. Give them a minute.".into(), |p| p.text.clone());
                out.picture = post.filter(|p| p.picture != Picture::None).map_or(Which::None, |p| Which::Post(p.id));
            }
            Page::Post(n) | Page::LookPost(n) => {
                let post = f.feed.posts.iter().find(|p| p.id == n)?;
                out.title = post.who.clone();
                out.large = page == Page::LookPost(n);
                out.note = match id.checked_sub(ANSWER).and_then(|n| post.answers.get(n as usize)) {
                    Some(answer) => answer.2.clone(),
                    None => post.text.clone(),
                };
                out.picture = if post.picture == Picture::None { Which::None } else { Which::Post(n) };
            }
        }
        Some(out)
    }

    pub fn press(&mut self, key: Key, f: &Facts) -> Option<Order> {
        let &(page, id) = self.open.last()?;
        match key {
            Key::Back => {
                self.open.pop();
                if self.open.is_empty() {
                    return Some(Order::Phone);
                }
            }
            Key::Up | Key::Down if !matches!(page, Page::Look(_) | Page::LookPost(_)) => {
                let n = self.rows.len();
                if n > 0 {
                    let to = (self.at + if key == Key::Up { n - 1 } else { 1 }) % n;
                    self.at = to;
                    self.open.last_mut()?.1 = self.rows[to];
                }
            }
            // Through the pictures: left is the newer one, as in the list.
            Key::Up | Key::Down | Key::Left | Key::Right => {
                let back = matches!(key, Key::Up | Key::Left);
                if let Page::Look(n) | Page::Kept(n) = page {
                    let all = f.album.all();
                    let at = all.iter().position(|k| k.number == n)?;
                    let to = if back { at + 1 } else { at.checked_sub(1)? };
                    let to = all.get(to)?.number;
                    self.open.last_mut()?.0 = if page == Page::Look(n) { Page::Look(to) } else { Page::Kept(to) };
                    // The pages below follow.
                    for (under, id) in &mut self.open {
                        match under {
                            Page::Kept(m) if *m == n => *m = to,
                            Page::Pictures => *id = to,
                            _ => {}
                        }
                    }
                }
            }
            Key::Accept => match (page, id) {
                (Page::Pictures, TAKE) if f.album.is_empty() => return Some(Order::Camera),
                (Page::Pictures, n) => self.open.push((Page::Kept(n), 0)),
                (Page::Kept(n), LOOK) => self.open.push((Page::Look(n), 0)),
                (Page::Kept(n), POST) => {
                    let open = f.album.get(n).is_some_and(|k| k.note.hearts.is_none() && !k.note.shut);
                    return open.then_some(Order::Post(n));
                }
                (Page::Kept(n), DELETE) => self.open.push((Page::Sure(n), 0)),
                (Page::Sure(n), DELETE) => {
                    // Back to the list, on whatever takes its line.
                    self.open.truncate(1);
                    self.at = f.album.all().iter().rev().position(|k| k.number == n).unwrap_or(0);
                    return Some(Order::Delete(n));
                }
                (Page::Feed, n) if n > 0 => self.open.push((Page::Post(n), 0)),
                (Page::Post(n), LOOK) => {
                    if f.feed.posts.iter().any(|p| p.id == n && p.picture != Picture::None) {
                        self.open.push((Page::LookPost(n), 0));
                    }
                }
                (Page::Look(_) | Page::LookPost(_) | Page::Sure(_), _) => _ = self.open.pop(),
                _ => {}
            },
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{album::Note, lines::Topic, scene::Sight, snap::Snap};

    /// Presses a key and draws again, as the plugin does.
    fn press(app: &mut App, key: Key, f: &Facts) -> (Option<Order>, Shown) {
        let order = app.press(key, f);
        (order, app.show(f).unwrap_or_default())
    }

    #[test]
    fn a_picture_is_looked_at_posted_and_deleted() {
        let (mut album, mut feed) = (Album::default(), Feed::new(1));
        let mut app = App::default();
        app.start(Page::Pictures);
        let f = Facts { album: &album, feed: &feed, now: 0.0 };
        assert_eq!(app.show(&f).unwrap().rows.len(), 1);
        assert_eq!(app.press(Key::Accept, &f), Some(Order::Camera));
        for (n, sight) in [Sight::Car, Sight::Fog, Sight::Chase].into_iter().enumerate() {
            let shut = sight == Sight::Fog;
            album.add(Snap::new(2, 2), Note { place: format!("Street {n}"), sights: vec![sight], shut, ..Default::default() });
        }
        app.start(Page::Pictures);
        let f = Facts { album: &album, feed: &feed, now: 0.0 };
        let shown = app.show(&f).unwrap();
        assert_eq!((shown.rows[0].text.as_str(), shown.picture, shown.note.as_str()), ("The chase", Which::Kept(3), "Street 2"));
        // Down to the fog, which cannot be posted; a large look, and one picture on.
        assert_eq!(press(&mut app, Key::Down, &f).1.picture, Which::Kept(2));
        let (_, page) = press(&mut app, Key::Accept, &f);
        assert!(page.rows[1].greyed && page.title == "Fog");
        press(&mut app, Key::Down, &f);
        assert_eq!(press(&mut app, Key::Accept, &f).0, None);
        press(&mut app, Key::Up, &f);
        assert!(press(&mut app, Key::Accept, &f).1.large);
        assert_eq!(press(&mut app, Key::Right, &f).1.picture, Which::Kept(1));
        assert_eq!(press(&mut app, Key::Right, &f).1.picture, Which::Kept(1), "the last one");
        let (_, page) = press(&mut app, Key::Back, &f);
        assert_eq!((page.title.as_str(), page.large), ("A car", false), "the page below has followed");
        press(&mut app, Key::Down, &f);
        assert_eq!(press(&mut app, Key::Accept, &f).0, Some(Order::Post(1)));

        album.posted(1, 50).unwrap();
        feed.own(10.0, 1, Sight::Car, "Quay", 50);
        let f = Facts { album: &album, feed: &feed, now: 10_000.0 };
        let page = app.show(&f).unwrap();
        assert_eq!((page.rows[1].right.as_str(), page.rows[1].greyed), ("50 hearts", true));
        press(&mut app, Key::Down, &f);
        assert_eq!(press(&mut app, Key::Accept, &f).1.title, "Delete it?");
        press(&mut app, Key::Down, &f);
        assert_eq!(app.press(Key::Accept, &f), Some(Order::Delete(1)));
        album.delete(1);
        let f = Facts { album: &album, feed: &feed, now: 0.0 };
        let list = app.show(&f).unwrap();
        assert_eq!((list.rows.len(), list.chosen, list.picture), (2, 1, Which::Kept(2)));
        assert_eq!(app.press(Key::Back, &f), Some(Order::Phone));
        assert_eq!(app.show(&f), None);
    }

    #[test]
    fn the_choice_stays_on_a_post_while_new_ones_come() {
        let (album, mut feed) = (Album::default(), Feed::new(1));
        feed.happened(Topic::Rain, 1.0, "Quay", "");
        feed.step(20.0, "Quay");
        let mut app = App::default();
        app.start(Page::Feed);
        let first = app.show(&Facts { album: &album, feed: &feed, now: 20.0 }).unwrap();
        assert!(first.rows.len() == 1 && first.title == FEED);
        feed.own(21.0, 4, Sight::Chase, "Quay", 200);
        let f = Facts { album: &album, feed: &feed, now: 400.0 };
        let shown = app.show(&f).unwrap();
        assert_eq!((shown.chosen, &shown.note), (1, &first.note));
        press(&mut app, Key::Up, &f);
        let (_, post) = press(&mut app, Key::Accept, &f);
        assert_eq!((post.title.as_str(), post.rows.len(), post.picture), ("You", 4, Which::Post(2)));
        let (_, answer) = press(&mut app, Key::Down, &f);
        assert!(answer.note != post.note && !answer.note.is_empty());
    }
}
