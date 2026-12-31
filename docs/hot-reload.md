Hot reload asks VRChat to reload the avatar you are wearing when a new Windows build becomes available. It works without VRCQ for Unity.

## Reload automatically

1. [Connect over OSC](connect.md) and [link your VRChat account](account.md).
2. In **Avatar** → **[Wardrobe](wardrobe.md)**, select **Hot reload** above the avatar list. The switch in **Connect** controls the same setting.
3. Upload a new Windows build of the same avatar as usual. An Android-only update does nothing.

VRCQ checks for a new build a few seconds after VRChat sends a notification. If the build is not visible yet, VRCQ checks up to three more times over the next minute. When notifications are unavailable, it checks about every 60 seconds.

After requesting a reload, VRCQ waits for VRChat to report the same avatar ID over OSC. If there is no reply within 30 seconds, VRCQ checks which avatar you are wearing and retries once. Changing avatars, pausing or disconnecting cancels the retry.

Turning off Hot reload stops the checks and keeps your account linked.

## Reload by hand

Press **Reload** to request a reload of your current avatar. You do not need a linked account.

## Status messages

| Message | Meaning |
| --- | --- |
| Listening | Waiting for word from VRChat |
| Polling | Checking at regular intervals |
| Waiting for avatar | Your current avatar is not known yet |
| Waiting for Windows build | VRChat is still processing the upload |
| Reload requested | Waiting for VRChat to report the avatar ID |
| Could not confirm avatar | VRCQ could not verify which avatar you are wearing |
| Could not confirm reload | VRCQ received no matching reply and stopped retrying this build |

## If nothing changes

The OSC reply identifies the avatar. It does not tell VRCQ which build VRChat loaded. If the avatar still looks the same, press **Reload** or change to another avatar in the game and back.

Build & Test avatars are not included, because they are never uploaded to VRChat.
