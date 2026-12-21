# Toki

**DatenwissenschaftenToki** (時, time): time tracking for client work, with performance reports as PDF.
A Tauri 2 app. The rules and the data file are Rust (`src-tauri/core`), the window and the PDF are
Rust too (`src-tauri/src`), and the screens are plain JavaScript in WebView2 (`src/`).

- **Day**: pick a date, type project, task and hours. Tasks autocomplete from the project's earlier
  tasks, most recently used first. Hours are quarter hours: `1:30`, `1.5`, `1,5`, `90m` or `2`.
  A day holds at most 24 h. Clearing the hours removes an entry.
- **Week**: one ISO week as a grid, a row per project and task, a cell per day. Typing into a cell
  sets that day's hours, and new rows can be added.
- **Dashboard**: one month per customer and project, with hours, amount, budget bars (warning from
  80 %, over from 100 %) and unbilled hours (hours without a rate on their date).
- **Reports**: choose a project and a month, then *Generate PDF*. The report goes into the
  customer's report folder (Documents when none is set) and opens.
- **Settings**: the data file, your company (name, address, logo, signature, "Submitted by" text),
  customers with their rate history and report folder, and projects with purchase order, hour
  budget, rate overrides and an archived flag.

No timer, no server, no accounts: everything stays in one local file.

## Data

- One SQLite file, by default `%APPDATA%\com.datenwissenschaften.toki\toki.sqlite`.
  *Settings → Move data to…* copies it somewhere else (for example a Dropbox folder) and uses it from
  then on. *Open another data file…* switches to an existing one.
- The location and the theme are the only things kept outside it, in `settings.json` next to the
  default data file.
- The file uses SQLite's plain rollback journal (`journal_mode=DELETE`, not WAL), so a sync folder
  only ever sees one file.
- Its format version is `PRAGMA user_version` (now 1). A file from a newer Toki is refused instead
  of guessed at, and so is any SQLite file that isn't Toki's.
- Units: hours are integer quarter hours, money is integer euro cents. A rate is valid from a date,
  so old hours keep their old rate. A project's own rate wins over its customer's.
- Your company, address, logo and signature are only ever in the data file and the image files you
  choose, never in this public repository.

## The report

The content and layout are those of the old Timesheets tool (fpdf), always in English:

- A4 portrait. Top right: the company name in bold, its address in italics, `Date: YYYY-MM-DD`.
- Left: the bold title `Performance Report <Month YYYY>`, then `Purchase Order …` in italics when
  the project has one, then "Bill To:" with the customer's name and address in bold.
- A bordered table with the columns Task and Hours (centred): hours per task for the month, sorted
  by task, two decimals, and a bold Total row.
- Two signature lines: the signature image above the left one with "Submitted by …", and
  "Approved by <customer short name>" on the right.
- Footer: the logo centred, `Page n/N` on the right.
- File name: `Performance_Report_<project>_<Month>_<YYYY>.pdf`, with anything in the project name
  that isn't an ASCII letter or digit replaced by `-`.

Toki lays the report out as HTML (`src-tauri/src/layout.rs`, `report.css`), loads it into a hidden
WebView2 window and saves it with WebView2's own `ICoreWebView2_7::PrintToPdf`
(`src-tauri/src/pdf.rs`). The page number and the logo sit in CSS `@page` margin boxes, so they repeat
on every page.

## Shortcuts

| Keys | Action |
| --- | --- |
| Ctrl+1 … Ctrl+5 | Day, Week, Dashboard, Reports, Settings |
| Enter | Save the row or cell; in the add row, add the entry |

## Develop

See the [suite README](../../README.md#develop). `npm run start` in this folder runs Toki from
source. `cargo test -p toki-core` runs its Gherkin acceptance suite.

## Layout

- `src-tauri/core/` (`toki-core`): the rules without a window. Covers duration parsing, entries and
  the day limit, task autocomplete, rates, budgets, the week grid, the month dashboard, the report
  model and the data file. Its behaviour is specified in `tests/features/*.feature` (cucumber-rs),
  with one step module per feature in `tests/steps/`.
- `src-tauri/src/commands.rs`: the commands behind the screens, which are Toki's API boundary.
- `src-tauri/src/files.rs`: native pickers and choosing the data file.
- `src-tauri/src/report.rs`, `layout.rs`, `report.css`, `pdf.rs`: making the PDF.
- `src-tauri/src/state.rs`, `settings.rs`: the open data file and `settings.json`.
- `src/bridge.js`: the renderer's only calls into Rust. `src/views/`: one module per screen.
  `src/app.js`, `src/styles.css`: the shell and theme (light and dark).
- `build/icon-source/`: the app icon (1024 px PNG, drawn by Codex from `codex-prompt.md`).
  `npx tauri icon build/icon-source/toki.png -o src-tauri/icons` regenerates the icon set.

## Design notes

- **Two crates**: `toki-core` has no Tauri dependency, so its acceptance suite builds and runs in
  seconds. The app crate only wires those rules to commands, dialogs and the PDF.
- **Kanso conflicts**: Kanso asks for an API and microservices behind every feature. Toki is a local
  desktop app, so its Tauri commands are the API boundary.
- **Only unused items can be deleted**: a project with booked hours, or a customer with projects,
  is refused. A finished project is archived instead, so old hours and reports keep their customer
  and project.
- **Not covered by automated tests**: the screens, the native pickers and the PDF layout. They were
  checked by hand against the old report.
