VRCQ のソースコードを変更したい人と、対応作品を試したい人のためのページです。

## 用意するもの

[mise](https://mise.jdx.dev/getting-started.html) だけを入れてください。Rust、Node.js、pnpm などは、`mise.toml` に書かれたバージョンを mise が入れます。

画面とエンジンの開発は、Linux、macOS、WSL でもできます。Windows 版のビルドは WSL で行います。

```sh
git clone https://github.com/geniro-art/VRCQ.git
cd VRCQ
mise trust
mise run setup
```

コマンドの一覧は `mise tasks` で見られます。

## シミュレーター

VRChat がなくても、画面と MCP を試せます。

```sh
mise run dev
```

ブラウザーで `http://127.0.0.1:5173` を開きます。`ui/` のファイルを保存すると、画面に反映されます。Rust を変えたときは起動し直します。

ポートを選び、MCP も動かすときは次のようにします。

```sh
mise run preview 5173 9232
```

- MCP の接続先は `http://127.0.0.1:9232/mcp` です。
- 合い言葉は、端末に表示された `LOCALAPPDATA` の中の `VRCQ/mcp.token` にあります。
- `vrc_state` の `simulation` が `true` であることを、最初に確かめてください。

シミュレーターは架空のアバターを使います。OSC を VRChat には送らず、動画も作りません。

## テスト

| コマンド | 内容 |
| --- | --- |
| `mise run lint` | 整形、Clippy、Ruff |
| `mise run typecheck` | TypeScript の型 |
| `mise run test:rust` | エンジン、MCP、設定 |
| `mise run test:ui` | Chromium で画面とインストーラーを操作 |
| `mise run docs:check` | このガイドのリンクと英語版 |
| `mise run test` | 上のすべて |

## Windows 版をビルドする

WSL で、最初に一度だけ `mise run windows:sdk` を実行し、MSVC の SDK をダウンロードします。Microsoft のライセンスに同意したことになります。別の場所の SDK は `VRCQ_WINSDK` で指定できます。

| コマンド | 作るもの |
| --- | --- |
| `mise run build:windows` | `build/vrcq` の実行用フォルダー |
| `mise run windows:install` | ビルドして、手元の Windows に入れます |
| `mise run windows:archives` | ZIP と unitypackage |
| `mise run windows:installer` | 署名なしのインストーラー |
| `mise run windows:msix` | 署名なしの MSIX |
| `mise run windows:store` | Microsoft Store 用の MSIX |
| `mise run release` | すべてのテストと、署名付きの配布ファイル |

署名用の鍵は `VRCQ_SIGNING_KEY` で指定します。鍵をリポジトリに入れないでください。

## ドキュメントを直す

ドキュメントはすべて [dooc](https://www.npmjs.com/package/@dooc-dev/dooc) で作っています。リポジトリ直下の `dooc.yaml` が、README、このガイド、`AGENTS.md` をまとめます。配布するのは `docs/` のガイドだけです。原文は英語で、翻訳は `locales/` に置きます。言語は、左下の地球のアイコンで切り替えます。

| 場所 | 内容 |
| --- | --- |
| `README.md` | GitHub に表示する紹介 |
| `locales/<言語>/README.md` | その翻訳。5 つの言語があります |
| `docs/*.md` | 英語のガイド |
| `docs/*.dooc.yaml` | 1 つの章。ページの順番、題名、アイコンを書きます |
| `docs/dooc.yaml` | 配布するガイドの章の順番。`dooc.yaml` とそろえます |
| `docs/locales/jpn/` | 日本語のガイド。ファイル名は英語版と同じです。題名は `titles.json` に書きます |
| `docs/icons/*.svg` | ページのアイコン |
| `docs/images/ui/`、`docs/images/ui-ja/` | 英語と日本語の画面の画像。ダークテーマ用は `docs/themes/dark/` にあります |

| コマンド | 内容 |
| --- | --- |
| `mise run docs` | ブラウザーで見ながら編集します |
| `mise run docs:check` | 間違ったリンク、足りない英語版、アイコンの違いを探します |
| `mise run docs:build` | 日英を 1 つの HTML にまとめて `build/docs` に出します |
| `mise run docs:images` | 画面の画像を、日英とライト・ダークで撮り直します |

- ガイドにページを足すときは、英語、日本語、アイコンをそろえ、章の `.dooc.yaml` と `titles.json` に加えます。
- 題名は章の `.dooc.yaml` に書き、本文は `##` から始めます。
- 画面の文言を変えたら、`mise run docs:images` で画像も撮り直します。
- `MCP.md`、`Studio.md`、`Manifest.md` は、ほかの場所からリンクされています。名前を変えないでください。

BOOTH に載せる画像の作り方は、[BOOTH の画像](booth.md)にあります。

## ライセンス

VRCQ は MIT ライセンスです。画面とガイドのアイコンには、[ISC ライセンス](https://github.com/geniro-art/VRCQ/blob/main/ui/lucide-LICENSE.txt)の [Lucide](https://lucide.dev) を元にしたものがあります。
