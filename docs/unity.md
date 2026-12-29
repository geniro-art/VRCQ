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

1. From the [package page](https://geniro-art.github.io/vrcq-for-unity/), add the repository to VCC or ALCOM.
2. Add **VRCQ for Unity** to your avatar project.
3. If NDMF cannot be found, also add the [nadena.dev repository](https://vpm.nadena.dev/vpm.json).
4. Build & Test or upload for Windows as usual.

There is no component to add. If you used the old `.unitypackage`, delete it first.

Leave **Apply on Build** on in NDMF.

## What gets embedded

- The structure, item types and icons of your Expression Menu
- The contents of `.vrcq.json` files beside your prefabs
- The Runtime ShapeKeys you chose

They are carried in the names of Bool parameters that are neither saved nor synced, so they use no sync bits. Your original assets are not modified.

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

## Runtime Pose

Lets VRCQ pose the avatar. It is off at first. See [Pose](avatar.md) for the setup.

## For gimmick creators

To try hand-written controls without uploading again, select **Sync to VRCQ on this PC** in the inspector of **VRCQ Manifest**. The avatar must already be uploaded.

The package's own specification is in the [VRCQ for Unity repository](https://github.com/geniro-art/vrcq-for-unity).
