//! Optional per-user Windows startup. The watcher needs no WebView or OSC socket.
pub mod clients;
mod ports;
mod processes;
use crate::{
    instance::{APP, named_event},
    package,
};
use processes::{Processes, processes};
use std::{
    env,
    ffi::OsString,
    io,
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::Path,
    process::Command,
    sync::OnceLock,
    thread,
    time::Duration,
};
use vrcq::win32::wide;
use windows_sys::Win32::{
    Foundation::WAIT_OBJECT_0,
    System::Threading::{OpenEventW, SYNCHRONIZATION_SYNCHRONIZE, SetEvent, WaitForSingleObject},
};
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE},
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const ENTRY: &str = "VRCQ";
/// A package keeps the choice in its own key. Windows owns the sign-in entry.
const PACKAGE: &str = r"Software\VRCQ";
const PACKAGE_ENTRY: &str = "Startup";
const WATCH: &str = r"Local\VRCQ.Watcher";
const POLL: Duration = Duration::from_secs(2);
static SHOW: OnceLock<OwnedHandle> = OnceLock::new();

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Targets {
    pub vrchat: bool,
    pub unity: bool,
}

impl Targets {
    fn flag(self) -> Option<&'static str> {
        match (self.vrchat, self.unity) {
            (true, false) => Some("--watch"), // Existing 0.1 installations.
            (false, true) => Some("--watch-unity"),
            (true, true) => Some("--watch-both"),
            (false, false) => None,
        }
    }
    fn find(matches: impl Fn(&str) -> bool) -> Self {
        [(true, false), (false, true), (true, true)]
            .map(|(vrchat, unity)| Self { vrchat, unity })
            .into_iter()
            .find(|option| option.flag().is_some_and(&matches))
            .unwrap_or_default()
    }
    fn parse(exe: &Path, value: &OsString) -> Self {
        Self::find(|flag| command_line(exe, flag).as_ref().ok() == Some(value))
    }
}

fn command_line(exe: &Path, flag: &str) -> io::Result<OsString> {
    let mut cmd = OsString::from("\"");
    cmd.push(exe);
    cmd.push("\" ");
    cmd.push(flag);
    if cmd.encode_wide().count() >= 260 {
        return Err(io::Error::other(
            "Move VRCQ to a shorter path to enable startup.",
        ));
    }
    Ok(cmd)
}

fn registered(exe: &Path) -> Targets {
    if package::packaged() {
        return RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(PACKAGE, KEY_QUERY_VALUE)
            .and_then(|key| key.get_value::<String, _>(PACKAGE_ENTRY))
            .map(|value| Targets::find(|flag| flag == value))
            .unwrap_or_default();
    }
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN, KEY_QUERY_VALUE)
        .and_then(|key| key.get_value::<OsString, _>(ENTRY))
        .map(|value| Targets::parse(exe, &value))
        .unwrap_or_default()
}

pub fn enabled() -> Targets {
    if package::packaged() && !package::startup_allowed() {
        return Targets::default();
    }
    env::current_exe()
        .map(|exe| registered(&exe))
        .unwrap_or_default()
}

pub fn set_enabled(targets: Targets) -> Result<(), String> {
    if package::packaged() {
        return configure_package(targets);
    }
    configure(targets).map_err(|err| err.to_string())
}

fn configure_package(targets: Targets) -> Result<(), String> {
    let flag = targets.flag();
    package::allow_startup(flag.is_some())?;
    // An empty value also stops a running watcher.
    RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey_with_flags(PACKAGE, KEY_SET_VALUE)
        .and_then(|(key, _)| key.set_value(PACKAGE_ENTRY, &flag.unwrap_or_default()))
        .map_err(|err| err.to_string())?;
    if let Some(flag) = flag {
        env::current_exe()
            .and_then(|exe| Command::new(exe).arg(flag).spawn())
            .map_err(|err| err.to_string())?;
    }
    Ok(())
}

fn configure(targets: Targets) -> io::Result<()> {
    let exe = env::current_exe()?;
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey_with_flags(RUN, KEY_QUERY_VALUE | KEY_SET_VALUE)?;
    let previous: Option<OsString> = match key.get_value(ENTRY) {
        Ok(value) => Some(value),
        Err(err) if err.kind() == io::ErrorKind::NotFound => None,
        Err(err) => return Err(err),
    };
    let Some(flag) = targets.flag() else {
        if previous
            .as_ref()
            .is_some_and(|v| Targets::parse(&exe, v).flag().is_some())
        {
            key.delete_value(ENTRY)?;
        }
        return Ok(());
    };
    let cmd = command_line(&exe, flag)?;
    key.set_value(ENTRY, &cmd)?;
    // Start watching in this session too, without asking for another sign-in.
    if let Err(err) = Command::new(&exe).arg(flag).spawn() {
        match previous {
            Some(old) => key.set_value(ENTRY, &old)?,
            None => key.delete_value(ENTRY)?,
        }
        return Err(err);
    }
    Ok(())
}

pub fn update_event() -> Option<OwnedHandle> {
    let (event, existing) = named_event(&format!(r"Local\VRCQ.Update.{}", std::process::id()))?;
    (!existing).then_some(event)
}

pub fn claim(linked: bool) -> bool {
    let Some((event, existing)) = named_event(APP) else {
        return false;
    };
    if existing {
        if !linked {
            unsafe { SetEvent(event.as_raw_handle()) };
        }
        return false;
    }
    SHOW.set(event).is_ok()
}

// An explicit extra window owns a different settings directory and WebView.
// Ordinary launches still reveal the main window, as do the startup watchers.
pub fn claim_window() -> Result<u16, String> {
    for slot in 1..=u16::MAX {
        let (event, existing) =
            named_event(&format!(r"Local\VRCQ.Window.{slot}")).ok_or("Window unavailable")?;
        if !existing {
            SHOW.set(event).map_err(|_| "Window already open")?;
            return Ok(slot);
        }
    }
    Err("No free window slot".into())
}

pub fn wait_for_show(timeout_ms: u32) -> bool {
    SHOW.get().is_some_and(|event| unsafe {
        WaitForSingleObject(event.as_raw_handle(), timeout_ms) == WAIT_OBJECT_0
    })
}

fn app_running() -> bool {
    let h = unsafe { OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide(APP).as_ptr()) };
    if h.is_null() {
        return false;
    }
    drop(unsafe { OwnedHandle::from_raw_handle(h) });
    true
}

// Leave the app running if Unity opened while the VRChat-linked instance was active.
pub fn game_closed(watch_unity: bool) -> bool {
    processes(Targets {
        vrchat: true,
        unity: watch_unity,
    })
    .is_ok_and(|p| p.games.is_empty() && p.editors.is_empty())
}

pub fn watch() {
    let Ok(exe) = env::current_exe() else { return };
    let Some((guard, existing)) = named_event(WATCH) else {
        return;
    };
    let _guard = if existing {
        // A watcher from a previous EXE location may still be exiting.
        drop(guard);
        thread::sleep(POLL + Duration::from_millis(200));
        let Some((guard, false)) = named_event(WATCH) else {
            return;
        };
        guard
    } else {
        guard
    };
    let mut previous = Processes::default();
    loop {
        let targets = registered(&exe);
        if targets.flag().is_none() {
            break;
        }
        // Closing VRCQ by hand keeps it closed until a new process starts.
        if let Some(mode) = previous.launch(processes(targets))
            && !app_running()
        {
            let _ = Command::new(&exe).arg(mode).spawn();
        }
        thread::sleep(POLL);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_existing_instance_only_shows_for_a_manual_launch() {
        assert!(claim(true));
        assert!(app_running());
        assert!(!claim(true));
        assert!(!wait_for_show(0));
        assert!(!claim(false));
        assert!(wait_for_show(100));
        assert!(!wait_for_show(0));
    }

    #[test]
    fn startup_modes_roundtrip_and_ignore_other_locations() {
        let path = Path::new(r"C:\VRCQ.exe");
        assert!(Targets::default().flag().is_none());
        for (vrchat, unity) in [(false, true), (true, false), (true, true)] {
            let mode = Targets { vrchat, unity };
            let value = command_line(path, mode.flag().unwrap()).unwrap();
            assert_eq!(Targets::parse(path, &value), mode);
            assert_eq!(
                Targets::parse(Path::new(r"D:\VRCQ.exe"), &value),
                Targets::default()
            );
        }
    }

    #[test]
    fn watch_command_preserves_spaces_and_unicode() {
        let path = Path::new(r"C:\Apps & Tools\日本語\VRCQ.exe");
        assert_eq!(
            command_line(path, "--watch").unwrap(),
            r#""C:\Apps & Tools\日本語\VRCQ.exe" --watch"#
        );
        assert!(command_line(Path::new(&"あ".repeat(260)), "--watch-both").is_err());
    }
}
