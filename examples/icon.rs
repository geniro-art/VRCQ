//! Export the app icon as a vector SVG: `mise run icon`.
const SVG: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
<path d="/*ICON_OUTLINE*/"/>
<path fill="#fff" d="/*ICON_INSET*/"/>
<path fill="none" stroke="#000" stroke-width="/*ICON_STROKE*/" stroke-linecap="round" d="/*ICON_LETTER*/"/>
</svg>
"##;

fn main() {
    let path = std::env::args().nth(1).expect("Usage: icon <output.svg>");
    std::fs::write(&path, vrcq::logo::fill(SVG)).unwrap_or_else(|error| panic!("{path}: {error}"));
}
