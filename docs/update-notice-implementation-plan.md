# Tomo says when to restart for a new version: implementation plan

Martin (27 Dec 2026): "In tomo it should tell me when to restart it after a new version is available". Tomo runs
for days, but looks for a release only at start and installs it only on exit, so an update stays unseen.

## Decisions

| Topic | Decision |
| --- | --- |
| Where it shows | In Tomo itself: a white dot on the tray icon, a line in its tooltip, an entry in its menu and a bar at the top of the pop-up. No Windows notification: Martin switched those off on 28 Dec 2026. |
| When | `suite-updater` checks at start and every 4 hours (as the SYSTEM task does). Per user, the notice appears once the installer is downloaded and its signature is checked, so a restart never waits for a download. |
| Restart | Per user: "Restart to update" quits Tomo, installs and starts it again. Nothing restarts by itself. |
| Installed for all users | Only the SYSTEM task may install, and it can't start Tomo in the user's session. The notice says to quit Tomo and open it again after a minute; there is no button. |
| Base | Branch on top of PR #6 (`feat/machine-install`), which rewrites the updater. Merge #6 first. |

## Engagement tests

| Step users see | Experiment |
| --- | --- |
| Update notice | Experiment: update-notice, metric hours from a stable release to Tomo running it (from `tomo.log`) |

## Open items

- After the next stable release: check on an installed per-user Tomo that the notice appears and "Restart to
  update" comes back on the new version (debug builds never update, so this can't run from source).
