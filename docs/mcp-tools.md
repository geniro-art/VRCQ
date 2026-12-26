VRCQ の MCP ツールは、操作ごとに 1 つずつ分かれています。使えるツールは、VRChat の状態と着ているアバターで変わります。最新の一覧と引数の型は、`tools/list` で確かめてください。

一覧が変わると `notifications/tools/list_changed` が届きます。着替えても一覧が変わらないクライアントでは、つなぎ直してください。

## 共通の決まり

| 引数 | 内容 |
| --- | --- |
| `duration_ms` | 押している時間。0〜5000 の整数。省略すると 200 |
| `value` | 送る値。型と範囲はツールごとに決まっています |

- `duration_ms` に 0 を渡すと、すぐに離します。軸は `value` を 0 にしても止まります。
- 違う入力は重ねて実行できます。
- 画面やキーで押している操作は、MCP より優先します。
- 結果が `sent` なら、VRCQ が OSC を送ったという意味です。ゲームが反映したかどうかは、`vrc_state` で確かめます。

## 状態と停止

| ツール | 動き |
| --- | --- |
| `vrc_state` | 状態を返します。`prefix` でパラメーターを絞れます |
| `vrc_stop` | 撮影計画、ドリー、MCP が押している入力を止めます |

## 移動と視点

| ツール | 動き |
| --- | --- |
| `vrc_vertical` | 前（正）、後ろ（負） |
| `vrc_horizontal` | 右（正）、左（負） |
| `vrc_look_horizontal` | 右を向く（正）、左を向く（負） |
| `vrc_look_vertical` | 上を向く（正）、下を向く（負） |
| `vrc_move_forward`、`_backward`、`_left`、`_right` | 移動のボタン |
| `vrc_look_left`、`_right`、`_up`、`_down` | 視点のボタン |
| `vrc_comfort_left`、`_right` | VR のスナップターン |
| `vrc_jump`、`vrc_run` | ジャンプ、走る |

軸の `value` は −1〜1 です。入力の強さと時間を指定するもので、回る角度は VRChat の感度や VR モードで変わります。ゲーム内でカメラを開いている間、VRChat は移動、視点、ジャンプを受け付けないことがあります。`vrc_camera_mode` では、閉じたカメラを開けません。

## 手と持ち物

| ツール | 動き |
| --- | --- |
| `vrc_grab_left`、`vrc_grab_right` | つかむ |
| `vrc_use_left`、`vrc_use_right` | 使う |
| `vrc_drop_left`、`vrc_drop_right` | 離す |
| `vrc_use_axis_right`、`vrc_grab_axis_right` | 右手の入力を強さで指定 |
| `vrc_move_hold_fb` | 持っている物を前後に動かす |
| `vrc_spin_hold_cw_ccw`、`_ud`、`_lr` | 持っている物を回す |

手の操作は、主に VR モードで働きます。

## 体、目線、トラッカー

| ツール | 引数 |
| --- | --- |
| `vrc_eye_height` | `metres`。0.1〜100 |
| `vrc_eye_center_pitch_yaw` | `pitch`、`yaw`。度 |
| `vrc_eye_center_pitch_yaw_dist` | `pitch`、`yaw`、`distance` |
| `vrc_eye_center_vec`、`vrc_eye_center_vec_full` | `x`、`y`、`z` |
| `vrc_eye_left_right_pitch_yaw` | `left_pitch`、`left_yaw`、`right_pitch`、`right_yaw` |
| `vrc_eye_left_right_vec` | `left_x`〜`right_z` の 6 つ |
| `vrc_eyes_closed_amount` | `value`。0〜1 |
| `vrc_tracker_head_position`、`_rotation` | `x`、`y`、`z`。メートルまたは度 |
| `vrc_tracker_1_position`〜`vrc_tracker_8_rotation` | 同上 |

`pitch` は下が正、`yaw` は右が正です。頭のトラッカーは、位置合わせの基準になります。

## メニュー、音声、チャット

| ツール | 動き |
| --- | --- |
| `vrc_quick_menu_toggle_left`、`_right` | クイックメニューを開閉します |
| `vrc_toggle_sit_stand` | VR の座位と立位を切り替えます |
| `vrc_afk_toggle` | AFK を切り替えます |
| `vrc_panic_button` | セーフモードをオンにします |
| `vrc_voice` | マイクを操作します。ミュートが外れることがあります |
| `vrc_chat_draft` | 下書きを入れて入力欄を開きます。`text` |
| `vrc_chat_send` | **すぐに送信します。** `text`、任意で `sound` |
| `vrc_chat_typing` | 入力中の表示を出します |

チャットは UTF-16 で 1〜144 コード単位です。下書きと送信を合わせて、1.5 秒に 1 回まで送れます。

## アバターの操作

`av_` で始まるツールは、着ているアバターから作られます。

- 専用ギミックの操作。整数の操作は、長押しと 1 回だけのものが別のツールになります。
- OSCQuery で書き込みが許可されているパラメーター。

名前の最後の 12 文字は、アドレスと定義から作った識別子です。別のアバターでは変わるので、着替えたら最新の名前を取り直してください。説明には、元の名前と OSC アドレスが入ります。

| 種類 | 引数の例 |
| --- | --- |
| スイッチ | `{"value":true}` |
| 数値 | `{"value":0.5}` |
| 長押し | `{"duration_ms":500}` |
| 1 回だけ | `{}` |

`vrc_change_avatar` は、`id` に渡した `avtr_` で始まるアバターに着替えます。

## カメラ

VRChat が OSCQuery で許可している項目だけが現れます。**送信ポート** が自動のときに使えます。

| ツール | 範囲 |
| --- | --- |
| `vrc_camera_mode` | 0 オフ、1 写真、2 ストリーム、3 絵文字、4 マルチレイヤー、5 プリント、6 ドローン |
| `vrc_camera_capture`、`_capture_delayed`、`_close` | 引数なし |
| `vrc_camera_zoom` | 20〜150 |
| `vrc_camera_exposure` | −10〜4 |
| `vrc_camera_focal_distance` | 0〜10 |
| `vrc_camera_aperture` | 1.4〜32 |
| `vrc_camera_hue` | 0〜360 |
| `vrc_camera_saturation` | 0〜100 |
| `vrc_camera_lightness` | 0〜50 |
| `vrc_camera_look_at_me_x_offset`、`_y_offset` | −25〜25 |
| `vrc_camera_fly_speed` | 0.1〜15 |
| `vrc_camera_turn_speed` | 0.1〜5 |
| `vrc_camera_smoothing_strength` | 0.1〜10 |
| `vrc_camera_photo_rate` | 0.1〜2 |
| `vrc_camera_duration` | 0.1〜60 秒 |

次の項目は `{"value":true}` か `{"value":false}` で切り替えます。

- 映り込み：`local_player`、`remote_player`、`environment`、`green_screen`、`show_ui_in_camera`
- 出力と音声：`streaming`、`audio_from_camera`
- 動き：`look_at_me`、`lock`、`smooth_movement`、`auto_level_pitch`、`auto_level_roll`、`flying`、`roll_while_flying`
- 撮影：`orientation_is_landscape`、`show_focus`、`trigger_takes_photos`、`fling_to_close`、`dolly_paths_stay_visible`

どれも前に `vrc_camera_` が付きます。ドリーの再生には `vrc_dolly_play` と `vrc_dolly_play_delayed` を使います。

## 撮影計画とモーション

| ツール | 動き |
| --- | --- |
| `camera_create_path` | カメラの点から、VRChat 形式のドリーを作って返します。送信しません |
| `timeline_create` | 計画を確かめて `id` を返します。前の計画と入れ替わります。送信しません |
| `timeline_set_recording` | 録画方法を変え、新しい `id` を返します |
| `timeline_preview` | 計画の内容を返します。`"live":true` のときだけ実際に動かします |
| `timeline_play` | すぐに実行します |
| `timeline_schedule` | `start_at` の時刻に 1 回だけ実行します |
| `timeline_status` | 状態、経過時間、エラーを返します |
| `timeline_stop` | 予約や実行を止めます |
| `animation_create` | Unity で使う[モーションのデータ](animation.md)を書き出します |

書き方は [撮影計画の JSON](Studio.md)にあります。

## できないこと

安全のため、次の操作はツールにありません。

- 任意の OSC アドレスへの送信
- Windows のキー入力やマウス操作
- 任意のファイルの読み書き
- カメラの映像の取得
- VRChat のアカウント操作（フレンド、招待、インスタンスの作成）

## ギミックが止まっているとき

VRChat 内でカメラを開くと、初期設定では専用ギミックが止まります。この間に `av_` のギミック操作を呼ぶと、エラーになります。`vrc_state` の `gimmicksPausedByCamera` で確かめられます。VRCQ から同じカメラモードを指定しただけのときや、Spout だけをオンにしたときは止まりません。
