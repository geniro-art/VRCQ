This page lists who VRCQ talks to and what it stores. VRCQ collects no usage data.

## Who VRCQ talks to

| With | When | Why |
| --- | --- | --- |
| VRChat on this PC | While OSC is on | Controls (OSC, OSCQuery) |
| GitHub | When you check for updates or install | New versions |
| VRChat's servers | While your account is [linked](account.md) | Lists, notifications, hot reload |
| MCP clients | While [MCP](MCP.md) is on | Control from this PC |

If you do not link an account, VRCQ never contacts VRChat's servers directly.

OSC and MCP stay inside this PC (`127.0.0.1`). Other devices at home or on the internet cannot connect to VRCQ.

## What VRCQ stores

| Data | When |
| --- | --- |
| Your settings and registered controls | Always |
| Saved status messages | When you add a status preset |
| [Motion files](motion.md) in `Exports` | When you save or import an animation |
| A VRChat session | If you link with **Remember on this PC** on |
| The MCP token | Once you turn on MCP |

All of it is in `%LOCALAPPDATA%\VRCQ`. See [Files and storage](files.md).

VRCQ does not store:

- your VRChat password
- chat messages you send
- keys you press
- video from the camera

## Reading keys

When [Mouse & key bindings](keys.md) is on, VRCQ checks the assigned keys for gimmicks and animations only when VRChat is in front. It is on by default for new installations starting with 0.0.19. Updates keep your saved choice. You can turn it off under **Settings → General**.

## What a product's file cannot do

A `.vrcq.json` file is data: names of controls and their keys. It cannot run programs, send to another PC or change VRCQ's settings.

## Before you turn on MCP

A connected client can move your avatar and send chat messages. Connect only clients you trust. `mcp.token` works like a password, so never share it.

## VRCQ is unofficial

VRCQ is not affiliated with VRChat Inc. It does not modify VRChat's files or memory. It controls the game through OSC, which VRChat provides. The web API used for account linking is unofficial.
