表情やポーズを変えたり、写真を撮ったりする操作は[公式サイトのデモ](https://vrcq.dev/#demo)で試せます。自分のアバターを操作するには、[Windows 版をインストール](install.md)し、VRChat で [OSC をオン](connect.md)にします。

## 必要なもの

| 必要なもの | 補足 |
| --- | --- |
| Windows 10 または 11（64 ビット） | Mac、Linux、Quest 単体では動きません |
| 同じ PC で動く VRChat | デスクトップモードでも VR でも使えます |
| WebView2 Runtime | 画面の表示に使います。多くの Windows には最初から入っています |

.NET、WSL、PowerShell、Unity は必要ありません。

## 使いたい機能に合わせて準備する

| やりたいこと | 必要なもの |
| --- | --- |
| チャットの下書き、マイクの操作、身長の調整 | [OSC で接続](connect.md)。アカウント連携や Unity は不要です |
| 3D モデルでポーズを作る | [ポーズ](avatar.md)を開きます。VRChat が終了していても使えます |
| ポーズをアバターに反映する | **Runtime Pose** を設定したアバター。VR では OSC トラッカーで一部の部位を動かすこともできます |
| [カメラ](camera.md)の映像を確認する | VRChat でカメラを開き、Spout をオンにします |
| [Expression Menu](expressions.md) を開く | [VRCQ for Unity](unity.md) を入れてビルドしたアバター |
| シェイプキーやオブジェクトを個別に調整する | 対応する Unity パッケージで **Runtime ShapeKey** か **Runtime Object** の対象を選び、再ビルドします |
| [専用ギミック](gimmicks.md)をキーで使う | 対応アバターや作品を用意し、[キー操作](keys.md)をオンにします |
| 着替え、ユーザー、フレンド、ワールド、ホットリロード | [VRChat アカウントと連携](account.md)。着替えには OSC 接続も必要です |
| [Camera Dolly](shots.md) でカメラを動かす | VRC+ |
