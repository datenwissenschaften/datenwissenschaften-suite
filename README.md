# Datenwissenschaften Suite

Quiet Windows apps that share one repository, one version and one release:

| App | What it does | Opens |
| --- | --- | --- |
| [**Kami**](apps/kami/README.md) (紙, paper) | PDF and image reader that fills forms, built on pdf.js | `.pdf`, PNG, JPEG, GIF, WebP, AVIF, BMP, ICO, SVG, TIFF |
| [**Sumi**](apps/sumi/README.md) (墨, ink) | Markdown editor for pandoc projects, with live preview and builds | `.dwriter` projects, `.md`, `.markdown`, folders |
| [**Toki**](apps/toki/README.md) (時, time) | Time tracking for client work: day and week entry, a month dashboard with budgets and unbilled hours, performance reports as PDF | its own data file (SQLite) |
| [**Yagura**](apps/yagura/README.md) (櫓, watchtower) | Security overview in the tray: what needs attention, alerts, servers, findings, the ISO scope, advisories and the ISMS handbook, read from a folder of evidence files | a synced folder (JSON, read only) and one PDF |
| [**Tsugi**](apps/tsugi/README.md) (次, next) | Todo board kept together with Claude: five columns, at most three todos for today, one Markdown file per todo | a synced folder of `.md` files |
| [**Tomo**](apps/tomo/README.md) (友, companion) | Tray companion: Shizuka (fan and power), Kanade (audio output and microphone), Ichi (window placement), Saga (探, PDF search with Claude, Ctrl+Alt+F, with optional local-only folders Claude never sees) Fumi (文, sorts the Fastmail and iCloud inboxes and forwards new company invoices to the accountant) and Hako (箱, a private clipboard history on Ctrl+Alt+V, sealed on this PC). Starts in test mode with every section but Saga off | — |

Both are [Tauri 2](https://tauri.app) apps: Rust for the window and files, the UI in the system's WebView2.
They install for all users (or per user without admin rights) and update themselves.

## Install

Download the `<App>_<version>_x64-setup.exe` installers you want from the
[latest release](https://github.com/datenwissenschaften/datenwissenschaften-suite/releases/latest) and run them
once **as an administrator**, Tomo first: they install to `C:\Program Files\<App>` for everyone (silently:
`<App>_<version>_x64-setup.exe /S /AllUsers`), and Tomo's installer sets up the updater below. Run by a standard
user, the same installers install just for that user, in `%LOCALAPPDATA%\<App>`. A per-user copy removes itself
once the same app is installed for all users; its settings (`%APPDATA%\<identifier>`) stay.
To make them the default apps, pick them once in Settings → Apps → Default apps (Windows only lets you do that
yourself).

## Updates

Nobody types a password for an update, and an update never interrupts work or drops unsaved changes.

- **Installed for all users:** the scheduled task `\Datenwissenschaften\Suite Update` runs
  `C:\Program Files\Tomo\suite-update.exe` ([`crates/machine-update`](crates/machine-update)) as SYSTEM at boot,
  every 4 hours and whenever one of the apps exits (users may start the task, nothing else). For each app installed
  for all users it fetches the latest stable release, downloads a newer installer into its own folder (admins
  only), verifies it and installs it quietly, but only while that app isn't running. An app
  that stays in the tray closes for it by itself when none of its windows is open and nobody has used the computer
  for 10 minutes, and opens again; its button "Restart to update" does the same at once. Log:
  `C:\Program Files\Tomo\suite-update.log`.
- **Installed per user:** at start and every 4 hours the app checks the latest release in the background and
  downloads a newer version; the installer runs quietly when you close the app's last window.

Updates are signed: the public key is built in, and an installer is refused unless its signature matches and names
that app's installer and the announced version. Prereleases (`vX.Y.Z-dev.N`) are never installed. The behaviour is
specified in [`crates/updater/features/update.feature`](crates/updater/features/update.feature) and
[`crates/machine-update/features/machine_update.feature`](crates/machine-update/features/machine_update.feature).

## Develop

Needs Node 22, Rust (`winget install Rustlang.Rustup`), the MSVC build tools and `make`
(`winget install ezwinports.make`).

```powershell
make install-deps   # locked npm install for every app; enables the pre-push secret scan
make kami           # run Kami from source (debug builds never self-update)
make sumi           # run Sumi from source
make toki           # run Toki from source
make tomo           # run Tomo from source (test mode)
make yagura         # run Yagura from source
make yagura-sample  # run Yagura on a synthetic evidence folder, with its own settings
make tsugi          # run Tsugi from source
make tsugi-sample   # run Tsugi with its own setting and folder
make check          # rustfmt, Clippy, the Gherkin acceptance suite and unit tests
make secrets        # gitleaks over the whole history (runs before every push; needs gitleaks 8.30.1)
make dist           # all installers in target\release\bundle\nsis (needs the signing key, below)
make install        # build and install all for all users, silently (admin shell)
```

Layout: `apps/*` are the apps (each has `src/` for the page and `src-tauri/` for Rust),
`crates/updater` is the self-update they all share, `crates/machine-update` the SYSTEM updater, and the root `Cargo.toml` is one Cargo workspace with the
suite's version.

## Release

CI (`.github/workflows/ci.yml`) runs gitleaks over the whole history and `make check` on every push and pull
request.

- Every push to `main` publishes a signed prerelease, `vX.Y.Z-dev.<run>`, with the next version derived from
  the commits since the last stable tag (`feat` → minor, `!` or `BREAKING CHANGE` → major, else patch).
- Pushing a tag `vX.Y.Z` publishes the stable release that installed apps update to: every installer, its
  `.sig` files and one update manifest per app (`kami.json`, `sumi.json`, `toki.json`, `tsugi.json`, `yagura.json`, `tomo.json`).

Signing needs the repository secret `TAURI_SIGNING_PRIVATE_KEY`, the private key made with
`npx tauri signer generate`. Keep a copy outside the repository: if it is lost, installed apps can't verify
new releases and have to be reinstalled by hand. For a local `make dist`, set `TAURI_SIGNING_PRIVATE_KEY` to the
key's path and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` to its password (empty for this key).

## Design notes

- **Names**: the exes are `DatenwissenschaftenKami.exe` and `DatenwissenschaftenSumi.exe`. A short exe name
  once matched a game in Xbox Game Bar and switched Windows into Game Mode.
- **Kept from Reader and Writer** (the apps' earlier names), so settings and default apps survive the rename:
  the app identifiers `com.datenwissenschaften.reader` / `.writer` (they name the settings folders), the file
  type ids (`PDF Document`, `Reader.Image`, `Writer.Project`, `Writer.Markdown`) and the `.dwriter` extension.
- **One version** for all apps, set in the root `Cargo.toml`: one tag releases all of them, and the update manifests
  sit side by side in one release.

## License

MIT, see [LICENSE](LICENSE). pdf.js and the other bundled libraries keep their own licenses.
