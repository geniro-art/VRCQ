VRCQ keeps its data in `%LOCALAPPDATA%\VRCQ`, separately for each Windows user. Paste that into the address bar of File Explorer to open it.

## In the folder

| Name | Contents | If you delete it |
| --- | --- | --- |
| `settings.json` | Settings and controls you registered | Everything returns to defaults |
| `page-windows.json` | Open pages and their window positions and sizes | Page windows return to their defaults |
| `mcp.token` | The MCP token | A new one is made when you next turn on MCP |
| `cloud.sqlite3` | Your encrypted VRChat session | You are unlinked |
| `Exports` | Animations, and exported `.vrcq.json` files | Those files are gone |
| `Avatars`, `Expressions` | Avatar data in an older format | Controls may disappear on older avatars |
| `Windows` | Settings of extra windows | Extra windows return to defaults |
| `View` | Working data of WebView2 | It is made again |

Only the `Manifests` folder is elsewhere, next to `VRCQ.exe`.

## Back up or move to another PC

Close VRCQ before copying any files.

- Copy `settings.json` for your preferences, shortcuts and saved statuses. If present, copy `page-windows.json` alongside it to keep your window layout.
- Copy `Exports` for [custom animations](motion.md) and exported controls. Keep the same file names so shortcuts still find them.
- For extra [profile windows](profiles.md), copy `settings.json`, `page-windows.json` and `Exports` from each `Windows\<number>` folder too.
- Copy your own files in `Manifests` into the folder next to `VRCQ.exe` on the new PC.

`cloud.sqlite3` cannot be read on another PC or by another Windows user. [Link](account.md) again after moving.

## settings.json

Change settings in the window when you can. If you edit the file, close VRCQ first. VRCQ cannot load a file with unknown fields or values out of range.

| Field | Default | Contents |
| --- | --- | --- |
| `osc` | `true` | OSC connection |
| `port` | `0` | Send port. 0 is Auto |
| `launchProfiles` | One, number 0 | Launch profiles: `id`, `name`, `desktop` |
| `activeProfile` | `0` | The launch profile this window controls |
| `profileSettings` | Omitted when empty | Settings of the other profiles, by profile number |
| `statusPresets` | `[]` | Up to 24 saved `status` and `message` pairs per profile |
| `input` | `true` | Mouse & key bindings |
| `focusKey` | `"Ctrl+Shift+Q"` | Switch windows. Empty is off |
| `keyOverrides` | None | Keys you changed |
| `poseKeys` | `[]` | Animation keys: `clip`, `key`, `taps`, `times` (missing: repeats until the next press) |
| `presets` | `true` | Detect compatible avatars |
| `pauseGimmicksWithCamera` | `true` | Pause gimmicks while the camera is open |
| `streamOutput` | `true` | Stream output |
| `cameraPreview` | `{"edge":640,"fps":10}` | Long side and frame rate of the preview |
| `cameraHandles` | `{"move":100,"aim":100,"lift":100}` | Sensitivity of the camera handles, 10–200% |
| `poseFigure` | `"doll"` | Figure in the pose editor: `doll` or `sticks` |
| `poseHidden` | `[]` | What the 3D view of the pose editor hides: `joints`, `eyes`, `held`, `view`, `walk` or `grid` |
| `hotReload` | `false` | Hot reload |
| `mcp`, `mcpPort` | `false`, `9231` | MCP |
| `startupHeadless` | `false` | Start with VRChat without a window |
| `unityStartupHeadless` | None | Start with Unity without a window |
| `locale` | `""` | `ja` `en` `ko` `zh` `es` `pt`, or empty for Auto |
| `appearance` | | `theme`, `palette`, `accent`, `style`, `effects` |
| `sidebar` | `{"collapsed":false,"width":168}` | The page list. Width is 140–320. `widths` are those of the pose page's list and controls (`poseList`, `poseInspector`), `folded` the closed branches and panels |
| `library` | `[]` | Manual registration. `mode` is `auto`, `always` or `off` |

VRCQ 0.0.19 stores the pages open in separate windows (`pageWindows`) and their positions and sizes (`windowPlaces`) in `page-windows.json`. It also reads layouts saved in `settings.json` by earlier development builds.

Settings for the active profile appear at the top level. When reading an older file, VRCQ uses the first number in `oscTargets` as `activeProfile`. It leaves `oscTargets` out the next time it saves.

Windows stores the automatic startup setting separately.

| Edition | Stored in |
| --- | --- |
| Installed, ZIP | `VRCQ` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` |
| MSIX | Startup apps in Windows |

## VRCQ.exe options

| Option | Behavior |
| --- | --- |
| None | Opens the window, or shows the one already running |
| `--mcp-stdio` | Runs as an MCP relay |
| `--enable-mcp` | Opens with MCP turned on |

VRCQ uses a few other options itself for automatic startup and extra windows.

## Installer options

For a silent install, download `VRCQ-Setup.exe` for the version you need. The options below apply to that package. `VRCQ-Installer.exe` requires interactive setup. See [Install and update](install.md).

| Option | Behavior |
| --- | --- |
| `/S` | Installs without showing a window |
| `/D=<path>` | Install location. Write it last and without quotes |

```text
VRCQ-Setup.exe /S /D=C:\Tools\VRCQ
```
