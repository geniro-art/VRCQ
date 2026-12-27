アバターに設定を組み込む形式の仕様です。使う人が VRCQ for Unity を入れなくても、着るだけで操作が表示されるようになります。

## 作品の設定を組み込む

作品のビルド処理や導入処理に、パラメーターを足す処理を加えます。変換は VRCQ for Unity がするので、パッケージが必要なのは作者だけです。

1. `Lantern.prefab` の隣に `Lantern.vrcq.json` を作ります。
2. Project ウィンドウで JSON を右クリックし、**VRCQ → Create embeddable parameters** を選びます。`Lantern.vrcq.asset` ができます。
3. 作品のビルド処理で、アバターの Expression Parameters に加えます。名前は変えないでください。

```csharp
var profile = AssetDatabase.LoadAssetAtPath<VRCExpressionParameters>("Assets/Lantern/Lantern.vrcq.asset");
avatar.expressionParameters.parameters =
    avatar.expressionParameters.parameters.Concat(profile.parameters).ToArray();
```

使う人の元のアセットではなく、ビルド用のコピーと、複製したパラメーターアセットに対して実行してください。

すべて同期しないパラメーターなので、同期ビットは使いません。複数の作品を 1 体に組み込めます。使う人には VRCQ 0.0.8 以降が必要です。

## 2 つの形式

| 接頭辞 | 作るもの | 中身 |
| --- | --- | --- |
| `VRCQ_M1_` | VRCQ for Unity | アバター全体のマニフェスト。メニュー、アイコン、すべての作品 |
| `VRCQ_P1_` | 作品のビルド処理 | 1 つの作品の `.vrcq.json` |

同じ `name` の設定が両方にあるときは、`VRCQ_M1_` の内容を使います。

## 名前の作り方

Bool パラメーターの名前にデータを入れます。値は使いません。

1. UTF-8 の JSON を gzip で圧縮します。
2. パディングなしの Base64URL にします。
3. 208 文字ずつに分けます。
4. 連番と総数を付けて、パラメーター名にします。

```text
VRCQ_M1_0000_0017_<データ>
VRCQ_P1_01ab23cd_0000_0004_<データ>
```

| 部分 | 規則 |
| --- | --- |
| 連番 | 0 から始まる 4 桁 |
| 総数 | 4 桁 |
| 作品の識別子 | `VRCQ_P1_` だけにあります。8 桁の 16 進数 |
| 個数 | `VRCQ_M1_` は 8,192 個まで。`VRCQ_P1_` は全作品の合計で 8,192 個まで。VRCQ 0.0.10 以前で読めるのは、それぞれ 256 個まで |
| 展開した後の大きさ | 8 MiB まで |
| 保存と同期 | どちらもオフ |

## アバター全体のマニフェスト

`VRCQ_M1_` の JSON です。

| 項目 | 内容 |
| --- | --- |
| `version` | `1` |
| `avatar` | ビルドしたときのアバター ID。新規アップロードで決まっていないときだけ空にします |
| `manifests` | 作品ごとの設定の配列 |
| `expressions` | メニュー、パラメーターの型、アイコン。なければ `null` |

`expressions.icons` は、画像を Base64 で書いた文字列の配列です。各項目の `icon` には、0 から始まる番号を書きます。同じ画像は共有します。

| 画像の規則 | 値 |
| --- | --- |
| 形式 | 動かない SVG、または 64×64 の PNG |
| 1 枚の長さ | Base64 で 32,768 文字まで |

256 個に収まらないときは、VRCQ for Unity が PNG を 32、16 ピクセル相当へ段階的に軽くします。それでも収まらなければ、元の画質に戻し、アバターの空き枠（最大 8,192 個）を使います。空き枠も足りないときは、もう一度軽くし、メニューの項目はすべて残し、画像の一部を省きます。

## 読み取りと失敗

VRCQ は OSCQuery の応答から断片を集め、数、順番、圧縮データ、アバター ID、内容を確かめます。断片は [パラメータ](parameters.md)の一覧には出しません。

- `VRCQ_M1_` が欠けたり壊れたりしていると、エラーを表示します。古い設定を間違って使わないためです。
- `VRCQ_P1_` は識別子ごとに読みます。1 つが壊れていても、ほかの作品は使えます。
- 断片が 1 つもない古いアバターでは、`%LOCALAPPDATA%\VRCQ` の `Avatars` と `Expressions` にある ID 別の JSON を使います。
