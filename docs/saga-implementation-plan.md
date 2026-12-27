# Saga (PDF search in Tomo): implementation plan

Saga (探, from *sagasu*, to search) is Tomo's PDF search. Ctrl+Alt+F opens one window from anywhere. It finds
Martin's PDFs (about 3,200 files, 1.6 GB under `%USERPROFILE%\Dropbox`), explains each hit, answers questions
with cited sources, and opens a hit in Kami at the page. Martin chose all of this on 2026-12-26. Items are
removed once they are verified; when none remain, this file is deleted and its lasting decisions stay in the
Tomo README (section "Saga").

## Decisions

| Topic | Decision |
| --- | --- |
| Where | A Tomo section, **Saga**, with its own tab. On by default (it replaces no old tool), can be switched off. Rust in `tomo-core` (`saga` module: rules) and `tomo` (`saga` module: window, threads). No Python service, no Chainlit. |
| Hotkey | Ctrl+Alt+F while the section is on. One window (`get_or_build`, as Kumo), titled "Saga". |
| Scope | Every `*.pdf` under the folder in the Saga tab; empty means `%USERPROFILE%\Dropbox`. Settings key `saga`. |
| Index | SQLite FTS5 in `%LOCALAPPDATA%\Tomo\saga-index.sqlite`: text per page, path, mtime, size, title, a date guessed from the file name or the text. |
| Text | The PDF's text layer (lopdf). A page without text goes to Tesseract when it is installed (English); without Tesseract the page stays empty and nothing fails. JPEG and JPEG 2000 scans only (see the `shortcut:` in `extract.rs`). |
| Encrypted | PDFs that need a password are skipped. PDFs with only an owner password are indexed, since Kami opens them without asking. |
| Online-only | Dropbox placeholders (recall-on-access attributes) are skipped, so indexing never downloads the archive. |
| Updates | An mtime and size scan in the background when the section is switched on and whenever the window opens. |
| Claude | Raw HTTP to the Messages API (`anthropic-version: 2026-10-21`). **Plan** and **rank**: Claude Haiku 5.5, structured JSON output, thinking off, effort low. **Answer**: Claude Opus 5.5, streamed, effort medium, server-side refusal fallback (`fallbacks: "default"`). Only snippets are sent, never whole files. |
| Expansion | The same planner call returns synonyms, German and English variants, likely senders and document types. FTS5 searches them as a second list with weight 0.6. Plans are cached per day, thread and question. |
| Semantic index | multilingual-e5-small, official int8 ONNX export (118 MB + 17 MB tokenizer), revision `614241f6`, SHA-256 checked, downloaded on first use to `%LOCALAPPDATA%\Tomo\models`. Run with fastembed (ONNX Runtime) on one thread in Windows' background mode. Passages of ~280 words with 40 words overlap, vectors as f32 blobs in the same SQLite, brute-force cosine (sqlite-vec is still alpha). FTS-only until the model is ready. |
| Fusion | Reciprocal rank fusion (k = 60) of the question's words (1.0), the expansion (0.6) and the semantic list (1.0), by document. The fused top 10 go to the ranker; answers read the 5 best pages. |
| Without Claude | No key, no network or an API error: the search still works locally (words of the question, no reasons, no answers) and says why. |
| Privacy | Claude may see every indexed document. "Exclude folders from Claude" (empty by default) keeps snippets from those folders out of every request; such hits still show locally. |
| Client data (ISO 27001, 2026-12-27) | No AI use on client data, and no client data in Saga at all. Settings key `saga.excludeFromIndex` (Rust `exclude_from_index`), "Never index (client data)" in the Saga tab: files under those folders are never read, OCR'd, embedded or shown. The walk does not enter them, so the next update drops their existing rows and vectors; until then search leaves them out. When the key is missing (every install before 3.4.1) it is `%USERPROFILE%\Dropbox\Documents\Business\Clients` and `...\Clients-Vault` (a future Cryptomator vault). `%VAR%` is expanded; matching is case-insensitive by whole folder names (`Clients2` is not under `Clients`). A mounted Cryptomator vault is its own drive letter or a linked folder, and Saga never leaves its folder or follows links, so it is not walked unless Saga's folder is set to it; there is no detection by volume label. |
| Local-only folders (3.5.0, 2026-12-27) | Settings key `saga.localOnlyRoots` (Rust `local_only_roots`), empty by default (opt-in), "Local-only folders" in the Saga tab. Each is indexed beside Saga's folder (FTS and local vectors) and always treated as excluded from Claude: no text, snippet, title, file name or path from it is sent to the planner, ranker or answer; its hits show a "local only" badge. Never-index folders win inside it. A local-only folder that is gone (a locked Cryptomator vault, so its drive is missing) is dropped from the index at the next update, and search leaves its hits out before that, so nothing stale shows. `%VAR%` is expanded. Example: `D:\Company` on an unlocked vault drive, with `D:\Clients` never indexed (a default since 3.5.0). Enable only once the disk with `%LOCALAPPDATA%\Tomo` is encrypted, since the index holds the text in plain form. Tests: `saga_local_only.feature`. |
| Key | Windows Credential Manager, generic credential **`com.datenwissenschaften.tomo.saga.anthropic`**, entered once in the Saga tab. Never logged, never sent to a page. `ANTHROPIC_API_KEY` in the environment wins (tests, development). |
| Kami | `DatenwissenschaftenKami.exe --page=N <file>`. An older Kami ignores the flag and opens page 1. |
| UI | A chat-style thread: question, result cards (file, page, snippet, Claude's reason), a streamed answer with clickable `[n]` citations, follow-ups, "New search", keyboard only, light and dark. |

### Kanso conflicts (Martin's choices win)

- Kanso asks for an API in a small microservice with a Dockerfile. Martin chose a Tomo section in Rust
  (2026-12-26, after briefly considering a Python/Chainlit service). Tomo's Tauri commands are the API boundary.

## Engagement tests (once Saga is in daily use)

| Step users see | Experiment |
| --- | --- |
| Ctrl+Alt+F opens Saga | Experiment: hotkey-reach, metric searches opened per week via Ctrl+Alt+F vs. the tray |
| The index stays current | Experiment: index-freshness, metric share of searches that run on an index updated the same day |
| Claude plans the query | Experiment: plan-hit-rate, metric share of searches whose first result is opened |
| Search by meaning (expansion, semantic index) | Experiment: cross-language-hits, metric share of opened results whose page shares no word with the question |
| Claude explains each hit | Experiment: reason-usefulness, metric share of opened results that were not the first card |
| Claude answers with sources | Experiment: answer-trust, metric share of answers whose citation is opened |
| Keyboard-only window | Experiment: keyboard-only, metric share of sessions without a mouse click |

## Open items (Martin)

0. Local-only folders (3.5.0): after BitLocker is on, add `"localOnlyRoots": ["D:\\Company"]` to `saga` in
   `%APPDATA%\com.datenwissenschaften.tomo\settings.json` (or the Saga tab), unlock the vault and open Saga.

1. Store the API key: Saga tab → *Anthropic API key*, or
   `cmdkey /generic:com.datenwissenschaften.tomo.saga.anthropic /user:anthropic /pass` (asks for it).
   Next: a real question ("How much did I pay for PI insurance in 2025?") to check models and costs.
2. First real index over the Dropbox folder after installing the release: check the counts in the Saga
   tab (skipped, unreadable, online-only, passages) and the times in `tomo.log`. The model download
   (135 MB) and the first embedding run happen once, in the background.
3. Press Ctrl+Alt+F once by hand: the automated test registered the key but could not press it, since the
   PC was locked during the test.
