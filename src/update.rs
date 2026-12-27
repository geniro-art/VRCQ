//! Only the Windows UI can ask for a release. The updater has no OSC or MCP endpoint.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use minisign_verify::{PublicKey, Signature};
use serde_json::Value;

#[cfg(test)]
use vrcq::release::SETUP;
use vrcq::release::{Result, setup_url, version};
const PUBLIC_KEY: &str = include_str!("../tools/update.pub");
const PLATFORM: &str = "windows-x86_64-nsis";
const CURRENT: &str = env!("CARGO_PKG_VERSION");
fn verify(bytes: &[u8], signature: &[u8], expected: &str) -> Result<()> {
    let key = PublicKey::decode(PUBLIC_KEY).map_err(|_| "signature")?;
    let raw = STANDARD
        .decode(signature.trim_ascii())
        .map_err(|_| "signature")?;
    let signature = Signature::decode(std::str::from_utf8(&raw).map_err(|_| "signature")?)
        .map_err(|_| "signature")?;
    key.verify(bytes, &signature, false)
        .map_err(|_| "signature")?;
    if signature.trusted_comment() != expected {
        return Err("signature");
    }
    Ok(())
}

#[derive(Debug)]
struct Release {
    version: String,
    url: String,
    signature: String,
}

impl Release {
    fn read(bytes: &[u8], signature: &[u8]) -> Result<Self> {
        verify(bytes, signature, "VRCQ latest.json")?;
        let doc: Value = serde_json::from_slice(bytes).map_err(|_| "invalid")?;
        let tag = doc["version"].as_str().ok_or("invalid")?;
        version(tag)?;
        let url = setup_url(tag);
        let platform = &doc["platforms"][PLATFORM];
        if platform["url"] != url {
            return Err("invalid");
        }
        Ok(Self {
            version: tag.into(),
            url,
            signature: platform["signature"].as_str().ok_or("invalid")?.into(),
        })
    }

    fn available(&self) -> Result<bool> {
        Ok(version(&self.version)? > version(CURRENT)?)
    }

    fn verify_setup(&self, bytes: &[u8]) -> Result<()> {
        verify(
            bytes,
            self.signature.as_bytes(),
            &format!("VRCQ {} {PLATFORM}", self.version),
        )
    }
}

#[cfg(windows)]
pub use windows::{Outcome, run};

#[cfg(windows)]
mod windows {
    use super::*;
    use std::{
        os::windows::io::AsRawHandle,
        path::Path,
        process::{self, Child, Command},
        time::Duration,
    };
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    use vrcq::release::{
        REPO,
        windows::{EXE, default_dir, installed, launch as stage_and_launch},
    };
    use windows_sys::Win32::{Foundation::WAIT_OBJECT_0, System::Threading::WaitForSingleObject};

    pub enum Outcome {
        Checked(Option<String>, bool),
        Ready(Child),
    }

    fn get(agent: &ureq::Agent, url: &str, limit: u64) -> Result<Vec<u8>> {
        let mut response = agent.get(url).call().map_err(|_| "network")?;
        if response.status().as_u16() != 200 {
            return Err("network");
        }
        response
            .body_mut()
            .with_config()
            .limit(limit)
            .read_to_vec()
            .map_err(|_| "network")
    }

    fn agent() -> ureq::Agent {
        ureq::Agent::config_builder()
            .user_agent(concat!("VRCQ/", env!("CARGO_PKG_VERSION")))
            .https_only(true)
            .max_redirects(5)
            .timeout_global(Some(Duration::from_secs(30)))
            .tls_config(
                TlsConfig::builder()
                    .provider(TlsProvider::NativeTls)
                    .root_certs(RootCerts::PlatformVerifier)
                    .build(),
            )
            .build()
            .into()
    }

    pub fn run(root: &Path, requested: Option<&str>) -> Result<Outcome> {
        let agent = agent();
        let url = format!(
            "https://github.com/{}/releases/latest/download/latest.json",
            REPO.trim()
        );
        let release = Release::read(
            &get(&agent, &url, 65536)?,
            &get(&agent, &format!("{url}.sig"), 4096)?,
        )?;
        let available = release.available()?;
        let Some(target) = requested else {
            let dir = installed().map_or_else(|| default_dir(root), |(_, dir)| dir);
            let portable = !std::env::current_exe()
                .is_ok_and(|exe| exe.as_os_str().eq_ignore_ascii_case(dir.join(EXE)));
            return Ok(Outcome::Checked(
                available.then_some(release.version),
                portable,
            ));
        };
        // Windows installs a package's updates. Setup would add a second copy.
        if crate::package::packaged() {
            return Err("start");
        }
        // Check again so an approval can never install a different version.
        if !available || release.version != target {
            return Err("changed");
        }
        let bytes = get(&agent, &release.url, 32 * 1024 * 1024)?;
        release.verify_setup(&bytes)?;
        let dir = root.join("Updates");
        let child = stage_and_launch(&dir, &bytes, launch)?;
        Ok(Outcome::Ready(child))
    }

    pub(super) fn launch(path: &Path) -> Result<Child> {
        let event = crate::startup::update_event().ok_or("start")?;
        let mut child = Command::new(path)
            .arg("/S")
            .arg(format!("/UPDATE={}", process::id()))
            .spawn()
            .map_err(|_| "start")?;
        // The signed installer signals only after it can wait for our process.
        if unsafe { WaitForSingleObject(event.as_raw_handle(), 15000) } != WAIT_OBJECT_0 {
            let _ = child.kill();
            return Err("start");
        }
        Ok(child)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsigned_releases_are_refused() {
        assert_eq!(Release::read(b"{}", b"").unwrap_err(), "signature");
    }

    #[test]
    fn signed_distribution() {
        let Some(folder) = std::env::var_os("VRCQ_TEST_RELEASE") else {
            return;
        };
        let read = |file: &str| std::fs::read(std::path::Path::new(&folder).join(file)).unwrap();
        let mut doc = read("latest.json");
        let signature = read("latest.json.sig");
        let mut release = Release::read(&doc, &signature).unwrap();
        assert_eq!(release.version, CURRENT);
        assert!(!release.available().unwrap());
        let mut installer = read(SETUP);
        assert!(release.url.ends_with(SETUP));
        release.verify_setup(&installer).unwrap();
        doc[0] ^= 1;
        assert!(Release::read(&doc, &signature).is_err());
        installer[64] ^= 1;
        assert!(release.verify_setup(&installer).is_err());
        installer[64] ^= 1;
        release.version = "65535.0.1".into();
        assert!(release.available().unwrap());
        assert!(release.verify_setup(&installer).is_err());
    }
}
