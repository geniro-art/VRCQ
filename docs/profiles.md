Run several copies of VRChat and switch between them in VRCQ. This helps when you shoot or test with more than one account.

With a single VRChat, you do not need to change anything.

## Add a launch profile

1. Select the name next to the VRC icon at the bottom left, then **Add profile**.
2. Choose a **Profile number**. The one you already have is 0.
3. Enter a **Display name** if you like.
4. Turn on **Launch in desktop mode** if you will not use a headset.

Each number has its own sign-in, so a new one asks you to sign in to VRChat. You can add up to 32.

## Switch and launch

1. Select the name next to the VRC icon at the bottom left and choose a profile.
2. If it is not running yet, select the VRC icon.

Controls go only to the VRChat of the chosen profile. A new profile starts with your current settings. After that, each profile remembers its own key bindings, appearance, camera settings, saved statuses and hot reload preference.

Language, sidebar layout, OSC port, MCP, automatic startup and the window shortcut are shared across profiles in the same window. See [Files and storage](files.md).

## Control them at the same time

[Opening a page in its own window](use.md) keeps the same VRChat connection. To control a different VRChat independently, open another profile.

The outward arrow on a profile's row opens another VRCQ window for that profile. Each window controls one VRChat.

The new window keeps its own settings. Window switching, MCP and Hot reload start off. Keys also start off when both windows use the same number, so that nothing is pressed twice.

## Ports

VRCQ gives each number its own OSC ports when it launches VRChat.

| Number | VRChat receives | VRChat sends |
| --- | --- | --- |
| 0 | 9000 | 9001 |
| 1 | 9002 | 9003 |
| 2 | 9004 | 9005 |
| n | 9000 + 2n | 9001 + 2n |

To start number 1 or higher without VRCQ, pass the ports yourself.

```text
--profile=1 --osc=9002:127.0.0.1:9003
```
