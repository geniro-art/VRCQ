VRCQ のソースコードを変更したい人と、対応作品を試したい人のためのページです。

## 用意するもの

| 道具 | バージョン |
| --- | --- |
| Rust | 1.91 以上 |
| Node.js | 22.18 以上 |
| pnpm | 10.28.2 |

画面とエンジンの開発は、Linux、macOS、WSL でもできます。Windows 版のビルドは WSL で行います。

```sh
git clone https://github.com/geniro-art/VRCQ.git
cd VRCQ
pnpm install --frozen-lockfile
```

## シミュレーター

VRChat がなくても、画面と MCP を試せます。

```sh
pnpm dev
```

ブラウザーで `http://127.0.0.1:5173` を開きます。`ui/` のファイルを保存すると、画面に反映されます。Rust を変えたときは起動し直します。

ポートを選び、MCP も動かすときは次のようにします。

```sh
pnpm preview 5173 9232
```

- MCP の接続先は `http://127.0.0.1:9232/mcp` です。
- 合い言葉は、端末に表示された `LOCALAPPDATA` の中の `VRCQ/mcp.token` にあります。
- `vrc_state` の `simulation` が `true` であることを、最初に確かめてください。

シミュレーターは架空のアバターを使います。OSC を VRChat には送らず、動画も作りません。

## テスト

| コマンド | 内容 |
| --- | --- |
| `pnpm typecheck` | TypeScript の型を調べます |
| `cargo test --locked` | エンジン、MCP、設定の検証 |
| `pnpm test:ui` | 画面とインストーラーを Chromium で操作します |
| `pnpm docs:check` | このガイドのリンクと英語版を調べます |
| `pnpm test` | 上のすべてを順に実行します |

## Windows 版をビルドする

WSL に MSVC の SDK（`cargo-xwin` の形式）、`clang-cl`、`lld` を用意します。SDK の場所は `VRCQ_WINSDK` で変えられます。

| コマンド | 作るもの |
| --- | --- |
| `pnpm build:windows` | `build/vrcq` の実行用フォルダー |
| `bash tools/windows.sh --install` | ビルドして、手元の Windows に入れます |
| `bash tools/windows.sh --archives` | ZIP と unitypackage |
| `bash tools/windows.sh --setup` | 署名なしのインストーラー |
| `bash tools/windows.sh --msix` | 署名なしの MSIX |
| `bash tools/windows.sh --store` | Microsoft Store 用の MSIX |
| `pnpm release` | すべてのテストと、署名付きの配布ファイル |

署名用の鍵は `VRCQ_SIGNING_KEY` で指定します。鍵をリポジトリに入れないでください。

## このガイドを直す

ガイドは [dooc](https://www.npmjs.com/package/@dooc-dev/dooc) で作っています。ファイルはすべて `docs/` にあります。

| 場所 | 内容 |
| --- | --- |
| `*.md`、`dooc.yaml` | 日本語の本文と、ページの順番、題名、アイコン |
| `en/` | 英語版。ファイル名は日本語版と同じです |
| `icons/*.svg` | ページのアイコン |
| `images/ui/` | 画面の画像。ダークテーマ用は `themes/dark/` にあります |

| コマンド | 内容 |
| --- | --- |
| `pnpm docs` | ブラウザーで見ながら編集します |
| `pnpm docs:check` | 間違ったリンク、足りない英語版、アイコンの違いを探します |
| `pnpm docs:build` | 1 つの HTML にまとめて `build/docs` に出します |
| `pnpm docs:images` | 画面の画像を、日英とライト・ダークで撮り直します |

- ページを足すときは、日本語、英語、アイコンをそろえ、両方の `dooc.yaml` に加えます。
- 題名は `dooc.yaml` に書き、本文は `##` から始めます。
- 画面の文言を変えたら、`pnpm docs:images` で画像も撮り直します。
- `MCP.md`、`Studio.md`、`Manifest.md` は、ほかの場所からリンクされています。名前を変えないでください。

## ライセンス

VRCQ は MIT ライセンスです。画面とガイドのアイコンには、[ISC ライセンス](https://github.com/geniro-art/VRCQ/blob/main/ui/lucide-LICENSE.txt)の [Lucide](https://lucide.dev) を元にしたものがあります。
