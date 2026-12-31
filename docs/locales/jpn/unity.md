VRCQ for Unity は、アバターの情報を VRCQ に渡すための Unity パッケージです。入れてからビルドすると、メニューや作品の操作がアバターに組み込まれます。

操作する側の PC には、Unity もこのパッケージも必要ありません。

## 必要なもの

| 必要なもの | バージョン |
| --- | --- |
| Unity | 2022.3 |
| VRChat Avatars SDK | 3.10.5 以上 |
| NDMF | 1.15.3 以上 |

Modular Avatar はなくても使えます。

## プロジェクトに追加する

1. [公式サイトの VRCQ for Unity](https://vrcq.dev/unity/) で **VCC・ALCOM に追加** を押し、起動したアプリで登録を確定します。手動で登録するときは、リポジトリの URL 欄に `https://vrcq.dev/unity/index.json` を貼り付けます。
2. VCC では **Projects → Manage Project**、ALCOM では **プロジェクト → 管理** からアバターのプロジェクトを開きます。**VRCQ for Unity** を検索して **＋** を押し、ALCOM では **適用** を押します。NDMF が見つからないときは [nadena.dev のリポジトリ](https://vpm.nadena.dev/vpm.json)も追加します。
3. Unity で **Geniro → VRCQ** を開き、対象のアバターを選びます。Expression Menu は初期状態で含まれます。ほかに使いたい機能があれば、ビルド前に設定します。
4. NDMF の **Apply on Build** はオンのまま、Windows 向けの **Build & Test** で確認してからアップロードします。

コンポーネントの追加は不要です。以前の `.unitypackage` 版を入れている場合は先に削除してください。

<img src="images/site/unity-panel-ja.webp" width="640" alt="VRCQ for Unity 0.0.8 の設定画面。ShapeKey、Pose、Object の Local と Global を選べる">

VRCQ for Unity 0.0.8 の **Overview** タブでは、機能ごとに **Local** と **Global** を切り替えられます。機能名を押すと、操作する対象を選べます。画面が違うときは[パッケージのリリース一覧](https://github.com/geniro-art/vrcq-for-unity/releases)でバージョンを確認してください。

## 組み込まれるもの

- Expression Menu の階層、項目の種類、アイコン
- Prefab の隣にある `.vrcq.json` の内容
- 選んだ Runtime ShapeKey と Runtime Object

操作項目の情報は、保存も同期もしない Bool パラメーターの名前に入ります。この情報の同期コストは 0 ビットです。**Global** で操作した値の共有には同期ビットを使います。元のアセットは書き換えません。

組み込んだ内容は、OSCQuery でほかのソフトからも読めます。公開できない情報は、パラメーター名やアイコンに含めないでください。

## アイコンを指定する

メニューのアイコンは、そのまま VRCQ に表示されます。VRCQ 用に別の絵を使いたいときは、アイコンと同じ場所に `〜.vrcq.svg` を置いてビルドします。`Fear.png` なら `Fear.vrcq.svg` です。

使えるのは、パスや基本の図形でできた動かない SVG です。外部の画像、スクリプト、スタイルシートを含むものは使えません。1 色で背景が透明な SVG は、VRCQ のアクセント色で表示されます。

## Runtime ShapeKey

メニューにないシェイプキーも、VRCQ から動かせるようにします。最初はオフです。

1. **Geniro → VRCQ** を開きます。
2. **Runtime ShapeKey** でキーを選びます。
3. ビルドし直します。

| 種類 | 見える人 | 同期ビット |
| --- | --- | --- |
| Local | 自分だけ | 使いません |
| Global | ほかの人にも | 使います |

まばたき、リップシンク、既存のアニメーションが使っているキーは、壊さないように自動で外します。同期ビットが足りないときは、選ぶ数を減らしてください。

## Runtime Object

**Runtime Object** で、切り替えたい服や小物を選んで再ビルドします。既存のアニメーションが表示を切り替えているものは選べません。**Global** では 1 個につき同期ビットを 1 ビット使います。[アバター → Object](expressions.md) で操作を試せます。

## Runtime Pose

VRCQ からアバターにポーズを取らせます。最初はオフです。準備の手順は[ポーズ](avatar.md)にあります。

## ギミックを作る人向け

手で書いた操作を、アップロードし直さずに試せます。**VRCQ Manifest** のインスペクターにある **この PC の VRCQ に反映**（0.0.7 までは **Sync to VRCQ on this PC**）を押してください。アバターは一度アップロードしておく必要があります。

パッケージの仕様は、[VRCQ for Unity のリポジトリ](https://github.com/geniro-art/vrcq-for-unity)にあります。
