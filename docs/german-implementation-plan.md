# German user interface

The apps show German on a German Windows and English everywhere else. No language setting: the Windows display language
decides, read at start. Experiment: none, a translation of an existing interface.

## Contract

- The English text is the key. `apps/<app>/de.json` maps it to German, `shared/de.json` holds what several apps share.
- JavaScript: `t('Saved {name}', { name })` and `translatePage()` for static HTML, from `shared/i18n.js`.
- Rust: `suite_i18n::tr!("Saved {name}", name = value)`. Each app's `main` calls `suite_i18n::follow_windows(...)`;
  without that call (tests, services) everything stays English, so tests don't depend on the PC's language.
- A missing German text shows the English one. `shared/i18n.test.mjs` fails on a missing or unused entry and on
  placeholders that differ, so CI stops it.
- Never translated: user content, evidence, file formats, settings keys, state values that code compares, log lines,
  prompts for Claude, and Toki's client reports (their language belongs to the client, not to the PC).
- Wording: short, "du" where a person is addressed, usual Windows terms (Speichern, Schließen, Einstellungen).

## Open

- [ ] Look at the installed apps on a German Windows: native dialogs, tray menus and Rust messages
