When you upload an avatar again from Unity, Hot reload switches you to the new build without changing avatars. It suits people who tweak and upload many times.

## Reload automatically

1. [Link](account.md) your VRChat account.
2. Turn on **Hot reload** in **Connect** at the bottom left.
3. Upload from Unity as usual.

When VRCQ sees a new Windows build of the avatar you are wearing, it asks VRChat to reload it. An Android-only update does nothing.

It takes a few seconds if VRChat's notification arrives. Without notifications, VRCQ checks about every 60 seconds.

Turning it off stops the checks and keeps your account linked.

## Reload by hand

**Reload** reloads your current avatar. You do not need a linked account.

## Status messages

| Message | Meaning |
| --- | --- |
| Listening | Waiting for word from VRChat |
| Polling | Checking at regular intervals |
| Waiting for avatar | Your current avatar is not known yet |
| Waiting for Windows build | VRChat is still processing the upload |
| Reload requested | VRChat has been asked |
| Could not confirm avatar | VRCQ could not tell whether it changed |

## If nothing changes

VRChat does not tell VRCQ when a reload is finished. If your avatar looks the same, change to another avatar in the game and back.

Build & Test avatars are not included, because they are never uploaded to VRChat.
