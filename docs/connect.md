VRCQ talks to VRChat through OSC. Turn on OSC in VRChat and the two connect by themselves.

## Turn on OSC in VRChat

1. Open the Action Menu. Press `R` on desktop, or hold the menu button in VR.
2. Go to **Options → OSC**.
3. Turn on **Enabled**.

![The three steps in the Action Menu, with Options, OSC and Enabled highlighted](images/site/osc.svg)

If VRCQ is open, it connects within a few seconds. OSC is already on in VRCQ.

## Read the chain

The bottom left of VRCQ shows a VRC icon and a chain. The chain is your connection.

| Chain | Meaning | What to do |
| --- | --- | --- |
| Closed and colored | Connected to VRChat | Nothing. You are ready |
| Blinking in the middle | Looking for VRChat | Check that VRChat is running with OSC on |
| Broken | OSC is off in VRCQ | Select the chain to turn it on |

The VRC icon shows VRChat itself.

| Icon | Meaning |
| --- | --- |
| Faded | Not running. Select the icon to start VRChat |
| Dashed speech bubble | Starting |
| White speech bubble | Loading your avatar |
| Clear | Running |

Select the chain to switch the connection off or on. While it is on, VRCQ reconnects by itself. While it is off, it does not. **Settings → Advanced → OSC connection** is the same switch.

## If it does not connect

1. Check again that OSC is **Enabled** in VRChat's Action Menu.
2. Select the chain to turn it off, then select it again.
3. Check that **Settings → Advanced → Send port** is empty (Auto).
4. Close other OSC apps and repeat step 2.
5. Change avatars in VRChat.

Still stuck? Go to [Troubleshooting](troubleshooting.md).

## Run more than one VRChat

Use launch profiles. See [Several VRChat windows](profiles.md).
