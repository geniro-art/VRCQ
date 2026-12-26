//! What the panel needs from VRChat's replies, and nothing else.
use serde_json::{Map, Value, json};

fn plain(s: &str, extra: &[u8]) -> bool {
    (1..=300).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b) || extra.contains(&b))
}

/// Safe as one path segment. Old accounts have IDs without a prefix.
pub fn id(s: &str) -> bool {
    plain(s, b"")
}

pub fn world(s: &str) -> bool {
    s.starts_with("wrld_") && id(s)
}

/// `wrld_…:12345~hidden(usr_…)~region(jp)`
pub fn location(s: &str) -> bool {
    s.split_once(':')
        .is_some_and(|(w, instance)| world(w) && plain(instance, b"~()"))
}

/// `file_…/3` from an image or file address of VRChat's API. Anything else has
/// no picture, so VRCQ never contacts an address chosen by a reply.
pub fn image(url: &Value) -> Option<String> {
    let path = url
        .as_str()?
        .strip_prefix("https://api.vrchat.cloud/api/1/")?;
    let rest = path
        .strip_prefix("image/")
        .or_else(|| path.strip_prefix("file/"))?;
    let mut parts = rest.split('/');
    let key = format!("{}/{}", parts.next()?, parts.next()?);
    image_key(&key).then_some(key)
}

pub fn image_key(key: &str) -> bool {
    key.split_once('/').is_some_and(|(file, version)| {
        file.starts_with("file_")
            && id(file)
            && (1..=6).contains(&version.len())
            && version.bytes().all(|b| b.is_ascii_digit())
    })
}

fn first_image(v: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| image(&v[key]))
}

/// The picture VRChat shows for a user.
fn portrait(v: &Value) -> Option<String> {
    let keys = [
        "iconUrl",
        "profilePicOverrideThumbnail",
        "profilePicOverride",
        "userIcon",
        "currentAvatarThumbnailImageUrl",
        "currentAvatarImageUrl",
    ];
    first_image(v, &keys)
}

pub fn avatar(v: &Value) -> Option<Value> {
    let id = v["id"].as_str().filter(|id| crate::model::avatar_id(id))?;
    let mut platforms = Vec::new();
    let mut rating = None;
    for package in v["unityPackages"].as_array().into_iter().flatten() {
        let platform = package["platform"].as_str().unwrap_or_default();
        let impostor = package["variant"]
            .as_str()
            .is_some_and(|v| v.contains("impostor"));
        if impostor || platforms.contains(&platform) {
            continue;
        }
        platforms.push(platform);
    }
    if let Some(name) = v["performance"]["standalonewindows"].as_str() {
        rating = Some(name);
    }
    Some(json!({
        "id":id,"name":v["name"],"author":v["authorName"],"public":v["releaseStatus"] == "public",
        "image":first_image(v, &["thumbnailImageUrl", "imageUrl"]),
        "platforms":platforms,"rating":rating,
    }))
}

pub fn friend(v: &Value) -> Option<Value> {
    let id = v["id"].as_str().filter(|s| id(s))?;
    let place = v["location"].as_str().unwrap_or_default();
    Some(json!({
        "id":id,"name":v["displayName"],"status":v["status"],"message":v["statusDescription"],
        "image":portrait(v),
        // Private worlds and travel are words, not addresses.
        "location":if location(place) { place } else { "" },
        "place":place.split_once(':').map_or(place, |(w, _)| w),
    }))
}

pub fn notification(v: &Value) -> Option<Value> {
    let key = v["id"].as_str().filter(|s| id(s))?;
    // The details arrive as JSON inside a string.
    let details = match &v["details"] {
        Value::String(s) => serde_json::from_str(s).unwrap_or_default(),
        other => other.clone(),
    };
    let place = details["worldId"].as_str().filter(|s| location(s));
    let message = [
        &v["message"],
        &details["inviteMessage"],
        &details["requestMessage"],
        &details["responseMessage"],
    ]
    .into_iter()
    .find_map(|m| m.as_str().filter(|s| !s.is_empty()));
    Some(json!({
        "id":key,"type":v["type"],"user":v["senderUserId"],"name":v["senderUsername"],
        "message":message,
        "at":v["created_at"],"location":place,"world":details["worldName"],
    }))
}

pub fn place(v: &Value) -> Option<Value> {
    let id = v["id"].as_str().filter(|s| world(s))?;
    Some(json!({
        "id":id,"name":v["name"],"author":v["authorName"],
        "image":first_image(v, &["thumbnailImageUrl", "imageUrl"]),
        "occupants":v["occupants"],"capacity":v["capacity"],
    }))
}

/// VRCQ's name, VRChat's name and the longest text of each editable field.
pub const PROFILE: [(&str, &str, usize); 4] = [
    ("status", "status", 32),
    ("message", "statusDescription", 32),
    ("bio", "bio", 512),
    ("pronouns", "pronouns", 32),
];

/// What VRChat keeps apart from the account: the bio, its links and the badges.
/// Without a profile the bio stays null, which is not the same as an empty one.
pub fn add_profile(me: &mut Value, v: &Value) {
    me["bio"] = v["bio"].clone();
    me["links"] = plain_texts(v, "bioLinks").into();
    me["badges"] = texts(v, "badges", "badgeName").into();
}

fn list<'a>(v: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    v[key].as_array().into_iter().flatten()
}
fn texts(v: &Value, key: &str, name: &str) -> Vec<Value> {
    list(v, key)
        .filter(|item| item["hidden"] != true && item[name].is_string())
        .take(40)
        .map(|item| item[name].clone())
        .collect()
}
fn plain_texts(v: &Value, key: &str) -> Vec<Value> {
    list(v, key)
        .filter(|item| item.as_str().is_some_and(|s| !s.trim().is_empty()))
        .take(20)
        .cloned()
        .collect()
}

/// The edited fields, or nothing when one is invalid.
pub fn profile(cmd: &Value) -> Option<Map<String, Value>> {
    let mut changes = Map::new();
    for (field, name, limit) in PROFILE {
        let Some(value) = cmd.get(field) else {
            continue;
        };
        let text = value.as_str().filter(|s| s.chars().count() <= limit)?;
        if field == "status" && !crate::model::StatusPreset::COLORS.contains(&text) {
            return None;
        }
        changes.insert(name.into(), text.into());
    }
    (!changes.is_empty()).then_some(changes)
}

fn tags(v: &Value) -> impl Iterator<Item = &str> {
    v["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

fn tag(v: &Value, name: &str) -> bool {
    tags(v).any(|tag| tag == name)
}

/// VRChat's tags are one step behind the names it shows for them.
fn trust(v: &Value) -> &'static str {
    [
        ("system_trust_veteran", "trusted"),
        ("system_trust_trusted", "known"),
        ("system_trust_known", "user"),
        ("system_trust_basic", "new"),
    ]
    .iter()
    .find(|(name, _)| tag(v, name))
    .map_or("visitor", |(_, rank)| rank)
}

pub fn account(v: &Value) -> Option<Value> {
    let id = v["id"].as_str().filter(|s| id(s))?;
    let presence = &v["presence"];
    let count = |key: &str| v[key].as_array().map(Vec::len);
    let here = format!(
        "{}:{}",
        presence["world"].as_str().unwrap_or_default(),
        presence["instance"].as_str().unwrap_or_default()
    );
    Some(json!({
        "id":id,"name":v["displayName"],"status":v["status"],"message":v["statusDescription"],
        "location":if location(&here) { here } else { String::new() },
        "pronouns":v["pronouns"],
        "avatar":v["currentAvatar"].as_str().filter(|id| crate::model::avatar_id(id)),
        "trust":trust(v),"plus":tag(v, "system_supporter"),
        "adult":v["ageVerificationStatus"] == "18+",
        "languages":tags(v).filter_map(|tag| tag.strip_prefix("language_")).collect::<Vec<_>>(),
        "joined":v["date_joined"],"login":v["last_login"],"platform":v["last_platform"],
        "friends":count("friends"),"online":count("onlineFriends"),"active":count("activeFriends"),
        "pastNames":texts(v, "pastDisplayNames", "displayName"),
        "history":plain_texts(v, "statusHistory"),
        "image":portrait(v),
    }))
}
