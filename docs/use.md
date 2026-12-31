Open **Avatar** or **Settings** with the arrow beside its name. **Communication**, **Camera**, **User**, **Friends** and **Worlds** sit directly in the sidebar. See the [feature gallery](https://vrcq.dev/#features) for examples.

![VRCQ with the page list on the left and Communication open](images/ui/avatar.webp)

## The page list

| Page | What it does | Needs |
| --- | --- | --- |
| [Expression](expressions.md) | Use the avatar's Expression Menu | An avatar built with VRCQ for Unity |
| [Pose](avatar.md) | Adjust poses and play [animations](motion.md) | Edit offline. To apply poses in VRChat, use a supported avatar or OSC trackers in VR. |
| [ShapeKey](expressions.md) | Adjust individual ShapeKeys | An avatar built with Runtime ShapeKey |
| [Object](expressions.md) | Turn clothes and props on and off | An avatar built with Runtime Object |
| [Gimmicks](gimmicks.md) | Controls for each product | A supported avatar |
| [Wardrobe](wardrobe.md) | Change avatars | A linked account and OSC |
| [VR](avatar.md) | Hands and trackers | VR mode |
| [Parameters](parameters.md) | Read avatar values, add controls | Nothing extra |
| [Communication](avatar.md) | Microphone, AFK, Safe Mode and chat | Nothing extra |
| [Camera](camera.md) | Photos and [shot plans](shots.md) | Open the camera in VRChat. Use Spout for preview |
| [User](account.md) | Profile and status | A linked account |
| [Friends](friends.md) | Notifications, invites | A linked account |
| [Worlds](worlds.md) | Open instances | A linked account |
| [Settings](settings.md) | General, [Appearance](appearance.md) and Advanced | Nothing extra |

**Connect** opens a panel at the bottom left. Use it to [link your account](account.md) or [reload an avatar](hot-reload.md). The name below it switches [launch profiles](profiles.md). The [chain](connect.md) controls OSC independently of your account.

You can edit poses and change settings offline. User, Friends and Worlds work with a linked account even when VRChat is closed. Wardrobe also needs VRChat running because VRCQ sends the avatar change over OSC.

## Open a page in its own window

For a portrait, open **Camera** in the main window. Select the arrow to the right of **Pose** to put the editor beside it. You can also open **Expression** and **ShapeKey** in their own windows. Each button stays lit while its window is open. Select it again to bring the page back.

- The name of an open page brings its window forward.
- If you change the size, VRCQ keeps yours. Double-click the title bar to fit the content again.
- Each window has its own pin to stay on top.

VRCQ restores the open windows and their positions at the next start. Expand the sidebar to see the window buttons. In 0.0.18, tick the box beside a page to show it alongside the current one instead.

## Resize the list

- The button above the list collapses it to icons.
- Drag its right edge to change the width. Double-click the edge to reset it.

## Move and resize windows

- Drag the title bar to move the main window or a separate page. Drag any edge to change the width or height, or a corner to change both. Restore a maximized window first.
- The pin beside Minimize keeps VRCQ on top. Select it again to unpin. It starts off every time.
- `Ctrl` + `Shift` + `Q` switches between VRChat and VRCQ. You can change it under [Keys and mouse](keys.md).

Closing a separate page returns it to the sidebar. To exit VRCQ, close the main window.

## Stop everything quickly

Select the [chain](connect.md) at the bottom left to turn it off. VRCQ releases anything it is holding and stops sending to VRChat.
