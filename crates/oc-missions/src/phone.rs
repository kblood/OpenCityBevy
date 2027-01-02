//! The phone: contacts who ring, messages, jobs, a cab, and saving. It knows pages and answers; it changes nothing in the world
//! itself but hands out an [`Order`].

use crate::{emergency::Service, mission::Mission, replay, run::HOSPITAL};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub from: String,
    pub text: String,
    pub read: bool,
    /// The mission somebody rang about and nobody answered: choosing the message rings back.
    pub call: Option<String>,
}

/// The newest first, twelve at most.
#[derive(Clone, Debug, Default)]
pub struct Inbox(pub VecDeque<Message>);
impl Inbox {
    const MOST: usize = 12;

    pub fn add(&mut self, from: &str, text: impl Into<String>) {
        let text = text.into();
        if text.is_empty() || self.0.front().is_some_and(|m| m.from == from && m.text == text) {
            return;
        }
        self.0.push_front(Message { from: from.into(), text, read: false, call: None });
        self.0.truncate(Self::MOST);
    }
    /// A call that nobody answered.
    fn missed(&mut self, m: &Mission) {
        self.add(&m.giver, m.about.clone());
        if let Some(first) = self.0.front_mut().filter(|f| f.from == m.giver) {
            first.call = Some(m.id.clone());
        }
    }
    pub fn unread(&self) -> usize {
        self.0.iter().filter(|m| !m.read).count()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Page {
    Home,
    Contacts,
    /// A contact's mission, by id.
    Job(String),
    Work,
    Messages,
    Cab,
    /// The finished missions, by act.
    Again,
    /// Those of one act, by its name.
    Act(String),
    /// The player's own cars, for somebody to bring one.
    Cars,
}

/// What the player chose. The plugin does it.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// Show the way to where this mission starts.
    Take(String),
    /// Stop showing it.
    CallOff,
    Retry,
    Abandon,
    /// End the side work that runs.
    StopWork,
    TaxiShift,
    Service(Service),
    /// The nth race.
    Race(usize),
    /// A cab to the nth destination.
    Cab(usize),
    SendCabAway,
    Save,
    /// Another system's app, by its id.
    App(String),
    /// This finished mission once more.
    PlayAgain(String),
    /// Bring the player's own car with this number.
    Bring(u32),
}

#[derive(Clone, Debug, PartialEq)]
enum Act {
    Open(Page),
    Do(Order),
    RingBack(String),
    Nothing,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// Keeps the choice on the same thing when rows come and go.
    id: String,
    pub text: String,
    pub right: String,
    /// Why it cannot be chosen now.
    pub why: Option<String>,
    /// Asked before it is done.
    ask: Option<String>,
    /// Shown below while the row is chosen.
    pub note: String,
    act: Act,
}
impl Row {
    fn new(text: impl Into<String>, act: Act) -> Row {
        let text = text.into();
        Row { id: text.clone(), text, right: String::new(), why: None, ask: None, note: String::new(), act }
    }
    fn right(self, right: impl Into<String>) -> Row {
        Row { right: right.into(), ..self }
    }
    fn note(self, note: impl Into<String>) -> Row {
        Row { note: note.into(), ..self }
    }
    fn why(self, why: Option<String>) -> Row {
        Row { why, ..self }
    }
    fn ask(self, ask: impl Into<String>) -> Row {
        Row { ask: Some(ask.into()), ..self }
    }
}

/// How a mission that is on stands.
#[derive(Clone, Debug, PartialEq)]
pub enum Running {
    Playing(String),
    Failed(String, String),
}

/// All that the pages show.
#[derive(Default)]
pub struct Facts<'a> {
    pub missions: Option<&'a BTreeMap<String, Mission>>,
    pub done: BTreeMap<String, u32>,
    /// Missions that wait for a place that is not there.
    pub shut: BTreeSet<String>,
    /// The mission whose start the map shows.
    pub tracked: Option<String>,
    pub running: Option<Running>,
    /// Where each mission starts, in words.
    pub where_: BTreeMap<String, String>,
    /// The name of the side work that runs.
    pub work: Option<String>,
    pub races: Vec<(String, i64, i64)>,
    pub services: Vec<(Service, String)>,
    pub wanted: bool,
    pub driving: bool,
    pub cash: i64,
    /// Destinations of a cab, and the price to each.
    pub cab: Vec<(String, i64)>,
    pub cab_called: bool,
    /// Other systems' apps.
    pub apps: Vec<App>,
    /// Under water, in a film, in a menu or a game, or at work for somebody else.
    pub engaged: bool,
    /// Another hint stood on the screen just now.
    pub hinted: bool,
    /// The name of the mission that is played again, also before it begins and after it has ended.
    pub replay: Option<String>,
    /// Why the player cannot leave just now to play one again.
    pub tied: Option<String>,
    /// The player's own cars, and why nobody can bring any of them now.
    pub cars: Vec<Ride>,
    pub no_cars: Option<String>,
}

/// One of the player's own cars.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ride {
    pub id: u32,
    pub name: String,
    /// Where it stands, in words.
    pub right: String,
    /// Why this one cannot be brought.
    pub why: Option<String>,
}

/// A row on the first page that opens another system's app.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct App {
    pub id: String,
    pub name: String,
    pub right: String,
    pub note: String,
    pub why: Option<String>,
}

/// Who brings the player's own cars, and for how much.
pub const VALET: &str = "Ivo Dunnet";
pub const VALET_FEE: i64 = 60;

impl App {
    /// Work that another system gives stands among the jobs.
    fn is_work(&self) -> bool {
        self.id.starts_with("work/")
    }
    fn row(&self) -> Row {
        let row = Row::new(self.name.clone(), Act::Do(Order::App(self.id.clone())));
        row.right(self.right.clone()).note(self.note.clone()).why(self.why.clone())
    }
}

const WANTED: &str = "Not with the police after you. Lose them first.";

impl Facts<'_> {
    /// Why no new job can start now.
    fn busy(&self) -> Option<String> {
        if self.wanted {
            return Some(WANTED.into());
        }
        match (&self.running, &self.work, &self.replay) {
            (Some(Running::Playing(name) | Running::Failed(name, _)), ..) | (None, Some(name), _) | (None, None, Some(name)) => {
                Some(format!("Finish or abandon {name} first."))
            }
            _ => None,
        }
    }
    fn mission(&self, id: &str) -> Option<&Mission> {
        self.missions?.get(id)
    }
    /// Contacts with work, in the order of the files.
    fn open(&self) -> Vec<&Mission> {
        let mut open: Vec<&Mission> = self
            .missions
            .map(|all| {
                all.values()
                    .filter(|m| m.open(&self.done) && !self.shut.contains(&m.id) && !m.in_the_street() && m.asked_by.is_none())
                    .collect()
            })
            .unwrap_or_default();
        // The story before the side stories, and those before what can be done again and again.
        open.sort_by_key(|m| (m.again, m.side.is_some()));
        open
    }

    /// The finished missions that have all their places, by act.
    fn finished(&self) -> Vec<(&'static str, Vec<&Mission>)> {
        let mut acts = self.missions.map(|all| replay::finished(all, &self.done)).unwrap_or_default();
        acts.iter_mut().for_each(|(_, list)| list.retain(|m| !self.shut.contains(&m.id)));
        acts.retain(|(_, list)| !list.is_empty());
        acts
    }

    fn rows(&self, page: &Page, inbox: &Inbox) -> Vec<Row> {
        match page {
            Page::Home => self.home(inbox),
            Page::Contacts => {
                let mut rows: Vec<Row> = self
                    .open()
                    .into_iter()
                    .map(|m| Row {
                        // One contact can have two jobs.
                        id: m.id.clone(),
                        ..Row::new(m.giver.clone(), Act::Open(Page::Job(m.id.clone()))).right(m.name.clone()).note(m.about.clone())
                    })
                    .collect();
                for m in self
                    .missions
                    .into_iter()
                    .flat_map(|all| all.values())
                    .filter(|m| self.done.contains_key(&m.id) && !m.again && m.asked_by.is_none())
                {
                    if !rows.iter().any(|r| r.text == m.giver) {
                        rows.push(Row::new(m.giver.clone(), Act::Nothing).why(Some("We are even. I'll ring when there is work.".into())));
                    }
                }
                if !self.cars.is_empty() {
                    let note = format!("Has your spare keys. Leaves a car of yours at the kerb near you, for ${VALET_FEE}.");
                    rows.push(Row::new(VALET, Act::Open(Page::Cars)).right("Brings your car").note(note));
                }
                rows
            }
            Page::Job(id) => self.mission(id).map(|m| self.job(m)).unwrap_or_default(),
            Page::Work => {
                let busy = self.busy();
                let car = busy.clone().or((!self.driving).then(|| "Sit in a car first.".into()));
                let mut rows = vec![
                    Row::new("Taxi shift", Act::Do(Order::TaxiShift))
                        .why(car)
                        .note("Pick up whoever waves. Quick and clean rides are tipped."),
                ];
                rows.extend(self.services.iter().map(|(service, name)| {
                    let note = if *service == Service::Medic { "Bring people to the hospital in time." } else { "Hose down burning cars." };
                    Row::new(name.clone(), Act::Do(Order::Service(*service))).why(busy.clone()).note(note)
                }));
                rows.extend(self.races.iter().enumerate().map(|(n, (name, fee, prize))| {
                    let why = busy.clone().or((self.cash < *fee).then(|| format!("The fee is ${fee}. Come back with money.")));
                    let note = format!("Street race. ${fee} to enter. The winner takes ${prize}.");
                    Row::new(name.clone(), Act::Do(Order::Race(n))).right(format!("${prize}")).why(why).note(note)
                }));
                rows.extend(self.apps.iter().filter(|a| a.is_work()).map(|a| Row { why: a.why.clone().or(busy.clone()), ..a.row() }));
                rows
            }
            Page::Messages => {
                let open = self.open();
                let message = |(n, m): (usize, &Message)| {
                    let call = m.call.as_ref().filter(|id| open.iter().any(|o| o.id == **id));
                    let act = call.map_or(Act::Nothing, |id| Act::RingBack(id.clone()));
                    let right = if call.is_some() { "Ring back" } else { "" };
                    Row { id: format!("{}{n}", inbox.0.len()), ..Row::new(m.from.clone(), act).right(right).note(m.text.clone()) }
                };
                inbox.0.iter().enumerate().map(message).collect()
            }
            Page::Cab => {
                let row = |(n, (name, price)): (usize, &(String, i64))| {
                    let why = if self.wanted {
                        Some("No driver stops for somebody the police are after.".into())
                    } else {
                        (self.cash < *price).then(|| "You cannot pay for that.".into())
                    };
                    Row::new(name.clone(), Act::Do(Order::Cab(n))).right(format!("${price}")).why(why)
                };
                self.cab.iter().enumerate().map(row).collect()
            }
            Page::Again => {
                let row = |(act, list): (&'static str, Vec<&Mission>)| {
                    Row::new(act, Act::Open(Page::Act(act.into()))).right(list.len().to_string()).note("Play one of them again.")
                };
                self.finished().into_iter().map(row).collect()
            }
            Page::Act(name) => {
                let why = self.busy().or(self.tied.clone());
                let row = |m: &Mission| Row {
                    id: m.id.clone(),
                    ..Row::new(m.name.clone(), Act::Do(Order::PlayAgain(m.id.clone())))
                        .right(m.first_name())
                        .note(m.about.clone())
                        .why(why.clone())
                        .ask(format!("Play {} again? It pays nothing, and afterwards you are back here with what you have now.", m.name))
                };
                self.finished().into_iter().filter(|(act, _)| act == name).flat_map(|(_, list)| list).map(row).collect()
            }
            Page::Cars => {
                let poor = (self.cash < VALET_FEE).then(|| format!("That is ${VALET_FEE}, and you do not have it."));
                let row = |c: &Ride| {
                    let any = if self.wanted { Some(WANTED.into()) } else { self.no_cars.clone().or(poor.clone()) };
                    Row {
                        id: format!("{} {}", c.id, c.name),
                        ..Row::new(c.name.clone(), Act::Do(Order::Bring(c.id)))
                            .right(c.right.clone())
                            .note(format!("At the kerb near you, for ${VALET_FEE}."))
                            .why(c.why.clone().or(any))
                    }
                };
                self.cars.iter().map(row).collect()
            }
        }
    }

    fn home(&self, inbox: &Inbox) -> Vec<Row> {
        let mut rows = Vec::new();
        match &self.running {
            Some(Running::Playing(name)) => {
                let (text, ask) = match self.replay {
                    Some(_) => ("Leave the mission", format!("Leave {name}? You go back to where you were.")),
                    None => ("Abandon mission", format!("Abandon {name}? It pays nothing.")),
                };
                rows.push(Row::new(text, Act::Do(Order::Abandon)).right(name.clone()).ask(ask));
            }
            Some(Running::Failed(name, why)) => {
                rows.push(Row::new("Try again", Act::Do(Order::Retry)).right(name.clone()).note(why.clone()));
                rows.push(Row::new("Let it go", Act::Do(Order::Abandon)));
            }
            None => rows.extend(self.replay.iter().map(|name| Row::new("Go back now", Act::Do(Order::Abandon)).right(name.clone()))),
        }
        if let Some(name) = &self.work {
            rows.push(Row::new("End the work", Act::Do(Order::StopWork)).right(name.clone()));
        }
        let new = inbox.unread();
        rows.push(Row::new("Contacts", Act::Open(Page::Contacts)).right(how_many(self.open().len())));
        rows.push(Row::new("Jobs", Act::Open(Page::Work)));
        rows.push(Row::new("Messages", Act::Open(Page::Messages)).right(if new > 0 { format!("{new} new") } else { String::new() }));
        rows.push(if self.cab_called {
            Row::new("Send the taxi away", Act::Do(Order::SendCabAway))
        } else {
            Row::new("Call a taxi", Act::Open(Page::Cab))
        });
        let finished: usize = self.finished().iter().map(|(_, list)| list.len()).sum();
        if finished > 0 {
            rows.push(Row::new("Play again", Act::Open(Page::Again)).right(finished.to_string()).note("Missions you have finished."));
        }
        rows.extend(self.apps.iter().filter(|a| !a.is_work()).map(App::row));
        let why = if self.wanted {
            Some("Not while the police are after you.")
        } else if self.running.is_some() || self.work.is_some() || self.replay.is_some() {
            Some("Not in the middle of a job.")
        } else {
            None
        };
        rows.push(Row::new("Quick save", Act::Do(Order::Save)).why(why.map(Into::into)));
        rows
    }

    fn job(&self, m: &Mission) -> Vec<Row> {
        let pay = format!("${}", m.pay(self.done.get(&m.id).copied().unwrap_or(0)));
        if self.tracked.as_ref() == Some(&m.id) {
            let note = format!("Come and find me: {}. The way is on your map.", self.where_.get(&m.id).map_or("", String::as_str));
            return vec![Row::new("Call it off", Act::Do(Order::CallOff)).right(pay).note(note)];
        }
        vec![Row::new("Take the job", Act::Do(Order::Take(m.id.clone()))).right(pay).why(self.busy()).note(m.about.clone())]
    }
}

/// The first page has its icons in so many columns, as the HUD draws them (`oc-hud/src/handset.rs`).
const COLUMNS: usize = 3;

/// Keys the phone answers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
}

/// A call that comes in.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub id: String,
    pub from: String,
    left: f32,
}

#[derive(Default)]
pub struct Phone {
    pub open: bool,
    pub inbox: Inbox,
    pub call: Option<Call>,
    /// Who hung up because nobody answered, until somebody has told the player.
    pub missed: Option<String>,
    /// What is said on the phone when the player rings back, until somebody has spoken it.
    pub said: Vec<(String, String)>,
    /// The pages that are open, each with the id of its chosen row.
    pages: Vec<(Page, String)>,
    shown: usize,
    question: Option<(String, Order)>,
    refused: String,
    rang: Vec<String>,
    quiet: f32,
    /// Seconds without a hint, and since the player had their hands full.
    calm: f32,
    /// So long somebody waits already only because of hints.
    put_off: f32,
}

/// What the HUD draws.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Screen {
    pub title: String,
    /// Text, right side, greyed.
    pub rows: Vec<(String, String, bool)>,
    pub chosen: usize,
    pub note: String,
}

pub const RING_SECONDS: f32 = 10.0;
/// Between two calls, and before the first one.
const QUIET: f32 = 25.0;
/// So long nothing else is on before it rings.
const CALM: f32 = 4.0;
/// Nobody waits longer than this for the hints of a busy street to end.
const PATIENCE: f32 = 60.0;

impl Phone {
    /// Whoever has new work rings when nothing else is going on. Returns true at the start of a call. One that rings when the player
    /// gets busy is not missed: it comes again as soon as they are free.
    pub fn ring(&mut self, facts: &Facts, dt: f32) -> bool {
        let busy = facts.busy().is_some();
        if busy || facts.engaged {
            self.calm = 0.0;
            if let Some(call) = self.call.take() {
                self.rang.retain(|id| *id != call.id);
                self.quiet = QUIET;
            }
            if !busy && !self.open && facts.tracked.is_none() {
                self.quiet += dt;
            }
            return false;
        }
        if let Some(call) = &mut self.call {
            call.left -= dt;
            if call.left <= 0.0 {
                if let Some(m) = facts.mission(&call.id) {
                    self.inbox.missed(m);
                    self.missed = Some(m.giver.clone());
                }
                self.call = None;
            }
            return false;
        }
        if self.open || facts.tracked.is_some() {
            return false;
        }
        self.quiet += dt;
        self.calm = if facts.hinted && self.put_off < PATIENCE { 0.0 } else { self.calm + dt };
        if self.quiet < QUIET {
            return false;
        }
        let Some(next) = facts.open().into_iter().find(|m| !self.rang.contains(&m.id)) else { return false };
        if self.calm < CALM {
            self.put_off += dt;
            return false;
        }
        (self.quiet, self.put_off) = (0.0, 0.0);
        self.rang.push(next.id.clone());
        self.call = Some(Call { id: next.id.clone(), from: next.giver.clone(), left: RING_SECONDS });
        true
    }

    /// Opens the phone; a call that comes in is answered. Returns who speaks and what they say.
    pub fn take_out(&mut self, facts: &Facts) -> Vec<(String, String)> {
        self.open = true;
        self.pages = vec![(Page::Home, String::new())];
        self.question = None;
        self.refused.clear();
        let Some(call) = self.call.take() else { return Vec::new() };
        let Some(mission) = facts.mission(&call.id) else { return Vec::new() };
        self.pages.push((Page::Job(call.id), String::new()));
        Self::talk(mission)
    }

    fn talk(mission: &Mission) -> Vec<(String, String)> {
        let talk: Vec<_> = mission.call.iter().filter_map(|l| l.split_once(": ")).map(|(who, text)| (who.into(), text.into())).collect();
        if talk.is_empty() { vec![(mission.first_name().into(), mission.about.clone())] } else { talk }
    }

    pub fn put_away(&mut self) {
        self.open = false;
        self.question = None;
        self.pages.clear();
    }

    /// Forget calls and messages, for a loaded game.
    pub fn reset(&mut self) {
        *self = Phone::default();
    }

    fn row(rows: &[Row], id: &str) -> usize {
        rows.iter().position(|r| r.id == id).unwrap_or(0)
    }

    pub fn key(&mut self, key: Key, facts: &Facts) -> Option<Order> {
        self.refused.clear();
        let (page, id) = self.pages.last().cloned()?;
        if let Some((_, order)) = self.question.take() {
            return (key == Key::Accept).then_some(order);
        }
        let rows = facts.rows(&page, &self.inbox);
        let at = Self::row(&rows, &id);
        match key {
            Key::Up | Key::Down | Key::Left | Key::Right => {
                let n = rows.len();
                let across = if page == Page::Home { COLUMNS } else { 1 };
                if n > 0 {
                    let next = match key {
                        Key::Right => (at + 1) % n,
                        Key::Left => (at + n - 1) % n,
                        // Off the lower end to the top of the same column, and the other way round.
                        Key::Down if at + across < n => at + across,
                        Key::Down if at / across < (n - 1) / across => n - 1,
                        Key::Down => at % across,
                        _ if at >= across => at - across,
                        _ => ((n - 1) / across * across + at).min(n - 1),
                    };
                    self.choose(&rows[next].id);
                }
            }
            Key::Back => {
                self.pages.pop();
                self.open = !self.pages.is_empty();
            }
            Key::Accept => {
                let row = rows.get(at)?;
                self.choose(&row.id);
                if let Some(why) = &row.why {
                    self.refused = why.clone();
                    return None;
                }
                match &row.act {
                    Act::Open(next) => self.pages.push((next.clone(), String::new())),
                    Act::Do(order) => match &row.ask {
                        Some(ask) => self.question = Some((ask.clone(), order.clone())),
                        None => return Some(order.clone()),
                    },
                    Act::RingBack(id) => {
                        self.said = facts.mission(id).map(Self::talk).unwrap_or_default();
                        self.pages.push((Page::Job(id.clone()), String::new()));
                    }
                    Act::Nothing => {}
                }
            }
        }
        None
    }

    /// Chooses the row with this text on the page that is shown, such as an app the player comes back from.
    pub fn point(&mut self, text: &str) {
        self.choose(text);
    }

    /// Points at a row of the current screen with the mouse.
    pub fn point_row(&mut self, n: usize, facts: &Facts) {
        if n == self.shown {
            return;
        }
        if let Some((page, _)) = self.pages.last()
            && let Some(row) = facts.rows(page, &self.inbox).get(n)
        {
            self.choose(&row.id);
            self.question = None;
            self.refused.clear();
        }
    }

    fn choose(&mut self, id: &str) {
        if let Some(page) = self.pages.last_mut() {
            page.1 = id.into();
        }
    }

    pub fn screen(&mut self, facts: &Facts) -> Screen {
        let Some((page, id)) = self.pages.last().cloned() else { return Screen::default() };
        let rows = facts.rows(&page, &self.inbox);
        let chosen = Self::row(&rows, &id);
        self.shown = chosen;
        // A question about something that is no longer possible is not asked any more.
        if self.question.is_some() && rows.get(chosen).is_none_or(|r| r.ask.is_none() || r.why.is_some()) {
            self.question = None;
        }
        if page == Page::Messages {
            for m in &mut self.inbox.0 {
                m.read = true;
            }
        }
        let title = match &page {
            Page::Home => "Phone".into(),
            Page::Contacts => "Contacts".into(),
            Page::Job(id) => facts.mission(id).map(|m| format!("{} - {}", m.first_name(), m.name)).unwrap_or_default(),
            Page::Work => "Jobs".into(),
            Page::Messages => "Messages".into(),
            Page::Cab => "Call a taxi to".into(),
            Page::Again => "Play again".into(),
            Page::Act(name) => name.clone(),
            Page::Cars => format!("{VALET} - bring me"),
        };
        let note = match (&self.question, self.refused.is_empty(), rows.get(chosen)) {
            (Some((ask, _)), ..) => format!("{ask} {{accept}}: yes  {{cancel}}: no"),
            (None, false, _) => self.refused.clone(),
            (None, true, Some(row)) => row.note.clone(),
            (None, true, None) => "Nothing here.".into(),
        };
        Screen { title, rows: rows.into_iter().map(|r| (r.text, r.right, r.why.is_some())).collect(), chosen, note }
    }
}

/// How many missions wait with the contacts; the bare number would be that of the contacts.
fn how_many(open: usize) -> String {
    match open {
        0 => String::new(),
        1 => "1 mission".into(),
        n => format!("{n} missions"),
    }
}

/// What the giver writes when it is over.
pub fn thanks(m: &Mission, pay: i64) -> String {
    // What was laid out for a preparation can be more than it pays.
    let sum = if pay < 0 { format!("${} from you", -pay) } else { format!("${pay}") };
    match (m.thanks.is_empty(), m.again) {
        (false, _) => m.thanks.replace("$n", &sum),
        (true, true) => format!("Good work. ${pay} is yours, and there is always another one."),
        (true, false) => format!("Good work. ${pay} is yours. We are even."),
    }
}
pub const WALKED_AWAY: &str = "You walked away. The job is still here if you want it.";
pub fn sorry(why: &str) -> &'static str {
    if why == HOSPITAL { "I heard. Get well. The job waits." } else { "That went wrong. Try again when you are ready." }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn missions() -> BTreeMap<String, Mission> {
        let one = |id: &str, giver: &str, after: &str| {
            let text = format!(
                r#"{{"id":"{id}","name":"The {id}","giver":"{giver}","giver_seed":1,"about":"Work for {id}.","pays":100,"after":[{after}],
                "start":[0,0],"goals":[{{"goal":"go","to":[9,9],"text":"Go."}}]}}"#
            );
            (id.to_string(), Mission::parse(&text).unwrap())
        };
        BTreeMap::from([one("a", "Ada Bell", ""), one("b", "Bo Reed", "\"a\"")])
    }

    #[test]
    fn the_icons_are_gone_through_in_columns() {
        let all = missions();
        let facts = Facts { missions: Some(&all), ..Facts::default() };
        let mut phone = Phone::default();
        phone.take_out(&facts);
        let n = phone.screen(&facts).rows.len();
        assert_eq!(n, 5, "contacts, jobs, messages; taxi, save");
        let mut press = |key| {
            phone.key(key, &facts);
            phone.screen(&facts).chosen
        };
        assert_eq!([Key::Right, Key::Down, Key::Down, Key::Up, Key::Left].map(&mut press), [1, 4, 1, 4, 3]);
        assert_eq!([Key::Up, Key::Left, Key::Right, Key::Right, Key::Right].map(&mut press), [0, 4, 0, 1, 2]);
        // Under the last column there is nothing: to the last one.
        assert_eq!(press(Key::Down), 4);
    }

    #[test]
    fn every_app_on_the_first_page_is_reached_with_9_12_and_15_apps() {
        let all = missions();
        for n in [9, 12, 15] {
            let apps: Vec<App> = (0..n).map(|i| App { id: format!("app{i}"), name: format!("App {i}"), ..App::default() }).collect();
            let facts = Facts { missions: Some(&all), apps, ..Facts::default() };
            let mut phone = Phone::default();
            phone.take_out(&facts);
            let total = phone.screen(&facts).rows.len();
            assert_eq!(total, 5 + n, "the five own rows and the apps, with {n} apps");
            // Along the row, and down and up the columns, every row is chosen at some time.
            let mut across = std::collections::BTreeSet::new();
            let mut down = std::collections::BTreeSet::new();
            for _ in 0..total {
                phone.key(Key::Right, &facts);
                across.insert(phone.screen(&facts).chosen);
            }
            phone.put_away();
            phone.take_out(&facts);
            // Down goes round the column it is in, so each column is walked from every row: across, then down.
            for _ in 0..total {
                phone.key(Key::Right, &facts);
                down.insert(phone.screen(&facts).chosen);
                for _ in 0..total {
                    phone.key(Key::Down, &facts);
                    down.insert(phone.screen(&facts).chosen);
                }
            }
            assert_eq!([across.len(), down.len()], [total, total], "every row with {n} apps");
            // And each app by its name, from wherever the phone has chosen.
            for app in &facts.apps {
                phone.point(&app.name);
                let shown = phone.screen(&facts);
                assert_eq!(shown.rows[shown.chosen].0, app.name, "{} with {n} apps", app.name);
            }
            // With the mouse, every row of the screen is pointed at by its number, from wherever the phone is.
            for row in 0..total {
                phone.point_row(row, &facts);
                assert_eq!(phone.screen(&facts).chosen, row, "the mouse reaches row {row} with {n} apps");
            }
            // The mouse reaches each app by its name too, the last one included.
            for app in &facts.apps {
                let row = phone.screen(&facts).rows.iter().position(|r| r.0 == app.name).expect("the app is on the page");
                phone.point_row(row, &facts);
                let shown = phone.screen(&facts);
                assert_eq!(shown.rows[shown.chosen].0, app.name, "the mouse reaches {} with {n} apps", app.name);
            }
        }
    }

    #[test]
    fn a_contact_rings_and_the_job_is_taken_from_the_call() {
        let all = missions();
        let mut facts = Facts { missions: Some(&all), ..Facts::default() };
        let mut phone = Phone::default();
        assert!(!phone.ring(&facts, 20.0));
        assert!(phone.ring(&facts, 10.0));
        assert_eq!(phone.take_out(&facts), [("Ada".into(), "Work for a.".into())]);
        assert_eq!(phone.screen(&facts).title, "Ada - The a");
        facts.wanted = true;
        assert_eq!(phone.key(Key::Accept, &facts), None);
        assert_eq!(phone.screen(&facts).note, WANTED);
        facts.wanted = false;
        assert_eq!(phone.key(Key::Accept, &facts), Some(Order::Take("a".into())));
        phone.put_away();
        // Nobody rings twice for the same job, and the next contact only after the first is done.
        assert!(!phone.ring(&facts, 60.0));
        facts.done.insert("a".into(), 1);
        assert!(phone.ring(&facts, 1.0));
        assert!(!phone.ring(&facts, RING_SECONDS + 1.0) && phone.call.is_none());
        assert_eq!((phone.inbox.unread(), phone.inbox.0[0].from.as_str()), (1, "Bo Reed"), "a missed call leaves a message");
    }

    /// So many seconds until somebody rings, half a second at a time.
    fn rings_after(phone: &mut Phone, facts: &Facts) -> Option<f32> {
        (1..=400).find(|_| phone.ring(facts, 0.5)).map(|n| n as f32 * 0.5)
    }

    #[test]
    fn nobody_rings_who_has_no_hand_free_and_the_call_comes_once_they_have() {
        let all = missions();
        let free = || Facts { missions: Some(&all), ..Facts::default() };
        let taken = [
            ("under water, in a film or at work for others", Facts { engaged: true, ..free() }),
            ("wanted", Facts { wanted: true, ..free() }),
            ("in a mission", Facts { running: Some(Running::Playing("The b".into())), ..free() }),
            ("at work", Facts { work: Some("Taxi shift".into()), ..free() }),
        ];
        for (why, taken) in taken {
            let mut phone = Phone::default();
            assert!(!phone.ring(&free(), QUIET - 1.0));
            assert_eq!(rings_after(&mut phone, &taken), None, "{why}");
            assert_eq!(rings_after(&mut phone, &free()), Some(CALM), "{why}: free again");
            // It rang, and they got busy before they could answer.
            assert!(!phone.ring(&free(), 3.0) && !phone.ring(&taken, 0.5));
            assert!(phone.call.is_none() && phone.missed.is_none() && phone.inbox.0.is_empty(), "{why}: not missed");
            assert_eq!(rings_after(&mut phone, &free()), Some(CALM), "{why}: once more");
            assert_eq!(phone.call.as_ref().map(|c| (c.id.as_str(), c.left)), Some(("a", RING_SECONDS)), "{why}: in full");
        }
    }

    #[test]
    fn a_call_waits_for_other_hints_but_not_for_ever() {
        let all = missions();
        let free = Facts { missions: Some(&all), ..Facts::default() };
        let hinted = Facts { missions: Some(&all), hinted: true, ..Facts::default() };
        let mut phone = Phone::default();
        assert!((0..40).all(|_| !phone.ring(&hinted, 1.0)));
        assert_eq!(rings_after(&mut phone, &free), Some(CALM));
        // Somebody rides all day, and the hint of the horse stands there all day.
        let after = rings_after(&mut Phone::default(), &hinted).expect("a story call never gets stuck");
        assert!(after > PATIENCE && after < QUIET + PATIENCE + CALM + 1.0, "{after}");
    }

    #[test]
    fn work_that_others_give_stands_among_the_jobs() {
        let app = |id: &str, name: &str| App { id: id.into(), name: name.into(), ..App::default() };
        let mut facts = Facts { apps: vec![app("camera", "Camera"), app("work/bus", "Bus driver")], ..Facts::default() };
        let has = |facts: &Facts, page, name: &str| facts.rows(&page, &Inbox::default()).iter().any(|r| r.text == name && r.why.is_none());
        assert!(has(&facts, Page::Home, "Camera") && !has(&facts, Page::Home, "Bus driver"));
        assert!(has(&facts, Page::Work, "Bus driver") && !has(&facts, Page::Work, "Camera"));
        facts.wanted = true;
        assert!(!has(&facts, Page::Work, "Bus driver"), "not with the police about");
    }

    #[test]
    fn a_missed_call_is_rung_back_from_the_messages() {
        let all = missions();
        let mut facts = Facts { missions: Some(&all), ..Facts::default() };
        let mut phone = Phone::default();
        assert!(phone.ring(&facts, 30.0));
        assert!((1..10).all(|_| !phone.ring(&facts, 1.0) && phone.call.is_some()));
        assert!(!phone.ring(&facts, 1.0) && phone.call.is_none(), "ten seconds");
        assert_eq!(phone.missed.take().as_deref(), Some("Ada Bell"));
        assert_eq!(rings_after(&mut phone, &facts), None, "nobody rings twice");

        let messages = [Key::Right, Key::Right, Key::Accept];
        assert!(phone.take_out(&facts).is_empty());
        messages.iter().for_each(|k| _ = phone.key(*k, &facts));
        assert_eq!(phone.screen(&facts).rows, [("Ada Bell".into(), "Ring back".into(), false)]);
        assert_eq!(phone.key(Key::Accept, &facts), None);
        assert_eq!(phone.said, [("Ada".into(), "Work for a.".into())]);
        assert_eq!(phone.screen(&facts).title, "Ada - The a");
        assert_eq!(phone.key(Key::Accept, &facts), Some(Order::Take("a".into())));

        // Once the job is done there is nobody to ring back.
        facts.done.insert("a".into(), 1);
        phone.put_away();
        phone.take_out(&facts);
        messages.iter().for_each(|k| _ = phone.key(*k, &facts));
        assert_eq!(phone.screen(&facts).rows, [("Ada Bell".into(), String::new(), false)]);
    }

    #[test]
    fn a_preparation_that_cost_more_than_it_pays_is_told_as_that() {
        let mut m = missions()["a"].clone();
        m.thanks = "$n. Bye.".into();
        assert_eq!([thanks(&m, 90), thanks(&m, -260)], ["$90. Bye.", "$260 from you. Bye."]);
    }

    #[test]
    fn both_jobs_of_one_contact_can_be_chosen() {
        let mut all = missions();
        let mut other = all["a"].clone();
        (other.id, other.name) = ("c".into(), "The c".into());
        all.insert("c".into(), other);
        let facts = Facts { missions: Some(&all), ..Facts::default() };
        let mut phone = Phone::default();
        phone.take_out(&facts);
        phone.key(Key::Accept, &facts);
        assert_eq!((phone.screen(&facts).title.as_str(), phone.screen(&facts).rows.len()), ("Contacts", 2));
        phone.key(Key::Down, &facts);
        assert_eq!(phone.screen(&facts).chosen, 1);
        phone.key(Key::Accept, &facts);
        assert_eq!(phone.key(Key::Accept, &facts), Some(Order::Take("c".into())));
    }

    #[test]
    fn abandoning_is_asked_first_and_back_leads_home() {
        let all = missions();
        let mut facts = Facts { missions: Some(&all), running: Some(Running::Playing("The a".into())), ..Facts::default() };
        let mut phone = Phone::default();
        phone.take_out(&facts);
        assert_eq!(phone.key(Key::Accept, &facts), None);
        assert!(phone.screen(&facts).note.starts_with("Abandon The a?"));
        assert_eq!(phone.key(Key::Back, &facts), None);
        phone.key(Key::Accept, &facts);
        assert_eq!(phone.key(Key::Accept, &facts), Some(Order::Abandon));
        // The mission ends while the question stands: no answer can abandon the next one.
        phone.key(Key::Accept, &facts);
        facts.running = None;
        phone.screen(&facts);
        phone.key(Key::Accept, &facts);
        assert_eq!(phone.screen(&facts).title, "Contacts");
        phone.key(Key::Back, &facts);
        assert_eq!(phone.screen(&facts).title, "Phone");
        assert_eq!(phone.screen(&facts).chosen, 0);
        phone.key(Key::Left, &facts);
        assert_eq!(phone.key(Key::Accept, &facts), Some(Order::Save), "left of the first icon is the last");
        phone.key(Key::Back, &facts);
        assert!(!phone.open);
    }

    #[test]
    fn a_finished_mission_is_chosen_by_its_act_and_asked_first() {
        let all = missions();
        let mut facts = Facts { missions: Some(&all), ..Facts::default() };
        let mut phone = Phone::default();
        phone.take_out(&facts);
        let rows = |phone: &mut Phone, facts: &Facts| phone.screen(facts).rows.into_iter().map(|r| r.0).collect::<Vec<_>>();
        assert!(!rows(&mut phone, &facts).contains(&"Play again".to_string()), "nothing is finished");
        facts.done.insert("a".into(), 1);
        assert_eq!(rows(&mut phone, &facts), ["Contacts", "Jobs", "Messages", "Call a taxi", "Play again", "Quick save"]);
        [Key::Left, Key::Left, Key::Accept].iter().for_each(|k| _ = phone.key(*k, &facts));
        assert_eq!(phone.screen(&facts).rows, [(replay::SIDE.into(), "1".into(), false)]);
        phone.key(Key::Accept, &facts);
        let screen = phone.screen(&facts);
        assert_eq!((screen.title.as_str(), screen.rows), (replay::SIDE, vec![("The a".into(), "Ada".into(), false)]));
        // Not now.
        facts.tied = Some("Get out first.".into());
        assert_eq!((phone.key(Key::Accept, &facts), phone.screen(&facts).note.as_str()), (None, "Get out first."));
        facts.wanted = true;
        assert_eq!((phone.key(Key::Accept, &facts), phone.screen(&facts).note.as_str()), (None, WANTED));
        (facts.tied, facts.wanted) = (None, false);
        // Asked, taken back, and asked again.
        assert_eq!(phone.key(Key::Accept, &facts), None);
        assert!(phone.screen(&facts).note.starts_with("Play The a again? It pays nothing"));
        assert_eq!((phone.key(Key::Back, &facts), phone.key(Key::Accept, &facts)), (None, None));
        assert_eq!(phone.key(Key::Accept, &facts), Some(Order::PlayAgain("a".into())));
    }

    #[test]
    fn a_mission_that_is_played_again_can_be_left_at_any_time() {
        let all = missions();
        let mut facts = Facts { missions: Some(&all), replay: Some("The a".into()), ..Facts::default() };
        facts.done.insert("a".into(), 1);
        let mut phone = Phone::default();
        assert!((0..100).all(|_| !phone.ring(&facts, 1.0)), "nobody rings");
        // Before it begins, and after it is passed.
        phone.take_out(&facts);
        let screen = phone.screen(&facts);
        assert_eq!(screen.rows[0], ("Go back now".into(), "The a".into(), false));
        assert_eq!(screen.rows.last(), Some(&("Quick save".into(), String::new(), true)));
        assert_eq!(phone.key(Key::Accept, &facts), Some(Order::Abandon));
        // In the middle of it.
        facts.running = Some(Running::Playing("The a".into()));
        phone.take_out(&facts);
        assert_eq!(phone.key(Key::Accept, &facts), None);
        let screen = phone.screen(&facts);
        assert_eq!((screen.rows[0].0.as_str(), screen.note.starts_with("Leave The a?")), ("Leave the mission", true));
        assert_eq!(phone.key(Key::Accept, &facts), Some(Order::Abandon));
        // After it was lost.
        facts.running = Some(Running::Failed("The a".into(), "It went wrong.".into()));
        phone.take_out(&facts);
        phone.key(Key::Right, &facts);
        assert_eq!(phone.key(Key::Accept, &facts), Some(Order::Abandon));
    }

    #[test]
    fn a_contact_brings_a_car_or_says_why_not() {
        let all = missions();
        let mut facts = Facts { missions: Some(&all), cash: 100, ..Facts::default() };
        let mut phone = Phone::default();
        phone.take_out(&facts);
        phone.key(Key::Accept, &facts);
        assert_eq!(phone.screen(&facts).rows.len(), 1, "who has no car needs nobody to bring it");
        let ride =
            |id, name: &str, right: &str, why: Option<&str>| Ride { id, name: name.into(), right: right.into(), why: why.map(Into::into) };
        facts.cars = vec![ride(3, "Mote Hatch", "Downtown", None), ride(0, "Skarv GT", "Wrecked", Some("It is a wreck."))];
        assert_eq!(phone.screen(&facts).rows[1], (VALET.into(), "Brings your car".into(), false));
        [Key::Down, Key::Accept].iter().for_each(|k| _ = phone.key(*k, &facts));
        let screen = phone.screen(&facts);
        assert_eq!(screen.title, "Ivo Dunnet - bring me");
        assert_eq!(screen.rows, [("Mote Hatch".into(), "Downtown".into(), false), ("Skarv GT".into(), "Wrecked".into(), true)]);
        assert_eq!(phone.key(Key::Accept, &facts), Some(Order::Bring(3)));

        let mut refused = |facts: &Facts, why: &str| {
            assert_eq!((phone.key(Key::Accept, facts), phone.screen(facts).note.as_str()), (None, why));
        };
        facts.cash = VALET_FEE - 1;
        refused(&facts, "That is $60, and you do not have it.");
        facts.no_cars = Some("No road goes there.".into());
        refused(&facts, "No road goes there.");
        facts.wanted = true;
        refused(&facts, WANTED);
        phone.key(Key::Down, &facts);
        assert_eq!((phone.key(Key::Accept, &facts), phone.screen(&facts).note.as_str()), (None, "It is a wreck."));
    }

    #[test]
    fn the_inbox_keeps_twelve_and_no_repeats() {
        let mut inbox = Inbox::default();
        inbox.add("A", "x");
        inbox.add("A", "x");
        inbox.add("A", "");
        assert_eq!(inbox.0.len(), 1);
        (0..20).for_each(|n| inbox.add("A", n.to_string()));
        assert_eq!((inbox.0.len(), inbox.0[0].text.as_str()), (12, "19"));
    }
}
