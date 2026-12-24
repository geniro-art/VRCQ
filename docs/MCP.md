# MCP で VRChat を操作する

VRCQ は操作ごとに 1 つの MCP ツールを用意する。`vrc_state` でアバターを動かさずに接続を確認できる。

撮影用のタイムラインを作る場合は [撮影計画と録画](Studio.md) を参照。`timeline_create` と通常の `timeline_preview` は実機に送信しない。予約・実行中は `vrc_state.timeline` に進捗が入り、`vrc_stop` で予約や再生を中止できる。

**カメラ** と MCP は同じ撮影計画を共有する。プレビュー映像はデスクトップ画面の中だけで処理し、MCP には含めない。計画の録画方法を `timeline_set_recording` か画面で変更すると、新しい ID が発行される。

## 初回の接続

1. VRChat のアクションメニューで **オプション → OSC → Enabled** をオンにする。
2. Windows 側で VRCQ を起動する。**設定 → 詳細設定** で **OSC 通信** と **MCP** をオンにする。MCP の初期設定はオフ。VRCQ が起動していない場合は `VRCQ.exe --enable-mcp` で設定を保存して起動できる。
3. MCP クライアントで stdio を選び、実行ファイルに `VRCQ.exe` の絶対パス、引数に `--mcp-stdio` を登録する。WSL でビルドした場合も Windows 側の実行ファイルを指定する。

`--mcp-stdio` は Windows 上で動く中継プロセス。起動中の VRCQ に同じ PC 内で接続する。WSL の NAT 環境でも LAN へのポート公開は不要。VRCQ を移動した場合は登録先も変更する。MSIX 版では `%LOCALAPPDATA%\Microsoft\WindowsApps\VRCQ.exe` を実際の絶対パスに直して指定する。

## 操作例

| やりたいこと | ツール | 引数の例 |
| --- | --- | --- |
| 状態を見る | `vrc_state` | `{}` または `{"prefix":"Sample/"}` |
| 右を向く | `vrc_look_right` | `{"duration_ms":300}` |
| 上を向く | `vrc_look_up` | `{"duration_ms":100}` |
| ゆっくり左を向く | `vrc_look_horizontal` | `{"value":-0.35,"duration_ms":250}` |
| 少し下を向く | `vrc_look_vertical` | `{"value":-0.25,"duration_ms":150}` |
| 前に進む | `vrc_vertical` | `{"value":1,"duration_ms":400}` |
| 右に移動する | `vrc_horizontal` | `{"value":0.5,"duration_ms":200}` |
| ジャンプする | `vrc_jump` | `{}` |
| 右手でつかむ | `vrc_grab_right` | `{"duration_ms":750}` |
| 目の高さを指定する | `vrc_eye_height` | `{"metres":1.6}` |
| 目線を右へ向ける | `vrc_eye_center_pitch_yaw` | `{"pitch":0,"yaw":15}` |
| 頭のトラッカーの回転を送る | `vrc_tracker_head_rotation` | `{"x":0,"y":15,"z":0}` |
| チャットの下書きを開く | `vrc_chat_draft` | `{"text":"こんにちは"}` |
| MCP で押し続けている入力をすべて離す | `vrc_stop` | `{}` |

- **視点**には `vrc_look_left`、`vrc_look_right`、`vrc_look_up`、`vrc_look_down` と 2 本の軸が使える。軸の値は −1〜1。水平は正で右、垂直は正で上を向く。入力の強さと時間を指定する方式で、回転角はゲーム側の感度や VR モードに左右される。目線、トラッカー、撮影用カメラは別々に操作する。
- **長押し**の `duration_ms` は 0〜5000 の整数。省略時は 200 ミリ秒で自動解除する。0 は即時解除。軸の `value` を 0 にしても解除できる。異なる入力を重ねて実行でき、パネルやキーで押している操作は優先される。
- **停止**には `vrc_stop` を使う。変更済みのスイッチ、スライダーや送信済みのチャットは元に戻らない。VRCQ のタイトルバーの **停止** で新しい操作も止められる。MCP をオフにすると状態配信も終了する。
- **チャット・音声**の `vrc_chat_send` はほかのプレイヤーに即時送信する。引数は `text` と任意の `sound`。下書きと送信は合計で 1.5 秒に 1 回、本文は UTF-16 で 1〜144 コード単位まで。`vrc_chat_typing` は入力中表示、`vrc_voice` はマイクのミュート状態に影響する。信頼できるクライアントだけに接続を許可する。

## 自動生成されるツール

現在の一覧と型・範囲は MCP の `tools/list` で確認できる。利用可能な操作が変わると `notifications/tools/list_changed` が届く。アバターを変更しても一覧が更新されないクライアントでは再接続する。

- `vrc_*` は VRCQ のボタンと軸、両手の使用・ドロップ、持ち物の移動や回転、走行、着席、メニュー、目線、頭と 1〜8 番のトラッカー、チャットなどを含む。[VRChat の OSC 入力](https://docs.vrchat.com/docs/osc-as-input-controller)が利用できる条件はモードやワールドによって異なる。
- `av_*` は現在有効なパネル操作や、[アバターパラメーター](https://docs.vrchat.com/docs/osc-avatar-parameters)のうち OSCQuery で書き込み可能と判定した項目から生成する。説明には元の名前と OSC アドレスが入る。末尾の識別子はアバターや操作の定義に依存する。切り替え後は必ず最新の名前を使う。
- スイッチは `{"value":true}` や `{"value":false}`、数値は `{"value":0.5}` のように指定する。割り当てがある場合は ADS などの長押しと、単発・リロードなどの 1 回ごとの操作が別々のツールになる。単発操作の引数は `{}`。
- 送信ポートが自動の場合、実行中の VRChat が OSCQuery で書き込みを許可している対応機能も加わる。[カメラ](https://docs.vrchat.com/docs/vrchat-202533)の `vrc_camera_mode`、`vrc_camera_zoom`、`vrc_camera_capture`、ドリー再生、デバッグ表示、`vrc_change_avatar` など。アバターの切り替えには `id` に `avtr_` で始まる ID を渡す。
- `vrc_state.cameraOpen` は VRChat がカメラモード 1 以上を報告したときに `true` になる。実際の停止状態は `gimmicksPausedByCamera` で確認する。**設定 → 一般** の一時停止がオン（既定）のとき、ゲーム内での起動を検出すると登録済みギミックの長押しを解除し、新しい操作はエラーを返す。VRCQ からカメラを起動して同じモードが返ってきただけのときや、Spout だけをオンにしたときは停止しない。
- 任意の OSC アドレス、OS のキー入力、任意のファイルパス、バイナリデータの送信は公開しない。ドリーには検証した経路の JSON だけを送る。書き込みの結果が `sent` なら VRCQ が OSC を送信済み。ゲーム側での反映は、取得可能な項目について `vrc_state` で確認する。

## 状態ストリーム

`vrc_state` と MCP リソース `vrcq://avatar/state` は最新の状態を返す。継続して受信するアプリは Windows 側の `GET http://127.0.0.1:9231/events` を購読する。SSE の `state` イベントが接続直後と更新時に届く。各イベントは状態全体を含む。配信は最大毎秒 20 回で、遅いクライアントには途中の更新をまとめて届ける。

| フィールド | 内容 |
| --- | --- |
| `connected`, `osc`, `paused`, `simulation` | 接続、OSC 設定、一時停止、シミュレーターかどうか |
| `avatar`, `generation` | アバター ID、操作一覧の世代 |
| `params` | OSC または OSCQuery から得た値。未確認の送信値や書き込み専用の初期値は含めない。`prefix` はこの項目だけに適用する |
| `telemetry` | カメラ設定や姿勢、頭・手首の姿勢、目の高さなど、取得できた OSC パスごとの値の配列 |
| `receive`, `remote`, `rx`, `tx` | OSC 受信ポート、送信先ポート、受信数、送信数 |
| `mcpHeld` | MCP が時間指定で押しているアドレス |

自動検出では接続時、アバター変更時、再検出時と約 60 秒ごとに OSCQuery の一覧から状態を取得し、間に届く OSC メッセージで更新する。静止中は受信数が増えない場合がある。更新が来ない場合は **設定 → 詳細設定** の受信ポートと VRChat の OSC 設定を確認する。VRChat の画面映像や音声は含まない。

Windows PowerShell で接続状況と受信・送信数だけを表示する例。Ctrl+C で終了する。ポートを変更した場合は下記 URL も変更する。

```powershell
$client = [Net.WebClient]::new()
$client.Proxy = $null
$client.Headers['Authorization'] = 'Bearer ' + [IO.File]::ReadAllText("$env:LOCALAPPDATA\VRCQ\mcp.token")
try {
    $reader = [IO.StreamReader]::new($client.OpenRead('http://127.0.0.1:9231/events'))
    while ($null -ne ($line = $reader.ReadLine())) {
        if ($line.StartsWith('data: ')) {
            $line.Substring(6) | ConvertFrom-Json | Select-Object connected, simulation, rx, tx
        }
    }
} finally {
    if ($reader) { $reader.Dispose() }
    $client.Dispose()
}
```

## HTTP で直接接続する場合

VRCQ は IPv4 の `127.0.0.1` だけで待ち受ける。初回起動時に作成した認証用の `%LOCALAPPDATA%\VRCQ\mcp.token` は共有しない。状態にはアバター ID や姿勢が含まれる。HTTP クライアントはすべてのリクエストに `Authorization: Bearer <token>` を付ける。

HTTP を使う場合は、MCP クライアントに **設定 → 詳細設定 → MCP** に表示された URL（初期値は `http://127.0.0.1:9231/mcp`）と認証情報を設定する。URL 横の **編集** でポートを変更できる。stdio と HTTP はどちらか一方を登録する。

- [Streamable HTTP](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports) の `POST /mcp` は JSON-RPC 2.0 を受け取る。`Content-Type: application/json` と `Content-Length` が必要。本文は最大 64 KiB。対応バージョンは `2025-11-25`、`2025-06-18`、`2025-03-26`。
- `GET /mcp` は MCP のツール一覧の変更通知を配信する。VRChat の状態は別の `GET /events` で購読できる。

## 実機に送信せず試す

リポジトリのルートで次を実行する。

```sh
pnpm install --frozen-lockfile
pnpm preview 5173 9232
```

[プレビュー画面](http://127.0.0.1:5173/#advanced) と MCP のシミュレーターが起動する。接続先は `http://127.0.0.1:9232/mcp`。端末に表示された一時ディレクトリの `VRCQ/mcp.token` を使用し、まず `vrc_state` の `simulation` が `true` であることを確認する。送信先はこのプレビュー専用の UDP ソケット。
