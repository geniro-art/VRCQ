//! For stdio clients (including those in a NAT-mode WSL distribution), run
//! this relay on the Windows side. Never expose a port on the LAN.
use super::http;
use crate::model::{Config, Res};
use serde_json::Value;
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    path::Path,
    thread,
    time::Duration,
};

fn emit(line: &str) -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "{line}")?;
    out.flush()
}

fn notifications(url: String, auth: String) {
    let client: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_connect(Some(Duration::from_secs(2)))
        .build()
        .into();
    let Ok(mut res) = client
        .get(url)
        .header("Authorization", auth)
        .header("Accept", "text/event-stream")
        .call()
    else {
        return;
    };
    for line in BufReader::new(res.body_mut().as_reader())
        .lines()
        .map_while(Result::ok)
    {
        if let Some(json) = line.strip_prefix("data: ")
            && emit(json).is_err()
        {
            break;
        }
    }
}

pub fn proxy(root: &Path) -> Res<()> {
    let port = Config::load(root)?.mcp_port;
    let auth = http::authorization(root, false)
        .map_err(|e| format!("Enable the VRCQ MCP server first: {e}"))?;
    let url = format!("http://127.0.0.1:{port}/mcp");
    let client: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(6)))
        .build()
        .into();
    let mut subscribed = false;
    let mut input = io::stdin().lock();
    loop {
        let mut line = String::new();
        let n = input
            .by_ref()
            .take(http::MAX_BODY as u64 + 1)
            .read_line(&mut line)
            .map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(());
        }
        if n > http::MAX_BODY {
            return Err("MCP request too large".into());
        }
        let msg: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        let mut res = client
            .post(&url)
            .header("Authorization", &auth)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json, text/event-stream")
            .send(line.as_str())
            .map_err(|e| format!("VRCQ MCP unavailable: {e}"))?;
        if res.status() != 202 {
            let reply = res
                .body_mut()
                .with_config()
                .limit(8 * 1024 * 1024)
                .read_to_string()
                .map_err(|e| e.to_string())?;
            emit(&reply).map_err(|e| e.to_string())?;
        }
        if !subscribed && msg["method"] == "notifications/initialized" {
            subscribed = true;
            let (url, auth) = (url.clone(), auth.clone());
            thread::spawn(move || notifications(url, auth));
        }
    }
}
