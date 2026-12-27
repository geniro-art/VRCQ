A shot plan is one JSON object with camera moves and actions. Open it on the [Camera](camera.md) page or pass it to `timeline_create` over MCP. [Shot plans](shots.md) explains how to shoot with one.

## Example

Push in over six seconds, change expression at two seconds and change back at five.

```json
{
  "duration_ms": 6000,
  "recording": "none",
  "camera": [
    {"at_ms": 0, "position": [0, 1.3, 2.4], "rotation": [0, 180, 0], "zoom": 45},
    {"at_ms": 6000, "position": [0, 1.5, 1.2], "rotation": [0, 180, 0], "zoom": 35}
  ],
  "events": [
    {"at_ms": 2000, "tool": "param:Expression", "arguments": {"value": 1}},
    {"at_ms": 5000, "tool": "param:Expression", "arguments": {"value": 0}}
  ]
}
```

What each `Expression` number means depends on the avatar.

[portrait.json](https://github.com/geniro-art/VRCQ/blob/main/examples/Studio/portrait.json) is a 12-second move from the full body to the face. Adjust its coordinates to your height and position.

## Top level

| Field | Required | Rules |
| --- | --- | --- |
| `duration_ms` | Yes | 100–3,600,000. Total length in milliseconds |
| `recording` | | `none` (default) or `dolly` |
| `camera` | | 2–50 camera points |
| `events` | | Up to 512 actions |

`dolly` uses VRChat's recorder. It needs a camera path and a length of 60 seconds or less.

A file opened in the window can be up to 256 KB. An MCP request can be up to 64 KiB in total.

## Camera points

| Field | Required | Rules |
| --- | --- | --- |
| `at_ms` | Yes | Starts at 0 and ends at `duration_ms`. Points are 100–60,000 apart |
| `position` | Yes | `[x, y, z]` in metres, relative to the player |
| `rotation` | Yes | `[x, y, z]` Euler angles in degrees |
| `zoom` | | 20–150 |
| `focal_distance` | | 0–10 |
| `aperture` | | 1.4–32 |

VRChat's dolly moves smoothly between points. To shoot the face from two metres in front, start with a `position` of `[0, 1.5, 2]` and a `rotation` of `[0, 180, 0]`.

## Actions

| Field | Rules |
| --- | --- |
| `at_ms` | At least 0 and less than `duration_ms` |
| `tool` | The name of an [MCP tool](mcp-tools.md), or `param:` and a parameter name |
| `arguments` | That tool's arguments |

- Actions run in time order. Those at the same time run in the order written.
- `param:` saves you from looking up tool names that change with each avatar. Types and ranges are those of the original tool.
- You can use movement, view, eyes, trackers, camera settings and avatar controls.
- Chat, voice, avatar changes and other timeline tools are not allowed.

## Ask an AI client

This request checks a plan without sending anything:

> Read examples/Studio/portrait.json, check the connection with vrc_state, then pass its contents to timeline_create. Call timeline_preview with the returned id and show me the planned camera moves and actions. Do not play, schedule or record.

| Tool | Example arguments |
| --- | --- |
| `camera_create_path` | `{"points":[…]}` |
| `timeline_set_recording` | `{"id":"…","recording":"dolly"}` |
| `timeline_preview` | `{"id":"…"}`. Add `"live":true` to really move |
| `timeline_play` | `{"id":"…"}` |
| `timeline_schedule` | `{"id":"…","start_at":"2030-01-02T19:00:00+09:00"}` |

Include a time zone in `start_at`. Changing the recording mode also changes the `id`, so use the new one from then on. The window and MCP share a single plan. Save the JSON if you want to use it again.

## What happens during a shot

1. VRCQ sends the path to VRChat's `/dolly/Import`, replacing the current one.
2. VRChat does not confirm this, so VRCQ waits 350 milliseconds.
3. `/dolly/Play` and the actions start together.
4. Actions follow the PC's clock. They do not wait for the AI client.
5. At the end, VRCQ releases held inputs and restores the values it changed.

The shot stops if an action is more than 250 milliseconds late. A scheduled shot is cancelled if it cannot start within one second.

It also stops when:

- the connection drops, VRCQ is paused, or the avatar or settings change
- `timeline_stop` or `vrc_stop` is called

Only switches and numbers whose earlier values were reported are restored. Distance moved, the direction you face and the dolly path are not. If the list of controls changes, for example with an avatar change, create the plan again.

VRChat Wiki has more about [Camera Dolly](https://wiki.vrchat.com/wiki/Camera/Camera_Dolly).
