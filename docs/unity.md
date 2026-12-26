VRCQ for Unity は、アバターの情報を VRCQ に渡すための Unity パッケージです。入れてからビルドすると、メニューや作品の操作がアバターに組み込まれます。

操作する側の PC には、Unity もこのパッケージも必要ありません。

## 必要なもの

| 必要なもの | バージョン |
| --- | --- |
| Unity | 2022.3 |
| VRChat Avatars SDK | 3.10.5 以上 |
| NDMF | 1.15.3 以上 |

Modular Avatar はなくても使えます。

## 入れる

1. [配布ページ](https://geniro-art.github.io/vrcq-for-unity/)から、VCC か ALCOM にリポジトリを追加します。
2. アバターのプロジェクトに **VRCQ for Unity** を追加します。
3. NDMF が見つからないときは、[nadena.dev のリポジトリ](https://vpm.nadena.dev/vpm.json)も追加します。
4. いつものように、Windows 向けに Build & Test かアップロードをします。

コンポーネントを付ける必要はありません。以前の `.unitypackage` 版を使っていた場合は、先に削除してください。

NDMF の **Apply on Build** はオンのままにします。

## 組み込まれるもの

- Expression Menu の階層、項目の種類、アイコン
- Prefab の隣にある `.vrcq.json` の内容
- 選んだ Runtime ShapeKey

情報は、保存も同期もしない Bool パラメーターの名前として入ります。同期ビットは使いません。元のアセットは書き換えません。

組み込んだ内容は、OSCQuery でほかのソフトからも読めます。公開できない情報は、パラメーター名やアイコンに含めないでください。

## アイコンを指定する

メニューのアイコンは、そのまま VRCQ に表示されます。VRCQ 用に別の絵を使いたいときは、アイコンと同じ場所に `〜.vrcq.svg` を置いてビルドします。`Fear.png` なら `Fear.vrcq.svg` です。

使えるのは、パスや基本の図形でできた動かない SVG です。外部の画像、スクリプト、スタイルシートを含むものは使えません。1 色で背景が透明な SVG は、VRCQ のアクセント色で表示されます。

## Runtime ShapeKey

メニューにないシェイプキーも、VRCQ から動かせるようにします。最初はオフです。

1. **Geniro → VRCQ → Runtime ShapeKey** を開きます。
2. キーを選びます。
3. ビルドし直します。

| 種類 | 見える人 | 同期ビット |
| --- | --- | --- |
| Local | 自分だけ | 使いません |
| Global | ほかの人にも | 使います |

まばたき、リップシンク、既存のアニメーションが使っているキーは、壊さないように自動で外します。同期ビットが足りないときは、選ぶ数を減らしてください。

## そのほかのメニュー

- **Geniro → VRCQ → Sync manual controls on selected avatar** は、手で書いた設定だけを更新します。アップロード済みのアバターを選んで使います。
- **Geniro → VRCQ → Import animation on selected avatar** は、[MCP で作ったモーション](animation.md)を取り込みます。

パッケージの仕様は、[VRCQ for Unity のリポジトリ](https://github.com/geniro-art/vrcq-for-unity)にあります。
