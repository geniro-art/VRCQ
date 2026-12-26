VRCQ の状態は、呼び出して 1 回だけ受け取ることも、変わるたびに受け取り続けることもできます。

| 方法 | 向いている使い方 |
| --- | --- |
| `vrc_state` ツール | AI クライアントが必要なときに見る |
| リソース `vrcq://avatar/state` | MCP クライアントが読む |
| `GET /events` | 自作のソフトが変化を受け取り続ける |

## 接続と認証

VRCQ は IPv4 の `127.0.0.1` だけで待ち受けます。初期設定の URL は次のとおりです。

```text
http://127.0.0.1:9231/mcp
http://127.0.0.1:9231/events
```

ポートは、**設定 → 詳細設定 → MCP** の **編集** で変えられます。1024〜65535 の範囲です。

すべてのリクエストに、認証のヘッダーを付けます。値は `%LOCALAPPDATA%\VRCQ\mcp.token` に入っている 64 文字の 16 進数です。

```text
Authorization: Bearer <mcp.token の中身>
```

## 状態の内容

| フィールド | 内容 |
| --- | --- |
| `connected`、`osc`、`paused` | 接続、OSC の設定、一時停止 |
| `simulation` | シミュレーターなら `true` |
| `avatar`、`generation` | アバター ID、操作一覧の世代。一覧が変わると増えます |
| `params` | VRChat から届いた値。確かめられていない送信値は含みません。`prefix` はここだけに効きます |
| `telemetry` | カメラの設定や姿勢、頭と手首の姿勢、目の高さなど。OSC のパスごとに値の配列が入ります |
| `cameraOpen`、`gimmicksPausedByCamera` | カメラが開いているか、ギミックが止まっているか |
| `timeline` | 撮影計画の進み具合 |
| `receive`、`remote` | OSC の受信ポート、送信先のポート |
| `rx`、`tx` | 受信した数、送信した数 |
| `mcpHeld` | MCP が押しているアドレス |
| `disabledProfiles` | オフにしている専用ギミック |
| `dollyImport` | ドリーの読み込みを VRChat が受け付けるか |

VRChat の画面の映像と音声は含みません。

自動検出では、接続したとき、着替えたとき、約 60 秒ごとに OSCQuery から値を取り直します。その間は、届いた OSC で更新します。アバターが止まっていると、受信数が増えないことがあります。

## 状態ストリーム

`GET /events` は Server-Sent Events です。つないだ直後と、状態が変わったときに `state` イベントが届きます。

- 1 つのイベントに、状態の全体が入ります。
- 届くのは最大で毎秒 20 回です。受け取りが遅いと、途中の状態をまとめます。
- 変化がないときは、5 秒ごとに空のコメントを送ります。

Windows PowerShell で、接続状況と受信・送信の数を表示する例です。`Ctrl` + `C` で終わります。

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

## HTTP の MCP

[Streamable HTTP](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports) に対応しています。

| エンドポイント | 内容 |
| --- | --- |
| `POST /mcp` | JSON-RPC 2.0 のリクエスト |
| `GET /mcp` | ツール一覧の変更通知（SSE） |
| `GET /events` | 状態ストリーム（SSE） |

- `Content-Type: application/json` と `Content-Length` が必要です。本文は 64 KiB までです。
- 対応するプロトコルは `2025-11-25`、`2025-06-18`、`2025-03-26` です。
- 1 つの接続で 1 つのリクエストを受け付け、応答の後に閉じます。
- 同時に処理するのは 24 接続までです。

## エラー

| 応答 | 原因 |
| --- | --- |
| 400 | リクエストの形式、またはプロトコルのバージョンが違います |
| 401 | `Authorization` がない、または合いません |
| 403 | `Host` か `Origin` がこの PC のものではありません |
| 404、405 | パスかメソッドが違います |
| 411 | `Content-Length` がありません |
| 413 | 本文が 64 KiB を超えています |
| 415 | `Content-Type` が JSON ではありません |
| 431 | ヘッダーが大きすぎるか、届くのに時間がかかりました |
| 503 | 混み合っています。少し待ってやり直します |

ツールの引数が違うときは、JSON-RPC の `-32602` を返します。VRCQ の処理が 2 秒以上遅れたリクエストは、実行せずに捨てます。遅れて急に動くのを防ぐためです。
