//! Only published setup assets are selectable. Never follow URLs from the release listing.
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, io::Read};
use vrcq::release::{REPO, Result, SETUP, version};

#[derive(Clone, Debug)]
pub struct Package {
    pub version: String,
    pub size: usize,
    digest: String,
}

impl Package {
    fn from_release(item: &Value) -> Option<Self> {
        if item["draft"] != false || item["prerelease"] != false {
            return None;
        }
        let tag = item["tag_name"].as_str()?.strip_prefix('v')?;
        let asset = item["assets"]
            .as_array()?
            .iter()
            .find(|a| a["name"] == SETUP && a["state"] == "uploaded")?;
        let size = usize::try_from(asset["size"].as_u64()?).ok()?;
        let digest = asset["digest"].as_str()?.strip_prefix("sha256:")?;
        if !(1..=32 * 1024 * 1024).contains(&size)
            || digest.len() != 64
            || !digest.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return None;
        }
        Some(Self {
            version: tag.into(),
            size,
            digest: digest.to_ascii_lowercase(),
        })
    }

    /// The setup file that opened this window. It needs no download.
    pub fn bundled(bytes: &[u8]) -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION").into(),
            size: bytes.len(),
            digest: format!("{:x}", Sha256::digest(bytes)),
        }
    }

    pub fn read(&self, mut reader: impl Read, mut progress: impl FnMut(usize)) -> Result<Vec<u8>> {
        let mut bytes = vec![0; self.size];
        let mut read = 0;
        for chunk in bytes.chunks_mut(32768) {
            reader.read_exact(chunk).map_err(|_| "network")?;
            read += chunk.len();
            progress(read);
        }
        if reader.read(&mut [0]).map_err(|_| "network")? != 0 {
            return Err("changed");
        }
        Ok(bytes)
    }

    // The size and SHA-256 are provided by GitHub on the asset itself.
    pub fn check(&self, bytes: &[u8]) -> Result<()> {
        if bytes.len() != self.size || format!("{:x}", Sha256::digest(bytes)) != self.digest {
            return Err("changed");
        }
        Ok(())
    }
}

/// Releases up to 0.0.9 reject a settings file in any other language.
pub fn language<'a>(tag: &str, chosen: &'a str) -> &'a str {
    if matches!(chosen, "ja" | "en") || version(tag).is_ok_and(|v| v > [0, 0, 9]) {
        chosen
    } else {
        "en"
    }
}

/// Offer the bundled version in order, even offline or before it is published.
pub fn include(packages: &mut Vec<Package>, bundled: Package) {
    packages.retain(|p| p.version != bundled.version);
    let key = version(&bundled.version);
    let at = packages.partition_point(|p| version(&p.version) > key);
    packages.insert(at, bundled);
}

pub fn list(mut get: impl FnMut(&str) -> Result<Vec<u8>>) -> Result<Vec<Package>> {
    let mut versions = BTreeMap::new();
    for page in 1..=10 {
        let url = format!(
            "https://api.github.com/repos/{}/releases?per_page=100&page={page}",
            REPO.trim()
        );
        let items: Vec<Value> = serde_json::from_slice(&get(&url)?).map_err(|_| "invalid")?;
        for package in items.iter().filter_map(Package::from_release) {
            if let Ok(key) = version(&package.version) {
                versions.insert(key, package);
            }
        }
        if items.len() < 100 {
            break;
        }
    }
    Ok(versions.into_values().rev().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_releases_get_a_language_they_can_load() {
        assert_eq!(language("0.0.9", "ko"), "en");
        assert_eq!(language("0.0.9", "ja"), "ja");
        assert_eq!(language("0.0.10", "ko"), "ko");
    }
    use serde_json::json;

    fn item(tag: &str) -> Value {
        json!({"tag_name":tag,"draft":false,"prerelease":false,"assets":[{
            "name":"VRCQ-Setup.exe","state":"uploaded","size":3,
            "digest":format!("sha256:{:x}", Sha256::digest(b"abc"))
        }]})
    }

    #[test]
    fn only_complete_stable_versions_in_numeric_order() {
        let mut items = vec![item("v1.9.9"), item("v1.10.0"), item("v1.9.9")];
        for bad in ["2.0.0", "v2.0.0-beta", "v2.0.0/../", "v2.0.01"] {
            items.push(item(bad));
        }
        for key in ["draft", "prerelease"] {
            let mut excluded = item("v2.0.0");
            excluded[key] = json!(true);
            items.push(excluded);
        }
        for (key, value) in [
            ("state", json!("new")),
            ("size", json!(0)),
            ("size", json!(33554433)),
            ("name", json!("x.exe")),
            ("digest", json!("invalid")),
        ] {
            let mut invalid = item("v2.0.0");
            invalid["assets"][0][key] = value;
            items.push(invalid);
        }
        let packages = list(|_| Ok(serde_json::to_vec(&items).unwrap())).unwrap();
        assert_eq!(
            packages
                .iter()
                .map(|p| p.version.as_str())
                .collect::<Vec<_>>(),
            ["1.10.0", "1.9.9"]
        );
    }

    #[test]
    fn the_bundled_version_is_listed_once_in_order() {
        let own = Package::bundled(b"setup");
        own.check(b"setup").unwrap();
        let mut packages = Vec::new();
        for expected in [1, 1] {
            include(&mut packages, own.clone());
            assert_eq!(packages.len(), expected);
        }
        let items = [item("v65535.0.0"), item("v0.0.1")];
        let mut packages = list(|_| Ok(serde_json::to_vec(&items).unwrap())).unwrap();
        include(&mut packages, own.clone());
        let versions: Vec<_> = packages.iter().map(|p| p.version.as_str()).collect();
        assert_eq!(versions, ["65535.0.0", own.version.as_str(), "0.0.1"]);
    }

    #[test]
    fn merges_pages_and_handles_errors() {
        let pages = [vec![item("v0.0.4"); 100], vec![item("v0.0.1")]];
        let mut calls = 0;
        let versions = list(|url| {
            calls += 1;
            assert!(url.ends_with(&format!("&page={calls}")));
            Ok(serde_json::to_vec(&pages[calls - 1]).unwrap())
        })
        .unwrap();
        assert_eq!(versions.len(), 2);
        assert_eq!(versions[1].version, "0.0.1");
        assert_eq!(list(|_| Err("network")).unwrap_err(), "network");
        assert_eq!(list(|_| Ok(b"{}".to_vec())).unwrap_err(), "invalid");
    }

    #[test]
    fn reports_progress_and_rejects_truncation_or_replacement() {
        let mut package = Package::from_release(&item("v1.0.1")).unwrap();
        package.check(b"abc").unwrap();
        assert!(package.check(b"xyz").is_err());
        assert!(package.read(&b"ab"[..], |_| {}).is_err());
        assert!(package.read(&b"abcd"[..], |_| {}).is_err());
        let mut counts = vec![];
        package.size = 70000;
        let data = vec![42; package.size];
        assert_eq!(package.read(&data[..], |n| counts.push(n)).unwrap(), data);
        assert_eq!(counts, [32768, 65536, 70000]);
    }
}
