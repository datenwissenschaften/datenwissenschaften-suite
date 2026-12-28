# Install for all users, update without the admin password: implementation plan

Martin moves to a standard user account (no admin rights). He asked to "install as much as possible system
wide". Today every app installs per user (`installMode: currentUser`) and updates itself by running the new
installer when it exits. Goal: the apps install per machine (Program Files, all users) and updates still arrive
silently, without anybody typing the admin password. Items are removed once verified; when none remain this file
is deleted and its lasting decisions stay in the README (sections "Install" and "Updates").

## Decisions

| Topic | Decision |
| --- | --- |
| Installers | `installMode: "both"` for all four apps (Tauri's NSIS MultiUser mode). An admin, or `/AllUsers`, installs to `C:\Program Files\<App>` with HKLM registration; a standard user, or `/CurrentUser`, gets the per-user install as today. Why not `perMachine`: the per-user 3.6.0 copies installed tonight update themselves by running the next release's installer; a `perMachine` one would ask the standard user for the admin password. With `both` they keep updating per user, silently, until they migrate (below). |
| Elevated side | **One SYSTEM scheduled task**, `\Datenwissenschaften\Suite Update`, running `suite-update.exe` (new crate `crates/machine-update`, no Tauri). Tomo's installer puts it next to Tomo (`C:\Program Files\Tomo\suite-update.exe`) and registers the task only in all-users mode; Tomo's uninstaller removes both. Not a service: a task that exits after a run costs nothing between runs and needs no service code. |
| When it runs | At boot (before anybody logs on, so even Tomo is free), every 4 hours, and when a machine-wide app exits (the app runs `schtasks /Run`; the task's security descriptor `D:(A;;FA;;;SY)(A;;FA;;;BA)(A;;GRGX;;;AU)` lets signed-in users *start* it, nothing else). A failed signal changes nothing: the next boot or 4-hour run installs. |
| What it does | For each app with an HKLM uninstall entry (Kami, Sumi, Toki, Yagura, Tomo last): fetch `releases/latest/download/<app>.json` (URL built into the binary), skip unless strictly newer than the installed `DisplayVersion` and not a prerelease, wait up to 30 s for the app to exit, download the installer **into memory**, verify it, write exactly those bytes to `C:\Program Files\Tomo\updates\`, run it `/S /UPDATE /AllUsers` with `TEMP`/`TMP` pointed at that folder, delete it. Log: `C:\Program Files\Tomo\suite-update.log`. |
| Verification | The minisign check the Tauri updater does (same public key, a test asserts it equals every app's `tauri.conf.json`), plus the signature's trusted comment must name **this app's file** (`Kami_<v>_x64-setup.exe`, so another app's signed installer can't be served as Kami's) and **the announced version** (so an old signed installer can't be replayed as new). The URL must start with the suite's release download URL. |
| Trust boundary | A standard user can only start the task. It takes no arguments, reads nothing user-writable: the release URL and key are compiled in, the installed versions come from HKLM, downloads go to a Program Files folder (admins only), the installer's own temp folder is moved there too (NSIS unpacks plugins to `%TEMP%`, by default `C:\Windows\Temp`, where users can create files). |
| Never interrupt | An app is never installed while its exe is in use (opening the exe for writing fails with a sharing violation while any process, any user, runs it). Tauri's silent installer would otherwise close it by force. Known limit: an app started in the second between that check and the installer's own check is closed by the installer. |
| Updating itself | Tomo's installer replaces `suite-update.exe` while it runs, so before installing Tomo it renames itself to `suite-update.exe.old` (allowed for a running exe), and renames back if the installer failed. The next run deletes the `.old`. |
| Apps | `suite-updater` picks one of three paths: **machine copy** (runs from `%ProgramFiles%`): never installs anything itself, signals the task on exit, and at start removes a per-user copy of itself that isn't running. **Per-user copy with a machine copy present**: no update check, runs its own uninstaller silently on exit. **Per-user copy alone**: as today, plus `/CurrentUser`. |
| Migration | The uninstaller keeps settings (`%APPDATA%\<identifier>`, removed only with `/DELETEAPPDATA`), so a migrated app opens with the same settings. Shortcuts, file types and Tomo's Run entry move from HKCU to HKLM (the installer hooks now write `SHCTX`, which is HKLM in all-users mode). Default apps survive: Windows' user choice names the ProgID (`PDF Document`, `Reader.Image`), which the machine install registers too. |
| First install | Once, as admin: run each `<App>_<version>_x64-setup.exe` from the release (it defaults to "Anyone who uses this computer" for an admin), or silently `… /S /AllUsers`. Tomo first, then the rest. |
| Tonight | `C:\Tonight\2-first-logon.ps1` (not ours) installs 3.6.0 per user for `martin`. Those copies update per user to the next release (no prompt, `both` installer, standard user) and migrate after the admin's first all-users install. |

### Kanso conflicts (recorded)

- Kanso: "never develop CLI scripts" and "microservices with a Dockerfile". The SYSTEM side is a background
  binary run by Task Scheduler with no arguments (`--register`/`--unregister` are for the installer only); a
  Windows desktop update can't run in a container.
- Kanso: reuse a mature tool. Considered: the Tauri updater plugin (runs inside the app as the user, can't
  elevate), winget (no source for these apps, would need a manifest repo and still elevation), an MSI with a
  per-machine service (more code). The task reuses the plugin's verification library (`minisign-verify`).

## Engagement tests

| Step users see | Experiment |
| --- | --- |
| Apps update without a password prompt | Experiment: machine-update-lag, metric hours from a stable release to all four apps on it (from `suite-update.log`) |
| Per-user copies disappear | No experiment: one-off migration, checked by hand (below) |

## Verified (2026-12-27)

- Gherkin `crates/machine-update/features/machine_update.feature`, 12 scenarios, with installers signed by a
  throwaway test key (`tauri signer sign --app-version`). RED: six deliberate breaks (no file binding, no version
  binding, prereleases allowed, any download URL, `in_use` never true, the same version reinstalled) each turned
  one scenario red. GREEN: all; a unit test checks the built-in key against all four `tauri.conf.json`.
- `make check` green (rustfmt, Clippy, every suite).
- `make dist`'s Tomo step builds: makensis takes the `both` mode and Tomo's hook with `suite-update.exe`.
- The task XML registers with `schtasks /Create /XML` (checked without the boot trigger and the security
  descriptor, which need an admin; a standard user gets "Access is denied" for both, as expected).
- Not run on this PC: an installer (it would replace Martin's running per-user Tomo).

## Open items (need an admin, after the release)

- Register the task for real (`schtasks /Query /TN "\Datenwissenschaften\Suite Update" /XML` shows the
  descriptor) and run `schtasks /Run` from `martin`: Task Scheduler's handling of the descriptor is checked
  only as XML here, not with a SYSTEM task.
- First all-users install, then check on `martin`: per-user copies gone from `%LOCALAPPDATA%`, settings kept,
  one Tomo at logon, PDFs still open in Kami.
