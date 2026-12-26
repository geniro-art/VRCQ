MCP は、AI クライアントなどが外部のソフトを操作するための共通の仕組みです。VRCQ の MCP をオンにすると、「右を向いて」「この動きで撮って」といった依頼を、クライアントから実行できます。

最初はオフです。使わない人は設定する必要はありません。

```callouth 信頼できるクライアントだけをつないでください
つないだクライアントは、アバターを動かし、ほかの人に見えるチャットを送れます。`mcp.token` は合い言葉です。だれにも渡さないでください。
```

## つなぐ

1. VRChat で OSC をオンにします。[VRChat とつなぐ](connect.md)を見てください。
2. VRCQ の **設定 → 詳細設定** で **MCP** をオンにします。
3. MCP クライアントに、次の内容を登録します。

| 項目 | 入力するもの |
| --- | --- |
| 方式 | stdio |
| コマンド | `VRCQ.exe` の絶対パス |
| 引数 | `--mcp-stdio` |

設定ファイルに書くクライアントでは、多くの場合、次の形になります。`<ユーザー名>` は自分のものに変えてください。

```json
{
  "mcpServers": {
    "vrcq": {
      "command": "C:\\Users\\<ユーザー名>\\AppData\\Local\\Programs\\VRCQ\\VRCQ.exe",
      "args": ["--mcp-stdio"]
    }
  }
}
```

MCP で操作するには、VRCQ の本体も起動しておく必要があります。`--mcp-stdio` は、クライアントと本体の間を中継するだけのプログラムです。

- WSL の中のクライアントでも、Windows 側の `VRCQ.exe` を指定します。ポートを公開する必要はありません。
- VRCQ の場所を移したら、登録も直します。
- MSIX 版では `%LOCALAPPDATA%\Microsoft\WindowsApps\VRCQ.exe` を、実際の絶対パスに直して指定します。
- `VRCQ.exe --enable-mcp` で起動すると、MCP をオンにした状態で開きます。

HTTP で直接つなぐこともできます。[状態ストリームと HTTP](mcp-stream.md)を見てください。stdio と HTTP は、どちらか片方だけを登録します。

## 最初に試す

クライアントに、次のように頼んでみてください。

> vrc_state で VRChat の状態を確認して、つながっているか教えて。まだ何も動かさないで。

`connected` が `true` なら準備完了です。次は少しだけ動かします。

> 右を 0.3 秒だけ向いて。

## よく使う操作

| やりたいこと | ツール | 引数の例 |
| --- | --- | --- |
| 状態を見る | `vrc_state` | `{}` または `{"prefix":"Sample/"}` |
| 右を向く | `vrc_look_right` | `{"duration_ms":300}` |
| ゆっくり左を向く | `vrc_look_horizontal` | `{"value":-0.35,"duration_ms":250}` |
| 少し下を向く | `vrc_look_vertical` | `{"value":-0.25,"duration_ms":150}` |
| 前に進む | `vrc_vertical` | `{"value":1,"duration_ms":400}` |
| 右に移動する | `vrc_horizontal` | `{"value":0.5,"duration_ms":200}` |
| ジャンプする | `vrc_jump` | `{}` |
| 右手でつかむ | `vrc_grab_right` | `{"duration_ms":750}` |
| 目の高さを変える | `vrc_eye_height` | `{"metres":1.6}` |
| 目線を右へ向ける | `vrc_eye_center_pitch_yaw` | `{"pitch":0,"yaw":15}` |
| 頭のトラッカーを回す | `vrc_tracker_head_rotation` | `{"x":0,"y":15,"z":0}` |
| チャットの下書きを開く | `vrc_chat_draft` | `{"text":"こんにちは"}` |
| 押している入力をすべて離す | `vrc_stop` | `{}` |

すべてのツールは [MCP ツール一覧](mcp-tools.md)にあります。撮影には [撮影計画の JSON](Studio.md)を使います。

## 止める

- `vrc_stop` は、MCP が押している入力と、撮影計画を止めます。変えたスイッチや、送ったチャットは戻りません。
- VRCQ の左下の鎖をオフにすると、すべての送信が止まります。
- **MCP** をオフにすると、クライアントとの接続が切れます。

長押しは、指定した時間がたつと自動で離します。クライアントが途中で止まっても、押したままにはなりません。

## 実機に送らずに試す

開発用の[シミュレーター](development.md)にも MCP があります。VRChat を起動せずに、ツールの呼び方や撮影計画を試せます。
