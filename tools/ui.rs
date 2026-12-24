//! Shared WebView template. The desktop embeds it at build time, while the
//! development server reads it on demand and tracks stylesheet edits separately.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::{fs, io};

// Concatenated into one script: `core` comes first because the others may use
// its constants while loading, and `app` comes last because it starts polling.
pub const SCRIPTS: &[&str] = &[
    "core",
    "icons",
    "appearance",
    "titlebar",
    "deck",
    "avatar",
    "compass",
    "tracking",
    "expressions",
    "flight",
    "camera",
    "shot",
    "viewfinder",
    "update",
    "shortcuts",
    "connection",
    "profiles",
    "registration",
    "cloud",
    "settings",
    "app",
];

pub fn page() -> io::Result<String> {
    let mut scripts = String::new();
    for name in SCRIPTS {
        scripts.push_str(&fs::read_to_string(format!("ui/dist/{name}.js"))?);
        scripts.push('\n');
    }
    Ok(fs::read_to_string("ui/index.html")?
        .replace("/*VERSION*/", env!("CARGO_PKG_VERSION"))
        .replace(
            "/*VRCHAT_ICON*/",
            &STANDARD.encode(fs::read("ui/vrchat.png")?),
        )
        .replace("/*OSC_GUIDE*/", &fs::read_to_string("ui/osc-guide.svg")?)
        .replace("/*CODE*/", &scripts))
}
