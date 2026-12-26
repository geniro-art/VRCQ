撮影計画は、カメラの動きと演技をまとめた 1 つの JSON です。[カメラ](camera.md)の画面で開くか、MCP の `timeline_create` に渡して使います。撮影の手順は [撮影計画](shots.md)にあります。

## 例

6 秒かけて近づきながら、2 秒目に表情を変え、5 秒目に戻します。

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

`Expression` の数字の意味は、アバターごとに違います。

全身から顔へ寄る 12 秒の例が [portrait.json](https://github.com/geniro-art/VRCQ/blob/main/examples/Studio/portrait.json) にあります。身長と立つ位置に合わせて、座標を直してください。

## 全体

| 項目 | 必須 | 規則 |
| --- | --- | --- |
| `duration_ms` | はい | 100〜3,600,000。全体の長さ（ミリ秒） |
| `recording` | | `none`（初期値）または `dolly` |
| `camera` | | カメラの点。2〜50 個 |
| `events` | | 演技。512 個まで |

`dolly` は VRChat の録画を使います。カメラの経路があり、長さが 60 秒以内のときに選べます。

画面から開くファイルは 256 KB まで、MCP のリクエストは全体で 64 KiB までです。

## カメラの点

| 項目 | 必須 | 規則 |
| --- | --- | --- |
| `at_ms` | はい | 最初は 0、最後は `duration_ms`。点の間は 100〜60,000 |
| `position` | はい | `[x, y, z]`。プレイヤーを基準にしたメートル |
| `rotation` | はい | `[x, y, z]`。オイラー角（度） |
| `zoom` | | 20〜150 |
| `focal_distance` | | 0〜10 |
| `aperture` | | 1.4〜32 |

点と点の間は、VRChat のドリーがなめらかにつなぎます。プレイヤーの正面 2 メートルから顔を撮るなら、`position` を `[0, 1.5, 2]`、`rotation` を `[0, 180, 0]` にするのが目安です。

## 演技

| 項目 | 規則 |
| --- | --- |
| `at_ms` | 0 以上、`duration_ms` 未満 |
| `tool` | [MCP ツール](mcp-tools.md)の名前、または `param:パラメーター名` |
| `arguments` | そのツールの引数 |

- 時刻の順に実行します。同じ時刻なら、書いた順です。
- `param:パラメーター名` を使うと、アバターごとに変わるツール名を調べずに済みます。値の型と範囲は、元のツールと同じです。
- 使えるのは、移動、視点、目線、トラッカー、カメラの設定、アバターの操作です。
- チャット、音声、着替え、ほかの撮影計画の呼び出しは使えません。

## AI クライアントに頼む

送信せずに内容だけを確かめる頼み方の例です。

> examples/Studio/portrait.json を読み、vrc_state で接続先を確認してから、内容を timeline_create の引数として渡して。返った id で timeline_preview を呼び、カメラと演技の予定を見せて。再生・予約・録画はしないで。

| ツール | 引数の例 |
| --- | --- |
| `camera_create_path` | `{"points":[…]}` |
| `timeline_set_recording` | `{"id":"…","recording":"dolly"}` |
| `timeline_preview` | `{"id":"…"}`。`"live":true` を足すと実際に動きます |
| `timeline_play` | `{"id":"…"}` |
| `timeline_schedule` | `{"id":"…","start_at":"2030-01-02T19:00:00+09:00"}` |

`start_at` にはタイムゾーンを書きます。録画方法を変えると `id` も変わるので、次からは新しいものを使います。計画は VRCQ の画面と共有され、1 件だけ保持します。使い回すときは、JSON を保存しておいてください。

## 実行のしくみ

1. ドリーの経路を VRChat の `/dolly/Import` に送ります。今ある経路は上書きされます。
2. VRChat から完了の返事は来ないので、350 ミリ秒待ちます。
3. `/dolly/Play` と演技を同時に始めます。
4. 演技を PC の時計に合わせて送ります。AI クライアントの返事は待ちません。
5. 終わると、押していた入力を離し、変えた値を戻します。

操作が 250 ミリ秒を超えて遅れると、そこで中止します。予約した時刻を 1 秒過ぎても始められなければ、予約を取り消します。

次のときも中止します。

- 切断、一時停止、着替え、設定の変更
- `timeline_stop` か `vrc_stop` が呼ばれたとき

戻すのは、始める前の値が届いていたスイッチと数値だけです。移動した距離、体の向き、ドリーの経路は戻りません。着替えなどで操作の一覧が変わったら、計画を作り直してください。

カメラの仕様は、VRChat Wiki の [Camera Dolly](https://wiki.vrchat.com/wiki/Camera/Camera_Dolly) も参考になります。
