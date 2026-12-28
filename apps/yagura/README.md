# Yagura (DatenwissenschaftenYagura)

**Yagura** (櫓, "watchtower") shows the security evidence of a small company: one tray icon with a red dot while
something needs attention, and one window. Collectors on the servers write JSON files, a sync client (Dropbox) brings
them to the PC, and Yagura reads that folder. A Tauri 2 app: the decisions are Rust (`src-tauri/core`), the window is
plain JavaScript in WebView2 (`src/`).

| Screen | Shows |
| --- | --- |
| Overview | What needs attention, the age of every category of evidence, all deadlines |
| Alerts | Wazuh alerts from level 10, one line per rule and agent; *Seen* hides a line until a newer alert arrives |
| Servers | Hosts, Mamori, uptime, tools, WireGuard, DNS, Wazuh agents |
| Findings | The latest scans by severity (and how many have a fix), the most affected targets, each category's history |
| ISO | Only the names in the certification scope, with their deadlines, and the names no evidence mentions |
| Register | The ISMS register from CISO Assistant: open requirements, risks, overdue controls first |
| ISMS handbook | One PDF, when it was built, and whether a source file is newer or the last build failed |
| Advisories | New until marked seen |

- **Read only:** Yagura never writes to the evidence folder and holds no credential. It opens no connection; only the
  suite's updater does. The folder's contract is in
  [docs/yagura-implementation-plan.md](../../docs/yagura-implementation-plan.md).
- **Untrusted files:** at most 2 MB each, strict types, text shown as text, and only https links open (in the
  browser). A broken or half-synced file shows as unreadable and never hides the others.
- **Never "all fine" by accident:** missing, late, unreadable or misdated evidence needs attention too. A status is
  late after twice its interval, evidence is old when its date is.
- **Refresh:** every minute; only files that changed are opened.
- **Tray:** left click opens the window, right click has *Quit*. Closing the window hides it. The installer adds a Run
  entry (`--hidden`), the uninstaller removes it. Updates work as Tomo's: a waiting version shows in the tray menu, the
  tooltip and the title bar.
- **Own files:** `%APPDATA%\com.datenwissenschaften.yagura\`: `settings.json` (folders, scope, intervals), `seen.json`, and
  `attention.jsonl` (how long each alert waited for *Seen*; it never leaves the PC). A broken file is set aside as
  `.broken` and reported.

Shortcuts: Ctrl+1 to Ctrl+9 for the screens.

## Develop

See the [suite README](../../README.md#develop). `make yagura-sample` writes a synthetic folder to `apps/yagura/sample`
(ignored by git) and starts Yagura on it with settings of its own (`YAGURA_CONFIG`, debug builds only).
`cargo test -p yagura-core` runs the Gherkin acceptance suite.

- `src-tauri/core/` (`yagura-core`): `contract` (the files), `folder` (reading), `view` (age, attention, scope),
  `alerts` (groups, seen), `handbook`, `settings`. Specified in `tests/features/*.feature`;
  `examples/sample.rs` makes the synthetic data for the suite and the sample.
- `src-tauri/src/`: the reading thread and own files (`state`), the tray, the window, the commands, and the PDF's
  address (`handbook`).
- `build/icon-source/`: `npx tauri icon build/icon-source/yagura.svg -o src-tauri/icons` makes the icons (keep the six
  files that are there); `attention.svg` with `-p 32` makes `icons/attention.png`.
