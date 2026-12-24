use super::*;
use crate::wire::{self, LOCAL};
use rosc::OscType;
use std::{fs, net::UdpSocket};

const A: &str = "avtr_00000000-0000-4000-8000-000000000001";
const B: &str = "avtr_00000000-0000-4000-8000-000000000002";

fn rig() -> (Engine, UdpSocket, HotReload) {
    let peer = UdpSocket::bind((LOCAL, 0)).unwrap();
    peer.set_read_timeout(Some(Duration::from_millis(150)))
        .unwrap();
    let port = peer.local_addr().unwrap().port();
    let dir = std::env::temp_dir().join(format!("vrcq-hot-{}-{port}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut e = Engine::new(dir.clone(), true).unwrap();
    e.dispatch(&json!({"op":"settings","hotReload":true}))
        .unwrap();
    e.connect().unwrap();
    e.discovered(port, Some(A.into()), Default::default());
    fs::remove_dir_all(dir).unwrap();
    let hot = HotReload {
        session: Some("test-session".into()),
        ..HotReload::default()
    };
    (e, peer, hot)
}

fn build(version: u64, file: u64) -> Reply {
    let data = json!({"id":A,"version":version,"unityPackages":[
        {"platform":"standalonewindows","assetUrl": format!("https://example.test/file/asset/{file}/file?t={version}")},
        {"platform":"android","assetUrl":format!("mobile-{version}")}
    ]});
    Reply::Avatar(Build::from_avatar(A, &data).unwrap())
}

fn deliver(hot: &mut HotReload, reply: Reply) {
    let (tx, rx) = sync_channel(1);
    assert!(tx.send(Ok(reply)).is_ok());
    hot.job = Some(rx);
}

fn expect_reload(peer: &UdpSocket) {
    let mut bytes = [0; 512];
    let n = peer.recv(&mut bytes).unwrap();
    let m = wire::decode(&bytes[..n]).unwrap().remove(0);
    assert_eq!(m.addr, "/avatar/change");
    assert_eq!(m.args, vec![OscType::String(A.into())]);
}

#[test]
fn approval_is_independent_of_the_avatar_watch() {
    let dir = std::env::temp_dir().join(format!("vrcq-link-{}", std::process::id()));
    let mut e = Engine::new(dir.clone(), true).unwrap();
    let mut hot = HotReload::default();
    let now = Instant::now();
    let interval = Duration::from_secs(5);
    e.connect().unwrap();
    e.discovered(9000, Some(A.into()), Default::default());
    assert!(!e.hot_reload_enabled());
    hot.accept(
        Ok(Reply::Device(Device {
            code: "private-device-code".into(),
            user_code: "TEST-123".into(),
            url: "https://example.test".into(),
            interval,
            expires: now + POLL,
        })),
        &mut e,
        now,
    );
    assert_eq!(hot.state(&e)["code"], "TEST-123");
    assert!(!hot.state(&e).to_string().contains("private-device-code"));
    assert!(hot.advance(&mut e, now).is_none());
    assert!(matches!(hot.advance(&mut e, now + interval),
        Some(Request::Approval(code)) if code == "private-device-code"));
    deliver(&mut hot, Reply::Linked("test-session".into()));
    assert!(hot.advance(&mut e, now + interval).is_none());
    assert!(hot.state(&e)["code"].is_null());
    assert!(hot.watch.is_none());
    e.dispatch(&json!({"op":"settings","hotReload":true}))
        .unwrap();
    assert!(matches!(
        hot.advance(&mut e, now + POLL),
        Some(Request::Avatar { .. })
    ));
    deliver(&mut hot, build(1, 1));
    e.dispatch(&json!({"op":"settings","hotReload":false}))
        .unwrap();
    assert!(hot.advance(&mut e, now + POLL * 2).is_none());
    assert!(hot.watch.is_none() && hot.job.is_none() && !hot.streaming());
    assert_eq!(hot.session.as_deref(), Some("test-session"));
    fs::remove_dir_all(dir).unwrap();
}

#[cfg(windows)]
#[test]
fn saved_session_survives_restart_until_unlinked_or_expired() {
    let dir = std::env::temp_dir().join(format!("vrcq-login-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut e = Engine::new(dir.clone(), false).unwrap();
    let mut hot = HotReload::default();
    hot.tick(&mut e);
    assert_eq!(hot.state(&e)["status"], "unlinked");
    let approved = || Ok(Reply::Linked("dummy-session".into()));
    let unlink = json!({"op":"unlinkCloud"});
    hot.accept(approved(), &mut e, Instant::now());
    assert_eq!(hot.state(&e)["status"], "linked");
    assert!(!hot.state(&e).to_string().contains("dummy-session"));
    hot = HotReload::default();
    hot.tick(&mut e);
    assert_eq!(hot.session.as_deref(), Some("dummy-session"));
    assert!(hot.watch.is_none() && hot.job.is_none());
    hot.account(&unlink, &e).unwrap();
    assert!(windows::load(&dir).is_none());
    hot.transient = true;
    hot.accept(approved(), &mut e, Instant::now());
    assert_eq!(hot.state(&e)["transient"], true);
    assert!(windows::load(&dir).is_none());
    hot.account(&unlink, &e).unwrap();
    hot.accept(approved(), &mut e, Instant::now());
    assert!(windows::load(&dir).is_some());
    hot.accept(Err(Error::Session), &mut e, Instant::now());
    assert_eq!(hot.state(&e)["status"], "expired");
    assert!(windows::load(&dir).is_none());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn windows_build_diff_requires_current_tree_and_is_sent_once() {
    let (mut e, peer, mut hot) = rig();
    let now = Instant::now();
    assert!(matches!(hot.advance(&mut e,now),Some(Request::Avatar{id,..}) if id==A));
    deliver(&mut hot, build(10, 1));
    assert!(hot.advance(&mut e, now).is_none());
    assert!(
        hot.advance(&mut e, now + POLL - Duration::from_secs(1))
            .is_none()
    );
    assert!(hot.advance(&mut e, now + POLL).is_some());
    deliver(&mut hot, build(11, 1));
    hot.advance(&mut e, now + POLL);
    assert!(!e.refresh);
    hot.advance(&mut e, now + POLL * 2);
    deliver(&mut hot, build(12, 2));
    let at = now + POLL * 2;
    hot.advance(&mut e, at);
    assert!(std::mem::take(&mut e.refresh));
    assert!(peer.recv(&mut [0; 100]).is_err());
    let port = peer.local_addr().unwrap().port();
    e.discovered(port, None, Default::default());
    hot.advance(&mut e, at);
    assert!(!e.refresh);
    e.discovered(port, Some(A.into()), Default::default());
    hot.advance(&mut e, at);
    expect_reload(&peer);
    // A same-ID OSC echo must not turn a second upload into a new baseline.
    wire::transmit(
        &peer,
        e.receive_port(),
        "/avatar/change",
        vec![OscType::String(A.into())],
    )
    .unwrap();
    e.tick();
    hot.advance(&mut e, at);
    assert_eq!(hot.state(&e)["version"], 12);
    e.refresh = false;
    for reply in [build(12, 2), build(10, 1)] {
        deliver(&mut hot, reply);
        hot.advance(&mut e, at);
        assert!(!e.refresh);
    }
    assert!(peer.recv(&mut [0; 100]).is_err());
    deliver(&mut hot, build(13, 3));
    hot.advance(&mut e, at);
    assert!(e.refresh);
    e.discovered(port, Some(B.into()), Default::default());
    hot.advance(&mut e, at);
    assert!(peer.recv(&mut [0; 100]).is_err());
    assert!(hot.state(&e)["version"].is_null());
}

#[test]
fn ignores_stale_requests_and_stops_on_pause_or_disconnect() {
    let (mut e, peer, mut hot) = rig();
    let now = Instant::now();
    hot.advance(&mut e, now);
    deliver(&mut hot, build(1, 1));
    hot.advance(&mut e, now);
    deliver(&mut hot, build(2, 2));
    for id in [B, A] {
        e.discovered(
            peer.local_addr().unwrap().port(),
            Some(id.into()),
            Default::default(),
        );
    }
    hot.advance(&mut e, now);
    assert!(hot.state(&e)["version"].is_null());
    assert!(e.reload_avatar(B).is_err());
    e.dispatch(&json!({"op":"pause","value":true})).unwrap();
    assert!(hot.advance(&mut e, now + POLL).is_none());
    assert!(e.reload_avatar(A).is_err());
    e.dispatch(&json!({"op":"pause","value":false})).unwrap();
    e.disconnected();
    assert!(hot.advance(&mut e, now + POLL).is_none());
    assert!(e.reload_avatar(A).is_err());
    assert!(peer.recv(&mut [0; 100]).is_err());
}

#[test]
fn enforces_retry_after_and_does_not_expose_the_session() {
    let (mut e, _, mut hot) = rig();
    let now = Instant::now();
    hot.advance(&mut e, now);
    hot.accept(Err(Error::Limited(300)), &mut e, now);
    assert!(hot.advance(&mut e, now + POLL * 4).is_none());
    assert!(hot.advance(&mut e, now + POLL * 5).is_some());
    assert!(!hot.state(&e).to_string().contains("test-session"));
}

#[test]
fn first_check_compares_server_build_time_with_local_wear_time() {
    for (elapsed, should_reload) in [(4, false), (30, true)] {
        let (mut e, peer, mut hot) = rig();
        let now = e.avatar_since() + Duration::from_secs(elapsed);
        hot.advance(&mut e, now);
        let mut build = Build::from_avatar(A, &json!({
            "id": A, "version": 71, "unityPackages": [
                {"platform":"standalonewindows","id":"unp_upload","created_at":"2026-12-20T12:00:00.000Z"}
            ]
        })).unwrap();
        build.date_from_server("Sun, 20 Dec 2026 12:00:10 GMT", now);
        deliver(&mut hot, Reply::Avatar(build));
        hot.advance(&mut e, now);
        assert_eq!(e.refresh, should_reload);
        if should_reload {
            e.discovered(
                peer.local_addr().unwrap().port(),
                Some(A.into()),
                Default::default(),
            );
            hot.advance(&mut e, now);
            expect_reload(&peer);
        }
    }
}

// A pong on the same socket proves the worker has consumed all prior frames.
fn push(ws: &mut tungstenite::WebSocket<std::net::TcpStream>, messages: &[Value]) {
    use tungstenite::Message;
    for message in messages {
        ws.send(Message::text(message.to_string())).unwrap();
    }
    ws.send(Message::Ping(Default::default())).unwrap();
    assert!(matches!(ws.read().unwrap(), Message::Pong(_)));
}

fn upload(id: &str) -> Value {
    let body = json!({"contentType":"avatar", "actionType":"created", "fileId":id});
    json!({"type":"content-refresh","content":body.to_string()})
}

#[test]
fn pipeline_wakes_only_a_metadata_check_and_coalesces_bursts() {
    let (mut e, peer, mut hot) = rig();
    let now = Instant::now();
    let mut ws = hot.pipeline.local();
    push(
        &mut ws,
        &[
            json!({"type":"user-update","content":{"contentType":"avatar"}}),
            json!({"type":"content-refresh","content":"invalid"}),
            json!({"type":"content-refresh","content":{"contentType":"world"}}),
            json!({"type":"content-refresh","content":{"contentType":"avatar","actionType":"deleted"}}),
            upload(B),
        ],
    );
    assert!(hot.advance(&mut e, now).is_some());
    deliver(&mut hot, build(1, 1));
    hot.advance(&mut e, now);
    assert!(hot.streaming());
    assert!(hot.advance(&mut e, now + POLL).is_none());
    assert!(hot.advance(&mut e, now + POLL * 2).is_none());
    let alert = now + POLL * 2;
    push(&mut ws, &[upload(A), upload(A), upload(A)]);
    assert!(hot.advance(&mut e, alert).is_none());
    assert!(
        hot.advance(&mut e, alert + Duration::from_secs(1))
            .is_none()
    );
    assert!(matches!(hot.advance(&mut e,alert+SETTLE),Some(Request::Avatar{id,..}) if id==A));
    // The server can notify for an Android upload. A hint alone never sends OSC.
    deliver(&mut hot, build(2, 1));
    assert!(hot.advance(&mut e, alert + SETTLE).is_none());
    assert!(!e.refresh);
    let upload_at = alert + Duration::from_secs(15);
    push(
        &mut ws,
        &[json!({"type":"content-refresh","content":{"contentType":"avatar","fileId":"file_abc"}})],
    );
    assert!(hot.advance(&mut e, upload_at).is_none());
    let at = upload_at + SETTLE;
    assert!(matches!(hot.advance(&mut e,at),Some(Request::Avatar{id,..}) if id==A));
    deliver(&mut hot, build(3, 2));
    assert!(hot.advance(&mut e, at).is_none());
    assert!(e.refresh);
    e.discovered(
        peer.local_addr().unwrap().port(),
        Some(A.into()),
        Default::default(),
    );
    hot.advance(&mut e, at);
    expect_reload(&peer);
    assert!(
        hot.advance(&mut e, at + RECONCILE - Duration::from_secs(1))
            .is_none()
    );
    assert!(hot.advance(&mut e, at + RECONCILE).is_some());
    assert!(peer.recv(&mut [0; 100]).is_err());
}

#[test]
fn pipeline_obeys_backoff_drops_pending_hints_and_closes_on_pause() {
    let (mut e, peer, mut hot) = rig();
    let mut ws = hot.pipeline.local();
    push(&mut ws, &[]);
    let now = Instant::now();
    assert!(hot.advance(&mut e, now).is_some());
    hot.accept(Err(Error::Limited(180)), &mut e, now);
    push(&mut ws, &[upload(A)]);
    assert!(hot.advance(&mut e, now).is_none());
    assert!(hot.advance(&mut e, now + POLL * 2).is_none());
    let at = now + POLL * 3;
    assert!(hot.advance(&mut e, at).is_some());
    deliver(&mut hot, build(1, 1));
    hot.advance(&mut e, at);
    push(&mut ws, &[upload(A)]);
    hot.advance(&mut e, at);
    e.discovered(
        peer.local_addr().unwrap().port(),
        Some(B.into()),
        Default::default(),
    );
    assert!(hot.advance(&mut e, at + MIN_GAP).is_none());
    assert!(hot.streaming());
    e.dispatch(&json!({"op":"pause","value":true})).unwrap();
    assert!(hot.advance(&mut e, at + POLL).is_none());
    assert!(!hot.streaming());
    assert!(matches!(
        ws.read(),
        Err(tungstenite::Error::Protocol(_))
            | Err(tungstenite::Error::ConnectionClosed)
            | Err(tungstenite::Error::Io(_))
    ));
    assert!(peer.recv(&mut [0; 100]).is_err());
}

#[test]
fn idle_hour_and_pipeline_outage_use_different_check_intervals() {
    let (mut e, _, mut hot) = rig();
    let now = Instant::now();
    let mut ws = hot.pipeline.local();
    push(&mut ws, &[]);
    assert!(hot.advance(&mut e, now).is_some());
    deliver(&mut hot, build(1, 1));
    hot.advance(&mut e, now);
    let mut count = 0;
    for second in 1..=3600 {
        let at = now + Duration::from_secs(second);
        if hot.advance(&mut e, at).is_some() {
            count += 1;
            deliver(&mut hot, build(1, 1));
        }
    }
    assert_eq!(count, 6);
    let end = now + Duration::from_secs(3600);
    hot.advance(&mut e, end);
    ws.close(None).unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while hot.streaming() {
        assert!(Instant::now() < deadline);
        assert!(hot.advance(&mut e, end).is_none());
        thread::sleep(Duration::from_millis(1));
    }
    assert!(
        hot.advance(&mut e, end + POLL - Duration::from_secs(1))
            .is_none()
    );
    assert!(hot.advance(&mut e, end + POLL).is_some());
}
