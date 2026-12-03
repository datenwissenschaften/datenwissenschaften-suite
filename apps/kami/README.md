# Reader (DatenwissenschaftenReader)

A quiet, minimal PDF and image reader for Windows that fills forms. Mozilla's
[pdf.js](https://github.com/mozilla/pdf.js) does the PDF rendering, form filling and saving.
The app around it is Rust ([Tauri 2](https://tauri.app)) and shows the UI in the system's WebView2.

- Fill in forms (text, checkboxes, dropdowns, the form's own calculations) and save them back
- Find in document, contents sidebar for PDFs with bookmarks, password-protected PDFs
- Images: PNG, JPEG, GIF (animated), WebP, AVIF, BMP, ICO, SVG and TIFF. Fit or zoom, drag to pan,
  ← → through the other images in the same folder
- Print PDFs and images, with a preview and the filled-in values
- Light and dark mode (follows Windows until you toggle it), remembers zoom and window size
- One window per file. Unsaved changes are never dropped silently

Not supported: XFA forms (old Adobe-only forms that show "Please wait…"), annotations and signing,
HEIC/RAW images.

## Shortcuts

| Keys | Action |
| --- | --- |
| Ctrl+O | Open |
| Ctrl+S / Ctrl+Shift+S | Save / save as (PDF) |
| Ctrl+P | Print |
| Ctrl+F, Enter, Shift+Enter, Esc | Find, next, previous, close (PDF) |
| Ctrl++ / Ctrl+− / Ctrl+wheel | Zoom |
| Ctrl+0 or click the % | Fit width (click again: fit page). Images: fit / 100 % |
| Ctrl+B | Contents sidebar |
| ← → / Home End | Previous/next page or image, first/last |
| Double-click an image | Fit / 100 % |
| F11 | Full screen |
| Ctrl+W | Close window |

## Develop

Needs Node, Rust (`winget install Rustlang.Rustup`) and the MSVC build tools.

```powershell
npm install
npm start                                       # run from source (tauri dev)
npm run dist                                    # installer in src-tauri\target\release\bundle\nsis
& "src-tauri\target\release\bundle\nsis\Reader_2.0.0_x64-setup.exe" /S   # per-user install to %LOCALAPPDATA%\Reader
```

The installer registers Reader for `.pdf` and the image types. Windows only lets you change the default
app yourself: Settings → Apps → Default apps → Reader.

Layout: `src-tauri/` is the native side in Rust (`main.rs`: windows, single instance, files, dialogs, recent
files; `print.rs`: printers from the spooler and silent printing through WebView2's print API). `src/` is the
page (`app.js` drives pdf.js's `PDFViewer` and the image view, `bridge.js` is its only way to the native
side). `scripts/build.mjs` bundles it with esbuild into `dist/` and copies the pdf.js runtime files (worker,
sandbox, cmaps, fonts, wasm).
