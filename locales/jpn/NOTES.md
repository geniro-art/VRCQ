## 2026-12-28 — VRChat Cloud 上のアバターの 3D プレビュー

**現時点ではスコープ外。** VRChat のアバターメニューのように、VRCQ でモデルを回転・拡大できる機能を検討した。対象は自分でアップロードしたアバターと、着用中の Public アバター。本人の投稿に限定する案や、表示後にファイルを残さない案も含め、当面は見送る。

### 見送る理由

- **取得方法。** VRChat は[アバターのダウンロード時にクライアントを検証する仕組み](https://ask.vrchat.com/t/developer-update-25-july-2024/25764)を公表している。[コミュニティの API 資料](https://vrchat.community/reference/get-own-avatar)には着用中のアバターの情報が載っている。モデルの URL が記載されていても、外部アプリから本体を取得できる保証はない。
- **利用条件。** [VRChat 利用規約](https://hello.vrchat.com/legal)の第 8.1、8.3、12、13.2 条によると、Public 設定や着用だけでゲーム外での複製が自由になるわけではない。自作物の権利は制作者に残る。投稿者本人が外部ビューアーで本体を取得する許可までは確認できず、アクセス制限の回避も禁じられている。ダウンロードは試していない。
- **表示の負担。** [PreviewMode](https://creators.vrchat.com/avatars/animator-parameters/preview-mode/) はゲーム内でプレビュー中かをアバターに伝える値。外部アプリにビューアーを組み込める公式の仕組みは確認できなかった。[Unity AssetBundle](https://creators.vrchat.com/avatars/avatar-size-limits/) を VRCQ で描画するには、マテリアル、シェーダー、アニメーションの再現にも手間がかかる。

### 既存の表示と再検討の条件

「着替え」のサムネイル、VRChat 起動中に「カメラ」で受け取る [Spout の映像](https://docs.vrchat.com/docs/vrchat-202433)、「ポーズ」の人形・棒の表示はそのまま使う。いずれも VRCQ がモデル本体を取得する必要はない。

VRChat が外部向けの公式プレビュー機能を提供した場合や、投稿者向けの取得条件が明確になった場合に再検討する。手元のモデルを表示したい場合は、利用権のある Unity の元データから[ビルド時](https://creators.vrchat.com/sdk/public-sdk-api/)にプレビューを生成し、アバター ID に紐付ける案もある。この案も当面は見送る。
