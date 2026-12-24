# VRCQ

VRCQ は VRChat の非公式ツールです。VRChat Inc. とは無関係です。
VRCQ is an unofficial tool and is not affiliated with VRChat Inc. [MIT License](LICENSE)

[Windows x64 インストーラー](https://github.com/geniro-art/VRCQ/releases/latest/download/VRCQ-Setup.exe) ｜ [ポータブル版](https://github.com/geniro-art/VRCQ/releases/latest/download/VRCQ.zip) ｜ [Releases](https://github.com/geniro-art/VRCQ/releases)

Run **VRCQ-Setup.exe** and open VRCQ from Start. Check for signed releases in **Settings → General → Check for updates**. The portable ZIP also works without installation. OSC is on by default in VRCQ. In VRChat, press **R** on desktop or hold the menu button in VR to open the [Action Menu](https://wiki.vrchat.com/wiki/Action_Menu). Select **Options → OSC → Enabled**. If you previously turned OSC off in VRCQ, enable **Settings → Advanced → OSC connection**. The bundled Bloom and longrun profiles work without VRCQ for Unity. Open **Settings → General → Edit keys** to change, clear or reset bindings. Only your changes are saved on this PC.

Windows x64 向けの VRChat OSC 操作アプリ。Rust の通信部と WebView2 に埋め込む日英の画面を含む。別のアバター製品やビルドツールには依存しない。

**VRCQ-Setup.exe** を実行し、スタートメニューから起動する。現在の Windows ユーザー向けに `%LOCALAPPDATA%\Programs\VRCQ` にインストールされる。v0.0.4 以降は新規インストール時に場所を選べ、更新も同じ場所に入る。ポータブル版は `VRCQ.zip` を展開し、`Manifests` を隣に置いたまま `VRCQ.exe` を起動する。

**設定 → 一般 → 更新を確認** を押すと GitHub Releases の最新版を確認する。**更新して再起動** を選ぶと、VRCQ が更新情報とインストーラーの署名を検証してから開き直す。撮影計画の実行中・予約中とタイマー作動中は更新できない。ポータブル版から実行すると通常版がインストールされ、元のフォルダーは残る。インストール版は **設定 → 一般** の一番下から削除でき、個人設定は残る。自動起動や MCP の参照先を変更する場合は [導入ガイド](docs/Start.txt) を参照。

VRCQ の OSC 通信は初期状態でオン。VRChat の[アクションメニュー](https://wiki.vrchat.com/wiki/Action_Menu/ja)は **R** キー（VR ではメニューボタンの長押し）で開く。**オプション → OSC → Enabled** をオンにして対応アバターに着替える。以前 VRCQ でオフにした場合は **設定 → 詳細設定→ OSC 通信** からオンに戻せる。Bloom と longrun の同梱設定は VRCQ for Unity を追加せずに使える。

**専用ギミック** には Bloom や longrun などの機能ごとに操作が並ぶ。初期設定では、VRChat 内でカメラが開いている間だけ専用ギミックを一時停止する。併用するときは **設定 → 一般 → VRChatのカメラ使用中は専用ギミックを一時停止** をオフにする。VRCQ のカメラタブや Spout 出力だけでは停止しない。

**設定 → 詳細設定 → VRChat 起動プロフィール** で番号と表示名（任意）を登録する。薄い VRC アイコンをクリックすると、Steam 版の `launch.exe` に [VRChat の起動オプション](https://docs.vrchat.com/docs/launch-options)を渡す。番号 0 は通常のプロフィール。番号 n には `--profile=n` と、受信に 9000 + 2n、送信に 9001 + 2n を指定した `--osc` を使う。デスクトップ起動を選んだ場合は `--no-vr` も渡す。すでに別の方法で起動した追加クライアントは、同じポートの組み合わせを使用している場合に識別できる。

Q の隣の鎖は全件、起動中の VRC アイコンは個別に接続をオン・オフする。未接続時は専用ギミック中央の枝の鎖でも個別に切り替えられる。複数選ぶと、接続中の 1 件の状態を表示しながら同じ OSC 操作を各クライアントに送る。アバターの変更やホットリロードは表示中の 1 件に限る。別々の操作を送るにはプロフィール行の **別ウィンドウで開く** を使う。追加のウィンドウは `%LOCALAPPDATA%\VRCQ\Windows` 以下にそれぞれ設定を保存する。複数のウィンドウで同じプロフィールを見る場合、固定受信ポートを取得できない側は OSCQuery から状態を取得する。

**設定 → 外観** ではシステム・ライト・ダークを選び、配色、スタイル、効果を組み合わせられる。新規設定ではシステムに合わせ、効果は「なし」になる。以前のライト・ダーク設定も引き継ぐ。

**Neon** と **Liquid Glass** は同時に使える。Windows で背景素材が利用できないときは、アプリ内の背景に効果を描画する。外観は VRCQ に保存され、入力や撮影を止めずに変更できる。

**アクセント** は9色のボタン、色が変化し続ける「ゲーミング」（虹色のボタン）、カラーピッカー、カラーコード（例 `#EC4899`）から選べる。配色や明暗を変えても指定した色を保持する。「自動」で配色本来の色に戻る。**スタイル** はスライダーの溝とつまみ、スイッチ、入力欄、ボタン、パネルなどにまとめて適用する。

**Ctrl + Shift + Q** で VRChat から VRCQ に切り替え、もう一度押すと VRChat に戻る。最小化中も使用できる。「設定 → 一般 → ウィンドウ切替」でキーの変更と無効化ができる。

**Expression Menu** を使う場合は、[VRCQ for Unity](https://geniro-art.github.io/vrcq-for-unity/) を VCC または ALCOM からプロジェクトに追加する。0.3.0 以降はビルドに NDMF 1.15.3 以上が必要。Modular Avatar は任意。Windows 向けビルドで、処理済みのメニューと型をまとめたマニフェストがアバターに入る。アップロード後は別の PC でも、VRChat で OSC を有効にしてそのアバターを着れば、対応版の VRCQ が OSCQuery からメニューを読み取る。Unity や設定ファイルのコピーは不要。Build & Test の場合はローカルのテスト用アバターを着る。手動の OSC 設定は引き続き「専用ギミック」で扱う。

各フォルダーの右端のボタンは、押すたびに 1 段展開、全展開、閉じるの順に切り替わる。下の階層がない場合は全展開を省く。

**Runtime ShapeKey** は任意。Unity の **Geniro → VRCQ → Runtime ShapeKey** でアバターを選び、Local（自分だけ）または Global（他の人にも同期）を有効にする。Global はキーごとに選択し、1 個につき 8 bit を使う。Local と重複する場合は Global が優先される。シーンを保存し、Windows 向けに再ビルドした後、対応するアバターを着て「Expression Menu」からメッシュごとに値を調整する。矢印ボタンで初期値に戻せる。

For the **Expressions** viewer, add [VRCQ for Unity](https://geniro-art.github.io/vrcq-for-unity/) via VCC or ALCOM. From version 0.3.0, the Unity package requires NDMF 1.15.3+ at build time. Modular Avatar is optional. Build for Windows to embed the menu in the avatar. After upload, enable OSC and wear the avatar on any Windows PC running a compatible VRCQ. For Build & Test, equip the local test copy.

longrun のデスクトップ版では、銃を装備して「設定 → 一般 → マウス・キー操作」をオンにすると右クリック長押しで ADS、左クリックで単発、T キーでリロードできる。対応するライフルでは Alt で4倍と8倍を切り替え、H でゼロインを一段近く、J で一段遠くにする。装備時は100 mで、50・100・200・300 mを選べる。数字キーでの装備変更、Q/E のリーン、倍率とゼロインの操作は同梱の `Longrun.vrcq.json` に定義されている。「設定 → 一般 → マウス・キー操作 → 割り当て」でキーを変更・解除・初期化できる。変更した操作だけを PC に保存するため、配布ファイルを更新しても個人の割り当てを引き継げる。

`LR_LeanOffset` を備えた longrun では、立ち・中腰で静止して ADS 中に Q/E を長押しすると、約 0.16 秒後に本人が立ちで約 15 cm、中腰で約 11 cm 横移動する。VRChat の [OSC 横移動入力](https://docs.vrchat.com/docs/osc-as-input-controller) を使い、横速度から推定した移動量だけ足の位置を逆に補正する。キーを離すと同じ推定距離を戻る。ワールドの速度・壁・段差・遅延でずれが残る場合がある。対戦中の該当操作時だけ WASD、矢印、スペースの状態も確認し、手動移動・フォーカス喪失・通信切断・操作の無効化で中止する。旧版のアバターやパネル操作では自動移動しない。

`VRCQ-Windows.zip` は本体のみの汎用版。「対応アバターを自動検出」がオンのときは、同梱設定とアバターのマニフェストをまとめて読み込む。キー入力と自動起動は初期状態でオフ。

**設定 → 一般 → 自動起動** で Unity と VRChat ごとに **オフ**、**UIあり**、**UIなし** を選ぶ。変更は次回の自動起動から有効。**UIあり** は最小化して起動する。**UIなし** はウィンドウや WebView2 を作らず、保存済みの設定で動作する。`VRCQ.exe` を直接開くと、すでに動作中のセッションでも画面が表示される。

- [導入ガイドと解除手順](docs/Start.txt)
- [MCP の操作一覧と状態ストリーム](docs/MCP.md)
- [カメラ・アバターの演技・録画をタイムラインで予約する](docs/Studio.md)
- [VRCQ for Unity の追加方法](https://github.com/geniro-art/vrcq-for-unity)
- [マニフェスト形式](docs/Manifest.md)
- [ゲームの仕様](https://docs.vrchat.com/docs/osc-overview) と [OSCQuery による自動検出](https://github.com/vrchat-community/osc/wiki/OSCQuery)

## VRChat と連携

**設定 → 一般** の下部にある **VRChat と連携** で **連携する → ブラウザーで承認** を選ぶ。`vrchat.com` が開いたら、自分で開始した連携のコードが VRCQ の表示と一致することを確認して承認する。[端末の連携方法](https://docs.rs/vrchatapi/latest/vrchatapi/apis/authentication_api/index.html)はコミュニティの API 資料を参照。

- 連携には非公式の Web API を使う。**この PC に保存** は初期状態でオン。承認済みセッションを Windows ユーザーの DPAPI で暗号化し、ローカルの SQLite ファイル `%LOCALAPPDATA%\VRCQ\cloud.sqlite3` に保存する。連携前に保存をオフにした場合や保存に失敗した場合は、今回の起動中だけ有効。
- **連携解除** でこの PC の保存済みセッションを削除する。旧版の Windows 資格情報マネージャーに VRCQ のセッションがある場合は、起動時に引き継ぎ、SQLite への保存に成功してから旧データを削除する。

### アバターのホットリロード

連携後、同じ欄の **ホットリロード** をオンにすると、着用中のアバターの更新を検知して自動で再読み込みを要求する。初期状態はオフ。オフに戻すと連携を保ったまま監視が止まる。Unity の導入は不要。

- VRChat の OSC または OSCQuery から着用中の ID を取得する。着用中は [VRChat の `content-refresh` 通知](https://ask.vrchat.com/t/developer-update-2-may-2024/24284)を受け、[Cloud のアバター情報](https://vrchat.community/reference/get-avatar)を確認する。アバターのファイル自体はダウンロードしない。
- [Pipeline](https://vrchat.community/websocket) から届くアバターの更新通知を2秒間まとめて処理する。別のアバターと判別できる通知は無視する。通知の取りこぼしに備えて通常は10分ごと、通知接続が切れた場合は1分ごとに確認する。通信エラーやアクセス制限が続くときは間隔を延ばす。停止中や VRChat 未接続時は通知接続も閉じる。
- OSC から読み込み済みの版番号は取得できない。初回は VRCQ が着用を検知した時点と Cloud 上の Windows 版の作成時刻を照合する。以後は Windows 版のファイルの変更を検知し、同じ ID を [OSC の `/avatar/change`](https://ask.vrchat.com/t/developer-update-6-november-2025/47084) に送る。表示する v 番号は Cloud 側のアバター全体の版。説明文や Android 版だけの変更では送信しない。
- 着用を検知する前の更新や作成時刻が不明な場合には **再読み込み** を使う。手動操作は Cloud 連携なしでも使える。VRChat が同じ ID の要求で再読み込みしない場合は、ゲーム内で着替え直す。

## カメラ

まず VRChat のクイックメニューから[カメラ](https://wiki.vrchat.com/wiki/Camera)を開く。VRCQ の **カメラ** で映像が出ないときは、中央の **ストリームを開始** または **Spout をオンにする** を押す。右側の **カメラを閉じる** の上にある **Spout ON/OFF** で、カメラモードを維持したまま出力を切り替えられる。Windows 版は同じ PC で共有された [Spout](https://github.com/leadedge/Spout2) 映像を直接受信する。モックはテスト映像を表示する。

プレビューをクリックして **操作中** と表示されたら、WASD で前後左右に移動し、マウスでカメラの向きを変える。Esc、再クリック、ウィンドウの切り替えで解除する。

右側の **撮影** で静止画を撮る。タイマーは 0〜10 秒で、0 秒ならすぐに撮影する。ズームと露出も右側で変更できる。モード、映り込み、移動と追従などの設定は下段に並ぶ。実機の操作項目は VRChat が OSCQuery で公開する機能に応じて変わる。

下段の **撮影計画** では Codex が用意した計画や JSON ファイルを開き、カメラ経路、アバターの演技と録画をまとめて再生・予約できる。画面だけで使う場合は MCP をオフにしておける。[準備と作例](docs/Studio.md)

## MCP

**設定 → 詳細設定 → MCP** でオン・オフを切り替える。初期状態はオフ。接続先の URL をコピーするか、横の **編集** でポートを変更できる。初期値は `http://127.0.0.1:9231/mcp`。

stdio 対応クライアントには実行ファイルとして `VRCQ.exe` の絶対パス、引数として `--mcp-stdio` を登録する。中継用プロセスが同じユーザーの認証情報を読み込む。WSL でも Windows 側の実行ファイルを指定する。

パネルの操作、移動、視点、トラッカー、チャットなどを操作ごとに別々のツールとして公開する。OSCQuery が書き込みを許可するアバターパラメーターと対応するカメラ操作も自動検出する。状態は `vrc_state` で読み出せる。継続して受け取る場合は [SSE の接続例](docs/MCP.md) を参照。**停止**で送信が止まり、MCP をオフにすると接続も終了する。

## ファイル構成

- `src/` にデスクトップ本体、`ui/` に外部アクセス不要の画面がある。実行時に Web サーバーから画面を配信する必要はない。
- [VRCQ for Unity](https://github.com/geniro-art/vrcq-for-unity) は独立した VPM パッケージ。Unity の依存関係、テスト、リリースはリンク先で管理する。
- `examples/Unity/` にスクリプト参照のないサンプル、`examples/Lantern.vrcq.json` に4種類の操作のうち3種類の記述例がある。個別ギミックのサンプルはアプリに埋め込まない。
- `ui/core.ts` に本体との通信と状態、`ui/app.ts` に画面遷移とイベント、`ui/deck.ts` に専用ギミック、`ui/settings.ts` に設定画面、`ui/avatar.ts` にアバター操作とパラメータ操作、`ui/tracking.ts` に軸・目線・トラッカー、`ui/camera.ts` に撮影、`ui/appearance.ts` に外観の処理がある。`tools/ui.rs` が本体とプレビューで共通の画面を組み立てる。
- `build/` は用途別に分かれている。コンパイルの中間ファイルとテスト用の画像は `build/work/` にまとめる。

## ホットリロード付きプレビュー

開発には Node.js 22.18 以上、pnpm 10 と Rust が必要。WebView2 の画面とプレビュー用クライアントは TypeScript で管理する。配布版の起動には Node.js も pnpm も不要。

```sh
pnpm install --frozen-lockfile
pnpm dev
```

[専用ギミック](http://127.0.0.1:5173/)、[アバター](http://127.0.0.1:5173/#avatar)、[Expression Menu](http://127.0.0.1:5173/#expressions)、[カメラのモック](http://127.0.0.1:5173/#camera-mock)、[パラメータ](http://127.0.0.1:5173/#parameters)、[設定](http://127.0.0.1:5173/#general) をブラウザーで開く。終了は Ctrl+C。監視せず別のポートで起動するには `pnpm preview 5174` を実行する。

- `ui/style.css` を保存すると、その場で見た目が変わる。`ui/index.html` と `ui/*.ts` の変更時は選択中のページと検索条件を保って再読み込みする。
- `pnpm typecheck` で画面とテストの型を確認し、`pnpm build` で画面を `ui/dist/` に出力する。Cargo もビルド時に TypeScript の変更を検出し、生成した画面を本体に組み込む。
- Bloom と longrun を使える模擬アバターで起動する。同じサーバーの画面間でプレビュー用の設定を共有する。OSC の送信先はプレビュー専用のローカル受信口に固定し、実際の VRChat、キー入力、Windows の自動起動設定には触れない。

## ローカルビルド

このディレクトリを作業ディレクトリにする。Rust 1.95、MSVC x64、Windows SDK、Python 3.11 以上でビルドできる。Windows PowerShell での例を示す。

```powershell
pnpm install --frozen-lockfile
cargo fetch --locked --target x86_64-pc-windows-msvc
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = "-C target-feature=+crt-static --remap-path-prefix=$env:USERPROFILE=source"
cargo build --release --locked --target x86_64-pc-windows-msvc --bin vrcq
python tools/package.py
```

パスに空白を含む場合は空白区切りの RUSTFLAGS の代わりに Cargo の設定配列でパス変換を指定する。Linux からのビルドは MSVC 用の標準ライブラリ、clang-cl、llvm-lib、llvm-rc、lld-link、展開済み Windows SDK を用意して `pnpm run build:windows` を実行する。SQLite は本体に組み込まれる。依存情報は `pnpm-lock.yaml` と `Cargo.lock` に記録。通知文は実行時の依存ライブラリから生成する。

### 配布版を用意する

| 用途 | WSL のコマンド | 出力先 |
| --- | --- | --- |
| インストーラーの動作確認（署名なし） | `pnpm run build:windows --setup` | `build/setup/VRCQ-Setup.exe` |
| 本体の動作確認・ローカル配置 | `pnpm run build:windows` | `build/vrcq/` |
| ZIP と Emotes サンプルの確認 | `pnpm run build:windows --archives` | `build/archives/v<バージョン>/` |
| GitHub Releases 向けの署名付き配布版 | `pnpm run release` | `build/release/v<バージョン>/` |

各コマンドは指定した用途のファイルだけを出力する。Windows で `python tools/package.py` を実行するとローカル配置用の本体ができる。ZIP と Emotes サンプルが必要なら `--archives`、署名付き配布版が必要なら `--installer` を付ける。

ディスクの空きを増やすには `cargo clean` で `build/work/cargo/` のコンパイル結果を削除できる。上記の成果物は残る。次回のビルドでは依存ライブラリも再コンパイルする。

#### インストーラー

配布するインストーラーは **`VRCQ-Setup.exe` の 1 つだけ**。GitHub Releases と BOOTH に同じファイルを置く。開くと VRCQ の画面が表示され、同梱した版はオフラインでもインストールできる。オンラインでは [GitHub Releases](https://github.com/geniro-art/VRCQ/releases) の正式版も選択でき、サイズと SHA-256 を照合して実行する。BOOTH のファイルを差し替えなくても新しい版を選べる。表示言語の初期値は Windows が日本語なら日本語、それ以外は English。ライセンスの表記は内蔵され、画面下の「ライセンス: MIT」から読める。

アンインストールも同じ画面で行う。`/S` を付けると画面を出さずに処理する。アプリ内の更新もこの方法を使う。

`pnpm run build:windows --setup` で署名なしの確認用ファイルを作り、Windows で `.\tests\installer.ps1 -Installer .\build\setup\VRCQ-Setup.exe` を実行すると、一時フォルダーで起動、バージョン取得、ライセンスの表示を確認できる。本体はインストールしない。

#### GitHub Releases 向けの配布物

WSL のビルド環境と Chromium に加えて、NSIS 3 と minisign が必要。`pnpm run release` でテスト、ビルド、インストーラー作成、署名と改変検出テストを行う。署名鍵なしでアーカイブを確認するには `--archives` を使う。

公開鍵は `tools/update.pub`、配布先は `tools/updates.repo` で管理する。秘密鍵はリポジトリの外で保管し、環境変数 `VRCQ_SIGNING_KEY` にファイルのパスを指定する。既定値は `~/.config/vrcq/update.key`。既存の利用者は導入時の公開鍵を信頼するため、リリースごとに鍵を作り直さない。

`Cargo.toml` の版を更新し、`Cargo.lock` も更新する。`build/release/v<バージョン>/` の成果物を同じ `v<バージョン>` タグの GitHub Release にまとめて添付し、すべて揃ってから公開する。更新対象は正式版のみ。インストーラーには Windows の Authenticode 署名を付けていない。

| ファイル | 用途 |
| --- | --- |
| `VRCQ-Setup.exe` | Windows x64 用インストーラー。BOOTH でも同じファイルを配布する。Bloom・longrun の設定と撮影の作例を同梱 |
| `latest.json`、`latest.json.sig`、`VRCQ-Setup.exe.sig` | 更新情報と minisign 署名（Base64） |
| `VRCQ.zip` | Windows 本体、Bloom・longrun 設定、導入ガイド、撮影の作例 |
| `VRCQ-Windows.zip` | デスクトップ単体版。ガイドと撮影の作例を同梱 |
| `VRCQ-Emotes.unitypackage` | Unity 用のサンプル |
| `SHA256SUMS` | 上記の配布ファイルの SHA-256 一覧 |

配布用フォルダーで `sha256sum -c SHA256SUMS` を実行すると各ファイルを照合できる。Windows でインストーラーだけを確認する場合は `Get-FileHash .\VRCQ-Setup.exe -Algorithm SHA256` の結果と一覧の該当行を照合する。

バージョンを更新するときは `Cargo.toml` と `Cargo.lock` を更新する。画面・Windows の製品情報・MCP・配布用ガイドには Rust パッケージのバージョンを使う。

### WSL でビルドしたアプリを Windows に配置する

`pnpm run build:windows --install` で Windows の `%LOCALAPPDATA%\Programs\VRCQ` にデスクトップ版を配置し、スタートメニューに **VRCQ** を登録する。ビルド済みなら `bash tools/install-windows.sh` で配置だけを実行できる。既存の設定、マニフェスト、Unity パッケージはそのまま残る。

次回からは **スタート → VRCQ** で起動する。ショートカットは Windows 側の `VRCQ.exe` を直接開く。アプリの起動に WSL や PowerShell は不要。エクスプローラーから `\\wsl.localhost\` 上の EXE を開くと、ネットワーク上のファイルとして警告が出る場合がある。

## 確認

```sh
pnpm exec playwright install chromium
pnpm test
cargo test --locked -- --ignored
cargo clippy --locked --all-targets --target x86_64-pc-windows-msvc -- -D warnings
```

- `pnpm test` は型チェック、Rust の通常テスト、画面試験を順に実行する。画面試験だけなら `pnpm test:ui` を使う。スクリーンショットを保存する場合は WSL で `VRCQ_SCREENSHOTS=1 pnpm test:ui` を実行する。保存先は `build/work/screenshots/` 配下の `app/` と `installer/`。
- OSCQuery 試験と画面試験はローカルソケットを使う。ブラウザー試験には Playwright と Chromium を用意する。CHROME で実行ファイルを指定できる。
- SDK の実機試験では、未導入の状態でサンプルを置き Missing Script がないことを確認する。任意のパッケージを追加して Windows の Build & Test を実行し、Unity とアプリで同じ ID の設定が選ばれることを確認する。着替え、ポーズ、フォーカス移動、OSC 無効化で押下が残らないことも確かめる。
- 自動起動の実機試験は Windows のテストユーザーで行う。「Unity と同時に起動」を「UIあり」、「VRChat と同時に起動」を「UIなし」にして VRCQ を閉じ、Unity Hub だけでは反応せず Editor で最小化起動することを確認する。Editor を閉じ、VRChat で対応アバターに着替えて操作が現れることを確認する。VRChat のみの登録ではゲーム終了で閉じること、両方オンでも二重起動しないこと、両方オフで登録解除できることを確かめる。

### 配布 ZIP の Windows テスト

`--archives` でアーカイブを作成し、Windows PowerShell で下記を実行する。確認用の一時フォルダーに ZIP を展開して起動し、確認後に削除する。テスト用の設定を使い、自動起動の登録は変更しない。先に VRCQ を閉じておく。

```powershell
$version = (Get-Content .\Cargo.toml | Select-String '^version = "([^"]+)"' | Select-Object -First 1).Matches[0].Groups[1].Value
.\tests\windows.ps1 -Archive ".\build\archives\v$version\VRCQ.zip"
.\tests\windows.ps1 -Archive ".\build\archives\v$version\VRCQ.zip" -Loopback -Headless
```

1回目は OSC をオフにした設定を読み込んで起動と画面を確認する。2回目は UDP 9001 が空いている環境で、OSC を初期設定のオンのまま実行する。「UIなし」で受け取ったアバターの状態を手動起動時に引き継げること、模擬アバターで Bloom を検出し、テスト用ボタンの出力が同じ PC 内のテスト用受信機に届くこと、着替えると操作が解除されることを確認する。
