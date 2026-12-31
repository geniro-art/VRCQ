VRCQ のデータは、Windows ユーザーごとに `%LOCALAPPDATA%\VRCQ` に保存されます。エクスプローラーのアドレス欄に貼り付けると開けます。

## フォルダーの中身

| 名前 | 内容 | 消すとどうなるか |
| --- | --- | --- |
| `settings.json` | 設定と、手動で登録した操作 | 初期設定に戻ります |
| `page-windows.json` | 別ウィンドウで開くページとその配置 | ウィンドウの配置が初期設定に戻ります |
| `mcp.token` | MCP の合い言葉 | 次に MCP をオンにすると作り直します |
| `cloud.sqlite3` | 暗号化した VRChat のセッション | 連携が切れます |
| `Exports` | アニメーションと、書き出した `.vrcq.json` | 書き出したファイルがなくなります |
| `Avatars`、`Expressions` | 以前の形式のアバター情報 | 古いアバターで操作が出なくなることがあります |
| `Windows` | 追加で開いたウィンドウの設定 | 追加ウィンドウが初期設定に戻ります |
| `View` | WebView2 の作業用データ | 自動で作り直します |

`Manifests` フォルダーだけは、`VRCQ.exe` と同じ場所にあります。

## バックアップと引っ越し

VRCQ を終了してから、必要なファイルを移行先の同じ場所にコピーします。

- 設定、キー割り当て、登録したステータスは `settings.json` にあります。`page-windows.json` があれば、配置を引き継ぐために同じ場所にコピーします。
- [自作のアニメーション](motion.md) と書き出した操作は `Exports` にあります。キー割り当てを引き継ぐには、ファイル名を変えずに移します。
- [プロフィールごとのウィンドウ](profiles.md)を使っている場合は、`Windows\<番号>` の中の `settings.json`、`page-windows.json`、`Exports` も移します。
- `Manifests` に追加したファイルは、移行先の `VRCQ.exe` と同じ場所にある `Manifests` に入れます。

`cloud.sqlite3` は、別の PC や別の Windows ユーザーでは読めません。移した先で、もう一度[連携](account.md)します。

## settings.json

普段は画面から変えてください。手で直すときは、先に VRCQ を終了します。知らない項目や範囲外の値があると、読み込めません。

| 項目 | 初期値 | 内容 |
| --- | --- | --- |
| `osc` | `true` | OSC 通信 |
| `port` | `0` | 送信ポート。0 は自動 |
| `launchProfiles` | 0 番が 1 件 | 起動プロフィール。`id`、`name`、`desktop` |
| `activeProfile` | `0` | このウィンドウで操作する起動プロフィールの番号 |
| `profileSettings` | 空なら省略 | ほかのプロフィールの設定。番号ごとに保存 |
| `statusPresets` | `[]` | 登録した `status` と `message` の組。プロフィールごとに最大 24 件 |
| `input` | `true` | マウス・キー操作 |
| `focusKey` | `"Ctrl+Shift+Q"` | ウィンドウ切替。空ならオフ |
| `keyOverrides` | なし | 変更したキー |
| `poseKeys` | `[]` | アニメーションのキー。`clip`、`key`、`taps`、`times`（なければ、次に押すまで繰り返す） |
| `presets` | `true` | 対応アバターを自動検出 |
| `pauseGimmicksWithCamera` | `true` | カメラ使用中に専用ギミックを止める |
| `streamOutput` | `true` | ストリーム出力 |
| `cameraPreview` | `{"edge":640,"fps":10}` | プレビューの長辺と更新頻度 |
| `cameraHandles` | `{"move":100,"aim":100,"lift":100}` | カメラのハンドルの感度。10～200% |
| `poseFigure` | `"doll"` | ポーズ画面の表示。`doll`（人形）か `sticks`（棒） |
| `poseHidden` | `[]` | ポーズの 3D 画面で隠すもの。`joints`、`eyes`、`held`、`view`、`walk`、`grid` |
| `hotReload` | `false` | ホットリロード |
| `mcp`、`mcpPort` | `false`、`9231` | MCP |
| `startupHeadless` | `false` | VRChat に合わせた起動を UIなし にする |
| `unityStartupHeadless` | なし | Unity に合わせた起動を UIなし にする |
| `locale` | `""` | 表示言語。`ja` `en` `ko` `zh` `es` `pt`、空は自動 |
| `appearance` | | `theme`、`palette`、`accent`、`style`、`effects` |
| `sidebar` | `{"collapsed":false,"width":168}` | 左の一覧。幅は 140〜320。`widths` はポーズ画面のリスト・操作パネル（`poseList`、`poseInspector`）の幅、`folded` は閉じた項目とパネル |
| `library` | `[]` | 手動登録。`mode` は `auto`、`always`、`off` |

VRCQ 0.0.19 では、別ウィンドウで開くページ（`pageWindows`）と、その位置・大きさ（`windowPlaces`）を `page-windows.json` に保存します。以前の開発版で `settings.json` に保存した配置も読み込めます。

選択中のプロフィールの設定はファイルの最上位にあります。旧形式の `oscTargets` がある場合は、先頭の番号を `activeProfile` として読み込みます。次回保存時に `oscTargets` は省略されます。

自動起動の設定は Windows に登録します。

| 種類 | 登録先 |
| --- | --- |
| インストール版、ZIP 版 | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` の `VRCQ` |
| MSIX 版 | Windows の「スタートアップ アプリ」 |

## VRCQ.exe の起動オプション

| オプション | 動き |
| --- | --- |
| なし | 画面を開きます。動いていれば、それを表示します |
| `--mcp-stdio` | MCP の中継として動きます |
| `--enable-mcp` | MCP をオンにして開きます |

ほかのオプションは、自動起動や追加ウィンドウのために VRCQ が自分で使います。

## インストーラーのオプション

画面を出さずにインストールする場合は、使いたいバージョンの `VRCQ-Setup.exe` をダウンロードして、次のオプションを指定します。`VRCQ-Installer.exe` は画面からの操作が必要です。[インストールと更新](install.md)も参照してください。

| オプション | 動き |
| --- | --- |
| `/S` | 画面を出さずにインストールします |
| `/D=<パス>` | インストール先。最後に、引用符なしで書きます |

```text
VRCQ-Setup.exe /S /D=C:\Tools\VRCQ
```
