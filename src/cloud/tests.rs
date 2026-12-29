use super::*;
use tiny_http::{Header, Method, Response, Server};

const AVATAR: &str = "avtr_00000000-0000-4000-8000-000000000001";
const HERE: &str = "wrld_a:1~hidden(usr_me)~region(jp)";

type Route = fn(&Method, &str, &str) -> (u16, String);

/// Answers like VRChat and records what was asked.
fn serve(route: Route) -> (Cloud, Receiver<String>) {
    let server = Server::http("127.0.0.1:0").unwrap();
    let base = format!("http://{}", server.server_addr());
    let (tx, rx) = std::sync::mpsc::channel();
    let address = base.clone();
    thread::spawn(move || {
        while let Ok(mut request) = server.recv() {
            let mut body = String::new();
            request.as_reader().read_to_string(&mut body).unwrap();
            let url = request.url().to_owned();
            let cookie = request
                .headers()
                .iter()
                .any(|h| h.field.equiv("Cookie") && h.value == "auth=test-session");
            let line = format!("{} {url} {body}", request.method());
            if tx
                .send(format!("{}{line}", if cookie { "" } else { "anonymous " }))
                .is_err()
            {
                return;
            }
            let (status, text) = route(request.method(), &url, &body);
            let reply = Response::from_string(match status {
                302 => String::new(),
                _ => text.clone(),
            })
            .with_status_code(status);
            let reply = match status {
                302 => reply.with_header(
                    Header::from_bytes("Location", format!("{address}{text}")).unwrap(),
                ),
                429 => reply.with_header(Header::from_bytes("Retry-After", "300").unwrap()),
                _ => reply,
            };
            let _ = request.respond(reply);
        }
    });
    let http = ureq::Agent::config_builder()
        .proxy(None)
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(5)))
        .build()
        .into();
    let cloud = Cloud {
        client: Some(Client {
            http,
            base,
            auth: "test-session".into(),
        }),
        ..Cloud::default()
    };
    (cloud, rx)
}

/// Runs until nothing is in flight or due.
fn settle(cloud: &mut Cloud, now: Instant) {
    let deadline = Instant::now() + Duration::from_secs(8);
    loop {
        cloud.advance(now);
        if cloud.job.is_none() && cloud.picture_job.is_none() {
            return;
        }
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(2));
    }
}

fn log(rx: &Receiver<String>) -> Vec<String> {
    rx.try_iter().collect()
}

fn vrchat(method: &Method, url: &str, _: &str) -> (u16, String) {
    let path = url.split('?').next().unwrap();
    let body = match (method, path) {
        (Method::Get, "/auth/user/notifications") => json!([
            {"id":"not_1","type":"invite","senderUserId":"usr_f","senderUsername":"Friend","message":"",
             "details":json!({"worldId":HERE,"worldName":"Home","inviteMessage":"Come"}).to_string()},
            {"id":"not_2","type":"friendRequest","senderUserId":"usr_g","senderUsername":"New","details":"{}"},
            {"id":"bad/../id","type":"invite"}
        ]),
        (Method::Get, "/auth/user") => json!({"id":"usr_me","displayName":"Me","status":"active",
            "statusDescription":"hi","currentAvatar":AVATAR,"date_joined":"2020-01-02",
            "tags":["system_trust_basic","system_trust_known","system_supporter","language_jpn"],
            "friends":["usr_f","usr_p"],"onlineFriends":["usr_f"],"obfuscatedEmail":"p***@example.test",
            "iconUrl":"https://api.vrchat.cloud/api/1/file/file_me/4/file","email":"private@example.test",
            "presence":{"world":"wrld_a","instance":"1~hidden(usr_me)~region(jp)"}}),
        (Method::Get, "/profile/usr_me") => json!({"id":"usr_me","bio":"About me",
            "bioLinks":["https://example.org/me",""],
            "badges":[{"badgeName":"Early"},{"badgeName":"Secret","hidden":true}]}),
        (Method::Get, "/auth/user/friends") => json!([
            {"id":"usr_f","displayName":"Friend","status":"join me","location":HERE,
             "userIcon":"https://api.vrchat.cloud/api/1/file/file_icon/2/file"},
            {"id":"usr_p","displayName":"Hidden","status":"busy","location":"private",
             "currentAvatarThumbnailImageUrl":"https://example.test/tracker.png"}
        ]),
        (Method::Get, "/worlds/wrld_a") => json!({"id":"wrld_a","name":"Home"}),
        (Method::Get, p) if p == format!("/avatars/{AVATAR}") => json!({"id":AVATAR,"name":"Mine"}),
        (Method::Get, "/avatars") => json!([{"id":AVATAR,"name":"Mine","releaseStatus":"private",
            "thumbnailImageUrl":"https://api.vrchat.cloud/api/1/image/file_a/1/256",
            "performance":{"standalonewindows":"Good"},
            "unityPackages":[{"platform":"standalonewindows"},{"platform":"android"},
                {"platform":"ios","variant":"impostor"}]}]),
        (Method::Get, "/worlds/recent" | "/worlds/favorites" | "/avatars/favorites") => json!([]),
        (Method::Post, "/instances") => json!({"location":"wrld_a:77~private(usr_me)~region(jp)"}),
        (Method::Get, "/image/file_a/1/256") => return (302, "/signed.png".into()),
        (Method::Get, "/image/file_gone/1/256") => return (404, "{}".into()),
        (Method::Get, "/signed.png") => return (200, "\u{0}".into()),
        (Method::Post | Method::Put, _) => return (200, String::new()),
        _ => return (404, "{}".into()),
    };
    (200, body.to_string())
}

#[test]
fn lists_load_only_for_the_open_page_and_only_when_due() {
    let (mut cloud, rx) = serve(vrchat);
    let now = Instant::now();
    settle(&mut cloud, now);
    assert_eq!(log(&rx), ["GET /auth/user/notifications?n=100 "]);
    assert_eq!(cloud.state(&json!({}))["count"], 2);

    cloud.state(&json!({"cloud":"wardrobe"}));
    settle(&mut cloud, now);
    let asked = log(&rx);
    assert_eq!(asked.len(), 2, "{asked:?}");
    let state = cloud.state(&json!({"cloud":"wardrobe"}));
    let mine = &state["lists"]["mine"][0];
    assert_eq!(mine["image"], "file_a/1");
    assert_eq!(mine["platforms"], json!(["standalonewindows", "android"]));
    assert_eq!(mine["rating"], "Good");
    assert_eq!(state["lists"]["favorites"], json!([]));
    // The panel already has this revision.
    let known = json!({"cloud":"wardrobe","cloudKnown":state["revision"]});
    assert!(cloud.state(&known)["lists"].is_null());
    settle(&mut cloud, now);
    assert!(log(&rx).is_empty());

    // Another page asks for its own lists. Those at hand are not requested again.
    cloud.state(&json!({"cloud":"worlds"}));
    settle(&mut cloud, now);
    assert_eq!(
        log(&rx),
        [
            "GET /worlds/recent?n=50 ",
            "GET /worlds/favorites?n=100&offset=0 "
        ]
    );
    let lists = &cloud.state(&json!({"cloud":"worlds"}))["lists"];
    assert!(lists["recent"].is_array());
    cloud.state(&json!({"cloud":"wardrobe"}));
    settle(&mut cloud, now);
    assert!(log(&rx).is_empty());

    // A refresh still keeps a gap between requests.
    cloud.refresh("wardrobe");
    settle(&mut cloud, now + GAP / 2);
    assert!(log(&rx).is_empty());
    cloud.page = Some(("wardrobe".into(), now + GAP));
    settle(&mut cloud, now + GAP);
    assert_eq!(log(&rx).len(), 2);
}

#[test]
fn the_user_page_loads_only_the_own_profile() {
    let (mut cloud, rx) = serve(vrchat);
    cloud.state(&json!({"cloud":"user"}));
    settle(&mut cloud, Instant::now());
    let state = cloud.state(&json!({"cloud":"user"}));
    let me = &state["lists"]["me"];
    assert_eq!(
        (&me["name"], &me["bio"], &me["image"]),
        (&json!("Me"), &json!("About me"), &json!("file_me/4"))
    );
    assert_eq!(
        json!([
            me["trust"],
            me["plus"],
            me["languages"],
            me["friends"],
            me["online"],
            me["badges"]
        ]),
        json!(["user", true, ["jpn"], 2, 1, ["Early"]])
    );
    assert_eq!(me["links"], json!(["https://example.org/me"]));
    assert_eq!(me["avatarName"], "Mine");
    assert_eq!(state["worlds"]["wrld_a"], "Home");
    assert!(!state.to_string().contains("example.test"));
    assert!(state["lists"]["friends"].is_null());
    assert!(!state.to_string().contains("private@example.test"));
    log(&rx);
}

#[test]
fn a_refused_profile_is_unknown_and_never_looks_blank() {
    let me = |cloud: &mut Cloud| {
        cloud.state(&json!({"cloud":"user"}));
        settle(cloud, Instant::now());
        cloud.state(&json!({"cloud":"user"}))["lists"]["me"].clone()
    };
    let (mut cloud, _rx) = serve(|method, url, body| {
        if url.starts_with("/profile/") {
            return (404, "{}".into());
        }
        vrchat(method, url, body)
    });
    let shown = me(&mut cloud);
    assert_eq!(
        (&shown["name"], &shown["bio"]),
        (&json!("Me"), &Value::Null)
    );
    let (mut cloud, _rx) = serve(|_, _, _| (403, "{}".into()));
    assert!(me(&mut cloud).is_null());
}

#[test]
fn friends_show_world_names_and_never_foreign_addresses() {
    let (mut cloud, rx) = serve(vrchat);
    let now = Instant::now();
    cloud.state(&json!({"cloud":"friends"}));
    settle(&mut cloud, now);
    let state = cloud.state(&json!({"cloud":"friends"}));
    let friends = &state["lists"]["friends"];
    assert_eq!(friends[0]["location"], HERE);
    assert_eq!(friends[0]["image"], "file_icon/2");
    assert_eq!(friends[1]["place"], "private");
    assert_eq!(friends[1]["location"], "");
    assert!(friends[1]["image"].is_null());
    assert_eq!(state["worlds"]["wrld_a"], "Home");
    let notes = state["lists"]["notifications"].as_array().unwrap();
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0]["message"], "Come");
    let text = state.to_string();
    assert!(!text.contains("private@example.test") && !text.contains("test-session"));
    log(&rx);

    // Events mark lists, but friends moving around do not cause a request each.
    let all = Feed {
        friends: true,
        notifications: true,
    };
    cloud.changed(all);
    settle(&mut cloud, now + Duration::from_secs(2));
    assert!(log(&rx).is_empty());
    cloud.page = Some(("friends".into(), now + FRIEND_GAP));
    settle(&mut cloud, now + FRIEND_GAP);
    let asked = log(&rx);
    assert_eq!(asked.len(), 2, "the world name is cached: {asked:?}");
}

#[test]
fn actions_send_exactly_what_was_pressed() {
    let (mut cloud, rx) = serve(vrchat);
    let now = Instant::now();
    settle(&mut cloud, now);
    log(&rx);
    let mut act = |cmd: Value| {
        cloud.act(&cmd).unwrap();
        assert!(cloud.act(&cmd).is_err(), "one at a time");
        settle(&mut cloud, now);
        let state = cloud.state(&json!({"cloud":"friends"}));
        // Only the action itself, not the lists of the page just named.
        cloud.page = None;
        assert!(state["outcome"]["error"].is_null(), "{state}");
        log(&rx)
    };
    assert_eq!(
        act(json!({"action":"accept","target":"not_2"})),
        ["PUT /auth/user/notifications/not_2/accept {}"]
    );
    assert_eq!(
        act(json!({"action":"join","location":HERE})),
        [format!("POST /invite/myself/to/{HERE} {{}}")]
    );
    assert_eq!(
        act(json!({"action":"invite","target":"usr_f"})),
        [
            "GET /auth/user ".to_owned(),
            format!("POST /invite/usr_f {}", json!({"instanceId":HERE}))
        ]
    );
    assert_eq!(
        act(json!({"action":"profile","status":"ask me","message":"撮影中","bio":"a\nb"}))[1..],
        [
            format!("PUT /profile/usr_me {}", json!({"bio":"a\nb"})),
            format!(
                "PUT /users/usr_me {}",
                json!({"status":"ask me","statusDescription":"撮影中"})
            )
        ]
    );
    assert_eq!(
        act(json!({"action":"profile","bio":""}))[1..],
        [format!("PUT /profile/usr_me {}", json!({"bio":""}))]
    );
    let opened = act(json!({"action":"open","world":"wrld_a","access":"private+","region":"jp"}));
    let body: Value =
        serde_json::from_str(opened[1].strip_prefix("POST /instances ").unwrap()).unwrap();
    assert_eq!(
        body,
        json!({"worldId":"wrld_a","type":"private","ownerId":"usr_me","canRequestInvite":true,"region":"jp"})
    );
    assert_eq!(
        opened[2],
        "POST /invite/myself/to/wrld_a:77~private(usr_me)~region(jp) {}"
    );
    assert_eq!(cloud.state(&json!({}))["count"], 1);

    for bad in [
        json!({"action":"accept","target":"../avatars"}),
        json!({"action":"join","location":"wrld_a:1/../../x"}),
        json!({"action":"join","location":"private"}),
        json!({"action":"profile","status":"offline"}),
        json!({"action":"profile"}),
        json!({"action":"profile","bio":"x".repeat(513)}),
        json!({"action":"profile","status":"busy","message":"x".repeat(33)}),
        json!({"action":"open","world":"wrld_a","access":"group","region":"jp"}),
        json!({"action":"delete","target":"usr_f"}),
    ] {
        assert!(cloud.act(&bad).is_err(), "{bad}");
    }
}

#[test]
fn limits_stop_everything_and_a_rejected_session_is_reported_once() {
    let (mut cloud, rx) = serve(|_, _, _| (429, "{}".into()));
    let now = Instant::now();
    settle(&mut cloud, now);
    assert_eq!(log(&rx).len(), 1);
    assert_eq!(cloud.limited(), Some(now + Duration::from_secs(300)));
    assert!(
        cloud
            .act(&json!({"action":"dismiss","target":"not_1"}))
            .is_err()
    );
    cloud.images(&json!(["file_a/1"]));
    cloud.state(&json!({"cloud":"worlds"}));
    settle(&mut cloud, now + Duration::from_secs(1));
    assert!(log(&rx).is_empty());

    let (mut cloud, _rx) = serve(|_, _, _| (401, "{}".into()));
    settle(&mut cloud, now);
    assert!(cloud.rejected());
    assert!(!cloud.rejected());
    cloud.link(None);
    assert!(cloud.state(&json!({"cloud":"friends"})).is_null());
}

#[test]
fn pictures_drop_the_cookie_on_redirect_and_missing_ones_are_not_retried() {
    let (mut cloud, rx) = serve(vrchat);
    let now = Instant::now();
    settle(&mut cloud, now);
    log(&rx);
    let keys = json!(["file_a/1", "file_gone/1", "../secret", "file_a/x"]);
    assert_eq!(cloud.images(&keys), json!({}));
    settle(&mut cloud, now);
    assert_eq!(
        log(&rx),
        [
            "GET /image/file_a/1/256 ",
            "anonymous GET /signed.png ",
            "GET /image/file_gone/1/256 "
        ]
    );
    // The mock's body is not a picture, so both are known to be empty.
    assert_eq!(cloud.images(&keys), json!({"file_a/1":"","file_gone/1":""}));
    settle(&mut cloud, now);
    assert!(log(&rx).is_empty());
}

#[test]
fn an_action_is_sent_now_or_refused_but_never_later() {
    let join = json!({"action":"join","location":HERE});
    let now = Instant::now();
    // A failed list waits before the next try. What the user presses does not.
    let (mut cloud, rx) = serve(|method, url, body| match method {
        Method::Get => (500, "{}".into()),
        _ => vrchat(method, url, body),
    });
    settle(&mut cloud, now);
    log(&rx);
    cloud.act(&join).unwrap();
    settle(&mut cloud, now);
    assert_eq!(log(&rx).len(), 1);

    // A limit from another request refuses at once.
    let (mut cloud, rx) = serve(vrchat);
    settle(&mut cloud, now);
    log(&rx);
    let until = now + Duration::from_secs(3600);
    cloud.hold(until);
    assert!(cloud.act(&join).is_err());
    assert_eq!(cloud.state(&json!({"cloud":"friends"}))["error"], "limited");

    // So does one that comes while the action waits for its turn.
    cloud.limit = None;
    cloud.act(&join).unwrap();
    cloud.hold(until);
    cloud.page = None;
    settle(&mut cloud, now);
    settle(&mut cloud, until + Duration::from_secs(1));
    assert!(!cloud.acting());
    assert!(matches!(
        cloud.outcome,
        Some((1, _, Some(Error::Limited(_))))
    ));
    assert!(log(&rx).iter().all(|line| line.starts_with("GET ")));
}
