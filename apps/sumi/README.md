# Sumi

**DatenwissenschaftenSumi**: a clean Markdown editor for folders built with pandoc.
A Tauri 2 app. The window, files, watching and builds are Rust (`src-tauri/`). The editor is
CodeMirror in WebView2 (`src/`).

- **Live preview while you type**: headings, bold, links, `- [ ]` checkboxes, quotes and
  images render in place. The Markdown markup only appears on the line you are editing.
  Files are never rewritten, so pandoc syntax (`{attr="..."}`, `:::` divs, `$math$`,
  `\latex`, footnotes, citations, YAML front matter) survives byte for byte.
- **Projects**: a folder becomes a project when it holds a `.dwriter` file. Double-clicking
  that file opens the folder with a file tree, tabs, an outline, quick open, and syntax
  highlighting for the rest of the project (`.lua` filters, `.latex` templates, `build.ps1`, YAML).
- **Markdown files on their own**: `.md` and `.markdown` files open as tabs from Explorer,
  the command line, drag and drop or *Open Markdown File…*, also when no project is open.
- **Build + PDF preview**: one button runs the project's build. The PDF that belongs to the
  current file opens beside it (`01-daily.md` → `output/daily.pdf`) and reloads after every build.
- **Sign**: builds, then sends the current file's PDF to a signing service (`POST <service>/api/sign`
  with a bearer token, set in Settings → Signing) and saves the answer in a `signed` folder beside
  the output (`_build/output/policy.pdf` → `_build/signed/policy.pdf`). The service's refusals show
  as messages. Sumi keeps the URL and token in its own settings, never in the project.

## Project files

*New Project…* picks a folder and writes `<folder name>.dwriter` into it. *Open Project…* or
double-clicking the file opens it. A folder opened with *Open Folder…* picks up its project
file by itself. The file is JSON:

```json
{
  "writer": 1,
  "buildCommand": "pandoc {file} -o output/{name}.pdf",
  "open": ["chapters/01-intro.md", "notes.md"],
  "active": "chapters/01-intro.md"
}
```

- `writer`: format version.
- `buildCommand` (optional): the custom build. Settings → *Build command* edits it.
- `open` and `active`: the tabs from last time, relative to the folder. Sumi only rewrites
  the file when they change. Keys Sumi does not know are kept.

Folders without a project file still work. Their build command and tabs are kept in Sumi's
settings on this machine.

## How the build is chosen

1. A custom command (project file, or Settings for plain folders). `{file}`, `{name}` and `{root}` are filled in
2. `build.ps1`, `build.cmd` or `build.sh` in the folder root
3. `Makefile` (if `make` is installed)
4. `defaults*.yaml` → `pandoc -d defaults.yaml`
5. Fallback: `pandoc <current file> -o output/<name>.pdf`

A Markdown file opened without a project builds in its own folder.

## Shortcuts

| Keys | Action |
| --- | --- |
| Ctrl+O / Ctrl+P | Open folder / go to file |
| Ctrl+S / Ctrl+Shift+S | Save / save all |
| Ctrl+Shift+B or F5 | Build (press again to stop) |
| Ctrl+Shift+V | PDF preview |
| Ctrl+J | Build log |
| Ctrl+\\ / Ctrl+Shift+O | Sidebar / outline |
| Ctrl+B, I, E, K | Bold, italic, inline code, link |
| Ctrl+1…6, Ctrl+0 | Heading level, paragraph |
| Ctrl+L | Toggle task checkbox |
| Ctrl+F | Find and replace |
| Ctrl+click | Follow link |
| F11 | Full screen |

## Develop

See the [suite README](../../README.md#develop): `make sumi` runs it from source, `make check` runs
rustfmt, Clippy and the Gherkin acceptance suite.

## Layout

- `src-tauri/core/` (`sumi-core`): the rules without a window. Covers project files, what a
  path opens as, the file access guard, the tree and build selection. Its behaviour is specified in
  `tests/features/*.feature` (cucumber-rs).
- `src-tauri/src/lib.rs`: Tauri commands, window, file watcher, build processes, PATH refresh.
- `src/bridge.js`: the renderer's calls into Rust.
- `src/editor/livepreview.js`: the CodeMirror decorations behind the live preview.
- `src/editor/setup.js`: editor states per file type, formatting commands, outline.
- `src/app.js`, `src/styles.css`: UI shell and theme (light and dark).
- `build/icon-source/`: the app icon (1024 px PNG, drawn by Codex from `codex-prompt.md`). `npx tauri icon build/icon-source/sumi.png -o src-tauri/icons` regenerates the icon set.

## Design notes

- **Why `.dwriter`**: short for Datenwissenschaften Writer, Sumi's earlier name. It stays so existing projects
  keep opening, and no other app registers it. It also
  doesn't read like a game title. Kami learned that the hard way when an exe name made Windows
  start Game Mode.
- **Two crates**: `sumi-core` has no Tauri dependency, so its acceptance suite builds and runs
  in seconds. The app crate only wires those rules to commands, dialogs and processes.
- **File access**: the window can read and write files inside the open folder, plus Markdown
  files the user opened on their own. Creating, renaming and deleting stay inside the folder.
- **Settings** live in `%APPDATA%\com.datenwissenschaften.writer\settings.json`. On first start
  Sumi copies Pandown's settings from `%APPDATA%\Pandown`.
- **Not covered by automated tests**: drag and drop from Explorer and the native pickers
  (*New Project…*, *Open Project…*, *Open Folder…*). Project creation itself is in the acceptance suite.
