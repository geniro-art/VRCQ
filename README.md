# VRCQ

[Windows x64 インストーラー](https://github.com/geniro-art/VRCQ/releases/latest/download/VRCQ-Setup.exe) ｜ [ポータブル版](https://github.com/geniro-art/VRCQ/releases/latest/download/VRCQ.zip) ｜ [Releases](https://github.com/geniro-art/VRCQ/releases)

Run **VRCQ-Setup.exe** and open VRCQ from Start. Check for signed releases in **Settings → Updates**. The portable ZIP also works without installation. OSC is on by default in VRCQ. In VRChat, press **R** on desktop or hold the menu button in VR to open the [Action Menu](https://wiki.vrchat.com/wiki/Action_Menu). Select **Options → OSC → Enabled**. If you previously turned OSC off in VRCQ, enable **Settings → Advanced → OSC connection**. The bundled Bloom and longrun profiles work without VRCQ for Unity. Open **Settings → General → Edit keys** to change, clear or reset bindings. Only your changes are saved on this PC.

Windows x64 向けの VRChat OSC 操作アプリ。Rust の通信部と WebView2 に埋め込む日英の画面、任意の Unity 連携を同じフォルダーで管理する。別のアバター製品やビルドツールには依存しない。

**VRCQ-Setup.exe** を実行し、スタートメニューから起動する。現在の Windows ユーザー向けに `%LOCALAPPDATA%\Programs\VRCQ` にインストールされる。ポータブル版は `VRCQ.zip` を展開し、`Manifests` を隣に置いたまま `VRCQ.exe` を起動する。

**設定 → 更新** を開くと GitHub Releases の最新版を確認する。**更新して再起動** を選ぶと、VRCQ が更新情報とインストーラーの署名を検証してから開き直す。撮影計画の実行中・予約中とタイマー作動中は更新できない。ポータブル版から実行すると通常版がインストールされ、元のフォルダーは残る。自動起動や MCP の参照先を変更する場合は [導入ガイド](docs/Start.txt) を参照。

VRCQ の OSC 通信は初期状態でオン。VRChat の[アクションメニュー](https://wiki.vrchat.com/wiki/Action_Menu/ja)は **R** キー（VR ではメニューボタンの長押し）で開く。**オプション → OSC → Enabled** をオンにして対応アバターに着替える。以前 VRCQ でオフにした場合は **設定 → 詳細設定→ OSC 通信** からオンに戻せる。Bloom と longrun の同梱設定は VRCQ for Unity を追加せずに使える。

**ギミック操作** には Bloom や longrun などの機能ごとに操作が並ぶ。**設定 → 外観** ではシステム・ライト・ダークを選び、配色、スタイル、効果を組み合わせられる。新規設定ではシステムに合わせ、以前のライト・ダーク設定も引き継ぐ。

**Neon** と **Liquid Glass** は同時に使える。Windows で背景素材が利用できないときは、アプリ内の背景に効果を描画する。外観は VRCQ に保存され、入力や撮影を止めずに変更できる。

**アクセント** は8色のボタン、カラーピッカー、カラーコード（例 `#EC4899`）から選べる。配色や明暗を変えても指定した色を保持する。「自動」で配色本来の色に戻る。**スタイル** はスライダーの溝とつまみ、スイッチ、入力欄、ボタン、パネルなどにまとめて適用する。

アバター ID ごとに Prefab の操作を自動登録する場合は、ポータブル版に同梱の `VPM/dev.vrcq.unity` を [VCC のローカルパッケージ](https://vcc.docs.vrchat.com/guides/faq/)に登録し、プロジェクトに VRCQ for Unity を追加する。Windows 向けのアップロード中は VRCQ を閉じていてもよい。

longrun のデスクトップ版では、銃を装備して「設定 → 一般 → マウス・キー操作」をオンにすると右クリック長押しで ADS、左クリックで単発、T キーでリロードできる。対応するライフルの倍率は Alt で4倍と8倍を切り替える。数字キーでの装備変更、Q/E のリーン、Alt の倍率変更は同梱の `Longrun.vrcq.json` に定義されている。「設定 → 一般 → マウス・キー操作 → 割り当て」でキーを変更・解除・初期化できる。変更した操作だけを PC に保存するため、配布ファイルを更新しても個人の割り当てを引き継げる。

`LR_LeanOffset` を備えた longrun では、立ち・中腰で静止して ADS 中に Q/E を長押しすると、約 0.16 秒後に本人が立ちで約 15 cm、中腰で約 11 cm 横移動する。VRChat の [OSC 横移動入力](https://docs.vrchat.com/docs/osc-as-input-controller) を使い、横速度から推定した移動量だけ足の位置を逆に補正する。キーを離すと同じ推定距離を戻る。ワールドの速度・壁・段差・遅延でずれが残る場合がある。対戦中の該当操作時だけ WASD、矢印、スペースの状態も確認し、手動移動・フォーカス喪失・通信切断・操作の無効化で中止する。旧版のアバターやパネル操作では自動移動しない。

`VRCQ-Windows.zip` は本体のみの汎用版。「対応アバターを自動検出」がオンのときは、同梱設定とこの PC にあるアバター別の設定をまとめて読み込む。キー入力と自動起動は初期状態でオフ。

**設定 → 一般 → 自動起動** で Unity と VRChat ごとに **オフ**、**UIあり**、**UIなし** を選ぶ。変更は次回の自動起動から有効。**UIあり** は最小化して起動する。**UIなし** はウィンドウや WebView2 を作らず、保存済みの設定で動作する。`VRCQ.exe` を直接開くと、すでに動作中のセッションでも画面が表示される。

- [導入ガイドと解除手順](docs/Start.txt)
- [MCP の操作一覧と状態ストリーム](docs/MCP.md)
- [カメラ・アバターの演技・録画をタイムラインで予約する](docs/Studio.md)
- [Unity の使い方と作者用の書き出し手順](unity/README.md)
- [マニフェスト形式](docs/Manifest.md)
- [ゲームの仕様](https://docs.vrchat.com/docs/osc-overview) と [OSCQuery による自動検出](https://github.com/vrchat-community/osc/wiki/OSCQuery)

## アバターのホットリロード

**設定 → ホットリロード → Cloud 更新時に自動で再読み込み** をオンにし、**VRChat と連携 → VRChat で承認** を選ぶ。自分で開始した連携のコードを VRChat のサイトで確認して承認する。初期状態はオフ。Unity の導入は不要。[端末の連携方法](https://docs.rs/vrchatapi/latest/vrchatapi/apis/authentication_api/index.html)はコミュニティの API 資料を参照。

- VRChat の OSC または OSCQuery から着用中の ID を取得する。着用中は [VRChat の `content-refresh` 通知](https://ask.vrchat.com/t/developer-update-2-may-2024/24284)を受け、[Cloud のアバター情報](https://vrchat.community/reference/get-avatar)を確認する。アバターのファイル自体はダウンロードしない。
- [Pipeline](https://vrchat.community/websocket) から届くアバターの更新通知を2秒間まとめて処理する。別のアバターと判別できる通知は無視する。通知の取りこぼしに備えて通常は10分ごと、通知接続が切れた場合は1分ごとに確認する。通信エラーやアクセス制限が続くときは間隔を延ばす。一時停止中や VRChat 未接続時は通知接続も閉じる。
- OSC から読み込み済みの版番号は取得できない。初回は VRCQ が着用を検知した時点と Cloud 上の Windows 版の作成時刻を照合する。以後は Windows 版のファイルの変更を検知し、同じ ID を [OSC の `/avatar/change`](https://ask.vrchat.com/t/developer-update-6-november-2025/47084) に送る。表示する v 番号は Cloud 側のアバター全体の版。説明文や Android 版だけの変更では送信しない。
- 着用を検知する前の更新や作成時刻が不明な場合には **再読み込み** を使う。手動操作は Cloud 連携なしでも使える。VRChat が同じ ID の要求で再読み込みしない場合は、ゲーム内で着替え直す。
- 連携には非公式の Web API を使う。認証用セッションはこの PC の Windows 資格情報マネージャーに保存し、**連携解除** で削除する。保存できない場合は今回の起動中だけ有効。機能をオフにすると監視は停止する。

## カメラ操作

**カメラ操作** で [VRChat のストリームモード](https://wiki.vrchat.com/wiki/Camera)を選び、**設定 → 一般 → ストリーム出力** をオンにする。左側に VRChat のカメラ映像が表示される。Windows 版は同じ PC で共有された [Spout](https://github.com/leadedge/Spout2) 映像を直接受信する。モックはテスト映像を表示する。

右側の **撮影** で静止画を撮る。タイマーは 0〜10 秒で、0 秒ならすぐに撮影する。ズームと露出も右側で変更できる。モード、映り込み、移動と追従などの設定は下段に並ぶ。実機の操作項目は VRChat が OSCQuery で公開する機能に応じて変わる。

下段の **撮影計画** では Codex が用意した計画や JSON ファイルを開き、カメラ経路、アバターの演技と録画をまとめて再生・予約できる。画面だけで使う場合は MCP をオフにしておける。[準備と作例](docs/Studio.md)

## MCP

**設定 → 詳細設定 → MCP** でオン・オフを切り替える。初期状態はオフ。ポートはスイッチ横の設定アイコンで変更できる。接続先の初期値は `http://127.0.0.1:9231/mcp`。

stdio 対応クライアントには実行ファイルとして `VRCQ.exe` の絶対パス、引数として `--mcp-stdio` を登録する。中継用プロセスが同じユーザーの認証情報を読み込む。WSL でも Windows 側の実行ファイルを指定する。

パネルの操作、移動、視点、トラッカー、チャットなどを操作ごとに別々のツールとして公開する。OSCQuery が書き込みを許可するアバターパラメーターと対応するカメラ操作も自動検出する。状態は `vrc_state` で読み出せる。継続して受け取る場合は [SSE の接続例](docs/MCP.md) を参照。**一時停止**で送信が止まり、MCP をオフにすると接続も終了する。

## ファイル構成

- `src/` にデスクトップ本体、`ui/` に外部アクセス不要の画面がある。実行時に Web サーバーから画面を配信する必要はない。
- `unity/` がローカル VPM パッケージのルート。VCC のローカルパッケージに追加するか、ビルドした .unitypackage を使う。両方を入れるとアセンブリが重複する。
- `examples/Unity/` にスクリプト参照のないサンプル、`examples/Lantern.vrcq.json` に4種類の操作のうち3種類の記述例がある。個別ギミックのサンプルはアプリに埋め込まない。
- `ui/avatar.ts` にアバター操作とチャット、`ui/camera.ts` に撮影、`ui/appearance.ts` に外観の処理がある。`tools/ui.rs` が本体とプレビューで共通の画面を組み立てる。
- `build/vrcq/` は開発・ローカル配置用。`build/release/v<バージョン>/` に配布用ファイルと検証用の `SHA256SUMS` を出力する。

## ホットリロード付きプレビュー

開発には Node.js 22.18 以上、pnpm 10 と Rust が必要。WebView2 の画面とプレビュー用クライアントは TypeScript で管理する。配布版の起動には Node.js も pnpm も不要。

```sh
pnpm install --frozen-lockfile
pnpm dev
```

[カメラ操作のモック](http://127.0.0.1:5173/#camera-mock)、[ギミック操作](http://127.0.0.1:5173/) または [アバター操作](http://127.0.0.1:5173/#avatar) をブラウザーで開く。終了は Ctrl+C。監視せず別のポートで起動するには `pnpm preview 5174` を実行する。

- `ui/style.css` を保存すると、その場で見た目が変わる。`ui/index.html` と `ui/*.ts` の変更時は選択中のページと検索条件を保って再読み込みする。
- `pnpm typecheck` で画面とテストの型を確認し、`pnpm build` で画面を `ui/dist/` に出力する。Cargo もビルド時に TypeScript の変更を検出し、生成した画面を本体に組み込む。
- Bloom と longrun を使える模擬アバターで起動する。同じサーバーの画面間でプレビュー用の設定を共有する。OSC の送信先はプレビュー専用のローカル受信口に固定し、実際の VRChat、キー入力、Windows の自動起動設定には触れない。

## ローカルビルド

このディレクトリを作業ディレクトリにする。Rust 1.95、MSVC x64、Windows SDK、Python 3.11 以上でビルドできる。Windows PowerShell での例を示す。

```powershell
pnpm install --frozen-lockfile
cargo fetch --locked --target x86_64-pc-windows-msvc
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = "-C target-feature=+crt-static --remap-path-prefix=$env:USERPROFILE=source"
cargo build --release --locked --target x86_64-pc-windows-msvc
python tools/package.py
```

パスに空白を含む場合は空白区切りの RUSTFLAGS の代わりに Cargo の設定配列でパス変換を指定する。Linux からのビルドは MSVC 用の標準ライブラリ、llvm-rc、lld-link、展開済み Windows SDK を用意して `pnpm run build:windows` を実行する。依存情報は `pnpm-lock.yaml`、`Cargo.lock` と `unity-dependencies.json` に記録。通知文は実行時の依存ライブラリから生成する。

### 配布版を用意する

WSL のビルド環境と Chromium に加えて、NSIS 3 と minisign が必要。`pnpm run build:windows` で署名鍵なしで ZIP と Unity 向けファイルを作成できる。署名付きの配布版は `pnpm run release` でテスト、ビルド、インストーラー作成、署名と改変検出テストを行う。Windows ではビルド後に `python tools/package.py --installer` を実行する。

公開鍵は `tools/update.pub`、配布先は `tools/updates.repo` で管理する。秘密鍵はリポジトリの外で保管し、環境変数 `VRCQ_SIGNING_KEY` にファイルのパスを指定する。既定値は `~/.config/vrcq/update.key`。既存の利用者は導入時の公開鍵を信頼するため、リリースごとに鍵を作り直さない。

`Cargo.toml` と `unity/package.json` の版を揃え、`Cargo.lock` も更新する。`build/release/v<バージョン>/` の成果物を同じ `v<バージョン>` タグの GitHub Release にまとめて添付し、すべて揃ってから公開する。更新対象は正式版のみ。インストーラーには Windows の Authenticode 署名を付けていない。

| ファイル | 用途 |
| --- | --- |
| `VRCQ-Setup.exe` | Windows x64 用インストーラー。Bloom・longrun の設定と撮影の作例を同梱 |
| `latest.json`、`latest.json.sig`、`VRCQ-Setup.exe.sig` | 更新情報と minisign 署名（Base64） |
| `VRCQ.zip` | Windows 本体、Bloom・longrun 設定、ローカル VPM パッケージ、導入ガイド、撮影の作例 |
| `VRCQ-Windows.zip` | デスクトップ単体版。ガイドと撮影の作例を同梱 |
| `dev.vrcq.unity-<バージョン>.zip` | Unity 連携だけを VPM 形式で配布する場合 |
| `VRCQ-Unity.unitypackage` | Unity に直接インポートする場合。VPM 版との併用は避ける |
| `VRCQ-Emotes.unitypackage` | Unity 用のサンプル |
| `SHA256SUMS` | 上記の配布ファイルの SHA-256 一覧 |

配布用フォルダーで `sha256sum -c SHA256SUMS` を実行すると各ファイルを照合できる。Windows でインストーラーだけを確認する場合は `Get-FileHash .\VRCQ-Setup.exe -Algorithm SHA256` の結果と一覧の該当行を照合する。

バージョンを更新するときは `Cargo.toml` と `unity/package.json` を揃えて `Cargo.lock` を更新する。画面・Windows の製品情報・MCP・配布用ガイドには Rust パッケージのバージョンを使う。

### WSL でビルドしたアプリを Windows に配置する

`pnpm run build:windows --install` で Windows の `%LOCALAPPDATA%\Programs\VRCQ` にデスクトップ版を配置し、スタートメニューに **VRCQ** を登録する。ビルド済みなら `bash tools/install-windows.sh` で配置だけを実行できる。既存の設定、マニフェスト、Unity パッケージはそのまま残る。

次回からは **スタート → VRCQ** で起動する。ショートカットは Windows 側の `VRCQ.exe` を直接開く。アプリの起動に WSL や PowerShell は不要。エクスプローラーから `\\wsl.localhost\` 上の EXE を開くと、ネットワーク上のファイルとして警告が出る場合がある。

## 確認

```sh
pnpm exec playwright install chromium
pnpm test
cargo test --locked -- --ignored
cargo clippy --locked --all-targets --target x86_64-pc-windows-msvc -- -D warnings
python3 tests/unity/check.py
```

- `pnpm test` は型チェック、Rust の通常テスト、画面試験を順に実行する。画面試験だけなら `pnpm test:ui` を使う。
- OSCQuery 試験と画面試験はローカルソケットを使う。ブラウザー試験には Playwright と Chromium を用意する。CHROME で実行ファイルを指定できる。
- Unity の模擬試験には .NET SDK を使う。Unity 参照アセンブリを検査する場合だけ `--data <Unity の Editor/Data> --project <SDK を導入済みのプロジェクト>` を追加する。参照は読み取り専用。
- SDK の実機試験では、未導入の状態でサンプルを置き Missing Script がないことを確認する。任意のパッケージを追加して Windows の Build & Test を実行し、Unity とアプリで同じ ID の設定が選ばれることを確認する。着替え、ポーズ、フォーカス移動、OSC 無効化で押下が残らないことも確かめる。
- 自動起動の実機試験は Windows のテストユーザーで行う。「Unity と同時に起動」を「UIあり」、「VRChat と同時に起動」を「UIなし」にして VRCQ を閉じ、Unity Hub だけでは反応せず Editor で最小化起動することを確認する。Editor を閉じ、VRChat で対応アバターに着替えて操作が現れることを確認する。VRChat のみの登録ではゲーム終了で閉じること、両方オンでも二重起動しないこと、両方オフで登録解除できることを確かめる。

### 配布 ZIP の Windows テスト

Windows PowerShell で下記を実行する。確認用の一時フォルダーに ZIP を展開して起動し、確認後に削除する。テスト用の設定を使い、自動起動の登録は変更しない。先に VRCQ を閉じておく。

```powershell
.\tests\windows.ps1 -Archive .\build\vrcq\VRCQ.zip
.\tests\windows.ps1 -Archive .\build\vrcq\VRCQ.zip -Loopback -Headless
```

1回目は OSC をオフにした設定を読み込んで起動と画面を確認する。2回目は UDP 9001 が空いている環境で、OSC を初期設定のオンのまま実行する。「UIなし」で受け取ったアバターの状態を手動起動時に引き継げること、模擬アバターで Bloom を検出し、テスト用ボタンの出力が同じ PC 内のテスト用受信機に届くこと、着替えると操作が解除されることを確認する。
