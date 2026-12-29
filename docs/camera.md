Watch VRChat's camera, adjust it and take photos without holding it in the game.

![The Camera page with the preview and shutter at the top and settings below](images/ui/camera.webp)

## Take a photo

1. Open **Camera** from VRChat's Quick Menu.
2. Open **Camera** in VRCQ.
3. If there is no picture, select **Start stream** or **Turn on Spout** in the middle.
4. Select **Take photo** on the right.

Photos are saved in the same place as your other VRChat photos.

Set **Timer** to 1–10 seconds to delay the shot, and select **Cancel** to stop it. **Zoom** and **Exposure** are there too.

## Move the camera

1. Click the preview.
2. When **Controlling** appears, move with `W` `A` `S` `D` and look with the mouse.
3. Press `Esc` or click again to stop.

Switching pages or windows also stops it. VRCQ turns on VRChat's Flying mode when you start, and turns it off when you stop. If it was already on, it stays on.

Change the speed with **Fly speed** and **Turn speed** under **Motion and tracking**. You cannot move the camera while a dolly or a shot plan is playing.

### Use the handles

The handles under **Position and angle** move the camera without Flying mode. Hold one and drag: the farther you push, the faster it goes. Let go to stop. Hold `Shift` to go slower. The arrow keys also work while a handle is selected.

| Handle | Sideways | Up and down |
| --- | --- | --- |
| Move | Left and right | Forward and back |
| Aim | Turn | Tilt |
| Height and roll | Roll | Height |

The **Sensitivity** bar under each handle sets its speed, from 10% to 200%. ↺ returns it to 100%.

If the handles are dimmed, move the camera a little in the game. VRCQ cannot tell where the camera is until VRChat reports a movement. **Aim** is also off while **Look at me** is on.

## Choose a mode

The modes are Off, Photo, Stream, Emoji, Multilayer, Print and Drone. VRChat decides which ones you can use.

**Close camera** turns the camera off. VRCQ cannot open the camera. Start it in the game, from VRChat's Quick Menu or from **Tools → Camera** in the Action Menu (`R`). You can choose a mode only while the camera is open.

While the camera is open in the game, VRChat may ignore movement and view from the **Pose** page. Close the camera to move your avatar.

## Fine-tune the picture

Scroll down for more settings. Only those that VRChat accepts are shown.

| Group | Main settings |
| --- | --- |
| Visibility and audio | Yourself, other players, environment, green screen, UI, sound from the camera's position |
| Lens and color | Focal distance, aperture, focus overlay, hue, saturation, lightness |
| Motion and tracking | Smoothing, tracking offset, roll and pitch leveling, flying, speeds |
| Capture options | Landscape, trigger to shoot, fling to close |

The ↺ button beside a slider returns it to VRChat's default.

Below the mode buttons you can also make the camera look at you, or lock it against being grabbed.

### Use a green screen

Turning on the green screen first hides the environment. Select it again to bring the world back. Hue, saturation and lightness under **Lens and color** set the background color.

If the picture does not change, open the camera's own panel in VRChat and try again.

## Send the picture to other apps

VRChat shares the camera picture with other apps, such as OBS, through Spout.

- **Spout ON / OFF** switches only the output and leaves the camera open.
- **Settings → General → Stream output** is the same setting. It starts on and is applied once, when VRCQ first connects to VRChat. After that, a change made in the game stays.

## Change the resolution

The **Resolution** heading reads like `Spout 1920×1080 → 640×360`: what arrives from VRChat, then what VRCQ displays.

| To change | Go to |
| --- | --- |
| The view in VRCQ | **Resolution → Preview**. Long side 640–1920, 5–30 fps |
| The picture other apps receive | Stream Resolution on the VRChat camera |

The preview starts at 640 pixels and 10 fps. Larger settings use more of your PC. They do not affect photo resolution.

## If there is no picture

1. Check for **Spout ON**.
2. Reopen the camera from VRChat's Quick Menu.
3. Make sure VRChat and VRCQ use the same graphics card. On a laptop, match them in Windows under Settings → System → Display → Graphics.

The preview has no sound, and VRCQ never saves the video.

## Moving shots

To run a camera path and a performance on a schedule, use a [shot plan](shots.md).
