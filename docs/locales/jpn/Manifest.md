VRCQ の設定ファイルは、作品の操作を書いた JSON です。ここでは `Lantern` というランタンの作品を例に、最初から作ります。すべての項目は [設定ファイルの仕様](manifest-spec.md)にあります。

## 1. ファイルを作る

Prefab と同じ場所に、同じ名前で `〜.vrcq.json` を作ります。`Lantern.prefab` なら `Lantern.vrcq.json` です。文字コードは UTF-8 にします。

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
    "Lantern/Light": "L",
    "Lantern/Lift": "MouseLeft"
  }
}
```

これで、VRCQ には 3 つの操作が並びます。

| 操作 | 見え方 | 最初のキー |
| --- | --- | --- |
| Light | 押すたびに ON / OFF | `L` |
| Lift | 押している間だけ ON | 左クリック |
| Glow | 0〜1 のスライダー | なし |

## 2. それぞれの意味を知る

- `version` は形式の番号です。いつも `1` と書きます。
- `name` は見出しに出る作品名です。後から変えると、使う人が変えたキーが引き継がれません。
- `requires` は、この作品を見分けるためのパラメーターです。書いたものをすべて持つアバターで、操作が表示されます。
- `controls` は操作の一覧です。`address` には、ビルドした後のパラメーター名を書きます。大文字と小文字は区別します。
- `bindings` は最初のキーです。省くと、画面のボタンだけになります。

```callouth 名前が変わる作品に注意
Modular Avatar などの設定によっては、ビルドのときにパラメーター名が変わります。`address` には変わった後の名前が必要です。名前が固定されるように作ってください。
```

## 3. VRCQ で試す

1. ファイルを `VRCQ.exe` の隣の `Manifests` フォルダーに置きます。
2. ランタンを付けたアバターを VRChat で着ます。
3. **専用ギミック** に操作が出るか見ます。

ファイルを書き換えて保存すると、2 秒ほどで反映されます。

出てこないときは、**パラメータ** のページで `Lantern/Light` を検索してください。見つからなければ、名前が違うか、OSC に公開されていません。

形式に間違いがあるファイルは読み込まれません。ほかのファイルには影響しません。

## 4. 使える場面をしぼる

道具を出しているときだけキーを使いたい場合は、`when` を足します。

```json
{
  "desktop": true,
  "when": {"Lantern/On": [1], "Lantern/Fuel": {"min": 1}}
}
```

この例では、`Lantern/On` が 1 で、`Lantern/Fuel` が 1 以上のときだけキーを読みます。`desktop` を `true` にすると、VR モードではキーを読みません。どちらの場合も、画面のボタンは使えます。

1 つの操作だけを使えなくしたいときは、その操作の中に `when` を書きます。条件を満たさない間は、画面のボタンも押せなくなります。

## 5. 配布する

- Prefab と設定ファイルに、それぞれの `.meta` も含めて配ります。
- 使う人には、[VRCQ for Unity](unity.md) を入れてビルドするように案内します。
- VRCQ for Unity なしで使えるようにするなら、[アバターに組み込みます](embed.md)。

## 整数で切り替わる道具

「構える」「使う」「補充する」が 1 つの整数パラメーターで決まる作品には、専用の書き方があります。[仕様](manifest-spec.md)の「整数の操作」を見てください。[Sample.vrcq.json](https://github.com/geniro-art/VRCQ/blob/main/examples/Sample.vrcq.json) に、すべての項目を使った例があります。

## Unity の画面から作る

VRCQ for Unity を入れていれば、JSON を手で書かずに済みます。Inspector の **VRCQ Manifest** で **操作** を設定し、**プレハブの隣に操作を保存…** を押すと書き出せます。0.0.7 まではどちらも英語で、**Controls** と **Save controls beside prefab…** です。
