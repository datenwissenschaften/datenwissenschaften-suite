# Tsugi (次, "next"): implementation plan

A todo board that one person and a Claude Code session keep together. Todos come from quick notes (Flow Launcher), mail and server problems. The UI is German, the code English.

## Process: a small GTD on a board

| Column   | Meaning                           | Rule                                                         |
| -------- | --------------------------------- | ------------------------------------------------------------ |
| Eingang  | captured or proposed, not decided | proposals show ✓ and ✗                                       |
| Bereit   | decided, can start                | has a next action as a verb phrase                           |
| Heute    | planned for today                 | at most 3 of the person's; Claude's own work does not count  |
| In Bearbeitung | someone works on it now     | keeps its place in Heute                                     |
| Wartet   | on someone, or on a date          | needs `waiting_for` or `from`; returns to Bereit on its date |
| Erledigt | done or rejected                  | shows the last 7 days                                        |

- **Who:** `me`, `claude` or `together`. **Area:** `company`, `private` or `server`. No other labels, no priorities.
- **Approval:** `needed` marks work that deletes, publishes, pays, sends or changes a server. Claude prepares it and waits. Accepting a proposal never approves its actions.
- **Entry:** own notes and server problems are todos at once (server ones for `claude`). Mail only ever makes proposals.
- **Rhythm:** notes at once; mail and servers twice a day; urgent server problems at once. In the morning Claude suggests up to 3 for Heute. Once a week a short review.

## Decisions

- **One Markdown file per todo** (YAML front matter, then notes) in a folder the owner picks. A person, the app and Claude can all edit it; the folder's sync gives versions. No database and no server.
  - The fields are described in [Tsugi's README](../apps/tsugi/README.md#the-files).
  - Writes are atomic (temporary file, then rename) and refused when the file changed since it was read; changes to different fields are merged. `log.jsonl` gets one line per change: when, who, what.
- **Two Claudes, kept apart.** A _reader_ turns one mail or note into JSON of a fixed schema through the Messages API: no tools, no memory, output only to Eingang. The _worker_ is the owner's dedicated Claude Code session: it sees todos, never raw mail. This limits what an instruction hidden in a mail can do.
- **Client mail never reaches an AI.** A local list of client names (already in the settings, for notes), domains, addresses and folders is checked first, over every address in the headers and the quoted text. A match makes a plain hint without AI. If the list is missing or empty, the mail reader does not start.
- **Minimal mail data:** what is read and kept is in [Tsugi's README](../apps/tsugi/README.md#mail).
- **Server problems:** one todo per server and service, from names, counts and times only. No AI and no log text is involved, so nothing in a log can give an order. The rules are in [Tsugi's README](../apps/tsugi/README.md#server-problems).
- **Flow Launcher:** an executable plugin, keyword `td`. It writes only on Enter, straight to a file, so it works offline and without the app running. No shell is involved.
- **Reuse:** Fumi's mail clients are the shared `crates/mail`, read-only here; `crates/claude`, `crates/i18n` and `crates/updater` as they are; Yagura's window and tray code as the pattern.
- **Not in the first version:** phone, sharing, subtasks, recurring todos, calendar.

## Steps

1. **Store and board.** Built; its behaviour is in `apps/tsugi/src-tauri/core/tests/features`. Open: use it for a week. Experiment: none, one user; metric: days per week with a finished Heute (from `log.jsonl`).
2. **Quick notes.** Built; see `notes.feature`. Open: use it for a week. Metric: notes whose wording was changed afterwards (from `log.jsonl`).
3. **The worker session.** Set up in the todo folder's `CLAUDE.md`. Metric: todos Claude finished without a question.
4. **Server problems.** Built; see `servers.feature`. Metric: share of server todos that needed action (target over 80 %).
5. **Mail.** Built; see `mail.feature`. Metric: accepted share of proposals (target over 70 %); below 50 % after two weeks the rules change or it goes.

6. **Quest log.** Built; see `quests.feature`. The board became a log with the open quest beside it; experience by size, separate for the person and Claude, with levels, one level per area and weeks in a row. It starts at zero and is worked out from the files, so there is nothing else to store. Experiment: none, one user; metric: finished todos of the person per week (from `log.jsonl`), against the weeks before.

7. **A session per quest.** Built; see `session.feature`. Taking a quest on opens the Claude app with a request to read it and interview the person. The app's link only fills the request in, so nothing runs before Enter. Experiment: none, one user; metric: quests done within two days of being taken on.

Open: use all of it for two weeks, then look at the metrics in `log.jsonl`.
