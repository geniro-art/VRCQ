**Settings** has three parts. Your account link is in **Connect** at the bottom left, and launch profiles are under the name next to the VRC icon below it.

## General

![General settings](images/ui/general.webp)

| Setting | What it does | Default |
| --- | --- | --- |
| Check for updates | Looks for a new version. [Install and update](install.md) | |
| Display language | 日本語, English, 한국어, 简体中文, Español, Português | Auto |
| Mouse & key bindings | [Gimmick keys](keys.md) and [animation shortcuts](motion.md) | On for new installations since 0.0.19. Updates keep your saved choice |
| Switch windows | The key that goes to and from VRChat | `Ctrl`+`Shift`+`Q` |
| Detect compatible avatars | Shows matching controls by itself | On |
| Pause gimmicks while the in-game camera is open | Prevents accidents while shooting | On |
| Stream output | Shares the camera picture through Spout | On |
| Automatic startup | Opens with Unity or VRChat. [Automatic startup](autostart.md) | Off |
| Uninstall VRCQ | Installed edition only | |

**Auto** follows the Windows language, or English when that language is not available.

## Appearance

Colors, shapes and background effects. See [Appearance](appearance.md).

## Advanced

![Advanced settings](images/ui/advanced.webp)

Most people never need these.

| Setting | What it does | Default |
| --- | --- | --- |
| OSC connection | Switches communication with VRChat. The same as the chain | On |
| Send port | Empty means Auto. Fill it in only if you changed VRChat's port | Auto |
| MCP | Accepts control from AI clients. [MCP](MCP.md) | Off |
| Manual registration | Imports `.vrcq.json` files and manages your controls. [Parameters](parameters.md) | |
| Monitor | Shows what is sent and received | |

With a fixed send port, VRCQ does not use OSCQuery detection. The Expression Menu and the camera settings then disappear, so leave it empty unless you have a reason.

### Read the monitor

- **RX** counts messages from VRChat. **TX** counts messages VRCQ sent.
- **OSCQuery HTTP** counts questions sent to VRChat. The number in brackets is how many asked for the full list.
- **Freeze** holds the list still, and **Clear** empties it.
- It shows the last 60 messages and saves nothing to disk. Chat text and avatar IDs are hidden.

A rising TX means "sent". It does not prove that VRChat received it.

## Where settings are kept

Settings save by themselves as you change them. [Files and storage](files.md) explains where, and how to back them up.
