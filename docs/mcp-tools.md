VRCQ has one MCP tool per action. Which ones exist depends on VRChat and your current avatar. Use `tools/list` for the live list and argument types.

VRCQ sends `notifications/tools/list_changed` when the list changes. If your client still shows the old list after an avatar change, reconnect it.

## Shared rules

| Argument | Meaning |
| --- | --- |
| `duration_ms` | How long to hold. A whole number from 0 to 5000, 200 if omitted |
| `value` | The value to send. Each tool defines its type and range |

- A `duration_ms` of 0 releases at once. An axis also stops at a `value` of 0.
- Different inputs can overlap.
- Input from the window or keys has priority over MCP.
- `sent` means that VRCQ sent the OSC message. Use `vrc_state` to see whether the game applied it.

## State and stop

| Tool | Action |
| --- | --- |
| `vrc_state` | Returns the state. `prefix` filters parameters |
| `vrc_stop` | Stops the shot plan, the dolly and inputs held by MCP |

## Movement and view

| Tool | Action |
| --- | --- |
| `vrc_vertical` | Forward (+) or back (−) |
| `vrc_horizontal` | Right (+) or left (−) |
| `vrc_look_horizontal` | Turn right (+) or left (−) |
| `vrc_look_vertical` | Look up (+) or down (−) |
| `vrc_move_forward`, `_backward`, `_left`, `_right` | Movement buttons |
| `vrc_look_left`, `_right`, `_up`, `_down` | View buttons |
| `vrc_comfort_left`, `_right` | Snap turns in VR |
| `vrc_jump`, `vrc_run` | Jump, run |

An axis `value` runs from −1 to 1. It sets the strength and time of an input. The resulting angle depends on VRChat's sensitivity and VR mode. While the camera is open in the game, VRChat may ignore movement, view and jump. `vrc_camera_mode` cannot open a closed camera.

## Hands and held items

| Tool | Action |
| --- | --- |
| `vrc_grab_left`, `vrc_grab_right` | Grab |
| `vrc_use_left`, `vrc_use_right` | Use |
| `vrc_drop_left`, `vrc_drop_right` | Drop |
| `vrc_use_axis_right`, `vrc_grab_axis_right` | Right-hand input by strength |
| `vrc_move_hold_fb` | Move a held item forward or back |
| `vrc_spin_hold_cw_ccw`, `_ud`, `_lr` | Rotate a held item |

Hand controls work mainly in VR mode.

## Body, eyes and trackers

| Tool | Arguments |
| --- | --- |
| `vrc_eye_height` | `metres`, 0.1–100 |
| `vrc_eye_center_pitch_yaw` | `pitch`, `yaw` in degrees |
| `vrc_eye_center_pitch_yaw_dist` | `pitch`, `yaw`, `distance` |
| `vrc_eye_center_vec`, `vrc_eye_center_vec_full` | `x`, `y`, `z` |
| `vrc_eye_left_right_pitch_yaw` | `left_pitch`, `left_yaw`, `right_pitch`, `right_yaw` |
| `vrc_eye_left_right_vec` | Six values, `left_x` to `right_z` |
| `vrc_eyes_closed_amount` | `value`, 0–1 |
| `vrc_tracker_head_position`, `_rotation` | `x`, `y`, `z` in metres or degrees |
| `vrc_tracker_1_position` to `vrc_tracker_8_rotation` | The same |

`pitch` is positive downward and `yaw` is positive to the right. The head tracker is the alignment reference.

## Poses

Use `pose_preview` offline to solve a pose without sending OSC or changing the panel draft. Set `info` to true for the current skeleton and limits. `vrc_state.pose.calibrated` indicates that VRCQ has received measurements from Runtime Pose. Targets and returned positions use the reference skeleton. Multiply positions by `vrc_state.pose.scale` to get the dimensions shown in the editor. Start with `preset` set to `rest`, `wave`, `reach`, `sit` or `t`. Supply a `part` and an XYZ `target` in metres for a hand, foot, elbow, knee or hips. Positive X is the wearer's right, Y is up and Z is forward. A missing part defaults to the right hand.

Use `edit` to override triples of angles in degrees, `offset` in centimetres or finger values in percent. For each side, `Fingers` sets thumb, index and middle. `Grip` sets ring, little and spread. Fingers go from -20 (bent back) to 100 (curled), and spread from -30 to 100. Enable `mirror` for both sides or `pin` to keep the feet in place while adjusting hips.

Read `vrc_state.pose` before calling `pose_send`. Include the current `generation`, `mode` and the pose arguments. The hold lasts `duration_ms` (100–60000, default 3000). `vrc_stop` releases an MCP pose early. A pose started on the panel remains under panel control.

- `trackers` requires VR and FBT calibration. Set `height` to your real height in metres and `count` to 3, 4, 6 or 8. This excludes the head, wrists and fingers.
- `avatar` requires the [pose receiver](avatar.md). Enable Runtime Pose in VRCQ for Unity and rebuild the avatar for Windows. This controls the body and fingers. `vrc_state.pose.shared` is true when the avatar was built with Global, so everyone sees the pose.

## Menus, voice and chat

| Tool | Action |
| --- | --- |
| `vrc_quick_menu_toggle_left`, `_right` | Opens or closes the Quick Menu |
| `vrc_toggle_sit_stand` | Switches seated and standing play in VR |
| `vrc_afk_toggle` | Switches AFK |
| `vrc_panic_button` | Turns on Safe Mode |
| `vrc_voice` | Uses the microphone. This can unmute you |
| `vrc_chat_draft` | Opens the text box with a draft. `text` |
| `vrc_chat_send` | **Sends right away.** `text`, and optionally `sound` |
| `vrc_chat_typing` | Shows that you are typing |

A message is 1–144 UTF-16 code units. Drafts and messages together are limited to one every 1.5 seconds.

## Avatar controls

Tools starting with `av_` come from your current avatar.

- Controls from Gimmicks. For an integer control, the held action and the single actions become separate tools.
- Parameters that OSCQuery reports as writable.

The last 12 characters are an identifier made from the address and definition. They differ between avatars, so fetch the names again after a change. The description has the original name and OSC address.

| Type | Example arguments |
| --- | --- |
| Switch | `{"value":true}` |
| Number | `{"value":0.5}` |
| Hold | `{"duration_ms":500}` |
| Single action | `{}` |

`vrc_change_avatar` changes to the avatar whose `id` starts with `avtr_`.

## Camera

Only what VRChat allows through OSCQuery appears. **Send port** must be on Auto.

| Tool | Range |
| --- | --- |
| `vrc_camera_mode` | 0 off, 1 photo, 2 stream, 3 emoji, 4 multilayer, 5 print, 6 drone |
| `vrc_camera_capture`, `_capture_delayed`, `_close` | No arguments |
| `vrc_camera_zoom` | 20–150 |
| `vrc_camera_exposure` | −10–4 |
| `vrc_camera_focal_distance` | 0–10 |
| `vrc_camera_aperture` | 1.4–32 |
| `vrc_camera_hue` | 0–360 |
| `vrc_camera_saturation` | 0–100 |
| `vrc_camera_lightness` | 0–50 |
| `vrc_camera_look_at_me_x_offset`, `_y_offset` | −25–25 |
| `vrc_camera_fly_speed` | 0.1–15 |
| `vrc_camera_turn_speed` | 0.1–5 |
| `vrc_camera_smoothing_strength` | 0.1–10 |
| `vrc_camera_photo_rate` | 0.1–2 |
| `vrc_camera_duration` | 0.1–60 seconds |

These take `{"value":true}` or `{"value":false}`:

- Visibility: `local_player`, `remote_player`, `environment`, `green_screen`, `show_ui_in_camera`
- Output and audio: `streaming`, `audio_from_camera`
- Motion: `look_at_me`, `lock`, `smooth_movement`, `auto_level_pitch`, `auto_level_roll`, `flying`, `roll_while_flying`
- Capture: `orientation_is_landscape`, `show_focus`, `trigger_takes_photos`, `fling_to_close`, `dolly_paths_stay_visible`

Each one starts with `vrc_camera_`. Dolly playback uses `vrc_dolly_play` and `vrc_dolly_play_delayed`.

## Shot plans

| Tool | Action |
| --- | --- |
| `camera_create_path` | Returns a VRChat dolly made from camera points. Sends nothing |
| `timeline_create` | Checks a plan and returns its `id`. Replaces the previous plan. Sends nothing |
| `timeline_set_recording` | Changes the recording mode and returns a new `id` |
| `timeline_preview` | Returns the plan. Moves things only with `"live":true` |
| `timeline_play` | Runs it now |
| `timeline_schedule` | Runs it once at `start_at` |
| `timeline_status` | Returns the state, elapsed time and errors |
| `timeline_stop` | Cancels a scheduled or running shot |

See [Shot plan JSON](Studio.md) for the format.

## What tools cannot do

For safety, there are no tools to:

- send to an arbitrary OSC address
- press keys or move the mouse in Windows
- read or write arbitrary files
- get the camera picture
- use your VRChat account (friends, invites, instances)

## While gimmicks are paused

By default, opening the camera in VRChat pauses gimmicks, and calling one of their `av_` tools returns an error. Check `gimmicksPausedByCamera` in `vrc_state`. Requesting a camera mode from VRCQ, or only turning on Spout, does not pause them.
