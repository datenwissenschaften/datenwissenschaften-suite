# Writer

**DatenwissenschaftenWriter**: a clean Markdown editor for folders built with pandoc.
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
- `open` and `active`: the tabs from last time, relative to the folder. Writer only rewrites
  the file when they change. Keys Writer does not know are kept.

Folders without a project file still work. Their build command and tabs are kept in Writer's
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

Needs Node, Rust (`winget install Rustlang.Rustup`), the MSVC build tools and `make`.

```powershell
npm install
make run        # start from source
make check      # rustfmt, Clippy, the Gherkin acceptance suite
make dist       # installer: src-tauri/target/release/bundle/nsis/Writer_<version>_x64-setup.exe
make install    # build and install for the current user, silently
```

## Layout

- `src-tauri/core/` (`writer-core`): the rules without a window. Covers project files, what a
  path opens as, the file access guard, the tree and build selection. Its behaviour is specified in
  `tests/features/*.feature` (cucumber-rs).
- `src-tauri/src/lib.rs`: Tauri commands, window, file watcher, build processes, PATH refresh.
- `src/bridge.js`: the renderer's calls into Rust.
- `src/editor/livepreview.js`: the CodeMirror decorations behind the live preview.
- `src/editor/setup.js`: editor states per file type, formatting commands, outline.
- `src/app.js`, `src/styles.css`: UI shell and theme (light and dark).
- `build/icon-source/`: the app icon (SVG and 1024 px PNG). `npx tauri icon build/icon-source/writer.png -o src-tauri/icons` regenerates the icon set.

## Design notes

- **Why `.dwriter`**: short for Datenwissenschaften Writer, and no other app registers it. It also
  doesn't read like a game title. Reader learned that the hard way when an exe name made Windows
  start Game Mode.
- **Two crates**: `writer-core` has no Tauri dependency, so its acceptance suite builds and runs
  in seconds. The app crate only wires those rules to commands, dialogs and processes.
- **File access**: the window can read and write files inside the open folder, plus Markdown
  files the user opened on their own. Creating, renaming and deleting stay inside the folder.
- **Settings** live in `%APPDATA%\com.datenwissenschaften.writer\settings.json`. On first start
  Writer copies Pandown's settings from `%APPDATA%\Pandown`.
- **Not covered by automated tests**: drag and drop from Explorer and the native pickers
  (*New Project…*, *Open Project…*, *Open Folder…*). Project creation itself is in the acceptance suite.
