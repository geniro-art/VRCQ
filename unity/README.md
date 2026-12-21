# VRCQ for Unity

## 使う人向け

VRCQ に登録済みの操作は、デスクトップ版だけで自動検出できます。このパッケージは、ビルド時にプレハブの設定をアバター ID と関連付けて書き出したい場合に使います。Windows 版 Unity 2022.3 と VRChat SDK Avatars が対象です。

1. [VCC のローカルパッケージ](https://vcc.docs.vrchat.com/guides/faq/)として、展開先の `VPM/dev.vrcq.unity` フォルダーを登録します。Manage Project でプロジェクトごとに VRCQ for Unity を一度追加します。既に .unitypackage 版を導入した場合は、両方を入れないでください。
2. 対応する Prefab をアバターの子に置きます。Prefab のリンクは維持してください。
3. Windows 向けに SDK の Build & Test を実行するか、通常どおりアバターをアップロードします。既にアップロード済みで設定だけを同期したい場合は、Hierarchy でアバターを選択し、**Geniro → longrun → VRCQ → Sync selected avatar** を実行できます。
4. VRChat のアクションメニューで **オプション → OSC → Enabled** をオンにし、同じ PC で VRCQ を起動します。アバターを着ると対応する操作が表示されます。VRCQ の **設定 → 詳細設定→ OSC 通信** と **設定 → 一般 → 対応アバターを自動検出** は初期状態でオンです。以前オフにした場合はオンに戻してください。**設定 → 一般 → マウス・キー操作** は必要な場合だけオンにしてください。

サンプルの「VRCQ Emotes」は既存の整数パラメーター `VRCEmote` を操作します。標準の Action レイヤーで 1〜8 の動作を試し、0 で戻してください。独自のレイヤー構成によっては動作しません。サンプル自体がアニメーションやパラメーターを追加することはありません。

**Geniro → longrun → VRCQ → Sync on Windows build** を外すと、この Windows ユーザーの全プロジェクトで自動同期が止まります。保存済みの設定は残ります。対応する Prefab をすべて外して同期すると、そのアバター用の Unity 連携設定だけを消去します。VRCQ 本体で手動登録した設定は残ります。

## 撮影用のモーションを追加する

デスクトップ版の MCP ツール `animation_create` でアニメーションの JSON を作成します。Unity のシーンでアバターのルートを選び、**Geniro → longrun → VRCQ → Import animation on selected avatar** で `%LOCALAPPDATA%\VRCQ\Animations` のファイルを選択します。コントローラーと Expression Parameters の複製に、新しいクリップとローカル用 Bool を追加します。動作を確認してからアップロードしてください。自動アップロードは行いません。

## 配布する人向け

通常の Prefab をそのまま配布し、同じフォルダーに同じ名前の設定ファイルを添えます。たとえば `Lantern.prefab` に `Lantern.vrcq.json` を添え、両方の .meta も同梱します。VRCQ が入っていないプロジェクトでも、設定ファイルは通常のテキストアセットとして読み込まれます。

コードを書かずに設定を作るには、作業用の Prefab インスタンスに一時的に **VRCQ Manifest** コンポーネントを追加します。**Add from avatar parameters…** から既存の項目を選ぶか、Controls にギミックのパラメーター名を入力します。Modular Avatar などで追加される項目にはビルド後の OSC 名を指定します。**Save controls beside prefab…** でファイルを保存し、配布前にこのコンポーネントを取り外してください。保存対象は Controls 欄です。Manifests 欄に手動で割り当てた別ファイルは含まれません。

アバターで有効な複数の Prefab や個人用の VRCQ Manifest はまとめて登録されます。想定外の切り替えを避けるため、同じ OSC アドレスの二重登録は避けてください。アップロード失敗時には新しい設定を書き込みません。設定ファイルに不備があれば Unity Console の `[VRCQ]` 警告を確認してください。設定の不備が SDK のビルドやアップロードを止めることはありません。

## English

The desktop app detects bundled profiles on its own. Use this bridge only to export additional prefab controls by avatar ID during builds.

1. Register the extracted `VPM/dev.vrcq.unity` folder as a local package in VCC and add VRCQ for Unity once per project. Skip this if the project already has the .unitypackage version. Place a supported prefab under your avatar and keep its prefab connection.
2. Use **Build & Test** for Windows or upload normally. For an existing blueprint ID, select the avatar in the Hierarchy and use **Geniro → longrun → VRCQ → Sync selected avatar** to sync without uploading.
3. Turn on **Options → OSC → Enabled** in the VRChat Action Menu and start VRCQ on the same PC. Equip the avatar to load its controls. In VRCQ, **Settings → Advanced → OSC connection** and **Settings → General → Detect compatible avatars** are on by default. Turn them back on if you previously disabled them. Enable **Settings → General → Mouse & key bindings** only if needed. The Emotes sample requires an avatar that uses the integer parameter `VRCEmote` in its Action layer.

**Geniro → longrun → VRCQ → Sync on Windows build** controls automatic sync across projects for this Windows user. Turning it off preserves existing data. To remove the local link, remove the supported prefabs and sync the avatar again. Manual entries in VRCQ stay intact.

Creators can distribute an ordinary prefab and a same-name companion file together, for example `Lantern.prefab` and `Lantern.vrcq.json`. No VRCQ script reference is needed on the shipped prefab. To author the file in Unity, temporarily add **VRCQ Manifest** to a working prefab instance. Use **Add from avatar parameters…** or enter the final parameter names under Controls. Click **Save controls beside prefab…** and remove the component before distribution. Separate files assigned under Manifests are only for local use.

## Local data

The bridge reads active prefab instances and enabled markers at SDK build start. It writes the association on Windows Build & Test success or after a successful Windows upload. It stores only the avatar ID and validated manifests at `%LOCALAPPDATA%\VRCQ\Avatars\<avatar-id>.json`. The bridge never starts an upload, runs commands from a manifest, or sends the settings to a server. A failed build, failed upload, or invalid file leaves the previous settings in place. The SDK strips the optional editor-only marker from the uploaded copy.
