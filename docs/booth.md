This page is for people who make the images for the BOOTH shop page. There are seven, each 1280 × 1280.

## Build the images

```sh
mise run build:booth
```

Add numbers such as `2,4` to build only those pages.

| Location | Contents |
| --- | --- |
| `build/booth-images/` | PNG files for BOOTH |
| `build/booth/index.html` | A page showing every image |
| `design/booth/pages.mjs` | Text and layout |
| `design/booth/art.mjs` | Frames, icons, arrows and other parts |

VRCQ's window is captured from the [simulator](development.md) every time. Photographs of the avatar come from `build/booth/unity/`. The images cannot be built without them, so take them first as described below.

The Runtime ShapeKey image uses a picture from the `vrcq-for-unity` repository in the neighboring folder. Set `SHAPEKEY_SHOT` to use a picture in another location. The gimmick image uses photographs from the `lastnote` repository in the neighboring folder, or from the folder in `LASTNOTE_SHOTS`.

The VRCQ for Unity image shows ALCOM. Its screenshots are in `design/booth/alcom/`; take them again when ALCOM looks different.

## Photograph the avatar

`design/booth/unity/BoothShots.cs` places the avatar in a small VRChat-like plaza and photographs it with the standard motions of the VRChat SDK (`proxy_*`). These are not pictures of VRChat itself. `BoothEditor.cs` then opens Unity for about half a minute and captures its window for the VRCQ for Unity image.

1. Create a project only for this in Unity 2022.3.22f1. The capture script is copied into it, so do not use a project you need for other work.
2. Add VRChat Avatars SDK, lilToon and Lapwing (`Assets/Lapwing`).
3. In WSL, run this with the location of the project.

```sh
mise run booth:photos /mnt/c/path/to/unity-project
```

## Use another avatar

Change the paths at the top of `BoothShots.cs` and in `BoothEditor.cs`, and the names of the expressions, hair and outfits.

Never put avatar data in the repository. Before publishing the images, check that the avatar's terms allow promotional use.
