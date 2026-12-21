# Datenwissenschaften Suite

Two quiet Windows apps that share one repository, one version and one release:

| App | What it does | Opens |
| --- | --- | --- |
| [**Kami**](apps/kami/README.md) (紙, paper) | PDF and image reader that fills forms, built on pdf.js | `.pdf`, PNG, JPEG, GIF, WebP, AVIF, BMP, ICO, SVG, TIFF |
| [**Sumi**](apps/sumi/README.md) (墨, ink) | Markdown editor for pandoc projects, with live preview and builds | `.dwriter` projects, `.md`, `.markdown`, folders |

Both are [Tauri 2](https://tauri.app) apps: Rust for the window and files, the UI in the system's WebView2.
They install per user (no admin rights) and update themselves.

## Install

Download `Kami_<version>_x64-setup.exe` and `Sumi_<version>_x64-setup.exe` from the
[latest release](https://github.com/datenwissenschaften/datenwissenschaften-suite/releases/latest) and run them.
To make them the default apps, pick them once in Settings → Apps → Default apps (Windows only lets you do that
yourself).

## Updates

At start, each app checks the latest release in the background and downloads a newer version. The installer
runs quietly when you close the app's last window, so an update never interrupts work or drops unsaved changes.
Updates are signed: the apps carry the public key and refuse an installer whose signature doesn't match.
Prereleases (`vX.Y.Z-dev.N`) are never offered. The behaviour is specified in
[`crates/updater/features/update.feature`](crates/updater/features/update.feature).

## Develop

Needs Node 22, Rust (`winget install Rustlang.Rustup`), the MSVC build tools and `make`
(`winget install ezwinports.make`).

```powershell
make install-deps   # locked npm install for both apps
make kami           # run Kami from source (debug builds never self-update)
make sumi           # run Sumi from source
make check          # rustfmt, Clippy, the Gherkin acceptance suite and unit tests
make dist           # both installers in target\release\bundle\nsis (needs the signing key, below)
make install        # build and install both for the current user, silently
```

Layout: `apps/kami` and `apps/sumi` are the apps (each has `src/` for the page and `src-tauri/` for Rust),
`crates/updater` is the self-update both share, and the root `Cargo.toml` is one Cargo workspace with the
suite's version.

## Release

CI (`.github/workflows/ci.yml`) runs gitleaks over the whole history and `make check` on every push and pull
request.

- Every push to `main` publishes a signed prerelease, `vX.Y.Z-dev.<run>`, with the next version derived from
  the commits since the last stable tag (`feat` → minor, `!` or `BREAKING CHANGE` → major, else patch).
- Pushing a tag `vX.Y.Z` publishes the stable release that installed apps update to: both installers, their
  `.sig` files and the update manifests `kami.json` and `sumi.json`.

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
- **One version** for both apps, set in the root `Cargo.toml`: one tag releases both, and the update manifests
  sit side by side in one release.

## License

MIT, see [LICENSE](LICENSE). pdf.js and the other bundled libraries keep their own licenses.
