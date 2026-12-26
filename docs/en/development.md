This page is for people who want to change VRCQ's source code or test products against it.

## What you need

| Tool | Version |
| --- | --- |
| Rust | 1.91 or later |
| Node.js | 22.18 or later |
| pnpm | 10.28.2 |

You can work on the window and the engine on Linux, macOS or WSL. Windows builds are made in WSL.

```sh
git clone https://github.com/geniro-art/VRCQ.git
cd VRCQ
pnpm install --frozen-lockfile
```

## Simulator

Try the window and MCP without VRChat.

```sh
pnpm dev
```

Open `http://127.0.0.1:5173` in a browser. Changes to files in `ui/` appear when you save. Restart after changing Rust code.

To choose the port and run MCP as well:

```sh
pnpm preview 5173 9232
```

- MCP is at `http://127.0.0.1:9232/mcp`.
- The token is `VRCQ/mcp.token` inside the `LOCALAPPDATA` shown in the terminal.
- First check that `simulation` is `true` in `vrc_state`.

The simulator uses a made-up avatar. It never sends OSC to VRChat and does not create videos.

## Tests

| Command | What it checks |
| --- | --- |
| `pnpm typecheck` | TypeScript types |
| `cargo test --locked` | Engine, MCP and settings |
| `pnpm test:ui` | The window and installer in Chromium |
| `pnpm docs:check` | Links in this guide |
| `pnpm test` | All of the above in order |

## Build for Windows

In WSL, provide an MSVC SDK in the `cargo-xwin` layout, `clang-cl` and `lld`. Set `VRCQ_WINSDK` to use another SDK location.

| Command | Produces |
| --- | --- |
| `pnpm build:windows` | A runnable folder in `build/vrcq` |
| `bash tools/windows.sh --install` | The same, installed on your Windows |
| `bash tools/windows.sh --archives` | The ZIP and unitypackage |
| `bash tools/windows.sh --setup` | An unsigned installer |
| `bash tools/windows.sh --msix` | An unsigned MSIX |
| `bash tools/windows.sh --store` | An MSIX for Microsoft Store |
| `pnpm release` | All tests, then signed release files |

Set the signing key with `VRCQ_SIGNING_KEY`. Never put a key in the repository.

## Edit this guide

The guide is made with [dooc](https://www.npmjs.com/package/@dooc-dev/dooc). Everything is in `docs/`.

| Location | Contents |
| --- | --- |
| `*.md`, `dooc.yaml` | Japanese pages, with their order, titles and icons |
| `en/` | The English edition, with the same file names |
| `icons/*.svg` | Page icons |
| `images/ui/` | Screenshots. Dark versions are in `themes/dark/` |

| Command | What it does |
| --- | --- |
| `pnpm docs` | Opens the guide in a browser for editing |
| `pnpm docs:check` | Finds broken links, missing translations and mismatched icons |
| `pnpm docs:build` | Builds a single HTML file in `build/docs` |
| `pnpm docs:images` | Takes every screenshot again in both languages and themes |

- For a new page, add the Japanese page, the English page and an icon to both `dooc.yaml` files.
- Write the title in `dooc.yaml`, and start the page's headings at `##`.
- After changing text in the window, run `pnpm docs:images`.
- Other places link to `MCP.md`, `Studio.md` and `Manifest.md`. Do not rename them.

## License

VRCQ is under the MIT license. Some icons in the window and this guide are based on [Lucide](https://lucide.dev), under the [ISC license](https://github.com/geniro-art/VRCQ/blob/main/ui/lucide-LICENSE.txt).
