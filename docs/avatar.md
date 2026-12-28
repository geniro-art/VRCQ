The **Avatar** page has the basic controls that work with every avatar, whether or not it supports VRCQ.

![The Avatar page with movement, hands, AFK, height and chat](images/ui/avatar.webp)

## Movement and hands

Body controls are in the middle, with the left and right hands on either side.

| Button | Behavior |
| --- | --- |
| Forward, Back, Left, Right | Move while held |
| Turn left, Turn right | Turn the view while held |
| Snap left, Snap right | Turn by a fixed angle in VR |
| Jump, Run | The same as in the game |
| Grab, Use, Drop | Act on that hand. Mainly for VR |
| Quick menu | Opens the Quick Menu |
| Sit / stand (VR) | Switches your play posture in VR. It does not sit on a chair in a world |

### Microphone

Depending on your VRChat settings, click to toggle the microphone or hold the button to talk. The mute state appears once VRChat reports it.

## AFK and Safe Mode

- **AFK** switches your away state. It lights up when VRChat is actually AFK.
- **Enable Safe Mode** turns on VRChat's Safe Mode. VRCQ cannot see its state or turn it off. Use the Quick Menu for that.

## Avatar height

Use the slider or the number to set your eye height in metres. The button at the end restores your original height. The world decides the allowed range.

## Chat

1. Type a message of up to 144 characters.
2. Select **Send now** or press `Ctrl` + `Enter` to show it to people around you.

**Send draft** opens VRChat's own text box with the message filled in, so you can check it in the game before sending.

- While **Sync typing** is on, others see that you are typing. It stops two seconds after your last key. The text itself is not sent until you send it.
- **Sound** plays the notification sound with your message.
- Leave at least 1.5 seconds between messages.

## Axes, eyes & trackers

Open **Axes, eyes & trackers** at the bottom for fine control. It is useful for posing and for testing.

| Group | Controls |
| --- | --- |
| Axes | Movement, view, and the position and rotation of held items |
| Eyes | Gaze direction, gaze target and blinking |
| Trackers | Position and rotation of the head and trackers 1–8 |

### Use the compass

Select the four-way arrows in a heading to show round compasses.

- **Axes** move in the direction you press. The farther from the center, the stronger. They stop when you let go.
- **Eyes** and **Trackers** move one step per click, or continuously as you drag.
- The eyes stay where you set them. The ↺ button beside **Eyes** looks straight ahead with open eyes, and about 10 seconds later VRChat moves them by itself again. Pausing or changing avatars does the same.
- The ↺ button beside **Trackers** clears the values. VRChat drops the trackers about 10 seconds after the last movement. In numeric input, **Axes** has the same button.
- Under **Blink**, select **Both** to move both eyes with one compass. The **Set distance** slider starts at 1 m. Drag it to change how far away the target is, or use the arrow keys for 1 cm steps. Clear the checkbox to send only the angles.
- Select **Each eye** to show two compasses side by side. The left compass moves only the left eye and the right compass moves only the right eye.
- Once you set a gaze, switching modes restores the last gaze you sent in the selected mode. A mode you haven't used yet starts straight ahead. **Blink** keeps its value across modes.
- A nearly straight drag keeps the other axis unchanged.
- The current values are below the compass. Drag a number sideways to change only that axis.
- Hold `Shift` for one-tenth of the speed.

Point at the rotation compass of a tracker to see X in red, Y in green and Z in blue. Left and right change yaw, up and down change pitch, and the third number changes roll.

### Type numbers

Select **123** in a heading to switch to number fields. Enter the values separated by commas and select **Send**. Positions are in metres and angles in degrees.

In **Eyes**, both modes accept angles and vectors. Switching modes keeps your draft values. Select **Send** to apply them.

```callouth Before you move trackers
The head tracker is the reference that aligns the others. If your body tracking looks wrong afterwards, calibrate again in VRChat.
```

## Pose

Open **Avatar → Pose** to start offline with a mannequin. When connected, the editor shows the avatar name and eye height if VRChat reports them. The editor scales position readouts to the reported eye height. The mannequin uses standard proportions until it receives measurements from Runtime Pose.

1. Choose a preset and drag a hand or foot. The elbows and knees follow. Scroll during a drag or hold Shift and drag vertically to change depth.
2. Turn on **Mirror edits** to match the opposite side. With **Pin feet** on, the feet stay in place as you move the hips, within reach of the legs.
3. Select a hand to bend the wrist, curl individual fingers or spread them. You can use the joint list to select overlapping joints.
4. Drag empty space to orbit, right-drag to pan and scroll to zoom. **Fit body** brings the whole model back into view.

### Animate and save

Use ◇ to set the first keyframe. Move forward in time, change the pose and press ◇ again. Play to interpolate between keyframes. Setting a keyframe at the same time replaces it. A clip can have up to 60 keyframes over 60 seconds.

**Save pose** writes the current pose and keyframes to `Exports`. Use **Open pose** to load a `.pose.json` file. The file excludes calibration and output settings.

### Send to VRChat

Choose an output under **Send to VRChat** and select **Start sending**. Live edits and playback reach the selected output. You can switch to Camera while holding a pose. Select **Stop sending** to finish.

| Output | Setup and behavior |
| --- | --- |
| OSC trackers | Use VR mode. No avatar rebuild is needed. Enter your real height, start sending the T-pose and calibrate FBT in VRChat. Three trackers cover hips and feet. Four adds the chest, six adds knees and eight adds elbows. This excludes the head, wrists and fingers. |
| Body and fingers (local) | Use an avatar prepared as described below. Pose parameters stay local to you. Humanoid limits and body proportions can change the result. |
| Existing emote | Requires a writable integer `VRCEmote`. Send a number from 1 to 8 to trigger an existing animation. This ignores the editor pose. |

### Prepare body and finger control

1. In **VRCQ for Unity**, select the Humanoid avatar and open **Geniro → VRCQ → Runtime Pose**.
2. Enable **Runtime Pose • Local only**. This option is off by default. Save the scene and use the SDK to build for Windows. Try **Build & Test** before uploading.
3. Enable OSC in VRChat and wear the avatar. Select **Body and fingers (local)** in VRCQ. The editor checks the receiver before enabling **Start sending**.

The option uses the existing package and NDMF build process. It adds an Action layer and 101 unsaved, local expression parameters to the build copy. A few additional local parameter names carry joint positions, arm axes and balance measurements. They use no network sync bits. The original controller and parameter assets stay unchanged.

**Avatar calibrated** means VRCQ read a complete set of measurements for this avatar via OSCQuery. These are reference measurements taken at build time. The in-game scale updates independently. Changing avatars discards the previous measurements. VRCQ does not read game assets or retrieve the final position of every bone after VRChat applies IK.

Animation takes over body tracking while the receiver is active. Tracking resumes when you stop sending or after roughly 2.5 seconds without a heartbeat. Test other animations that also change tracking. To remove this option, turn it off and rebuild the avatar.
