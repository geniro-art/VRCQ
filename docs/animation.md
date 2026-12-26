既存の動きだけでは足りないときに、お辞儀などの新しいモーションを作れます。VRCQ がデータを書き出し、Unity でアバターに加えます。

[VRCQ for Unity](unity.md) が必要です。

## 手順

1. MCP クライアントから `animation_create` を呼びます。`%LOCALAPPDATA%\VRCQ\Animations` に JSON が書き出されます。
2. Unity でシーン内のアバターのルートを選びます。
3. **Geniro → VRCQ → Import animation on selected avatar** から、書き出した JSON を選びます。
4. Unity で動きを確かめ、アバターをアップロードします。
5. 新しいアバターに着替えて、`param:VRCQ_Bow` のような名前で呼び出します。

取り込むと、アバターの Animator Controller と Expression Parameters を複製し、クリップと Bool パラメーターを追加します。元のアセットは変わりません。追加するパラメーターは同期しません。

VRCQ や MCP からアバターをアップロードすることはありません。

## データの形

| 項目 | 規則 |
| --- | --- |
| `name` | 英数字と `_` で 40 文字まで |
| `kind` | `muscle` または `blendshape` |
| `curves` | 1〜96 本 |
| `curves[].keys` | 2〜256 点。最初は 0 ミリ秒で、時刻の順に書きます |

| `kind` | `property` | 値 | 動かすレイヤー |
| --- | --- | --- | --- |
| `muscle` | Unity の Humanoid の筋肉名 | −1〜1 | Action |
| `blendshape` | シェイプキー名。`path` にレンダラーの相対パスも書きます | 0〜100 | FX |

最初の点の値は、モーションを止めたときの姿勢にも使います。

お辞儀の一部です。全体は [bow.json](https://github.com/geniro-art/VRCQ/blob/main/examples/Studio/bow.json) にあります。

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

## 使うとき

`{"value":true}` で始まり、`{"value":false}` で終わります。お辞儀なら、約 2 秒後に終わらせます。続けて使うときは、終わらせてから 0.1 秒以上あけてください。

アバターにもともとあるアクションや表情と、同じ部分を動かすことがあります。アップロードする前に、止めたときの姿勢まで確かめてください。
