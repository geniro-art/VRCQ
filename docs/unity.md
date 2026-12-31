VRCQ for Unity is a package that passes your avatar's details to VRCQ. Build with it installed, and your menu and product controls are embedded in the avatar.

The PC you play on needs neither Unity nor this package.

## Requirements

| Requirement | Version |
| --- | --- |
| Unity | 2022.3 |
| VRChat Avatars SDK | 3.10.5 or later |
| NDMF | 1.15.3 or later |

Modular Avatar is optional.

## Install

1. Open [VRCQ for Unity on vrcq.dev](https://vrcq.dev/unity/) and choose **Add to VCC / ALCOM**. Confirm the repository in your package manager. To add it manually, paste `https://vrcq.dev/unity/index.json` in the repository field.
2. Open the avatar project under **Projects → Manage Project** in VCC or **Projects → Manage** in ALCOM. Find **VRCQ for Unity**, press **+** and, in ALCOM, select **Apply**. If NDMF is missing, add the [nadena.dev repository](https://vpm.nadena.dev/vpm.json).
3. Open **Geniro → VRCQ** in Unity and select the avatar. The Expression Menu is included by default. Choose any additional controls before you build.
4. Leave **Apply on Build** enabled in NDMF. Use **Build & Test** for Windows to try the result, then upload.

There is no component to add. If you installed the older `.unitypackage`, remove it first.

<img src="images/site/unity-panel-en.webp" width="640" alt="VRCQ for Unity 0.0.8 panel with Local and Global controls for ShapeKey, Pose and Object">

In VRCQ for Unity 0.0.8, the **Overview** tab shows the **Local** and **Global** switches for each feature. Select a feature to choose which items to control. Check the [package releases](https://github.com/geniro-art/vrcq-for-unity/releases) if your panel looks different.

## What gets embedded

- The structure, item types and icons of your Expression Menu
- The contents of `.vrcq.json` files beside your prefabs
- The Runtime ShapeKeys and Runtime Objects you chose

The descriptions travel in the names of unsaved, unsynced Bool parameters. These names cost no sync bits. Controls set to **Global** use sync bits for their values. The build leaves your original assets intact.

Other software can read them through OSCQuery. Keep private information out of parameter names and icons.

## Choose icons

VRCQ shows your menu's own icons. To use a different picture in VRCQ, put a `.vrcq.svg` file beside the icon and build: `Fear.png` uses `Fear.vrcq.svg`.

Use a static SVG made of paths and basic shapes. Files with external images, scripts or style sheets are not accepted. A one-color SVG with a transparent background takes on VRCQ's accent color.

## Runtime ShapeKey

Lets VRCQ move ShapeKeys that are not in your menu. It is off at first.

1. Open **Geniro → VRCQ**.
2. Choose the keys under **Runtime ShapeKey**.
3. Build again.

| Type | Who sees it | Sync bits |
| --- | --- | --- |
| Local | Only you | None |
| Global | Everyone | Used |

Keys used by blinking, lip sync or existing animations are left out automatically so that nothing breaks. If you run out of sync bits, choose fewer keys.

## Runtime Object

Under **Runtime Object**, choose the clothes or props you want to switch and rebuild. An existing animation that already switches an object can prevent you from selecting it. Each **Global** object uses one synced bit. Open [Avatar → Object](expressions.md) to try the switches.

## Runtime Pose

Lets VRCQ pose the avatar. It is off at first. See [Pose](avatar.md) for the setup.

## For gimmick creators

To try hand-written controls without uploading again, select **Sync to VRCQ on this PC** in the inspector of **VRCQ Manifest**. The avatar must already be uploaded.

The package's own specification is in the [VRCQ for Unity repository](https://github.com/geniro-art/vrcq-for-unity).
