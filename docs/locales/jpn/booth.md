BOOTH の商品ページ用に、1280 × 1280 の画像 8 枚と操作動画を作ります。

## 画像を作る

```sh
mise run build:booth
```

`2,4` のように番号を付けると、そのページだけを作ります。

| 場所 | 内容 |
| --- | --- |
| `build/booth-images/` | BOOTH に載せる PNG |
| `build/booth/index.html` | 全部の画像を並べて見るページ |
| `design/booth/pages.mjs` | 文言と配置 |
| `design/booth/art.mjs` | 枠、アイコン、矢印などの部品 |

VRCQ の画面は、[シミュレーター](development.md)から毎回撮ります。アバターの写真は `build/booth/unity/` のものを使います。写真がないと作れないので、最初に次の手順で撮影してください。

Runtime ShapeKey の画像には、隣のフォルダーに置いた `vrcq-for-unity` リポジトリの画像を使います。別の場所の画像は `SHAPEKEY_SHOT` で指定できます。専用ギミックの画像には、同じく隣の `lastnote` リポジトリの写真を使います。別のフォルダーは `LASTNOTE_SHOTS` で指定できます。

VRCQ for Unity の導入の画像には、ALCOM の画面が入っています。元の画像は `design/booth/alcom/` にあります。ALCOM の見た目が変わったら撮り直してください。

## 操作動画を撮る

左に Unity で再現したアバター、右にシミュレーターで操作した VRCQ を並べます。アカウント情報は架空のものを使います。実際のログインや招待の送信は行いません。

下の手順で撮影用プロジェクトと写真を用意します。動画には `libx264` が使える FFmpeg と、隣の `lastnote` にある 28 秒の無音動画 `local/promo/lastnote_Lapwing_silent.mp4` を使います。別の場所の動画は `LASTNOTE_MOVIE` で指定できます。

```sh
mise run booth:scene /mnt/c/path/to/unity-project
mise run booth:video
```

1. `booth:scene` が撮影用プロジェクトに `BoothFilm.cs` と `BoothShots.cs` をコピーして撮影し、連番画像を `build/work/film/world/` に集めます。
2. `booth:video` がアプリの操作を収録し、字幕とチャプターを付けて `build/booth/VRCQ-demo.mp4` に書き出します。日本語字幕付きの無音動画です（1920 × 1080、30 fps）。

`design/booth/` の `scenes.mjs` で順序、長さ、字幕を、`record.mjs` で操作を、`film-art.mjs` で配置を変更できます。字幕だけを直すときは、収録後に `mise run booth:video --reuse-ui` で操作画面を再利用できます。

## アバターの写真を撮る

`design/booth/unity/BoothShots.cs` は、VRChat 風の小さな広場にアバターを置き、VRChat SDK 付属の標準モーション（`proxy_*`）で撮影します。実際の VRChat の画面ではありません。続けて `BoothEditor.cs` が Unity を 30 秒ほど開き、VRCQ for Unity の導入の画像に使うウィンドウを撮影します。

1. Unity 2022.3.22f1 で、撮影専用のプロジェクトを作ります。撮影用のスクリプトをコピーするので、ほかの作業に使うプロジェクトは指定しないでください。
2. VRChat Avatars SDK、lilToon、Lapwing（`Assets/Lapwing`）を入れます。
3. WSL で、プロジェクトの場所を付けて実行します。

```sh
mise run booth:photos /mnt/c/path/to/unity-project
```

## アバターを替える

`BoothShots.cs` の先頭と `BoothEditor.cs` にあるパスと、表情、髪、衣装の名前を変更します。

アバターのデータはリポジトリに入れないでください。画像を公開する前に、宣伝での利用が規約で認められているかを確かめてください。
