use super::{Client, Request, VERSIONS};
use serde_json::{Value, json};
use std::{
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    net::TcpStream,
    path::Path,
    sync::mpsc::{RecvTimeoutError, sync_channel},
    time::{Duration, Instant},
};

pub(super) const MAX_BODY: usize = 65536;

// Keep credentials out of settings, WebView IPC, MCP responses and command lines.
pub(super) fn authorization(root: &Path, create: bool) -> io::Result<String> {
    let path = root.join("mcp.token");
    if create && !path.try_exists()? {
        fs::create_dir_all(root)?;
        let mut bytes = [0u8; 32];
        getrandom::fill(&mut bytes).map_err(|e| io::Error::other(e.to_string()))?;
        let token: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        let mut opts = OpenOptions::new();
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
        opts.write(true)
            .create_new(true)
            .open(&path)?
            .write_all(token.as_bytes())?;
    }
    let key = fs::read_to_string(path)?;
    if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(io::Error::other("Invalid mcp.token"));
    }
    Ok(format!("Bearer {key}"))
}

fn reply(mut socket: TcpStream, status: &str, data: Option<Value>) -> io::Result<()> {
    let data = data.map(|v| v.to_string()).unwrap_or_default();
    write!(
        socket,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{data}",
        data.len()
    )
}

fn stream(mut socket: TcpStream, client: &Client, state: bool) -> io::Result<()> {
    let (send, rx) = sync_channel(1);
    let alive = std::sync::Arc::new(());
    let sub = Request::Subscribe {
        state,
        send,
        alive: std::sync::Arc::downgrade(&alive),
    };
    if client.tx.try_send(sub).is_err() {
        return reply(socket, "503 Busy", None);
    }
    socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n: connected\n\n")?;
    loop {
        match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(msg) => {
                let event = if state { "state" } else { "message" };
                socket.write_all(format!("event: {event}\ndata: {msg}\n\n").as_bytes())?;
            }
            Err(RecvTimeoutError::Timeout) => socket.write_all(b": keepalive\n\n")?,
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

// One bounded HTTP request per TCP connection. Only the body is forwarded
// to the OSC thread, and only after validating the loopback authority.
pub(super) fn serve(mut socket: TcpStream, client: &Client) -> io::Result<()> {
    // Windows can inherit nonblocking mode from the listener. This dedicated
    // worker must wait for the rest of a split request, up to the timeout.
    socket.set_nonblocking(false)?;
    let timeout = Some(Duration::from_secs(3));
    socket.set_read_timeout(timeout)?;
    socket.set_write_timeout(timeout)?;
    socket.set_nodelay(true)?;
    let mut buf = [0; 16384];
    let mut n = 0;
    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut request = httparse::Request::new(&mut headers);
    let start = Instant::now();
    loop {
        if n == buf.len() || start.elapsed() > Duration::from_secs(3) {
            return reply(socket, "431 Request Header Fields Too Large", None);
        }
        let count = socket.read(&mut buf[n..])?;
        if count == 0 {
            return Ok(());
        }
        n += count;
        if buf[..n].windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }
    let Ok(httparse::Status::Complete(head)) = request.parse(&buf[..n]) else {
        return reply(socket, "400 Bad Request", None);
    };
    let header = |key: &str| {
        let mut matches = request
            .headers
            .iter()
            .filter(|h| h.name.eq_ignore_ascii_case(key));
        let h = matches.next()?;
        if matches.next().is_some() {
            return Some("");
        }
        Some(std::str::from_utf8(h.value).unwrap_or(""))
    };
    let host = format!("127.0.0.1:{}", client.port);
    let local = format!("localhost:{}", client.port);
    if !matches!(header("Host"), Some(h) if h == host || h == local)
        || header("Origin")
            .is_some_and(|v| v != format!("http://{host}") && v != format!("http://{local}"))
    {
        return reply(socket, "403 Forbidden", None);
    }
    if header("Authorization") != Some(client.auth.as_str()) {
        return reply(socket, "401 Unauthorized", None);
    }
    if header("MCP-Protocol-Version").is_some_and(|v| !VERSIONS.contains(&v)) {
        return reply(socket, "400 Bad Request", None);
    }
    match (request.method, request.path) {
        (Some("GET"), Some("/events")) => return stream(socket, client, true),
        (Some("GET"), Some("/mcp")) => return stream(socket, client, false),
        (Some("POST"), Some("/mcp")) => {}
        (_, Some("/events" | "/mcp")) => return reply(socket, "405 Method Not Allowed", None),
        _ => return reply(socket, "404 Not Found", None),
    }
    if !header("Content-Type").is_some_and(|s| {
        s.split(';')
            .next()
            .unwrap()
            .trim()
            .eq_ignore_ascii_case("application/json")
    }) {
        return reply(socket, "415 Unsupported Media Type", None);
    }
    let Some(length) = header("Content-Length").and_then(|v| v.parse::<usize>().ok()) else {
        return reply(socket, "411 Length Required", None);
    };
    if length > MAX_BODY {
        return reply(socket, "413 Content Too Large", None);
    }
    if header("Transfer-Encoding").is_some() || n - head > length {
        return reply(socket, "400 Bad Request", None);
    }
    let mut body = vec![0; length];
    body[..n - head].copy_from_slice(&buf[head..n]);
    socket.read_exact(&mut body[n - head..])?;
    let Ok(msg) = serde_json::from_slice::<Value>(&body) else {
        return reply(
            socket,
            "400 Bad Request",
            Some(json!({"jsonrpc":"2.0","id":null,
            "error":{"code":-32700,"message":"Parse error"}})),
        );
    };
    let (send, rx) = sync_channel(1);
    if client
        .tx
        .try_send(Request::Rpc(msg, Instant::now(), send))
        .is_err()
    {
        return reply(socket, "503 Busy", None);
    }
    match rx.recv_timeout(Duration::from_secs(3)) {
        Ok(Some(msg)) => reply(socket, "200 OK", Some(msg)),
        Ok(None) => reply(socket, "202 Accepted", None),
        Err(_) => reply(socket, "503 Unavailable", None),
    }
}
