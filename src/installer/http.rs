//! Synchronous requests on the installer's worker threads, using Windows' HTTPS stack.
use super::catalog::{self, Package};
use std::{
    ffi::c_void,
    io::{self, Read},
    ptr::{null, null_mut},
};
use vrcq::release::{Result, setup_url};
use windows_sys::{Win32::Networking::WinHttp::*, core::w};

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self> {
        if raw.is_null() {
            return Err("network");
        }
        Ok(Self(raw))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: each successful WinHTTP call transfers one handle to this owner.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

// Fields drop in declaration order, so each parent outlives its children.
struct Body {
    request: Handle,
    _connection: Handle,
    _session: Handle,
}

impl Read for Body {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let len = buf.len().min(u32::MAX as usize) as u32;
        let mut count = 0;
        // SAFETY: the initialized request is synchronous and both buffers live through the call.
        if unsafe { WinHttpReadData(self.request.0, buf.as_mut_ptr().cast(), len, &mut count) } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(count as usize)
    }
}

fn get(url: &str, timeout_ms: i32) -> Result<Body> {
    let (host, path) = url
        .strip_prefix("https://")
        .and_then(|url| url.split_once('/'))
        .ok_or("invalid")?;
    let host = match host {
        "api.github.com" => w!("api.github.com"),
        "github.com" => w!("github.com"),
        _ => return Err("invalid"),
    };
    let path: Vec<u16> = format!("/{path}").encode_utf16().chain([0]).collect();
    // SAFETY: NUL-terminated inputs and owned handles stay alive for these synchronous calls.
    // WinHTTP follows GitHub's asset redirects and rejects HTTPS-to-HTTP by default.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            w!("VRCQ-Installer"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        if WinHttpSetTimeouts(session.0, timeout_ms, timeout_ms, timeout_ms, timeout_ms) == 0 {
            return Err("network");
        }
        let connection = Handle::new(WinHttpConnect(
            session.0,
            host,
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let mut status = 0u32;
        let mut len = size_of::<u32>() as u32;
        if WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(request.0, null_mut()) == 0
            || WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&raw mut status).cast(),
                &mut len,
                null_mut(),
            ) == 0
            || status != 200
        {
            return Err("network");
        }
        Ok(Body {
            request,
            _connection: connection,
            _session: session,
        })
    }
}

pub fn versions() -> Result<Vec<Package>> {
    catalog::list(|url| {
        const LIMIT: usize = 8 * 1024 * 1024;
        let mut data = Vec::new();
        get(url, 8000)?
            .take(LIMIT as u64 + 1)
            .read_to_end(&mut data)
            .map_err(|_| "network")?;
        if data.len() > LIMIT {
            return Err("invalid");
        }
        Ok(data)
    })
}

pub fn download(package: &Package, progress: impl FnMut(usize)) -> Result<Vec<u8>> {
    package.read(get(&setup_url(&package.version), 30000)?, progress)
}

#[test]
#[ignore = "downloads the current public setup without executing it"]
fn published_installer() {
    let packages = versions().unwrap();
    let package = packages.first().unwrap();
    let mut count = 0;
    let bytes = download(package, |n| count = n).unwrap();
    assert_eq!(count, package.size);
    assert!(bytes.starts_with(b"MZ"));
    package.check(&bytes).unwrap();
}
