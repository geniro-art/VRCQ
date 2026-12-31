**Gimmicks** lists the controls of the products on your current avatar, such as lighting a lantern or raising a tool.

![The Gimmicks page with the controls of two products, Basic and Sample](images/ui/deck.webp)

## Get the controls to appear

If a product already supports VRCQ, just wear the avatar. What you need to do depends on the product.

| How the product supports VRCQ | What you do |
| --- | --- |
| Its settings are embedded in the avatar | Nothing |
| It is built with VRCQ for Unity | Add [VRCQ for Unity](unity.md) and upload |
| It comes with a `.vrcq.json` file | Place the file as shown below |

### Place a supplied file

1. Create a folder named `Manifests` next to `VRCQ.exe`.
2. Put the product's `.vrcq.json` file in it.
3. Wait about two seconds. You do not need to restart VRCQ.

By default, the installed `VRCQ.exe` is in `%LOCALAPPDATA%\Programs\VRCQ`.

You can also select **Import** under **Settings → Advanced → Manual registration** and choose the file.

## Use the controls

| Type | Behavior |
| --- | --- |
| Hold | Active while you hold the button |
| ON / OFF | Switches each time you press it |
| Press | Acts once |
| Slider | Sends the value you choose. ↺ returns it to its value when the avatar loaded |

The assigned key or mouse button is shown beside each control. You can [change the assignment](keys.md) in **Settings → General**.

- Select a heading to fold that product's controls. Its keys keep working.
- Select **ON** beside a heading to switch off only that product. It is back on the next time VRCQ starts.

## Gimmicks pause while the camera is open

By default, gimmicks pause while you have the in-game camera open, so a click for a photo does not also fire a tool. They resume when you close the camera.

To use both together, turn off **Settings → General → Pause gimmicks while the in-game camera is open**.

If gimmicks stay paused after you close the camera, set the mode to **Off** on VRCQ's **Camera** page.

## If nothing appears

1. Check that the chain at the bottom left is closed.
2. Check that **Settings → General → Detect compatible avatars** is on.
3. Change to another avatar and back.
4. Turn the chain off and on again.

A dimmed button means the avatar does not accept that control right now. Take out the item or switch it on in the game first.

## Make your own controls

You can turn any avatar parameter into a button or a slider. See [Parameters](parameters.md).
