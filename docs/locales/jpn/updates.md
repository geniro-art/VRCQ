[vrcq.dev](https://vrcq.dev/) から配布版を入手できます。[GitHub のリリース一覧](https://github.com/geniro-art/VRCQ/releases)には、バージョンごとにファイルが並びます。検証するときは配布元とバージョンをそろえてください。

## 配布ファイル

| ファイル | 内容 |
| --- | --- |
| [VRCQ-Setup.exe](https://vrcq.dev/download/VRCQ-Setup.exe) | Windows 用セットアップ。アプリ内更新でも使います |
| [VRCQ-Installer.exe](https://vrcq.dev/download/VRCQ-Installer.exe) | オンラインで版を選べるインストーラー。手順は[インストールと更新](install.md)を参照 |
| [VRCQ.zip](https://vrcq.dev/download/VRCQ.zip) | ZIP 版 |
| `VRCQ-Windows.zip` | `VRCQ.zip` と同じ内容。以前の名前です |
| [VRCQ-Guide.html](https://github.com/geniro-art/VRCQ/releases/latest/download/VRCQ-Guide.html) | そのバージョンのガイド。ダウンロードするとオフラインで読めます |
| `VRCQ-Emotes.unitypackage` | Unity 用の小さなサンプル |
| `latest.json` | アプリの更新情報 |
| `*.sig` | minisign の署名 |
| [SHA256SUMS](https://vrcq.dev/download/SHA256SUMS) | 各ファイルの SHA-256 |

## アプリからの更新

1. GitHub から `latest.json` と署名を取得します。
2. VRCQ に入っている公開鍵で、署名を確かめます。
3. 新しい版なら、インストーラーと署名を取得します。
4. インストーラーの署名と、対象のバージョンを確かめます。
5. 押している操作を離して VRCQ を閉じ、インストールして開き直します。

署名が合わないファイルは実行しません。確認はボタンを押したときだけ行います。

## 自分で確かめる

PowerShell で SHA-256 を計算し、`SHA256SUMS` と比べます。

```powershell
Get-FileHash .\VRCQ-Setup.exe -Algorithm SHA256
```

minisign の公開鍵は、リポジトリの [update.pub](https://github.com/geniro-art/VRCQ/blob/main/tools/update.pub) にあります。Windows の Authenticode 署名は付いていません。

## インストールされるもの

- アプリ本体は、選んだフォルダーに入ります。管理者の権限は使いません。
- スタートメニューにショートカットを作ります。
- 「インストールされているアプリ」に、今の Windows ユーザー用として登録します。

更新しても、設定と `Manifests` フォルダーは残ります。

## MSIX 版

MSIX 版は Windows 10 バージョン 1809 以降で動きます。ほかの版と違う点は次のとおりです。

| 項目 | MSIX 版 |
| --- | --- |
| 更新と削除 | Windows が行います。VRCQ の画面にはボタンがありません |
| `Manifests` フォルダー | 使えません。**手動登録** で読み込みます |
| 自動起動 | Windows の「スタートアップ アプリ」で管理します |
| MCP のコマンド | `%LOCALAPPDATA%\Microsoft\WindowsApps\VRCQ.exe` |
| 表示されるバージョン | 先頭の数字が 1 大きくなります |

現在のリリースページでは配布していません。
