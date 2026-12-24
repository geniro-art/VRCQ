//! Each selected VRChat client has a private receive stream. Only one supplies
//! the controls and telemetry displayed by this window.
use super::*;
use crate::query::{Query, Update};

pub(crate) type Locator = fn(u16) -> Option<u16>;

struct Peer {
    socket: UdpSocket,
    query: Option<Query>,
    last_tree: Option<Update>,
    recent: BTreeMap<String, OscMessage>,
    traffic: Option<Instant>,
    loading: bool,
    port: u16,
}

impl Peer {
    fn start(e: &Engine, id: u16, locator: Option<Locator>) -> Res<Self> {
        let socket = e.listen_for(id)?;
        let local = socket.local_addr().map_err(|err| err.to_string())?.port();
        let manual = id == 0 && e.config.port != 0;
        let query = if !manual
            && !e.simulation
            && let Some(find) = locator
        {
            Some(Query::start(local, move || find(id))?)
        } else {
            None
        };
        Ok(Self {
            socket,
            query,
            last_tree: None,
            traffic: None,
            loading: false,
            recent: BTreeMap::new(),
            port: if manual {
                e.config.port
            } else {
                LaunchProfile::ports(id).0
            },
        })
    }

    fn ready(&self) -> bool {
        self.last_tree.is_some()
            || self
                .traffic
                .is_some_and(|t| t.elapsed() < Duration::from_secs(8))
    }

    fn poll(&mut self, e: &mut Engine, primary: bool) {
        if !primary {
            // Drain secondary inputs independently. A different avatar must
            // never overwrite the primary's values or authorize its bindings.
            for _ in 0..128 {
                let Ok((len, from)) = self.socket.recv_from(&mut e.rx_buffer) else {
                    break;
                };
                if from.ip().is_loopback()
                    && let Some(messages) = wire::decode(&e.rx_buffer[..len])
                    && !messages.is_empty()
                {
                    self.traffic = Some(Instant::now());
                    if let Some(q) = &self.query {
                        q.received_osc()
                    }
                    for msg in messages {
                        if msg.addr == "/avatar/change" {
                            self.recent.clear();
                            self.last_tree = None;
                            if let Some(q) = &self.query {
                                q.refresh()
                            }
                        } else if !(msg.addr.starts_with(PREFIX) || msg.addr == "/usercamera/Mode")
                        {
                            continue;
                        }
                        if msg.addr.len() <= 256
                            && msg.args.len() == 1
                            && matches!(
                                &msg.args[0],
                                Arg::Bool(_) | Arg::Float(_) | Arg::Int(_) | Arg::String(_)
                            )
                            && !matches!(&msg.args[0],Arg::String(s) if s.len()>128)
                            && (self.recent.len() < 1024 || self.recent.contains_key(&msg.addr))
                        {
                            self.recent.insert(msg.addr.clone(), msg);
                        }
                    }
                }
            }
        }
        let Some(q) = &self.query else { return };
        while let Some(update) = q.poll() {
            match update {
                Update::Connected {
                    port,
                    avatar,
                    params,
                    access,
                } => {
                    self.port = port;
                    self.loading = false;
                    if primary {
                        e.discovered_tree(port, avatar, params, access);
                    } else {
                        self.recent.clear();
                        self.last_tree = Some(Update::Connected {
                            port,
                            avatar,
                            params,
                            access,
                        });
                    }
                }
                Update::Loading => {
                    self.loading = true;
                    if primary {
                        e.discovery_error.clear()
                    }
                }
                Update::Disconnected => {
                    self.loading = false;
                    self.last_tree = None;
                    self.traffic = None;
                    self.recent.clear();
                    if primary {
                        e.disconnected()
                    }
                }
                Update::Warning(w) => {
                    if primary {
                        e.discovery_error = w
                    }
                }
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct Links {
    peers: BTreeMap<u16, Peer>,
    retry: Option<Instant>,
}

impl Links {
    pub fn counts(&self) -> (u64, u64) {
        self.peers
            .values()
            .filter_map(|p| p.query.as_ref())
            .map(Query::counts)
            .fold((0, 0), |(a, b), (c, d)| (a + c, b + d))
    }

    pub fn connected(&self, e: &Engine) -> Vec<u16> {
        e.destinations()
            .iter()
            .copied()
            .filter(|id| {
                if *id == e.source {
                    e.connected()
                } else {
                    self.peers.get(id).is_some_and(Peer::ready)
                }
            })
            .collect()
    }

    /// Clients that answer but have no avatar yet.
    pub fn loading(&self) -> Vec<u16> {
        self.peers
            .iter()
            .filter(|(_, peer)| peer.loading)
            .map(|(&id, _)| id)
            .collect()
    }

    fn select(&mut self, e: &mut Engine, id: u16) -> Res<()> {
        let peer = self.peers.get_mut(&id).ok_or("Missing OSC destination")?;
        let socket = peer.socket.try_clone().map_err(|err| err.to_string())?;
        if e.socket.is_some() {
            e.stop()
        }
        e.attach(id, socket)?;
        if let Some(Update::Connected {
            port,
            avatar,
            params,
            access,
        }) = peer.last_tree.take()
        {
            e.discovered_tree(port, avatar, params, access);
        }
        if peer.ready() {
            // Sorted paths replay /avatar/change before /avatar/parameters.
            let mut dirty = false;
            for (_, msg) in std::mem::take(&mut peer.recent) {
                dirty |= e.inbound(msg)
            }
            if dirty {
                e.choose()
            }
        }
        peer.recent.clear();
        e.last_rx = peer.traffic.take();
        if e.connected()
            && let Some(q) = &peer.query
        {
            q.refresh()
        }
        Ok(())
    }

    pub fn tick(&mut self, e: &mut Engine, locator: Option<Locator>) {
        if !e.wants_osc() {
            if e.socket.is_some() {
                e.stop()
            }
            self.peers.clear();
            self.retry = None;
            return;
        }
        if e.socket.is_none() && !self.peers.is_empty() {
            self.peers.clear();
        }
        if e.socket.is_some() && !e.destinations().contains(&e.source) {
            e.stop();
        }
        self.peers.retain(|id, _| e.destinations().contains(id));
        if self
            .retry
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(5))
        {
            self.retry = None;
            for &id in &e.config.osc_targets {
                if let std::collections::btree_map::Entry::Vacant(slot) = self.peers.entry(id) {
                    match Peer::start(e, id, locator) {
                        Ok(peer) => {
                            slot.insert(peer);
                        }
                        Err(err) => {
                            e.discovery_error = err;
                            self.retry = Some(Instant::now());
                        }
                    }
                }
            }
        }
        if e.socket.is_none() {
            let Some(&first) = e
                .destinations()
                .iter()
                .find(|id| self.peers.contains_key(id))
            else {
                return;
            };
            if let Err(err) = self.select(e, first) {
                e.discovery_error = err;
                return;
            }
        }
        let before = e.rx;
        e.tick();
        let refresh = std::mem::take(&mut e.refresh);
        for (&id, peer) in &mut self.peers {
            let primary = id == e.source;
            if let Some(q) = &peer.query {
                if primary && e.rx != before {
                    q.received_osc()
                }
                if refresh {
                    q.refresh()
                }
            }
            peer.poll(e, primary);
        }
        // Keep the active source stable while it is online. Promote the first
        // live destination if that source goes away or is manually unlinked.
        if !e.connected()
            && let Some(id) = self.connected(e).first().copied()
            && let Err(err) = self.select(e, id)
        {
            e.discovery_error = err;
        }
        e.mirrors.clear();
        for (&id, peer) in &self.peers {
            if id != e.source
                && peer.ready()
                && peer.port != e.port()
                && peer.port != e.receive
                && !e.mirrors.contains(&peer.port)
            {
                e.mirrors.push(peer.port);
            }
        }
    }
}
