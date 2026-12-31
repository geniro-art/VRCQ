VRCQ has limits that keep mistakes and damaged data from breaking it.

## Manifests and controls

| Item | Limit |
| --- | --- |
| One `.vrcq.json` | 512 KiB |
| Controls in one file | 64 |
| Controls on one avatar | 256 |
| `Manifests` folder | 64 files |
| Manual registration | 64 |
| `settings.json` | 2 MiB |
| Launch profiles | 32, numbered 0–28267 |

## Avatars

| Item | Limit |
| --- | --- |
| Parameters handled | 2,048 |
| Rows shown under Parameters | 250 |
| Pieces of embedded data | 8,192 for each format |
| Embedded data, uncompressed | 8 MiB |
| Expression Menu items | 1,024 |
| One icon | 32,768 Base64 characters |

## Timing

| Item | Value |
| --- | --- |
| Chat message | 144 UTF-16 code units |
| Between chat messages | 1.5 seconds |
| MCP hold | Up to 5 seconds, 0.2 if omitted |
| Integer pulse | About 0.1 seconds |
| Photo timer | 0–10 seconds |

## Animations

See [Animations and motion files](motion.md) for compatible formats.

| Item | Limit |
| --- | --- |
| One file | 32 MiB |
| Duration | 0.1–60 seconds |
| Keyframes | 500 per animation |
| Custom list | 100 most recently modified motion files |
| Animation shortcuts | 64 per profile, 1–3 presses |
| Playback by shortcut | 1–99 times or until pressed again. Built-in emotes always use the latter. |

## Shot plans

| Item | Limit |
| --- | --- |
| Length | 0.1 seconds to 1 hour |
| Dolly recording | 60 seconds |
| Camera points | 2–50, 0.1–60 seconds apart |
| Actions | 512 |
| Allowed delay | 0.25 seconds for an action, 1 second for a schedule |
| File opened in the window | 256 KB |

## Communication

| Item | Limit |
| --- | --- |
| OSC address | 512 bytes |
| OSC arguments | 64 |
| OSC bundle | 512 messages, 8 levels |
| OSCQuery list | 16 MiB |
| MCP request | 64 KiB |
| MCP connections at once | 24 |
| State stream | 20 events a second |
| Monitor | The last 60 messages |

## Account link

| Item | Value |
| --- | --- |
| One list | 800 items |
| Recent worlds | 50 |
| Avatars and favorites are kept for | 30 minutes |
| Friends, notifications and recent worlds are kept for | 10 minutes |
| Between manual refreshes | 10 seconds, or 60 for friends |
| Routine hot reload checks | Every 60 seconds, or 10 minutes when notifications work |
| After an avatar notification | Check after 2 seconds, then again after gaps of 5, 15 and 40 seconds if needed |
| Automatic reload requests | Retry once after 30 seconds without a matching OSC reply |
| Status message and pronouns | 32 characters each |
| Bio | 512 characters |
| Saved statuses | 24 per launch profile |
