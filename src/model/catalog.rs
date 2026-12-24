//! Profiles found on disk: bundled presets and Unity exports for one avatar.
use super::*;

/// Read only the portable catalog distributed alongside the executable.
/// A broken profile must not prevent unrelated profiles from working.
#[derive(Default)]
pub struct Catalog {
    pub presets: Vec<Manifest>,
    pub bindings: BTreeMap<usize, Bindings>,
    pub errors: Vec<String>,
}
impl Catalog {
    pub fn load(dir: &Path) -> Self {
        let mut catalog = Self::default();
        if let Err(e) = catalog.scan(dir) {
            catalog.errors.push(format!("Manifests: {e}"));
        }
        catalog
    }
    // Updating a ZIP in place can leave the former companion files beside
    // the combined profile. Old Unity exports can contain those controls too.
    // Do not rewrite the user's files or suppress a different custom profile.
    pub(crate) fn prefer_unified_longrun(&mut self, unity: &mut Vec<Manifest>) {
        let Some(full) = unity
            .iter()
            .chain(&self.presets)
            .find(|m| {
                m.name == "longrun"
                    && m.avatar.is_empty()
                    && matches!(
                        m.bindings.get("LR_Desktop"),
                        Some(DefaultBinding::Integer(_))
                    )
            })
            .cloned()
        else {
            return;
        };
        let superseded = |m: &Manifest| {
            m.avatar.is_empty()
                && m.bindings.is_empty()
                && matches!(
                    m.name.as_str(),
                    "longrun controls" | "longrun scope" | "longrun"
                )
                && m.controls.iter().all(|c| {
                    longrun_address(&c.address)
                        && full
                            .controls
                            .iter()
                            .any(|new| new.address == c.address && new.kind == c.kind)
                        && match full.bindings.get(&c.address[PREFIX.len()..]) {
                            Some(DefaultBinding::Key(k)) => k == &c.key,
                            Some(DefaultBinding::Integer(_)) => m.name == "longrun",
                            None => false,
                        }
                })
        };
        unity.retain(|m| !superseded(m));
        let mut sidecars = std::mem::take(&mut self.bindings);
        for (index, m) in std::mem::take(&mut self.presets).into_iter().enumerate() {
            if !superseded(&m) {
                if let Some(b) = sidecars.remove(&index) {
                    self.bindings.insert(self.presets.len(), b);
                }
                self.presets.push(m);
            }
        }
    }

    fn scan(&mut self, dir: &Path) -> std::io::Result<()> {
        if !dir.try_exists()? || dir.is_symlink() {
            return Ok(());
        }
        let mut paths = vec![];
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            if entry.file_type()?.is_file()
                && entry.file_name().to_string_lossy().ends_with(".vrcq.json")
            {
                paths.push(entry.path());
            }
        }
        paths.sort();
        if paths.len() > 64 {
            self.errors.push("Manifests: 64 profiles maximum".into());
        }
        for path in paths.into_iter().take(64) {
            let profile = read::<Manifest>(&path, MAX_FILE).and_then(|m| {
                m.check()?;
                if m.avatar.is_empty() && m.requires.is_empty() {
                    return Err("Missing requires or avatar".into());
                }
                Ok(m)
            });
            match profile {
                Ok(m) => {
                    let file = path.with_extension("").with_extension("bindings.json");
                    // Inline defaults supersede a sidecar left behind by an upgrade.
                    if m.bindings.is_empty() && file.is_file() && !file.is_symlink() {
                        match read::<Bindings>(&file, MAX_FILE).and_then(|b| {
                            if m.controls.len() != 1 {
                                return Err("Expected one integer control for a sidecar".into());
                            }
                            b.validate(&m, &m.controls[0])?;
                            Ok(b)
                        }) {
                            Ok(b) => {
                                self.bindings.insert(self.presets.len(), b);
                            }
                            Err(e) => {
                                self.errors.push(format!("{}: {e}", m.name));
                                continue;
                            }
                        }
                    }
                    self.presets.push(m)
                }
                Err(e) => self.errors.push(format!(
                    "{}: {e}",
                    path.file_name().unwrap().to_string_lossy()
                )),
            }
        }
        Ok(())
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bundle {
    version: u32,
    avatar: String,
    manifests: Vec<Manifest>,
}
pub fn load_bundle(root: &Path, id: &str) -> Res<Vec<Manifest>> {
    if !avatar_id(id) {
        return Ok(vec![]);
    }
    let path = root.join("Avatars").join(format!("{id}.json"));
    if !path.try_exists().map_err(|e| e.to_string())? {
        return Ok(vec![]);
    }
    let bundle: Bundle = read(&path, MAX_FILE)?;
    if bundle.version != 1 || bundle.avatar != id {
        return Err("Invalid Unity bundle".into());
    }
    check_manifests(&bundle.manifests, id)?;
    Ok(bundle.manifests)
}

pub(crate) fn check_manifests(manifests: &[Manifest], id: &str) -> Res<()> {
    if manifests.len() > 64 {
        return Err("Too many avatar manifests".into());
    }
    for m in manifests {
        m.check()?;
        if !m.avatar.is_empty() && m.avatar != id {
            return Err("Avatar mismatch".into());
        }
    }
    Ok(())
}
