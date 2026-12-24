//! VRChat and Unity processes in this Windows session.
use super::Targets;
use std::{
    collections::BTreeSet,
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
};
use windows_sys::Win32::{
    Foundation::{ERROR_NO_MORE_FILES, GetLastError, INVALID_HANDLE_VALUE},
    System::{
        Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        },
        RemoteDesktop::ProcessIdToSessionId,
        Threading::GetCurrentProcessId,
    },
};

#[derive(Default)]
pub(super) struct Processes {
    pub games: BTreeSet<u32>,
    pub editors: BTreeSet<u32>,
}
impl Processes {
    pub fn launch(&mut self, snapshot: io::Result<Self>) -> Option<&'static str> {
        let current = snapshot.ok()?;
        let mode = if !current.editors.is_subset(&self.editors) {
            Some("--unity-linked")
        } else if !current.games.is_subset(&self.games) {
            Some("--linked")
        } else {
            None
        };
        *self = current;
        mode
    }
}

pub(super) fn processes(targets: Targets) -> io::Result<Processes> {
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
        for (wanted, exe, found) in [
            (targets.vrchat, &b"VRChat.exe"[..], &mut result.games),
            (targets.unity, b"Unity.exe", &mut result.editors),
        ] {
            if wanted && exact_name(&entry.szExeFile, exe) && session(pid) == Some(ours) {
                found.insert(pid);
            }
        }
        found = unsafe { Process32NextW(snapshot.as_raw_handle(), &mut entry) };
    }
    if unsafe { GetLastError() } == ERROR_NO_MORE_FILES {
        Ok(result)
    } else {
        Err(io::Error::last_os_error())
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use vrcq::win32::wide;

    #[test]
    fn launch_once_for_each_new_process_even_on_transient_errors() {
        let mut last = Processes::default();
        let sample = |game: Option<u32>, editors: &[u32]| {
            Ok(Processes {
                games: game.into_iter().collect(),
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
    fn exact_process_basename_only() {
        for (name, expected) in [
            ("VrChat.ExE", true),
            ("VRChat.exe.bak", false),
            ("VRChat", false),
            ("VRChatHelper.exe", false),
            ("vrchat.exe", true),
        ] {
            let wide = wide(name);
            assert_eq!(exact_name(&wide, b"VRChat.exe"), expected);
        }
        for (name, expected) in [
            ("UNITY.EXE", true),
            ("Unity Hub.exe", false),
            ("UnityCrashHandler64.exe", false),
            ("unity.exe.bak", false),
        ] {
            let wide = wide(name);
            assert_eq!(exact_name(&wide, b"Unity.exe"), expected);
        }
    }
}
