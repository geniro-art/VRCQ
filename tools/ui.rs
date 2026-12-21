//! Shared WebView template. The desktop embeds it at build time, while the
//! development server reads it on demand and tracks stylesheet edits separately.
use std::{fs, io};

pub const SCRIPTS: &[&str] = &[
    "appearance",
    "avatar",
    "camera",
    "update",
    "shortcuts",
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
        .replace("/*OSC_GUIDE*/", &fs::read_to_string("ui/osc-guide.svg")?)
        .replace("/*CODE*/", &scripts))
}
