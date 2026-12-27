Use VRChat's round Expression Menu as a list. Items buried several levels deep are one click away.

![The Expression Menu page with expressions and outfits in a tree](images/ui/expressions.webp)

## Prepare the avatar

Build your avatar in a project that has [VRCQ for Unity](unity.md). The menu travels inside the avatar, so after you upload it, it also works with VRCQ on other PCs.

"To use this menu, build your avatar with VRCQ for Unity" means this has not been done yet.

Leave **Settings → Advanced → Send port** empty (Auto).

## Use the menu

- Select a folder to open it.
- The arrow at the end of a folder cycles through **One level**, **Expand all** and **Collapse**.
- Toggles switch when you select them, and a mark shows the active one.
- Radial items are sliders. Two-axis and four-axis puppets become one slider per axis. The ↺ button returns a slider to its value when the avatar loaded.

Icons come from your avatar's menu. When an item has no image, VRCQ picks one that suits its name or type.

## If you cannot select an item

| State | Reason |
| --- | --- |
| Dimmed | The avatar does not allow that value to change |
| Shared with a gimmick | Use it from [Gimmicks](gimmicks.md) |
| **Use in VRChat** | It cannot be used from outside the game |

Height in **Quick Actions** follows the world's rules.

## Move ShapeKeys

With some preparation, VRCQ can also move ShapeKeys that are not in your menu. This is handy for small expression changes and photos.

1. In Unity, open **Geniro → VRCQ → Runtime ShapeKey**.
2. Choose the keys. Only you see **Local** keys. Others also see **Global** ones.
3. Build the avatar again.

Each mesh gets a folder with sliders from 0 to 100%. Narrow a long list with **Find a ShapeKey**. **Reset to default** returns to the value at build time.
