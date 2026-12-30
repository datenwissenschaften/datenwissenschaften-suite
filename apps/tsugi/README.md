# Tsugi (DatenwissenschaftenTsugi)

**Tsugi** (次, "next") is a todo board that one person and Claude keep together. A Tauri 2 app: the rules are Rust
(`src-tauri/core`), the board is plain JavaScript in WebView2 (`src/`).

| Column | Holds |
| --- | --- |
| Inbox | Proposals, to accept or reject |
| Ready | Decided, can start |
| Today | Planned for today: at most three todos of the person's, with those in progress; Claude's own work doesn't count |
| In progress | Someone is working on it right now |
| Waiting | Needs someone or a day; on that day it goes back to Ready by itself |
| Done | The last 7 days; older ones stay in the folder |

## The files

One Markdown file per todo, in a folder you choose. People, Claude and Tsugi all write there; the board follows at once.

```markdown
---
title: Sign the contract
column: waiting          # inbox, ready, today, doing, waiting, done
who: me                  # me, claude, together
area: company            # company, private, server
due: 2027-02-01          # optional, real deadlines only
from: 2027-01-15         # optional, waits until this day
waiting_for: the lawyer  # optional
done_when: both signed   # optional
approval: needed         # optional: needed, given
source: note
created: 2027-01-04
---

Notes in Markdown.
```

(The remarks after `#` explain the example; a real value runs to the end of its line.)

- The file's name is the todo's name for good. Unknown keys are kept, `CLAUDE.md` is no todo.
- A file that can't be read shows in the Inbox with the reason and is never written.
- Nothing is overwritten unseen: when a file changed meanwhile, both changes are kept, or the panel asks when they
  touch the same field.
- `approval: needed` marks work that deletes, publishes, pays, sends or changes a server. Claude waits for *Allow*.
- `log.jsonl` gets one line per change: when, who (`me`, `file` or `tsugi`), which todo and what.

Keys: N new todo, arrows to move between cards, Ctrl+←/→ to move a card, Enter to open, Esc to save and close.

## Quick notes

With [Flow Launcher](https://www.flowlauncher.com), `td call the tax office` and Enter saves a note in the Inbox at once, with
your words, offline and without the running app. Flow Launcher starts `DatenwissenschaftenTsugi.exe` itself; Tsugi writes the
plugin to `%APPDATA%\FlowLauncher\Plugins\Tsugi` when it starts, and Flow Launcher loads it at its next start.

Claude Haiku then words the note, reads a deadline and who should do it, and moves it to Ready; your words stay in `original`.
It has no tools and only fills those fields. It uses the API key of Tomo's Saga; without one, or offline, the note stays a draft
in the Inbox. A note that names one of the clients in the settings is never sent.

## Server problems

Tsugi asks a VictoriaLogs server for services that keep failing and servers that went silent. Each problem has one todo for
Claude, with a count. Services are checked twice a day (7:45 and 14:45), a silent server is noticed within minutes.

- **Worth a todo:** three failures or an hour without a success since, or failures in three different hours of a day; a server
  not heard for an hour.
- **It heals:** an untouched todo is done once the service works and a day passed without a failure, or the server is back.
- **It returns** within 7 days: the same todo is ready again. Failures from before it was done don't count. One with
  `rejected: yes` stays quiet for good.
- Only names, counts and times are read, never a log line: strangers can write those.
- `problem`, `count` and `last` in the file are Tsugi's. `servers.names` in the settings gives a host another name.

The log server's address and login are set in the window; the password lies in the Windows Credential Manager.

## Settings

The folder, the clients and the log server, in `%APPDATA%\com.datenwissenschaften.tsugi\settings.json`. Tsugi starts at logon in the tray. Only
the wording of notes and the suite's updater open a connection. See the [plan](../../docs/tsugi-implementation-plan.md) for what
comes next.
