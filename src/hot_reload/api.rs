//! Avatar metadata, sign-in checks and device authorization, and the HTTP client the lists share. Asset URLs identify a build and are never fetched.
use crate::model::avatar_id;
use qrcode::{Color, QrCode};
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use time::{
    OffsetDateTime,
    format_description::well_known::{Rfc2822, Rfc3339},
};

pub(crate) const USER_AGENT: &str = concat!(
    "VRCQ/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/geniro-art/VRCQ)"
);

/// A sign-in that the VRChat mobile app approves by scanning a QR code.
pub(super) struct Device {
    pub code: String,
    pub user_code: String,
    pub qr: Value,
    pub interval: Duration,
    pub expires: Instant,
}

#[derive(Debug, PartialEq)]
pub(super) struct Build {
    pub version: u64,
    asset: String,
    created: String,
    published: Option<Instant>,
}

impl Build {
    // Use the server's clock for both timestamps. Counting backwards from
    // request start makes the estimate conservative even on a slow connection.
    pub fn date_from_server(&mut self, date: &str, started: Instant) {
        if let (Ok(server), Ok(created)) = (
            OffsetDateTime::parse(date, &Rfc2822),
            OffsetDateTime::parse(&self.created, &Rfc3339),
        ) && let Ok(age) = Duration::try_from(server - created)
        {
            self.published = started.checked_sub(age + Duration::from_secs(2));
        }
    }

    pub fn uploaded_after(&self, since: Instant) -> bool {
        self.published.is_some_and(|at| at > since)
    }

    pub fn older_than(&self, previous: &Self) -> bool {
        self.version < previous.version || self.created < previous.created
    }

    pub fn changed(&self, previous: &Self) -> bool {
        self.asset != previous.asset
    }

    pub fn from_avatar(id: &str, data: &Value) -> Result<Self, Error> {
        if data["id"] != id || !avatar_id(id) {
            return Err(Error::Invalid);
        }
        // Android uploads, avatar descriptions and thumbnails may increment the
        // overall avatar version without changing the Windows bundle.
        let package = data["unityPackages"]
            .as_array()
            .ok_or(Error::Invalid)?
            .iter()
            .filter(|p| {
                p["platform"] == "standalonewindows"
                    && !p["variant"]
                        .as_str()
                        .is_some_and(|v| v.contains("impostor"))
            })
            .max_by_key(|p| (p["created_at"].as_str(), p["unitySortNumber"].as_u64()))
            .ok_or(Error::NoWindows)?;
        if matches!(
            package["scanStatus"].as_str(),
            Some("pending" | "queued" | "scanning" | "failed" | "blocked")
        ) {
            return Err(Error::NoWindows);
        }
        let asset = package["assetUrl"]
            .as_str()
            .map(|url| url.split(['?', '#']).next().unwrap_or_default())
            .filter(|url| !url.is_empty())
            .or_else(|| package["id"].as_str().filter(|id| id.starts_with("unp_")))
            .ok_or(Error::Invalid)?;
        Ok(Self {
            version: data["version"].as_u64().ok_or(Error::Invalid)?,
            published: None,
            asset: asset.to_owned(),
            created: package["created_at"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
        })
    }
}

pub(super) enum Request {
    Link,
    Approval(String),
    /// VRChat issues the cookie before two-factor authentication completes.
    Verify(String),
    Avatar {
        id: String,
        auth: String,
    },
}

pub(super) enum Reply {
    Device(Device),
    Pending,
    Linked(String),
    Avatar(Build),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Error {
    Session,
    Limited(u64),
    Network,
    Invalid,
    NoWindows,
    Unavailable,
    Window,
    Expired,
    Unconfirmed,
    /// The user is in no world that others could be invited to.
    Nowhere,
}

pub(crate) fn valid_cookie(value: &str) -> bool {
    (1..=2048).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_+.~%=".contains(&b))
}

/// The dark modules as an SVG path, one unit per module, without the margin.
fn qr(text: &str) -> Result<Value, Error> {
    let code = QrCode::new(text).map_err(|_| Error::Invalid)?;
    let size = code.width();
    let path: String = code
        .to_colors()
        .iter()
        .enumerate()
        .filter(|(_, c)| **c == Color::Dark)
        .map(|(i, _)| format!("M{} {}h1v1h-1z", i % size, i / size))
        .collect();
    Ok(json!({"size":size,"path":path}))
}

fn device(data: &Value) -> Result<Device, Error> {
    let code = data["deviceCode"]
        .as_str()
        .filter(|s| !s.is_empty())
        .ok_or(Error::Invalid)?;
    let user_code = data["userCode"]
        .as_str()
        .filter(|s| (1..=40).contains(&s.len()))
        .filter(|s| s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
        .ok_or(Error::Invalid)?;
    let seconds = data["expiresIn"].as_u64().ok_or(Error::Invalid)?.min(900);
    let interval = data["interval"]
        .as_u64()
        .ok_or(Error::Invalid)?
        // VRChat limits these checks per address and hour, well below what its
        // own five-second interval would use.
        .clamp(10, 900);
    Ok(Device {
        code: code.into(),
        user_code: user_code.into(),
        // Construct the link locally. Never show a URL supplied by a response.
        // Only the mobile app handles this page. Browsers are sent elsewhere.
        qr: qr(&format!(
            "https://vrchat.com/home/device?code={user_code}&source=app"
        ))?,
        interval: Duration::from_secs(interval),
        expires: Instant::now() + Duration::from_secs(seconds),
    })
}

pub(crate) const API: &str = "https://api.vrchat.cloud/api/1";

/// Redirects are never followed, so a cookie cannot leave for another host.
pub(crate) fn agent() -> ureq::Agent {
    let builder = ureq::Agent::config_builder()
        .user_agent(USER_AGENT)
        .proxy(None)
        .http_status_as_error(false)
        .max_redirects(0)
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(10)));
    #[cfg(windows)]
    let builder = {
        use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
        builder.tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
    };
    builder.build().into()
}

/// The seconds VRChat asks to wait, or two minutes when it gives none.
pub(super) fn retry_after(headers: &ureq::http::HeaderMap) -> u64 {
    headers
        .get("Retry-After")
        .and_then(|v| v.to_str().ok()?.parse().ok())
        .unwrap_or(120)
}

/// Sorts an unsuccessful response into what the caller can do about it.
pub(crate) fn check(response: &ureq::http::Response<ureq::Body>) -> Result<(), Error> {
    match response.status().as_u16() {
        200..=299 => Ok(()),
        401 => Err(Error::Session),
        403 | 404 => Err(Error::Unavailable),
        429 => Err(Error::Limited(retry_after(response.headers()))),
        _ => Err(Error::Network),
    }
}

impl Request {
    pub fn run(self) -> Result<Reply, Error> {
        self.send(&agent(), API)
    }

    fn send(&self, client: &ureq::Agent, base: &str) -> Result<Reply, Error> {
        let started = Instant::now();
        let mut response = match self {
            Self::Link => client.post(format!("{base}/auth/device/code")).send_empty(),
            Self::Approval(code) => client
                .post(format!("{base}/auth/device/status"))
                .header("Content-Type", "application/json")
                .send(json!({"deviceCode":code}).to_string().as_bytes()),
            Self::Verify(auth) if valid_cookie(auth) => client
                .get(format!("{base}/auth/user"))
                .header("Cookie", format!("auth={auth}"))
                .call(),
            Self::Avatar { id, auth } if avatar_id(id) && valid_cookie(auth) => client
                .get(format!("{base}/avatars/{id}"))
                .header("Cookie", format!("auth={auth}"))
                .call(),
            _ => return Err(Error::Invalid),
        }
        .map_err(|_| Error::Network)?;
        match response.status().as_u16() {
            401 if matches!(self, Self::Verify(_)) => return Ok(Reply::Pending),
            400 if matches!(self, Self::Approval(_)) => return Err(Error::Expired),
            _ => check(&response)?,
        }
        let bytes = response
            .body_mut()
            .with_config()
            .limit(1024 * 1024)
            .read_to_vec()
            .map_err(|_| Error::Network)?;
        let data: Value = serde_json::from_slice(&bytes).map_err(|_| Error::Invalid)?;
        match self {
            Self::Link => Ok(Reply::Device(device(&data)?)),
            Self::Approval(_) if data["user"].is_object() => {
                let auth = response
                    .headers()
                    .get_all("set-cookie")
                    .iter()
                    .find_map(|header| {
                        header
                            .to_str()
                            .ok()?
                            .split(';')
                            .next()?
                            .trim()
                            .strip_prefix("auth=")
                            .filter(|value| valid_cookie(value))
                    })
                    .ok_or(Error::Invalid)?;
                Ok(Reply::Linked(auth.to_owned()))
            }
            Self::Approval(_) if data["status"] == "pending" => Ok(Reply::Pending),
            Self::Approval(_) => Err(Error::Expired),
            Self::Verify(_) if data["requiresTwoFactorAuth"].is_array() => Ok(Reply::Pending),
            Self::Verify(auth) if data["id"].as_str().is_some_and(|id| !id.is_empty()) => {
                Ok(Reply::Linked(auth.clone()))
            }
            Self::Verify(_) => Err(Error::Invalid),
            Self::Avatar { id, .. } => {
                let mut build = Build::from_avatar(id, &data)?;
                if let Some(date) = response.headers().get("Date").and_then(|h| h.to_str().ok()) {
                    build.date_from_server(date, started);
                }
                Ok(Reply::Avatar(build))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_http::{Header, Method, Response, Server};

    const ID: &str = "avtr_00000000-0000-4000-8000-000000000001";

    #[test]
    fn selects_newest_windows_package_and_rejects_unusable_builds() {
        let mut data = json!({"id":ID,"version":9, "unityPackages":[
            {"id":"unp_latest","platform":"standalonewindows","created_at":"2026-12-01"},
            {"platform":"standalonewindows","created_at":"2026-12-02","variant":"impostor"},
            {"id":"unp_old","platform":"standalonewindows","created_at":"2026-01-01"}
        ]});
        let current = Build::from_avatar(ID, &data).unwrap();
        assert_eq!(current.asset, "unp_latest");
        data["unityPackages"][0]["scanStatus"] = json!("pending");
        assert_eq!(Build::from_avatar(ID, &data), Err(Error::NoWindows));
        data["unityPackages"] = json!([{"platform":"android"}]);
        assert_eq!(Build::from_avatar(ID, &data), Err(Error::NoWindows));
        data["id"] = json!("different");
        assert_eq!(Build::from_avatar(ID, &data), Err(Error::Invalid));
    }

    #[test]
    fn link_and_read_metadata_over_mock_http() {
        let server = Server::http("127.0.0.1:0").unwrap();
        let address = format!("http://{}", server.server_addr());
        let worker = std::thread::spawn(move || {
            let receive = || {
                server
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap()
                    .unwrap()
            };
            let start = receive();
            assert_eq!(start.method(), &Method::Post);
            assert_eq!(start.url(), "/auth/device/code");
            start
                .respond(Response::from_string(
                    json!({"userCode":"TEST-123","deviceCode":"dc_private",
                        "expiresIn":300,"interval":5})
                    .to_string(),
                ))
                .unwrap();
            for step in 0..3 {
                let mut check = receive();
                assert_eq!(check.method(), &Method::Post);
                assert_eq!(check.url(), "/auth/device/status");
                let body: Value = serde_json::from_reader(check.as_reader()).unwrap();
                assert_eq!(body, json!({"deviceCode":"dc_private"}));
                let response = match step {
                    0 => Response::from_string(r#"{"status":"pending"}"#),
                    1 => Response::from_string(r#"{"user":{"id":"usr_test"}}"#).with_header(
                        Header::from_bytes(
                            "Set-Cookie",
                            "auth=authcookie_phone; Path=/; Secure; HttpOnly",
                        )
                        .unwrap(),
                    ),
                    _ => Response::from_string(r#"{"error":{"message":"expired_token"}}"#)
                        .with_status_code(400),
                };
                check.respond(response).unwrap();
            }
            for (status, body) in [
                (401, json!({"error":{"message":"Missing Credentials"}})),
                (200, json!({"requiresTwoFactorAuth":["totp","otp"]})),
                (200, json!({"id":"usr_test"})),
            ] {
                let check = receive();
                assert_eq!(check.method(), &Method::Get);
                assert_eq!(check.url(), "/auth/user");
                assert!(
                    check
                        .headers()
                        .iter()
                        .any(|h| h.field.equiv("Cookie") && h.value == "auth=authcookie_test")
                );
                check
                    .respond(Response::from_string(body.to_string()).with_status_code(status))
                    .unwrap();
            }
            let avatar = receive();
            assert_eq!(avatar.method(), &Method::Get);
            assert_eq!(avatar.url(), format!("/avatars/{ID}"));
            assert!(
                avatar
                    .headers()
                    .iter()
                    .any(|h| h.field.equiv("Cookie") && h.value == "auth=authcookie_test")
            );
            avatar
                .respond(Response::from_string(
                    json!({"id":ID,"version":1,
                "unityPackages":[{"platform":"standalonewindows","id":"unp_1"}]})
                    .to_string(),
                ))
                .unwrap();
            receive()
                .respond(
                    Response::empty(429)
                        .with_header(Header::from_bytes("Retry-After", "240").unwrap()),
                )
                .unwrap();
            receive().respond(Response::empty(401)).unwrap();
        });
        let client = ureq::Agent::config_builder()
            .proxy(None)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(5)))
            .build()
            .into();
        let send = |r: Request| r.send(&client, &address);
        let Reply::Device(d) = send(Request::Link).unwrap() else {
            panic!()
        };
        assert_eq!(d.user_code, "TEST-123");
        assert_eq!(d.interval, Duration::from_secs(10));
        let approve = || send(Request::Approval(d.code.clone()));
        assert!(matches!(approve(), Ok(Reply::Pending)));
        assert!(matches!(approve(), Ok(Reply::Linked(auth)) if auth == "authcookie_phone"));
        assert!(matches!(approve(), Err(Error::Expired)));
        let verify = || send(Request::Verify("authcookie_test".into())).unwrap();
        assert!(matches!(verify(), Reply::Pending));
        assert!(matches!(verify(), Reply::Pending));
        let Reply::Linked(auth) = verify() else {
            panic!()
        };
        assert!(matches!(
            send(Request::Verify("bad;cookie".into())),
            Err(Error::Invalid)
        ));
        let read = || {
            send(Request::Avatar {
                id: ID.into(),
                auth: auth.clone(),
            })
        };
        assert!(matches!(read(),Ok(Reply::Avatar(b)) if b.asset=="unp_1"));
        assert!(matches!(read(), Err(Error::Limited(240))));
        assert!(matches!(read(), Err(Error::Session)));
        worker.join().unwrap();
    }
}
