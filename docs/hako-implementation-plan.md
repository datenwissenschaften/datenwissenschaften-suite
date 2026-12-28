# Hako (clipboard history in Tomo): implementation plan

Hako (箱, box) is the Tomo section that replaces PasteBar (uninstalled 2026-12-27). Martin: "Build our own
clipboard history ... as pretty as the one from macOS Paste". A hotkey opens a strip of recent clips along the
bottom of the screen; type to search, Enter pastes into the app that was in front. Items are removed once verified;
when none remain this file is deleted and its lasting decisions stay in the Tomo README (section "Hako").

## Decisions

| Topic | Decision |
| --- | --- |
| Where | A Tomo section, **Hako**, tab *Clips*. Off until switched on (it reads everything copied, so it asks first). The history rules in `tomo-core` (`hako`), the clipboard, encryption, window and paste in `tomo` (`hako`). |
| Hotkey | **Ctrl+Alt+V**, registered only while the section is on (like every Tomo hotkey). Win+V stays Windows' own. Note: Office uses Ctrl+Alt+V for Paste Special; Tomo takes it while Hako is on. |
| Strip | One frameless window along the bottom of the monitor under the mouse, full width, 300 px (logical) high, always on top, hidden when it loses focus. Cards in a row, newest left: a type badge (Text, Link, Image, Files), the source app, the time ("2 min", "Yesterday 14:05"), a preview (text, link host, image thumbnail, file names). Pinned cards first. Suite dark look (Kumo's surface, the red accent), light variant following Windows like Saga. |
| Keys | Typing filters (text, link, file names, source app; case-insensitive, every word must match). ← → (and Tab) move, Enter pastes, Ctrl+P pins or unpins, Delete deletes, Esc clears the search or hides. Double click pastes. |
| Paste | Tomo remembers the window in front when the hotkey is pressed. Enter puts the clip on the clipboard, hides the strip, brings that window back and sends Ctrl+V. Hako does not record its own write as new; the pasted clip moves to the front. |
| What is kept | Unicode text (a single http(s) URL counts as a link), images (the `PNG` format if offered, else the bitmap, re-encoded as PNG, at most 20 MB) and file lists (paths only, not the files). Other formats are ignored. The same content again moves the old card to the front. |
| Never kept | Clips Windows marks as private: `ExcludeClipboardContentFromMonitorProcessing` present, `CanIncludeInClipboardHistory` = 0 (Bitwarden, 1Password and the Windows password fields set them) or `Clipboard Viewer Ignore` (KeePass). Clips copied by an app in `hako.excludeApps` (exe names, case-insensitive; default `bitwarden.exe`, `1password.exe`, `keepass.exe`, `keepassxc.exe`). Empty or whitespace-only text. |
| Caps | `hako.maxItems` (default 200) and `hako.maxDays` (default 30): older or surplus unpinned clips are dropped. Pinned clips stay until unpinned or deleted. |
| Clear | *Clear history* in the tab deletes every unpinned clip; *also pinned* is a second button. |
| At rest | `%LOCALAPPDATA%\Tomo\hako\`: `history.dat` (the list, JSON) and one `<id>.dat` per image, each sealed with DPAPI (`CryptProtectData`, current user, the protection Credential Manager gives Tomo's other secrets). A file that doesn't unseal (another user, a copied disk) is set aside as `history.dat.bad` and Hako starts empty. Written atomically (temp file, rename). |
| Network | None. Hako has no HTTP client, sends nothing to Claude and syncs nothing. |

### Kanso conflicts (Martin's choices win)

- Kanso asks for an API in a small microservice. Hako is a Tomo section; its Tauri commands are the API (as Saga
  and Fumi). A service would put the clipboard history behind a port.
- Kanso: one open-source tool per responsibility. Considered: PasteBar (just uninstalled), Ditto, CopyQ (all
  separate apps with their own look and sync options). Martin asked for our own, inside Tomo.

## Engagement tests

| Step users see | Experiment |
| --- | --- |
| Ctrl+Alt+V, pick, paste | Experiment: hako-pastes, metric pastes from Hako per day (Tomo log) |
| Search | Experiment: hako-search, metric share of pastes made after typing a search |
| Pin | No experiment: a few pinned snippets are the expected use |

## Verified (2026-12-27)

- Gherkin `hako.feature` (16 scenarios) and two Hako scenarios in `settings.feature`. RED: six deliberate breaks
  (private marks ignored, case-sensitive app exclusion, pinned clips dropped by the caps, the history saved
  unsealed, an unreadable history not set aside, no de-duplication) each turned scenarios red. GREEN: all.
- Unit tests: PNG and DIB round trips, a bitmap without alpha read as opaque, a truncated bitmap refused,
  thumbnails within 360 × 240, DPAPI sealing and opening for this account (and refusing a tampered blob).
- `make check` green (rustfmt, Clippy, every suite).

## Open items

- **Not run live:** a second Tomo can't start beside the running one (single instance), and the running one
  hosts Martin's Claude session. After the release, check by hand: copy text, a link, a screenshot
  (Win+Shift+S) and files in Explorer, press Ctrl+Alt+V, search, Enter pastes into the app that was in front, pin,
  delete, *Clear history*; copy a password from the Bitwarden desktop app and check it is not there.
- **Martin:** switch Hako on in Tomo → Clips (off by default, it reads everything copied).
- **Martin:** the Bitwarden *browser extension* copies through Chrome, which can't mark the clip as private, so
  Hako keeps it (PasteBar did too). Options: copy from the desktop app, rely on Bitwarden's "clear clipboard"
  (it clears the clipboard, not Hako), or decide on a rule (e.g. never keep clips that look like passwords).
- **Martin:** Ctrl+Alt+V is Office's Paste Special; pick another hotkey if that matters.
