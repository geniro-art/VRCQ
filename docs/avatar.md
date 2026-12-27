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
