//! Optional per-user Windows startup. The watcher needs no WebView or OSC socket.
use std::{
    collections::BTreeSet,
    env,
    ffi::OsString,
    io,
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::Path,
    process::Command,
    ptr,
    sync::OnceLock,
    thread,
    time::Duration,
};
use windows_sys::{
    Win32::{
        Foundation::{
            ERROR_ALREADY_EXISTS, ERROR_INSUFFICIENT_BUFFER, ERROR_NO_MORE_FILES, GetLastError,
            INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
        },
        NetworkManagement::IpHelper::{
            GetExtendedTcpTable, MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID,
            TCP_TABLE_OWNER_PID_LISTENER,
        },
        Networking::WinSock::AF_INET,
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                TH32CS_SNAPPROCESS,
            },
            RemoteDesktop::ProcessIdToSessionId,
            Threading::{
                CreateEventW, GetCurrentProcessId, OpenEventW, SYNCHRONIZATION_SYNCHRONIZE,
                SetEvent, WaitForSingleObject,
            },
        },
    },
    core::{PCWSTR, w},
};
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE},
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const ENTRY: &str = "VRCQ";
#[cfg(not(test))]
const APP: PCWSTR = w!("Local\\VRCQ.Show");
#[cfg(test)]
const APP: PCWSTR = w!("Local\\VRCQ.Test.Show");
const WATCH: PCWSTR = w!("Local\\VRCQ.Watcher");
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
    fn parse(exe: &Path, value: &OsString) -> Self {
        for (vrchat, unity) in [(true, false), (false, true), (true, true)] {
            let option = Self { vrchat, unity };
            if command_line(exe, option.flag().unwrap()).as_ref().ok() == Some(value) {
                return option;
            }
        }
        Self::default()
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
    RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey_with_flags(RUN, KEY_QUERY_VALUE)
        .and_then(|key| key.get_value::<OsString, _>(ENTRY))
        .map(|value| Targets::parse(exe, &value))
        .unwrap_or_default()
}

pub fn enabled() -> Targets {
    env::current_exe()
        .map(|exe| registered(&exe))
        .unwrap_or_default()
}

pub fn set_enabled(targets: Targets) -> Result<(), String> {
    configure(targets).map_err(|err| err.to_string())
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

// An auto-reset event also serves as a lifetime guard in this logon session.
fn named_event(name: PCWSTR) -> Option<(OwnedHandle, bool)> {
    // SAFETY: callers pass valid NUL-terminated names; successful handles are
    // owned by this process and dropped exactly once.
    unsafe {
        let handle = CreateEventW(ptr::null(), 0, 0, name);
        if handle.is_null() {
            return None;
        }
        let existing = GetLastError() == ERROR_ALREADY_EXISTS;
        Some((OwnedHandle::from_raw_handle(handle), existing))
    }
}

pub fn update_event() -> Option<OwnedHandle> {
    let name: Vec<_> = format!(r"Local\VRCQ.Update.{}", std::process::id())
        .encode_utf16()
        .chain([0])
        .collect();
    let (event, existing) = named_event(name.as_ptr())?;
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

pub fn wait_for_show(timeout_ms: u32) -> bool {
    SHOW.get().is_some_and(|event| unsafe {
        WaitForSingleObject(event.as_raw_handle(), timeout_ms) == WAIT_OBJECT_0
    })
}

fn app_running() -> bool {
    let h = unsafe { OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, 0, APP) };
    if h.is_null() {
        return false;
    }
    drop(unsafe { OwnedHandle::from_raw_handle(h) });
    true
}

fn session(pid: u32) -> Option<u32> {
    let mut id = 0;
    (unsafe { ProcessIdToSessionId(pid, &mut id) } != 0).then_some(id)
}

fn exact_name(name: &[u16], exe: &[u8]) -> bool {
    name.get(exe.len()) == Some(&0)
        && exe
            .iter()
            .zip(name)
            .all(|(byte, &ch)| ch <= 127 && byte.eq_ignore_ascii_case(&(ch as u8)))
}

#[derive(Default)]
struct Processes {
    game: Option<u32>,
    editors: BTreeSet<u32>,
}
impl Processes {
    fn launch(&mut self, snapshot: io::Result<Self>) -> Option<&'static str> {
        let current = snapshot.ok()?;
        let mode = if !current.editors.is_subset(&self.editors) {
            Some("--unity-linked")
        } else if current.game.is_some() && current.game != self.game {
            Some("--linked")
        } else {
            None
        };
        *self = current;
        mode
    }
}

fn processes(targets: Targets) -> io::Result<Processes> {
    let mut result = Processes::default();
    let ours = session(unsafe { GetCurrentProcessId() }).ok_or_else(io::Error::last_os_error)?;
    let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    let snapshot = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut found = unsafe { Process32FirstW(snapshot.as_raw_handle(), &mut entry) };
    while found != 0 {
        let pid = entry.th32ProcessID;
        if targets.vrchat
            && exact_name(&entry.szExeFile, b"VRChat.exe")
            && session(pid) == Some(ours)
        {
            result.game = Some(pid);
        }
        if targets.unity && exact_name(&entry.szExeFile, b"Unity.exe") && session(pid) == Some(ours)
        {
            result.editors.insert(pid);
        }
        found = unsafe { Process32NextW(snapshot.as_raw_handle(), &mut entry) };
    }
    if unsafe { GetLastError() } == ERROR_NO_MORE_FILES {
        Ok(result)
    } else {
        Err(io::Error::last_os_error())
    }
}

// Only consider the game process in this session and a single loopback listener.
pub fn vrchat_query_port() -> Option<u16> {
    let pid = processes(Targets {
        vrchat: true,
        unity: false,
    })
    .ok()?
    .game?;
    let table = |buf, size| unsafe {
        GetExtendedTcpTable(
            buf,
            size,
            0,
            AF_INET.into(),
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        )
    };
    let mut size = 0u32;
    if table(ptr::null_mut(), &mut size) != ERROR_INSUFFICIENT_BUFFER
        || !(4..=2 * 1024 * 1024).contains(&size)
    {
        return None;
    }
    let mut buf = vec![0u32; (size as usize).div_ceil(size_of::<u32>())];
    if table(buf.as_mut_ptr().cast(), &mut size) != 0 {
        return None;
    }
    let offset = std::mem::offset_of!(MIB_TCPTABLE_OWNER_PID, table);
    let bytes = std::mem::size_of_val(buf.as_slice()).checked_sub(offset)?;
    let count = buf[0] as usize;
    if count > bytes / size_of::<MIB_TCPROW_OWNER_PID>() {
        return None;
    }
    // SAFETY: the IPv4 rows are repr(C) DWORD fields, DWORD-aligned in
    // this initialized buffer. The entry count is bounded by its capacity.
    let rows = unsafe { std::slice::from_raw_parts(buf.as_ptr().byte_add(offset).cast(), count) };
    loopback_listener(rows, pid)
}

fn loopback_listener(rows: &[MIB_TCPROW_OWNER_PID], pid: u32) -> Option<u16> {
    let mut ports = rows
        .iter()
        .filter(|r| r.dwOwningPid == pid && r.dwLocalAddr.to_ne_bytes() == [127, 0, 0, 1])
        .map(|r| u16::from_be(r.dwLocalPort as u16))
        .filter(|&port| port >= 1024);
    let port = ports.next()?;
    ports.next().is_none().then_some(port)
}

// Leave the app running if Unity opened while the VRChat-linked instance was active.
pub fn game_closed(watch_unity: bool) -> bool {
    processes(Targets {
        vrchat: true,
        unity: watch_unity,
    })
    .is_ok_and(|p| p.game.is_none() && p.editors.is_empty())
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
    fn fallback_requires_one_loopback_listener_owned_by_the_game() {
        let row = |pid, ip, port: u16| MIB_TCPROW_OWNER_PID {
            dwOwningPid: pid,
            dwLocalAddr: u32::from_ne_bytes(ip),
            dwLocalPort: u32::from(port.to_be()),
            ..Default::default()
        };
        let local = [127, 0, 0, 1];
        let mut rows = vec![
            row(20, local, 50100),
            row(10, [0; 4], 50101),
            row(10, [192, 0, 2, 1], 50102),
            row(10, local, 80),
        ];
        assert_eq!(loopback_listener(&rows, 10), None);
        rows.push(row(10, local, 54895));
        assert_eq!(loopback_listener(&rows, 10), Some(54895));
        rows.push(row(10, local, 54896));
        assert_eq!(loopback_listener(&rows, 10), None);
    }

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
    fn launch_once_for_each_new_process_even_on_transient_errors() {
        let mut last = Processes::default();
        let sample = |game, editors: &[u32]| {
            Ok(Processes {
                game,
                editors: editors.iter().copied().collect(),
            })
        };
        assert_eq!(last.launch(sample(None, &[])), None);
        assert_eq!(last.launch(sample(Some(10), &[])), Some("--linked"));
        assert_eq!(last.launch(Err(io::Error::other("snapshot"))), None);
        assert_eq!(last.launch(sample(Some(10), &[])), None);
        assert_eq!(last.launch(sample(Some(11), &[1])), Some("--unity-linked"));
        assert_eq!(last.launch(sample(None, &[1, 2])), Some("--unity-linked"));
        assert_eq!(last.launch(sample(None, &[2, 1])), None);
        assert_eq!(last.launch(sample(None, &[2])), None);
        assert_eq!(last.launch(sample(Some(11), &[2])), Some("--linked"));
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

    #[test]
    fn exact_process_basename_only() {
        for (name, expected) in [
            ("VrChat.ExE", true),
            ("VRChat.exe.bak", false),
            ("VRChat", false),
            ("VRChatHelper.exe", false),
            ("vrchat.exe", true),
        ] {
            let wide = name.encode_utf16().chain([0]).collect::<Vec<_>>();
            assert_eq!(exact_name(&wide, b"VRChat.exe"), expected);
        }
        for (name, expected) in [
            ("UNITY.EXE", true),
            ("Unity Hub.exe", false),
            ("UnityCrashHandler64.exe", false),
            ("unity.exe.bak", false),
        ] {
            let wide = name.encode_utf16().chain([0]).collect::<Vec<_>>();
            assert_eq!(exact_name(&wide, b"Unity.exe"), expected);
        }
    }
}
