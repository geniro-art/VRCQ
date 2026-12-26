//! VRChat Pipeline only wakes checks. No message can select an avatar or supply
//! list contents, so a missed or malformed event costs nothing but time.
use super::api::{USER_AGENT, valid_cookie};
use crate::model::avatar_id;
use serde_json::Value;
use std::{
    net::{Shutdown, TcpStream, ToSocketAddrs},
    sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel},
    thread,
    time::{Duration, Instant},
};
use tungstenite::{
    Error, HandshakeError, Message, client::IntoClientRequest, protocol::WebSocketConfig,
};

const HOST: &str = "pipeline.vrchat.cloud";
const TIMEOUT: Duration = Duration::from_secs(8);

// Dropping even a queued handle interrupts the worker's blocking read.
struct Stop(TcpStream);
impl Drop for Stop {
    fn drop(&mut self) {
        let _ = self.0.shutdown(Shutdown::Both);
    }
}

enum Event {
    Connecting(Stop),
    Ready,
    Avatar(Option<String>),
    Friends,
    Notifications,
    Limited(u64),
}

/// Lists that changed on the server since the last look.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Feed {
    pub friends: bool,
    pub notifications: bool,
}

#[derive(Default)]
pub(super) struct Pipeline {
    events: Option<Receiver<Event>>,
    stop: Option<Stop>,
    online: Option<Instant>,
    retry: Option<Instant>,
    failures: u32,
    pub feed: Feed,
}

impl Pipeline {
    pub fn online(&self) -> bool {
        self.online.is_some()
    }

    pub fn stop(&mut self) {
        self.events = None;
        self.stop = None;
        self.online = None;
    }

    fn failed(&mut self, now: Instant, minimum: u64) {
        if self
            .online
            .is_some_and(|since| now.duration_since(since) >= Duration::from_secs(60))
        {
            self.failures = 0;
        }
        self.stop();
        let seconds = (15 << self.failures).max(minimum);
        self.failures = (self.failures + 1).min(6);
        self.retry = Some(now + Duration::from_secs(seconds));
    }

    // Keep one connection across outfit changes. A missing auth only prevents
    // new handshakes, e.g. during HTTP backoff.
    pub fn poll(&mut self, auth: Option<&str>, worn: &str, now: Instant) -> bool {
        if self.events.is_none() {
            if self.retry.is_none_or(|t| t <= now)
                && let Some(auth) = auth.filter(|s| valid_cookie(s))
            {
                let auth = auth.to_owned();
                let (tx, rx) = sync_channel(8);
                if thread::Builder::new()
                    .name("avatar-events".into())
                    .spawn(move || {
                        let _ = listen(&auth, &tx);
                    })
                    .is_ok()
                {
                    self.events = Some(rx);
                } else {
                    self.failed(now, 0);
                }
            }
            return false;
        }
        let mut refresh = false;
        // Bound the work on the OSC thread even during event bursts.
        for _ in 0..8 {
            match self.events.as_ref().unwrap().try_recv() {
                Ok(Event::Connecting(handle)) => self.stop = Some(handle),
                Ok(Event::Ready) => {
                    self.online = Some(now);
                    // Anything may have happened while nobody was listening.
                    self.feed = Feed {
                        friends: true,
                        notifications: true,
                    };
                }
                Ok(Event::Friends) => self.feed.friends = true,
                Ok(Event::Notifications) => self.feed.notifications = true,
                Ok(Event::Avatar(id)) => refresh |= id.as_deref().is_none_or(|id| id == worn),
                Ok(Event::Limited(seconds)) => {
                    self.failed(now, seconds.clamp(120, 86400));
                    break;
                }
                Err(TryRecvError::Disconnected) => {
                    self.failed(now, 0);
                    break;
                }
                Err(TryRecvError::Empty) => break,
            }
        }
        refresh
    }
}

fn listen(auth: &str, tx: &SyncSender<Event>) -> Option<()> {
    let stream = (HOST, 443)
        .to_socket_addrs()
        .ok()?
        .find_map(|addr| TcpStream::connect_timeout(&addr, TIMEOUT).ok())?;
    // Use the linked account only for this TLS host. No redirects or URL logging.
    let url = format!("wss://{HOST}/?authToken={auth}");
    receive(stream, &url, tx)
}

fn receive(stream: TcpStream, url: &str, tx: &SyncSender<Event>) -> Option<()> {
    stream.set_read_timeout(Some(TIMEOUT)).ok()?;
    stream.set_write_timeout(Some(TIMEOUT)).ok()?;
    let control = stream.try_clone().ok()?;
    tx.send(Event::Connecting(Stop(control.try_clone().ok()?)))
        .ok()?;
    let mut request = url.into_client_request().ok()?;
    request
        .headers_mut()
        .insert("User-Agent", USER_AGENT.parse().ok()?);
    let config = WebSocketConfig::default()
        .read_buffer_size(8192)
        .write_buffer_size(4096)
        .max_message_size(Some(1024 * 1024))
        .max_frame_size(Some(1024 * 1024));
    #[cfg(windows)]
    let handshake = tungstenite::client_tls_with_config(request, stream, Some(config), None);
    #[cfg(not(windows))]
    let handshake = {
        // Only the loopback test fixture is built on non-Windows platforms.
        assert!(url.starts_with("ws://127.0.0.1/"));
        tungstenite::client::client_with_config(request, stream, Some(config))
    };
    let mut socket = match handshake {
        Ok((socket, _)) => socket,
        Err(HandshakeError::Failure(Error::Http(response))) if response.status() == 429 => {
            let wait = response
                .headers()
                .get("Retry-After")
                .and_then(|h| h.to_str().ok()?.parse().ok())
                .unwrap_or(120);
            return tx.send(Event::Limited(wait)).ok();
        }
        Err(_) => return None,
    };
    // No busy loop and no application-level heartbeats. The WebSocket library
    // replies to protocol pings. A long silent socket eventually reconnects.
    control
        .set_read_timeout(Some(Duration::from_secs(600)))
        .ok()?;
    drop(control);
    tx.send(Event::Ready).ok()?;
    while let Ok(msg) = socket.read() {
        match msg {
            Message::Text(text) => {
                if let Some(event) = avatar_event(&text).or_else(|| feed_event(&text)) {
                    tx.send(event).ok()?;
                }
            }
            Message::Close(_) => {
                let _ = socket.flush();
                break;
            }
            _ => (),
        }
    }
    Some(())
}

fn feed_event(text: &str) -> Option<Event> {
    #[derive(serde::Deserialize)]
    struct Kind<'a> {
        r#type: &'a str,
    }
    let kind = serde_json::from_str::<Kind>(text).ok()?.r#type;
    if kind.starts_with("friend-") {
        Some(Event::Friends)
    } else if kind.contains("notification") {
        Some(Event::Notifications)
    } else {
        None
    }
}

fn avatar_event(text: &str) -> Option<Event> {
    // Most messages are unrelated to uploads. Never queue or log their bodies.
    if !text.contains("content-refresh") {
        return None;
    }
    let message: Value = serde_json::from_str(text).ok()?;
    if message["type"] != "content-refresh" {
        return None;
    }
    let decoded: Value;
    let body = match &message["content"] {
        Value::String(s) => {
            decoded = serde_json::from_str(s).ok()?;
            &decoded
        }
        value => value,
    };
    if matches!(body["actionType"].as_str(), Some("deleted" | "delete")) {
        return None;
    }
    // Some events carry a file_ ID or no ID. They can only request a check of
    // the *currently worn* avatar, never a fetch of the ID sent in the event.
    let id = ["avatarId", "fileId", "itemId"]
        .into_iter()
        .filter_map(|key| body[key].as_str())
        .find(|id| avatar_id(id));
    match body["contentType"].as_str()? {
        "avatar" => Some(Event::Avatar(id.map(str::to_owned))),
        "created" if id.is_some() => Some(Event::Avatar(id.map(str::to_owned))),
        _ => None,
    }
}

#[cfg(test)]
impl Pipeline {
    pub fn local(&mut self) -> tungstenite::WebSocket<TcpStream> {
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let stream = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (tx, rx) = sync_channel(8);
        self.events = Some(rx);
        thread::spawn(move || receive(stream, "ws://127.0.0.1/?authToken=mock", &tx));
        let (server, _) = listener.accept().unwrap();
        server
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        tungstenite::accept(server).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feed_events_only_name_the_list_that_changed() {
        let kind = |text: &str| match feed_event(text) {
            Some(Event::Friends) => "friends",
            Some(Event::Notifications) => "notifications",
            _ => "",
        };
        for (event, list) in [
            ("friend-location", "friends"),
            ("friend-add", "friends"),
            ("notification", "notifications"),
            ("notification-v2", "notifications"),
            ("hide-notification", "notifications"),
            ("user-location", ""),
            ("content-refresh", ""),
        ] {
            assert_eq!(
                kind(&format!(r#"{{"type":"{event}","content":"{{}}"}}"#)),
                list
            );
        }
        assert_eq!(kind("not json"), "");
    }

    #[test]
    fn reconnect_backoff_and_server_limit_are_preserved() {
        let mut p = Pipeline::default();
        let now = Instant::now();
        for seconds in [15, 30, 60] {
            p.failed(now, 0);
            assert_eq!(p.retry, Some(now + Duration::from_secs(seconds)));
        }
        let (tx, rx) = sync_channel(2);
        p.events = Some(rx);
        tx.send(Event::Limited(360)).unwrap();
        assert!(!p.poll(None, "unused", now));
        p.stop();
        assert_eq!(p.retry, Some(now + Duration::from_secs(360)));
        assert!(!p.online());
    }
}
