# FoxNotes progress

What has been done, and what to do on the next launch. Read after [FEATURES.md](FEATURES.md); update at the end of each working session.

- Last updated: 2026-12-29 (first Android build)

## Where things stand

- **Phase: design done, no app code yet.** Every agreed feature has at least one screen on the [design canvas](https://claude.ai/artifact/Neyih8KJV5qXChYPw44D1C) (129 screens: Web, Windows 11, Android phone, Android tablet).
- [FEATURES.md](FEATURES.md) lists each feature's status, the product decisions and the open questions.
- [DESIGN.md](DESIGN.md) holds the two themes (Nature Fox, Space Fox; dark and light), type, spacing and contrast rules.
- Every canvas screen renders without clipped or colliding text (checked with [tools/canvas-check](tools/canvas-check/run.sh)). Screens were not checked in a real Tauri webview or on real devices.

## Done so far (2026-12-16)

1. Took the existing canvas, reviewed it against usability rules, and fixed the findings.
2. Added screens for the Obsidian-style features (links, backlinks, graph, search, properties, templates, daily notes), drawing with pen pressure and layers, and moodboards.
3. Decided drawings are a PSD working file plus a flattened PNG for Obsidian; moodboards are `.canvas` (JSON Canvas); database views are `.base` files.
4. Decided every feature goes on every device; only the controls change.
5. Took Notion's features except collaboration, AI, and relations/rollups/formulas, plus capture, tasks, files, writing extras, privacy and organise extras.
6. Set the look: Nature Fox (orange) and Space Fox (purple) themes, each dark and light; Inter for text and titles, Doto only for the logo and short headings.
7. Moved all screens to the new theme, then added the remaining screens: table, board, gallery, calendar, timeline and map views; quick capture; Today and reminders; attachments, export and import; focus mode, split view; locked notes; smart folders; tablet drawing and moodboard.
8. Darkened the Nature Fox light accent to `#A84E0E` so it passes 4.5:1 contrast everywhere.
9. Rendered all 115 screens in headless Chrome and fixed 11 layout faults (dialogs, timeline labels, map pins, phone tabs, keyboard, export backdrop).

## Done 2026-12-17

1. Added 14 screens in Nature Fox dark, in a new row "8 · Tutorial, dates and journal" on the Web, Windows 11 and Android pages:
   - **First-launch tutorial:** a hands-on, 5-step tour on a sample note that is never saved (all three platforms).
   - **Automatic created and edited dates:** shown under the note title, plus Settings › Dates (Windows, Android).
   - **Journal:** a diary feed with quick-add, yesterday and tomorrow, and mood (Windows, Android, web).
   - **Phone and Windows calendar events:** read-only, with a "Meeting note" button (Windows, Android).
2. All 14 pass the format lint and tools/canvas-check. Only the Android screens were clicked through in their alternate states.
3. Plans for them are in [docs/dates-journal-calendar.md](docs/dates-journal-calendar.md). The vault rules are in [docs/obsidian-compatibility.md](docs/obsidian-compatibility.md).
4. Still to wire up on the canvas:
   - a Journal item in the shared Windows and web sidebars
   - Dates and "Show tutorial again" rows in the Settings screens
   - onboarding leading into the tutorial
   - the calendar screens linking to the device-calendar version
   - whether Journal goes in the Android bottom bar (open question in FEATURES.md)

## Stack research (2026-12-17)

- Researched current versions and deprecations for Tauri, Rust, Android, Windows, SolidJS, Vite, TypeScript, CodeMirror, and the Obsidian, Bases, JSON Canvas and PSD formats. The results are in [TECH.md](TECH.md), together with the performance budget.
- The owner chose to **skip the three throwaway proof tests** (pen pressure, PSD round-trip, `.base` in Obsidian). Each one is checked when its feature is built instead.

## Switching PCs

The build runs as `/loop /build-loop` on one PC at a time.

- Leaving a PC: type `/handoff`. It stops the loop, pushes work in progress, and writes HANDOFF.md on the `handoff` branch.
- On the other PC: open the FoxNotes folder and type `/pickup`. It pulls, claims the build, and starts the loop.
- Commands live in `.claude/skills/`. The old scaffold was ported in build step 1 and removed.

## Done 2026-12-17, build step 1, chunk 1

- Front-end skeleton on the pinned stack: Solid 2.0.5, Vite 8.4.4, TypeScript 7.0.2, Biome 2.6.11, Vitest 5.1.2, Tauri API and CLI 2.13.
- Checks that pass: `biome check`, `tsc --noEmit`, `vitest run` (2 tests), `vite build`, and the dev server serves the app.
- Not yet: the Tauri shell and Rust (`src-tauri/`), and `cargo test`.

## Done 2026-12-17, build step 1, chunk 2

- Tauri 2.13.1 shell in `src-tauri/`: the window starts hidden on the dark background and shows after the first paint, so it never flashes white.
- Separate desktop and mobile capability files with exact permissions; `removeUnusedCommands` leaves only the window-show command. Release profile as TECH.md says.
- Placeholder app icon (an orange disc) in `src-tauri/icons/`; the real logo is an open DESIGN.md item.
- Checks that pass: `tauri build --debug --no-bundle`, the app opens a visible FoxNotes window on Windows 11, `cargo test`, `cargo clippy`, Biome, tsc and Vitest.

## Done 2026-12-17, build step 1, chunk 3

- Ported the vault rules from the first scaffold into `src-tauri/src/vault.rs`: safe path resolution (no `..`, no hidden folders such as `.obsidian/`, only `.md`, no escaping the vault), note listing, and atomic save (temp file, flush to disk, rename).
- Ported `markdown-lite.ts` to `src/editor/` with `@codemirror/language` 6.13.1 and `@lezer/markdown` 1.8.3 pinned; not loaded until the editor step.
- Removed `reference/old-scaffold/`.
- Checks that pass: `cargo test` (3 tests), `cargo clippy -D warnings`, `cargo fmt --check`, Biome, tsc, Vitest (3 tests), `vite build` (first JS 11.8 KB gzip).

## Done 2026-12-17, build step 2, chunk 1

- `src-tauri/src/storage.rs`: the `VaultStorage` trait (list, read, write, stat) and `FsVault`, the desktop backend over `vault.rs`. `stat` gives size and modified time for the cached index.
- Checks that pass: `cargo test` (5 tests), `cargo clippy -D warnings`, `cargo fmt --check`.

## Done 2026-12-17, build step 2, chunk 2

- `src-tauri/src/index.rs`: the cached note index. It compares size and modified time first and reads and hashes (blake3) a note only when they changed; it reports added, changed, removed and unchanged notes; it is saved as JSON in the app's own folder, never in the vault, and a broken cache file is ignored.
- The folder listing now carries each note's size and date, so a refresh does no extra lookup per note.
- Measured on this PC (release build, 1,000 notes): first index 283 ms (budget 1 s), cached refresh 2.6 ms (budget 200 ms). Rerun with `cargo test --release -- --ignored --nocapture index_budget`.
- Checks that pass: `cargo test` (7 tests + the budget test), `cargo clippy -D warnings`, `cargo fmt --check`.

## Done 2026-12-17, build step 2, chunk 3

- `src-tauri/src/watcher.rs` (desktop only): watches the vault with `notify-debouncer-full` 0.8 (300 ms debounce) and reports the changed notes as vault paths. Hidden folders such as `.obsidian/`, FoxNotes' temp files and non-`.md` files are never reported. Not built for Android.
- Checks that pass: `cargo test` (9 tests, one watches a real temp vault), `cargo clippy -D warnings`, `cargo fmt --check`.

## Done 2026-12-17, build step 2, chunk 4

- `src-tauri/src/commands.rs`: Tauri commands `open_vault`, `list_notes`, `read_note`, `write_note` over `OpenVault`, which holds the open vault and its index. The index is cached per vault in the app's data folder; `list_notes` refreshes it first.
- Saving into a folder that does not exist yet still fails; it comes with daily notes (step 5).
- Checks that pass: `cargo test` (10 tests), `cargo clippy -D warnings`, `cargo fmt --check`.

## Done 2026-12-17, build step 2, chunk 5

- `open_vault` now starts the file watcher on desktop and sends a `notes-changed` event (the changed paths) to the front end, which should then call `list_notes`. Opening another vault stops the old watcher.
- The front end does not listen yet; step 3 adds `core:event:allow-listen` and `allow-unlisten` to the desktop capability when it does.
- Checks that pass: `cargo test` (10 tests), `cargo clippy -D warnings`, `cargo fmt --check`.

## Done 2026-12-17, build step 3, chunk 1

- Open a vault on Windows: an "Open vault" button opens the folder picker (`tauri-plugin-dialog` 2.9.0), then the notes show as a plain list with a count. The list refreshes on `notes-changed`. `src/vault.ts` is the front end's only door to the Rust commands; Tauri modules load on first use.
- Desktop capability now allows `dialog:allow-open`, `core:event:allow-listen` and `allow-unlisten`.
- `.gitattributes` makes every checkout use LF. Before, `core.autocrlf` gave this PC CRLF files that Biome rejected. An old checkout picks it up file by file; `git add --renormalize .` shows nothing changes in the repo.
- Checked: Biome, `tsc`, Vitest (3), `vite build` (first JS 16.2 KB gzip, budget 50 KB), debug app build; the app starts and shows its window. Clicking through the picker was not tested by hand.

## Done 2026-12-17, build step 3, chunk 2

- FoxNotes remembers the last vault (`tauri-plugin-store` 2.5.1, used from Rust only, so no front-end permission) in `settings.json` in the app data folder, and reopens it at start. If the folder is gone, the Open vault button shows instead; the designed "vault missing" screen comes with the vault switcher.
- Checked: `cargo test` (10), clippy, rustfmt, Biome, `tsc`, Vitest (3), `vite build` (first JS 16.2 KB gzip), debug app build. Tested for real: with a seeded `lastVault`, the app reopened that vault at start and wrote its index.

## Done 2026-12-17, build step 3, chunk 3

- Click a note to edit it: `src/editor/editor.ts` is CodeMirror 6 (view 6.44.3, state 6.7.6, commands 6.11.2, `@lezer/highlight` 1.2.5) with `markdown-lite`, undo history, line wrapping and Markdown highlighting in design tokens. Loaded lazily: editor chunk 100.7 KB gzip (budget 120 KB), first JS 16.8 KB.
- `src/editor/autosave.ts`: saves 500 ms after typing stops, and at once when switching notes or closing the window. A failed save keeps the text, shows the error and keeps the window open on close. 3 tests.
- Desktop capability adds `core:window:allow-destroy` (needed by the close handler).
- Not yet: a change made outside FoxNotes to the open note does not reload it (the list refreshes; the editor keeps its text). Conflict handling comes with file recovery.
- Checked: Biome, `tsc`, Vitest (6), `vite build`, debug app build; the app starts and reopens a seeded vault. Typing in the window was not tried by hand.

## Done 2026-12-17, build step 3, chunk 4

- New note: a "New note" button creates an empty `Untitled.md` at the vault root (`Untitled 1.md`, `Untitled 2.md`... when taken, as Obsidian does), adds it to the list and opens it. The command `create_note` never overwrites a note.
- Checks that pass: `cargo test` (10), clippy, rustfmt, Biome, `tsc`, Vitest (6), `vite build` (first JS 16.9 KB).

## Done 2026-12-17, build step 3, chunk 5

- The open note reloads when it changes outside FoxNotes (Obsidian, sync), keeping the cursor where it can. It never reloads while typing waits to be saved or a save is running (`autosave.busy()`), so FoxNotes' own text always wins and an older disk version can't replace newer typing. Text loaded from disk is marked so it is not saved straight back.
- Known limit (`shortcut:` in `App.tsx`): if both sides edited, ours is kept silently; file recovery (snapshots and diff) will show the other version.
- Checks that pass: Biome, `tsc`, Vitest (7), `vite build` (first JS 17.0 KB, editor 100.8 KB).

## Done 2026-12-17, build step 3, chunk 6

- Rename a note: the note's name shows as a large field above the editor; change it and press Enter (or click away) to rename the file in its folder. `vault::renamed_path` refuses empty, hidden and Windows-forbidden names; `rename_note` never replaces another note but allows a case-only rename. `VaultStorage` gains `rename_note`.
- Links to the renamed note are not updated yet (FEATURES: "Rename and update links"); that needs the link index from step 4.
- Checks that pass: `cargo test` (11), clippy, rustfmt, Biome, `tsc`, Vitest (7), `vite build` (first JS 17.2 KB).

## Done 2026-12-17, build step 3, chunk 7

- The main Windows screen now follows the design canvas (`WinMain`): Doto "foxnotes" logo and a round New note button, the note list with an accent dot on the open note, vault name and note count at the foot (click it to open another vault), a top bar with the note's path and save state (saved, edited, saving), a 40px note title and 17px body text in a 720px column. Styles moved to `src/app.css` (tokens only).
- Fonts are bundled with `@fontsource` (Inter and JetBrains Mono variable, Doto 900), because the CSP blocks Google Fonts. Each font file loads only when used.
- Not yet from the canvas: the custom title bar with search (step 4), folder groups, tags, the word count and backlinks bar.
- Checked: Biome, `tsc`, Vitest (7), `vite build` (first JS 17.2 KB, CSS 14.8 KB). In the browser pane with a mocked backend: opened a vault, opened a note, typed; one save went out and the status went from edited to saved. That check found and fixed a bug where the status stayed "edited".

## Done 2026-12-17, build step 4, chunk 1

- Quick switcher (Ctrl P): a pop-up in the canvas pop-up style; type part of a note's name (a typo and any word order are fine), arrows to choose, Enter to open, Esc or a click outside to close. Notes in folders show the folder. Ranking is `src/switcher/rank.ts` with uFuzzy 1.0.19 (4 tests); the switcher is a lazy 5.1 KB gzip chunk, first JS 17.8 KB.
- Accessible as a combobox: the input owns the listbox through `aria-activedescendant`.
- Checked: Biome, `tsc`, Vitest (11), `vite build`. In the browser pane with a mocked backend: Ctrl P, typed "gardn", Enter opened "Garden plan" and closed the pop-up.

## Done 2026-12-18, build step 4, chunk 2

- The note index now reads each note's wikilinks (`src-tauri/src/links.rs`: `[[Target]]`, `[[Target|shown]]`, `[[Target#Heading]]`, `![[embeds]]`). Links are kept in the cached index; `NoteIndex::backlinks` finds notes linking to a name, and the `backlinks` command returns them for a note's path.
- The cache has a version number; an older cache rebuilds on first open.
- Speed kept: 1,000 notes, first index 197 ms (budget 1 s), cached refresh 2.6 ms (budget 200 ms).
- Not yet: Ctrl+click to follow a link, and the backlinks count on screen (next chunk). Tags are not indexed yet (tag view).
- Checks that pass: `cargo test` (13, one ignored budget test), clippy, rustfmt, Biome, tsc, Vitest (11).

## Done 2026-12-18, build step 4, chunk 3

- Ctrl+click a `[[wikilink]]` in the editor to open that note (`src/editor/links.ts`: `linkAt` and `resolveLink`, same rules as the Rust index; 3 tests). A link to a missing note says "No note called … yet"; creating it comes with unresolved links.
- The open note shows its backlinks count in a bar under the text (hover lists the notes); it updates when notes change.
- Checks: Biome, tsc, Vitest (14), `vite build` (first JS 18.1 KB, editor 100.9 KB). Not tried in the browser pane or the app by hand.

## Done 2026-12-18, build step 4, chunk 4

- Full-text search in Rust: `src-tauri/src/search.rs` finds lines where every query word appears (any case), up to 200 hits, with path, line number and the line text. Command `search_notes`. 1 test. It reads each note per search (`shortcut:` comment): measure on 2,000 notes before adding a word index.
- Checks that pass: `cargo test` (14), clippy, rustfmt. No front-end change.

## Done 2026-12-18, build step 4, chunk 5

- Ctrl Shift F opens a search pop-up (`src/switcher/Search.tsx`, loaded only when opened, 1.2 KB): searches note contents through `search_notes` 200 ms after typing stops, shows note and line, arrows choose, Enter opens the note, Esc closes. Answers to an older query are ignored.
- Checks: Biome, tsc, Vitest (14), `vite build` (first JS 18.2 KB). Not tried by hand in the app or browser pane; Enter does not yet jump to the line.

## Done 2026-12-18, step 4 check

- Tried steps 3–4 in the browser pane with a mocked back end: open vault, open a note, backlinks count, Ctrl+click a `[[b|alias]]` link, Ctrl Shift F search, arrow and Enter to open. All worked. Not yet tried in the real app window.
- FEATURES.md rows for search, wikilinks and backlinks set to Built.

## Done 2026-12-18, build step 4, chunk 6

- Delete with undo: `delete_note` (Rust, returns the text; refuses hidden folders) and a Delete button in the top bar. After deleting, the bar says "Deleted <name>. Undo"; Undo writes the text back and reopens it, refusing if a note with that name exists again. No confirm dialog and no recycle bin yet (`shortcut:` comment; file recovery covers it later).
- Tried in the browser pane with a mocked back end: delete, list shrinks, Undo restores the same text.
- Fixed PROGRESS: step 4 still has tags and rename with link updates (the last entry wrongly said step 4 was done).
- Checks: `cargo test` (15), clippy, rustfmt, Biome, tsc, Vitest (14), `vite build` (first JS 18.5 KB).

## Done 2026-12-18, build step 4, chunk 7

- Rename updates links: `links::rewrite` points `[[Old]]`, `[[Old|words]]`, `![[Old#Part]]` and `[[Folder/Old]]` at the new name (2 tests). `OpenVault::rename` refreshes the index, refuses an existing target before touching anything, rewrites linking notes, then renames the file, and returns `{ path, linksUpdated }`. The top bar shows "Renamed, N links updated".
- Not yet (`shortcut:` comments): the "Update N links?" sheet, Undo over every touched file, Markdown links `[x](Old.md)`, and same-named notes in different folders share links.
- Checks: `cargo test` (17), clippy, rustfmt, Biome, tsc, Vitest (14), `vite build` (first JS 18.5 KB). Not tried by hand.

## Done 2026-12-18, build step 4, chunk 8

- Tag index: `src-tauri/src/tags.rs` reads inline `#tag` / `#area/sub` (not in code, not only digits, after a space) and frontmatter `tags:` (`[a, b]`, `a, b`, or a `- a` list); lower case, sorted. The note index stores them (cache version 3, old caches rebuild). `NoteIndex::tags` counts notes per tag; `tagged(tag)` includes nested tags. Commands `list_tags` and `tagged_notes`.
- Budget kept: 1,000 notes first 202 ms, cached 2.1 ms.
- Checks: `cargo test` (18), clippy, rustfmt, Biome, tsc, Vitest (14). No screen yet.

## Done 2026-12-18, build step 4, chunk 9

- Tags view: a Notes / Tags switch at the top of the sidebar. Tags lists every tag with its note count; picking one filters the note list (nested tags included) and shows a `#tag ×` chip that clears it. Both refresh on `notes-changed`.
- Tried in the browser pane with a mocked back end: tag list, filter, clear.
- Checks: Biome, tsc, Vitest (14), `vite build` (first JS 19.0 KB). No Rust change.

## Done 2026-12-18, build step 4, chunk 10

- Rename sheet and Undo: before a rename that changes links, "Update N links in M notes?" lists each note and its link count (`rename_preview`); Rename (focused) or Cancel / Esc. After any rename the top bar shows "Renamed…" with Undo until another note opens; `undo_rename` moves the file back first (refused if the old name is taken), then restores every rewritten note's old text. Command test covers preview, rename and undo.
- Tried in the browser pane with a mocked back end: sheet, rename, Undo.
- Checks: `cargo test` (18), clippy, rustfmt, Biome, tsc, Vitest (14), `vite build` (first JS 19.6 KB).
- Step 4 is done apart from Markdown-link rewriting (comes with the link-format setting).

## Done 2026-12-18, build step 5, chunk 1

- Daily note: `OpenVault::daily(date)` and the `daily_note` command open `YYYY-MM-DD.md` at the vault root, creating it empty if missing and never overwriting (test covers both and bad dates). The date comes from the front end's local clock. A Today button sits next to Notes / Tags.
- Uses Obsidian's defaults (root folder, `YYYY-MM-DD`, no template) until the open question on reading `.obsidian/daily-notes.json` is decided (`shortcut:` comment).
- Checks: `cargo test` (19), clippy, rustfmt, Biome, tsc, Vitest (14), `vite build` (first JS 19.7 KB). Not tried in the browser pane or the app.

## Done 2026-12-18, build step 5, chunk 2

- Journal feed (`src/journal/`, loaded on first use, 0.8 KB): a Journal button next to Today shows daily notes newest first (the newest 30), each with a long date heading and a preview (frontmatter dropped, 280 characters). Write today opens today's entry. 2 tests for picking and previewing entries.
- Today's entry is now created on the first keystroke, not on open (as the Journal design says): `daily_note` only checks the date and returns the path; the editor opens empty and the first save creates the file.
- Tried in the browser pane with a mocked back end: feed order, preview, Write today opens without creating a file.
- Checks: `cargo test` (19), clippy, rustfmt, Biome, tsc, Vitest (16), `vite build` (first JS 19.9 KB).

## Done 2026-12-18, build step 5, chunk 3

- Yesterday / Tomorrow: on any daily note the top bar shows ‹ Yesterday and Tomorrow ›; a missing day opens empty and is created on the first keystroke. `shiftDay` and `dayName` in `src/journal/entries.ts` (test covers month and year edges). Today uses the same `openDay`.
- Checks: Biome, tsc, Vitest (17), `vite build` (first JS 20.2 KB). No Rust change. Not tried in the browser pane.

## Done 2026-12-18, build step 5, chunk 4

- Journal quick-add: an "Add to today…" bar at the bottom of the Journal appends `- HH:MM text` to today's daily note (created if missing) through `append_daily` in Rust, which reads, appends and writes in one step, keeps it one line, and only treats a missing note as empty (any other read error stops, so nothing is overwritten). Test covers create, append, a note without a final newline, and a bad date.
- Tried in the browser pane with a mocked back end: the line lands in today's note and the feed shows it.
- Checks: `cargo test` (19), clippy, rustfmt, Biome, tsc, Vitest (17), `vite build` (first JS 20.2 KB, Journal 1.0 KB).

## Done 2026-12-18, build step 5, chunk 5

- On this day: a card at the top of the Journal links to entries from the same day of the month in earlier months and years ("1 month ago", "1 year ago"; the full date on hover). `onThisDay` in `src/journal/entries.ts`, 1 test.
- Checks: Biome, tsc, Vitest (18), `vite build` (first JS 20.3 KB, Journal 1.1 KB). No Rust change. Not tried in the browser pane.

## Done 2026-12-18, build step 5, chunk 6

- Task index: `src-tauri/src/tasks.rs` finds open checklist items (`- [ ]`, `* [ ]`, `+ [ ]`, `1. [ ]`, any indent, not in code) with line numbers, and reads `📅 YYYY-MM-DD` as a due date (the Obsidian Tasks plugin form). The note index stores them (cache version 4). `NoteIndex::open_tasks` lists them, dated first by date. Command `open_tasks`. 2 tests.
- New open question in FEATURES.md: which due-date form FoxNotes writes for a task.
- Budget kept: 1,000 notes first 215 ms, cached 2.5 ms.
- Checks: `cargo test` (20), clippy, rustfmt, Biome, tsc, Vitest (18). No screen yet.

## Done 2026-12-18, build step 5, chunk 7

- Tasks view (`src/tasks/`, loaded on first use, 0.9 KB): a Tasks button in the sidebar shows every open task grouped Overdue / Today / Upcoming / No date, with its note; click the text to open the note, tick the box to mark it done. `groupTasks` with 1 test.
- `complete_task(path, line, text)` in Rust turns that line's `[ ]` into `[x]`, refused when the line no longer holds the same open task; keeps the note's line endings. `open_tasks` now refreshes the index first so a ticked task disappears. Test covers wrong line, CRLF, already done, and the list afterwards.
- Checks: `cargo test` (21), clippy, rustfmt, Biome, tsc, Vitest (19), `vite build` (first JS 20.5 KB). Not tried in the browser pane.

## Done 2026-12-18, step 5 wrap-up

- Step 5 built on Windows: Today and daily notes (created on the first keystroke), Journal (feed, Write today, Yesterday / Tomorrow, quick-add, On this day), Tasks view with ticking.
- Reminders paused: they need the OS scheduler (so they fire while FoxNotes is closed), toasts only show from an installed build, and the way a task carries its due date and reminder time is an open question. Listed under "Waiting on owner". Week strip and mood chips wait for design time.

## Done 2026-12-18, build step 6, chunk 1

- Themes: `src/theme.ts` holds all four DESIGN.md looks (Nature Fox and Space Fox, dark and light). The chosen look is kept per device in the WebView's local storage and applied before the first paint (no flash); `color-scheme` follows it. 1 test checks every look has the same tokens.
- Settings view (`src/settings/`, loaded on first use, 0.5 KB): a Settings button in the sidebar head; Look lists the four themes with swatches and switches at once.
- Tried in the browser pane with a mocked back end: switching to Space Fox light changes `--bg` and is saved.
- Checks: Biome, tsc, Vitest (19), `vite build` (first JS 21.0 KB). No Rust change.

## Done 2026-12-18, build step 6, chunk 2

- Transitions: pop-ups rise in (160 ms), their backdrop and the Journal / Tasks / Settings views and note title fade in (120–180 ms). Opacity and transform only, and none when the system's reduce-motion setting is on (DESIGN.md Motion). CSS only.
- The first-launch tutorial waits: its steps teach `@` and properties, which are not built yet. Build those first (Properties panel), then the tutorial.
- Checks: Biome, tsc, Vitest (19), `vite build`. Not tried in the browser pane.

## Done 2026-12-18, build step 6, chunk 3

- Welcome screen on first launch (no vault yet): large orange logo, "Your notes, as plain Markdown files in a folder you own", a line saying an Obsidian vault works as it is, and Open vault. Rises in, none with reduce-motion. Tried in the browser pane.
- Auto-finding vaults waits: it would read Obsidian's own vault list, which belongs with the open question on reading Obsidian settings.
- Checks: Biome, tsc, Vitest (19), `vite build` (first JS 21.1 KB).

## Done 2026-12-18, build step 7, chunk 1

- `src-tauri/src/props.rs`: top-level frontmatter properties per note (`key: value`, quotes dropped; `[a, b]` and `- a` lists joined with ", "), kept as display text. Nested maps and multi-line strings are skipped (`shortcut:` comment). 1 test.
- Index: each note keeps its properties (cache VERSION 5, so old caches rebuild once). `note_properties` command (refreshes first), `noteProperties()` in `vault.ts`.
- Checks: `cargo test` (22), clippy, rustfmt, Biome, tsc, Vitest (19). Budget test not rerun.

## Done 2026-12-18, build step 7, chunk 2

- Table view (`src/table/`, loaded on first use, 1.0 KB): a Table button in the sidebar lists every note with its properties as columns (most used first). Click a header to sort, again to reverse; numbers sort as numbers, empty values last. Click a note to open it. `columns` / `sortRows` with 2 tests.
- Tried in the browser pane with mocked properties: sorting by `pages` put 95 before 320.
- Checks: Biome, tsc, Vitest (21), `vite build` (first JS 21.2 KB). No Rust change.

## Done 2026-12-18, build step 7, chunk 3

- Save a table as an Obsidian Bases file: a name field on the Table view writes `{name}.base` at the vault root (one `table` view, `order` = note name + the columns, `sort` = the current sort). `toBase` with 1 test; strings JSON-quoted.
- Rust: the vault path check now also allows `.base` (hidden paths, `..` and other types still refused); `save_base` never overwrites and refuses `/`, `\`, `:` and hidden names. Tested.
- Not yet opened in Obsidian: the `order` / `sort` key shapes are from the Bases docs (`shortcut:` comment in `rows.ts`). `.base` files don't show in the note list yet.
- Checks: `cargo test` (22), clippy, rustfmt, Biome, tsc, Vitest (22), `vite build` (first JS 21.3 KB).

## Done 2026-12-18, build step 7, chunk 4

- `.base` files listed and opened: `list_bases` (storage trait `list_bases`, same walk as notes, hidden folders skipped; tested). The Table view shows "All properties" plus a button per `.base` file; picking one shows its `order` columns and sort.
- `fromBase` reads the first view's `order` and `sort` (also Obsidian's `note.` prefix); filters, formulas and other views ignored (`shortcut:` comment). Test reads back what `toBase` writes plus an Obsidian-style file.
- Tried in the browser pane with a mocked `.base`: columns and DESC sort applied.
- Checks: `cargo test` (22), clippy, rustfmt, Biome, tsc, Vitest (23), `vite build`.

## Done 2026-12-18, build step 7, chunk 5

- Board layout on the Table view: Layout › "Board by <property>" shows one column per value (sorted, "No value" last) with a count, and a card per note that opens it. `groupRows` with 1 test. Tried in the browser pane.
- Not yet: dragging a card to another column (which would rewrite that property in the note), and saving the board in the `.base` file.
- Checks: Biome, tsc, Vitest (24), `vite build` (Table chunk 2.4 KB). No Rust change.

## Done 2026-12-18, build step 7, chunk 6

- Board cards move: drag a card to another column, or pick from its Move menu (the keyboard path). `set_property(path, key, from, to)` rewrites that one frontmatter line, refused when the note's value is no longer `from`.
- `props::set`: changes or adds one top-level property, adds a frontmatter block when missing, keeps CRLF, quotes values YAML would misread, and refuses lists, blocks and multi-line values. Tests for each.
- Tried in the browser pane with a mocked back end: moving "Book A" from reading to done sent the right call and the board showed DONE · 2.
- Checks: `cargo test` (23), clippy, rustfmt, Biome, tsc, Vitest (24), `vite build`.

## Done 2026-12-18, build step 7, chunk 7

- Gallery layout on the Table view: a card per note with its `cover:` image (4:3, cropped), loaded only when the card is shown. `coverPath` reads `[[img.png]]`, `![[img.png|200]]` or a path; a bare name is looked for beside the note; web addresses are ignored so covers stay offline (`shortcut:` comment: no vault-wide lookup yet). 1 test.
- Rust: `read_image` returns raw bytes (`tauri::ipc::Response`); `vault::resolve_with` limits it to image types, and note paths still can't reach images. CSP `img-src` adds `blob:`.
- Tried in the browser pane with a mocked image.
- Checks: `cargo test` (23), clippy, rustfmt, Biome, tsc, Vitest (25), `vite build` (Table chunk 3.0 KB).

## Done 2026-12-18, build step 7, chunk 8

- Calendar layout on the Table view: "Calendar by <property>" for properties whose values are all dates (`YYYY-MM-DD`, time allowed). Month grid, 6 Monday-first weeks, previous / next month, today outlined; notes open on click. `dateColumns` and `monthGrid` with 2 tests. Tried in the browser pane.
- Step 7's four layouts (table, board, gallery, calendar) are built on Windows. Not yet: saving board / gallery / calendar in the `.base` file, filters, editing cells, dragging notes between days.
- Checks: Biome, tsc, Vitest (27), `vite build` (Table chunk 3.6 KB). No Rust change.

## Done 2026-12-18, build step 7, chunk 9

- Saved views keep their layout: gallery is written as Obsidian's own `cards` view; board and calendar stay a `table` view with a `foxnotes-layout: "board:status"` (or `calendar:due`) key, so Obsidian still has a table. Opening a view restores the layout. Layout values are now plain text (`gallery`, `board:<key>`, `calendar:<key>`), so no property name can clash. Round-trip test.
- Open question stays in TECH.md: whether Obsidian keeps unknown view keys (`shortcut:` comment in `rows.ts`).
- Checks: Biome, tsc, Vitest (28), `vite build`. Not tried in the browser pane.

## Done 2026-12-18, build step 8, chunk 1

- Draw screen (`src/drawing/`, loaded on first use, 1.5 KB): a Draw button in the sidebar opens a canvas with pen and eraser, size slider, pressure on/off, undo and clear. Pen pressure sets the width; every coalesced pen point is drawn for smooth lines; finger touches are ignored while the pen is down (palm rejection). `widthAt` and `accepts` with 2 tests.
- Tried in the browser pane with simulated pen and touch events: the pen drew, a touch during the stroke drew nothing, undo cleared it. Found and fixed: synthetic events carry no coalesced points, so the stroke now falls back to the event itself.
- Not saved yet; not tried with a real pen.
- Checks: Biome, tsc, Vitest (30), `vite build`. No Rust change.

## Done 2026-12-18, build step 8, chunk 2

- Save PNG on the Draw screen: the canvas goes to Rust as the raw request body (no JSON), named `Drawing YYYY-MM-DD HHMMSS` in an `x-name` header. `save_png` checks the name (ASCII letters, digits, space, `-`, `_`) and the PNG signature, then `vault::create_png` writes it through a temp file and never overwrites. Notes and PNGs share one atomic writer (`write_file`). Tests in Rust and for `drawingName`.
- Saved at the vault root: Obsidian's attachment-folder setting is in `.obsidian` (open question), so it is not read (`shortcut:` comment).
- Known: ink uses the theme's text colour on a transparent background, so a drawing made in a dark theme is light lines; colour choice comes with the colours chunk.
- Not tried in the real app window (the raw-body IPC can't be mocked in the browser pane).
- Checks: `cargo test` (23), clippy, rustfmt, Biome, tsc, Vitest (31), `vite build`.

## Done 2026-12-18, build step 8, chunk 3

- Ink colours on the Draw screen: "Theme" (the theme's text colour, as before) plus black, white, orange, purple, red, blue, green as fixed values. They are drawing content saved into the PNG, so they stay the same in every theme and in Obsidian (not UI tokens). Toggle buttons with labels. 1 test.
- Checks: Biome, tsc, Vitest (32), `vite build`. Not tried in the browser pane.

## Done 2026-12-18, build step 8, chunk 4

- Layers on the Draw screen: one canvas per layer, stacked; a layer list beside the canvas to pick the active layer, show / hide, and "+ Layer". The eraser only clears its own layer; Undo removes the latest stroke on whichever layer it was drawn; Clear empties the active layer; hidden layers can't be drawn on. Save PNG flattens the visible layers. `newLayer` / `undo` in `layers.ts` with 2 tests.
- Tried in the browser pane: strokes on two layers kept apart, hide hid one, undo removed the latest.
- Checks: Biome, tsc, Vitest (34), `vite build` (Drawing chunk 2.6 KB).

## Done 2026-12-18, build step 8, chunk 5

- Graph data: `NoteIndex::graph` and the `link_graph` command return (from, to) path pairs for links between notes that exist (target matched by path without `.md` or by name, case-insensitive; self-links and missing targets left out). `linkGraph()` in `vault.ts`. Tested.
- PSD export paused: it needs `npm install ag-psd` (TECH.md's choice), the build's first new dependency, so it waits for the owner's OK ("Waiting on owner").
- Checks: `cargo test` (23), clippy, rustfmt, Biome, tsc.

## Done 2026-12-18, build step 8, chunk 6

- Graph screen (sidebar "Graph", lazy-loaded, 1.4 KB gzip): every note a dot, every link a line, laid out once by a simple force layout (`src/graph/layout.ts`, fixed steps, no idle work, 1 test); scroll to zoom, names show from 1.5× zoom, click a dot to open the note. Colours from theme tokens.
- Checks: Biome, tsc, Vitest (35), `vite build`. Not tried in the browser pane.

## Done 2026-12-18, build step 8, chunk 7

- Moodboard file layer: `.canvas` files allowed by `vault::resolve` (so `read_note` / `write_note` work on them), `list_canvases` through the storage trait and a command; `src/moodboard/canvas.ts` parses and writes JSON Canvas 1.0 (tab-indented like Obsidian), keeps every key it does not know, refuses broken files, makes 16-hex ids. 3 tests + Rust test.
- Map paused: it needs `maplibre-gl` and `pmtiles` (TECH.md's choice) and a tile source, so it waits on the owner.
- Checks: `cargo test` (23), clippy, rustfmt, Biome, tsc, Vitest (38).

## Done 2026-12-18, build step 8: packages

- Owner approved the installs: `ag-psd` 34.2.8, `maplibre-gl` 6.22.0, `pmtiles` 4.5.0 (the versions TECH.md names). `npm audit`: 0 vulnerabilities. Nothing imports them yet, so the start bundle is unchanged.

## Done 2026-12-18, build step 8, chunk 8

- PSD export: Save on the Draw screen now writes `Drawing <date>.png` (flattened, for Obsidian) and `Drawing <date>.psd` (every layer, hidden ones marked hidden, with the composite) via `ag-psd`, loaded only on Save (own chunk, ~107 KB gzip). `save_png` became `save_drawing` with an `x-kind` header (`png` / `psd`, each checked by its signature, never overwrites); `create_png` became `create_drawing`. Button renamed "Save".
- Tried in the browser pane: two layers saved as a PNG and an `8BPS` PSD. Not yet opened in Photoshop, Clip Studio or SAI (open question in FEATURES.md).
- Checks: `cargo test` (23), clippy, rustfmt, Biome, tsc, Vitest (38), `vite build`.

## Done 2026-12-18, build step 8, chunk 9

- Moodboard screen (sidebar "Boards", lazy, 2.2 KB gzip): lists `.canvas` boards, creates a new one (name checked, never overwrites an existing board), shows text / file / link / group cards at their JSON Canvas x, y and size (pictures through `Cover`), drag a card or move it with the arrow keys, add text cards; every change saved straight away, unknown keys kept.
- Tried in the browser pane: drag + arrow key moved a card and saved the right x / y, a text card was added, `x-rotate` kept, a duplicate board name refused.
- Checks: Biome, tsc, Vitest (38), `vite build` (start bundle 22.19 KB, budget 50).

## Done 2026-12-18, build step 8, chunk 10

- Moodboard pictures: drop picture files on a board or use "Add pictures". Each is saved at the vault root (PNG, JPEG, GIF, WebP; `save_drawing` now takes those kinds too, each checked by its file signature, never overwrites; a taken name gets " 2", " 3"…), then added as a file card up to 300 px wide. `pictureName` (plain-ASCII names) in `canvas.ts` with a test; Rust test extended.
- Tried in the browser pane: a dropped 600×200 PNG became "Sky 2.png" (the first name was taken) at 300×100; a dropped `.md` was refused.
- Checks: `cargo test` (23), clippy, rustfmt, Biome, tsc, Vitest (39), `vite build`.

## Done 2026-12-28, build step 8, chunk 11

- Moodboard cards scale and rotate. The toolbar has Smaller, Larger, Rotate −15°, Rotate +15° and Reset rotation for the selected card; keys `-` `+` `=` resize and `[` `]` rotate. Group cards resize only. The angle is the `foxnotes-rotation` key; `scale`, `rotate` and `bounds` are in `canvas.ts` with tests.
- Tried in the browser pane on an in-memory board: select, resize, rotate, reset, keys, and dragging another card while one is rotated. Not tried in the real app window.
- Checks: Biome, tsc, Vitest (44), `vite build`.

## Done 2026-12-28, build step 8, chunk 12

- Colour swatches from the pictures on a board: "Colours from pictures" reads each picture (shrunk to 64x64), shows up to 5 main colours under the board, and a click adds one as a text card with the hex code and `color`. `src/moodboard/swatches.ts` has the tests.
- Tried in the browser pane with drawn pictures: swatches, adding a card, a missing picture, an empty board and switching boards while reading. Not tried with photos or in the real app window.
- Checks: Biome, tsc, Vitest (51), `vite build`.

## Done 2026-12-28, build step 8, chunk 13

- Moodboard cards can link to notes: type a note's name or path in "Note card" and press "Add note". The card shows "Link · note" and the name; double-click or Enter opens the note, and a card whose note is gone says "Note not found". It is a JSON Canvas `file` node. `src/moodboard/notes.ts` has the name matching and tests.
- Tried in the browser pane on an in-memory board: adding by path and by name, unknown and shared names, click, double-click, Enter, drag and a missing note. Not tried in the real app window.
- Checks: Biome, tsc, Vitest (54), `vite build`.

## Done 2026-12-28, build step 8, chunk 14

- Moodboard group frames: "Add group" frames the selected card (or starts an empty frame), and "Group name" renames it. Dragging or arrow keys on a group move everything inside it.
- `inside` in `src/moodboard/canvas.ts` picks the contents, with tests. Groups are drawn behind cards.
- Tried in the browser pane on an in-memory board: dragging and arrow keys with contents, a card moved alone, naming, clearing a name, and a group inside a group. Not tried in the real app window.
- Checks: Biome, tsc, Vitest (57), `vite build`.

## Done 2026-12-28, build step 8, chunk 15

- Renaming a note also updates the moodboard cards that point at it. The sheet counts them ("Update 3 links in 2 notes and boards?") and lists the boards; Undo restores them. Cards are matched by full path, ignoring case, so a note with the same name in another folder is not touched.
- `repoint` in `src-tauri/src/canvas.rs` changes only the card's path; every other byte of the board stays the same. A board that is empty, broken or unreadable is left alone and does not stop the rename.
- Known gap: `[[links]]` typed inside text cards are not updated by a rename.
- Not tried in the real app window.
- Checks: cargo test (28), clippy, fmt, Biome, tsc, Vitest (57), `vite build`.

## Done 2026-12-28, build step 8, chunk 16

- Cards can be deleted from a moodboard: "Delete card", or Delete / Backspace on a card. "Undo delete" brings back the last one, until the board is opened again. Deleting a group removes only its frame. Only the board file changes; pictures and notes are left alone.
- `removeNode` and `restoreNode` in `src/moodboard/canvas.ts` take out and put back a card with its lines, with tests.
- Tried in the browser pane on an in-memory board: delete and undo by mouse and keyboard, a group, a failed save, and switching boards. Not tried in the real app window.
- Checks: Biome, Vitest (61), `npm run build`.

## Done 2026-12-28, build step 8, chunk 17

- Fixed: a rename that only changes the case of a letter like š (šuo to Šuo) was refused, and backlinks and rename missed links whose case differed in such letters (`[[šuo]]` for `Šuo.md`). `same_name` in `links.rs` now compares names in every alphabet.
- `is_taken` in `vault.rs` asks the disk whether two names are the same file, so a rename never replaces another note.
- Checks: cargo test (29), clippy, fmt, Biome. Not tried in the real app window.

## Done 2026-12-28, build step 8, chunk 18

- Quick capture: Ctrl Shift N or the sidebar's "Capture" button opens a small window (`src/capture/Capture.tsx`, lazy). Ctrl Enter adds the text to `inbox/YYYY-MM-DD capture.md`; Cancel or Esc keeps it as a draft until the app closes.
- `capture_note` creates the `inbox` folder (or uses `Inbox`) and keeps what the note already holds, with its line endings. If that note is open, its typing is saved first and it is reloaded after.
- The sidebar buttons now wrap onto a second line when they don't fit.
- Checks: cargo test, clippy, fmt, Biome, Vitest, `npm run build`, and a browser test with a simulated vault (draft, failed save, double press, open capture note, Esc). Not tried in the real app window.

## Done 2026-12-28, build step 8, chunk 19

- Win+Alt+N opens quick capture from any program while FoxNotes is running: `register_capture_shortcut` in `lib.rs` brings the window forward and sends `quick-capture`; `App.tsx` opens the window if a vault is open. If another program has the key, FoxNotes starts normally without it, and the capture window shows no Win / Alt / N labels.
- "Paste clipboard" in the capture window puts the clipboard's text at the cursor (`read_clipboard` in `commands.rs`). The clipboard is read only when the button is pressed.
- When capture closes over another pop-up that opened underneath, such as the rename sheet, the focus goes to that pop-up.
- Checks: cargo test, clippy, fmt, Biome, Vitest, `npm run build`, and a browser test with a simulated vault (paste, empty and failed clipboard, capture over the switcher and the rename sheet, no vault open). A test copy of the app on Windows 11 started and held Win+Alt+N, and also started when another program had the key. Not tried: pressing the shortcut for real, and the real clipboard.

## Done 2026-12-28, build step 8, chunk 20

- "Screenshot" in the capture window (Windows only): FoxNotes minimises, opens Windows' own snipping tool and waits for the picture (`src-tauri/src/snip.rs`). The snip is saved at the vault root as `Screenshot YYYY-MM-DD HHMMSS.png` and linked on its own line in the text.
- The wait ends with a new picture, about 1.5 seconds after the snipping tool closes or you go back to FoxNotes, or after a minute. FoxNotes always comes back to the front. It checks the clipboard five times a second, only during a snip.
- "Paste clipboard" also takes a copied picture when there is no text, saved as `Pasted image YYYY-MM-DD HHMMSS.png`.
- If the capture window is closed before the picture arrives, its link goes into the draft.
- Checks: cargo test, clippy, fmt, Biome, Vitest, `npm run build`, and a browser test with a simulated snip (taken, cancelled, failed, window closed meanwhile). Not tried with a real snip, a real clipboard picture or in the app window.

## Done 2026-12-28, build step 8, chunk 21

- Web clipper for Windows without a browser extension: a "Clip to FoxNotes" bookmark opens a `foxnotes://clip` link with the page's address, title and selected text, and FoxNotes adds them to the capture window. Nothing is saved until you press Save.
- Any website can open such a link, so `src-tauri/src/clip.rs` checks it: only http and https pages, limited lengths, no control characters. Anything else is ignored.
- A clip goes after a draft, never over it. It waits in Rust until a vault is open, and one that arrives during a save is added after that save.
- Settings has a "Web clipper" section: "Turn on" registers the link with Windows (the app never does so at start, but Tauri's installer does, so an installed FoxNotes shows it as on already), then "Copy bookmark code" and three steps. The bookmark shortens a long selection so the link stays under the browsers' limit.
- A second start of FoxNotes now only brings the running window forward.
- Checks: cargo test, clippy, fmt, Biome, Vitest, `npm run build`, and a browser test with a simulated vault (clip at start, no vault, open draft, closed window, during a good and a failed save, during a screenshot, Turn on). A test copy of the app on Windows 11: a second start with a clip link ends by itself and the first keeps running. Not tried with a real browser.

## Done 2026-12-28, build step 8, chunk 22

- Export as a zip (Windows): Settings has a "Your notes" section with "Export". The window offers the whole vault or one folder, Windows asks where to save, and `src-tauri/src/export.rs` writes the zip.
- The zip holds every visible file and folder under its path in the vault. Hidden ones (`.obsidian/`, `.trash/`, `.git/`) are never read. Links to other folders are not followed; the window says how many were skipped.
- A zip is complete or it isn't there: a file or folder that can't be read stops the export with an error naming it. FoxNotes writes a hidden temp file first and swaps it in at the end, so an older zip stays as it was.
- The zip can be saved inside the vault: it never holds itself, its temp file or the older zip it replaces.
- Closing FoxNotes during an export leaves no zip, but its hidden temp file (`.<name>.zip.foxnotes.tmp`) stays until the next export with the same name.
- Checks: cargo test, clippy, fmt, Biome, Vitest, `npm run build`, a one-off test with a 4.4 GB file, a small zip opened with Windows and Python (same names and bytes), and a browser test with a simulated vault (vault, folder, no folders, cancelled, failed, done, Esc while exporting). Not tried in the real app window or with the real save dialog.

## Done 2026-12-28, build step 8, chunk 23

- Export as HTML (Windows): the Export window has two formats, "Zip of Markdown" and "HTML". HTML gives one zip with a page per note, every other file as it is, and an `index.html` that lists all pages by folder. It works offline after unpacking.
- `src-tauri/src/html.rs` makes the pages with `pulldown-cmark`. `export.rs` finds the files for both formats, so an HTML export is also complete or not there. A note that isn't valid UTF-8 stops it.
- Links and embeds lead to the right page, heading, picture or file. One that leads to a missing note, or out of the exported folder, is plain text with a dashed line.
- When a page's name is taken by a real file, the page gets another one (`a 2.html`). A vault with its own `index.html` at the top keeps it, and the list of pages is then `index 2.html`.
- Notes can hold text from websites, so raw HTML shows as text, apart from a few harmless tags without attributes. Only http, https, mailto and exported files can be linked to, and every page forbids scripts, frames and forms.
- Comments (`%%like this%%` and `<!-- -->`) are left out of the pages completely, as Obsidian hides them. A `%%` without an end hides the rest of the note. In code they stay. Known gaps: a `# remark` after a property value still shows, and so does a `<!--` in the middle of a paragraph that is never closed or has an empty line before its `-->`.
- Left as text: maths, block references (`^id`; a link to one opens the page at the top), tags and bare web addresses. Properties are shown in a table, except nested ones and blocks of text.
- Checks: cargo test, clippy, fmt, Biome, Vitest, `npm run build`, and a small exported vault opened from disk in Chrome and Firefox (odd file names, picture, callout, script attempts). Not tried in the real app window or with the real save dialog.

## Done 2026-12-28, build step 8, chunk 24

- Import (Windows): the Settings button and window are now called "Export and import". A second column has "Markdown folder" and "Text files". Windows asks what to import, and `src-tauri/src/import.rs` copies it. The originals are only read.
- A folder goes into a new folder at the top of the vault, with everything visible in it: all file types, empty folders and modified times. When the name is taken, it gets a number (`Recipes 2`). Hidden entries (`.obsidian/`, `.git/`) are never read. Links are not followed, and the window says how many were skipped.
- Each `.txt` becomes a note in the inbox, with a number when the name is taken. UTF-8, UTF-16 and the PC's own older encoding are read. The text itself is not changed.
- Nothing in the vault is replaced, and a failed import leaves nothing visible: files are written under a hidden name first and renamed at the end. A crash halfway can leave a hidden `.foxnotes-import-1.tmp` in the vault, which can be deleted.
- Refused: the vault itself, a folder inside it or around it, a whole drive, a hidden folder, and a folder without visible files. A `.md` file that isn't valid UTF-8 was refused too; since chunk 25 it is copied as it is.
- The file watcher doesn't report a folder that is renamed into place, so the app refreshes the note list, tags and backlinks itself after an import. The open note isn't touched.
- Only one export or import runs at a time.
- Checks: cargo test, clippy, fmt, Biome, Vitest, `npm run build`, a real folder and text files imported into a small test vault (copies identical, originals and vault unchanged), and a browser test with a simulated vault (cancelled, failed, done, Esc while importing, narrow window). Not tried in the real app window or with the real dialogs.

## Done 2026-12-28, build step 8, chunk 25

- Fix: one note that couldn't be read (not saved as UTF-8, or locked by another program) left the whole note list empty. It now stays in the list, the rest load as usual, and it is read again on every refresh until it works. A locked note keeps the links, tags and tasks from its last good read.
- A subfolder that can't be read is skipped. The vault folder itself still gives an error.
- Opening a note that isn't UTF-8 says how to fix it in Notepad. FoxNotes never writes over it, also not when another program saves it that way while the note is open: saving then shows the same message and what was typed stays on screen.
- Fix: when a note couldn't be saved, opening another note dropped what was typed. Now the note stays open with the error.
- A rename now reads every linking note before it changes anything. If one can't be read, the rename is refused and names that note.
- The folder import now copies a `.md` that isn't UTF-8 as it is.
- Known gap: links inside a note that could never be read aren't known, so a rename doesn't update them.
- Checks: cargo test, clippy, fmt, Biome, Vitest, `npm run build`, and a browser test of a note that can't be saved. Not tried in the real app window.

## Done 2026-12-28, build step 8, chunk 26

- Import a Notion export (Windows): a third button, "Notion export", at the top of "Import from". It takes the zip Notion makes with "Markdown & CSV", also a large one that holds more zips, and unpacks it into a new folder `Notion import` (`src-tauri/src/notion.rs`). The zip is only read, nothing in the vault is replaced, and a failed import leaves nothing visible.
- Converted: Notion's ids are taken off file and folder names, and names that then clash get a number. Links between pages become wikilinks, and links to pictures and files get their new path. The properties of database rows become frontmatter, with dates, tags and links to other rows. `<aside>` boxes become callouts.
- Not converted, so it stays as Notion wrote it: links to pages that aren't in the export, property lines where any line isn't clear, dates in another form, nested `<aside>` boxes, links inside HTML, and database views (a database stays a `.csv` file). A checkbox stays the text `Yes` or `No`. Pages that aren't UTF-8 or are over 64 MB are copied unchanged.
- Refused: a zip with paths that lead out of it, one with a password, a damaged one, more than 200,000 files or 20 GB, and an export of another kind. Hidden files and links in the zip are skipped. A page whose title starts with a dot (`.NET`) is kept, without the dot.
- Fix: FoxNotes read a wikilink with shown text inside a table (`[[Name\|Text]]`, the way Obsidian writes it) as a link to `Name\`. Now it is followed, counted as a backlink and updated by a rename.
- Known gap: when two notes have the same name, the import links to the full path. Obsidian opens the right one, but FoxNotes looks only at the name and can open the other.
- Checks: cargo test, clippy, fmt, Biome, Vitest and `npm run build`, with zips made in the tests. No real Notion export has been tried, and neither has the button in the real app window.

## Done 2026-12-28, build step 8, chunk 27

- Export the open note as a PDF (Windows): when a note is open, the export window starts with a new choice, "This note", and the format "PDF". Folder and vault exports are unchanged. Opening Settings closes the note, so the app now remembers which one it was.
- `src-tauri/src/html.rs` makes the page: A4, black on white, no "All notes" link. Links to other notes become plain text, web links stay clickable, web pictures become links, and `<details>` are unfolded. Headings stay with their text, and pictures, code blocks and table rows aren't cut in two when they fit on a page.
- `src-tauri/src/pdf.rs` prints it in a hidden window with WebView2's `PrintToPdf`. That window has scripts off, no network, and gets only the page and its own pictures. It stops after 60 seconds.
- An older PDF is replaced only by a complete new one. A file that isn't a PDF is never replaced, and a picture that can't be read stops the export.
- Fix: Tauri lets every window of the app call the app's own commands, also without a capability. Now only the main window can (`from_main_only` in `src-tauri/src/lib.rs`).
- Known gap: in tables with 7 or more columns, words can break in the middle so the table fits the page.
- Checks: cargo test, clippy, fmt, Biome, Vitest and `npm run build`. A 12-page test note was printed through the real code and looked at page by page, and a local test server saw no requests. The window was tried in a browser with a stand-in for Rust. The save dialog and the whole path in the real app window were not tried.

## Done 2026-12-28, build step 8, chunk 28

- Calendar screen (Windows): "Calendar" in the sidebar, after "Journal". A month with a dot on days that have a daily note, the first event of each day and "+2 more". The panel beside it has the day's journal entry, or "Write about this day", and the day's events. Arrow keys move between days.
- Events come from calendar files (`.ics`) you add there. FoxNotes only reads them. The list of files is kept on this PC, and "Remove" only takes a file off that list.
- `src-tauri/src/ics.rs` reads the files: all-day events and ones over several days, repeating events with their moved and cancelled days, and time zones with daylight saving, also by the names Outlook uses. A broken event is left out and counted, and the others still show.
- `src-tauri/src/calendars.rs` keeps what was read and reads a file again only after it changed. A missing file stays in the list and says so.
- New crate: `rrule` for repeats. The program grew by 2.5 MB, from 5.0 to 7.5 MB.
- Found out: Windows does let FoxNotes read its own calendar, but that calendar is empty since the Mail and Calendar app was retired.
- Limits: files up to 20 MB, 2,000 repeats of one event and 5,000 events a month, and 3 seconds for the repeats. The screen says so when events are left out.
- Checks: cargo test, clippy, fmt, Biome, Vitest and `npm run build`. 4,000 made-up repeat rules in 7 time zones gave the same times as a second, separate calculation. The screen was tried in a browser with a stand-in for Rust. The file dialog and a calendar exported from a real app were not tried.

## Done 2026-12-28, build step 8, chunk 29

- "Meeting note" (Windows): press an event in the Calendar's day panel, then "Meeting note". FoxNotes makes a note named after the event and its day, with the title, times and calendar as properties, and opens it ready to type. If the event already has a note, the panel shows a link to it instead.
- A note belongs to an event when its `event` and `start` properties are the same, so it is found again after you rename or move it. Pressing twice doesn't make two notes, and no file is ever overwritten.
- Titles come from a file somebody else made, so they are cleaned first and can't add properties of their own. `src-tauri/src/meeting.rs` does this. `src-tauri/src/safe.rs` has the rules for file names and property values, which the Notion import uses too.
- The day panel also lists the notes "Created this day" (from a `created` property, which FoxNotes doesn't write yet) and "Last edited this day", 20 of each at most.
- In narrow windows a day now shows "+3" instead of a cut-off "+3 more".
- Checks: cargo test, clippy, fmt, Biome, Vitest and `npm run build`. The screen was tried in a browser with a stand-in for Rust. The whole path in the real app window was not tried.

## Done 2026-12-28, build step 3, note dates

- FoxNotes now writes `created` and `updated` in a note's properties, in the same save as the change. A new note gets both. An edited note gets only `updated`; a missing `created` is not guessed. The rule is in one place, `src-tauri/src/dates.rs`.
- Dated: typing, New note, daily notes, quick-add, capture and clips, meeting notes, imported `.txt` files, ticked tasks, and properties changed from the board or table. Not dated: Undo of a delete or rename, links updated by a rename, imported folders and Notion exports, `.base` and `.canvas` files.
- When it isn't clear that a note starts with properties, or that a value is a date, nothing is changed.
- After a save the editor shows the new date without moving the cursor and outside Undo (`src/editor/disk.ts`). It waits while you type, compose a word or have the cursor in the properties. If you type over or delete a date yourself, that note's dates are left alone until you open it again.
- The properties at the top of a note are folded to one row, "Properties · 3" (`src/editor/properties.ts`). While folded, the cursor, Select all and Backspace stay out of them.
- Settings has the switch "Record dates in notes", on by default, kept on this PC.
- Search lists the lines that only hold a note's own date last, so they don't push out other results. Properties after a byte order mark are now read too.
- Typing and undoing no longer rewrites a note.
- Checks: cargo test (163), clippy, fmt, Biome, Vitest (142) and `npm run build` (editor chunk 102.7 KB gzip). The editor was tried in a browser with a stand-in for Rust. The real app window was not tried.
- Fix: "Couldn't save" goes away once the note is saved after all.
- Follow-up: a note keeps its line endings when you type in it (`endings_of` in `commands.rs`). Before, Windows ones (CRLF) all became plain (LF), so sync tools saw the whole note as changed. A note with both kinds gets the kind most of its lines have; new notes get plain ones.

## Done 2026-12-29, build step 3, dates under the title

- Under a note's title: "Created 16 Dec · Edited 2h ago". It opens Note info: full dates, words, links, linked from and the file's path. Escape or a second press closes it.
- The note's own properties come first (`note_dates`, rule in `src-tauri/src/dates.rs`). Without them, or when the file changed later, the file's times are shown with "about". Nothing is written.
- No timer: the dates are read when a note opens, after a save and after a change on disk; "ago" also moves when the window gets focus.
- Fixes: opening a second note while the first was still opening could leave the first one's title above the second one's text. Months get their English short name where the system's language has only a number (Lithuanian).
- Checks: cargo test (168), clippy, fmt, Biome, Vitest (153) and `npm run build`. Tried in a browser with a stand-in for Rust. The real app window was not tried.

## Done 2026-12-29, build step 3, date settings

- Settings › Dates has two fields, "Created" and "Last edited", for the names of the properties FoxNotes adds. The usual ones are `created` and `updated`. A name that can't be used is refused with the reason, and the old one stays (`Names` in `src-tauri/src/dates.rs`).
- A chosen name counts first when reading, refreshing, searching and in the Calendar's "Created this day". The other common names stay known, so no note gets a second date. The Calendar now knows them too.
- "Add dates to old notes" (`src-tauri/src/old_dates.rs`) counts first: both dates, only one of them, already there, or left alone, with some names. Then it adds the missing dates from the files' times. The files' modified times stay as they were. Notes in a `templates` folder get none, because new notes would copy them.
- Each note is read again right before it is written. A note that is unclear, read-only, not UTF-8 or locked is left alone, and the rest go on.
- Undo works after a restart and after a crash halfway. The record is in the app's local data folder, without note text, and each line is on the disk before its note changes. A note that changed since is left as it is. A damaged record is never used.
- It runs in the background: typing can be saved in between, and the note list is read again once at the end.
- Fix: the round "+" button no longer covers the file name in a narrow window, and is round again. "Settings" moved from the top of the sidebar to its bottom row, beside the vault name, because the top had no room for it.
- Known: after a custom name is changed to another one, notes that used the first custom name can get a second date. A second "Add dates" replaces the record for Undo.
- Checks: cargo test (182), clippy, fmt, Biome, Vitest (159) and `npm run build`. Settings was tried in a browser with a stand-in for Rust. The real app window was not tried.

## Done 2026-12-29, build step 3, note list by date

- "Sort" at the top of the note list: Name (as before), Last edited or Created. The choice is kept on this device.
- The date orders put the newest first under "Today", "Yesterday", "Last 7 days" (2 to 6 days ago), one heading per month, and "No date". A date more than a day ahead is above "Today".
- The dates are the ones the line under the title shows: one rule in `src-tauri/src/dates.rs`, fed by the index (cache version 7). No note is read for it, and the files' creation times come with the folder listing.
- The list is asked for again when it is read again, which the file watcher also does after a save. The focus and the scroll position stay.
- For 5,000 notes the dates take about 40 ms (release build).
- Checks: cargo test (184), clippy, fmt, Biome, Vitest (165) and `npm run build`. The list was tried in a browser with a stand-in for Rust. The real app window was not tried.

## Done 2026-12-29, build step 8, reopen drawings

- The Draw screen has "New" and "Open". Open lists the vault's `.psd` files, the last changed first, 24 at a time, with the PNG beside each as its picture. Escape or "Back" returns to the drawing.
- Each top-level layer of the PSD becomes a layer: name, visibility, opacity, blend mode, and its pixels under the new strokes. Clear also clears those pixels, and Undo brings them back. A file without such layers opens as one picture.
- A drawing keeps its shape and pixels when the window changes, and the pen draws where it points (`toDrawing`). Before, a resized window put the ink in the wrong place.
- Save replaces the same two files, the PSD first. It does so only for a drawing with FoxNotes' own name, with nothing in it that FoxNotes can't write (`src/drawing/psd.ts`, an allow-list over what `ag-psd` reads and over the file's own parts), and unchanged since it was opened. Rust checks the name, the file and its size and time again (`replace_drawing`). Otherwise Save makes a new drawing, and the screen says so when the file opens.
- When another program changed the file, nothing is written and "Save a copy" appears. When only the PNG fails, Save can be tried again.
- New, or opening another drawing, asks about unsaved changes first.
- Refused: a PSD over 200 MB, over 8192 pixels on a side, or needing over 1 GB for its layers.
- The Draw and Graph screens fit the window; they were 80 px too tall.
- Known: most files from other programs are saved as a copy, because those programs add their own data.
- Checks: cargo test (186), clippy, fmt, Biome, Vitest (176) and `npm run build`. The screen was tried in a browser with a stand-in for Rust. The real app window, a real pen and files from Photoshop or Clip Studio were not tried.

## Done 2026-12-29, build step 8, layer controls

- An unsaved drawing survives leaving the Draw screen. It stays there, hidden, with its undo history, and the "Draw" button shows a dot ("Draw, unsaved drawing"). With nothing unsaved the screen is unloaded as before.
- Closing the window with an unsaved drawing shows the Draw screen with "This drawing has unsaved changes." Save closes after a successful save, Discard closes, Cancel stays. The open note is saved first, as before. No new window permission was needed.
- When another vault is opened, a kept drawing no longer belongs to its old file: Save makes a new drawing in the open vault.
- Layer controls for the active layer: Up, Down, Lock, opacity and blend mode. They count as unsaved changes and are not part of Undo.
- A locked layer refuses strokes and Clear. When the latest change is on a locked layer, Undo changes nothing and says why. The "Pressure" switch reaches a locked layer only once it is unlocked.
- The lock is the PSD's own "Lock all". A file where only a part of a layer is locked (position, pixels or transparency) is saved as a copy.
- Fixed: opening Draw from Graph or Boards showed both screens. Strokes drawn while a save ran were lost when New or another drawing waited for that save; now the question comes again.
- Checks: Biome, Vitest (180) and `npm run build`. The screen was tried in a browser with a stand-in for Rust. The real app window, a real pen and the lock in Photoshop or Clip Studio were not tried.

## Done 2026-12-29, build step 1, first Android build

- The Android toolchain works on the PC Umbra: the three variables, the four Rust targets and Developer Mode are set. Its Java 25 works with the project's Gradle 9.9.
- The Android project is in `src-tauri/gen/android` (made by `tauri android init`), with FoxNotes' placeholder icon instead of Tauri's.
- `npx tauri android build --debug --apk --target aarch64` made an APK of about 150 MB; most of that is debug information.
- Not tried: starting it on a phone. It can't open a vault yet, because the Android storage (SAF) isn't written.

## Next launch: build plan, in order








































Each milestone ends with the app running on the Windows PC and an Android phone, inside the performance budget. Move features to **Built** in FEATURES.md as they land.

1. **Fresh project on the current stack.** Chunks 1–3 (front end, Tauri shell, ported vault code) are done. The Android toolchain and a first Android build are done. Left for step 1: running on the phone, which waits on the owner. The build moves on to step 2 meanwhile.
   - Re-create the scaffold on Tauri 2.13, Solid 2, Vite 8, TypeScript 7 and Biome.
   - Set up separate desktop and mobile capability files, `removeUnusedCommands`, a hidden-until-painted window, and the release profile.
   - Bring over the hardened vault code (path rules, atomic save, tests) and `markdown-lite.ts` from the old local scaffold.
   - Set up the Android toolchain (SDK 36, NDK) and run on the phone.
2. **Vault core.** Chunks 1 (the `VaultStorage` trait and `FsVault`) and 2 (the cached note index) are done. Chunk 3 (the desktop file watcher) is done too. Desktop part done (chunks 1–5: storage, index, watcher, commands, change events). Left for Android: the SAF backend, its speed test and re-check on resume ("Waiting on owner"). Re-check on resume and the SAF backend wait on the Android setup. The SAF speed test waits on the Android setup ("Waiting on owner").
   - The `VaultStorage` trait: `std::fs` on Windows, the Storage Access Framework on Android.
   - First measure SAF listing speed on a 2,000-note vault and choose between the community plugin and our own Kotlin plugin.
   - Then the cached note index, the file watcher on desktop, and re-check on resume on Android.
3. **Editor loop.** Done on Windows: open and reopen a vault, edit with autosave, new note, reload on outside change, rename, and the designed main screen. Next: step 4, find and navigate.
   - Note list, open, edit and autosave, and conflict detection before every save.
   - `created` / `updated` dates written automatically: done on Windows, with the switch, the names and dates for old notes in Settings, and the note list sorted by them. Note dates are finished on Windows.
   - Follow wikilinks; links made by selecting words with Ctrl K.
   - Theme tokens from DESIGN.md (Nature Fox dark first).
4. **Find and navigate.** Done: quick switcher, link index, follow links, backlinks count, search, delete with undo. Rename updates links (no sheet or Undo yet). Done: quick switcher, search, tags view, backlinks count, follow links, rename with link updates (sheet and Undo), delete with undo. Markdown links in rename wait for the link-format setting. Next: step 5. Quick switcher, search, tags, backlinks, rename with link updates, delete with undo.
5. **Daily notes and Journal**, then Today, tasks and reminders (inexact alarms on Android). Chunks 1 (Today) and 2 (Journal feed) are done. Yesterday / Tomorrow done. Journal: feed, Write today, Yesterday / Tomorrow, quick-add and On this day are done; week strip and mood wait. Built on Windows apart from reminders, which wait on the owner (see "Waiting on owner"). Next: step 6.
6. **First-launch tutorial**, onboarding, settings, launch animation and transitions. Chunks 1 (Settings with the theme switch), 2 (transitions) and 3 (welcome screen) are done. The tutorial waits for `@` and properties. Next: step 7.
7. **Views**: `.base` table, then board (kanban), gallery and calendar. Chunks 1 (properties indexed), 2 (Table view), 3 (save as `.base`) and 4 (open `.base` views) are done. Chunks 1–9 are done on Windows: properties, table, `.base` save and open, board with moving cards, gallery, calendar, and layouts kept in `.base`. Left for later: filters, editing cells, dragging notes between calendar days. Next: step 8.
8. **Heavier features**, each lazy-loaded:
   - drawing and PSD. Chunks 1 (Draw screen), 2 (Save PNG), 3 (ink colours) and 4 (layers) are done. Chunk 8 (PSD export) is done. Opening a saved drawing again, and saving it back, is done. Layer controls (lock, order, opacity, blend mode) and keeping an unsaved drawing are done. Later: more tools, effects per layer, and drawings inside notes.
   - moodboard. Chunk 7 (file layer: `.canvas` read/write/list, `canvas.ts`) is done. Chunk 9 (Moodboard screen: boards, new board, cards, drag / arrow keys, text cards) is done. Chunk 10 (pictures: drop or pick) is done. Chunk 11 (scale and rotate, ±15°, reset) is done. Chunk 12 (colour swatches from pictures) is done. Chunk 13 (link cards to notes) is done. Chunk 14 (making, moving and naming groups) is done. Chunk 15 (renaming a note updates its board cards) is done. Chunk 16 (deleting cards, with Undo) is done. Chunk 17 (renames and backlinks ignore case in every alphabet) is done.
   - graph. Chunks 5 (graph data) and 6 (Graph screen: whole vault, zoom, click to open) are done. Later: local depth around one note, filters, pan.
   - map (`maplibre-gl` + `pmtiles` installed): build it reading a local PMTiles file; the tile source question is in "Waiting on owner".
   - capture and share. Chunks 18 (capture window), 19 (Win+Alt+N from any program, "Paste clipboard"), 20 (screenshot to note, pasted pictures) and 21 (web clipper) are done. The Windows part of capture is finished.
   - widgets: only for Android, so they wait for the Android setup ("Waiting on owner").
   - locked and encrypted notes: wait for the owner's decision on the key ("Waiting on owner").
   - export and import. Chunks 22 (zip of the vault or a folder), 23 (HTML pages), 24 (import a Markdown folder and text files), 25 (unreadable notes), 26 (import a Notion export) and 27 (the open note as a PDF) are done.
   - device calendar. Chunks 28 (Calendar screen with events from `.ics` files) and 29 ("Meeting note" and the notes of the day) are done on Windows. The phone's own calendar waits for the Android setup ("Waiting on owner"). Note dates are finished on Windows.
9. **Web build and release.** Signed NSIS installer, Play Store AAB, updater.

Still open before step 2: how notes sync between devices, and where the encryption key lives (FEATURES.md open questions). Neither blocks steps 1–4.

## Waiting on owner

- Locked notes (step 8): decide where the encryption key is kept and what happens when it is lost, and whether locked notes should be encrypted or only hidden behind Windows Hello.
- Note dates: try them on a copy of a real vault first. Edit some old notes, make a new one and a daily note, tick a task, then look at the properties in Obsidian. Switch "Record dates in notes" off in Settings and check that nothing is written.
- Dates for old notes: on a copy of a real vault, go to Settings, press "Add dates to old notes" and look at the counts. Add them, check some notes in Obsidian, change one note, then press "Undo". Only the changed note should keep its dates.
- Export: export a vault from Settings and open the zip. Then export it as HTML, unzip it and open `index.html`.
- PDF: open a note with a picture, a table and some code, go to Settings, press "Export and import", then Export with "This note" chosen. Open the PDF and check how it looks.
- Import: in Settings, press "Export and import". Import a folder with some notes, then a `.txt` file, and look for them in the note list.
- Notion import: in Notion, export some pages and a database as "Markdown & CSV", then import the zip with "Notion export". Check the names, links, pictures and properties, and open the folder in Obsidian too.
- Calendar: export a calendar from Google Calendar or Outlook as an `.ics` file, open Calendar and press "Add calendar file". Check the times, a repeating event and one you moved. Also press an event and try "Meeting note", then look at the note in Obsidian.
- Calendar: may FoxNotes fetch a calendar from its web address, so you don't have to export it again? It would be the app's first own use of the internet (FEATURES.md open question).
- Quick capture: with FoxNotes running, press Win+Alt+N from another program, and try "Paste clipboard" in the capture window.
- Screenshot: press "Screenshot" in the capture window twice, once taking a snip and once pressing Esc. FoxNotes should come back both times.
- Web clipper: press "Turn on" in Settings, add the bookmark to your browser, select some text on a page and clip it, once with FoxNotes open and once with it closed.
- Moodboard rotation: open a board with a rotated card in Obsidian, move a card there, and check that `foxnotes-rotation` is still in the file.
- Map view (step 8): where map tiles come from: a PMTiles file you download into the vault (works offline; the default the build will use), or an online tile service (and its terms)?
- Reminders (step 5): decide how a task carries its due date and reminder time (FEATURES.md open question). Then they need the Windows scheduled-toast API (fires while FoxNotes is closed) and an installed build to test; Android uses inexact alarms.
- Connect the Android phone (USB debugging), and decide the Android signing key (owner-only).
- Confirm the app identifier `app.foxnotes.notes` (in `src-tauri/tauri.conf.json`) before the first Android release; it becomes the Android package name and cannot change afterwards.

## Design work, any time

- Phone and tablet screens still missing: table view, focus mode, split view, code/maths/table editing, import, property types, note icons.
- Light-theme versions of the screens.
- Connect the new tutorial, Journal and dates screens to the existing sidebars, Settings and onboarding.
- Map tile source: PMTiles files (TECH.md).
- Palm rejection and speed-based pressure are settled while building drawing.

## Checking the canvas layout

Download the canvas artboards and its runtime (`artifact-type/dc-runtime.js`, saved as `support.js`) into one folder, then run:

```sh
sh tools/canvas-check/run.sh <that folder>
```

It needs Chrome and Git Bash. Known, intended flags: literal `{{date}}`/`{{title}}` text in the template screens, an ellipsis in the calendar view, and a footnote under the edge of the scrolling reading view.
