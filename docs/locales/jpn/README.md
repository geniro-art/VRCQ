<div align="center">

<a href="https://vrcq.dev/"><img src="images/site/cover.jpg" width="960" alt="VRCQ 公式サイトへ"></a>

**[ブラウザーで試す](https://vrcq.dev/#demo)** · [Windows 版をダウンロード](https://vrcq.dev/download/VRCQ-Setup.exe) · [VRCQ for Unity](https://vrcq.dev/unity/) · [目的別の目次](index.md)

</div>

VRCQ は、Windows のデスクトップから VRChat のポーズ、撮影、チャットを操作できるアプリです。[vrcq.dev](website.md) のデモでは、VRChat を起動せずにサンプル画像で操作を試せます。

## 最初の 3 ステップ

1. VRChat と同じ PC に [VRCQ をインストール](install.md)して、スタートメニューから開きます。
2. VRChat のアクションメニューで **オプション → OSC → Enabled** をオンにします。デスクトップモードでは `R` キーでメニューを開けます。
3. 左下の鎖がつながったら、**コミュニケーション** で短い文章を入力して **下書きを送る** を押します。VRChat の入力欄に文章が入るので、送る前に内容を確認できます。

ここまでは Unity もアカウント連携も不要です。鎖が点滅したままなら[接続を確認](connect.md)してください。

## アバターの写真を撮ってみる

| [ポーズを決める](avatar.md) | [カメラで撮る](camera.md) |
| --- | --- |
| <img src="images/site/pose-ja.webp" width="440" alt="3D モデルの手を選んだポーズ画面"> | <img src="images/site/camera-ja.webp" width="440" alt="カメラでアバターの構図を確認する画面"> |

1. モデルの手をドラッグして上げてみます。編集はオフラインでもできます。全身や指の動きを送るには [Runtime Pose](unity.md) を設定し、**VRChatに反映** をオンにします。
2. VRChat でカメラを開き、**Spout** をオンにします。映像を見ながら構図を決め、タイマーを設定して **撮影** を押します。

[画面の見かた](use.md) · [アカウント連携](account.md) · [作品を作る人へ](creators.md) · [困ったとき](troubleshooting.md)

このガイドは開発版に合わせています。0.0.18 では **コミュニケーション** は **アバター** の中にあり、複数のページは横に並びます。開発版では独立した [Object 画面](expressions.md)、別ウィンドウ、[モーションの読み込みと書き出し](motion.md)が加わりました。お使いの版の手順は、[リリース一覧](https://github.com/geniro-art/VRCQ/releases)から該当する版の `VRCQ-Guide.html` を開いてください。

VRCQ は非公式のソフトウェアです。VRChat Inc. とは関係がなく、承認も受けていません。[プライバシー](privacy.md) · [画像のクレジット](development.md)
