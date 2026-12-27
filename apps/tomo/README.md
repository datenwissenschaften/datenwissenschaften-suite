# Tomo (DatenwissenschaftenTomo)

**Tomo** (友, "companion") is one tray app next to the clock that replaces four small tools. Each
becomes a section of Tomo and keeps its name. A Tauri 2 app: the decisions are Rust (`src-tauri/core`),
the Windows side is Rust with the `windows` crate (`src-tauri/src`), and the pop-up is vanilla JS in
WebView2 (`src/`).

| Section | Tab | Replaces | What it does |
| --- | --- | --- | --- |
| Shizuka (静か) | Fan | the Python Shizuka | Picks the ASUS fan profile and Windows power mode from CPU load and learns how much noise is fine where |
| Kanade (奏) | Audio | `kanade.pyw` | Switches the sound output, keeps the microphone as the default, mutes it |
| Ichi (位置) | Windows | `ichi.pyw` | Opens chosen apps maximized on a chosen display |
| Kumo (雲) | Panel | the Electron Klaus | A drop-down Claude Code panel at the top of the screen |
| Saga (探) | Saga | (new) | Finds PDFs by meaning, explains each hit and answers questions with cited pages, via Claude |

- **Tray icon:** left click opens the pop-up, right click has a menu (modes, feedback, next output,
  mute, the panel, Quit). A dot shows Shizuka's tier (green Quiet, blue Balanced, orange Performance)
  and a red badge a muted microphone.
  Tomo pins its icon next to the clock on its first start (Windows 11 hides new icons in the
  overflow); if you move it into the overflow yourself, it stays there.
- **Test mode:** every section starts **off**, with its hotkeys unregistered, until it is switched on
  in its tab. Saga is the exception: it replaces no old tool, so it starts on. While a section is off,
  the old tool stays in charge and Tomo only shows readings (bridge telemetry, audio devices, displays
  and rules). The switches live in
  `%APPDATA%\com.datenwissenschaften.tomo\settings.json`:

  ```json
  { "sections": { "shizuka": false, "kanade": false, "ichi": false, "kumo": false, "saga": true },
    "saga": { "root": "", "excludeFromClaude": [],
              "excludeFromIndex": ["%USERPROFILE%\\Dropbox\\Documents\\Business\\Clients",
                                   "%USERPROFILE%\\Dropbox\\Documents\\Business\\Clients-Vault",
                                   "D:\\Clients"],
              "localOnlyRoots": [] } }
  ```

  A file Tomo can't read (unknown keys, broken JSON) is refused: everything but Saga stays off and
  the pop-up says why.
- **Autostart:** the installer adds an HKCU Run entry (`Tomo`); the uninstaller removes it.
- **Self-updating:** `suite-updater` downloads a new release at start and installs it only when Tomo
  exits, so never while the Kumo panel is open.
- **Log:** `%LOCALAPPDATA%\com.datenwissenschaften.tomo\tomo.log`.

## Shortcuts (only while their section is on)

| Keys | Action |
| --- | --- |
| Ctrl+Alt+F11 | Kanade: next output (for all roles, so calls follow) |
| Ctrl+Alt+M | Kanade: mute or unmute the microphone |
| Ctrl+Alt+K | Kumo: show or hide the panel |
| Ctrl+Alt+F | Saga: show or hide its window |

In the panel: Ctrl+C copies a selection, Ctrl+V or a right click pastes, Shift+Enter is a new line,
Ctrl + / − / 0 zoom, Enter after Claude exits starts it again.

## Shizuka (Fan)

Every 2 s: `score = demand(CPU load) + noise tolerance(context)`. Below 1 is Quiet (Whisper, Best power
efficiency), below 2 Balanced (Standard, Balanced), from 2 Performance (Performance, Best performance).
On battery Auto stops at Balanced; during a call (a microphone in use) it never goes to Quiet.

- **Demand** comes from CPU load (8 s and 90 s averages); a full-screen game counts as heavy load.
- **Noise tolerance** is the sum of learned biases for the audio situation (headphones, music on
  speakers, silent), the focused app and the time of day (night is 22:00 to 07:00).
- It switches up after 6 s and steps down one tier after 75 s.
- **Learning:** "Too loud", "Just right" and "More power", the occasional question in the corner (at
  most every 40 min, 6 per day, rarely once a context has 3 answers) and manual overrides (a fixed mode,
  Fn+F, the Windows power slider) move the biases, never beyond ±1.5. A manual change is held for 15 min.
- Click *Output* to say whether the built-in jack has headphones or a speaker (remembered per device).
- Every 10 minutes everyday apps get the "Power saving" GPU preference so the NVIDIA GPU sleeps;
  choices made in Windows Settings are left alone.
- **Disk alarm:** a notification when C: has less than 30 GB free or loses 20 GB within 5 minutes.
  It never deletes anything.
- **State, read and written as-is:** `%LOCALAPPDATA%\Shizuka\model.json`, `settings.json` and
  `feedback.jsonl`, so nothing learned is lost.
- **Admin bridge:** stays as it is (`shizuka-bridge.ps1`, scheduled task "Shizuka bridge"). Tomo asks for
  a fan profile in `%LOCALAPPDATA%\Shizuka\fan-request.txt` and reads `C:\ProgramData\Shizuka\telemetry.json`.
- **Status API** on `127.0.0.1:47131` while Shizuka is on: `GET /status`, and
  `GET /cmd?do=too_loud|more_power|right|mode|cycle|output|ask|show|quit&value=…` with the header
  `X-Shizuka: 1` (web pages can't send it, so a website can't change the fan profile).

## Kanade (Audio)

Config, read as-is: `%LOCALAPPDATA%\Kanade\config.json` (re-read when Tomo starts).

```json
{"outputs": ["Speakers (Sound Blaster G3)", "Headphones (Realtek(R) Audio)"],
 "microphone": "Microphone (Shure MV7)"}
```

Device names lose a port number ("Microphone (2- Shure MV7)" counts as "Microphone (Shure MV7)").
Next output skips outputs that aren't connected. While on, the microphone is put back as the default
recording device within 2 s if Windows or an app picks another one.

## Ichi (Windows)

Rules, read as-is when Ichi is switched on: `%LOCALAPPDATA%\Ichi\rules.json`.

```json
[{"exe": "mailspring.exe", "display": "portrait", "maximize": true}]
```

Displays: `portrait` (taller than wide), `primary`, `laptop` (the one non-primary landscape display),
`left`, `right`. Windows reports every new window (SetWinEventHook, no polling). Each window is placed
once, checked again after 0.4, 1.2 and 3 s (Electron apps restore their own bounds), so moving it by
hand afterwards sticks. A display that isn't connected leaves the window where it opened.

## Kumo (Panel)

A frameless panel at the top of the monitor under the mouse, 55 % of its height. It runs
`%USERPROFILE%\.claude\launchers\claude-home.cmd` in a pseudo console with `CLAUDE_PANEL=1` (Claude
Code's own `CLAUDECODE`/`CLAUDE_CODE_*` variables are not passed on). Font JetBrainsMono NFM 13, xterm
with the DOM renderer. Closing it only hides it. `TOMO_PANEL_COMMAND=cmd.exe` runs another program instead.
The pop-up's *Show panel* also works while the section is off; the section switch only controls Ctrl+Alt+K.

## Saga (PDF search)

Saga (探, from *sagasu*, to search): Ctrl+Alt+F opens its one window (centred on the monitor under the
mouse). Ask in plain language, for example "the insurance renewal from last year" or "How much did I pay for PI insurance in 2025?".

1. **Plan:** Claude Haiku 5.5 turns the question into keywords, a date range and folder hints, and in
   the same call expands it: synonyms, German and English variants ("car insurance": Kfz-Versicherung,
   Autoversicherung), likely senders and document types (structured JSON). Follow-up questions see the
   earlier ones. The same question again (same day, same thread) reuses the plan without a call.
2. **Search, three ways:** the question's words in the full-text index (SQLite FTS5, BM25), Claude's
   expansion in the same index (weighted 0.6), and the semantic index (cosine similarity of the
   question to every passage). Reciprocal rank fusion merges the three lists by document. Filters that
   leave nothing are dropped.
3. **Rank:** Claude Haiku 5.5 orders the fused top 10 and gives each a one-line reason.
4. **Answer:** for a question that asks for a fact (or on *A* / *Answer from these*), Claude Opus 5.5
   reads the 5 best pages and streams two or three sentences that cite `[n]`; a citation opens the
   source in Kami at the page.

Keys: Enter sends, ↓ ↑ move through results and citations, Enter opens one in Kami
(`--page=N`), *A* answers from that question's results, Ctrl+N starts a new search, Esc goes back to the
question box, or hides the window when the box is empty.

- **Index:** `%LOCALAPPDATA%\Tomo\saga-index.sqlite`, text per page from the PDF's text layer. Pages
  without text go to Tesseract (English) when it is installed (PATH or `Program Files\Tesseract-OCR`);
  JPEG and JPEG 2000 scans only. PDFs that need a password are skipped; Dropbox files that are only
  online are skipped rather than downloaded. The update compares mtime and size, runs in the background
  when the section is switched on and whenever the window opens, and reads changed files on at most
  half the cores.
- **Folder:** the Saga tab's *Folder* (empty means `%USERPROFILE%\Dropbox`).
- **Semantic index:** [multilingual-e5-small](https://huggingface.co/intfloat/multilingual-e5-small)
  (intfloat, MIT, 384 dimensions, 100 languages with German and English among the strongest), the
  official int8 ONNX export (118 MB, plus a 17 MB tokenizer) pinned to revision `614241f6` and checked
  by SHA-256. It downloads on first use into `%LOCALAPPDATA%\Tomo\models` (progress in the Saga window
  and tab); until it is ready, Saga searches with words only. Pages are split into passages of about
  280 words with 40 words of overlap and embedded after the text index, incrementally, on one thread in
  Windows' background mode (low CPU and I/O priority). The vectors sit in the same SQLite file and are
  searched by brute force.
- **What Claude sees:** the question, earlier questions in the thread, and for each hit its file name,
  date, page and a snippet (about 24 words for ranking, 64 for answers). Never a whole file. Folders under
  *Exclude folders from Claude* are never sent; their hits still show, marked "Not sent to Claude".
- **Client data:** folders under *Never index (client data)* (`excludeFromIndex`) are never read, OCR'd,
  embedded or shown, so nothing from them can reach Claude. While the key is missing (every settings
  file from before 3.4.1) it holds `%USERPROFILE%\Dropbox\Documents\Business\Clients` and
  `...\Clients-Vault`. `%VAR%` is expanded and matching is case-insensitive by whole folder names
  (`Clients2` is not under `Clients`). A folder added later leaves the index, with its passages, at the
  next update, and search hides it until then. Saga never follows links or junctions and stays under its
  folder, so a mounted Cryptomator vault (a drive letter or a linked folder) is not read; there is no
  detection by volume label. `D:\Clients` (a vault's client folder once unlocked as drive D:) is in the
  defaults since 3.5.0.
- **Local-only folders** (`localOnlyRoots`, *Local-only folders* in the Saga tab, empty by default): more
  folders to index beside Saga's folder, for example `D:\Company` on an unlocked Cryptomator vault. Their
  PDFs are found by words and by meaning like any other, but nothing from them reaches Claude: no text,
  snippet, title, file name or path goes into the planner, ranker or answer requests, whatever the page
  sends back. Their hits carry a "local only" badge. Never-index folders win inside them. When a
  local-only folder is gone (the vault is locked and its drive letter disappears), search leaves its hits
  out at once and the next update removes its rows and passages; unlocking brings them back at the next
  update. `%VAR%` is expanded. The index in `%LOCALAPPDATA%\Tomo` holds their text unencrypted, so use
  this only on an encrypted disk. A Tomo before 3.5.0 refuses a settings file with this key. To switch it
  on, add to `saga` in the settings file:

  ```json
  "localOnlyRoots": ["D:\\Company"]
  ```
- **API key:** Windows Credential Manager, generic credential `com.datenwissenschaften.tomo.saga.anthropic`
  (entered in the Saga tab, or
  `cmdkey /generic:com.datenwissenschaften.tomo.saga.anthropic /user:anthropic /pass`, which asks for
  it). It is never logged and never sent to a page. `ANTHROPIC_API_KEY` in the environment takes
  precedence. Without a key Saga searches the words of the question, without reasons or answers.
- **Development:** `ANTHROPIC_BASE_URL` points Tomo at another endpoint (a local mock), `TOMO_KAMI_EXE`
  at another Kami.

## Dropped from the old tools

- `shizukaw` and `kanade --list` (Kanso: no CLI scripts). Their functions are the pop-up and the status API.
- Scrolling on the Seelen toolbar item (Seelen UI is uninstalled).
- Kumo's WebGL renderer option (the DOM renderer is the one in use).

## Cutover (with Martin)

1. Install Tomo (`make install` or the setup from the release). It starts in test mode next to Shizuka,
   Kanade, Ichi and Klaus. Check the tray icon and the readings in each tab.
2. One section at a time, stop the old tool, then switch the section on in Tomo and check it:
   1. **Ichi:** quit `ichi.pyw` (Task Manager, `pythonw.exe`), remove its autostart, switch Windows on,
      open Mailspring.
   2. **Kanade:** quit Kanade (tray, Quit), remove `Kanade.lnk` from the Startup folder, switch Audio
      on, try Ctrl+Alt+F11 and Ctrl+Alt+M.
   3. **Shizuka:** quit Shizuka (tray, Quit), disable the scheduled task "Shizuka" (not "Shizuka
      bridge"), switch Fan on, check the fan readings and `http://127.0.0.1:47131/status`.
3. **Klaus last**, outside a Claude session running in Klaus: quit Klaus, remove its autostart and
   uninstall it, then switch Panel on and press Ctrl+Alt+K.

## Develop

See the [suite README](../../README.md#develop). `npm run start` in `apps/tomo` runs it from source
(debug builds never self-update); `make check` runs rustfmt, Clippy and the Gherkin acceptance suite.

## Layout

- `src-tauri/core/` (`tomo-core`): the decisions without Windows. Shizuka's governor, model, asking
  rules, control loop, audio situation, disk alarm and settings; Kanade's output cycling, name cleaning
  and config; Ichi's display selection and rules; the panel's place; Tomo's section switches. Specified
  in `tests/features/*.feature` (cucumber-rs), plus a property test that biases stay within ±1.5.
  `saga/`: the PDF index, the Claude client and its three roles (planner, ranker, answerer).
- `src-tauri/src/`: one folder per section (`shizuka/`, `kanade/`, `ichi/`, `kumo/`, `saga/`), the tray, the
  pop-up, hotkeys and the settings file.
- `src/`: the pop-up (`popup.js`), the Kumo panel (`panel.js`, xterm), Saga (`saga.js`)
  and the question window (`ask.js`).
