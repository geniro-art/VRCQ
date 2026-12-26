//! Avatar, friend and world lists of the linked VRChat account.
//!
//! Lists load only while their page is open. Notifications are the exception,
//! because the tab shows how many are waiting. HTTP never runs on the OSC
//! worker, and there is at most one list or action request at a time.
mod client;
mod data;
#[cfg(test)]
mod tests;

#[cfg(any(windows, test))]
use crate::hot_reload::pipeline::Feed;
use crate::{
    hot_reload::api::{API, Error, agent},
    model::Res,
};
use client::Client;
use serde_json::{Map, Value, json};
use std::{
    collections::{HashMap, VecDeque},
    sync::mpsc::{Receiver, TryRecvError, sync_channel},
    thread,
    time::{Duration, Instant},
};

// VRChat asks clients to cache. Events mark a list as changed long before this.
const KEEP: Duration = Duration::from_secs(1800);
const KEEP_LIVE: Duration = Duration::from_secs(600);
// Friends in a busy group change worlds constantly.
const FRIEND_GAP: Duration = Duration::from_secs(60);
const GAP: Duration = Duration::from_secs(10);
const OPEN: Duration = Duration::from_secs(3);
const PICTURES: usize = 400;
const PICTURE_BATCH: usize = 6;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum Kind {
    Mine,
    Favorites,
    Me,
    Friends,
    Notifications,
    Recent,
    Saved,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Mine => "mine",
            Self::Favorites => "favorites",
            Self::Me => "me",
            Self::Friends => "friends",
            Self::Notifications => "notifications",
            Self::Recent => "recent",
            Self::Saved => "saved",
        }
    }
    fn keep(self) -> Duration {
        match self {
            Self::Mine | Self::Favorites | Self::Saved => KEEP,
            _ => KEEP_LIVE,
        }
    }
    fn gap(self) -> Duration {
        if self == Self::Friends {
            FRIEND_GAP
        } else {
            GAP
        }
    }
}

/// The lists of one or more pages, separated by commas. A wide window shows
/// several pages side by side.
fn kinds(pages: &str) -> Vec<Kind> {
    pages
        .split(',')
        .take(4)
        .flat_map(|name| match name {
            "wardrobe" => &[Kind::Mine, Kind::Favorites][..],
            "friends" => &[Kind::Notifications, Kind::Friends],
            "user" => &[Kind::Me],
            "worlds" => &[Kind::Recent, Kind::Saved],
            _ => &[],
        })
        .copied()
        .collect()
}

/// Something the user pressed. Nothing here ever happens by itself.
#[derive(Clone, Debug, PartialEq)]
enum Act {
    Accept(String),
    Dismiss(String),
    Join(String),
    Invite(String),
    RequestInvite(String),
    /// Only the fields that were edited, under VRChat's names.
    Profile(Map<String, Value>),
    Open {
        world: String,
        access: String,
        region: String,
    },
}

impl Act {
    fn parse(v: &Value) -> Option<Self> {
        let text = |key: &str| v[key].as_str().unwrap_or_default().to_owned();
        let one_of =
            |key: &str, all: &[&str]| Some(text(key)).filter(|s| all.contains(&s.as_str()));
        let id = Some(text("target")).filter(|s| data::id(s));
        Some(match v["action"].as_str()? {
            "accept" => Self::Accept(id?),
            "dismiss" => Self::Dismiss(id?),
            "invite" => Self::Invite(id?),
            "requestInvite" => Self::RequestInvite(id?),
            "join" => Self::Join(Some(text("location")).filter(|s| data::location(s))?),
            "profile" => Self::Profile(data::profile(v)?),
            "open" => Self::Open {
                world: Some(text("world")).filter(|s| data::world(s))?,
                access: one_of(
                    "access",
                    &["public", "hidden", "friends", "private+", "private"],
                )?,
                region: one_of("region", &["jp", "us", "use", "eu"])?,
            },
            _ => return None,
        })
    }
}

#[derive(Default)]
struct List {
    items: Option<Value>,
    asked: Option<Instant>,
    stale: bool,
}

enum Task {
    List(Kind),
    Act(Act),
}
type Names = HashMap<String, String>;
type Done = Result<(Value, Names), Error>;
type Pictures = Vec<(String, Result<String, Error>)>;

#[derive(Default)]
pub(crate) struct Cloud {
    client: Option<Client>,
    lists: HashMap<Kind, List>,
    worlds: Names,
    revision: u64,
    page: Option<(String, Instant)>,
    waiting: Option<Act>,
    job: Option<(Task, Receiver<Done>)>,
    // The outcome of the last action. The number tells two of them apart.
    outcome: Option<(u64, Act, Option<Error>)>,
    pictures: HashMap<String, String>,
    order: VecDeque<String>,
    wanted: Vec<String>,
    picture_job: Option<Receiver<Pictures>>,
    picture_after: Option<Instant>,
    /// VRChat's own limit. Nothing is sent before it ends.
    limit: Option<Instant>,
    /// When to ask for lists again after a network error.
    after: Option<Instant>,
    failures: u32,
    error: Option<Error>,
    rejected: bool,
}

impl Cloud {
    /// Follows the account. Nothing of the previous one stays in memory.
    pub fn link(&mut self, session: Option<&str>) {
        if self.client.as_ref().map(|c| c.auth.as_str()) != session {
            *self = Self {
                client: session.map(|auth| Client {
                    http: agent(),
                    base: API.into(),
                    auth: auth.into(),
                }),
                revision: self.revision + 1,
                ..Self::default()
            };
        }
    }

    #[cfg(any(windows, test))]
    pub fn changed(&mut self, feed: Feed) {
        for (kind, changed) in [
            (Kind::Friends, feed.friends),
            (Kind::Notifications, feed.notifications),
        ] {
            if changed && let Some(list) = self.lists.get_mut(&kind) {
                list.stale = true;
            }
        }
    }

    pub fn refresh(&mut self, name: &str) {
        for kind in kinds(name) {
            self.stale(kind);
        }
    }
    fn stale(&mut self, kind: Kind) {
        self.lists.entry(kind).or_default().stale = true;
    }

    pub fn act(&mut self, cmd: &Value) -> Res<()> {
        if self.client.is_none() {
            return Err("Link to VRChat first".into());
        }
        let act = Act::parse(cmd).ok_or("Invalid VRChat request")?;
        if self.limited().is_some() {
            return Err("VRChat is limiting requests".into());
        }
        if self.acting() {
            return Err("Still working on the last request".into());
        }
        self.waiting = Some(act);
        Ok(())
    }
    fn acting(&self) -> bool {
        self.waiting.is_some() || matches!(self.job, Some((Task::Act(_), _)))
    }

    pub fn limited(&self) -> Option<Instant> {
        self.limit.filter(|at| *at > Instant::now())
    }
    pub fn hold(&mut self, until: Instant) {
        if self.client.is_some() {
            self.limit = self.limit.max(Some(until));
        }
    }
    /// VRChat no longer accepts the session. True once.
    pub fn rejected(&mut self) -> bool {
        std::mem::take(&mut self.rejected)
    }

    pub fn tick(&mut self) {
        if self.client.is_some() {
            self.advance(Instant::now());
        }
    }

    fn advance(&mut self, now: Instant) {
        if let Some((_, rx)) = &self.job {
            let done = match rx.try_recv() {
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err(Error::Network)),
                Ok(done) => Some(done),
            };
            if let Some(done) = done {
                let (task, _) = self.job.take().unwrap();
                self.accept(task, done, now);
            }
        }
        self.advance_pictures(now);
        if self.job.is_some() {
            return;
        }
        let blocked = |at: Option<Instant>| at.is_some_and(|at| at > now);
        let task = if let Some(act) = self.waiting.take() {
            if let Some(until) = self.limit.filter(|at| *at > now) {
                // The limit came while another request was finishing. An answer
                // sent hours later would surprise everybody.
                let seconds = until.saturating_duration_since(now).as_secs();
                self.finish(act, Some(Error::Limited(seconds)));
                self.revision += 1;
                return;
            }
            Task::Act(act)
        } else if blocked(self.limit) || blocked(self.after) {
            return;
        } else if let Some(kind) = self.due(now) {
            self.lists.entry(kind).or_default().asked = Some(now);
            Task::List(kind)
        } else {
            return;
        };
        self.start(task);
    }

    fn due(&self, now: Instant) -> Option<Kind> {
        let open = self
            .page
            .as_ref()
            .filter(|(_, seen)| now.saturating_duration_since(*seen) < OPEN)
            .map_or(Vec::new(), |(name, _)| kinds(name));
        [Kind::Notifications].into_iter().chain(open).find(|kind| {
            let Some(list) = self.lists.get(kind) else {
                return true;
            };
            let Some(asked) = list.asked else { return true };
            let wait = if list.stale || list.items.is_none() {
                kind.gap()
            } else {
                kind.keep()
            };
            now.saturating_duration_since(asked) >= wait
        })
    }

    fn start(&mut self, task: Task) {
        let Some(client) = self.client.clone() else {
            return;
        };
        let (tx, rx) = sync_channel(1);
        let work: Box<dyn FnOnce() -> Done + Send> = match &task {
            Task::List(kind) => {
                let (kind, known) = (*kind, self.worlds.clone());
                Box::new(move || client.list(kind, &known))
            }
            Task::Act(act) => {
                let act = act.clone();
                Box::new(move || client.act(&act).map(|()| Default::default()))
            }
        };
        // A failed spawn drops the sender, which reads as a network error.
        let _ = thread::Builder::new()
            .name("vrchat-cloud".into())
            .spawn(move || {
                let _ = tx.send(work());
            });
        self.job = Some((task, rx));
    }

    fn accept(&mut self, task: Task, done: Done, now: Instant) {
        self.revision += 1;
        let error = done.as_ref().err().cloned();
        match (&error, &task) {
            (Some(Error::Session), _) => self.rejected = true,
            (Some(Error::Limited(seconds)), _) => {
                self.limit = Some(now + Duration::from_secs((*seconds).clamp(120, 86400)));
                self.error = error.clone();
            }
            // One refused action says nothing about the connection.
            (_, Task::Act(_)) => (),
            (Some(e), Task::List(_)) => {
                if *e == Error::Network {
                    self.failures = (self.failures + 1).min(5);
                    self.after = Some(now + Duration::from_secs(30 << (self.failures - 1)));
                }
                self.error = error.clone();
            }
            (None, Task::List(_)) => {
                self.failures = 0;
                self.error = None;
            }
        }
        match task {
            Task::List(kind) => {
                let list = self.lists.entry(kind).or_default();
                if let Ok((items, names)) = done {
                    list.items = Some(items);
                    list.stale = false;
                    self.worlds.extend(names);
                } else if error == Some(Error::Unavailable) {
                    // Asking again soon would only be refused again.
                    // An account is no list: an empty one would look like a blank profile.
                    list.items.get_or_insert_with(|| match kind {
                        Kind::Me => Value::Null,
                        _ => json!([]),
                    });
                    list.stale = false;
                }
            }
            Task::Act(act) => {
                if error.is_none() {
                    self.after_act(&act);
                } else if matches!(act, Act::Profile(_)) {
                    // One of its two parts may have been saved.
                    self.stale(Kind::Me);
                }
                self.finish(act, error);
            }
        }
    }

    fn finish(&mut self, act: Act, error: Option<Error>) {
        let number = self.outcome.as_ref().map_or(1, |(n, ..)| n + 1);
        self.outcome = Some((number, act, error));
    }

    fn after_act(&mut self, act: &Act) {
        match act {
            Act::Accept(id) | Act::Dismiss(id) => {
                if let Some(Value::Array(items)) = self
                    .lists
                    .get_mut(&Kind::Notifications)
                    .and_then(|list| list.items.as_mut())
                {
                    items.retain(|item| item["id"] != **id);
                }
                if matches!(act, Act::Accept(_)) {
                    self.stale(Kind::Friends);
                }
            }
            Act::Profile(changes) => {
                if let Some(me) = self
                    .lists
                    .get_mut(&Kind::Me)
                    .and_then(|list| list.items.as_mut())
                    .filter(|me| me.is_object())
                {
                    for (field, name, _) in data::PROFILE {
                        if let Some(value) = changes.get(name) {
                            me[field] = value.clone();
                        }
                    }
                }
            }
            Act::Join(_) | Act::Invite(_) | Act::RequestInvite(_) | Act::Open { .. } => (),
        }
    }

    /// Returns the pictures at hand and fetches the rest. Each call replaces the
    /// previous wishes, so pictures scrolled out of view are not downloaded.
    pub fn images(&mut self, keys: &Value) -> Value {
        let mut found = Map::new();
        self.wanted.clear();
        for key in keys.as_array().into_iter().flatten().take(60) {
            let Some(key) = key.as_str().filter(|key| data::image_key(key)) else {
                continue;
            };
            match self.pictures.get(key) {
                Some(url) => {
                    found.insert(key.into(), json!(url));
                }
                None => self.wanted.push(key.into()),
            }
        }
        found.into()
    }

    fn advance_pictures(&mut self, now: Instant) {
        if let Some(rx) = &self.picture_job {
            let batch = match rx.try_recv() {
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => Vec::new(),
                Ok(batch) => batch,
            };
            self.picture_job = None;
            for (key, result) in batch {
                let url = match result {
                    Ok(url) => url,
                    Err(Error::Limited(seconds)) => {
                        self.limit = Some(now + Duration::from_secs(seconds.clamp(120, 86400)));
                        self.error = Some(Error::Limited(seconds));
                        continue;
                    }
                    Err(Error::Network | Error::Session) => {
                        self.picture_after = Some(now + Duration::from_secs(30));
                        continue;
                    }
                    // There is no such picture. An empty one stops the asking.
                    Err(_) => String::new(),
                };
                self.wanted.retain(|w| *w != key);
                if self.pictures.insert(key.clone(), url).is_none() {
                    self.order.push_back(key);
                }
                if self.order.len() > PICTURES
                    && let Some(old) = self.order.pop_front()
                {
                    self.pictures.remove(&old);
                }
            }
        }
        let ready = |at: Option<Instant>| at.is_none_or(|at| at <= now);
        let Some(client) = self.client.clone().filter(|_| {
            !self.wanted.is_empty()
                && ready(self.limit)
                && ready(self.after)
                && ready(self.picture_after)
        }) else {
            return;
        };
        let count = self.wanted.len().min(PICTURE_BATCH);
        let batch: Vec<String> = self.wanted.drain(..count).collect();
        let (tx, rx) = sync_channel(1);
        let _ = thread::Builder::new()
            .name("vrchat-pictures".into())
            .spawn(move || {
                let mut done = Vec::new();
                for key in batch {
                    let result = client.image(&key);
                    let stop = matches!(result, Err(Error::Limited(_) | Error::Network));
                    done.push((key, result));
                    if stop {
                        break;
                    }
                }
                let _ = tx.send(done);
            });
        self.picture_job = Some(rx);
    }

    /// `cloud` names the open pages and `cloudKnown` the revision it already shows.
    pub fn state(&mut self, cmd: &Value) -> Value {
        if self.client.is_none() {
            return Value::Null;
        }
        let count = self
            .lists
            .get(&Kind::Notifications)
            .and_then(|list| list.items.as_ref()?.as_array())
            .map_or(0, Vec::len);
        let mut state = json!({"count":count,"revision":self.revision});
        let name = cmd["cloud"].as_str().unwrap_or_default();
        let kinds = kinds(name);
        if kinds.is_empty() {
            return state;
        }
        self.page = Some((name.into(), Instant::now()));
        let error = match self.limited() {
            Some(_) => Some("limited"),
            None => self.error.as_ref().map(code),
        };
        state["page"] = json!(name);
        state["error"] = json!(error);
        state["acting"] = json!(self.acting());
        state["loading"] =
            json!(matches!(&self.job, Some((Task::List(kind), _)) if kinds.contains(kind)));
        state["outcome"] = self.outcome.as_ref().map_or(Value::Null, |(n, act, e)| {
            json!({"number":n,"action":match act {
                Act::Accept(_) => "accept",
                Act::Dismiss(_) => "dismiss",
                Act::Join(_) => "join",
                Act::Invite(_) => "invite",
                Act::RequestInvite(_) => "requestInvite",
                Act::Profile(_) => "profile",
                Act::Open { .. } => "open",
            },"error":e.as_ref().map(code)})
        });
        if cmd["cloudKnown"] != self.revision {
            let mut lists = Map::new();
            for kind in &kinds {
                let items = self.lists.get(kind).and_then(|list| list.items.clone());
                lists.insert(kind.name().into(), items.unwrap_or_default());
            }
            state["lists"] = lists.into();
            if kinds.contains(&Kind::Friends) || kinds.contains(&Kind::Me) {
                state["worlds"] = json!(self.worlds);
            }
        }
        state
    }
}

fn code(error: &Error) -> &'static str {
    match error {
        Error::Limited(_) => "limited",
        Error::Unavailable => "unavailable",
        Error::Nowhere => "nowhere",
        Error::Session => "expired",
        Error::Network => "network",
        _ => "invalid",
    }
}
