## 2026-12-28 — 3D previews of avatars from VRChat Cloud

**Out of scope for now.** We considered letting people rotate and zoom an avatar in VRCQ as they can in VRChat's avatar menu. This would cover their own uploads and public avatars they are wearing. We are deferring the feature even for the uploader's own avatars and even if VRCQ keeps no copy on disk.

### Why we deferred it

- **Access.** VRChat describes [client checks for avatar downloads](https://ask.vrchat.com/t/developer-update-25-july-2024/25764). The [community API reference](https://vrchat.community/reference/get-own-avatar) shows metadata for the current avatar. An asset URL alone does not establish permission or guarantee that an external app can fetch the model.
- **Usage rights.** Under the [VRChat Terms of Service](https://hello.vrchat.com/legal) (§§8.1, 8.3, 12 and 13.2), making an avatar public or wearing it grants no general right to copy it outside VRChat. Creators retain their rights in their work. We could not confirm that VRChat permits an external viewer to fetch an uploader's own bundle. The rules on access controls still apply. We did not attempt a download.
- **Rendering.** [PreviewMode](https://creators.vrchat.com/avatars/animator-parameters/preview-mode/) tells an avatar when VRChat is previewing it. We found no official interface for embedding that viewer. Rendering the [Unity AssetBundle](https://creators.vrchat.com/avatars/avatar-size-limits/) in VRCQ would add work to reproduce materials, shaders and animations.

### What stays in place

Wardrobe shows thumbnails. Camera shows the live [Spout feed](https://docs.vrchat.com/docs/vrchat-202433) while VRChat is running. Pose uses the doll or sticks. These features do not require VRCQ to fetch the avatar model.

Revisit if VRChat offers a supported external preview or clarifies access for uploaders. If local previews become a priority, a separate option is to generate a preview from the creator's licensed Unity source at [build time](https://creators.vrchat.com/sdk/public-sdk-api/) and associate it with the avatar ID. This option is also deferred.
