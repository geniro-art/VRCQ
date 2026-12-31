両方の投稿用フォルダーを作るには `mise run build:media` を実行します。片方だけを作ることもできます。ファイルは手元に保存し、投稿は行いません。

| コマンド | 出力先 | 内容 |
| --- | --- | --- |
| `mise run build:booth` | `build/booth/` | 商品画像、商品説明、紹介動画、インストーラーの ZIP |
| `mise run build:youtube` | `build/youtube/` | 動画、サムネイル、タイトル、概要欄 |

どちらの動画も `build/work/promo-live/` の映像と音源を使います。別の環境で作るときは、下の「紹介動画を作る」を参考に素材を用意してください。

## BOOTH の商品ページを準備する

`build/booth/images/` の PNG 画像 10 枚（1280 × 1280）を番号順に登録します。1 枚目の `01-thumbnail.png` が表紙です。商品説明は `design/booth/description.txt` から `build/booth/description.txt` にコピーされ、紹介動画は `build/booth/VRCQ-promo.mp4` に保存されます。

BOOTH のダウンロード商品には `build/booth/VRCQ-Installer.zip` を登録します。中身は `VRCQ-Installer.exe` だけです。画像や動画を作り直さずに ZIP と商品説明を更新するには `mise run build:booth --installer` を実行します。

初回は WSL で `mise run windows:sdk` を実行します。BOOTH のビルドは `mise run windows:installer` でオンラインインストーラーを作ります。インストール時に選んだ公開版を GitHub から取得し、サイズと SHA-256 を確認します。0.0.18 以前を選んだ場合は、入れ替え前にウィンドウ配置を `page-windows.json` に移します。

画像と商品説明だけを更新するには、次のコマンドを実行します。

```sh
mise run build:booth --images
```

画像を指定する場合は `mise run build:booth 2,4`、表紙だけを差し替える場合は `mise run build:booth --thumbnail` を使います。`build/work/booth/index.html` を開くと、投稿用フォルダーにある画像を拡大して確認できます。全画像を 1 枚に並べた一覧は `build/work/booth/overview.png` です。

商品画像には、紹介動画の撮影素材、[シミュレーター](development.md)、`build/work/booth/unity/editor.png` を使います。Unity で撮った画像は、下の撮影コマンドでこのフォルダーに保存されます。6 枚目は Object で帽子の表示を切り替える例です。表情や ShapeKey と同じく「VRCQ for Unity が必要です」と案内します。8 枚目は「着替え」のホットリロードと「ワールド」の操作例です。配置は `design/booth/pages.mjs`、共通の図形は `art.mjs`、両方の表紙は `thumbnail.mjs` で調整します。

Runtime ShapeKey と Object には、隣の `vrcq-for-unity` リポジトリの `docs/images/` にある `shapekey-ja.png` と `object-ja.png` を使います。別の画像を使う場合は、それぞれ `SHAPEKEY_SHOT` と `OBJECT_SHOT` にパスを指定します。専用ギミックの画像には、同じく隣の `lastnote` リポジトリの写真を使います。別のフォルダーは `LASTNOTE_SHOTS` で指定できます。

VRCQ for Unity の導入の画像には、ALCOM の画面が入っています。元の画像は `design/booth/alcom/` にあります。ALCOM の見た目が変わったら撮り直してください。

## 必要に応じて無音の操作動画を撮る

着替え、フレンド、ワールドの操作例を撮り直すときは、隣に `vrcq-website` を置きます。`design/booth/record.mjs` がサイトの `static/studio/thumb-*.webp` を読み込みます。ワールドの「船の上」「湖のほとり」「レンガ造りの家」は体験デモと同じ並びです。

左に Unity で再現したアバター、右にシミュレーターで操作した VRCQ を並べます。アカウント情報は架空のものを使います。実際のログインや招待の送信は行いません。

下の手順で撮影用プロジェクトと写真を用意します。動画には `libx264` が使える FFmpeg と、隣の `lastnote` にある 28 秒の無音動画 `local/promo/lastnote_Lapwing_silent.mp4` を使います。別の場所の動画は `LASTNOTE_MOVIE` で指定できます。

```sh
mise run booth:scene /mnt/c/path/to/unity-project
mise run booth:video
```

1. `booth:scene` が撮影用プロジェクトに `BoothFilm.cs` と `BoothShots.cs` をコピーして撮影し、連番画像を `build/work/film/world/` に集めます。
2. `booth:video` がアプリの操作を収録し、字幕とチャプターを付けて `build/work/film/VRCQ-demo.mp4` に書き出します。日本語字幕付きの無音動画です（1920 × 1080、30 fps）。

`design/booth/` の `scenes.mjs` で順序、長さ、字幕を、`record.mjs` で操作を、`film-art.mjs` で配置を変更できます。字幕だけを直すときは、収録後に `mise run booth:video --reuse-ui` で操作画面を再利用できます。

## 紹介動画を作る

サイドバーの順に機能を紹介します。Café Floréal で撮った VRChat の映像に、同時に録画した VRCQ の操作画面を重ねます。「操作例」では、ローカルプレビューで録画した同じフレームから、右の全体画面と左の拡大表示を作ります。lastnote の場面には Unity で収録した映像と VRCQ のプレビューを使います。アカウント情報は架空のもので、実際に招待は送信しません。

`build/work/promo-live/` に `takes/` と `audio/` を置きます。どちらも Git の管理対象外です。別の作業環境で書き出すときは両方をコピーしてください。`design/booth/promo-shots.mjs` に各ページの名前、長さ（拍数）、操作例の拡大範囲を指定します。MP4 にはページ名でチャプターが付きます。

1. VRChat の Spout 出力を 1920 × 1080 で、VRCQ のウィンドウを原寸で、どちらも 30 fps で録画します。ネームプレートを隠し、チャットの場面だけカメラの UI 表示をオンにします。カメラの操作パネルが切り抜き範囲に入らないように構図を決めます。
2. 場面ごとのフォルダーで、ゲーム映像は `world/`、操作画面は `ui/` に JPEG で保存します。ファイル名は各フレームを取得した時刻（ミリ秒単位の Unix 時刻）に `.jpg` を付けます。冒頭と最後は `world/` だけです。VRChat で撮った写真は `camera/photo.png` に置きます。
3. 各フォルダーに `take.json` を作り、`start` に使い始める時刻をミリ秒単位の Unix 時刻で指定します。操作画面がある場面では、ウィンドウの `width` と `height` を CSS ピクセルで記録します。切り抜く場合は `clip` に左端、上端、幅、高さを順に並べます。幅や高さを省くとウィンドウの端まで使います。
4. 同じファイルに、ポインターの動きを `pointer` に `[ms, x, y, down]` の配列で、効果音を `sounds` に `[kind, ms]` の配列で記録します。`ms` は開始からのミリ秒、座標は切り抜く前のウィンドウの左上が基準です。`down` は押している間だけ真にします。`kind` はクリックなら `click`、文字入力なら `key` です。カメラでは最後から 2 番目の操作でズームを調整します。スライダーを離した瞬間に目印が付き、最後のクリックでシャッター音が鳴ります。
5. 操作例では、画面が変わるたびに JPEG を `ui/` に保存します。`take.json` の `events` に 0 から始まる経過ミリ秒を順番に並べます。ファイル名は `0.jpg`、`850.jpg` のように、その数値に `.jpg` を付けます。操作例の `take.json` では `start` を省きます。背景には `cafe/world/` のクレジット冒頭の静止画を使います。
6. `promo-shots.mjs` の `details` では、各操作例の拡大範囲を `[イベント番号, 見出し, 左端, 上端, 幅, 高さ]` の順に指定します。番号は `events` の先頭が 0、位置と大きさは切り抜き後の CSS ピクセルです。操作の結果が表示されたフレームで拡大範囲を切り替えます。収録し直したら、各イベントの前後で左右の表示が一致することを確認します。
7. lastnote では `deck/ui/` にプレビューの操作例を、`deck/world/` に Unity で撮影した `Bloom0_silver.mp4`（30 fps）の各フレームを置きます。連番は `0.jpg` から始めます。茎が初めて見える `10.jpg` を「一輪」がオンになった次のコマに合わせます。素材を差し替えたら `promo-ui.mjs` の開始位置を確認します。

音源は [Bright Side Street](https://wsos.app/music/bright-side-street)、[Interface Sounds](https://github.com/Calinou/kenney-interface-sounds/blob/master/LICENSE.txt)、[Camera Shutter](https://freesound.org/people/phatcorns/sounds/250105/) で、いずれも CC0 1.0 です。`audio/` に `bright-side-street.m4a`、`promo-score.mjs` で使う Kenney の WAV ファイル、`shutter.mp3` と名付けたシャッター音を置きます。音源を変えるときは曲のテンポとループ位置を確認し、`promo-page.js` のクレジットも更新します。

Playwright のブラウザー、Noto Sans CJK JP、`libx264` を使える FFmpeg を用意して実行します。

```sh
mise run booth:promo
```

`build/booth/VRCQ-promo.mp4` に 1920 × 1080、30 fps で書き出します。`--stills=60,900` を付けると、指定したフレームだけを `build/work/promo-live/stills/` に保存します。書き出しが中断し、素材や編集内容を変更していない場合は、`--resume` で完成済みの 5 秒ごとの区間を再利用できます。一度全編を書き出した後は `--music` で音だけを更新できます。`design/booth/` の `promo-ui.mjs` で同期を、`promo-page.js` で配置と字幕を、`promo-score.mjs` で音を調整します。

## YouTube 向けに書き出す

紹介動画と同じ `takes/` と `audio/` をそろえて、`mise run build:youtube` を実行します。`build/youtube/` に次のファイルができます。

| ファイル | 内容 |
| --- | --- |
| `VRCQ-YouTube.mp4` | 1920 × 1080、30 fps、ステレオ音声付きの投稿用動画 |
| `VRCQ-thumbnail.jpg` | 動画用の横長の表紙（3840 × 2160） |
| `title.txt` | 動画のタイトル |
| `description.txt` | 体験デモへのリンク、8 章の開始時刻、利用条件とクレジット |

動画を作り直さずに表紙、タイトル、概要欄を更新するときは `mise run build:youtube --thumbnail` を使います。動画の書き出しを中断した場合は、編集や素材を変えていなければ `mise run build:youtube --resume` で続きから作れます。各章が 10 秒以上になるように、短い場面は `design/booth/youtube.mjs` でまとめています。アップロードは行いません。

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
