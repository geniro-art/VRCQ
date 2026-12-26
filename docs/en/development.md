This page is for people who want to change VRCQ's source code or test products against it.

## What you need

Install only [mise](https://mise.jdx.dev/getting-started.html). It installs Rust, Node.js, pnpm and the rest at the versions in `mise.toml`.

You can work on the window and the engine on Linux, macOS or WSL. Windows builds are made in WSL.

```sh
git clone https://github.com/geniro-art/VRCQ.git
cd VRCQ
mise trust
mise run setup
```

List every command with `mise tasks`.

## Simulator

Try the window and MCP without VRChat.

```sh
mise run dev
```

Open `http://127.0.0.1:5173` in a browser. Changes to files in `ui/` appear when you save. Restart after changing Rust code.

To choose the port and run MCP as well:

```sh
mise run preview 5173 9232
```

- MCP is at `http://127.0.0.1:9232/mcp`.
- The token is `VRCQ/mcp.token` inside the `LOCALAPPDATA` shown in the terminal.
- First check that `simulation` is `true` in `vrc_state`.

The simulator uses a made-up avatar. It never sends OSC to VRChat and does not create videos.

## Tests

| Command | What it checks |
| --- | --- |
| `mise run lint` | Formatting, Clippy and Ruff |
| `mise run typecheck` | TypeScript types |
| `mise run test:rust` | Engine, MCP and settings |
| `mise run test:ui` | The window and installer in Chromium |
| `mise run docs:check` | Links and translations in this guide |
| `mise run test` | All of the above |

## Build for Windows

In WSL, run `mise run windows:sdk` once to download the MSVC SDK. This accepts Microsoft's license. Set `VRCQ_WINSDK` to use an SDK in another location.

| Command | Produces |
| --- | --- |
| `mise run build:windows` | A runnable folder in `build/vrcq` |
| `mise run windows:install` | The same, installed on your Windows |
| `mise run windows:archives` | The ZIP and unitypackage |
| `mise run windows:installer` | An unsigned installer |
| `mise run windows:msix` | An unsigned MSIX |
| `mise run windows:store` | An MSIX for Microsoft Store |
| `mise run release` | All tests, then signed release files |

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
| `mise run docs` | Opens the guide in a browser for editing |
| `mise run docs:check` | Finds broken links, missing translations and mismatched icons |
| `mise run docs:build` | Builds a single HTML file in `build/docs` |
| `mise run docs:images` | Takes every screenshot again in both languages and themes |

- For a new page, add the Japanese page, the English page and an icon to both `dooc.yaml` files.
- Write the title in `dooc.yaml`, and start the page's headings at `##`.
- After changing text in the window, run `mise run docs:images`.
- Other places link to `MCP.md`, `Studio.md` and `Manifest.md`. Do not rename them.

## License

VRCQ is under the MIT license. Some icons in the window and this guide are based on [Lucide](https://lucide.dev), under the [ISC license](https://github.com/geniro-art/VRCQ/blob/main/ui/lucide-LICENSE.txt).
