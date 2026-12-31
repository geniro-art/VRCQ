VRCQ is a single Windows app written in Rust, with a WebView2 window. Every action goes through one engine before it reaches VRChat.

```graphth The parts of VRCQ and what they talk to
[ui]: Window @VRCQ
[keys]: Keys and mouse @VRCQ
[mcp]: MCP server @VRCQ
[engine]: Engine @VRCQ
[cloud]: Account link @VRCQ
[client]: MCP client
[game]: VRChat
[web]: VRChat servers

[ui] -> [engine]
[keys] -> [engine]
[client] -> [mcp]: stdio / HTTP
[mcp] -> [engine]
[engine] -> [game]: OSC (both ways)
[cloud] -> [web]: HTTPS / WebSocket
[ui] -> [cloud]
```

## One place for every action

The window, a key and MCP may all press the same control. The engine remembers who is holding what and sends the release when everyone has let go. The window and keys have priority over MCP.

VRCQ releases held inputs by itself when:

- the window has not responded for 1.5 seconds
- the time given over MCP is up
- VRChat loses focus while a key is down
- the avatar changes, or VRCQ pauses, disconnects or closes

## Parts

| Part | Location | Role |
| --- | --- | --- |
| Window | `ui/` | TypeScript and CSS, bundled into the program as one HTML page |
| Engine | `src/engine/` | OSC, choosing controls, held inputs, shot plans |
| Pose and animation | `src/pose/` | Joint calculations, playback and [motion file](motion.md) conversion |
| Settings and formats | `src/model.rs`, `src/model/` | The settings file and `.vrcq.json` validation |
| Detection | `src/query.rs` | Reads parameters and types through OSCQuery |
| MCP | `src/mcp/` | The HTTP server and stdio relay |
| Account link | `src/cloud/`, `src/hot_reload/` | Lists, notifications, new avatar builds |
| Windows | `src/desktop/`, `src/startup/` | Window, key reading, automatic startup |
| Installer | `src/installer/` | Version choice, download, verification |

The window talks to the engine inside WebView2, not through a server on `127.0.0.1`. It cannot load outside pages or images. Pictures of friends and worlds are fetched by the app and handed over.

## Reading keys

VRCQ does not install a system-wide keyboard hook. While VRChat is in front, it checks the assigned keys every 8 milliseconds.

## When the avatar changes

1. VRChat sends `/avatar/change`.
2. VRCQ drops old values and releases held inputs.
3. It rereads parameters and types through OSCQuery.
4. It picks matching controls from embedded profiles, manual registration and `Manifests`.
5. Keys start working for each control once its type is confirmed.

## Account link

Invites and answers are sent only when you press a button. Lists load only while their page is open and are reused for a while. Avatar changes go over OSC, not through VRChat's servers.
