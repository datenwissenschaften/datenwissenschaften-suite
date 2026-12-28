# Yagura, the security overview: implementation plan

Martin (28 Dec 2026): "In fact remove the whole security portal online. Make a local tauri app instead that reads
everything from dropbox. Give the new app a japanese name too." and "Use kanso for the new app too."

**Yagura** (櫓, watchtower) is the suite's fifth app: a tray app with one window that shows the security evidence of
a small company from JSON files in a synced folder.

## Decisions

| Topic | Decision |
| --- | --- |
| Source | One folder, chosen in the settings (Martin's: the app folder of a Dropbox app). Collectors on the servers write it, Dropbox syncs it, Yagura only reads it. |
| No network, no secrets | Yagura opens no connection except the suite's updater and holds no credential. What needs the network (certificates, tool checks, advisories, agents) is collected on the servers. |
| Private data | This repository is public: no host names, addresses, domains, client names or real evidence in code, tests, docs or screenshots. Tests use synthetic files. The in-scope list is a local setting. |
| Untrusted input | A file is data: size limit, strict types, text rendered as text (never as HTML), links opened only when https. A broken or half-synced file shows as unreadable and never hides the others. |
| Age | Every figure shows when it was collected. Missing, late or unreadable evidence is a warning, never "all fine". |
| Attention | A dot on the tray icon and a list "Needs attention" at the top. No Windows notifications (Martin switched them off). |
| Reports | The monthly and quarterly ISMS reports stay with the existing PC job, which reads the same folder. Not in Yagura. |

## The folder (contract between collectors and Yagura, version 1)

- `evidence/<category>/<YYYY-MM-DD>.json`: dated evidence, kept as history (one file per category and day; a second
  run that day replaces it). Fields: `v` (1), `category`, `date`, `received_at` (UTC, ISO 8601), `counts`
  (name to whole number), `summary` (Markdown, may be empty), `targets` (list of `name` and `counts`).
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
| `calendar` | `deadlines`: `name`, `kind`, `date` (or null), `error` (or null) |
| `ciso` | the ISMS register, read from CISO Assistant: `url` (https, or empty); `assessments`: `name`, `framework`, `total`, `by_result` (result name to count); `requirements`: `assessment`, `ref`, `name`, `result`, `note` (at most 500 characters), at most 600; `risks`: `name`, `current`, `residual`, `treatment`, at most 200; `controls`: `name`, `status`, `due` (or null), at most 300 |
| `advisories` | `advisories`: `title`, `url`, `published`, `summary`, newest first, at most 20 |

## Views

1. **Overview**: needs attention (late or missing evidence, level 10+ alerts not yet marked seen, critical findings,
   deadlines within 30 days, monitors or tools down, pending security updates or reboots, new advisories).
2. **Alerts**: grouped by rule and agent with a count and the times, so 20 equal alerts are one line; "Seen" hides a
   group until a newer alert arrives.
3. **Servers**: hosts, Mamori, WireGuard, DNS, uptime.
4. **Findings**: counts by severity, the most affected targets, history per category.
5. **ISO**: only what is in the certification scope (local setting), with deadlines.
6. **Advisories**.
7. **Register**: from `ciso`: per assessment the result counts and the open requirements first, the risks with current
   and residual level, the controls with overdue ones first. Read only, with a link to the register.
8. **ISMS handbook**: one PDF of all ISMS documents, built on the PC with the Sumi project's house style and shown in
   the window. Its path is a local setting. Yagura shows when it was built and reloads it when the file changes. If a
   source document (a Markdown file below the PDF's configured source folder) is newer, it says so.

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

- All of the above.
