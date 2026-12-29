The pages under **Avatar** have the basic controls that work with every avatar, whether or not it supports VRCQ.

**Communication** has the microphone, AFK, Safe Mode and chat. Movement, height and eyes are on the **Pose** page, and the hand menus on the **VR** page. Select the title of a panel to close or open it.

![The Communication page with the microphone, AFK and chat](images/ui/avatar.webp)

## Microphone

Depending on your VRChat settings, click to toggle the microphone or hold the button to talk. The mute state appears once VRChat reports it.

## AFK and Safe Mode

- **AFK** switches your away state. It lights up when VRChat is actually AFK.
- **Enable Safe Mode** turns on VRChat's Safe Mode. VRCQ cannot see its state or turn it off. Use the Quick Menu for that.

## Chat

1. Type a message of up to 144 characters.
2. Select **Send now** or press `Ctrl` + `Enter` to show it to people around you.

**Send draft** opens VRChat's own text box with the message filled in, so you can check it in the game before sending.

- While **Sync typing** is on, others see that you are typing. It stops two seconds after your last key. The text itself is not sent until you send it.
- **Sound** plays the notification sound with your message.
- Leave at least 1.5 seconds between messages.

## VR

**Avatar → VR** gathers the controls that need VRChat to run in VR mode. In desktop mode, VRChat ignores them, except for **Menu**.

![The VR page with hand controls and trackers](images/ui/vr.webp)

| Control | Behavior |
| --- | --- |
| Snap left, Snap right | Turn by a fixed angle |
| Grab / Drop | Click to grab the item highlighted by that hand. The button changes to **Drop**, and the next click lets go. The grab continues when you move to the VRChat window |
| Menu | Opens VRChat's Quick Menu on that hand |
| Use | Acts on the item highlighted by that hand |
| Sit / stand | Switches your play posture. It does not sit on a chair in a world |
| Trackers | Position and rotation of the head and trackers 1–8 |

```callouth Before you move trackers
The head tracker is the reference that aligns the others. If your body tracking looks wrong afterwards, calibrate again in VRChat.
```

## Pose

![The Pose page with a hand selected and its finger joints](images/ui/pose.webp)

Open **Avatar → Pose** to start offline with a wooden doll. The eye icon at the top right of the 3D view switches between the doll and sticks, and turns each of these on or off: the joints, the eyes, the held object, the rim that turns the view, the disc that walks, and the grid. Turning off the eyes also stops sending the gaze. VRCQ remembers your choices, and the view follows your theme, accent and effects. When connected, the editor scales position readouts to the reported eye height. The figure uses standard proportions until it receives measurements from Runtime Pose.

1. Choose a pose from the list on the left if you like, and drag a hand or foot. The elbows and knees follow. Scroll during a drag or hold Shift and drag vertically to change depth. The selected joint has colored rings around it. Drag along a ring to turn the joint that way, with `Shift` for fine control. The gray rim around the head turns the view in VRChat instead. A hand also has the object that it holds past the fingertips.
2. Choose a part under **Joint**, or select it in the 3D view. The list has a column for the left, both and the right. With **Both**, the opposite side moves the same way. Select the hips to find **Keep feet in place**. When it is on, the feet stay in place as you move the hips, within reach of the legs.
3. Select a hand to bend the wrist and move its fingers, or a foot to bend the toes. A selected hand shows the bones and joints of its fingers. Drag a joint to bend only that one, or choose a finger below its curls to set each joint and the spread. The joint list also has the eyes, and helps with overlapping joints.
4. Drag empty space to orbit, right-drag to pan and scroll to zoom. **Fit body** brings the whole model back into view. The part under the pointer lights up. The compass at the top right shows the direction. Drag it to orbit, or select an axis to look from that side.
5. **Position**, at the top of the controls, moves the whole body to the side, up or down, and forward or back. The figure on this page stays in the middle, and only the avatar in VRChat moves. ↺ returns it to the center. It stays the same in every pose and animation, and works while the VRChat camera is open. In VRChat, the viewpoint moves along once you settle on a value. This needs body and finger control and does not work with OSC trackers. To move the viewpoint on an avatar built earlier, rebuild it with the latest VRCQ for Unity.
6. The list stays to the left of the 3D view and the joint controls to the right, at any window width. Drag the line on either side of the 3D view to change their widths, or double-click it to reset.

### Walk

The disc on the floor of the 3D view walks in VRChat. Hold it and pull towards an arrow. You walk slowly near the center and faster further out, and run on the outer band with the arrows. The arrows follow the way the figure faces, also when you orbit. You can also hold `W`, `A`, `S` or `D`. The VRCQ window must have the focus. The keys do nothing while you type text. VRChat ignores movement while its camera is open. If you are sending a pose through body and finger control, the avatar moves normally as you walk and takes the pose again when you stop.

### Avatar height

Use the slider or the number to set your eye height in metres. The button at the end restores your original height. The world decides the allowed range.

### Play an animation with one click

The list to the left of the 3D view plays an animation in the editor and in VRChat with one click. Click another one to switch, or the same one again to stop. It loops until you stop it, even while the game covers VRCQ or another page is open. Editing the pose takes over from the animation.

| Group | What it plays | Avatar setup |
| --- | --- | --- |
| **Built-in** | `VRCEmote` 1–8. The names follow VRChat's standard emotes, so your avatar may play something else. | None |
| **VRCQ** | T-pose, seated, point, idle, wave, nod, shake head, bow, clap, cheer and dance | Body and finger control (below) from VRCQ for Unity |
| **Custom** | The animations you added, from the `.pose.json` files in `Exports`, newest first | Same as VRCQ |

In VR, the VRCQ and Custom groups also work over OSC trackers without that setup. VRCQ asks once for the tracker count and your height before it first sends from the list over OSC trackers. If you cancel, the list only plays in the editor until you turn on **Show in VRChat**. Trackers leave out the head, wrists and fingers, so nodding and shaking the head only show with body and finger control. Without either output, point, wave, clap, cheer and dance play the closest standard emote instead. The other entries are dimmed and play in the editor only.

### Play an animation with a key

Select the keyboard icon beside an animation and press the key you want, up to three times in a row, for example `Space` twice or `Ctrl` + `F`. Press `Esc` to stop recording, then save. To record again, select the field. You can also choose the key from the menu beside it, and set the modifiers and number of presses with the buttons below. Press the key in VRChat to play the animation.

Under **Playback**, choose whether it repeats until you press the key again, or plays a set number of times, from 1 to 99, and stops by itself. With a set number, another press starts it over. The **Built-in** emotes always play until the next press, because VRChat does not report how long they are.

- Keys need **Mouse & key bindings**. If it is off, the dialog offers to turn it on.
- VRChat receives the same key, so `Space` also makes you jump.
- If one key plays different animations for one and two presses, a single press waits 0.35 seconds.
- For OSC trackers, send a pose from VRCQ once after each start. The key then uses the same tracker count and height.

### Animate and save

Use ◇ to set the first keyframe. Move forward in time, change the pose and press ◇ again. Play to interpolate between keyframes. Setting a keyframe at the same time replaces it. A clip can have up to 60 keyframes over 60 seconds.

Select **Add** below the list and choose **New** to start from the pose on screen with an empty timeline, or **File** to add a `.pose.json` file to the list. A bar with everything for making an animation opens at the bottom. It closes when you save, or with ×.

Enter a name there and select **Save** to add the pose and its keyframes to the list. The file goes to `Exports`. Saving never replaces an existing file. The file excludes calibration and output settings.

### Send to VRChat

Until you turn on **Show in VRChat** at the top left of the 3D view, only VRCQ shows the pose. While it is on, your avatar follows the figure, including edits and animations, and the 3D view has a colored frame. A switch without a fill means that VRCQ is waiting to send. If the avatar cannot be posed, a notice at the bottom of the 3D view says what to turn on in VRCQ for Unity. It resumes after an avatar change or a reconnection, until you turn it off or close VRCQ. You can switch to Camera while holding a pose.

VRCQ picks the output: body and finger control if the avatar has it, or OSC trackers in VR. Before it first sends to trackers, it asks for the tracker count and your height. To change them later, select the sliders icon next to the switch.

| Output | Setup and behavior |
| --- | --- |
| OSC trackers | Use VR mode. No avatar rebuild is needed. Enter your real height, send the T-pose and calibrate FBT in VRChat. Three trackers cover hips and feet. Four adds the chest, six adds knees and eight adds elbows. This excludes the head, wrists and fingers. |
| Body and fingers (local or global) | Use an avatar prepared as described below. **Local** is visible only to you, **Global** to everyone. Humanoid limits and body proportions can change the result. |

### Prepare body and finger control

1. In **VRCQ for Unity** 0.0.6 or later, select the Humanoid avatar and open **Geniro → VRCQ**. Every feature of the package is in this panel.
2. Under **Runtime Pose**, set **Visible to** to **Local** or **Global**. It is off by default. Then choose what VRCQ moves: the body, head, arms, legs, toes and fingers. For Global, also choose the **Synced size**. Save the scene and use the SDK to build for Windows. Try **Build & Test** before uploading.
3. Enable OSC in VRChat and wear the avatar. Turn on **Show in VRChat** in VRCQ.

#### Local, Global and synced size

VRChat shares up to 256 bits of parameters per avatar, too few for a whole pose. Global therefore sends the pose in steps. A larger size updates faster but leaves less room for your other gimmicks. The panel shows the total for the avatar. The table is for the whole body with one bend per finger. Fewer parts update faster, and each finger joint on its own takes longer.

| Synced size | Full update (estimate) |
| --- | --- |
| 15 bit | 17 s |
| 22 bit | 9 s |
| 29 bit (default) | 6 s |
| 44 bit | 3.5 s |
| 91 bit | 2 s |
| 194 bit | 1 s |

Parts that you leave out follow your body tracking, or stand still without it. If you choose only the fingers, the rest keeps its usual motion. With one bend per finger, you still see every joint, and others receive the curl. In our desktop test, VRChat showed other players its default hand whatever the avatar sent. VRChat's own emotes did the same.

Others see the pose once every part has arrived, so it appears a little late. Changes then arrive step by step. Global suits still poses. Fast animations look rough to others, while you always see the full motion.

The option uses the existing package and NDMF build process. It adds an Action layer, or a Gesture layer for the fingers alone, and up to 102 unsaved, local expression parameters to the build copy. A few additional local parameter names carry joint positions, arm axes and balance measurements. These parameters use no synced bits. Global adds the synced size you chose. The original controller and parameter assets stay unchanged.

VRCQ reads a set of measurements for this avatar via OSCQuery. These are reference measurements taken at build time. The in-game scale updates independently. Changing avatars discards the previous measurements. VRCQ does not read game assets or retrieve the final position of every bone after VRChat applies IK.

Animation takes over body tracking while the receiver is active. Tracking resumes when you stop sending or after roughly 2.5 seconds without a heartbeat. Test other animations that also change tracking. To remove this option, turn it off and rebuild the avatar.

## View, held object & eyes

The **Pose** page also moves the eyes and the view in VRChat. Trackers have their own compasses on the [VR](#vr) page.

### Turn the view

Hold the rim around the head in the 3D view and pull the way you want to look. It tilts that way like a gyroscope, and always faces you however you orbit the figure. The view turns until you let go, faster the further you pull from the head. Hold `Shift` for one-tenth of the speed. VRChat ignores this while its camera is open.

### Move the held object

Select a hand in the 3D view. The dashed ball past the fingertips stands for the object that you hold in VRChat, in either hand.

- Drag the green ring around it to turn the object left or right, or the red one to tilt it.
- Drag the ball sideways to roll the object, or up and down to move it away or closer.
- It moves until you let go, faster the further you pull. Hold `Shift` for one-tenth of the speed.

### Move the eyes

Drag the point in front of the face to where the eyes should look, or choose **Both eyes**, **Left eye** or **Right eye** in the joint list (**Eye** under Left, Both or Right) to use the sliders.

- The eyes stay where you set them. ↺ looks straight ahead with open eyes, and about 10 seconds later VRChat moves them by itself again. Pausing or changing avatars does the same.
- With **Both eyes**, **Distance** sets how far away the target is. Clear **Set distance** to send only the angles.
- With **Left eye** or **Right eye**, each eye has its own direction and **Blink**. The avatar must be set up as described in **Move each eye separately** below.
- Both ways keep their own values. Choosing one restores the last gaze you sent with it.

### Use the compass

Select the four-way arrows beside **Trackers** to show round compasses.

- **Trackers** move one step per click, or continuously as you drag.
- The ↺ button beside **Trackers** clears the values. VRChat drops the trackers about 10 seconds after the last movement.
- A nearly straight drag keeps the other axis unchanged.
- The current values are below the compass. Drag a number sideways to change only that axis.
- Hold `Shift` for one-tenth of the speed.

Point at the rotation compass of a tracker to see X in red, Y in green and Z in blue. Left and right change yaw, up and down change pitch, and the third number changes roll.

### Type numbers

Select **123** in a heading to switch to number fields. Enter the values separated by commas and select **Send**. Positions are in metres and angles in degrees.

### Move each eye separately

**Left eye** and **Right eye** use VRChat's face tracking input. They need no headset or camera, but the avatar must support it. In the VRC Avatar Descriptor in Unity, set the following and upload the avatar again.

1. Enable **Face Tracking** and **Use All Tracking Keys**.
2. For blinking, set **Eye Look → Eyelids Type** to **Face Tracking** and map `EyeClosedLeft` and `EyeClosedRight` to blendshapes that close one eye each.
3. For gaze, set **Eye Gaze Mode** to **Face Tracking** or **Both** and map the `EyeLook…Left` and `EyeLook…Right` keys to blendshapes for each eye.

If the gaze works but the eyes do not blink separately, **Eyelids Type** is still **Blendshapes**, which has one shape for both eyes. Follow step 2.

See [VRChat's face tracking guide](https://creators.vrchat.com/avatars/face-tracking/) for details.

- After you use **Both eyes**, VRChat may keep that gaze for about 10 seconds before a single eye moves.
- While each eye moves separately, VRCQ sends zero for the mouth and the rest of the face. Don't use it together with another face tracking app.
