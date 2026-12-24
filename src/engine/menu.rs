//! The editable OSC profiles and the read-only Unity menu have separate owners.
//! UI requests identify an item in the current tree, never a free-form address.
use super::*;
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use flate2::bufread::GzDecoder;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, fs, io::Read, time::SystemTime};

const MAX_ROWS: usize = 4096;
const MAX_DEPTH: usize = 64;
const MAX_BYTES: u64 = 8 * 1024 * 1024;

/// The complete document travels in names, so no initial value or UDP ordering
/// is required. Only reconstruct it from one snapshot of the current avatar.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AvatarManifest {
    version: u32,
    avatar: String,
    expressions: Option<Tree>,
    manifests: Vec<Manifest>,
}

impl AvatarManifest {
    fn decode(parts: &BTreeSet<String>, id: &str) -> Res<Self> {
        const CHUNK_SIZE: usize = 208;
        if !avatar_id(id) || !(1..=MAX_MANIFEST_PARTS).contains(&parts.len()) {
            return Err("Invalid avatar or fragment count".into());
        }
        let mut encoded = String::with_capacity(parts.len() * CHUNK_SIZE);
        for (index, part) in parts.iter().enumerate() {
            let header = format!("{MANIFEST_PREFIX}{index:04}_{:04}_", parts.len());
            let payload = part
                .strip_prefix(&header)
                .filter(|s| {
                    (1..=CHUNK_SIZE).contains(&s.len())
                        && (index + 1 == parts.len() || s.len() == CHUNK_SIZE)
                })
                .ok_or("Incomplete avatar manifest")?;
            encoded.push_str(payload);
        }
        let compressed = URL_SAFE_NO_PAD
            .decode(encoded)
            .map_err(|_| "Invalid avatar manifest encoding")?;
        let mut decoder = GzDecoder::new(compressed.as_slice());
        let mut bytes = Vec::new();
        decoder
            .by_ref()
            .take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| "Corrupt avatar manifest")?;
        if bytes.len() as u64 > MAX_BYTES || !decoder.into_inner().is_empty() {
            return Err("Invalid avatar manifest size".into());
        }
        let mut doc: Self = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        // First-time uploads may receive their blueprint ID after the build.
        if doc.version != 1 || (!doc.avatar.is_empty() && doc.avatar != id) {
            return Err("Invalid avatar manifest version or ID".into());
        }
        check_manifests(&doc.manifests, id)?;
        if serde_json::to_vec(&doc.manifests)
            .map_err(|e| e.to_string())?
            .len() as u64
            > MAX_FILE
        {
            return Err("Avatar controls exceed 512 KiB".into());
        }
        if let Some(tree) = doc.expressions.take() {
            doc.expressions = Some(tree.checked(&doc.avatar)?);
        }
        Ok(doc)
    }
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
enum Scalar {
    Bool,
    Int,
    Float,
}

impl Scalar {
    fn accepts(self, value: &Value) -> bool {
        match self {
            Self::Bool => value.is_boolean(),
            Self::Int => value.is_i64(),
            Self::Float => value.is_f64(),
        }
    }
    fn arg(self, value: f64) -> Res<Arg> {
        match self {
            Self::Bool if value == 0. || value == 1. => Ok(Arg::Bool(value != 0.)),
            Self::Int
                if value.fract() == 0. && (i32::MIN as f64..=i32::MAX as f64).contains(&value) =>
            {
                Ok(Arg::Int(value as i32))
            }
            Self::Float if (value as f32).is_finite() => Ok(Arg::Float(value as f32)),
            _ => Err("Invalid expression value".into()),
        }
    }
}

#[derive(Deserialize, Serialize, Clone, Copy, PartialEq)]
enum Kind {
    Button,
    Toggle,
    SubMenu,
    RadialPuppet,
    ShapeKey,
    TwoAxisPuppet,
    FourAxisPuppet,
    #[serde(skip_deserializing)]
    QuickActions,
}

impl Kind {
    fn axes(self) -> usize {
        match self {
            Self::RadialPuppet | Self::ShapeKey => 1,
            Self::TwoAxisPuppet => 2,
            Self::FourAxisPuppet => 4,
            _ => 0,
        }
    }
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct Item {
    label: String,
    kind: Kind,
    menu: Option<usize>,
    parameter: Option<String>,
    #[serde(default)]
    value: f64,
    #[serde(default)]
    axes: Vec<String>,
    #[serde(default)]
    labels: Vec<String>,
    icon: Option<usize>,
}

impl Item {
    fn expandable(&self) -> bool {
        !matches!(self.kind, Kind::Button | Kind::Toggle | Kind::ShapeKey)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tree {
    version: u32,
    avatar: String,
    menus: Vec<Vec<Item>>,
    types: BTreeMap<String, Scalar>,
    #[serde(default)]
    icons: Vec<String>,
}

// Keep avatar artwork in image resources. Accept static SVG geometry only,
// without external references, stylesheets, event handlers or animation.
fn static_svg(bytes: &[u8]) -> bool {
    const SVG: &str = "http://www.w3.org/2000/svg";
    const ELEMENTS: &[&str] = &[
        "svg",
        "g",
        "path",
        "line",
        "polyline",
        "polygon",
        "rect",
        "circle",
        "ellipse",
        "title",
        "desc",
        "defs",
        "clipPath",
        "linearGradient",
        "radialGradient",
        "stop",
    ];
    let Ok(text) = std::str::from_utf8(bytes) else {
        return false;
    };
    let options = roxmltree::ParsingOptions {
        nodes_limit: 1024,
        allow_dtd: false,
        ..Default::default()
    };
    let Ok(doc) = roxmltree::Document::parse_with_options(text, options) else {
        return false;
    };
    doc.root_element().has_tag_name((SVG, "svg"))
        && doc.descendants().all(|node| {
            if !node.is_element() {
                return !node.is_pi();
            }
            node.tag_name().namespace() == Some(SVG)
                && ELEMENTS.contains(&node.tag_name().name())
                && node.attributes().all(|a| {
                    let name = a.name().to_ascii_lowercase();
                    if name.starts_with("on") || matches!(name.as_str(), "style" | "href" | "base")
                    {
                        return false;
                    }
                    // Allow local paint references such as fill="url(#gradient)".
                    let value = a.value();
                    if let Some(id) = value
                        .strip_prefix("url(#")
                        .and_then(|s| s.strip_suffix(')'))
                    {
                        return !id.is_empty()
                            && id
                                .chars()
                                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'));
                    }
                    !value.contains('\\') && !value.to_ascii_lowercase().contains("url(")
                })
        })
}

impl Tree {
    fn load(path: &std::path::Path, avatar: &str) -> Res<Self> {
        let mut bytes = Vec::new();
        fs::File::open(path)
            .and_then(|file| file.take(MAX_BYTES + 1).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err("Expression menu exceeds 8 MiB".into());
        }
        serde_json::from_slice::<Self>(&bytes)
            .map_err(|e| e.to_string())?
            .checked(avatar)
    }

    fn checked(self, avatar: &str) -> Res<Self> {
        let mut tree = self;
        if tree.version != 1
            || tree.avatar != avatar
            || tree.menus.first().is_none_or(Vec::is_empty)
            || tree.menus.len() > 1024
            || tree.menus.iter().map(Vec::len).sum::<usize>() > MAX_ROWS
        {
            return Err("Invalid expression menu or avatar ID".into());
        }
        for item in tree.menus.iter().flatten() {
            if item.kind == Kind::ShapeKey {
                let [key] = item.axes.as_slice() else {
                    return Err("Invalid ShapeKey axis".into());
                };
                let id = key
                    .strip_prefix("VRCQ_SK_L_")
                    .or_else(|| key.strip_prefix("VRCQ_SK_G_"));
                if item.parameter.is_some()
                    || !(0.0..=1.0).contains(&item.value)
                    || tree.types.get(key) != Some(&Scalar::Float)
                    || !id
                        .is_some_and(|s| s.len() == 16 && s.bytes().all(|c| c.is_ascii_hexdigit()))
                {
                    return Err("Invalid ShapeKey parameter or default".into());
                }
            }
            if item
                .menu
                .is_some_and(|m| item.kind != Kind::SubMenu || m >= tree.menus.len())
                || item.icon.is_some_and(|i| i >= tree.icons.len())
                || item.axes.len() > 4
                || item.labels.len() > 4
                || item.label.len() > 4096
            {
                return Err("Invalid expression menu item".into());
            }
        }
        for icon in &tree.icons {
            if icon.len() > 32768
                || !STANDARD.decode(icon).is_ok_and(|b| {
                    b.starts_with(
                        b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR\x00\x00\x00\x40\x00\x00\x00\x40",
                    ) || static_svg(&b)
                })
            {
                return Err("Invalid expression icon".into());
            }
        }
        // VRChat adds Quick Actions at runtime. Append it without renumbering
        // the indices exported by Unity or trusting a manifest to define it.
        tree.menus[0].push(Item {
            label: "Quick Actions".into(),
            kind: Kind::QuickActions,
            menu: None,
            parameter: None,
            value: 0.,
            axes: Vec::new(),
            labels: Vec::new(),
            icon: None,
        });
        Ok(tree)
    }

    fn item(&self, path: &[usize]) -> Option<&Item> {
        let (&slot, ancestors) = path.split_last()?;
        let mut menu = 0;
        for &index in ancestors {
            menu = self.menus.get(menu)?.get(index)?.menu?;
        }
        self.menus.get(menu)?.get(slot)
    }

    // A link to an ancestor is navigation, never an expandable copy of the tree.
    fn back_link(&self, path: &[usize], target: Option<usize>) -> Option<usize> {
        let target = target?;
        let mut menu = 0;
        for (depth, &slot) in path.iter().enumerate() {
            if menu == target {
                return Some(depth);
            }
            menu = self.menus.get(menu)?.get(slot)?.menu?;
        }
        None
    }
}

#[derive(Default)]
pub(super) struct Viewer {
    tree: Option<Tree>,
    pub(super) embedded: Option<Vec<Manifest>>,
    stamp: Option<(String, SystemTime, u64)>,
    error: Option<String>,
    // Expansion belongs to a path, so two links to a shared menu are independent.
    expanded: BTreeSet<Vec<usize>>,
    revision: u64,
    // Only interactions may activate a parameter. Expanding a whole tree is read-only.
    gates: BTreeMap<Vec<usize>, (String, Arg)>,
    pulses: BTreeMap<String, (Instant, Arg)>,
}

impl Engine {
    pub(super) fn replace_manifest(&mut self, parts: &BTreeSet<String>) {
        self.close_menu();
        self.viewer = Viewer::default();
        if !parts.is_empty() {
            match AvatarManifest::decode(parts, &self.avatar) {
                Ok(doc) => {
                    self.viewer.embedded = Some(doc.manifests);
                    self.viewer.tree = doc.expressions;
                    self.viewer.expanded.insert(Vec::new());
                }
                Err(err) => {
                    // A stale file for the same blueprint could refer to different controls.
                    self.viewer.embedded = Some(Vec::new());
                    self.viewer.error = Some(format!("VRCQ — {err}"));
                }
            }
        }
        self.generation += 1;
    }
    pub(super) fn sync_menu(&mut self) {
        if self.viewer.embedded.is_some() {
            if let Some(message) = &self.viewer.error {
                self.bundle_error.clone_from(message);
            }
            return;
        }
        let path = self
            .root
            .join("Expressions")
            .join(format!("{}.json", self.avatar));
        let stamp = if avatar_id(&self.avatar) {
            fs::metadata(&path)
                .ok()
                .and_then(|m| Some((self.avatar.clone(), m.modified().ok()?, m.len())))
        } else {
            None
        };
        if self.viewer.stamp == stamp {
            if let Some(message) = &self.viewer.error {
                self.bundle_error.clone_from(message);
            }
            return;
        }
        self.close_menu();
        self.viewer = Viewer::default();
        if stamp.is_some() {
            match Tree::load(&path, &self.avatar) {
                Ok(tree) => {
                    self.viewer.tree = Some(tree);
                    self.viewer.expanded.insert(Vec::new()); // The root starts open.
                }
                Err(err) => {
                    self.bundle_error = format!("Expressions — {err}");
                    self.viewer.error = Some(self.bundle_error.clone());
                }
            }
            self.viewer.stamp = stamp;
        }
        self.generation += 1;
    }
    pub(super) fn has_menu(&self) -> bool {
        self.wants_osc() && self.connected() && self.viewer.tree.is_some()
    }
    fn menu_type(&self, key: &str) -> Option<Scalar> {
        let kind = *self.viewer.tree.as_ref()?.types.get(key)?;
        // Raw menu actions may never bypass a disabled binding or take over
        // an address with a hand-authored hold/shortcut.
        let path = format!("{PREFIX}{key}");
        (param(key)
            && self.access.writable.contains(key)
            && self.observed.get(key).is_some_and(|v| kind.accepts(v))
            && self.params.get(key).is_some_and(|v| kind.accepts(v))
            && !longrun_address(&path)
            && !self.reserved_addresses().any(|a| a == path))
        .then_some(kind)
    }
    fn menu_enabled(&self, item: &Item) -> bool {
        if let Some(key) = &item.parameter {
            if self
                .menu_type(key)
                .is_none_or(|kind| kind.arg(item.value).is_err())
            {
                return false;
            }
        } else if matches!(item.kind, Kind::Button | Kind::Toggle) {
            return false;
        }
        match item.kind {
            Kind::SubMenu => item.menu.is_some(),
            k if k.axes() > 0 => item
                .axes
                .iter()
                .take(k.axes())
                .any(|key| matches!(self.menu_type(key), Some(Scalar::Float | Scalar::Int))),
            _ => true,
        }
    }
    fn matches_menu_value(&self, key: &str, arg: &Arg) -> bool {
        self.params.get(key) == Some(&as_json(arg))
    }

    pub(super) fn expression_state(&self, state: &mut Value, known_icons: &Value) {
        let Some(tree) = &self.viewer.tree else {
            return;
        };
        if !self.has_menu() {
            return;
        }
        let send_icons = known_icons != &json!([self.generation, self.viewer.revision]);
        let mut icons = BTreeMap::new();
        let mut rows = Vec::new();
        let mut pending = Vec::new();
        if self.viewer.expanded.contains(&[][..]) {
            pending.push((0, Vec::new()));
        }
        // Each level has its own index. No recursive JSON, even for deeply nested menus.
        while rows.len() < pending.len() {
            let (menu, mut path) = pending[rows.len()].clone();
            let mut level = Vec::new();
            for (idx, item) in tree.menus[menu].iter().enumerate() {
                path.push(idx);
                let open = self.viewer.expanded.contains(&path);
                let enabled = path.len() <= MAX_DEPTH && self.menu_enabled(item);
                let children = if open && let Some(child) = item.menu {
                    pending.push((child, path.clone()));
                    Some(pending.len() - 1)
                } else {
                    None
                };
                let branch = item.kind == Kind::QuickActions
                    || (item.menu.is_some() && tree.back_link(&path, item.menu).is_none());
                path.pop();
                if send_icons && let Some(i) = item.icon {
                    icons.insert(i, &tree.icons[i]);
                }
                let on = item.parameter.as_ref().is_some_and(|key| {
                    tree.types
                        .get(key)
                        .and_then(|kind| kind.arg(item.value).ok())
                        .is_some_and(|arg| self.matches_menu_value(key, &arg))
                });
                let axes: Vec<_> = item
                    .axes
                    .iter()
                    .take(item.kind.axes())
                    .enumerate()
                    .map(|(i, key)| {
                        let min = if item.kind == Kind::TwoAxisPuppet {
                            -1
                        } else {
                            0
                        };
                        json!({"axis":i,"min":min,"integer":tree.types.get(key)==Some(&Scalar::Int),
                           "enabled":matches!(self.menu_type(key),Some(Scalar::Float|Scalar::Int)),
                           "value": self.params.get(key)})
                    })
                    .collect();
                level.push(
                    json!({"label":item.label, "kind":item.kind, "open":open,"on":on,
                    "enabled":enabled,"branch":branch,"children":children,"axes":axes,"labels":item.labels,
                    "icon":item.icon}),
                );
            }
            rows.push(level);
        }
        state["expressionMenu"] = json!({"revision":self.viewer.revision,"levels":rows});
        if send_icons {
            state["expressionMenu"]["icons"] = json!(icons);
        }
    }

    fn menu_send(&mut self, key: &str, arg: Arg) -> Res<()> {
        self.viewer.pulses.remove(key);
        self.send(&format!("{PREFIX}{key}"), vec![arg])
    }
    fn reset_menu_value(&mut self, key: &str, sent: Arg) {
        // An external change may have selected a different item on this parameter.
        if self.matches_menu_value(key, &sent)
            && let Some(kind) = self.menu_type(key)
        {
            let _ = self.menu_send(key, kind.arg(0.).unwrap());
        }
    }
    fn release_gates(&mut self, prefix: &[usize]) {
        let keys: Vec<_> = self
            .viewer
            .gates
            .keys()
            .filter(|p| p.starts_with(prefix))
            .rev()
            .cloned()
            .collect();
        for path in keys {
            if let Some((name, sent)) = self.viewer.gates.remove(&path) {
                self.reset_menu_value(&name, sent);
            }
        }
    }
    fn fold_menu(&mut self, prefix: &[usize]) {
        self.release_gates(prefix);
        self.viewer.expanded.retain(|p| !p.starts_with(prefix));
        self.viewer.revision += 1;
    }
    pub(super) fn release_menu_inputs(&mut self) {
        self.release_gates(&[]);
        for (key, (_, arg)) in std::mem::take(&mut self.viewer.pulses) {
            self.reset_menu_value(&key, arg);
        }
    }
    pub(super) fn close_menu(&mut self) {
        self.release_menu_inputs();
        if self.viewer.tree.is_some()
            && (self.viewer.expanded.len() != 1 || !self.viewer.expanded.contains(&[][..]))
        {
            self.viewer.expanded.clear();
            self.viewer.expanded.insert(Vec::new());
            self.viewer.revision += 1;
        }
    }
    pub(super) fn tick_menu(&mut self, now: Instant) {
        if self.viewer.gates.is_empty() && self.viewer.pulses.is_empty() {
            return;
        }
        if !self.connected() || self.ui_last.elapsed() > Duration::from_millis(1500) {
            self.release_menu_inputs();
            return;
        }
        let due: Vec<_> = self
            .viewer
            .pulses
            .iter()
            .filter(|(_, (t, _))| *t <= now)
            .map(|(k, _)| k.clone())
            .collect();
        for key in due {
            if let Some((_, arg)) = self.viewer.pulses.remove(&key) {
                self.reset_menu_value(&key, arg);
            }
        }
        let stale = self
            .viewer
            .gates
            .iter()
            .find(|(_, (key, sent))| {
                self.menu_type(key).is_none() || !self.matches_menu_value(key, sent)
            })
            .map(|(p, _)| p.clone());
        if let Some(path) = stale {
            self.fold_menu(&path);
        }
    }

    // A shared menu can otherwise multiply the number of visible rows exponentially.
    fn visible_rows(&self) -> usize {
        let tree = self.viewer.tree.as_ref().unwrap();
        self.viewer
            .expanded
            .iter()
            .filter_map(|path| {
                let menu = if path.is_empty() {
                    0
                } else {
                    tree.item(path)?.menu?
                };
                Some(tree.menus[menu].len())
            })
            .sum()
    }
    fn expand_menu(&mut self, path: Vec<usize>, root: Option<usize>, all: bool) -> Res<()> {
        let tree = self.viewer.tree.as_ref().unwrap();
        if tree.back_link(&path, root).is_some() {
            return Err("Cannot expand a back link".into());
        }
        let mut pending = VecDeque::from([(path, root)]);
        let mut expanded = self.viewer.expanded.clone();
        let mut count = self.visible_rows();
        while let Some((mut path, menu)) = pending.pop_front() {
            let added = expanded.insert(path.clone());
            let Some(menu) = menu else { continue };
            if added {
                count += tree.menus[menu].len();
                if count > MAX_ROWS {
                    return Err("Too many visible expression controls".into());
                }
            }
            // One level opens the first closed row on each visible path under this folder.
            if (added && !all) || path.len() >= MAX_DEPTH {
                continue;
            }
            for (slot, item) in tree.menus[menu].iter().enumerate() {
                if !item.expandable() || !self.menu_enabled(item) {
                    continue;
                }
                path.push(slot);
                if tree.back_link(&path, item.menu).is_none() {
                    pending.push_back((path.clone(), item.menu));
                }
                path.pop();
            }
        }
        self.viewer.expanded = expanded;
        self.viewer.revision += 1;
        Ok(())
    }

    // For a submenu opened with the expansion controls, defer its gate until the first real interaction.
    fn activate_gates(&mut self, path: &[usize]) -> Res<()> {
        let mut needed = Vec::new();
        for depth in 1..=path.len() {
            let p = &path[..depth];
            let node = self
                .viewer
                .tree
                .as_ref()
                .unwrap()
                .item(p)
                .ok_or("Unknown menu branch")?;
            if !self.menu_enabled(node) {
                return Err("Expression unavailable".into());
            }
            if let Some(key) = &node.parameter {
                let arg = self
                    .menu_type(key)
                    .ok_or("Parameter unavailable")?
                    .arg(node.value)?;
                if !self.viewer.gates.contains_key(p) || !self.matches_menu_value(key, &arg) {
                    needed.push((p.to_vec(), key.clone(), arg));
                }
            }
        }
        if let Some(old) = self
            .viewer
            .gates
            .keys()
            .find(|p| !path.starts_with(p))
            .cloned()
        {
            self.release_gates(&old);
        }
        for (p, key, arg) in needed {
            self.menu_send(&key, arg.clone())?;
            self.viewer.gates.insert(p, (key, arg));
        }
        Ok(())
    }

    pub(super) fn expression(&mut self, v: &Value) -> Res<()> {
        if !self.has_menu() || self.paused || v["generation"].as_u64() != Some(self.generation) {
            return Err("Expression menu unavailable or changed".into());
        }
        let path: Vec<usize> =
            serde_json::from_value(v["path"].clone()).map_err(|_| "Invalid menu path")?;
        if v["action"] == "collapse" && self.viewer.expanded.contains(&path) {
            self.fold_menu(&path);
            return Ok(());
        }
        let expand = v["action"] == "level" || v["action"] == "all";
        if path.is_empty() && expand {
            return self.expand_menu(path, Some(0), v["action"] == "all");
        }
        if path.is_empty()
            || path.len() > MAX_DEPTH
            || !self.viewer.expanded.contains(&path[..path.len() - 1])
        {
            return Err("Menu branch changed".into());
        }
        let item = self
            .viewer
            .tree
            .as_ref()
            .and_then(|tree| tree.item(&path))
            .cloned()
            .ok_or("Unknown menu item")?;
        if !self.menu_enabled(&item) {
            return Err("Expression unavailable".into());
        }
        if expand {
            if item.kind != Kind::QuickActions && item.menu.is_none() {
                return Err("Not a submenu".into());
            }
            return self.expand_menu(path, item.menu, v["action"] == "all");
        }
        // ShapeKeys are inline leaves. Their containing mesh must be visible,
        // and reset always uses the authored value in this avatar's export.
        if item.kind == Kind::ShapeKey && v["action"] == "reset" {
            self.activate_gates(&path)?;
            return self.menu_send(&item.axes[0], Scalar::Float.arg(item.value)?);
        }
        if v["action"] == "axis" {
            let i = v["axis"].as_u64().ok_or("Missing axis")? as usize;
            if (item.kind != Kind::ShapeKey && !self.viewer.expanded.contains(&path))
                || i >= item.kind.axes()
            {
                return Err("Inactive puppet".into());
            }
            let key = item.axes.get(i).ok_or("Unknown axis")?;
            let min = if item.kind == Kind::TwoAxisPuppet {
                -1.
            } else {
                0.
            };
            let value = v["value"]
                .as_f64()
                .filter(|x| (min..=1.).contains(x))
                .ok_or("Invalid axis value")?;
            let kind = self
                .menu_type(key)
                .filter(|k| *k != Scalar::Bool)
                .ok_or("Axis unavailable")?;
            let arg = kind.arg(value)?;
            self.activate_gates(&path)?;
            return self.menu_send(key, arg);
        }
        if v["action"] != "activate" || item.kind == Kind::ShapeKey {
            return Err("Invalid menu action".into());
        }
        if item.expandable() {
            if self.viewer.expanded.contains(&path) {
                self.fold_menu(&path);
                return Ok(());
            }
            let tree = self.viewer.tree.as_ref().unwrap();
            if let Some(depth) = tree.back_link(&path, item.menu) {
                // A back link folds only the current branch, keeping its siblings intact.
                self.fold_menu(&path[..=depth]);
                return Ok(());
            }
            if let Some(menu) = item.menu
                && self.visible_rows() + tree.menus[menu].len() > MAX_ROWS
            {
                return Err("Too many visible expression controls".into());
            }
            self.activate_gates(&path)?;
            self.viewer.expanded.insert(path);
            self.viewer.revision += 1;
            return Ok(());
        }
        self.activate_gates(&path[..path.len() - 1])?;
        if let Some(key) = item.parameter {
            let kind = self.menu_type(&key).ok_or("Parameter unavailable")?;
            let mut arg = kind.arg(item.value)?;
            if item.kind == Kind::Toggle && self.matches_menu_value(&key, &arg) {
                arg = kind.arg(0.)?;
            }
            self.menu_send(&key, arg.clone())?;
            if item.kind == Kind::Button {
                self.viewer
                    .pulses
                    .insert(key, (Instant::now() + Duration::from_secs(1), arg));
            }
        }
        Ok(())
    }
}
