# BOOTH の撮影

`BoothShots.cs` は、VRChat 風の小さな広場にアバターを置き、VRChat SDK 付属の標準モーション（`proxy_*`）で撮影します。実際の VRChat の画面ではありません。

用意するもの：Unity 2022.3.22f1 の専用プロジェクトに、VRChat Avatars SDK、lilToon、Lapwing（`Assets/Lapwing`）を入れます。ほかの作業に使うプロジェクトは指定しないでください。

```sh
design/booth/unity/shoot.sh /mnt/c/path/to/unity-project   # build/booth/unity
node design/booth/pages.mjs                                # build/booth/pages
```

アバターを替えるときは、`BoothShots.cs` の先頭のパスと、表情・髪・衣装の名前を変更します。アバターのデータはこのリポジトリに入れません。公開する前に、宣伝画像での利用が規約で認められているかを確認してください。
