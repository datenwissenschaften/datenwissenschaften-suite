# Pandown

A clean, MarkText-style Markdown editor for folders that are built with pandoc.

- **Live preview while you type**: headings, bold, links, `- [ ]` checkboxes, quotes and
  images render in place. The Markdown markup only appears on the line you are editing.
  Files are never rewritten, so pandoc syntax (`{attr="..."}`, `:::` divs, `$math$`,
  `\latex`, footnotes, citations, YAML front matter) survives byte for byte.
- **Project folders**: a file tree, tabs, an outline, quick open, and syntax highlighting
  for the rest of the project (`.lua` filters, `.latex` templates, `build.ps1`, YAML).
- **Build + PDF preview**: one button runs the project's build. The PDF that belongs to the
  current file opens beside it (`01-daily.md` → `output/daily.pdf`) and reloads after every build.

## Run

```powershell
npm install
npm start                       # or: npm start -- C:\path\to\project
npm run dist                    # Windows installer in release/ via electron-builder
```

## How the build is chosen

1. A custom command set in Settings for that folder (`{file}`, `{name}` and `{root}` are substituted)
2. `build.ps1`, `build.cmd` or `build.sh` in the folder root
3. `Makefile` (if `make` is installed)
4. `defaults*.yaml` → `pandoc -d defaults.yaml`
5. Fallback: `pandoc <current file> -o output/<name>.pdf`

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

## Layout

- `main/` - Electron main process (files, watcher, project detection, builds) and preload bridge
- `src/editor/livepreview.js` - the CodeMirror decorations behind the live preview
- `src/editor/setup.js` - editor states per file type, formatting commands, outline
- `src/app.js`, `src/styles.css` - UI shell and theme (light and dark)

Dev aid: `PANDOWN_SCREENSHOT=out.png [PANDOWN_SCRIPT="js"] electron . <folder>` renders the
window off-screen, optionally runs the script, saves a screenshot and quits.
