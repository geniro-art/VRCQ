//! Where to install. The page can only open the picker, never supply a path.
use vrcq::release::{Result, version};

/// Setup 0.0.3 always installs to the default folder and ignores a choice.
pub fn movable(tag: &str) -> bool {
    version(tag).is_ok_and(|v| v > [0, 0, 3])
}

/// Give VRCQ its own folder on a local or mapped drive.
pub fn destination(picked: &str) -> Result<String> {
    let path = picked.trim_end_matches('\\');
    let [letter, b':', rest @ ..] = path.as_bytes() else {
        return Err("folder");
    };
    if !letter.is_ascii_alphabetic() || !(rest.is_empty() || rest[0] == b'\\') {
        return Err("folder");
    }
    let own = path
        .rsplit('\\')
        .next()
        .is_some_and(|name| name.eq_ignore_ascii_case("VRCQ"));
    let path = if own {
        path.to_owned()
    } else {
        format!(r"{path}\VRCQ")
    };
    // Leave room for the bundled files and the startup command.
    if path.contains('"') || path.encode_utf16().count() > 180 {
        return Err("folder");
    }
    Ok(path)
}

#[cfg(windows)]
pub use dialog::{pick, prepare};

#[cfg(windows)]
mod dialog {
    use super::*;
    use ::windows::{
        Win32::{
            Foundation::HWND,
            System::Com::{
                CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
                CoTaskMemFree, CoUninitialize,
            },
            UI::Shell::{
                FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, IShellItem,
                SHCreateItemFromParsingName, SIGDN_FILESYSPATH,
            },
        },
        core::HSTRING,
    };
    use std::{fs, path::Path};

    /// Run on its own thread. The dialog pumps messages and disables `owner`.
    pub fn pick(owner: isize, start: &Path) -> Option<String> {
        // SAFETY: COM is initialized for this thread and every interface is
        // released before it is uninitialized. The returned string is freed once.
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().ok()?;
            let result = (|| {
                let dialog: IFileOpenDialog =
                    CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
                dialog.SetOptions(dialog.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
                if let Some(dir) = start.ancestors().find(|p| p.is_dir()) {
                    let item: IShellItem =
                        SHCreateItemFromParsingName(&HSTRING::from(dir.as_os_str()), None)?;
                    dialog.SetFolder(&item)?;
                }
                dialog.Show(Some(HWND(owner as _)))?;
                let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
                let path = name.to_string();
                CoTaskMemFree(Some(name.0 as _));
                Ok::<_, ::windows::core::Error>(path.ok())
            })();
            CoUninitialize();
            result.ok().flatten()
        }
    }

    /// Setup runs without elevation. Report a protected folder before VRCQ closes.
    pub fn prepare(dir: &Path) -> Result<()> {
        let probe = dir.join(format!(".vrcq-{}.tmp", std::process::id()));
        fs::create_dir_all(dir)
            .and_then(|_| fs::File::create_new(&probe))
            .map_err(|_| "folder")?;
        fs::remove_file(probe).map_err(|_| "folder")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_gets_its_own_folder_on_a_drive() {
        for (picked, expected) in [
            (r"D:\", r"D:\VRCQ"),
            (r"D:\My Apps", r"D:\My Apps\VRCQ"),
            (r"D:\ツール\vrcq\", r"D:\ツール\vrcq"),
        ] {
            assert_eq!(destination(picked).unwrap(), expected);
        }
        let long = format!(r"D:\{}", "a".repeat(200));
        for bad in ["", "VRCQ", "D:VRCQ", r"\\server\share", r"\\?\D:\x", &long] {
            assert_eq!(destination(bad).unwrap_err(), "folder", "{bad}");
        }
    }

    #[test]
    fn the_first_setup_ignores_a_chosen_folder() {
        assert!(!movable("0.0.3") && !movable("invalid"));
        assert!(movable("0.0.4") && movable("0.1.0"));
    }
}
