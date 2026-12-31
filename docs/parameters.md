**Parameters** lists the values on your avatar. Check their current state, or add a control for something that has no button.

![The Parameters page with names and values](images/ui/parameters.webp)

## Read values

Search by name to narrow the list. It shows up to 250 entries at once.

The label beside a name is its type: `Bool` is on or off, `Int` is a whole number and `Float` is a decimal. This list is read-only. To change a value, add a control.

## Add a control

Turn a value into a button under [Gimmicks](gimmicks.md).

1. Select **Add** to the right of the search field and choose the parameter. If your search leaves only one, it is filled in for you.
2. Enter a **Display name**.
3. Choose the type under **Control**.
4. Choose a **Shortcut** if you want one.
5. Choose a **Match** and select **Save control**. It appears under Gimmicks.

| Control | Suits |
| --- | --- |
| Hold | Things that should be on only while you press |
| Toggle | Outfits and accessories |
| Float | Smooth values such as brightness or size |
| Int | Things chosen by number |

| Match | Appears when |
| --- | --- |
| Only this avatar | You wear the current avatar |
| When this parameter exists | You wear any avatar with a parameter of that name |
| Any avatar | Always |

A control has no effect on a value that the avatar does not allow to change. Shortcuts work while [Mouse & key bindings](keys.md) is on.

## Manage your controls

Your controls are listed under **Settings → Advanced → Manual registration**.

- **Auto** shows them on matching avatars.
- **Override** always shows them, ahead of other settings.
- **Off** keeps them without using them.

**Export** saves a `.vrcq.json` file in `%LOCALAPPDATA%\VRCQ\Exports`. If you plan to share it, also read [Write a manifest](Manifest.md).
