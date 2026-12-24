//! Resolve VRChat in this Windows session without reading command lines,
//! account data or game memory. Each launch profile has a distinct OSC port.
use super::{Targets, named_event, ports, processes::processes};
use std::{
    collections::BTreeMap,
    os::windows::io::OwnedHandle,
    path::PathBuf,
    process::Command,
    sync::{LazyLock, Mutex, MutexGuard},
    time::{Duration, Instant},
};
use vrcq::model::{LaunchProfile, Res};
use winreg::{
    RegKey,
    enums::{HKEY_CLASSES_ROOT, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY},
};

#[derive(Default)]
struct Clients {
    checked: Option<Instant>,
    ids: Vec<u16>,
    pids: BTreeMap<u16, u32>,
    starting: BTreeMap<u16, (Instant, OwnedHandle)>,
    /// Every known game process, with a deadline while it is still booting.
    /// Games already open when VRCQ starts have none.
    boot: BTreeMap<u32, Option<Instant>>,
    scanned: bool,
}

const BOOT: Duration = Duration::from_secs(90);
// Discovery needs a few seconds after the OSC port opens.
const PORT_OPEN: Duration = Duration::from_secs(8);

static CLIENTS: LazyLock<Mutex<Clients>> = LazyLock::new(Default::default);

pub fn configure(profiles: &[LaunchProfile]) {
    let mut state = CLIENTS.lock().unwrap();
    state.ids = profiles.iter().map(|p| p.id).collect();
    state.checked = None;
}

fn clients() -> MutexGuard<'static, Clients> {
    let mut state = CLIENTS.lock().unwrap();
    if state
        .checked
        .is_none_or(|t| t.elapsed() >= Duration::from_secs(1))
    {
        state.refresh();
    }
    state
}

/// Only consider the game process in this session and a single loopback listener.
pub fn query_port(id: u16) -> Option<u16> {
    ports::listener(running(id)?)
}

fn running(id: u16) -> Option<u32> {
    clients().pids.get(&id).copied()
}

pub fn selected(pid: u32, targets: &[u16]) -> bool {
    let state = clients();
    targets.iter().any(|id| state.pids.get(id) == Some(&pid))
}

pub fn status() -> (Vec<u16>, Vec<u16>) {
    let state = clients();
    (
        state.pids.keys().copied().collect(),
        state
            .starting
            .keys()
            .chain(
                state
                    .pids
                    .iter()
                    .filter(|(_, pid)| {
                        matches!(state.boot.get(pid), Some(Some(end)) if Instant::now() < *end)
                    })
                    .map(|(id, _)| id),
            )
            .copied()
            .collect(),
    )
}

impl Clients {
    fn refresh(&mut self) {
        self.checked = Some(Instant::now());
        let Ok(snapshot) = processes(Targets {
            vrchat: true,
            unity: false,
        }) else {
            return;
        };
        let games = snapshot.games;
        self.pids.retain(|_, pid| games.contains(pid));
        self.boot.retain(|pid, _| games.contains(pid));
        let deadline = self.scanned.then(|| Instant::now() + BOOT);
        for &pid in &games {
            self.boot.entry(pid).or_insert(deadline);
        }
        self.scanned = true;
        self.starting
            .retain(|_, (when, _)| when.elapsed() < Duration::from_secs(45));
        if games.is_empty() {
            return;
        }
        let ports = ports::receivers(&games);
        for pid in ports.values() {
            if let Some(Some(end)) = self.boot.get_mut(pid) {
                *end = (*end).min(Instant::now() + PORT_OPEN);
            }
        }
        for &id in &self.ids {
            if let Some(&pid) = ports.get(&LaunchProfile::ports(id).0) {
                self.pids.retain(|_, old| *old != pid);
                self.pids.insert(id, pid);
                self.starting.remove(&id);
            }
        }
        // The application window may appear before OSC is enabled. Keep a
        // single pending launch associated with that process until it exits.
        let mut other = games
            .iter()
            .filter(|pid| !self.pids.values().any(|p| p == *pid));
        if let Some(&pid) = other.next()
            && other.next().is_none()
        {
            if self.starting.len() == 1 {
                let (id, _) = self.starting.pop_first().unwrap();
                self.pids.insert(id, pid);
            } else if self.starting.is_empty() && self.ids.contains(&0) {
                self.pids.entry(0).or_insert(pid);
            }
        }
    }
}

// The URI handler can still point to a previous Steam library after a move.
// Read only the install directory, never execute a registry command string.
fn launcher() -> Option<PathBuf> {
    let steam = RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Steam App 438100",
            KEY_READ | KEY_WOW64_64KEY,
        )
        .and_then(|k| k.get_value::<String, _>("InstallLocation"))
        .ok()
        .map(|root| PathBuf::from(root).join("launch.exe"));
    let url = RegKey::predef(HKEY_CLASSES_ROOT)
        .open_subkey(r"vrchat\shell\open\command")
        .and_then(|k| k.get_value::<String, _>(""))
        .ok()
        .and_then(|cmd| {
            cmd.strip_prefix('"')?
                .split_once('"')
                .map(|(p, _)| PathBuf::from(p))
        });
    [steam, url].into_iter().flatten().find(|exe| {
        exe.is_absolute()
            && exe
                .file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("launch.exe"))
            && exe.is_file()
            && exe.with_file_name("VRChat.exe").is_file()
    })
}

pub fn launch(profile: &LaunchProfile) -> Res<()> {
    let mut state = clients();
    state.refresh();
    if state.pids.contains_key(&profile.id) || state.starting.contains_key(&profile.id) {
        return Ok(());
    }
    let (lock, existing) = named_event(&format!(r"Local\VRCQ.Launch.{}", profile.id))
        .ok_or("VRChat launch unavailable")?;
    if existing {
        return Ok(());
    }
    let exe = launcher().ok_or("VRChat launcher not found")?;
    Command::new(&exe)
        .current_dir(exe.parent().unwrap())
        .args(profile.arguments())
        .spawn()
        .map_err(|e| e.to_string())?;
    state.starting.insert(profile.id, (Instant::now(), lock));
    Ok(())
}
