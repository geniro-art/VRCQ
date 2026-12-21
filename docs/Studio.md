# 撮影計画を作成して VRCQ で再生する

VRCQ の MCP サーバーに **撮影計画を一括で渡し、返された ID を指定して実行する**。クライアントが 1 操作ずつ待つ必要はない。カメラの経路は VRChat の Camera Dolly に、演技は現在のアバターが使える操作に渡す。計画は起動中の VRCQ に 1 件だけ保持する。再利用する場合は作成時の JSON を保存する。

## 「カメラ操作」から使う

- 左上は VRChat のカメラ映像。右には撮影、タイマー、ズーム、露出とカメラを閉じるボタンがある。タイマーは撮影を押した時点から 0〜10 秒後にシャッターを切る。「取り消す」で中止できる。
- 下段をスクロールすると、プレビューを見ながらピント、色、映り込み、音声、移動、追従などを調整できる。項目は VRChat の OSCQuery に従う。表示されない場合は VRChat で OSC を有効にし、VRCQ の「設定 → 詳細設定」で送信ポートを自動にして再検出する。
- **撮影オプション** で横向き、トリガー撮影、投げて閉じる動作を切り替える。**VRChat · Camera Dolly** にはドリー経路の表示、撮影レート、撮影時間と再生操作がまとまっている。
- 下段の **撮影計画** に MCP で用意した計画が表示される。「JSON を開く」でファイルからも読み込める。「内容を確認」で実行前に経路と演技を確認する。録画方法を変えると新しい計画 ID になる。変更は元ファイルには保存されない。
- すぐに実行するか、現地時間の開始日時を指定して「予約」を押す。リハーサルでは実際にカメラとアバターが動くので、ドリーの Capture を None にする。

画面操作だけなら MCP はオフのまま使える。計画の実行には VRChat の OSC 接続が必要。

## まず送信せずに確認する

MCP クライアントに次のように依頼できる。

> examples/Studio/portrait.json を読み、vrc_state で接続先を確認してから、内容を timeline_create の引数として渡して。返った id で timeline_preview を呼び、カメラと演技の予定を見せて。再生・予約・録画はしないで。

[12 秒の作例](../examples/Studio/portrait.json)は、全身から顔へ近づくカメラと、目線・まばたきを組み合わせた例。初期値は録画なし。座標は身長と立ち位置に合わせて調整する。実機に触れずに実行まで試すには、[シミュレーター](MCP.md#実機に送信せず試す)で `vrc_state.simulation` が `true` であることを確認する。シミュレーターでは動画ファイルは作成しない。

| MCP ツール | 使い方 |
| --- | --- |
| `camera_create_path` | `{"points":[…]}` を渡して VRChat 形式の `dolly` と長さを確認する。送信は行わない |
| `animation_create` | Unity で新しいクリップを作るためのデータを出力する。既存モーションの再生時は不要 |
| `timeline_create` | 計画全体を検証し、成功したら前の計画を入れ替えて `id` を返す。OSC の送信は行わない |
| `timeline_set_recording` | `{"id":"…","recording":"dolly"}` で録画方法を変更する。新しい `id` を使って次の操作を行う |
| `timeline_preview` | `{"id":"…"}` で元の計画と変換結果を確認する。`"live":true` を加えたときだけ実機で演技とカメラを動かす |
| `timeline_play` | `{"id":"…"}` で準備を開始し、計画の録画設定で再生する |
| `timeline_schedule` | `{"id":"…","start_at":"2030-01-02T19:00:00+09:00"}` のように日時を指定する。1 回だけ実行する |
| `timeline_status` | `{}` で状態、経過時間、実行済み操作数、エラーを確認する。`vrc_state.timeline` と SSE にも含まれる |
| `timeline_stop` | 予約の取り消し、ドリーとアバター操作の停止 |

## 計画の例

次の引数を `timeline_create` に渡す。カメラはプレイヤーを基準に動く。2 秒で表情を変えて 5 秒で戻す例で、`Expression` の数値の意味はアバターごとに異なる。

```json
{
  "duration_ms": 6000,
  "recording": "none",
  "camera": [
    {"at_ms": 0, "position": [0, 1.3, 2.4], "rotation": [0, 180, 0], "zoom": 45},
    {"at_ms": 6000, "position": [0, 1.5, 1.2], "rotation": [0, 180, 0], "zoom": 35}
  ],
  "events": [
    {"at_ms": 2000, "tool": "param:Expression", "arguments": {"value": 1}},
    {"at_ms": 5000, "tool": "param:Expression", "arguments": {"value": 0}}
  ]
}
```

- `duration_ms` は 100〜3,600,000 ミリ秒。MCP のリクエスト全体は 64 KiB まで。
- `events` は最大 512 件。時刻は 0 以上、終了時刻未満。時刻順に実行し、同時刻では記述順を保つ。名前には `tools/list` にある移動・視点・カメラ設定・アバター操作を指定する。`param:名前` は現在の書き込み用ツールを検索する短縮記法。値はそのツールの制約に従う。任意の OSC、チャット、音声、アバター変更、再帰的な計画呼び出しは指定できない。
- `camera` は省略可能。使うときは 2〜50 点、最初は 0、最後は `duration_ms`。点の間隔は 100〜60,000 ミリ秒。`position` は XYZ のメートル、`rotation` は XYZ のオイラー角（度）。任意の `zoom` は 20〜150、`focal_distance` は 0〜10、`aperture` は 1.4〜32。VRCQ が点間の時間を計算する。
- `recording` は `none`（既定）または `dolly`。`dolly` はカメラ経路付きの 60 秒以内の計画で使う。VRChat 側の Capture 設定は別途選択する。

## カメラと録画を準備する

**Camera Dolly** を使う場合は VRC+ が必要。事前に VRChat でドリーを時間ベース、ループなしにする。ほかの経路を残す場合は先に書き出す。実行すると `/dolly/Import` に経路の JSON を送るため、現在のドリー編集内容が変わる。カメラの直接座標指定は使用しない。経路の読み込みには応答がないので、VRCQ は 350 ミリ秒空けて `/dolly/Play` と演技を開始する。受信できる場合は `vrc_state.telemetry["/dolly/Play"]` で再生状態を確認できる。

**内蔵録画の設定は VRChat 側で確認する。** 通常の再生とリハーサルではドリーの Capture を None にする。Video のままだと実機でドリーを再生した時点で内蔵録画も始まる。`recording: "dolly"` を使うときだけ Capture を Video にして音声を選ぶ。内蔵録画は最長 60 秒。VRCQ では Capture の選択状態や MP4 の保存結果を確認できない。[Camera Dolly の仕様](https://wiki.vrchat.com/wiki/Camera/Camera_Dolly)

## VRChat の映像を表示する

[VRChat のカメラ](https://wiki.vrchat.com/wiki/Camera)を Stream にして、VRCQ の **設定 → 一般 → ストリーム出力** をオンにする。これは [OSC の `/usercamera/Streaming`](https://wiki.vrchat.com/wiki/OSC) で同じ PC のアプリに映像を共有するスイッチ。カメラモードの選択は `/usercamera/Mode` を使う。

Windows 版の **カメラ操作** は、メインカメラの `VRCSender1` を [Spout2 の共有テクスチャ](https://github.com/leadedge/Spout2) から読み取る。映像は同じ GPU で動くアプリ間で受け渡す。プレビューは長辺 640 ピクセル以下、音声なしで、ファイルや MCP、状態ストリームには出力しない。タブを離れると受信を止める。映像が出ないときは、VRChat と VRCQ が同じ GPU を使用しているか、ストリーム出力がオンかを確認する。

## 新しいモーションを作る

1. [お辞儀の例](../examples/Studio/bow.json)を `animation_create` の引数として渡す。出力先は Windows の `%LOCALAPPDATA%\VRCQ\Animations`。ツールはデータだけを書き出す。
2. VRCQ for Unity を導入したプロジェクトでシーン内のアバターのルートを選択し、**Geniro → longrun → VRCQ → Import animation on selected avatar** から生成した JSON を選ぶ。アバターの既存の Animator Controller と Expression Parameters を複製し、クリップと真偽値パラメーターを追加して選択したアバターに割り当てる。元アセットは維持する。
3. Unity で動作確認後にアバターをアップロードする。MCP からアップロードは行わない。新しいアバターで操作一覧を再取得し、たとえば `param:VRCQ_Bow` に `{"value":true}` を送り、約 2 秒後に `{"value":false}` で解除する。繰り返す場合は解除後 0.1 秒以上空ける。

`kind: "muscle"` は Unity の Humanoid の筋肉名と −1〜1 の値を使い、Action レイヤーを駆動する。`kind: "blendshape"` はアバターからのレンダラーの相対パスを `path` に、シェイプ名を `property` に、重みを 0〜100 で指定し、FX レイヤーを駆動する。カーブは各 2〜256 点で、0 ミリ秒から時刻の昇順に指定する。先頭は解除時のポーズにも使う。追加パラメーターはローカル用。既存の Action や表情と競合する場合があるので、アップロード前に解除動作も確認する。

## 実行と停止

予約はタイムゾーンを含む時刻で指定し、その時刻に準備を開始する。VRCQ と VRChat を起動しておく。実行中は PC の単調増加時計に合わせるため、MCP クライアントの応答待ちは生じない。スリープなどで予約を 1 秒超過した場合や、操作が 250 ミリ秒を超えて遅れた場合は中止する。

進捗と停止ボタンは **カメラ操作** の映像の右側に表示される。`timeline_stop`、`vrc_stop` でも中止できる。一時停止、切断、着替え、設定の変更でも中止する。長押しを解除し、元の値を受信できていたスイッチや数値を戻す。プレイヤーの移動距離、向き、読み込み済みのカメラ経路は元に戻らない。操作一覧の世代が変わったら計画を再作成する。
