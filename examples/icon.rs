//! Export the app icon as a vector SVG: `mise run icon`.
#[path = "../src/logo.rs"]
mod logo;

fn main() {
    let path = std::env::args().nth(1).expect("Usage: icon <output.svg>");
    std::fs::write(&path, logo::svg()).unwrap_or_else(|error| panic!("{path}: {error}"));
}
