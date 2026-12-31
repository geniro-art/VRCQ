//! Track one worn avatar. A cloud notification prompts a check, and only
//! a same-ID change reported by the game acknowledges a reload request.
use super::api::{Build, Error};
use crate::engine::Engine;
use std::time::{Duration, Instant};

pub(super) const POLL: Duration = Duration::from_secs(60);
pub(super) const RECONCILE: Duration = Duration::from_secs(600);
pub(super) const SETTLE: Duration = Duration::from_secs(2);
pub(super) const MIN_GAP: Duration = Duration::from_secs(5);
// A push can precede both the new package and the result of its scan.
const RECHECKS: &[Duration] = &[MIN_GAP, Duration::from_secs(15), Duration::from_secs(40)];
const TREE_WAIT: Duration = Duration::from_secs(8);
pub(super) const ECHO_WAIT: Duration = Duration::from_secs(30);
const MAX_SENDS: u8 = 2;

pub(super) struct Watch {
    pub id: String,
    epoch: u64,
    build: Option<Build>,
    notified: Option<Instant>,
    rechecks: &'static [Duration],
    reload: Option<Reload>,
}

struct Reload {
    build: Build,
    sends: u8,
    phase: Phase,
}

enum Phase {
    Start,
    CheckId { before: u64, until: Instant },
    AwaitEcho(Instant),
    // Keep the candidate to recognize late replies and avoid unlimited retries.
    Unconfirmed,
}

impl Watch {
    pub fn new(id: &str, epoch: u64) -> Self {
        Self {
            id: id.into(),
            epoch,
            build: None,
            notified: None,
            rechecks: &[],
            reload: None,
        }
    }

    pub fn target(&self) -> (&str, u64) {
        (&self.id, self.epoch)
    }

    #[cfg(any(windows, test))]
    pub fn notify(&mut self, now: Instant) {
        self.notified.get_or_insert(now);
    }

    pub fn stop_rechecks(&mut self) {
        self.rechecks = &[];
    }

    pub fn check_due(&mut self, now: Instant, last: Option<Instant>, online: bool) -> bool {
        if self
            .reload
            .as_ref()
            .is_some_and(|r| !matches!(r.phase, Phase::Unconfirmed))
        {
            return false;
        }
        let interval = if let Some(event) = self.notified {
            if now < event + SETTLE {
                return false;
            }
            MIN_GAP
        } else if let Some(&gap) = self.rechecks.first() {
            gap
        } else if online && (self.build.is_some() || self.reload.is_some()) {
            RECONCILE
        } else {
            POLL
        };
        if last.is_some_and(|at| now < at + interval) {
            return false;
        }
        // A push arriving during HTTP or a reload remains queued independently.
        if self.notified.take().is_some() {
            self.rechecks = RECHECKS;
        } else if let Some((_, rest)) = self.rechecks.split_first() {
            self.rechecks = rest;
        }
        true
    }

    pub fn observe(&mut self, build: Build, worn_since: Instant) {
        let previous = self
            .reload
            .as_mut()
            .map(|r| &mut r.build)
            .or(self.build.as_mut());
        if let Some(previous) = previous {
            if build.older_than(previous) {
                return;
            }
            if !build.changed(previous) {
                *previous = build;
                return;
            }
        } else if !build.uploaded_after(worn_since) {
            self.build = Some(build);
            return;
        }
        self.stop_rechecks();
        self.reload = Some(Reload {
            build,
            sends: 0,
            phase: Phase::Start,
        });
    }

    pub fn acknowledge(&mut self, id: &str, epoch: u64) -> bool {
        if id != self.id || epoch != self.epoch.wrapping_add(1) {
            return false;
        }
        // An echo can race the fresh ID check before the one retry.
        if let Some(reload) = self.reload.take_if(|r| r.sends > 0) {
            self.epoch = epoch;
            self.build = Some(reload.build);
            return true;
        }
        false
    }

    pub fn tick(&mut self, e: &mut Engine, now: Instant) -> Result<(), Error> {
        let Some(reload) = &mut self.reload else {
            return Ok(());
        };
        if e.reload_target() != Some((&self.id, self.epoch)) || !e.hot_reload_enabled() {
            self.reload = None;
            return Ok(());
        }
        if let Err(error) = reload.tick(e, &self.id, now) {
            // Before the first send we can try again on the next regular check.
            // Once sent, keep listening for a late echo even if the retry failed.
            if reload.sends == 0 {
                self.reload = None;
                return Err(error);
            }
            reload.phase = Phase::Unconfirmed;
        }
        Ok(())
    }

    pub fn version(&self) -> Option<u64> {
        self.build.as_ref().map(|b| b.version)
    }

    pub fn status(&self, online: bool) -> &'static str {
        match self.reload.as_ref().map(|r| &r.phase) {
            Some(Phase::Start | Phase::CheckId { .. }) => "checking",
            Some(Phase::AwaitEcho(_)) => "sent",
            Some(Phase::Unconfirmed) => "noEcho",
            None if self.build.is_none() => "waiting",
            None if online => "watching",
            None => "polling",
        }
    }
}

impl Reload {
    fn tick(&mut self, e: &mut Engine, id: &str, now: Instant) -> Result<(), Error> {
        match self.phase {
            Phase::Unconfirmed => return Ok(()),
            Phase::AwaitEcho(until) if now < until => return Ok(()),
            Phase::AwaitEcho(until) if self.sends >= MAX_SENDS || now >= until + ECHO_WAIT => {
                // Do not resend an old request after sleep or a long stall.
                self.phase = Phase::Unconfirmed;
                return Ok(());
            }
            Phase::Start | Phase::AwaitEcho(_) => {
                if let Some((before, _)) = e.avatar_tree() {
                    e.refresh = true;
                    self.phase = Phase::CheckId {
                        before,
                        until: now + TREE_WAIT,
                    };
                    return Ok(());
                }
            }
            Phase::CheckId { before, until } => {
                if now >= until {
                    return Err(Error::Unconfirmed);
                }
                if !e
                    .avatar_tree()
                    .is_some_and(|(rev, valid)| valid && rev > before)
                {
                    return Ok(());
                }
            }
        }
        e.reload_avatar(id).map_err(|_| Error::Unconfirmed)?;
        self.sends += 1;
        self.phase = Phase::AwaitEcho(now + ECHO_WAIT);
        Ok(())
    }
}
