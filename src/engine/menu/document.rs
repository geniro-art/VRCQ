//! The menu exported by Unity. Validate it completely before anything uses it.
use super::{MAX_DEPTH, MAX_ROWS, Res};
use crate::model::{
    MANIFEST_PREFIX, MAX_FILE, MAX_MANIFEST_PARTS, Manifest, PRODUCT_PREFIX, avatar_id,
    check_manifests,
};
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use flate2::bufread::GzDecoder;
use rosc::OscType as Arg;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    io::Read,
};

const MAX_BYTES: u64 = 8 * 1024 * 1024;
const CHUNK_SIZE: usize = 208;

/// The complete document travels in names, so no initial value or UDP ordering
/// is required. Only reconstruct it from one snapshot of the current avatar.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AvatarManifest {
    pub version: u32,
    pub avatar: String,
    pub expressions: Option<Tree>,
    pub manifests: Vec<Manifest>,
}

impl AvatarManifest {
    pub fn decode(parts: &BTreeSet<String>, id: &str) -> Res<Self> {
        if !avatar_id(id) || !(1..=MAX_MANIFEST_PARTS).contains(&parts.len()) {
            return Err("Invalid avatar or fragment count".into());
        }
        let bytes = unpack(MANIFEST_PREFIX, parts.iter(), parts.len(), MAX_BYTES)?;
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

/// Join the sorted fragments of one document and decompress it.
pub(crate) fn unpack<'a>(
    prefix: &str,
    parts: impl Iterator<Item = &'a String>,
    count: usize,
    limit: u64,
) -> Res<Vec<u8>> {
    let mut encoded = String::with_capacity(count * CHUNK_SIZE);
    for (index, part) in parts.enumerate() {
        let payload = part
            .strip_prefix(&format!("{prefix}{index:04}_{count:04}_"))
            .filter(|s| {
                (1..=CHUNK_SIZE).contains(&s.len()) && (index + 1 == count || s.len() == CHUNK_SIZE)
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
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "Corrupt avatar manifest")?;
    if bytes.len() as u64 > limit || !decoder.into_inner().is_empty() {
        return Err("Invalid avatar manifest size".into());
    }
    Ok(bytes)
}

/// Each product embeds one plain manifest under its own eight-digit ID. A
/// damaged product must not disable the others.
pub(super) fn products(parts: &BTreeSet<String>, id: &str) -> (Vec<Manifest>, Vec<String>) {
    if parts.len() > MAX_MANIFEST_PARTS {
        return (vec![], vec!["Too many product fragments".into()]);
    }
    let mut groups = BTreeMap::<&str, Vec<&String>>::new();
    for part in parts {
        // Names come from the avatar. Slice only at valid character boundaries.
        let end = PRODUCT_PREFIX.len() + 9;
        groups
            .entry(part.get(..end).unwrap_or(part))
            .or_default()
            .push(part);
    }
    let (mut manifests, mut errors) = (Vec::<Manifest>::new(), vec![]);
    for (prefix, group) in groups {
        let read = || -> Res<Manifest> {
            let key = prefix
                .strip_prefix(PRODUCT_PREFIX)
                .and_then(|s| s.strip_suffix('_'))
                .unwrap_or_default();
            if key.len() != 8 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("Invalid product ID".into());
            }
            let count = group.len();
            let bytes = unpack(prefix, group.into_iter(), count, MAX_FILE)?;
            let manifest: Manifest = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
            check_manifests(std::slice::from_ref(&manifest), id)?;
            Ok(manifest)
        };
        match read() {
            Ok(m) if manifests.iter().any(|old| old.name == m.name) => {}
            Ok(m) => manifests.push(m),
            Err(err) => errors.push(format!("VRCQ — {err}")),
        }
    }
    (manifests, errors)
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
pub(super) enum Scalar {
    Bool,
    Int,
    Float,
}

impl Scalar {
    pub fn accepts(self, value: &Value) -> bool {
        match self {
            Self::Bool => value.is_boolean(),
            Self::Int => value.is_i64(),
            Self::Float => value.is_f64(),
        }
    }
    pub fn arg(self, value: f64) -> Res<Arg> {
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
pub(super) enum Kind {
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
    pub fn axes(self) -> usize {
        match self {
            Self::RadialPuppet | Self::ShapeKey => 1,
            Self::TwoAxisPuppet => 2,
            Self::FourAxisPuppet => 4,
            _ => 0,
        }
    }
    /// The lowest value of an axis. The highest is always 1.
    pub fn min(self) -> i32 {
        if self == Self::TwoAxisPuppet { -1 } else { 0 }
    }
}

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub(super) struct Item {
    pub label: String,
    pub kind: Kind,
    pub menu: Option<usize>,
    pub parameter: Option<String>,
    #[serde(default)]
    pub value: f64,
    #[serde(default)]
    pub axes: Vec<String>,
    #[serde(default)]
    pub labels: Vec<String>,
    pub icon: Option<usize>,
}

impl Item {
    pub fn expandable(&self) -> bool {
        !matches!(self.kind, Kind::Button | Kind::Toggle | Kind::ShapeKey)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Tree {
    pub version: u32,
    pub avatar: String,
    pub menus: Vec<Vec<Item>>,
    pub types: BTreeMap<String, Scalar>,
    #[serde(default)]
    pub icons: Vec<String>,
    #[serde(skip)]
    pub shapes: Vec<ShapeGroup>,
    /// Parents come before their children.
    #[serde(skip)]
    pub objects: Vec<Object>,
}

pub(super) struct Object {
    pub item: Item,
    pub depth: usize,
}

pub(super) struct ShapeGroup {
    pub mesh: String,
    pub keys: Vec<Item>,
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
    pub fn load(path: &std::path::Path, avatar: &str) -> Res<Self> {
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
        tree.separate_shapes();
        tree.separate_objects();
        // VRChat adds Quick Actions at runtime. Never trust a manifest to define it.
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

    // Unity exports Runtime ShapeKey as virtual folders alongside real menu
    // controls. Follow only ungated paths. A custom submenu that needs a
    // parameter must still be operated through Expression, including its gates.
    fn separate_shapes(&mut self) {
        let mut seen = BTreeSet::from([0]);
        let mut pending = VecDeque::from([(0, String::new(), 1)]);
        let mut emptied = BTreeSet::new();
        while let Some((index, mesh, depth)) = pending.pop_front() {
            let rows = &mut self.menus[index];
            let mut keys = Vec::new();
            rows.retain(|row| {
                if row.kind == Kind::ShapeKey {
                    keys.push(row.clone());
                    return false;
                }
                if let Some(child) = row.menu
                    && row.parameter.is_none()
                    && depth < MAX_DEPTH
                    && seen.insert(child)
                {
                    pending.push_back((child, row.label.clone(), depth + 1));
                }
                true
            });
            if !keys.is_empty() {
                self.shapes.push(ShapeGroup { mesh, keys });
                if rows.is_empty() {
                    emptied.insert(index);
                }
            }
        }
        // Remove only the folders emptied above, including their empty parents.
        while !emptied.is_empty() {
            let mut parents = BTreeSet::new();
            for (index, rows) in self.menus.iter_mut().enumerate() {
                if rows.is_empty() {
                    continue;
                }
                rows.retain(|item| item.menu.is_none_or(|child| !emptied.contains(&child)));
                if rows.is_empty() {
                    parents.insert(index);
                }
            }
            emptied = parents;
        }
    }

    // Runtime Object exports a folder of switches for Local and Global. The
    // children of an object are in a folder with its label. A folder with
    // anything else in it stays in Expression.
    fn separate_objects(&mut self) {
        let mut objects = Vec::new();
        let mut rows = std::mem::take(&mut self.menus[0]);
        rows.retain(|row| {
            let Some(menu) = row.menu.filter(|_| row.parameter.is_none()) else {
                return true;
            };
            let mut found = Vec::new();
            let only = self.collect_objects(menu, 0, &mut BTreeSet::from([0]), &mut found);
            if !only || found.is_empty() {
                return true;
            }
            objects.append(&mut found);
            false
        });
        self.menus[0] = rows;
        self.objects = objects;
    }

    fn is_object(&self, item: &Item) -> bool {
        item.kind == Kind::Toggle
            && item.value == 1.
            && item.parameter.as_ref().is_some_and(|key| {
                key.strip_prefix("VRCQ_OB_L_")
                    .or_else(|| key.strip_prefix("VRCQ_OB_G_"))
                    .is_some_and(|s| s.len() == 16 && s.bytes().all(|c| c.is_ascii_hexdigit()))
                    && self.types.get(key) == Some(&Scalar::Bool)
            })
    }

    /// False if the folder holds something else.
    fn collect_objects(
        &self,
        menu: usize,
        depth: usize,
        seen: &mut BTreeSet<usize>,
        found: &mut Vec<Object>,
    ) -> bool {
        if depth >= MAX_DEPTH || !seen.insert(menu) {
            return false;
        }
        let rows = &self.menus[menu];
        let (switches, folders): (Vec<_>, Vec<_>) =
            rows.iter().partition(|item| self.is_object(item));
        if folders.iter().any(|folder| {
            folder.menu.is_none()
                || folder.parameter.is_some()
                || !switches.iter().any(|item| item.label == folder.label)
        }) {
            return false;
        }
        switches.into_iter().all(|item| {
            found.push(Object {
                item: item.clone(),
                depth,
            });
            folders
                .iter()
                .filter(|folder| folder.label == item.label)
                .filter_map(|folder| folder.menu)
                .all(|child| self.collect_objects(child, depth + 1, seen, found))
        })
    }

    pub fn item(&self, path: &[usize]) -> Option<&Item> {
        let (&slot, ancestors) = path.split_last()?;
        let mut menu = 0;
        for &index in ancestors {
            menu = self.menus.get(menu)?.get(index)?.menu?;
        }
        self.menus.get(menu)?.get(slot)
    }

    // A link to an ancestor is navigation, never an expandable copy of the tree.
    pub fn back_link(&self, path: &[usize], target: Option<usize>) -> Option<usize> {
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
