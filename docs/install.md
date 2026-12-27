Downloads are on the GitHub [release page](https://github.com/geniro-art/VRCQ/releases/latest). If you are unsure, pick the installer.

## Use the installer

1. Download and run [VRCQ-Setup.exe](https://github.com/geniro-art/VRCQ/releases/latest/download/VRCQ-Setup.exe).
2. Check the language, version and install location. The defaults are fine for most people.
3. Select **Install**.
4. When it finishes, select **Open VRCQ**, or open VRCQ from the Start menu.

VRCQ installs for the current Windows user only, in `%LOCALAPPDATA%\Programs\VRCQ` by default.

```callouth If Windows warns about the publisher
VRCQ has no Windows Authenticode signature, so you may see "Windows protected your PC".

Check that the file came from the geniro-art/VRCQ release page. Do not run it if you cannot tell. You can also compare its SHA-256 with SHA256SUMS on the release page.
```

## Use the ZIP

To run VRCQ without installing it, download `VRCQ.zip`, extract it to a folder you like and open `VRCQ.exe`. `VRCQ-Windows.zip` is the same file under another name.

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

Choose the version in the installer. An older version may not be able to read newer settings, so copy `%LOCALAPPDATA%\VRCQ\settings.json` somewhere safe first.

## Uninstall

Select **Uninstall** at the bottom of **Settings → General**, or use Installed apps in Windows.

This also turns off automatic startup. Your settings, registered controls and the `Manifests` folder stay on the PC. To remove your settings too, delete `%LOCALAPPDATA%\VRCQ` afterwards.

For the ZIP edition, turn off automatic startup, close VRCQ and delete the folder.
