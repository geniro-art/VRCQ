VRCQ は、値の送受信に OSC、使える操作を調べるのに OSCQuery を使います。どちらも VRChat の標準機能です。

## ポート

| 用途 | 初期値 | 方式 |
| --- | --- | --- |
| VRChat への送信 | 9000 | UDP |
| VRChat からの受信 | 9001 | UDP |
| OSCQuery | VRChat が決めます | TCP |
| MCP | 9231 | TCP。オンのときだけ |

すべて `127.0.0.1` だけを使います。起動プロフィールの番号が n なら、送信は 9000 + 2n、受信は 9001 + 2n です。

9001 がほかのソフトに使われているときは、空いているポートで受信します。VRChat はそのポートを知らないので、着替えなどの知らせは届きません。この場合は、約 60 秒ごとの OSCQuery で追いつきます。

## 自動検出

1. 同じ Windows セッションで動いている VRChat を探します。
2. その VRChat が `127.0.0.1` で待ち受けている TCP ポートを調べます。
3. OSCQuery のサービス名が VRChat のものか確かめます。
4. パラメーターの名前、型、書き込みの可否を読みます。

VRCQ は OSCQuery のクライアントとしてだけ動きます。自分のサービスを公開せず、mDNS も使いません。

| 状況 | 間隔 |
| --- | --- |
| VRChat を探している | 5 秒 |
| アバターを読み込んでいる | 2 秒 |
| 15 秒間なにも届かない | `HOST_INFO` で接続を確かめます |
| つながっている | 約 60 秒ごとに一覧を取り直します |

**送信ポート** に番号を入れると、0 番のプロフィールでは OSCQuery を使いません。Expression Menu、カメラの設定、組み込まれた設定は使えなくなります。

## 接続の判定

OSCQuery の応答があるか、8 秒以内に OSC が届いていれば、つながっているとみなします。

## 送る値

| 種類 | アドレス |
| --- | --- |
| アバターのパラメーター | `/avatar/parameters/…` |
| 着替え | `/avatar/change` |
| 目の高さ | `/avatar/eyeheight` |
| ボタンと軸 | `/input/…` |
| チャット | `/chatbox/input`、`/chatbox/typing` |
| 目線、トラッカー | `/tracking/eye/…`、`/tracking/face/v1`、`/tracking/trackers/…` |
| カメラ | `/usercamera/…` |
| ドリー | `/dolly/…` |

複数の VRChat につないでいるときは、選んだすべてに同じ値を送ります。`/avatar/change` だけは、表示している 1 つに送ります。

VRChat の説明は、[OSC の概要](https://docs.vrchat.com/docs/osc-overview)、[アバターパラメーター](https://docs.vrchat.com/docs/osc-avatar-parameters)、[入力](https://docs.vrchat.com/docs/osc-as-input-controller)にあります。

## 届いた確認はない

UDP には、相手が受け取ったことを知る仕組みがありません。通信モニターの TX は、送った記録です。スイッチの表示は、VRChat から値が返ってきたときに合わせ直します。

## 受け取る値の検査

この PC 以外から届いた OSC は捨てます。大きすぎる、深すぎる、形式が違うメッセージも捨てます。数の制限は [上限の一覧](limits.md)にあります。
