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
| `mise run docs:check` | Links and translations in the repository and guide |
| `mise run test` | All of the above |

## Build for Windows

In WSL, run `mise run windows:sdk` once to download the MSVC SDK. This accepts Microsoft's license. Set `VRCQ_WINSDK` to use an SDK in another location.

| Command | Produces |
| --- | --- |
| `mise run build:windows` | A runnable folder in `build/vrcq` |
| `mise run windows:install` | The same, installed on your Windows |
| `mise run windows:archives` | The ZIP and unitypackage |
| `mise run windows:installer` | Unsigned `VRCQ-Installer.exe` and `VRCQ-Setup.exe` in `build/setup` |
| `mise run windows:msix` | An unsigned MSIX |
| `mise run windows:store` | An MSIX for Microsoft Store |
| `mise run release` | All tests, then signed release files |

Set the signing key with `VRCQ_SIGNING_KEY`. Never put a key in the repository.

## Edit the documents

Open `dooc.yaml` with [Dooc](https://www.npmjs.com/package/@dooc-dev/dooc) to edit the whole repository. It starts at `README.md` in six languages and includes the guide, project notes and `AGENTS.md`.

The [guide on vrcq.dev](https://vrcq.dev/guide/) and the downloadable `VRCQ-Guide.html` use `docs/dooc.yaml`. This build opens at [`docs/README.md`](README.md) and links to the [task index](index.md). Use the globe in the sidebar to switch between English and Japanese. Keep chapter paths such as `#/use/avatar` stable so links from the website open the right page.

| Location | Contents |
| --- | --- |
| `README.md` | The introduction on GitHub |
| `locales/<language>/README.md` | Its translations, in five languages |
| `docs/*.md` | The guide in English |
| `docs/*.dooc.yaml` | One chapter each: the order, titles and icons of its pages |
| `docs/dooc.yaml` | The order of the chapters in the distributed guide. Keep `dooc.yaml` the same |
| `docs/locales/jpn/` | The guide in Japanese, with the same file names. Page titles are in `titles.json` |
| `docs/icons/*.svg` | Page icons |
| `docs/images/ui/`, `docs/images/ui-ja/` | Screenshots in English and Japanese. Dark versions are in `docs/themes/dark/` |
| `docs/images/site/` | Cover, demo screenshots, OSC diagram and Unity panel from the website |

| Command | What it does |
| --- | --- |
| `mise run docs` | Opens the guide in a browser for editing |
| `mise run docs:check` | Checks links, the English and Japanese guide and all six READMEs |
| `mise run docs:build` | Builds a single HTML file with both languages in `build/docs` |
| `mise run docs:images` | Captures the app simulator in both languages and themes |
| `node design/readme.mjs` | Refreshes the cover and site images from `../vrcq-website` |
| `node design/website.mjs` | Captures both homepages on vrcq.dev and copies the guide's `website.md` pages into the repository tree |

To review local edits, use `mise run docs` or open `build/docs/index.html` after rebuilding. The public guide follows the release published on the website.

The [website page](website.md) shows the live site when the guide is hosted on vrcq.dev. The editor and downloaded guide show a linked preview. Edit the two copies of `website.md` under `docs/` and run `node design/website.mjs` to refresh the previews and repository pages.

Only `design/readme.mjs` needs a website checkout. Pass its path as an argument if it is elsewhere. It renders the cover from the logo, icons and demo photos, then copies the images needed for each translation. GitHub resolves images relative to the Markdown file. Dooc resolves them relative to the manifest. The checked-in copies let both work offline.

- For a new page in the guide, add the English page, the Japanese page and an icon, then list it in its chapter and `titles.json`.
- Write the title in the chapter's `.dooc.yaml`, and start the page's headings at `##`.
- After changing text in the window, run `mise run docs:images`.
- Other places link to `MCP.md`, `Studio.md` and `Manifest.md`. Do not rename them.

[BOOTH images](booth.md) explains how to make the images for the shop page.

## License and image credits

VRCQ is under the MIT license. Some icons in the window and this guide are based on [Lucide](https://lucide.dev), under the [ISC license](https://github.com/geniro-art/VRCQ/blob/main/ui/lucide-LICENSE.txt).

The avatar in the cover and [website](https://vrcq.dev/) images is [Lapwing](https://kujishift.booth.pm/) © kuji. These photos are excluded from the MIT license. The backgrounds use models, materials and skies from [Poly Haven](https://polyhaven.com/) (CC0). See the [website notice](https://vrcq.dev/NOTICE.txt).
