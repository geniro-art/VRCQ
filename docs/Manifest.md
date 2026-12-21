# VRCQ manifest 1

商品作者は `Lantern.prefab` と同じ場所に `Lantern.vrcq.json` と各 .meta を入れて配布する。VRCQ for Unity がアップロード対象の有効な Prefab を調べ、Windows へのアップロード成功時にローカルでアバター ID と対応付ける。利用者が設定をコピーしたり、商品ごとに C# を追加したりする必要はない。Prefab は OSC を使わなくても動作するように作る。

デスクトップ版には `VRCQ.exe` と同じ階層の `Manifests` に置いた設定を検出する仕組みもある。Unity の登録と同じ設定があるときは Unity の登録を一度だけ使う。

`Manifests` は起動時、設定変更時、再検出時、アバター切り替え時と、OSC 有効中の約2秒ごとに設定を再読込する。対象は直下の `*.vrcq.json` で、ファイル名順に最大64件。ファイルごとに検証し、壊れたファイルだけをスキップする。自動検出には `requires` または `avatar` が必要。配布物は固有のパラメーター名で判別できるようにする。

```json
{
  "version": 1,
  "name": "Lantern",
  "requires": ["Lantern/Light"],
  "controls": [
    {"label":"Light", "kind":"toggle", "address":"/avatar/parameters/Lantern/Light"},
    {"label":"Lift", "kind":"hold", "address":"/avatar/parameters/Lantern/Lift"},
    {"label":"Glow", "kind":"float", "address":"/avatar/parameters/Lantern/Glow", "min":0, "max":1}
  ],
  "bindings": {
    "Lantern/Light": "F8",
    "Lantern/Lift": "MouseLeft"
  }
}
```

| 項目 | 規則 |
| --- | --- |
| version | 整数 1 |
| name と label | 1〜64 文字 |
| avatar | 省略可。個人用の特定アバター ID を指定する場合だけ使用する。配布物には含めない |
| requires | VRChat から全項目を受信すると一致するパラメーター名の一覧。最大64件。配布設定では1件以上を指定する |
| controls | 1〜64 件。1ファイル内のアドレスの重複は禁止 |
| address | ビルド後の完全な /avatar/parameters/… の名前。大文字小文字を区別する。ワイルドカード不可 |
| kind | hold は押下中だけ true、toggle は押すたびに bool が反転。int と float はスライダー |
| optional | hold と toggle で `true` にすると、対応する Bool を確認した場合だけ操作を表示。旧版アバターにない機能に使用 |
| bindings | 初期の割り当て。キーは `/avatar/parameters/` を除いたパラメーター名。hold と toggle はキー名、int は下記の整数操作を指定。controls にない名前や float は指定不可 |
| キー名 | MouseLeft、MouseRight、MouseMiddle、Mouse4、Mouse5、Space、Alt（左右共通）、F1〜F12、Q、E、Digit1〜Digit3（数字列の 1〜3）。未指定なら画面だけで操作 |
| min と max | 数値の下限と上限。既定は 0 と 1。int では両方を整数にする |

この形式は操作の定義だけを受け付ける。送信先、外部プログラム、スクリプト、起動設定、入力の許可は指定できない。マウスとキーの利用は PC 側で一度だけ許可する。同じキーを複数の異なるパラメーターに割り当てた場合は同時に動作する。

物理入力は VRChat が最前面で接続中のときに限り、現在のアバターで確認できた割り当てだけを読み取る。Unity 登録や「常に優先」で画面に操作が表示されていても、指定した `avatar` と `requires` がすべて一致し、操作先ごとに OSC または OSCQuery で型を確認するまでキーを読まない。hold と toggle の操作先には Bool が必要。手動送信した値は確認に使わない。

## 個人のキー変更

「設定 → 一般 → マウス・キー操作 → 割り当て」で操作ごとにキーを変更する。個人設定では上記に加えて A〜Z と数字列 0〜9 を選べる。「割り当てなし」でキー操作を無効にしてもパネルから操作できる。行末の矢印でその操作を、「この設定を初期化」で選択中の製品を配布時の設定に戻す。「保存」で確定する。

変更分だけを PC の `settings.json` の `keyOverrides` に保存する。識別には `name`、明示された `avatar`、パラメーター名、操作の種類とパルスの `value` を使う。表示名や順序を変えても割り当ては引き継がれる。新しい操作には配布ファイルの初期値が使われる。

以前の hold と toggle の `controls[].key` も読める。同じ操作の `bindings` との併記は不可。従来の `*.bindings.json` は `bindings` が空で整数操作が 1 件だけの同名プロファイルで読み込む。

## デスクトップの整数操作

[Longrun.vrcq.json](../examples/Longrun.vrcq.json) では `bindings.LR_Desktop` に ADS、発砲、リロードの初期キーと送信値をまとめ、装備・リーン・倍率の操作にそれぞれ初期キーを指定している。1 つの整数操作でキーとパルスの `value` は重複させない。

- `when` は requires に含まれる別の整数パラメーター。値が `enabled` のいずれかで、操作先が整数かつ VRMode が未受信または 0 のときに操作できる。
- longrun 専用のマウスとキーはデスクトップ用。VR モード中や、アバターから `LR_Battle` がオフと通知されたときには読み取らない。ほかの設定で必要なボタンは引き続き利用できる。
- `modifier` のキーを押している間は value、それ以外は `rest`。パネルでは押すたびに切り替わる。
- `pulses` は1〜8件。押したときに value を約100 ms 送る。modifier が有効なら指定がある場合に限り modified を使う。その後、現在の modifier に対応する値に戻す。全ての値と解除用の 0 は操作先の範囲に収める。
- 整数操作のキーには上記の一覧に加えて T が使える。longrun のリロードは T に割り当てる。装備中のキーは通常の hold や toggle より優先する。装備解除、着替え、一時停止、操作元のフォーカス喪失では使用中の操作に 0 を送る。

## 選択の順序

同一アドレスの競合だけを以下の順で解決する。残りの操作は併用できる。

1. 「常に優先」で登録した手動設定。アバターや requires の自動照合を省略する。
2. Unity が選択中のアバター ID に紐づけたプレハブ。ID 一致で有効になるため、まだ値が届いていないパラメーターも使える。
3. 手動ライブラリの自動設定で avatar が一致するもの。
4. avatar がなく requires が一致する自動設定。両方を省略した場合は全アバターで有効になる。
5. `Manifests` 内の設定。指定した avatar と requires の両方を満たすものを選ぶ。ID 付きが先で、同順位ならファイル名順。観測済みの操作先の型が定義と異なる場合は対象外。同じ内容を手動登録した場合は「無効」も含めて手動側の選択が適用される。

手動同士の同順位では後から登録した項目を優先する。Unity 同士では最初の項目を使う。競合は画面に表示する。1アバターあたり最大256操作。設定ファイル1個および Unity の登録データ全体はそれぞれ512 KiB以内。

## Unity からの書き出しを使う場合

`VRCQ.zip` 同梱の VRCQ for Unity は、同じフォルダーの `Lantern.prefab` と `Lantern.vrcq.json` を組にして使える。[Inspector からの書き出し](../unity/README.md)にも対応する。「設定 → 一般 → 対応アバターを自動検出」で同梱設定とアバター ID 別の設定をまとめて切り替える。オフにしてもファイルは残り、手動登録と OSCQuery は引き続き使える。

Unity は SDK の成功イベントを受けたときに、その Windows ユーザーの `%LOCALAPPDATA%\VRCQ\Avatars\<avatar-id>.json` を更新する。内容は version、avatar、manifests 配列だけ。アプリが動いていなくても登録できる。プレハブをすべて外して再ビルドすると、その ID の Unity 登録だけが削除される。

## 実行時の検出

VRChat の [/avatar/change](https://docs.vrchat.com/docs/osc-avatar-parameters) と [OSCQuery](https://github.com/vrchat-community/osc/wiki/OSCQuery) から ID とパラメーターを取得する。VRCQ 自身が送った操作の表示値は照合条件に含めない。同じ ID で再アップロードした場合も、新たに取得した一覧から消えたパラメーターを照合対象から外す。

Windows の自動検出では、同じセッションの VRChat が 127.0.0.1 で待ち受けている TCP ポートを調べる。候補が1つで、OSCQuery のサービス名が VRChat と一致した場合だけ一覧を取得する。VRCQ は OSCQuery のクライアントとしてのみ動作し、mDNS は起動しない。[MCP サーバー](MCP.md)を明示的に有効にした場合だけ、別の TCP ポートで localhost からの HTTP 接続を受け付ける。マニフェストからは有効にできない。

接続時、着替え通知を受けたとき、手動で「再検出」を押したときに一覧を取得する。安定して接続している間は、通知の取りこぼしに備えて約60秒ごとに再取得する。15秒間 OSC を受信しなければ、軽量な HOST_INFO で接続を確認する。ポートが変わった場合は一覧も更新する。

「設定 → 詳細設定」に OSC 通信の切り替え、送信ポート、通信モニターがある。再検出はどの画面でも右上から実行できる。通信モニターの OSC RX は届いたメッセージ数、TX は送信数を表す。OSCQuery HTTP は VRCQ が VRChat に送った照会数で、括弧内の「一覧」はそのうちパラメーター一覧を要求した回数。照会数は OSC 通信を開始し直すとリセットされる。

標準の宛先は 127.0.0.1 の UDP 9000 で、受信は 9001 を優先する。使用中なら動的ポートに切り替える。動的ポートは VRChat に自動通知されないため、装備変更などの通知が届かない場合は 9001 を使用するアプリを閉じ、VRCQ の OSC 通信を入れ直す。旧設定に mdns が残っていても無視する。

UDP には到達保証がない。モニターの TX は送信した記録で、ゲームの受信確認ではない。通信ログは直近60件をメモリにだけ保持し、チャットの内容と着替え通知の ID はモニターで伏せる。
