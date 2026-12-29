The specification of `*.vrcq.json`, version 1. If this is your first manifest, start with [Write a manifest](Manifest.md).

## General rules

- Files are UTF-8, up to 512 KiB.
- An unknown field makes the whole file invalid.
- A manifest only defines controls. It cannot name a destination, an external program, a script, a launch setting or permission to read input.
- On this page, a "parameter name" is the address without `/avatar/parameters/`.

## Top level

| Field | Type | Required | Rules |
| --- | --- | --- | --- |
| `version` | Integer | Yes | `1` |
| `name` | String | Yes | 1–64 characters |
| `controls` | Array | Yes | 1–64 items. Addresses must be unique |
| `requires` | Array | | Up to 64 parameter names. Matches when all of them are present. Files you share need at least one |
| `avatar` | String | | An ID starting with `avtr_`. For personal use, not for files you share |
| `bindings` | Object | | Default keys, by parameter name |
| `desktop` | Boolean | | `true` ignores physical keys in VR mode |
| `when` | Object | | Conditions for reading physical keys |
| `sidestep` | Object | | A short step to the side |

If a file has both `avatar` and `requires`, a profile in the `Manifests` folder needs both to match. For manual registration, `avatar` alone decides whether controls are shown. Physical keys always need both.

## Controls

The items in `controls`:

| Field | Type | Required | Rules |
| --- | --- | --- | --- |
| `label` | String | Yes | 1–64 characters |
| `kind` | String | Yes | `hold`, `toggle`, `int` or `float` |
| `address` | String | Yes | A full name starting with `/avatar/parameters/` |
| `min`, `max` | Number | | The range of `int` and `float`. Defaults are 0 and 1. Within ±1,000,000, and whole numbers for `int` |
| `optional` | Boolean | | `true` shows the control only when the matching Bool has been reported. For `hold` and `toggle` |
| `when` | Object | | Conditions for this control. Until they are met, its button is disabled too |
| `key` | String | | The older form, for `hold` and `toggle` only. It is an error to list the same control in `bindings` as well |

| `kind` | Needs | Behavior |
| --- | --- | --- |
| `hold` | Bool | `true` while pressed, `false` on release |
| `toggle` | Bool | Flips with each press |
| `int` | Int | A slider, or an integer control through `bindings` |
| `float` | Float | A slider |

A parameter name is up to 240 bytes of UTF-8, without control characters or `*` `?` `[` `]` `{` `}` `#` `,`.

## Keys

Give a `hold` or `toggle` one of these names.

| Group | Names |
| --- | --- |
| Mouse | `MouseLeft`, `MouseRight`, `MouseMiddle`, `Mouse4`, `Mouse5` |
| Letters and numbers | `A`–`Z`, `Digit0`–`Digit9`, `Numpad0`–`Numpad9` |
| Function keys | `F1`–`F24` |
| Other examples | `Space`, `Enter`, `ArrowLeft`, `ShiftLeft`, `ControlRight`, `Alt` |
| [Windows virtual keys](https://learn.microsoft.com/windows/win32/inputdev/virtual-key-codes) | `VK_01`–`VK_FE` (two uppercase hexadecimal digits) |

Both `key` and `bindings` accept a code even when there is no display name. For example, `VK_41` and `A` refer to the same key. `Alt`, `Shift` and `Ctrl` include both sides. The device, keyboard layout and Windows determine which keys report a press. You cannot bind a `float` or a name outside `controls`.

If different parameters share a key, they all act at once.

## Conditions

`when` holds one condition per parameter name, and all must be met. A parameter that has not been reported never meets its condition.

| Form | Meaning |
| --- | --- |
| `[1, 2]` | 1 or 2. 1–32 values |
| `{"min": 1}` | At least 1 |
| `{"min": 1, "max": 5}` | From 1 to 5 |

A Bool counts as 0 for `false` and 1 for `true`. Each `when` takes up to 16 conditions.

## Integer controls

One Int parameter can carry several actions, such as raise, use and refill. In `bindings`, write an object instead of a key name.

```json
{
  "Sample/Action": {
    "when": "Sample/Tool",
    "enabled": [1, 2],
    "rest": 1,
    "modifier": {"label": "Raise", "key": "MouseRight", "value": 2},
    "pulses": [
      {"label": "Use", "key": "MouseLeft", "value": 3, "modified": 4},
      {"label": "Refill", "key": "T", "value": 5}
    ]
  }
}
```

| Field | Rules |
| --- | --- |
| `when` | Another Int parameter name listed in `requires` |
| `enabled` | Values of `when` that allow the control. 1–32 values |
| `rest` | The value while nothing is pressed |
| `modifier` | Sends `value` while held. In the window it toggles with each press |
| `pulses` | 1–8 items. A press sends `value` for about 100 ms |
| `pulses[].modified` | Sent instead while `modifier` is active |

- Every value, and 0, must fit the control's `min` and `max`.
- Keys must be unique, and so must the `value` of each pulse.
- After a pulse, the value returns to whatever `modifier` calls for.
- VRCQ sends 0 when `when` leaves `enabled`, and on an avatar change, a pause or when VRChat loses focus.
- While available, these keys take priority over a `hold` or `toggle` with the same key.
- They do not work in VR mode.

## A short step to the side

`sidestep` moves the player slightly sideways along with a control such as leaning. It requires `desktop` to be `true`.

```json
{
  "sidestep": {
    "left": "Sample/Left",
    "right": "Sample/Right",
    "offset": "Sample/Offset",
    "range": 0.16,
    "reach": [
      {"upright": 0.445, "metres": 0.116},
      {"upright": 0.775, "metres": 0.153}
    ],
    "when": {"Sample/Health": {"min": 1}},
    "any": [{"Sample/Tool": [1, 2], "Sample/Pose": [2]}]
  }
}
```

| Field | Rules |
| --- | --- |
| `left`, `right` | Parameter names of two `hold` controls in this file |
| `offset` | A Float that receives the distance moved. Left is negative. Do not list it in `controls` |
| `range` | The distance that an `offset` of 1 stands for. 0.05–0.3 metres |
| `reach` | Distance by stance. 1–4 rows in rising order of `upright` |
| `reach[].upright` | 0–1. The last row that VRChat's Upright exceeds is used |
| `reach[].metres` | From 0.02 to `range` |
| `when` | Conditions to start. All must be met |
| `any` | Up to 8 sets of conditions. One set must be met |

- Nothing moves if the avatar lacks `offset`.
- It works only while grounded and not moving forward or back.
- `W` `A` `S` `D`, an arrow key, `Space` or losing focus cancels it.
- On release, the player moves back by a distance estimated from the reported sideways speed.

## When physical keys work

VRCQ reads keys and the mouse when all of these are true.

1. **Mouse & key bindings** is allowed on this PC
2. VRChat is connected and in front
3. `avatar` and `requires` match
4. OSC or OSCQuery has confirmed the type of the target
5. The conditions in `desktop` and `when` are met

Values that VRCQ itself sent do not count as confirmation.

## When profiles overlap

If several profiles use the same `address`, one wins in this order. Everything that does not overlap stays available.

1. Manual registration set to **Override**
2. Profiles embedded in the avatar
3. Manual registration whose `avatar` matches
4. Manual registration whose `requires` matches, or that has neither
5. The `Manifests` folder. Those with `avatar` come first, then file name order

Among manual registrations, the newest wins. Among embedded profiles, the first wins. If the same content is in manual registration and in `Manifests`, the manual choice applies, including **Off**.

An avatar can have up to 256 controls in total.

## The Manifests folder

- VRCQ reads up to 64 `*.vrcq.json` files, in name order, from `Manifests` next to `VRCQ.exe`. It ignores subfolders.
- It rereads them at startup, on a settings change, a reconnection or an avatar change, and about every two seconds while OSC is on.
- A file with neither `requires` nor `avatar` is never used automatically.
- Turning off **Detect compatible avatars** disables both this folder and embedded profiles.
- The MSIX edition does not use it. Import files under **Settings → Advanced → Manual registration**.

## Personal keys

Keys that a user changes are stored as differences in `keyOverrides` in `settings.json`. They are identified by the profile's `name`, `avatar`, parameter name, kind and pulse `value`, so changing a `label` or the order is safe.

## Older format

`*.bindings.json` still works, but only for a profile of the same name with empty `bindings` and exactly one integer control. Use `bindings` for new work.
