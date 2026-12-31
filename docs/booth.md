Run `mise run build:media` to prepare both upload folders, or build each one separately. The commands save the files locally without uploading them.

| Command | Folder | Contents |
| --- | --- | --- |
| `mise run build:booth` | `build/booth/` | Product images, listing description, trailer and installer ZIP |
| `mise run build:youtube` | `build/youtube/` | Video, thumbnail, title and description |

Both videos use the recordings and audio under `build/work/promo-live/`. See the trailer instructions below before building on a new machine.

## Prepare the BOOTH listing

Upload the ten 1280 × 1280 PNGs in `build/booth/images/` in numerical order. The first image, `01-thumbnail.png`, is the cover. The build copies `design/booth/description.txt` to `build/booth/description.txt` and renders the trailer as `build/booth/VRCQ-promo.mp4`.

Use `build/booth/VRCQ-Installer.zip` as the BOOTH download. It contains just `VRCQ-Installer.exe`. To refresh the ZIP and listing text without rendering images or video, run `mise run build:booth --installer`.

Run `mise run windows:sdk` once in WSL. The BOOTH build runs `mise run windows:installer` to build the online installer. During installation it downloads the selected release from GitHub and checks its size and SHA-256. For 0.0.18 and earlier, it moves the page layout to `page-windows.json` before replacing the app.

To refresh only the images and listing text, run

```sh
mise run build:booth --images
```

Use `mise run build:booth 2,4` for specific pages or `mise run build:booth --thumbnail` for the cover. Open `build/work/booth/index.html` to inspect the images at full size. It loads the PNGs from the upload folder. The contact sheet is `build/work/booth/overview.png`.

The pages use the recorded takes, the [simulator](development.md) and `build/work/booth/unity/editor.png`. The photo command below saves Unity screenshots in that folder. Page six shows how to toggle a hat in Object and notes that this feature requires VRCQ for Unity. Page eight shows Hot reload in Wardrobe and the sample worlds. Edit the layout in `design/booth/pages.mjs`, shared artwork in `art.mjs` and both covers in `thumbnail.mjs`.

The Runtime ShapeKey and Object images use `shapekey-ja.png` and `object-ja.png` from `docs/images/` in the neighboring `vrcq-for-unity` repository. Set `SHAPEKEY_SHOT` or `OBJECT_SHOT` to override the corresponding path. The gimmick image uses photographs from the `lastnote` repository in the neighboring folder, or from the folder in `LASTNOTE_SHOTS`.

The VRCQ for Unity image shows ALCOM. Its screenshots are in `design/booth/alcom/`; take them again when ALCOM looks different.

## Record the optional silent demo

To record the sample account, keep `vrcq-website` next to this repository. The recorder in `design/booth/record.mjs` reads `static/studio/thumb-*.webp` from the website for Wardrobe, Friends and Worlds. On the Ship, By the Lake and Brick House appear in the same order as in the interactive demo.

The left side shows a Unity re-creation and the right side shows the VRCQ simulator. All account details are fictional. The recording does not sign in to VRChat or send invitations.

Prepare the photo project and stills as described below. Install FFmpeg with `libx264`. The gimmick scenes use the 28-second silent clip `local/promo/lastnote_Lapwing_silent.mp4` from the neighboring `lastnote` repository. Set `LASTNOTE_MOVIE` to use a different path.

```sh
mise run booth:scene /mnt/c/path/to/unity-project
mise run booth:video
```

1. `booth:scene` copies `BoothFilm.cs` and `BoothShots.cs` into the photo project, renders the avatar and collects the frames in `build/work/film/world/`.
2. `booth:video` records the app controls, adds captions and chapters, and writes `build/work/film/VRCQ-demo.mp4`. This is a silent 1920 × 1080 video at 30 fps with Japanese captions.

In `design/booth/`, change the order, duration and captions in `scenes.mjs`, the actions in `record.mjs` and the layout in `film-art.mjs`. After recording once, run `mise run booth:video --reuse-ui` to update the captions using the existing app footage.

## Make the trailer

The trailer follows the VRCQ sidebar. It pairs footage from Café Floréal with the VRCQ window. For live shots, record both at once. In sections marked 操作例, the full window on the right and the detail on the left come from the same frame of the local preview. The lastnote demonstration combines a Unity recording with the VRCQ preview. Account data is fictional. No invitations are sent.

Keep `takes/` and `audio/` under `build/work/promo-live/`. Both are outside Git. Copy them together to render from a fresh checkout. The edit in `design/booth/promo-shots.mjs` lists each page, its duration in beats and the areas to enlarge for each example. The export uses the page names for MP4 chapters.

1. Record VRChat's Spout output at 1920 × 1080 and the VRCQ window at its native size, both at 30 fps. Hide nameplates. For the chat shot, include the in-game UI and keep the camera controls outside the crop. Turn the UI off for the other shots.
2. In each shot folder, put the JPEGs in `world/` and `ui/`. Name each file with its capture time in Unix milliseconds and the `.jpg` extension. The opening and closing shots need only `world/`. Save the photo taken in VRChat as `camera/photo.png`.
3. Add `take.json` to each folder. Set `start` to the first frame's Unix time in milliseconds. For shots with a window, include its `width` and `height` in CSS pixels. The optional `clip` array gives the left edge, top edge, width and height of the crop. Omitted dimensions extend to the window edge.
4. In the same file, store `pointer` samples as `[ms, x, y, down]` and `sounds` as `[kind, ms]`. Times are relative to `start`, coordinates are relative to the uncropped window and `down` is a boolean. Use `click` for button presses and `key` for typing. In the camera shot, adjust zoom with the penultimate press. A ring marks the moment the slider is released. The last click triggers the shutter effect.
5. For an example, save a JPEG in `ui/` at each change of state. In `take.json`, list the frame times in milliseconds under `events`, starting at zero. Use those numbers as filenames, such as `0.jpg` and `850.jpg`. Omit `start` for these examples. The first frame of the credits in `cafe/world/` provides a still backdrop.
6. For each example, set `details` in `promo-shots.mjs` to a list of entries in the form `[event index, label, left, top, width, height]`. Index the `events` array from zero. Use CSS pixels relative to the cropped window. Switch the detail when the result appears. After recording, check both views immediately before and after each event.
7. For lastnote, use the preview events for `deck/ui/` and the 30 fps Unity recording `Bloom0_silver.mp4` for `deck/world/`. Number the JPEGs from `0.jpg`. The stem first appears in `10.jpg`. In `promo-ui.mjs`, align that frame with the one immediately after 一輪 turns on. Check this cue again if you replace the recording.

The audio sources are [Bright Side Street](https://wsos.app/music/bright-side-street), [Interface Sounds](https://github.com/Calinou/kenney-interface-sounds/blob/master/LICENSE.txt), [Camera Shutter](https://freesound.org/people/phatcorns/sounds/250105/). All three use CC0 1.0. In `audio/`, keep the original `bright-side-street.m4a`, the Kenney WAV files used in `promo-score.mjs` and the camera recording as `shutter.mp3`. When changing the soundtrack, check the tempo, loop points and end credits in `promo-page.js`.

With the Playwright browser, Noto Sans CJK JP and FFmpeg with `libx264` installed, run the following command.

```sh
mise run booth:promo
```

The result is `build/booth/VRCQ-promo.mp4` at 1920 × 1080 and 30 fps. Use `--stills=60,900` to inspect individual frames in `build/work/promo-live/stills/`. If the export stops and the edit and source files are unchanged, use `--resume` to reuse finished five-second segments. After a full render, `--music` remixes the sound using the existing video. In `design/booth/`, edit synchronization in `promo-ui.mjs`, layout and captions in `promo-page.js`, and sound in `promo-score.mjs`.

## Export for YouTube

Run `mise run build:youtube` with the same `takes/` and `audio/` as the trailer. The build writes four files under `build/youtube/`.

| File | Contents |
| --- | --- |
| `VRCQ-YouTube.mp4` | 1920 × 1080 video at 30 fps with stereo sound |
| `VRCQ-thumbnail.jpg` | 3840 × 2160 video thumbnail |
| `title.txt` | Video title |
| `description.txt` | Demo link, eight chapter timestamps, requirements and credits |

Run `mise run build:youtube --thumbnail` to refresh the cover, title and description without re-encoding the video. After an interrupted render, use `mise run build:youtube --resume` if both footage and edit are unchanged. The chapter list in `design/booth/youtube.mjs` groups short scenes to give each chapter at least ten seconds. The build runs locally without uploading anything.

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
