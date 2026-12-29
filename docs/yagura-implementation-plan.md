# Yagura, the security overview: implementation plan

Martin (28 Dec 2026): "In fact remove the whole security portal online. Make a local tauri app instead that reads
everything from dropbox. Give the new app a japanese name too." and "Use kanso for the new app too."

**Yagura** (櫓, watchtower) is the suite's fifth app: a tray app with one window that shows the security evidence of
a small company from JSON files in a synced folder.

## Decisions

| Topic | Decision |
| --- | --- |
| Source | One folder, chosen in the settings (Martin's: the app folder of a Dropbox app). Collectors on the servers write it, Dropbox syncs it, Yagura only reads it. |
| Network and secrets | Yagura opens two connections: the suite's updater, and Claude Haiku for German texts (next row). It stores no credential; the API key is the one Tomo's Saga keeps in the Windows Credential Manager. What needs the network (certificates, tool checks, advisories, agents) is collected on the servers. |
| German texts | On a German Windows, public advisories (title and a short summary) and the names of alert rules are translated once by Claude Haiku and kept in `german.json` in the config folder. No host, address or log line is sent. A translation with a number the source lacks is dropped; without a key or offline the text stays English. |
| Only the company | A local list of names (hosts, domains, `*.domain`, images, backups; `address=name` names an address). Every screen, count and warning covers only these; an empty list shows everything. Wazuh alerts count from level 10. |
| Links to evidence | A deadline or statement opens the folder or https address the settings name for it, else shows its evidence file in Explorer. Yagura opens only folders, never a file: that could start a program. |
| Availability | One line per address, with and without `www.` together, with its worst state and figures. Monitors without an address (backups, disks) are listed apart, without percentages. |
| ISO statements | Written by fixed rules in `core/src/iso.rs`, never by AI. Missing or old evidence is "not proven", never "in order". A finding without a fix is no action. |
| Private data | This repository is public: no host names, addresses, domains, client names or real evidence in code, tests, docs or screenshots. Tests use synthetic files. The in-scope list is a local setting. |
| Untrusted input | A file is data: size limit, strict types, text rendered as text (never as HTML), links opened only when https. A broken or half-synced file shows as unreadable and never hides the others. |
| Age | Every figure shows when it was collected. Missing, late or unreadable evidence is a warning, never "all fine". |
| Late or old | A status is late after twice its interval since `received_at` (statuses are rewritten at every run, so that proves the collector is alive). Evidence is written only when there is something new, so it is judged by its date and called old, not late. Intervals are a local setting in whole hours; 0 means not expected. |
| Evidence nobody writes any more | `scope`, `mamori-status-<host>` and `updates-<host>` evidence is exported history: shown, never expected. Other unknown evidence categories are shown and expected every 7 days (`backup*` and `scope-*` every day) from the first time they are seen, so one that disappears is missed. |
| Attention | A dot on the tray icon and a list "Needs attention" at the top. No Windows notifications (Martin switched them off). |
| ISMS register | In the ISMS handbook (28 Dec 2026: CISO Assistant is switched off). A `status/ciso.json` left in the folder, or its interval left in the settings, is ignored. |
| Reports | The monthly and quarterly ISMS reports stay with the existing PC job, which reads the same folder. Not in Yagura. |

## The folder (contract between collectors and Yagura, version 1)

- `evidence/<category>/<YYYY-MM-DD>.json`: dated evidence, kept as history (one file per category and day; a second
  run that day replaces it). Fields: `v` (1), `category`, `date`, `received_at` (UTC, ISO 8601), `counts`
  (name to whole number; `<severity>_fixable` counts the findings with a fix, 0 means none has one, a missing key means
  unknown), `summary` (Markdown, may be empty), `targets` (list of `name` and `counts`).
- `status/<category>.json`, or `status/<category>/<host>.json` for one file per host: the latest state, replaced at
  every run. Fields: `v`, `category`, `host` (or empty), `received_at`, `facts` (below).
- Names match `[a-z][a-z0-9_-]{0,31}`. Files are written complete (upload, then rename or an atomic upload).
- Readers ignore unknown fields, categories and files, and refuse another `v` with a message.

| Status category | `facts` |
| --- | --- |
| `hosts` | `systems`: `name`, `status`, `cpu`, `memory`, `disk` (percent or null), `uptime_seconds`, `last_seen`, `agent_version`, `cores` |
| `wireguard` | `peers`: `name`, `endpoint`, `allowed_ips`, `latest_handshake`, `received_bytes`, `sent_bytes` |
| `mamori-status` (per host) | `pending_updates`, `security_updates`, `reboot_required`, `last_boot`, `ufw`, `fail2ban`, `crowdsec`, `mamori_version` |
| `wazuh-alerts` | `since`, `total`, `events`, `by_level`, `by_agent`, `rules`, `per_agent` as before; new `alerts`: the newest 100 at level 10 and above from the last 7 days, each `at`, `level`, `rule`, `description`, `agent`, `location`, `text` (at most 500 characters) |
| `wazuh-agents` | `agents`: `name`, `status`, `last_seen` |
| `uptime-monitors` | `monitors`: `name`, `domain`, `status`, `day_percent`, `month_percent` |
| `dns` | `queries`, `blocked`, `percent` |
| `tools` | `tools`: `name`, `url`, `up` |
| `calendar` | `deadlines`: `name`, `kind` (`isms` for the ISMS's own, always in scope), `date` (or null), `error` (or null); both null: no expiry is published |
| `advisories` | `advisories`: `title`, `url`, `published`, `summary`, newest first, at most 20 |

## Views

1. **Overview**: needs attention (late or missing evidence, level 10+ alerts not yet marked seen, critical findings,
   deadlines within 30 days, monitors or tools down, pending security updates or reboots, new advisories).
2. **Alerts**: level 10 and above, grouped by rule and agent with a count and the times, so 20 equal alerts are one line; "Seen" hides a
   group until a newer alert arrives, "All seen" does so for every new group on screen. Seen groups are folded away.
3. **Servers**: one sentence each on hosts, protection, availability, services, devices and VPN; the figures on request.
4. **Findings**: one sentence per scan of the company's targets; systems and history on request.
5. **ISO**: a short statement per topic with its clause or control, for the certification scope (local setting).
6. **Advisories**.
7. **ISMS handbook**: one PDF of all ISMS documents, built on the PC with the Sumi project's house style and shown in
   the window. Its path is a local setting. Yagura shows when it was built and reloads it when the file changes. If a
   source document (a Markdown file below the PDF's configured source folder) is newer, it says so; `_build` folders and
   the source folder's subfolder that holds the PDF don't count. It also shows the note a failed build leaves (path in
   the settings). WebView2's own viewer shows the PDF through `http://handbook.localhost/`, which serves only that file; a
   new build starts at page 1, because the viewer doesn't tell its page.

## Engagement tests

| Step users see | Experiment |
| --- | --- |
| Needs attention list | Experiment: yagura-attention, metric hours from a level 10+ alert to "Seen" (local file only) |
| Other views | None: internal tool with one user |

## Order

1. Yagura and the collectors, each tested against this contract.
2. The Dropbox app folder (Martin signs in and approves), collectors installed on the servers, old upload kept running.
3. The history of the online portal exported into `evidence/`, counts compared.
4. Martin confirms; then the online portal, its admin pages, its tokens and the Discord alerts with their channel go.

## Open items

- Yagura is built and tested against synthetic files and against the files the collectors' own tests produce. Next:
  steps 2 to 4 above, then check the overview against the portal's on the same day.
- Look at the tray dot and the window on a real screen: `make yagura-sample`, then the first installed release
  (autostart, pinning next to the clock and updates can't run from source).
- The interval of a status is at least 1 hour, so a 15-minute status is late after 2 hours. Next: minutes, if that is
  too slow in practice.
