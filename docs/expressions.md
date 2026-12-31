Open **Avatar → Expression** to browse the avatar's menu as a list. Use **ShapeKey** for sliders and **Object** for on/off switches you selected separately in Unity.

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

## Turn objects on and off

<img src="images/site/objects-en.webp" width="660" alt="The Object switches for Outfit and its child Bolero, with Sparkles under Global">

This needs a desktop build with **Object** and a Unity package with **Runtime Object**. The 0.0.18 desktop and 0.0.7 Unity releases do not include these two pages.

1. In Unity, open **Geniro → VRCQ** and choose the objects under **Runtime Object**. Only you see **Local** ones change. Others also see **Global** ones.
2. Build the avatar again.
3. In VRCQ, open **Avatar → Object**.

In the example, enable **Outfit** before switching on **Bolero**. A child stays hidden while its parent is off. **Find an object** keeps the parents of a match in view. Searching for a parent shows all its children.

When a switch appears in both lists, **Local** controls what you see and **Global** marked **for others** controls what other players see.

## Move ShapeKeys

<img src="images/site/shapeKeys-en.webp" width="660" alt="Bangs length and pupil size sliders grouped by mesh">

For a portrait, try adjusting the length of the bangs or the size of the pupils. The available keys depend on the avatar.

1. In Unity, open **Geniro → VRCQ**.
2. Choose the keys under **Runtime ShapeKey**. Only you see **Local** keys. Others also see **Global** ones. If your package lets you choose a key in both lists, the two sliders control your view and other players’ views independently.
3. Build the avatar again.
4. In VRCQ, open **Avatar → ShapeKey**. To use it together with **Expression**, open either one [in its own window](use.md).

The page groups sliders by **Local** and **Global**, then by mesh. Drag a slider from 0 to 100%. **Find a ShapeKey** searches both mesh names and key names. **Restore default** returns a key to its value at build time.
