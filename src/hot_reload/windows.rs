//! Only VRCQ's own approved session, for this Windows user on this PC.
use super::{api::valid_cookie, session};
use std::{ffi::OsString, os::windows::ffi::OsStringExt, path::Path, ptr, slice};
use windows_sys::{
    Win32::{
        Foundation::{ERROR_NOT_FOUND, GetLastError, LocalFree, MAX_PATH},
        Security::{
            Credentials::{CRED_TYPE_GENERIC, CredDeleteW, CredFree, CredReadW},
            Cryptography::{
                CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
            },
        },
        UI::{
            Shell::{CSIDL_LOCAL_APPDATA, SHGetFolderPathW, ShellExecuteW},
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    },
    core::{PCWSTR, w},
};
use zeroize::Zeroize;

enum Operation {
    Protect,
    Unprotect,
}

fn dpapi(data: &[u8], op: Operation) -> Option<Vec<u8>> {
    let blob = |bytes: &[u8]| CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let input = blob(data);
    // Scope this format to VRCQ. Windows supplies the key for the current user.
    let context = blob(b"VRCQ/VRChatCloud/v1");
    let mut output = CRYPT_INTEGER_BLOB::default();
    // SAFETY: both input slices outlive the call. On success DPAPI returns an
    // independent LocalAlloc buffer which we copy, wipe and free exactly once.
    unsafe {
        let ok = match op {
            Operation::Protect => CryptProtectData(
                &input,
                ptr::null(),
                &context,
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            ),
            Operation::Unprotect => CryptUnprotectData(
                &input,
                ptr::null_mut(),
                &context,
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            ),
        };
        if ok == 0 || output.pbData.is_null() {
            return None;
        }
        let bytes = slice::from_raw_parts_mut(output.pbData, output.cbData as usize);
        let result = bytes.to_vec();
        bytes.zeroize();
        LocalFree(output.pbData.cast());
        Some(result)
    }
}

pub(super) fn save(root: &Path, auth: &str) -> bool {
    valid_cookie(auth)
        && dpapi(auth.as_bytes(), Operation::Protect)
            .is_some_and(|protected| session::write(root, &protected).is_ok())
}

pub(super) fn load(root: &Path) -> Option<String> {
    restore(root, || read_legacy(root), forget_legacy)
}

fn restore(
    root: &Path,
    legacy: impl FnOnce() -> Option<String>,
    remove_legacy: impl FnOnce() -> bool,
) -> Option<String> {
    if let Some(protected) = session::read(root).ok()? {
        let auth = String::from_utf8(dpapi(&protected, Operation::Unprotect)?).ok()?;
        return valid_cookie(&auth).then_some(auth);
    }
    // Only migrate on first use. Keep the old entry if the SQLite commit fails.
    let auth = legacy()?;
    if save(root, &auth) {
        remove_legacy();
    }
    Some(auth)
}

pub(super) fn forget(root: &Path) -> bool {
    // Remove any leftover migration source first so it cannot be restored later.
    (!legacy_profile(root) || forget_legacy()) && session::clear(root).is_ok()
}

const TARGET: PCWSTR = w!("VRCQ/VRChatCloud");

// The old Windows credential is user-wide. Isolated profiles (including the
// desktop smoke test) must never import or delete the main profile's session.
fn legacy_profile(root: &Path) -> bool {
    let mut path = [0u16; MAX_PATH as usize];
    // SAFETY: SHGetFolderPathW requires a writable MAX_PATH buffer.
    let result = unsafe {
        SHGetFolderPathW(
            ptr::null_mut(),
            CSIDL_LOCAL_APPDATA as i32,
            ptr::null_mut(),
            0,
            path.as_mut_ptr(),
        )
    };
    result == 0
        && path
            .iter()
            .position(|&c| c == 0)
            .is_some_and(|len| root == Path::new(&OsString::from_wide(&path[..len])).join("VRCQ"))
}

fn read_legacy(root: &Path) -> Option<String> {
    if !legacy_profile(root) {
        return None;
    }
    let mut stored = ptr::null_mut();
    // SAFETY: the credential and blob belong to the returned allocation until CredFree.
    unsafe {
        if CredReadW(TARGET, CRED_TYPE_GENERIC, 0, &mut stored) == 0 {
            return None;
        }
        let cred = &*stored;
        let len = cred.CredentialBlobSize as usize;
        let value = if !cred.CredentialBlob.is_null() && (1..=2048).contains(&len) {
            std::str::from_utf8(std::slice::from_raw_parts(cred.CredentialBlob, len))
                .ok()
                .filter(|s| valid_cookie(s))
                .map(str::to_owned)
        } else {
            None
        };
        CredFree(stored.cast());
        value
    }
}

fn forget_legacy() -> bool {
    // SAFETY: the target is a static nul-terminated string.
    unsafe { CredDeleteW(TARGET, CRED_TYPE_GENERIC, 0) != 0 || GetLastError() == ERROR_NOT_FOUND }
}

pub(super) fn open(url: &str) -> bool {
    let url: Vec<u16> = url.encode_utf16().chain([0]).collect();
    // SAFETY: the URL is validated by the device response parser, never a UI argument.
    unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            w!("open"),
            url.as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        ) as isize
            > 32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const AUTH: &str = "test_browser_approved_session";

    #[test]
    fn migration_commits_protected_data_before_removing_the_old_session() {
        let dir = std::env::temp_dir().join(format!("vrcq-migrate-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let mut removed = false;
        let migrated = restore(
            &dir,
            || Some(AUTH.into()),
            || {
                assert!(session::read(&dir).unwrap().is_some());
                removed = true;
                true
            },
        );
        assert!(removed);
        assert_eq!(migrated.as_deref(), Some(AUTH));
        let bytes = fs::read(dir.join("cloud.sqlite3")).unwrap();
        assert!(bytes.starts_with(b"SQLite format 3\0"));
        assert!(!bytes.windows(AUTH.len()).any(|w| w == AUTH.as_bytes()));
        let reload = || restore(&dir, || panic!("unexpected legacy read"), || panic!());
        assert_eq!(reload().as_deref(), Some(AUTH));
        assert!(!save(&dir, "invalid;cookie"));
        assert_eq!(reload().as_deref(), Some(AUTH));
        session::write(&dir, b"invalid DPAPI blob").unwrap();
        assert!(reload().is_none());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn migration_retries_after_a_locked_database() {
        let dir = std::env::temp_dir().join(format!("vrcq-retry-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let db = rusqlite::Connection::open(dir.join("cloud.sqlite3")).unwrap();
        db.execute_batch("BEGIN IMMEDIATE").unwrap();
        let legacy = || Some(AUTH.into());
        assert_eq!(restore(&dir, legacy, || panic!()).as_deref(), Some(AUTH));
        drop(db);
        assert_eq!(session::read(&dir).unwrap(), None);
        assert_eq!(restore(&dir, legacy, || true).as_deref(), Some(AUTH));
        assert!(session::read(&dir).unwrap().is_some());
        fs::remove_dir_all(dir).unwrap();
    }
}
