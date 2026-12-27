A shot plan plays camera moves and avatar actions at exact times. "Push in on the face over three seconds and smile at two" comes out the same every time.

```callouth What you need
Camera moves use VRChat's Camera Dolly, which requires VRC+. A plan with only avatar actions works without it.
```

## Prepare a plan

A plan is a text file in JSON. There are two ways to make one.

- Write one, or edit the [example](https://github.com/geniro-art/VRCQ/blob/main/examples/Studio/portrait.json). See [Shot plan JSON](Studio.md).
- Ask an AI client connected through [MCP](MCP.md).

## Shoot

1. In VRChat's dolly settings, choose time-based playback and turn looping off.
2. Export any dolly path you want to keep. Running a plan replaces the current one.
3. On VRCQ's **Camera** page, scroll to **Shot plan**, select **Open JSON** and choose the file.
4. Select **Review** to see the camera moves and actions.
5. Set the dolly's **Capture** to **None** in VRChat, then select **Rehearse**.
6. When you are happy with it, choose a recording mode and play it.

A rehearsal really moves the camera and your avatar. People around you can see it.

### Recording modes

| Choice | What VRCQ does | Set in VRChat |
| --- | --- | --- |
| No recording | Plays the movement | **Capture** to **None** |
| Dolly Video | VRChat records during playback | **Capture** to **Video**, and choose the audio |

If Capture is still set to Video, VRChat records even when you choose No recording. **Always check VRChat before you play.** VRCQ cannot see the Capture setting or whether a video was saved.

VRChat records up to 60 seconds. For longer shots, choose No recording and capture with OBS or similar.

## Schedule a shot

Enter a **Start time (local)** and select **Schedule**. The shot runs once at that time. Keep VRCQ and VRChat open. If the PC sleeps and the start is more than one second late, the shot is cancelled.

## Stop partway

Progress and **Stop** appear to the right of the picture. A shot also stops by itself when:

- you change avatars
- the connection drops or OSC is turned off
- you change VRCQ's settings
- an action runs more than 0.25 seconds late

VRCQ then releases what it was holding and restores the switches and values it changed. It can only restore values that VRChat had reported beforehand. Distance walked, the direction you face and the dolly path are not restored.

## Run a dolly by hand

**VRChat · Camera Dolly** plays and stops a dolly you made in VRChat, without a plan. You can also set the capture rate, the duration and whether paths stay visible.
