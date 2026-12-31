Download VRCQ from [vrcq.dev](https://vrcq.dev/) or [GitHub Releases](https://github.com/geniro-art/VRCQ/releases/latest). Use the installer for a Start menu shortcut, or the ZIP to run from a folder.

## Install on Windows

1. Download [VRCQ-Setup.exe](https://vrcq.dev/download/VRCQ-Setup.exe) on the PC running VRChat.
2. Run it, check the language, version and folder, then select **Install**.
3. Select **Open VRCQ** or open it from Start. [Turn on OSC in VRChat](connect.md).

VRCQ installs for the current Windows user only, in `%LOCALAPPDATA%\Programs\VRCQ` by default. An existing installation keeps its folder.

```callouth If Windows warns about the publisher
VRCQ has no Windows Authenticode signature. Check the download source before running the file. Compare its [SHA-256](updates.md) with [SHA256SUMS](https://vrcq.dev/download/SHA256SUMS) from the same site and version. If you cannot verify the source, stop.
```

## Choose a version

Starting with 0.0.19, both `VRCQ-Installer.exe` and `VRCQ-Setup.exe` open a version picker. Stay online until the selected version finishes downloading and installing. If VRCQ is already installed, your settings carry over when you update or reinstall.

If no versions appear, check your connection and reopen the version menu. You can also find setup files by version in [GitHub Releases](https://github.com/geniro-art/VRCQ/releases).

## Use the ZIP

Extract [VRCQ.zip](https://vrcq.dev/download/VRCQ.zip) and open `VRCQ.exe` from the extracted folder. `VRCQ-Windows.zip` is the same archive under its older name.

The ZIP edition also keeps its settings in `%LOCALAPPDATA%\VRCQ`.

## Update

1. Open **Settings → General** on the left.
2. Select **Check for updates**.
3. If there is a new version, select **Update and restart**.

VRCQ verifies the signatures of the update information and the installer, then replaces itself and reopens. [MCP](MCP.md) clients disconnect while this happens.

In the ZIP edition the button says **Install and restart**. It moves you to the installed edition and keeps your settings.

### Keep using the ZIP

1. If you use [automatic startup](autostart.md), turn it off in the old version.
2. Close VRCQ and extract the new ZIP to a different folder.
3. Copy any files you added to `Manifests` into the new folder.
4. Turn automatic startup back on if you want it.
5. Point your MCP client at the new `VRCQ.exe`.

## Go back to an older version

Choose the version in the picker or use the setup file from its release. An older version may not be able to read newer settings, so [back up your settings](files.md) first.

If 0.0.18 reports “unknown field `pageWindows`”, run the 0.0.19 installer. Update to 0.0.19, or select 0.0.18 to reinstall it. When reinstalling 0.0.18, the installer moves the page layout to `page-windows.json` and keeps your other settings. Leave `settings.json` in place.

## Uninstall

Select **Uninstall** at the bottom of **Settings → General**, or use Installed apps in Windows.

This also turns off automatic startup. Your settings, registered controls and the `Manifests` folder stay on the PC. To remove your settings too, delete `%LOCALAPPDATA%\VRCQ` afterwards.

For the ZIP edition, turn off automatic startup, close VRCQ and delete the folder.
