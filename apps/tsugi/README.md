# Tsugi (DatenwissenschaftenTsugi)

**Tsugi** (次, "next") is a todo list that one person and Claude keep together, shown as a quest log. A Tauri 2 app: the rules are Rust
(`src-tauri/core`), the window is plain JavaScript in WebView2 (`src/`).

| State | Holds |
| --- | --- |
| Proposals (`inbox`) | Proposals, to accept or reject |
| Available (`ready`) | Decided, can start |
| Today (`today`) | Planned for today: at most three todos of the person's, with those in progress; Claude's own work doesn't count |
| In progress (`doing`) | Someone is working on it right now |
| Waiting (`waiting`) | Needs someone or a day; on that day it is available again by itself |
| Completed (`done`) | The last 7 days; older ones stay in the folder |

## Experience

A finished quest gives experience by its size: small 10 XP, medium 30, large 80. Whoever did it earns it, both for `together`.
Rejected ones give nothing, and opening a quest again takes it back. Level 1 takes 100 XP, each further level 100 more than the
one before. Each area has a level of its own for the person, and weeks in a row with something finished are counted.

All of it is worked out from the files: Tsugi writes `xp` when a todo becomes `done`. What was done before gives nothing.

## With Claude

*Do it today*, *Take it up again* and *Talk to Claude*, and *Start* for one of Claude's, open a new session in the Claude app, with a request to read the quest and
what it links to, and then to interview you. You send it with Enter. It starts in the project of the first linked file, else in the
todo folder. A quest gets one session a day by itself; *Talk to Claude* always opens another. The session claims the quest first and
stops when another one has it. The request names the file and never quotes the notes. A quest that names a client gets no session.

## The files

One Markdown file per todo, in a folder you choose. People, Claude and Tsugi all write there; the board follows at once.

```markdown
---
title: Sign the contract
column: waiting          # inbox, ready, today, doing, waiting, done
who: me                  # me, claude, together
area: company            # company, private, server
size: small              # optional: small, medium, large; medium without it
due: 2027-02-01          # optional, real deadlines only
from: 2027-01-15         # optional, waits until this day
waiting_for: the lawyer  # optional
approval: needed         # optional: needed, given
source: note
created: 2027-01-04
---

Notes in Markdown, also what should be there at the end.
```

(The remarks after `#` explain the example; a real value runs to the end of its line.)

- The file's name is the todo's name for good. Unknown keys are kept, `CLAUDE.md` is no todo.
- A file or folder named in backticks in the notes, such as `` `Contracts\2027.pdf` ``, gets a link below them: by its full path, or
  from the todo folder, the folder around it or one of that one's folders. Documents open; anything else is shown in its folder.
- `- [ ] call them` in the notes is a goal to tick off in the window.
- A file that can't be read shows in the proposals with the reason and is never written.
- Nothing is overwritten unseen: when a file changed meanwhile, both changes are kept, or the panel asks when they
  touch the same field.
- `approval: needed` marks work that deletes, publishes, pays, sends or changes a server. Claude waits for *Allow*.
- `log.jsonl` gets one line per change: when, who (`me`, `file` or `tsugi`), which todo and what.

Keys: N new quest, ↑/↓ to move between quests, Ctrl+←/→ to change the state, Enter to open, Esc to save. One todo is always open.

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

## Mail

Off until you turn it on in the settings, and only with at least one client listed. Twice a day Tsugi reads the mail that
arrived since in Fastmail and iCloud, with the logins Tomo's Fumi keeps. It moves, marks and sends nothing.

- **Client mail never leaves the computer.** A mail is a client's when a listed name, domain or address appears anywhere in it:
  headers, text, page, quoted history, attached mails, names of attachments. A sender's domain with the first word of a listed
  name counts too, and so does a folder for clients. All of them together are one hint with a count and no name.
- **Never shown to Claude:** newsletters, lists and automatic answers, your own mail, mails with codes or password links.
- **The rest** goes to Claude Haiku one by one: sender's name, subject and the new part of the text, without links,
  signature, quoted history and attachments. It has no tools and only fills title, area and deadline of a proposal in the
  Inbox, always for you. A mail can't give Claude work.
- A mail is read once. `mail.json` next to the settings keeps hashes for that, no sender and no text.

What it can't know: a client who writes from an unlisted address and names nobody. List such addresses.

## Settings

The folder, the clients, mail and the log server, in `%APPDATA%\com.datenwissenschaften.tsugi\settings.json`. Tsugi starts at logon in the tray. Only
the wording of notes and the suite's updater open a connection. See the [plan](../../docs/tsugi-implementation-plan.md) for what
comes next.
