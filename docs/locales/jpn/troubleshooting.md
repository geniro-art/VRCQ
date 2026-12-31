困っていることに近い項目を選んでください。どの場合も、最初に左下の鎖が[つながっているか](connect.md)を見ると早く解決します。

<details>
<summary>VRChat とつながらない</summary>

1. VRChat のアクションメニューで **オプション → OSC → Enabled** をオンにします。
2. VRCQ の左下の鎖を、オフにしてからオンにします。
3. **設定 → 詳細設定 → 送信ポート** を空欄にして保存します。

</details>

<details>
<summary>「受信ポート 9001 は使用中です。」と表示される</summary>

ほかの OSC アプリが、VRChat からの知らせを先に受け取っています。VRCQ から操作はできますが、着替えなどに気づくのが遅れることがあります。

1. ほかの OSC アプリを閉じます。
2. VRCQ の鎖を、オフにしてからオンにします。

どちらのアプリも使いたいときは、もう一方のアプリの受信ポートを変えてください。

</details>

<details>
<summary>専用ギミックに何も出ない</summary>

[専用ギミック](gimmicks.md)の「表示されないとき」を順に試します。作品が VRCQ に対応しているかどうかは、作者の説明を確認してください。

</details>

<details>
<summary>キーを押しても動かない</summary>

- **設定 → 一般 → マウス・キー操作** がオンか見ます。
- VRChat のウィンドウをクリックして、一番手前にします。
- 着替えた直後は、少し待ちます。
- VR モードでは、作品によってキーを使えません。
- VRChat のカメラを開いていると、初期設定では止まります。
- その作品が **ON** になっているか、[専用ギミック](gimmicks.md)で見ます。

</details>

<details>
<summary>1 回押したのに 2 回動く、勝手に動く</summary>

同じアバターの値を、ほかの OSC アプリも動かしている可能性があります。ほかのアプリを閉じて試してください。同じキーを複数の作品に割り当てていないかも、[キーとマウス](keys.md)の **割り当て** で確かめます。

</details>

<details>
<summary>「重複した操作を除外しました。」と表示される</summary>

同じ値を動かす設定が 2 つ以上あります。VRCQ は優先順位の高いほうだけを使うので、そのままでも動きます。表示を消すには、**設定 → 詳細設定 → 手動登録** か `Manifests` フォルダーから、いらないほうを外します。

</details>

<details>
<summary>カメラの映像が出ない</summary>

[カメラ](camera.md)の「映像が出ないとき」を試します。

</details>

<details>
<summary>Expression Menu が出ない</summary>

[VRCQ for Unity](unity.md) を入れて、アバターをアップロードし直す必要があります。入れたのに出ない場合は、NDMF の **Apply on Build** がオンか、Windows 向けにビルドしたかを確かめます。

</details>

<details>
<summary>ShapeKey や Object に項目が出ない</summary>

[Unity パッケージ](unity.md)のバージョンを確認し、使いたいキーやオブジェクトを選びます。Windows 向けにビルドしたアバターを着て、**送信ポート** を自動に戻し、検索欄を空にします。オンにした小物が見えない場合は、[Object](expressions.md) で親がオンか確認してください。

</details>

<details>
<summary>ポーズが編集画面でしか動かない</summary>

[ポーズ画面](avatar.md)の **VRChatに反映** をオンにし、左下の鎖を確認します。指を動かすには **Runtime Pose** を設定してビルドしたアバターを使います。VR では OSC トラッカーでも体の一部を動かせますが、頭・手首・指は対象外です。

</details>

<details>
<summary>着替え、フレンド、ワールドが使えない</summary>

着替えには [OSC 接続](connect.md)も必要です。[アカウント連携](account.md)の状態を見ます。**再連携が必要です** と出ていれば、もう一度連携します。**通信制限中** のときは、しばらく待ってください。何度も更新を押すと、制限が長引くことがあります。

</details>

<details>
<summary>更新できない</summary>

インターネットの接続を確かめて、もう一度押します。それでも失敗するときは、[リリースページ](https://github.com/geniro-art/VRCQ/releases/latest)からインストーラーをダウンロードして、上書きでインストールします。設定は残ります。

</details>

<details>
<summary>VRCQ が起動しない、画面が真っ白になる</summary>

1. Microsoft の [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) を入れ直します。
2. ZIP 版なら、ZIP の中から直接開いていないか確かめます。必ず展開してから開きます。
3. 設定ファイルが原因かもしれません。VRCQ を終了し、`%LOCALAPPDATA%\VRCQ\settings.json` の名前を変えてから起動します。直ったら、元のファイルが壊れていました。

</details>

## それでも直らないとき

GitHub の [Issues](https://github.com/geniro-art/VRCQ/issues) で知らせてください。次のことが分かると、原因を探しやすくなります。

- VRCQ のバージョン（**設定 → 一般** に表示されます）
- インストール版か、ZIP 版か
- したこと、起きたこと、期待したこと
- 画面に出たメッセージ

`mcp.token` と `cloud.sqlite3` は、だれにも渡さないでください。画面の画像を載せるときは、フレンドの名前などが写っていないか確かめてください。
