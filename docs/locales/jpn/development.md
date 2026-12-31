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
| `mise run docs:check` | リポジトリと配布ガイドのリンク、翻訳の構成 |
| `mise run test` | 上のすべて |

## Windows 版をビルドする

WSL で、最初に一度だけ `mise run windows:sdk` を実行し、MSVC の SDK をダウンロードします。Microsoft のライセンスに同意したことになります。別の場所の SDK は `VRCQ_WINSDK` で指定できます。

| コマンド | 作るもの |
| --- | --- |
| `mise run build:windows` | `build/vrcq` の実行用フォルダー |
| `mise run windows:install` | ビルドして、手元の Windows に入れます |
| `mise run windows:archives` | ZIP と unitypackage |
| `mise run windows:installer` | 署名なしの `VRCQ-Installer.exe` と `VRCQ-Setup.exe` を `build/setup` に作成 |
| `mise run windows:msix` | 署名なしの MSIX |
| `mise run windows:store` | Microsoft Store 用の MSIX |
| `mise run release` | すべてのテストと、署名付きの配布ファイル |

署名用の鍵は `VRCQ_SIGNING_KEY` で指定します。鍵をリポジトリに入れないでください。

## ドキュメントを直す

リポジトリ全体を編集するときは、[Dooc](https://www.npmjs.com/package/@dooc-dev/dooc) で直下の `dooc.yaml` を開きます。6 言語の `README.md` を入口に、ガイド、プロジェクトのメモ、`AGENTS.md` をまとめています。

[公式サイトのガイド](https://vrcq.dev/guide/)と配布用の `VRCQ-Guide.html` には `docs/dooc.yaml` を使います。[`docs/README.md`](README.md) から始まり、[目的別の目次](index.md)へ進めます。サイドバーの地球アイコンで日本語と英語を切り替えられます。公式サイトから各機能に直接移動できるように、`#/use/avatar` などの章のパスを維持してください。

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
| `docs/images/site/` | 公式サイトの素材を使った表紙、デモ画面、OSC の図、Unity のパネル |

| コマンド | 内容 |
| --- | --- |
| `mise run docs` | ブラウザーで見ながら編集します |
| `mise run docs:check` | リンク、日英ガイドと 6 言語の README の構成を確認します |
| `mise run docs:build` | 日英を 1 つの HTML にまとめて `build/docs` に出します |
| `mise run docs:images` | シミュレーターの画面を日英とライト・ダークで撮り直します |
| `node design/readme.mjs` | `../vrcq-website` の素材から表紙と公式サイトの画像を更新します |
| `node design/website.mjs` | vrcq.dev の日英のトップページを撮影し、ガイドの `website.md` をリポジトリ用にもコピーします |

手元で変更を確認するには `mise run docs` を使うか、ガイドをビルドして `build/docs/index.html` を開きます。公式サイトには公開中の版のガイドが表示されます。

[公式サイトのページ](website.md)には、vrcq.dev 上でガイドを開いたときに実際のサイトが表示されます。エディターやダウンロード版ではリンク付きのプレビューが表示されます。本文は `docs/` 内の日英の `website.md` で編集し、`node design/website.mjs` でプレビューとリポジトリ側のページを更新します。

公式サイトのソースを使うのは `design/readme.mjs` だけです。別の場所にあるときは引数でパスを指定します。ロゴ、アイコン、デモ写真から表紙を描画し、各翻訳に必要な画像をコピーします。GitHub は Markdown ファイル、Dooc はマニフェストを基準に画像を探すので、両方から参照できる場所に保存します。通常のビルドと閲覧には公式サイトへの接続は不要です。

- ガイドにページを足すときは、英語、日本語、アイコンをそろえ、章の `.dooc.yaml` と `titles.json` に加えます。
- 題名は章の `.dooc.yaml` に書き、本文は `##` から始めます。
- 画面の文言を変えたら、`mise run docs:images` で画像も撮り直します。
- `MCP.md`、`Studio.md`、`Manifest.md` は、ほかの場所からリンクされています。名前を変えないでください。

BOOTH に載せる画像の作り方は、[BOOTH の画像](booth.md)にあります。

## ライセンスと画像のクレジット

VRCQ は MIT ライセンスです。画面とガイドのアイコンには、[ISC ライセンス](https://github.com/geniro-art/VRCQ/blob/main/ui/lucide-LICENSE.txt)の [Lucide](https://lucide.dev) を元にしたものがあります。

表紙と[公式サイト](https://vrcq.dev/)の画像に登場するアバターは [Lapwing](https://kujishift.booth.pm/) © kuji です。アバターの写真は MIT ライセンスの対象外です。背景には [Poly Haven](https://polyhaven.com/) のモデル、素材、空（CC0）を使っています。[公式サイトのライセンス](https://vrcq.dev/NOTICE.txt)も参照してください。
