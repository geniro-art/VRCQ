**Settings → General → Mouse & key bindings** controls both gimmicks and [animation shortcuts](motion.md). The default is **Off** in 0.0.18 and **On** in the development build. Updating keeps your saved choice.

## When gimmick keys work

Both conditions must be met.

- VRChat is the front window
- VRCQ has confirmed that your current avatar has that control

Right after an avatar change, keys wait for that confirmation. Your input still reaches VRChat, so a control on left click acts together with the click in the game.

You can always use the buttons in the window, even with keys off.

## Change a key

![The key binding dialog with a list of keys for each control](images/ui/keys.webp)

1. Select **Edit keys** beside **Mouse & key bindings**.
2. Choose the product at the top right.
3. Select the field of a control and press the key or mouse button. Press `Esc` when you are done.
4. Select **Save**.

You can also choose a key from the menu beside the field. Combinations with `Ctrl`, `Shift` and `Alt` work too.

VRCQ records mouse buttons only inside the field. `Esc` itself cannot be recorded. You can use mouse buttons, letters, digits, punctuation, numpad keys, modifiers or F1–F24. Keys without a name use a [virtual-key code](manifest-spec.md).

- **Unassigned** in the menu removes the key from that control.
- The arrow at the end of a row restores that control's default.
- **Reset profile** restores every key of the selected product.

Changes stay on this PC. The product's file is not modified.

If two products share a key, both act at once. Change one of the keys, or switch one product **OFF** under [Gimmicks](gimmicks.md).

## Switch windows

`Ctrl` + `Shift` + `Q` brings VRCQ to the front from VRChat. Press it again to go back.

Change it under **Settings → General → Switch windows**: select the field, press the keys together, then `Esc`. **Unassigned** in the menu turns it off. Use a combination with `Ctrl` or `Alt`, or one of `F1`–`F11`.

If you see **(in use)** beside the key, another app has claimed it. Choose a different one.
