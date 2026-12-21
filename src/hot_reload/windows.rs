//! Only VRCQ's own approved session, for this Windows user on this PC.
use super::api::valid_cookie;
use std::ptr;
use windows_sys::{
    Win32::{
        Foundation::{ERROR_NOT_FOUND, GetLastError},
        Security::Credentials::{
            CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
            CredReadW, CredWriteW,
        },
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
    },
    core::{PCWSTR, w},
};

const TARGET: PCWSTR = w!("VRCQ/VRChatCloud");

pub(super) fn load() -> Option<String> {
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

pub(super) fn save(auth: &str) -> bool {
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: TARGET.cast_mut(),
        CredentialBlobSize: auth.len() as u32,
        CredentialBlob: auth.as_ptr().cast_mut(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: CredWriteW copies these input fields before returning.
    valid_cookie(auth) && unsafe { CredWriteW(&cred, 0) != 0 }
}

pub(super) fn forget() -> bool {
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
