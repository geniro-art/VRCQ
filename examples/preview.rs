//! Browser tests and interactive UI preview. No production settings, keys or startup API.
#[path = "preview/web.rs"]
mod web;

use std::io::{self, BufRead};
use vrcq::runtime::{Runtime, document};
fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next();
    if mode.as_deref() == Some("html") {
        print!("{}", document());
        return;
    }
    if mode.as_deref() == Some("installer") {
        print!("{}", web::installer().unwrap());
        return;
    }
    // A stopped development server can leave its profile behind when a PID is reused.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let temp = std::env::temp_dir().join(format!("vrcq-demo-{}-{stamp}", std::process::id()));
    std::fs::create_dir(&temp).unwrap();
    let root = temp.join("VRCQ");
    let presets = root.join("Manifests");
    std::fs::create_dir_all(&presets).unwrap();
    std::fs::write(
        presets.join("Basic.vrcq.json"),
        include_bytes!("Basic.vrcq.json"),
    )
    .unwrap();
    std::fs::write(
        presets.join("Sample.vrcq.json"),
        include_bytes!("Sample.vrcq.json"),
    )
    .unwrap();
    if mode.as_deref() == Some("serve") {
        let menus = root.join("Expressions");
        std::fs::create_dir_all(&menus).unwrap();
        std::fs::write(
            menus.join("avtr_00000000-0000-4000-8000-000000000001.json"),
            include_bytes!("preview/expressions.json"),
        )
        .unwrap();
    }
    let mut app = Runtime::new(root, true).unwrap();
    if mode.as_deref() == Some("serve") {
        let port = args
            .next()
            .map(|s| s.parse().expect("Invalid port"))
            .unwrap_or(5173);
        if let Some(mcp) = args.next() {
            let port: u16 = mcp.parse().expect("Invalid MCP port");
            let result =
                app.request(&serde_json::json!({"op":"settings","mcp":true,"mcpPort":port}));
            assert!(result.get("error").is_none(), "{result}");
            let state = app.request(&serde_json::json!({"op":"state"}));
            assert!(
                state["data"]["mcpRunning"] == true,
                "{}",
                state["data"]["mcpError"]
            );
            eprintln!(
                "MCP simulation on port {port}, LOCALAPPDATA={}",
                temp.display()
            );
        }
        web::serve(&mut app, port);
    } else {
        for req in io::stdin().lock().lines().map_while(Result::ok) {
            app.tick();
            let message = serde_json::from_str(&req).unwrap();
            println!("{}", app.request(&message));
        }
    }
    drop(app);
    std::fs::remove_dir_all(temp).unwrap();
}
