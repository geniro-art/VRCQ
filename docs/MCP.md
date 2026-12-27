MCP is a common way for AI clients to use other software. Turn it on in VRCQ, and you can ask a client to "look right" or "film this move".

It is off at first. If you do not use it, there is nothing to set up.

```callouth Connect only clients you trust
A connected client can move your avatar and send chat messages that others see. `mcp.token` works like a password. Never share it.
```

## Connect

1. Turn on OSC in VRChat. See [Connect to VRChat](connect.md).
2. Turn on **MCP** in **Settings → Advanced**.
3. Register the following in your MCP client.

| Field | Enter |
| --- | --- |
| Transport | stdio |
| Command | The full path to `VRCQ.exe` |
| Arguments | `--mcp-stdio` |

Clients that use a configuration file usually take this form. Replace `<user>` with your own name.

```json
{
  "mcpServers": {
    "vrcq": {
      "command": "C:\\Users\\<user>\\AppData\\Local\\Programs\\VRCQ\\VRCQ.exe",
      "args": ["--mcp-stdio"]
    }
  }
}
```

VRCQ itself must also be running. `--mcp-stdio` is only a relay between the client and the app.

- For a client inside WSL, still use the Windows `VRCQ.exe`. You do not need to open a port.
- If you move VRCQ, update the path.
- For the MSIX edition, use the full form of `%LOCALAPPDATA%\Microsoft\WindowsApps\VRCQ.exe`.
- `VRCQ.exe --enable-mcp` opens VRCQ with MCP turned on.

You can also connect directly over HTTP. See [State stream and HTTP](mcp-stream.md). Register either stdio or HTTP, not both.

## Try it

Ask your client:

> Use vrc_state to check VRChat and tell me whether it is connected. Do not move anything yet.

If `connected` is `true`, you are ready. Now move a little:

> Look right for 0.3 seconds.

## Common actions

| To do this | Tool | Example arguments |
| --- | --- | --- |
| Read the state | `vrc_state` | `{}` or `{"prefix":"Sample/"}` |
| Look right | `vrc_look_right` | `{"duration_ms":300}` |
| Turn left slowly | `vrc_look_horizontal` | `{"value":-0.35,"duration_ms":250}` |
| Look down a little | `vrc_look_vertical` | `{"value":-0.25,"duration_ms":150}` |
| Walk forward | `vrc_vertical` | `{"value":1,"duration_ms":400}` |
| Step right | `vrc_horizontal` | `{"value":0.5,"duration_ms":200}` |
| Jump | `vrc_jump` | `{}` |
| Grab with the right hand | `vrc_grab_right` | `{"duration_ms":750}` |
| Set the eye height | `vrc_eye_height` | `{"metres":1.6}` |
| Look to the right with the eyes | `vrc_eye_center_pitch_yaw` | `{"pitch":0,"yaw":15}` |
| Rotate the head tracker | `vrc_tracker_head_rotation` | `{"x":0,"y":15,"z":0}` |
| Open a chat draft | `vrc_chat_draft` | `{"text":"Hello"}` |
| Release every held input | `vrc_stop` | `{}` |

[MCP tools](mcp-tools.md) lists them all. For filming, see [Shot plan JSON](Studio.md).

## Stop

- `vrc_stop` releases inputs held by MCP and stops the shot plan. It does not undo switches or sent messages.
- Turning off the chain at the bottom left of VRCQ stops everything it sends.
- Turning off **MCP** disconnects clients.

A held input is released by itself after its time is up, so nothing stays stuck if a client stops responding.

## Try it without VRChat

The [simulator](development.md) for developers also has MCP. Test tool calls and shot plans without starting VRChat.
