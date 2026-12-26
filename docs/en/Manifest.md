A VRCQ manifest is a JSON file that describes your product's controls. This page builds one for a lantern called `Lantern`. Every field is listed in the [Manifest specification](manifest-spec.md).

## 1. Create the file

Put it next to the prefab with the same name: `Lantern.prefab` gets `Lantern.vrcq.json`. Save it as UTF-8.

```json
{
  "version": 1,
  "name": "Lantern",
  "requires": ["Lantern/Light"],
  "controls": [
    {"label": "Light", "kind": "toggle", "address": "/avatar/parameters/Lantern/Light"},
    {"label": "Lift", "kind": "hold", "address": "/avatar/parameters/Lantern/Lift"},
    {"label": "Glow", "kind": "float", "address": "/avatar/parameters/Lantern/Glow", "min": 0, "max": 1}
  ],
  "bindings": {
    "Lantern/Light": "F8",
    "Lantern/Lift": "MouseLeft"
  }
}
```

VRCQ now shows three controls.

| Control | Looks like | Default key |
| --- | --- | --- |
| Light | ON / OFF with each press | `F8` |
| Lift | On while held | Left click |
| Glow | A slider from 0 to 1 | None |

## 2. Know the fields

- `version` is the format number. Always write `1`.
- `name` is the heading. If you change it later, users lose the keys they customized.
- `requires` identifies your product. Controls appear on avatars that have every parameter listed.
- `controls` lists the controls. `address` is the parameter's name after the build, and case matters.
- `bindings` sets default keys. Without it, controls have only their buttons.

```callouth Watch out for renamed parameters
Modular Avatar and similar tools can rename parameters during the build. `address` needs the final name, so set up your product so that names stay fixed.
```

## 3. Try it in VRCQ

1. Put the file in the `Manifests` folder next to `VRCQ.exe`.
2. Wear an avatar with the lantern in VRChat.
3. Look for the controls under **Gimmicks**.

When you edit and save the file, the change appears in about two seconds.

If nothing appears, search for `Lantern/Light` on the **Parameters** page. If it is not there, the name is different or it is not exposed over OSC.

A file with a mistake in it is skipped. Other files are not affected.

## 4. Limit when keys work

To read keys only while the item is out, add `when`.

```json
{
  "desktop": true,
  "when": {"Lantern/On": [1], "Lantern/Fuel": {"min": 1}}
}
```

Here, keys work only while `Lantern/On` is 1 and `Lantern/Fuel` is at least 1. With `desktop` set to `true`, keys are not read in VR mode. The buttons in the window work either way.

To limit a single control, put `when` inside that control. While the condition is not met, its button is disabled too.

## 5. Ship it

- Include the prefab, the manifest and the `.meta` file of each.
- Tell users to add [VRCQ for Unity](unity.md) and build.
- To work without VRCQ for Unity, [embed](embed.md) the profile.

## Tools driven by one integer

When a single integer parameter decides between raising, using and refilling a tool, use the form under "Integer controls" in the [specification](manifest-spec.md). [Sample.vrcq.json](https://github.com/geniro-art/VRCQ/blob/main/examples/Sample.vrcq.json) uses every field.

## Create it from the Unity Inspector

With VRCQ for Unity you do not have to write JSON by hand. Set up **Controls** on **VRCQ Manifest** in the Inspector and select **Save controls beside prefab…**.
