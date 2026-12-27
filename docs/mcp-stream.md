Read VRCQ's state once when you need it, or keep receiving it as it changes.

| Way | Suits |
| --- | --- |
| The `vrc_state` tool | An AI client checking when needed |
| The resource `vrcq://avatar/state` | MCP clients |
| `GET /events` | Your own software, following changes |

## Connection and authentication

VRCQ listens only on IPv4 `127.0.0.1`. The default addresses are:

```text
http://127.0.0.1:9231/mcp
http://127.0.0.1:9231/events
```

Change the port with **Edit** under **Settings → Advanced → MCP**, from 1024 to 65535.

Every request needs an authentication header. The value is the 64 hexadecimal characters in `%LOCALAPPDATA%\VRCQ\mcp.token`.

```text
Authorization: Bearer <contents of mcp.token>
```

## The state

| Field | Contents |
| --- | --- |
| `connected`, `osc`, `paused` | Connection, OSC setting, pause |
| `simulation` | `true` in the simulator |
| `avatar`, `generation` | Avatar ID, and a number that grows when the list of controls changes |
| `params` | Values reported by VRChat. Unconfirmed sent values are left out. `prefix` applies only here |
| `telemetry` | Camera settings and pose, head and wrist poses, eye height and more. An array of values for each OSC path |
| `cameraOpen`, `gimmicksPausedByCamera` | Whether the camera is open, and whether gimmicks are paused |
| `timeline` | Progress of the shot plan |
| `receive`, `remote` | OSC receive port and destination port |
| `rx`, `tx` | Messages received and sent |
| `mcpHeld` | Addresses held by MCP |
| `disabledProfiles` | Gimmick profiles that are turned off |
| `dollyImport` | Whether VRChat accepts a Dolly import |

VRChat's picture and sound are not included.

With automatic detection, VRCQ reads all values from OSCQuery on connecting, on an avatar change and about every 60 seconds, and updates them from OSC in between. While your avatar is still, the receive count may not grow.

## State stream

`GET /events` uses Server-Sent Events. A `state` event arrives when you connect and whenever the state changes.

- Each event holds the complete state.
- There are at most 20 events a second. Slow readers get updates merged.
- When nothing changes, an empty comment arrives every five seconds.

This Windows PowerShell example prints the connection and message counts. Press `Ctrl` + `C` to stop.

```powershell
$client = [Net.WebClient]::new()
$client.Proxy = $null
$client.Headers['Authorization'] = 'Bearer ' + [IO.File]::ReadAllText("$env:LOCALAPPDATA\VRCQ\mcp.token")
try {
    $reader = [IO.StreamReader]::new($client.OpenRead('http://127.0.0.1:9231/events'))
    while ($null -ne ($line = $reader.ReadLine())) {
        if ($line.StartsWith('data: ')) {
            $line.Substring(6) | ConvertFrom-Json | Select-Object connected, simulation, rx, tx
        }
    }
} finally {
    if ($reader) { $reader.Dispose() }
    $client.Dispose()
}
```

## MCP over HTTP

VRCQ supports [Streamable HTTP](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports).

| Endpoint | Contents |
| --- | --- |
| `POST /mcp` | JSON-RPC 2.0 requests |
| `GET /mcp` | Tool list change notifications (SSE) |
| `GET /events` | State stream (SSE) |

- `Content-Type: application/json` and `Content-Length` are required. The body can be up to 64 KiB.
- Supported protocol versions are `2025-11-25`, `2025-06-18` and `2025-03-26`.
- Each connection carries one request and closes after the response.
- Up to 24 connections are served at once.

## Errors

| Response | Cause |
| --- | --- |
| 400 | Malformed request, or an unsupported protocol version |
| 401 | `Authorization` is missing or wrong |
| 403 | `Host` or `Origin` is not this PC |
| 404, 405 | Wrong path or method |
| 411 | No `Content-Length` |
| 413 | The body is larger than 64 KiB |
| 415 | `Content-Type` is not JSON |
| 431 | Headers are too large or arrived too slowly |
| 503 | Busy. Wait a moment and try again |

Wrong tool arguments return JSON-RPC `-32602`. If VRCQ falls more than two seconds behind, it drops the request instead of running it, so nothing moves unexpectedly late.
