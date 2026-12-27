This page specifies how profiles are embedded in an avatar. With an embedded profile, users only have to wear the avatar. They do not need VRCQ for Unity.

## Embed your product

Add a step to your product's build or setup process that appends parameters. VRCQ for Unity does the conversion, so only you need the package.

1. Create `Lantern.vrcq.json` beside `Lantern.prefab`.
2. Right-click the JSON in the Project window and choose **VRCQ → Create embeddable parameters**. This creates `Lantern.vrcq.asset`.
3. In your build step, add them to the avatar's Expression Parameters. Do not rename them.

```csharp
var profile = AssetDatabase.LoadAssetAtPath<VRCExpressionParameters>("Assets/Lantern/Lantern.vrcq.asset");
avatar.expressionParameters.parameters =
    avatar.expressionParameters.parameters.Concat(profile.parameters).ToArray();
```

Run this on the build copy with a duplicated parameter asset, never on the user's original.

Nothing is synced, so this uses no sync bits. An avatar can carry several products. Users need VRCQ 0.0.8 or later.

## Two formats

| Prefix | Made by | Contents |
| --- | --- | --- |
| `VRCQ_M1_` | VRCQ for Unity | A manifest for the whole avatar: menu, icons and every product |
| `VRCQ_P1_` | A product's build step | One product's `.vrcq.json` |

If both contain a profile with the same `name`, the one in `VRCQ_M1_` is used.

## How names are made

The data is in the names of Bool parameters. Their values are not used.

1. Compress the UTF-8 JSON with gzip.
2. Encode it as Base64URL without padding.
3. Split it into pieces of 208 characters.
4. Add the index and total to make the parameter names.

```text
VRCQ_M1_0000_0017_<data>
VRCQ_P1_01ab23cd_0000_0004_<data>
```

| Part | Rules |
| --- | --- |
| Index | 4 digits, from 0 |
| Total | 4 digits |
| Product identifier | `VRCQ_P1_` only. 8 hexadecimal digits |
| Count | Up to 8,192 for `VRCQ_M1_`, and up to 8,192 for all `VRCQ_P1_` products together. VRCQ 0.0.10 and earlier read up to 256 of each |
| Uncompressed size | Up to 8 MiB |
| Saved and synced | Both off |

## The avatar manifest

The JSON inside `VRCQ_M1_`:

| Field | Contents |
| --- | --- |
| `version` | `1` |
| `avatar` | The avatar ID at build time. Empty only for a new upload that has no ID yet |
| `manifests` | An array of product profiles |
| `expressions` | The menu, parameter types and icons, or `null` |

`expressions.icons` is an array of images as Base64 strings. Each item's `icon` is an index into it, starting at 0. Identical images are shared.

| Image rule | Value |
| --- | --- |
| Format | Static SVG, or PNG at 64×64 |
| Length | Up to 32,768 Base64 characters each |

If the data does not fit in 256 pieces, VRCQ for Unity reduces PNG detail to the equivalent of 32 and then 16 pixels. If that is still too large, it returns to full quality and uses the free parameter slots of the avatar (up to 8,192). If those run out too, it reduces the images again, keeps every menu item and drops some images.

## Reading and errors

VRCQ collects the pieces from the OSCQuery response and checks the count, order, compressed data, avatar ID and contents. The pieces do not appear under [Parameters](parameters.md).

- If `VRCQ_M1_` is incomplete or damaged, VRCQ shows an error instead of falling back to older settings.
- Each `VRCQ_P1_` identifier is read on its own. A damaged product does not affect the others.
- For older avatars with no pieces at all, VRCQ uses the JSON files by avatar ID in `Avatars` and `Expressions` under `%LOCALAPPDATA%\VRCQ`.
