//! Compare the current avatar's Windows build across Cloud snapshots.
//! Only the OSC worker may act on a result. HTTP never holds the runtime lock.
pub(crate) mod api;
#[cfg(any(windows, test))]
pub(crate) mod pipeline;
#[cfg(any(windows, test))]
mod session;
#[cfg(windows)]
mod windows;

use crate::{engine::Engine, model::Res};
use api::{Build, Device, Error, Reply, Request, valid_cookie};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::mpsc::{Receiver, TryRecvError, sync_channel},
    thread,
    time::{Duration, Instant},
};

// Periodic checks cover missed events, including re-uploads that produce no
// notification. Only a matching push can bring a check forward.
const POLL: Duration = Duration::from_secs(60);
const RECONCILE: Duration = Duration::from_secs(600);
const SETTLE: Duration = Duration::from_secs(2);
const MIN_GAP: Duration = Duration::from_secs(5);
const QR_RETRY: Duration = Duration::from_secs(15);

struct Watch {
    id: String,
    epoch: u64,
    build: Option<Build>,
    notified: Option<Instant>,
    // Before sending a change, confirm the ID on a fresh OSCQuery tree.
    confirm: Option<(u64, Instant, Build)>,
    sent: bool,
}

/// What the sign-in window reports. It never sees or passes on a password.
#[derive(Debug, PartialEq)]
pub enum SignIn {
    /// VRChat's session cookie, which may still need two-factor authentication.
    Cookie(String),
    Closed,
    Failed,
}

#[derive(Default)]
pub(crate) struct HotReload {
    /// The launch profile that the session belongs to. None before the first tick.
    profile: Option<u16>,
    session: Option<String>,
    transient: bool,
    /// Unsaved sessions of the other profiles, for as long as VRCQ runs.
    kept: BTreeMap<u16, String>,
    /// Profiles with a session on this PC.
    saved: Vec<u16>,
    signing_in: bool,
    // The latest cookie from the sign-in window that is not verified yet.
    candidate: Option<String>,
    verifying: Option<String>,
    // The QR code on screen and when to ask about it next.
    device: Option<Device>,
    approval_at: Option<Instant>,
    // VRChat's limit on QR codes. It does not affect the sign-in window.
    qr_after: Option<Instant>,
    job: Option<Receiver<Result<Reply, Error>>>,
    watch: Option<Watch>,
    #[cfg(any(windows, test))]
    pipeline: pipeline::Pipeline,
    // Keep listening without an avatar to watch, for friends and notifications.
    #[cfg(any(windows, test))]
    listen: bool,
    last_check: Option<Instant>,
    retry_after: Option<Instant>,
    /// VRChat's limit on the account, also when the lists ran into it.
    limit: Option<Instant>,
    failures: u32,
    error: Option<Error>,
}

impl HotReload {
    pub fn listening() -> Self {
        Self {
            #[cfg(any(windows, test))]
            listen: true,
            ..Self::default()
        }
    }

    fn start(&mut self, request: Request) -> Res<()> {
        let (tx, rx) = sync_channel(1);
        thread::Builder::new()
            .name("avatar-cloud".into())
            .spawn(move || {
                let _ = tx.send(request.run());
            })
            .map_err(|_| "Could not start VRChat Cloud request")?;
        self.job = Some(rx);
        Ok(())
    }

    pub fn account(&mut self, cmd: &Value, engine: &Engine) -> Res<Value> {
        if engine.simulation || !cfg!(windows) {
            return Err("VRChat linking unavailable".into());
        }
        match cmd["op"].as_str().unwrap_or_default() {
            "linkCloud"
                if self.session.is_none()
                    && !self.signing_in
                    && self.device.is_none()
                    && self.job.is_none() =>
            {
                if cmd["qr"] == true && self.qr_wait(Instant::now()) > 0 {
                    return Err("VRChat is limiting QR codes".into());
                }
                self.error = None;
                if cmd["qr"] == true {
                    self.start(Request::Link)?;
                } else {
                    self.signing_in = true;
                }
                self.transient = cmd["remember"] != true;
            }
            // The desktop brings its sign-in window forward.
            "openCloud" if self.signing_in => (),
            "unlinkCloud" => {
                #[cfg(windows)]
                if self.session.is_some() && !self.transient && !self.forget(engine) {
                    return Err("Could not clear VRCQ session".into());
                }
                self.session = None;
                self.transient = false;
                self.reset();
            }
            _ => return Err("Cloud request unavailable".into()),
        }
        Ok(Value::Null)
    }

    pub fn signing_in(&self) -> bool {
        self.signing_in
    }

    pub fn sign_in(&mut self, event: SignIn) {
        if !self.signing_in {
            return;
        }
        match event {
            SignIn::Cookie(auth) if valid_cookie(&auth) => self.candidate = Some(auth),
            SignIn::Cookie(_) => (),
            SignIn::Closed => self.reset(),
            SignIn::Failed => {
                self.reset();
                self.error = Some(Error::Window);
            }
        }
    }

    /// Minutes until VRChat accepts QR code checks again.
    fn qr_wait(&self, now: Instant) -> u64 {
        self.qr_after
            .and_then(|at| at.checked_duration_since(now))
            .map_or(0, |d| d.as_secs().div_ceil(60))
    }

    fn reset(&mut self) {
        #[cfg(any(windows, test))]
        self.pipeline.stop();
        self.watch = None;
        self.signing_in = false;
        self.candidate = None;
        self.verifying = None;
        self.device = None;
        self.approval_at = None;
        self.job = None;
        self.error = None;
    }

    pub fn session(&self) -> Option<&str> {
        self.session.as_deref()
    }

    /// VRChat rejected the session for another request.
    pub fn expire(&mut self, e: &mut Engine) {
        if self.session.is_some() {
            self.accept(Err(Error::Session), e, Instant::now());
        }
    }

    /// VRChat's limit applies to the account, not to one kind of request.
    pub fn limited(&self) -> Option<Instant> {
        self.limit
    }
    pub fn hold(&mut self, until: Instant) {
        self.limit = self.limit.max(Some(until));
        self.retry_after = self.retry_after.max(self.limit);
    }

    #[cfg(windows)]
    pub fn take_feed(&mut self) -> pipeline::Feed {
        std::mem::take(&mut self.pipeline.feed)
    }

    fn streaming(&self) -> bool {
        #[cfg(any(windows, test))]
        return self.pipeline.online();
        #[cfg(not(any(windows, test)))]
        false
    }

    pub fn tick(&mut self, e: &mut Engine) {
        if e.simulation || !cfg!(windows) {
            return;
        }
        #[cfg(windows)]
        self.follow(e);
        let now = Instant::now();
        if let Some(request) = self.advance(e, now)
            && self.start(request).is_err()
        {
            self.accept(Err(Error::Network), e, now);
        }
    }

    /// Opens the session of the profile in use and drops those of removed ones.
    #[cfg(windows)]
    fn follow(&mut self, e: &Engine) {
        let id = e.active_profile();
        if self.profile != Some(id) {
            self.switch(id, || windows::load(e.profile_dir(), id));
            self.saved = windows::saved(e.profile_dir());
        }
        let known = |id: &u16| e.launch_profiles().iter().any(|p| p.id == *id);
        self.kept.retain(|id, _| known(id));
        self.saved
            .retain(|id| known(id) || !windows::forget(e.profile_dir(), *id));
    }

    #[cfg(any(windows, test))]
    fn switch(&mut self, id: u16, load: impl FnOnce() -> Option<String>) {
        // VRChat's limit also covers the next account on this PC.
        let limit = self.error.take().filter(|e| matches!(e, Error::Limited(_)));
        self.reset();
        self.error = limit;
        self.last_check = None;
        let left = self.profile.replace(id);
        if let (Some(left), Some(auth), true) = (left, self.session.take(), self.transient) {
            self.kept.insert(left, auth);
        }
        self.session = self.kept.remove(&id);
        self.transient = self.session.is_some();
        self.session = self.session.take().or_else(load);
    }

    /// A profile that only changed its number keeps its account.
    pub fn renumber(&mut self, e: &Engine, old: u16, new: u16) {
        if let Some(auth) = self.kept.remove(&old) {
            self.kept.insert(new, auth);
        }
        let current = self.profile == Some(old);
        if current {
            self.profile = Some(new);
        }
        #[cfg(windows)]
        if self.saved.contains(&old) {
            if windows::renumber(e.profile_dir(), old, new) {
                self.saved = windows::saved(e.profile_dir());
            } else if current {
                self.transient = self.session.is_some();
            }
        }
        #[cfg(not(windows))]
        let _ = e;
    }

    #[cfg(windows)]
    fn forget(&mut self, e: &Engine) -> bool {
        let id = e.active_profile();
        let done = windows::forget(e.profile_dir(), id);
        self.saved = windows::saved(e.profile_dir());
        done
    }

    fn advance(&mut self, e: &mut Engine, now: Instant) -> Option<Request> {
        if self.session.is_some() {
            self.track(e);
            #[cfg(any(windows, test))]
            if self.watch.is_some() || self.listen {
                let auth = self
                    .session
                    .as_deref()
                    .filter(|_| !e.simulation && self.retry_after.is_none_or(|t| t <= now));
                let worn = self.watch.as_ref().map_or("", |w| &w.id);
                if self.pipeline.poll(auth, worn, now)
                    && let Some(w) = &mut self.watch
                {
                    w.notified.get_or_insert(now);
                }
            } else {
                self.pipeline.stop();
            }
        }
        if self.device.as_ref().is_some_and(|d| d.expires <= now) {
            self.reset();
            self.error = Some(Error::Expired);
        }
        if let Some(job) = &self.job {
            let result = match job.try_recv() {
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => Err(Error::Network),
                Ok(result) => result,
            };
            self.job = None;
            self.accept(result, e, now);
        }
        self.confirm(e, now);
        if let Some(device) = &self.device {
            if self.approval_at.is_some_and(|at| now >= at) {
                self.approval_at = Some(now + device.interval);
                return Some(Request::Approval(device.code.clone()));
            }
            return None;
        }
        if self.retry_after.is_some_and(|at| at > now) {
            return None;
        }
        if self.signing_in {
            self.verifying = self.candidate.take();
            return self.verifying.clone().map(Request::Verify);
        }
        let online = self.streaming();
        let w = self.watch.as_mut()?;
        let auth = self.session.as_ref()?;
        if w.confirm.is_some() {
            return None;
        }
        let interval = if let Some(event) = w.notified {
            // Batch bursts and allow the package metadata to become visible.
            if now < event + SETTLE {
                return None;
            }
            MIN_GAP
        } else if online && w.build.is_some() && self.error.is_none() {
            RECONCILE
        } else {
            POLL
        };
        if self.last_check.is_some_and(|at| now < at + interval) {
            return None;
        }
        w.notified = None;
        self.last_check = Some(now);
        Some(Request::Avatar {
            id: w.id.clone(),
            auth: auth.clone(),
        })
    }

    fn track(&mut self, e: &Engine) {
        // The account and browser approval outlive the optional avatar watch.
        let target = e.reload_target().filter(|_| e.hot_reload_enabled());
        if self.watch.as_ref().map(|w| (w.id.as_str(), w.epoch)) == target {
            return;
        }
        // Discard the receiver even for A -> B -> A while HTTP was in flight.
        self.job = None;
        self.error = None;
        // VRChat may echo /avatar/change after our own reload request.
        // Keep its new baseline so a second upload before the next poll is visible.
        if let (Some((id, epoch)), Some(w)) = (target, &mut self.watch)
            && id == w.id
            && w.sent
            && epoch == w.epoch.wrapping_add(1)
        {
            w.epoch = epoch;
            w.confirm = None;
            return;
        }
        self.watch = target.map(|(id, epoch)| Watch {
            id: id.into(),
            epoch,
            build: None,
            notified: None,
            confirm: None,
            sent: false,
        });
    }

    fn accept(&mut self, result: Result<Reply, Error>, e: &mut Engine, now: Instant) {
        let reply = match result {
            Ok(reply) => reply,
            Err(error) => {
                match error {
                    Error::Session => {
                        #[cfg(windows)]
                        if self.session.is_some() && !self.transient && !e.simulation {
                            self.forget(e);
                        }
                        self.session = None;
                        self.transient = false;
                        self.reset();
                    }
                    // Only QR codes make requests before there is a session or window.
                    Error::Limited(s) if self.session.is_none() && !self.signing_in => {
                        self.device = None;
                        self.qr_after = Some(now + Duration::from_secs(s.clamp(60, 86400)));
                    }
                    Error::Network if self.session.is_none() && !self.signing_in => {
                        self.approval_at = Some(now + QR_RETRY);
                    }
                    Error::Network | Error::Limited(_) => {
                        self.failures = (self.failures + 1).min(5);
                        let min = if let Error::Limited(s) = error {
                            s.clamp(120, 86400)
                        } else {
                            0
                        };
                        let delay = min.max(60 << (self.failures - 1));
                        self.retry_after = Some(now + Duration::from_secs(delay));
                        if min > 0 {
                            self.limit = self.limit.max(self.retry_after);
                        }
                        // Try the same cookie again unless a newer one arrived.
                        self.candidate = self.candidate.take().or(self.verifying.take());
                    }
                    _ => {
                        self.signing_in = false;
                        self.candidate = None;
                        self.verifying = None;
                        self.device = None;
                    }
                }
                self.error = Some(error);
                return;
            }
        };
        self.failures = 0;
        // The lists may have reached a limit while this request was under way.
        self.retry_after = self.limit.filter(|at| *at > now);
        self.error = None;
        match reply {
            Reply::Device(d) => {
                self.approval_at = Some(now + d.interval);
                self.device = Some(d);
            }
            // The window reports again once the page moves on.
            Reply::Pending => (),
            Reply::Linked(auth) => {
                self.reset();
                #[cfg(windows)]
                if !self.transient && !e.simulation {
                    self.transient = !windows::save(e.profile_dir(), e.active_profile(), &auth);
                    self.saved = windows::saved(e.profile_dir());
                }
                self.session = Some(auth);
                self.track(e);
            }
            Reply::Avatar(build) => {
                let Some(w) = self.watch.as_mut() else { return };
                if e.reload_target() != Some((&w.id, w.epoch)) {
                    return;
                }
                let changed = match &w.build {
                    Some(previous) if build.older_than(previous) => return,
                    Some(previous) => build.changed(previous),
                    None => build.uploaded_after(e.avatar_since()),
                };
                if !changed {
                    w.sent = false;
                    w.build = Some(build);
                } else if let Some((rev, _)) = e.avatar_tree() {
                    e.refresh = true;
                    w.confirm = Some((rev, now + Duration::from_secs(8), build));
                } else {
                    self.apply(e, build);
                }
            }
        }
    }

    fn confirm(&mut self, e: &mut Engine, now: Instant) {
        let Some(w) = self.watch.as_mut() else { return };
        let Some((before, expires, _)) = &w.confirm else {
            return;
        };
        if now >= *expires {
            w.confirm = None;
            self.error = Some(Error::Unconfirmed);
        } else if e
            .avatar_tree()
            .is_some_and(|(rev, valid)| valid && rev > *before)
        {
            let (_, _, build) = w.confirm.take().unwrap();
            self.apply(e, build);
        }
    }

    fn apply(&mut self, e: &mut Engine, build: Build) {
        let Some(w) = &mut self.watch else { return };
        if e.reload_target() != Some((&w.id, w.epoch)) || !e.hot_reload_enabled() {
            return;
        }
        if e.reload_avatar(&w.id).is_ok() {
            w.sent = true;
            w.build = Some(build);
        } else {
            self.error = Some(Error::Unconfirmed);
        }
    }

    fn linked_profiles(&self) -> Vec<u16> {
        let current = self.profile.filter(|_| self.session.is_some());
        let mut ids: Vec<u16> = self.saved.iter().chain(self.kept.keys()).copied().collect();
        ids.extend(current);
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    pub fn state(&self, e: &Engine) -> Value {
        let w = self.watch.as_ref();
        let status = if e.simulation || !cfg!(windows) {
            "preview"
        } else if let Some(err) = &self.error {
            match err {
                Error::Session => "expired",
                Error::Limited(_) => "limited",
                Error::Unavailable => "unavailable",
                Error::Network => "network",
                Error::Invalid => "invalid",
                Error::NoWindows => "noWindows",
                Error::Window => "noWindow",
                Error::Expired => "codeExpired",
                Error::Unconfirmed | Error::Nowhere => "unconfirmed",
            }
        } else if self.signing_in || self.device.is_some() {
            "pending"
        } else if self.job.is_some() || w.is_some_and(|w| w.confirm.is_some()) {
            "checking"
        } else if self.session.is_none() {
            "unlinked"
        } else if !e.hot_reload_enabled() {
            "linked"
        } else if let Some(w) = w {
            if w.sent {
                "sent"
            } else if w.build.is_some() && self.streaming() {
                "watching"
            } else if w.build.is_some() {
                "polling"
            } else {
                "waiting"
            }
        } else {
            "idle"
        };
        json!({
            "status":status,"linked":self.session.is_some(),"transient":self.session.is_some() && self.transient,
            "profiles":self.linked_profiles(),
            "signingIn":self.signing_in,
            "code":self.device.as_ref().map(|d| &d.user_code),
            "qrWait":self.qr_wait(Instant::now()),
            "qr":self.device.as_ref().map(|d| &d.qr),
            "version":w.and_then(|w| w.build.as_ref()).map(|b| b.version),
        })
    }
}

#[cfg(test)]
mod tests;
