When existing motions are not enough, make a new one, such as a bow. VRCQ writes the data and you add it to your avatar in Unity.

You need [VRCQ for Unity](unity.md).

## Steps

1. Call `animation_create` from an MCP client. It writes a JSON file to `%LOCALAPPDATA%\VRCQ\Animations`.
2. In Unity, select the root of your avatar in the scene.
3. Choose **Geniro → VRCQ → Import animation on selected avatar** and select the file.
4. Check the motion in Unity and upload the avatar.
5. Wear the new avatar and call the motion by a name such as `param:VRCQ_Bow`.

Importing duplicates the avatar's Animator Controller and Expression Parameters, then adds a clip and a Bool parameter. Your original assets do not change, and the new parameter is not synced.

Neither VRCQ nor MCP ever uploads an avatar.

## Data

| Field | Rules |
| --- | --- |
| `name` | Up to 40 letters, digits and `_` |
| `kind` | `muscle` or `blendshape` |
| `curves` | 1–96 curves |
| `curves[].keys` | 2–256 points in time order, starting at 0 milliseconds |

| `kind` | `property` | Values | Layer |
| --- | --- | --- | --- |
| `muscle` | A Unity Humanoid muscle name | −1–1 | Action |
| `blendshape` | A ShapeKey name, with the renderer's relative path in `path` | 0–100 | FX |

The first point is also the pose used when the motion ends.

This is part of a bow. The full version is [bow.json](https://github.com/geniro-art/VRCQ/blob/main/examples/Studio/bow.json).

```json
{
  "name": "Bow",
  "kind": "muscle",
  "curves": [
    {"property": "Spine Front-Back", "keys": [
      {"at_ms": 0, "value": 0},
      {"at_ms": 720, "value": -0.38},
      {"at_ms": 1000, "value": -0.38},
      {"at_ms": 1900, "value": 0}
    ]}
  ]
}
```

## Use it

Start with `{"value":true}` and end with `{"value":false}`. For the bow, end it after about two seconds. Leave at least 0.1 seconds before starting it again.

It may move the same parts as your avatar's own actions and expressions. Before you upload, check the pose after it ends as well.
