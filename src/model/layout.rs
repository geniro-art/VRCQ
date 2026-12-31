//! The released 0.0.18 reader rejects even an empty pageWindows array.
//! Keep the layout beside each settings file, including extra profile windows.
use super::{Config, MAX_FILE, Res, read, write_json};
use serde_json::{Map, Value};
use std::{fs, path::Path};

const FILE: &str = "page-windows.json";
const FIELDS: [&str; 2] = ["pageWindows", "windowPlaces"];
const LIMIT: u64 = MAX_FILE * 4;
type Settings = Map<String, Value>;

fn widths(settings: &mut Settings) -> Option<&mut Settings> {
    settings
        .get_mut("sidebar")?
        .get_mut("widths")?
        .as_object_mut()
}

pub(super) fn load(root: &Path) -> Res<Config> {
    let path = root.join("settings.json");
    let layout = root.join(FILE);
    if !layout.try_exists().map_err(|e| e.to_string())? {
        return read(&path, LIMIT);
    }
    let mut settings: Settings = read(&path, LIMIT)?;
    // A pre-migration build may have written a newer layout inline.
    if !FIELDS.iter().any(|name| settings.contains_key(*name)) {
        let mut saved: Settings = read(&layout, LIMIT)?;
        for name in FIELDS {
            if let Some(value) = saved.remove(name) {
                settings.insert(name.into(), value);
            }
        }
        if let Some(width) = saved.remove("objectWidth")
            && let Some(widths) = widths(&mut settings)
        {
            widths.entry("objects").or_insert(width);
        }
    }
    serde_json::from_value(Value::Object(settings)).map_err(|e| e.to_string())
}

// Write the layout first. If that fails the original settings still contain it.
fn separate(root: &Path, settings: &mut Settings) -> Res<bool> {
    let mut layout = Settings::new();
    for name in FIELDS {
        if let Some(value) = settings.remove(name) {
            layout.insert(name.into(), value);
        }
    }
    if let Some(width) = widths(settings).and_then(|w| w.remove("objects")) {
        layout.insert("objectWidth".into(), width);
    }
    if layout.is_empty() {
        return Ok(false);
    }
    let path = root.join(FILE);
    let empty = layout.values().all(|v| match v {
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        _ => false,
    });
    if path.try_exists().map_err(|e| e.to_string())? {
        if read::<Settings>(&path, LIMIT)? == layout {
            return Ok(true);
        }
    } else if empty {
        return Ok(true);
    }
    write_json(root, FILE, &layout, LIMIT)?;
    Ok(true)
}

pub(super) fn save(root: &Path, config: &Config) -> Res<()> {
    let Value::Object(mut settings) = serde_json::to_value(config).map_err(|e| e.to_string())?
    else {
        return Err("Invalid settings".into());
    };
    separate(root, &mut settings)?;
    write_json(root, "settings.json", &settings, LIMIT)
}

fn migrate(root: &Path) -> Res<()> {
    let path = root.join("settings.json");
    if path.try_exists().map_err(|e| e.to_string())? {
        let mut settings: Settings = read(&path, LIMIT)?;
        if separate(root, &mut settings)? {
            write_json(root, "settings.json", &settings, LIMIT)?;
        }
    }
    Ok(())
}

impl Config {
    /// Called with the running app closed, before installing an older reader.
    pub fn migrate_page_windows(root: &Path) -> Res<()> {
        migrate(root)?;
        let slots = root.join("Windows");
        if slots.try_exists().map_err(|e| e.to_string())? {
            for entry in fs::read_dir(slots).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                if entry.file_type().map_err(|e| e.to_string())?.is_dir()
                    && entry.file_name().to_string_lossy().parse::<u16>().is_ok()
                {
                    migrate(&entry.path())?;
                }
            }
        }
        Ok(())
    }
}
