Open [Avatar → Pose](avatar.md) to make an animation. You can edit and save it offline. To preview your edits only in VRCQ, leave **Show in VRChat** off and use the play button on the timeline. Selecting an entry in the list can also start playback in VRChat.

## Close a hand over three seconds

![Two keyframes at 0 and 3 seconds, with the right fist selected](images/ui/motion.webp)

1. Choose **Right hand** under **Joint**, then **Add → New** below the animation list. The timeline starts with the pose on screen and no keyframes.
2. At **0.00** seconds, select **Open hand** and press ◇ **Set keyframe**.
3. Move the playhead to **3.00** seconds. Select **Fist** and press ◇ again.
4. Press **Play**. The fingers close gradually between the two keyframes. To change the result, select a keyframe, adjust the fingers and press ◇ to replace that keyframe.
5. Enter `Grip`, choose **VRMA** and select **Save**. Look for the animation under **Custom** and its file in [`%LOCALAPPDATA%\VRCQ\Exports`](files.md).

Saving creates a new file each time. Calibration and output settings stay out of the file. The × button closes the timeline without saving.

## Play an animation with one click

The list to the left of the 3D view plays an animation in the editor and in VRChat with one click. Click another one to switch, or the same one again to stop. It loops until you stop it, even while the game covers VRCQ or another page is open. Editing the pose takes over from the animation.

| Group | What it plays | Avatar setup |
| --- | --- | --- |
| **Built-in** | `VRCEmote` 1–8. The names follow VRChat's standard emotes, so your avatar may play something else. | None |
| **VRCQ** | T-pose, seated, point, idle, wave, nod, shake head, bow, clap, cheer and dance | [Body and finger control](avatar.md) from VRCQ for Unity |
| **Custom** | The 100 most recently modified motion files in `Exports`, newest first | Same as VRCQ |

If an emote stays on after you reload your avatar, look for the highlighted row under **Built-in**. In VRCQ 0.0.20 or later, click that row or use its shortcut again to stop just that emote. For example, if you assigned two presses of `Space` to **6 Backflip**, press `Space` twice again in VRChat. Body and finger sync stays on.

In VR, the VRCQ and Custom groups also work over OSC trackers without that setup. VRCQ asks once for the tracker count and your height before it first sends from the list over OSC trackers. If you cancel, the list only plays in the editor until you turn on **Show in VRChat**. Trackers leave out the head, wrists and fingers, so nodding and shaking the head only show with body and finger control. Without either output, point, wave, clap, cheer and dance play the closest standard emote instead. The other entries are dimmed and play in the editor only.

## Play an animation with a key

Select the keyboard icon beside an animation and press the key you want, up to three times in a row, for example `Space` twice or `Ctrl` + `F`. Press `Esc` to stop recording, then save. To record again, select the field. You can also choose the key from the menu beside it, and set the modifiers and number of presses with the buttons below. Press the key in VRChat to play the animation.

Under **Playback**, choose whether it repeats until you press the key again, or plays a set number of times, from 1 to 99, and stops by itself. With a set number, another press starts it over. The **Built-in** emotes always play until the next press, because VRChat does not report how long they are.

- Keys need **Mouse & key bindings**. If it is off, the dialog offers to turn it on.
- VRChat receives the same key, so `Space` also makes you jump.
- If one key plays different animations for one and two presses, a single press waits 0.35 seconds.
- For OSC trackers, send a pose from VRCQ once after each start. The key then uses the same tracker count and height.

You can assign up to 64 [shortcuts](keys.md). Reusing the same key combination and press count moves the shortcut to the new animation.

## Import and export

**Add → File** saves a VRMA copy in `Exports` and opens it for editing. To export in another format, choose the format beside the name and select **Save**. The original stays unchanged. For an animation saved in 0.0.18 or earlier, open the original `.pose.json` file here.

| Format | Save | Open | Use |
| --- | --- | --- | --- |
| `.vrma` (VRM Animation) | Yes, the default | Yes | The standard for humanoid animation. For programs that support VRM |
| `.fbx` | Yes | Yes | Most 3D programs, Unity and Mixamo |
| `.bvh` | Yes | Yes | Motion capture and 3D programs, such as Blender |
| `.anim` (Unity) | Yes | Yes | Humanoid animation clips, for emotes and gimmicks on your avatar |
| `.glb` | No | Yes | Other glTF files with a humanoid skeleton |
| `.pose.json` | No | Yes | Files from VRCQ 0.0.18 and earlier |

- A file from another program can be up to 32 MiB. VRCQ reads the first 60 seconds, reduces it to at most 500 keyframes and saves a copy as `.vrma`.
- VRCQ reads the body and fingers. It leaves out facial expressions and the gaze, and keeps joints within their limits. The hips move up to 1 m from the center.
- FBX, BVH and GLB files need usual bone names, such as those of Mixamo, Blender or VRM. FBX must be binary, not ASCII. An `.anim` file must be for Humanoid and saved as text, which is Unity's default.
- For a VRChat emote, choose **Unity**, put the file in your project's `Assets` and use it in the animator of your avatar.
- BVH stores 30 poses per second, so keyframes can shift slightly. Use `.vrma` to edit an animation again.
