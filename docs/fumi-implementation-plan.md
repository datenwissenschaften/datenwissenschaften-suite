# Fumi (mail sorting and Xolo forwarding in Tomo): implementation plan

Fumi (文, letter) is the Tomo section that replaces `sort_mail.py` (Martin's private Fastmail sorter). While
Tomo runs it sorts two inboxes, Fastmail (JMAP) and Martin's personal iCloud mailbox (IMAP), into the same
topic folders, and it forwards new company invoices to the accounting service Xolo. Martin chose all of this
on 2026-12-27. Items are removed once they are verified; when none remain, this file is deleted and its
lasting decisions stay in the Tomo README (section "Fumi").

## Decisions

| Topic | Decision |
| --- | --- |
| Where | A Tomo section, **Fumi**, tab *Mail*. Off until switched on, like every section that replaces an old tool. Rules, decisions and both mail protocols in `tomo-core` (`fumi`), the timer, logins and commands in `tomo` (`fumi`). |
| Runs | Every `intervalMinutes` (default 10) while the section is on, plus *Sort now*. One run at a time. The tab shows the last run per mailbox: moved (or would move) per folder, left in the inbox, forwarded (or would forward), errors. |
| Dry run | Two switches in the tab, both **off** by default: *Move mail* and *Forward invoices*. Off means a dry run: Fumi lists what it would move or send and changes nothing (no folders, no flags, no mail). Martin switches *Move mail* on after approving the rules, then *Forward invoices* after a supervised first run. |
| Rules | Local only, never in the public repository: `%APPDATA%\com.datenwissenschaften.tomo\fumi.toml` holds the folder rules, the Xolo vendors, the Xolo address and identity, and the Vaultwarden item names. Re-read at every run. Tests use synthetic rules and `example.com` addresses. |
| Classify | `sort_mail.py`'s order, first match wins: invoice subject (unless `not_invoice`) → Apple relay by name and subject → full sender address (+ name/subject) → sender domain (a pattern starts at a domain-part boundary) → **new:** subject rules, never for replies or forwards (`conversation`). |
| Folders | The same on both mailboxes: Invoices, Work/Clients, Work/Jobs, Business, Finance, Dev Tools, Travel, Shopping, Streaming, Newsletters, Personal, and **new: Notifications** (automated account mail: codes, sign-ins, password resets, e-mail checks, terms updates, from senders without a topic rule). Missing folders are created when *Move mail* is on. Only the inbox is sorted, nothing is deleted, unmatched mail stays. |
| Fastmail | JMAP over HTTPS (`api.fastmail.com`), bearer token. Moves set `mailboxIds` in batches of 200. |
| iCloud | IMAP over TLS (`imap.mail.me.com:993`, rustls with the Windows certificate store), LOGIN with the app-specific password. iCloud advertises no MOVE (checked 2026-12-27), so moves are `UID COPY`, `UID STORE +FLAGS.SILENT (\Deleted)` and `UID EXPUNGE` of just those UIDs (UIDPLUS); `UID MOVE` when MOVE is advertised. Reads with `BODY.PEEK`, so nothing is marked read. Headers are decoded with `mail-parser`. Within one Tomo session Fumi only reads inbox UIDs it has not classified yet (reset when the rules or UIDVALIDITY change), so the 10-minute runs stay small. |
| Xolo | Only mail received on or after `xolo.since` (2026-12-28, UTC), no backfill; from senders on the local vendor list (`xolo.vendors`); invoice subjects only; never from Drafts, Sent, Trash, Junk. A PDF goes as its invoice PDF (only the PDFs named invoice/Rechnung when there are several); vendors whose body is the invoice go as the mail body. Sent from the company identity (`xolo.identity`) via Fastmail JMAP submission, also for iCloud mail (IMAP cannot send): the parts are uploaded to Fastmail first. The candidate query looks back at most 45 days. |
| On hold | A vendor with `hold = "<reason>"` is never forwarded and shows as held (one vendor waits for corrected invoices with the company VAT ID). |
| Idempotent | Send, then write the SHA-256 of each sent part to the sent-log `%LOCALAPPDATA%\Tomo\fumi-sent.tsv` (hash, vendor, date, mailbox), then mark the original (`$xolo` keyword on Fastmail, `$xolo` IMAP flag on iCloud). Content already in the sent-log is not sent again (a resent receipt, the same invoice in both mailboxes) and its mail is marked. A failed submission marks nothing (tried again next run). A failed mark after a send stops the run and names the mail; the sent-log still prevents a second send. |
| Logins | **Vaultwarden is the source of truth**: items "Fumi – Fastmail API token" (user = the Fastmail account, password = token) and "Fumi – iCloud app password" (user = the IMAP user, password = app password, URI imap.mail.me.com). Tomo cannot keep the vault unlocked, so *Load logins from Vaultwarden* runs `bw get item <name>` (needs an unlocked `bw`: `BW_SESSION`, else `%USERPROFILE%\.bw_session`) and writes them into Windows Credential Manager (DPAPI, per user): `com.datenwissenschaften.tomo.fumi.fastmail` and `com.datenwissenschaften.tomo.fumi.icloud`, user name = account. Fumi reads only Credential Manager. A refused login shows "login failed – reload from Vaultwarden". Secrets never reach logs, the page or the repository. |
| AI | None. Fumi is rule-based; no mail text goes to Claude. |

### Kanso conflicts (Martin's choices win)

- Kanso asks for an API in a small microservice. Fumi is a Tomo section; its Tauri commands are the API (as Saga).
- The spec names `fumi.enabled` and `fumi.dry_run`. Tomo already has section switches, so `sections.fumi` is the
  switch, and the dry run is two positive switches (`fumi.sortMail`, `fumi.forwardInvoices`), both off by default.
- The spec suggests a rules file in the repository (`fumi/rules.toml`). The rules name clients, recruiters and
  private addresses, so they stay in the local `fumi.toml` (decision 3).

## Engagement tests

| Step users see | Experiment |
| --- | --- |
| The inbox gets sorted | Experiment: inbox-left, metric mail left in each inbox after a run (target: falls week over week) |
| Mail Martin moves back by hand | Experiment: rule-misses, metric mail moved out of a Fumi folder within 7 days |
| Invoices reach Xolo | Experiment: xolo-coverage, metric company invoices Martin still uploads to Xolo by hand per month |
| Load logins from Vaultwarden | No experiment: a one-off step after a token change |

## Verified (2026-12-27)

- Gherkin: `fumi_rules`, `fumi_xolo`, `fumi_run`, `fumi_imap`, `fumi_jmap` features and the Fumi settings
  scenarios. RED: the interval check failed before it existed; 14 deliberate breaks (replies sorted by subject,
  domain boundaries ignored, held vendor sent, every PDF sent, no sent-log, failed mark not stopping, mark before
  send, dry run sending, IMAP MOVE without the capability, IMAP without PEEK, IMAP Sent/Junk included, IMAP day-only
  dates, JMAP special folders included, JMAP refused submission ignored) each turned a scenario red. GREEN: all.
- Live and read-only: both logins loaded from Vaultwarden into Credential Manager by Fumi and accepted by
  Fastmail and iCloud; a dry run of both inboxes with Martin's rules; a forwarding preview from 2026-10-01
  matched `sort_mail.py`'s (10 from Fastmail; the iCloud vendor on hold shows as held, its resent receipt too).
  iCloud's PERMANENTFLAGS allow custom keywords, so `$xolo` sticks there.

## Open items (Martin)

0. Get Tomo 3.6.0 (the updater installs it when Tomo next quits), open Tomo → Mail and switch **Fumi** on: it
   runs dry every 10 minutes. The rules are already in place (`fumi.toml`) and so are the logins.
1. Approve the rules and the dry-run summary, then switch *Move mail* on in Tomo → Mail.
2. Supervise the first forward: leave *Forward invoices* off until an invoice from 2026-12-28 or later shows under
   "would forward", check it, then switch it on.
3. OK to delete the two `.env` files (`Workspace\Personal\fastmail\.env`, `Workspace\Personal\email-connector\.env`)
   now that the logins are in Vaultwarden and Credential Manager.
