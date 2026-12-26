//! Requests for the lists and for what the user asks for on them.
use super::{Act, Kind, data};
use crate::hot_reload::api::{Error, check};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{collections::HashMap, thread, time::Duration};
use ureq::http::{Response, StatusCode};

const PAGE: usize = 100;
// Enough for the largest favorite list, and a stop for a server that repeats itself.
const PAGES: usize = 8;
const NAMES: usize = 12;
const GAP: Duration = Duration::from_millis(250);

#[derive(Clone)]
pub struct Client {
    pub http: ureq::Agent,
    pub base: String,
    pub auth: String,
}

type Body = Response<ureq::Body>;

fn read(mut response: Body) -> Result<Value, Error> {
    check(&response)?;
    let bytes = response
        .body_mut()
        .with_config()
        .limit(16 * 1024 * 1024)
        .read_to_vec()
        .map_err(|_| Error::Network)?;
    serde_json::from_slice(&bytes).map_err(|_| Error::Invalid)
}

impl Client {
    fn cookie(&self) -> String {
        format!("auth={}", self.auth)
    }
    fn get(&self, path: &str) -> Result<Value, Error> {
        let reply = self
            .http
            .get(format!("{}{path}", self.base))
            .header("Cookie", self.cookie())
            .call();
        read(reply.map_err(|_| Error::Network)?)
    }
    fn write(&self, put: bool, path: &str, body: &Value) -> Result<Value, Error> {
        let url = format!("{}{path}", self.base);
        let request = if put {
            self.http.put(url)
        } else {
            self.http.post(url)
        };
        let reply = request
            .header("Cookie", self.cookie())
            .header("Content-Type", "application/json")
            .send(body.to_string().as_bytes());
        match read(reply.map_err(|_| Error::Network)?) {
            // It succeeded. Some of these answer with nothing or plain text.
            Err(Error::Invalid) => Ok(Value::Null),
            other => other,
        }
    }
    fn post(&self, path: &str, body: &Value) -> Result<Value, Error> {
        self.write(false, path, body)
    }

    fn all(&self, path: &str, item: fn(&Value) -> Option<Value>) -> Result<Vec<Value>, Error> {
        let mut items = Vec::new();
        for page in 0..PAGES {
            if page > 0 {
                thread::sleep(GAP);
            }
            let join = if path.contains('?') { '&' } else { '?' };
            let reply = self.get(&format!("{path}{join}n={PAGE}&offset={}", page * PAGE))?;
            let list = reply.as_array().ok_or(Error::Invalid)?;
            items.extend(list.iter().filter_map(item));
            if list.len() < PAGE {
                break;
            }
        }
        Ok(items)
    }

    /// Also returns the names of worlds that friends are in and `known` lacks.
    pub fn list(
        &self,
        kind: Kind,
        known: &HashMap<String, String>,
    ) -> Result<(Value, HashMap<String, String>), Error> {
        let mut names = HashMap::new();
        let items = match kind {
            Kind::Mine => self.all(
                "/avatars?user=me&releaseStatus=all&sort=updated&order=descending",
                data::avatar,
            )?,
            Kind::Favorites => self.all("/avatars/favorites", data::avatar)?,
            Kind::Friends => {
                let friends = self.all("/auth/user/friends?offline=false", data::friend)?;
                for friend in &friends {
                    let Some(world) = friend["place"].as_str().filter(|s| data::world(s)) else {
                        continue;
                    };
                    if known.contains_key(world) || names.contains_key(world) {
                        continue;
                    }
                    if names.len() == NAMES {
                        break;
                    }
                    thread::sleep(GAP);
                    // The friend list is worth showing without a name.
                    match self.get(&format!("/worlds/{world}")) {
                        Ok(v) => {
                            let name = v["name"].as_str().unwrap_or_default();
                            names.insert(world.into(), name.into());
                        }
                        Err(Error::Unavailable) => {
                            names.insert(world.into(), String::new());
                        }
                        Err(_) => break,
                    }
                }
                friends
            }
            Kind::Notifications => self
                .get("/auth/user/notifications?n=100")?
                .as_array()
                .ok_or(Error::Invalid)?
                .iter()
                .filter_map(data::notification)
                .collect(),
            Kind::Recent => self
                .get("/worlds/recent?n=50")?
                .as_array()
                .ok_or(Error::Invalid)?
                .iter()
                .filter_map(data::place)
                .collect(),
            Kind::Saved => self.all("/worlds/favorites", data::place)?,
            Kind::Me => {
                let mut me = self.me()?;
                let id = me["id"].as_str().ok_or(Error::Invalid)?;
                thread::sleep(GAP);
                let profile = match self.get(&format!("/profile/{id}?asSelf=true")) {
                    Err(Error::Unavailable) => Value::Null,
                    other => other?,
                };
                data::add_profile(&mut me, &profile);
                // The profile is worth showing without these two names.
                let world = me["location"]
                    .as_str()
                    .and_then(|place| place.split_once(':'))
                    .map(|(world, _)| world.to_owned());
                if let Some(world) = world.filter(|world| !known.contains_key(world)) {
                    thread::sleep(GAP);
                    if let Ok(v) = self.get(&format!("/worlds/{world}")) {
                        let name = v["name"].as_str().unwrap_or_default();
                        names.insert(world, name.into());
                    }
                }
                if let Some(avatar) = me["avatar"].as_str() {
                    thread::sleep(GAP);
                    me["avatarName"] = self
                        .get(&format!("/avatars/{avatar}"))
                        .map_or(Value::Null, |v| v["name"].clone());
                }
                return Ok((me, names));
            }
        };
        Ok((items.into(), names))
    }

    fn me(&self) -> Result<Value, Error> {
        data::account(&self.get("/auth/user")?).ok_or(Error::Invalid)
    }

    /// VRChat has no way to move the player from outside. It sends an
    /// invitation instead, which the user accepts in the game.
    fn join(&self, location: &str) -> Result<(), Error> {
        self.post(&format!("/invite/myself/to/{location}"), &json!({}))
            .map(|_| ())
    }

    pub fn act(&self, act: &Act) -> Result<(), Error> {
        match act {
            Act::Accept(id) => self.write(
                true,
                &format!("/auth/user/notifications/{id}/accept"),
                &json!({}),
            )?,
            Act::Dismiss(id) => self.write(
                true,
                &format!("/auth/user/notifications/{id}/hide"),
                &json!({}),
            )?,
            Act::Join(location) => return self.join(location),
            Act::Invite(user) => {
                let me = self.me()?;
                let here = me["location"].as_str().filter(|s| !s.is_empty());
                self.post(
                    &format!("/invite/{user}"),
                    &json!({"instanceId":here.ok_or(Error::Nowhere)?}),
                )?
            }
            Act::RequestInvite(user) => self.post(&format!("/requestInvite/{user}"), &json!({}))?,
            Act::Profile(changes) => {
                let me = self.me()?;
                let id = me["id"].as_str().ok_or(Error::Invalid)?;
                // VRChat keeps the bio in the profile and the rest in the account.
                let mut account = changes.clone();
                if let Some(bio) = account.remove("bio") {
                    self.write(true, &format!("/profile/{id}"), &json!({"bio":bio}))?;
                }
                if !account.is_empty() {
                    self.write(true, &format!("/users/{id}"), &Value::Object(account))?;
                }
                Value::Null
            }
            Act::Open {
                world,
                access,
                region,
            } => {
                let mut body = json!({"worldId":world,"region":region,"type":access});
                if access != "public" {
                    body["ownerId"] = self.me()?["id"].take();
                }
                if access == "private+" {
                    body["type"] = "private".into();
                    body["canRequestInvite"] = true.into();
                }
                let made = self.post("/instances", &body)?;
                let location = made["location"]
                    .as_str()
                    .or_else(|| made["id"].as_str())
                    .filter(|s| data::location(s))
                    .ok_or(Error::Invalid)?;
                return self.join(location);
            }
        };
        Ok(())
    }

    /// A small picture as a data URL. The panel cannot load addresses itself.
    pub fn image(&self, key: &str) -> Result<String, Error> {
        let mut reply = self
            .http
            .get(format!("{}/image/{key}/256", self.base))
            .header("Cookie", self.cookie())
            .call()
            .map_err(|_| Error::Network)?;
        if reply.status().is_redirection() && reply.status() != StatusCode::NOT_MODIFIED {
            let url = reply
                .headers()
                .get("Location")
                .and_then(|v| v.to_str().ok())
                .filter(|url| asset_host(url) || url.starts_with(&self.base))
                .ok_or(Error::Invalid)?;
            // The signed address needs no cookie.
            reply = self.http.get(url).call().map_err(|_| Error::Network)?;
        }
        check(&reply)?;
        let bytes = reply
            .body_mut()
            .with_config()
            .limit(1024 * 1024)
            .read_to_vec()
            .map_err(|_| Error::Invalid)?;
        let kind = match &bytes[..] {
            [0x89, b'P', b'N', b'G', ..] => "png",
            [0xff, 0xd8, 0xff, ..] => "jpeg",
            [
                b'R',
                b'I',
                b'F',
                b'F',
                _,
                _,
                _,
                _,
                b'W',
                b'E',
                b'B',
                b'P',
                ..,
            ] => "webp",
            _ => return Err(Error::Invalid),
        };
        Ok(format!(
            "data:image/{kind};base64,{}",
            STANDARD.encode(bytes)
        ))
    }
}

fn asset_host(url: &str) -> bool {
    url.strip_prefix("https://")
        .and_then(|rest| rest.split(['/', '?', '#']).next())
        .is_some_and(|host| {
            host.strip_suffix(".vrchat.cloud").is_some_and(|name| {
                name.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-.".contains(&b))
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_come_only_from_vrchat_hosts() {
        assert!(asset_host("https://files.vrchat.cloud/thumb/a.png?sig=1"));
        for url in [
            "http://files.vrchat.cloud/a",
            "https://files.vrchat.cloud.example/a",
            "https://example.test/.vrchat.cloud",
            "https://user@files.vrchat.cloud/",
            "https://vrchat.cloud/",
        ] {
            assert!(!asset_host(url), "{url}");
        }
    }
}
