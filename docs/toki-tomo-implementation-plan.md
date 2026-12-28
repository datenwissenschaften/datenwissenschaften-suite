# Toki and Tomo: implementation plan

This plan covers two apps joining the Datenwissenschaften Suite next to Kami and Sumi:

- **Toki** (時, time) is a new time tracker.
- **Tomo** (友, companion) is one tray app that replaces four Python and Electron tools:
  - Shizuka (fan and power);
  - Kanade (audio switch);
  - Ichi (window placement);
  - Klaus (drop-down Claude Code panel), renamed Kumo (雲, cloud) on 2026-12-21, removed in 3.7.0.

Martin chose all of the following in interviews (2026-12-21). Items are removed from this plan once they are verified. When no open items remain, the file is deleted and its lasting decisions move to the READMEs.

## Decisions

| Topic | Decision |
| --- | --- |
| Toki purpose | Bill client work: customers, projects, hourly rates |
| Toki platform | A suite app (Tauri) with local data only. No server or API. |
| Toki recording | Manual entries (day view) and a week grid. No timer. Quarter-hour precision. |
| Toki tasks | Free text per entry (usually ticket key + title), with autocomplete from earlier tasks of the same project |
| Toki rates | Each customer has a default hourly rate; a project may override it. A rate is valid from a date, so old hours keep their old rate. EUR. |
| Toki budgets | Hours per project, with warnings at 80 % and 100 %. A dashboard shows the month. No share links. |
| Toki report | Unchanged from the old titra-based `Timesheets` tool (details below). Always English. |
| Toki data | One SQLite file. Its location is a setting; Martin's points to Dropbox. |
| Tray tools | One Rust tray app, Tomo. Shizuka, Kanade, Ichi and Klaus become its sections and keep their names. |
| Old tools | Uninstalled only after Martin has switched to Tomo. Klaus last, because the Claude session may be running inside it. |

### Kanso conflicts (Martin's choices win)

- Kanso asks for an API and small microservices behind every feature. Toki and Tomo are local desktop apps, so their Tauri commands are the API boundary.
- Kanso says never to write CLI scripts. Kanade has `--list` and Shizuka has `shizukaw`. Tomo drops both; their functions move into its UI and its local status API.

## Toki

### Data model (SQLite, `toki-core`)

- **customer:**
  - name, short name (used in "Approved by …"), address lines;
  - default rate history `(valid_from, eur_per_hour)`;
  - report folder.
- **project:**
  - customer, name (for example `PRJ-2026-01`), purchase order (empty means none);
  - optional rate override history, hour budget (optional), archived.
- **entry:** date, project, task text, quarters (an integer; 1 quarter = 0.25 h).
  - The pair (date, project, task) is unique. Entering hours again for the same day, project and task replaces the old value.
  - Zero hours deletes the entry.
- **company** (settings, stored in the database):
  - name and address lines;
  - logo path and signature image path;
  - "Submitted by" text.
  - These come from the user's settings, never from the repository: the repo is public and must not hold a signature.

### Rules (Gherkin in `apps/toki/src-tauri/core/tests/features`)

1. **Duration parsing:**
   - `1:30`, `1.5`, `1,5`, `90m` and `2` are accepted.
   - Anything that isn't a positive multiple of 0.25 h, up to 24 h per entry, is rejected with a message.
2. **Day total:** at most 24 h per day across all entries.
3. **Upsert:** an entry keeps its key (date, project, task), and 0 h removes it.
4. **Task autocomplete:** suggests the project's tasks, most recently used first, matching a typed prefix or any word.
5. **Effective rate:** the project override valid on the entry's date, otherwise the customer rate valid on that date. No rate means "unbilled", and the dashboard shows this.
6. **Budget:** the share used is hours booked against the budget, warning at ≥ 80 % and over at ≥ 100 %.
7. **Week grid:**
   - rows are (project, task) pairs with hours in that ISO week, plus rows the user adds;
   - cells hold one day's hours;
   - editing a cell is an upsert.
8. **Month dashboard:**
   - hours and amount per customer and project for a month;
   - budget states;
   - unbilled hours.
9. **Report model** for (project, month):
   - title `Performance Report <Month YYYY>`;
   - `Purchase Order <po>` when set;
   - "Bill To" is the customer's name and address;
   - rows are summed hours per task, sorted by task, with two decimals;
   - a total;
   - "Submitted by <company>" and "Approved by <customer short name>";
   - file name `Performance_Report_<project with non-alphanumerics replaced by ->_<Month>_<YYYY>.pdf`.
   - A month without hours means no report, with a message.
10. **Data file:**
    - created on first start;
    - schema version checked on open; a newer, unknown schema is refused instead of guessed;
    - plain journal mode (not WAL), so Dropbox syncs a single file.

### Report layout (from the old `pdf_generator.py` and the March 2026 report)

- **Page:** A4 portrait.
- **Top right:** the company name in bold; the address in italics below it; `Date: YYYY-MM-DD` (the day it was generated).
- **Left:** the bold title `Performance Report March 2026`, with `Purchase Order …` in italics beneath it.
- **Bill To block:** "Bill To:", then the customer name and address in bold.
- **Table:**
  - columns Task (wide) and Hours (narrow, centred), with borders;
  - a small font for the rows;
  - a bold Total row.
- **Signatures:** two signature lines. The left one has the signature image above it and "Submitted by …"; the right one has "Approved by …".
- **Footer:** the logo, centred; `Page n/N` on the right.
- **Rendering:**
  - Toki renders the report as HTML in a hidden WebView2 window and saves it with `ICoreWebView2_7::PrintToPdf`, the same WebView2 printing family Kami already uses.
  - The PDF goes into the customer's report folder, then opens in the default PDF app.

### Screens

- **Day:**
  - pick a date;
  - a list of entries (project, task, hours) with an add row;
  - the day total.
- **Week:** the grid for an ISO week, with previous and next buttons.
- **Dashboard:** the month, per customer and project; hours, amount, budget bars, unbilled.
- **Reports:** pick a project and month, then Generate. The result opens.
- **Settings:**
  - the data file location;
  - company details, logo and signature;
  - customers, projects and rates.

## Tomo

- **One process:** a tray icon next to the clock, a pop-up window (sections Fan, Audio, Windows, Panel) and global hotkeys.
- **Autostart:** an HKCU Run entry made by the installer.
- **Self-updating:** `suite-updater`, but installing only on exit or when idle, never while the Kumo panel is open.
- **Shizuka (fan and power):**
  - Port the Python logic:
    - `brain.py`: the governor, model and asking rules, moved into `tomo-core` behind Gherkin and property tests;
    - `engine.py`: the control loop;
    - sensors, power overlay, audio context and microphone-in-use;
    - GPU preferences;
    - the disk alarm.
  - The admin bridge (`shizuka-bridge.ps1`, scheduled task "Shizuka bridge", Highest) stays as it is: it is the only part needing admin rights, and Tomo talks to it through the same files.
  - The learned state (`%LOCALAPPDATA%\Shizuka\model.json`, `settings.json`, `feedback.jsonl`) is read as-is, so nothing learned is lost.
  - The status API stays on `127.0.0.1:47131`.
- **Kanade (audio):**
  - Ctrl+Alt+F11 switches to the next output, for all roles.
  - Ctrl+Alt+M toggles the microphone mute (shown on the icon).
  - The configured microphone is kept as the default every 2 s.
  - Config: `%LOCALAPPDATA%\Kanade\config.json`, read as-is.
  - Uses the windows crate's `IMMDeviceEnumerator`, `IAudioEndpointVolume` and the undocumented `IPolicyConfig` (vtable 13), as in `kanade.pyw`.
- **Ichi (windows):**
  - `SetWinEventHook(EVENT_OBJECT_SHOW)` with rules from `%LOCALAPPDATA%\Ichi\rules.json`;
  - display selectors portrait, primary, laptop, left and right;
  - checks again at 0.4, 1.2 and 3 s.
- **Kumo, formerly Klaus (panel):**
  - Ctrl+Alt+K shows or hides a frameless panel at the top of the monitor under the mouse, at 55 % of its height.
  - The panel runs `~/.claude/launchers/claude-home.cmd` in a pty with `CLAUDE_PANEL=1`. Enter after an exit restarts it.
  - Font: JetBrainsMono NFM 13, xterm with the DOM renderer.
  - Closing the panel only hides it.
  - Reuses Sumi's pty and xterm code (`claude.rs`, `claude.js`).

## Cutover (needs Martin)

1. Install Tomo. While it is in test mode, Shizuka, Kanade, Ichi and Klaus keep running. In test mode, Tomo's sections are off until switched on, and its hotkeys are different (or off), so the two sets don't fight.
2. Switch on one section at a time and stop the matching old tool: Ichi, then Kanade, then Shizuka. Martin checks each one.
3. Klaus last, done by Martin outside a Claude session running in Klaus. Then remove the old autostart entries, the scheduled task "Shizuka" (not the bridge) and the Klaus install.

## Open items

- [ ] Toki: things only checked by Gherkin so far, not by hand in the app:
  - the native dialogs: image and folder pickers, *Move data to…*, *Open another data file…*;
  - editing week cells by hand;
  - falling back to Documents when a customer has no report folder.

  Martin's first real report is the check.
- [ ] Tomo: the switching paths are only verified in test mode. Next action: the cutover with Martin (below):
  - fan and power changes, output switching, mic keeping and mute;
  - window placement, hotkeys, the status API, the question window, notifications, GPU preferences, the disk alarm;
  - the real `claude-home.cmd` panel.
- [ ] Tomo: the pop-up re-renders about every 3 s while the bridge runs, so a click can be lost during a re-render. Next action: only patch the values that changed.
- [ ] Updater: its scenarios were checked by hand against a local server on 2026-12-21 (all four passed). No automated runner yet.
- [ ] Cutover and removal of the old tools (above).
