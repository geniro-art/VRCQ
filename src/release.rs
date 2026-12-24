//! Common Windows download and staging code. Authentication is handled by each caller.
pub const REPO: &str = include_str!("../tools/updates.repo");
pub const SETUP: &str = "VRCQ-Setup.exe";
pub type Result<T> = std::result::Result<T, &'static str>;

pub fn version(text: &str) -> Result<[u16; 3]> {
    let mut parts = text.split('.');
    let mut result = [0; 3];
    for value in &mut result {
        let part = parts.next().ok_or("invalid")?;
        *value = part.parse().map_err(|_| "invalid")?;
        if part != value.to_string() {
            return Err("invalid");
        }
    }
    if parts.next().is_some() {
        return Err("invalid");
    }
    Ok(result)
}

pub fn setup_url(tag: &str) -> String {
    format!(
        "https://github.com/{}/releases/download/v{tag}/{SETUP}",
        REPO.trim()
    )
}

#[cfg(windows)]
pub mod windows {
    use super::*;
    use std::{
        fs::{self, OpenOptions},
        io::{Read, Write},
        os::windows::fs::OpenOptionsExt,
        path::{Path, PathBuf},
        process::Child,
        time::Duration,
    };
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    use winreg::{
        RegKey,
        enums::{HKEY_CURRENT_USER, KEY_QUERY_VALUE},
    };

    pub const EXE: &str = "VRCQ.exe";

    /// `root` is the settings folder, `%LOCALAPPDATA%\VRCQ`.
    pub fn default_dir(root: &Path) -> PathBuf {
        root.with_file_name("Programs").join("VRCQ")
    }

    /// The version and folder that setup recorded for this Windows user.
    pub fn installed() -> Option<(String, PathBuf)> {
        let key = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(
                r"Software\Microsoft\Windows\CurrentVersion\Uninstall\VRCQ",
                KEY_QUERY_VALUE,
            )
            .ok()?;
        let current: String = key.get_value("DisplayVersion").ok()?;
        version(&current).ok()?;
        let dir = PathBuf::from(key.get_value::<String, _>("InstallLocation").ok()?);
        (dir.is_absolute() && dir.join(EXE).is_file()).then_some((current, dir))
    }

    /// Setup's uninstaller, if this process runs from the installed folder.
    pub fn uninstaller() -> Option<PathBuf> {
        let (_, dir) = installed()?;
        let exe = std::env::current_exe().ok()?;
        let path = dir.join("Uninstall.exe");
        (exe.as_os_str().eq_ignore_ascii_case(dir.join(EXE)) && path.is_file()).then_some(path)
    }

    pub fn get(agent: &ureq::Agent, url: &str, limit: u64) -> Result<Vec<u8>> {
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

    pub fn agent(timeout_secs: u64) -> ureq::Agent {
        ureq::Agent::config_builder()
            .user_agent(concat!("VRCQ/", env!("CARGO_PKG_VERSION")))
            .https_only(true)
            .max_redirects(5)
            .timeout_global(Some(Duration::from_secs(timeout_secs)))
            .tls_config(
                TlsConfig::builder()
                    .provider(TlsProvider::NativeTls)
                    .root_certs(RootCerts::PlatformVerifier)
                    .build(),
            )
            .build()
            .into()
    }

    pub fn launch(
        dir: &Path,
        bytes: &[u8],
        launch: impl FnOnce(&Path) -> Result<Child>,
    ) -> Result<Child> {
        fs::create_dir_all(dir).map_err(|_| "write")?;
        let path = dir.join(SETUP);
        let _ = fs::remove_file(&path);
        {
            let mut file = fs::File::create_new(&path).map_err(|_| "write")?;
            file.write_all(bytes)
                .and_then(|_| file.sync_all())
                .map_err(|_| "write")?;
        }
        // Hold a read-only handle that denies writers and replacement through launch.
        let mut locked = OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&path)
            .map_err(|_| "write")?;
        let mut staged = vec![0; bytes.len()];
        if locked.metadata().map_err(|_| "write")?.len() != bytes.len() as u64
            || locked.read_exact(&mut staged).is_err()
            || staged != bytes
        {
            return Err("write");
        }
        launch(&path)
    }
}
