VRCQ sends and receives values with OSC, and learns what it can control through OSCQuery. Both are standard VRChat features.

## Ports

| Purpose | Default | Protocol |
| --- | --- | --- |
| Send to VRChat | 9000 | UDP |
| Receive from VRChat | 9001 | UDP |
| OSCQuery | Chosen by VRChat | TCP |
| MCP | 9231 | TCP, only while on |

All of them use `127.0.0.1` only. For launch profile n, VRCQ sends to 9000 + 2n and receives on 9001 + 2n.

If another app holds 9001, VRCQ receives on a free port. VRChat does not know about it, so messages such as avatar changes do not arrive. VRCQ then catches up through OSCQuery about every 60 seconds.

## Automatic detection

1. Find VRChat in the same Windows session.
2. Look up the TCP ports it is listening on at `127.0.0.1`.
3. Check that the OSCQuery service name is VRChat's.
4. Read parameter names, types and whether they can be written.

VRCQ is only an OSCQuery client. It does not advertise a service or use mDNS.

| Situation | Interval |
| --- | --- |
| Looking for VRChat | 5 seconds |
| Loading an avatar | 2 seconds |
| Nothing received for 15 seconds | Checks with `HOST_INFO` |
| Connected | Rereads the full list about every 60 seconds |

If you enter a **Send port**, VRCQ does not use OSCQuery for profile 0. The Expression Menu, camera settings and embedded profiles are then unavailable.

## What counts as connected

VRCQ is connected when OSCQuery responds or an OSC message arrived within the last 8 seconds.

## What VRCQ sends

| Type | Address |
| --- | --- |
| Avatar parameters | `/avatar/parameters/…` |
| Avatar change | `/avatar/change` |
| Eye height | `/avatar/eyeheight` |
| Buttons and axes | `/input/…` |
| Chat | `/chatbox/input`, `/chatbox/typing` |
| Eyes, trackers | `/tracking/eye/…`, `/tracking/face/v1`, `/tracking/trackers/…` |
| Camera | `/usercamera/…` |
| Dolly | `/dolly/…` |

With several VRChat windows connected, all of them receive the same values. Only `/avatar/change` goes to just the one shown.

VRChat documents these in its [OSC overview](https://docs.vrchat.com/docs/osc-overview), [avatar parameters](https://docs.vrchat.com/docs/osc-avatar-parameters) and [input](https://docs.vrchat.com/docs/osc-as-input-controller) pages.

## There is no receipt

UDP cannot tell a sender that a message arrived. TX in the monitor records what was sent. Switches follow the real value once VRChat reports it back.

## Checking what arrives

VRCQ discards OSC from outside this PC, and messages that are too large, too deeply nested or malformed. The numbers are under [Limits](limits.md).
