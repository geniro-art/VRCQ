[vrcq.dev](https://vrcq.dev/) offers the current downloads. [GitHub Releases](https://github.com/geniro-art/VRCQ/releases) lists files by version. Match the version and source when verifying a download.

## Release files

| File | Contents |
| --- | --- |
| [VRCQ-Setup.exe](https://vrcq.dev/download/VRCQ-Setup.exe) | Windows setup package. The in-app updater uses this file |
| [VRCQ-Installer.exe](https://vrcq.dev/download/VRCQ-Installer.exe) | Online version picker. See [Install and update](install.md) |
| [VRCQ.zip](https://vrcq.dev/download/VRCQ.zip) | ZIP edition |
| `VRCQ-Windows.zip` | The same as `VRCQ.zip`, under its older name |
| [VRCQ-Guide.html](https://github.com/geniro-art/VRCQ/releases/latest/download/VRCQ-Guide.html) | Offline guide for that release |
| `VRCQ-Emotes.unitypackage` | A small sample for Unity |
| `latest.json` | Update information for the app |
| `*.sig` | minisign signatures |
| [SHA256SUMS](https://vrcq.dev/download/SHA256SUMS) | SHA-256 of each file |

## Updating from the app

1. VRCQ gets `latest.json` and its signature from GitHub.
2. It checks the signature with the public key built into VRCQ.
3. If there is a newer version, it gets the installer and its signature.
4. It checks the installer's signature and the version it is meant for.
5. It releases held inputs, closes, installs and reopens.

A file with a wrong signature is never run. VRCQ checks for updates only when you press the button.

## Check a file yourself

Calculate the SHA-256 in PowerShell and compare it with `SHA256SUMS`.

```powershell
Get-FileHash .\VRCQ-Setup.exe -Algorithm SHA256
```

The minisign public key is [update.pub](https://github.com/geniro-art/VRCQ/blob/main/tools/update.pub) in the repository. There is no Windows Authenticode signature.

## What is installed

- The app goes in the folder you chose. It does not use administrator rights.
- A shortcut is added to the Start menu.
- VRCQ is listed in Installed apps for the current Windows user.

Updates keep your settings and the `Manifests` folder.

## MSIX edition

The MSIX edition runs on Windows 10 version 1809 or later. It differs as follows.

| Item | MSIX edition |
| --- | --- |
| Update and removal | Done by Windows. VRCQ has no buttons for them |
| `Manifests` folder | Not available. Import files under **Manual registration** |
| Automatic startup | Managed in Startup apps in Windows |
| MCP command | `%LOCALAPPDATA%\Microsoft\WindowsApps\VRCQ.exe` |
| Version shown by Windows | The first number is one higher |

It is not on the release page at present.
