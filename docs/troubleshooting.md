Open the item closest to your problem. In every case, start by checking that the chain at the bottom left is [closed](connect.md).

<details>
<summary>VRCQ does not connect to VRChat</summary>

1. Turn on **Options → OSC → Enabled** in VRChat's Action Menu.
2. Turn the chain in VRCQ off and on again.
3. Clear **Settings → Advanced → Send port** and save.

</details>

<details>
<summary>"Receive port 9001 is in use."</summary>

Another OSC app is receiving VRChat's messages. You can still control VRChat, but VRCQ may notice avatar changes late.

1. Close the other OSC app.
2. Turn the chain in VRCQ off and on again.

To use both, change the receive port of the other app.

</details>

<details>
<summary>Gimmicks is empty</summary>

Follow "If nothing appears" under [Gimmicks](gimmicks.md). Ask the product's author whether it supports VRCQ.

</details>

<details>
<summary>Keys do nothing</summary>

- Check that **Settings → General → Mouse & key bindings** is on.
- Click the VRChat window to bring it to the front.
- Wait a moment after changing avatars.
- Some products do not use keys in VR mode.
- By default, keys stop while the in-game camera is open.
- Check that the product is **ON** under [Gimmicks](gimmicks.md).

</details>

<details>
<summary>One press acts twice, or things move by themselves</summary>

Another OSC app may be changing the same values. Close it and try again. Also check **Edit keys** under [Keys and mouse](keys.md) for a key shared by several products.

</details>

<details>
<summary>"Skipped duplicate addresses."</summary>

Two or more profiles control the same value. VRCQ uses the one with the higher priority, so you can leave it. To remove the message, delete the one you do not need from **Settings → Advanced → Manual registration** or the `Manifests` folder.

</details>

<details>
<summary>There is no camera picture</summary>

Follow "If there is no picture" under [Camera](camera.md).

</details>

<details>
<summary>The Expression Menu is missing</summary>

Add [VRCQ for Unity](unity.md) to your project and upload the avatar again. If you already have, check that **Apply on Build** is on in NDMF and that you built for Windows.

</details>

<details>
<summary>ShapeKey or Object is empty</summary>

Check the [Unity package](unity.md) version and select the keys or objects you need. Build for Windows, wear that build and leave **Send port** on Auto. Clear the search field. If a switch is on but an item stays hidden, check its parents under [Object](expressions.md).

</details>

<details>
<summary>A pose moves in the editor but not in VRChat</summary>

Turn on **Show in VRChat** on the [Pose page](avatar.md). Check the chain and use an avatar built with **Runtime Pose** for fingers. In VR, OSC trackers can move part of the body. They leave out the head, wrists and fingers.

</details>

<details>
<summary>Wardrobe, Friends or Worlds do not work</summary>

For Wardrobe, also check the [OSC connection](connect.md). Check your [account link](account.md). If it says **Link again**, do so. If it says **Rate limited**, wait a while. Refreshing over and over can make the wait longer.

</details>

<details>
<summary>Updating fails</summary>

Check your internet connection and try again. If it still fails, download the installer from the [release page](https://github.com/geniro-art/VRCQ/releases/latest) and install over the old version. Your settings stay.

</details>

<details>
<summary>VRCQ does not start, or the window is blank</summary>

1. Reinstall Microsoft's [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).
2. With the ZIP edition, make sure you extracted it. Do not run VRCQ from inside the ZIP.
3. The settings file may be damaged. Close VRCQ, rename `%LOCALAPPDATA%\VRCQ\settings.json` and start VRCQ. If that helps, the old file was the cause.

</details>

## Still not working?

Tell us in [GitHub Issues](https://github.com/geniro-art/VRCQ/issues). These details help:

- The VRCQ version, shown in **Settings → General**
- Whether you use the installed or the ZIP edition
- What you did, what happened and what you expected
- Any message on the screen

Never share `mcp.token` or `cloud.sqlite3`. Before you post a screenshot, check it for friends' names and other private details.
