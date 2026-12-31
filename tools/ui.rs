//! Shared WebView template. The desktop embeds it at build time, while the
//! development server reads it on demand and tracks stylesheet edits separately.
use super::logo;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::{fs, io};

// Concatenated into one script: the translations and `core` come first because the
// others may use their constants while loading, and `app` comes last because it starts polling.
pub const SCRIPTS: &[&str] = &[
    "languages",
    "phrases",
    "core",
    "icons",
    "appearance",
    "titlebar",
    "tips",
    "deck",
    "avatar",
    "vr",
    "compass",
    "tracking",
    "pose-model",
    "pose-scene",
    "pose-clips",
    "pose",
    "expressions",
    "shapes",
    "objects",
    "flight",
    "viewpoint",
    "camera",
    "shot",
    "viewfinder",
    "update",
    "shortcuts",
    "connection",
    "profiles",
    "registration",
    "cloud",
    "lists",
    "wardrobe",
    "user",
    "friends",
    "worlds",
    "settings",
    "sidebar",
    "windows",
    "app",
];

pub fn page() -> io::Result<String> {
    let keys = include_str!("../src/model/virtual-keys.txt").trim();
    let mut scripts =
        format!("const virtualKeys = `{keys}`.split(/\\s+/).filter(key => key !== '-');\n");
    for name in SCRIPTS {
        scripts.push_str(&fs::read_to_string(format!("ui/dist/{name}.js"))?);
        scripts.push('\n');
    }
    Ok(logo::fill(&fs::read_to_string("ui/index.html")?)
        .replace("/*VERSION*/", env!("CARGO_PKG_VERSION"))
        .replace(
            "/*VRCHAT_ICON*/",
            &STANDARD.encode(fs::read("ui/vrchat.png")?),
        )
        .replace("/*OSC_GUIDE*/", &fs::read_to_string("ui/osc-guide.svg")?)
        .replace("/*CODE*/", &scripts))
}

/// The installer page, without the third-party notices.
pub fn installer() -> io::Result<String> {
    let mut scripts = String::new();
    for name in ["languages", "installer/phrases", "installer/index"] {
        scripts.push_str(&fs::read_to_string(format!("ui/dist/{name}.js"))?);
        scripts.push('\n');
    }
    Ok(logo::fill(&fs::read_to_string("ui/installer/index.html")?).replace("/*CODE*/", &scripts))
}
