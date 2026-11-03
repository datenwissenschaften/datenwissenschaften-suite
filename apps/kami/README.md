# DatenwissenschaftenReader

A quiet, minimal PDF reader for Windows that fills forms. Mozilla's
[pdf.js](https://github.com/mozilla/pdf.js) does the rendering, form filling and saving.
DatenwissenschaftenReader is a small Electron shell around it.

- Fill in forms (text, checkboxes, dropdowns, the form's own calculations) and save them back
- Find in document, contents sidebar for PDFs with bookmarks, password-protected PDFs
- Print, with the filled-in values
- Light and dark mode (follows Windows until you toggle it), remembers zoom and window size
- One window per document. Unsaved changes are never dropped silently

Not supported: XFA forms (old Adobe-only forms that show "Please wait…"), annotations and signing.

## Shortcuts

| Keys | Action |
| --- | --- |
| Ctrl+O | Open |
| Ctrl+S / Ctrl+Shift+S | Save / save as |
| Ctrl+P | Print |
| Ctrl+F, Enter, Shift+Enter, Esc | Find, next, previous, close |
| Ctrl++ / Ctrl+− / Ctrl+wheel | Zoom |
| Ctrl+0 or click the % | Fit width (click again: fit page) |
| Ctrl+B | Contents sidebar |
| ← → / Home End | Previous/next page, first/last page |
| F11 | Full screen |
| Ctrl+W | Close window |

## Develop

```powershell
npm install
npm start -- C:\path\to\file.pdf   # run from source
npm run dist                       # installer in release\
& "release\DatenwissenschaftenReader Setup 1.0.0.exe" /S   # per-user install to %LOCALAPPDATA%\Programs\DatenwissenschaftenReader
```

The installer registers DatenwissenschaftenReader for `.pdf`. Windows only lets you change the default app yourself:
Settings → Apps → Default apps → search ".pdf" → DatenwissenschaftenReader.

Layout: `main/` is the Electron main process (windows, dialogs, file IO). `src/` is the
renderer (`app.js` drives pdf.js's `PDFViewer`). `scripts/build.mjs` bundles it with esbuild
into `dist/` and copies the pdf.js runtime files (worker, sandbox, cmaps, fonts, wasm).
