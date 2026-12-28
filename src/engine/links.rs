//! OSCQuery discovery for the one VRChat client this window controls.
use super::*;
use crate::query::{Query, Update};

pub(crate) type Locator = fn(u16) -> Option<u16>;

const RETRY: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(crate) struct Link {
    query: Option<Query>,
    loading: bool,
    /// The profile whose port could not be opened, and when.
    failed: Option<(u16, Instant)>,
}

impl Link {
    pub fn counts(&self) -> (u64, u64) {
        self.query.as_ref().map_or((0, 0), Query::counts)
    }

    /// The client answers but has no avatar yet.
    pub fn loading(&self) -> bool {
        self.loading
    }

    fn open(e: &mut Engine, id: u16, locator: Option<Locator>) -> Res<Option<Query>> {
        let socket = e.listen_for(id)?;
        let local = socket.local_addr().map_err(|err| err.to_string())?.port();
        let manual = id == 0 && e.config.port != 0;
        let query = match locator.filter(|_| !manual && !e.simulation) {
            Some(find) => Some(Query::start(local, move || find(id))?),
            None => None,
        };
        e.attach(id, socket)?;
        Ok(query)
    }

    pub fn tick(&mut self, e: &mut Engine, locator: Option<Locator>) {
        let id = e.active_profile();
        if e.socket.is_some() && !(e.wants_osc() && e.source == id) {
            e.stop();
        }
        if !e.wants_osc() {
            *self = Self::default();
            return;
        }
        if e.socket.is_none() {
            self.query = None;
            self.loading = false;
            if self
                .failed
                .is_some_and(|(failed, at)| failed == id && at.elapsed() < RETRY)
            {
                return;
            }
            match Self::open(e, id, locator) {
                Ok(query) => {
                    self.query = query;
                    self.failed = None;
                }
                Err(err) => {
                    e.discovery_error = err;
                    self.failed = Some((id, Instant::now()));
                    return;
                }
            }
        }
        let before = e.rx;
        e.tick();
        let refresh = std::mem::take(&mut e.refresh);
        let Some(query) = &self.query else { return };
        if e.rx != before {
            query.received_osc();
        }
        if refresh {
            query.refresh();
        }
        while let Some(update) = query.poll() {
            self.loading = matches!(update, Update::Loading)
                || self.loading && matches!(update, Update::Warning(_));
            match update {
                Update::Connected {
                    port,
                    avatar,
                    params,
                    access,
                } => e.discovered_tree(port, avatar, params, *access),
                Update::Loading => e.discovery_error.clear(),
                Update::Disconnected => e.disconnected(),
                Update::Warning(warning) => e.discovery_error = warning,
            }
        }
    }
}
