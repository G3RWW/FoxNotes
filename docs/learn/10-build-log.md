# 10. Build log

**What you'll learn:** what has been built so far and the one new idea each step teaches. This chapter grows: Claude adds a short entry after each build chunk.

## How entries work

After each chunk of the app is built and merged, a short lesson is added here. Each entry has:

- **What was built:** one or two lines.
- **Files:** which files were added or changed.
- **The one new idea:** a single concept the chunk teaches.
- **Look at this file:** a pointer to the best file to open and read.

Newest entries go at the bottom. Read from the top to follow the app being made step by step.

## Step 0: planning

**What was built:** nothing runs yet. Four planning documents exist, plus a design canvas of screens.

**Files:**

- [`TECH.md`](../../TECH.md): the stack, versions, performance budget, architecture rules, and APIs to avoid. Researched on 2026-12-17.
- [`FEATURES.md`](../../FEATURES.md): every feature with its status (Designed, Planned, Dropped), the product decisions with reasons, and open questions.
- [`DESIGN.md`](../../DESIGN.md): the two themes (Nature Fox and Space Fox, each dark and light), colour tokens, type, spacing, motion and accessibility rules.
- [`PROGRESS.md`](../../PROGRESS.md): what was done and the build plan in nine steps. Also the "Switching PCs" rules.
- Also: `CLAUDE.md` (rules for Claude), `docs/obsidian-compatibility.md` and `docs/dates-journal-calendar.md` (how notes stay Obsidian-compatible, and the plan for dates and journal), and `reference/old-scaffold/` (old Rust and TypeScript code to reuse).

**Why design and research came first:**

- The owner's priority is an app that opens fast and feels smooth. That is easier to guarantee when the budget is written down before the first line of code (TECH.md).
- Screens designed first mean the build can follow a clear picture, so Claude does not have to guess and redo.
- Researching versions first avoids using old or deprecated tools (TECH.md "Deprecated or avoid"). For example, Solid 2 replaced several Solid 1 features, and `serde_yaml` is archived.
- Writing decisions down (FEATURES.md) means they are not argued again in every session.
- The owner chose to skip three throwaway proof tests (pen pressure, PSD round-trip, `.base` in Obsidian). Each is checked when its feature is built.

**The one new idea:** plan before you build. A document is cheaper to change than code.

**Look at this file:** open [`PROGRESS.md`](../../PROGRESS.md) and read "Next launch: build plan, in order". That is the list of steps, and the next entries in this log follow it:

1. Fresh project on the current stack
2. Vault core
3. Editor loop
4. Find and navigate
5. Daily notes and Journal
6. First-launch tutorial, settings
7. Views
8. Heavier features
9. Web build and release

## Step 1, chunk 1: the front-end skeleton

**What was built:** a Solid 2 app with Vite 8, TypeScript 7, Biome and Vitest, all versions pinned as TECH.md says. The app shows a dark screen in Nature Fox colours. The Tauri shell comes in the next chunk.

**Files:**

- [`package.json`](../../package.json): the pinned versions and the scripts (`dev`, `build`, `lint`, `test`).
- [`vite.config.ts`](../../vite.config.ts): the build. It loads the Solid plugin and nothing else.
- [`tsconfig.json`](../../tsconfig.json): tells TypeScript that `.tsx` files use Solid's JSX.
- [`biome.json`](../../biome.json): the formatter and linter. Checks `src/` only; the old scripts in `reference/` and `tools/` are not app code.
- [`src/main.tsx`](../../src/main.tsx): finds the `#root` element and draws the app into it.
- [`src/theme.ts`](../../src/theme.ts): the colour names from DESIGN.md, turned into CSS variables.

**The one new idea:** a *reactive* framework. In Solid, a value that changes (a signal) updates only the parts of the screen that read it. Nothing is redrawn from scratch. This is why the performance budget in TECH.md is reachable.

**Look at this file:** [`src/App.tsx`](../../src/App.tsx). It is the whole screen.


## Step 1, chunk 2: the Tauri shell

**What was built:** the native part of the app. Running it opens a real Windows window with the Solid screen inside. The window starts hidden and appears only once the page has painted, so it never flashes white.

**Files:**

- [`src-tauri/tauri.conf.json`](../../src-tauri/tauri.conf.json): the app's name, its window, and the security rules (CSP) for the page.
- [`src-tauri/src/lib.rs`](../../src-tauri/src/lib.rs): the Rust side. For now it only starts Tauri.
- [`src-tauri/capabilities/`](../../src-tauri/capabilities/): what the page is allowed to ask Rust to do, one file for Windows and one for Android. Today it is only "show the window".
- [`src-tauri/Cargo.toml`](../../src-tauri/Cargo.toml): the Rust packages and the settings that make the release build small.
- [`src/main.tsx`](../../src/main.tsx): now also shows the window after the first paint.

**The one new idea:** *permissions by default off.* The page can only call the Rust commands its capability file lists. Everything else is removed from the app at build time (`removeUnusedCommands`), which makes it smaller and safer.

**Look at this file:** [`src-tauri/capabilities/desktop.json`](../../src-tauri/capabilities/desktop.json). It is five lines, and it is the full list of what the page may do.

## Step 1, chunk 3: the vault rules

**What was built:** the Rust code that decides which files FoxNotes may touch, lists your notes, and saves a note safely. Nothing on screen uses it yet; the tests prove it works.

**Files:**

- [`src-tauri/src/vault.rs`](../../src-tauri/src/vault.rs): the rules and the save, with the tests at the bottom.
- [`src/editor/markdown-lite.ts`](../../src/editor/markdown-lite.ts): a small Markdown language for the editor, waiting for the editor step.

**The one new idea:** *atomic save.* FoxNotes never writes straight into your note. It writes a hidden temporary copy, makes sure it is on the disk, then swaps it in with one rename. If the power goes out halfway, you have either the old note or the new one, never half of each.

**Look at this file:** [`src-tauri/src/vault.rs`](../../src-tauri/src/vault.rs), the `write_note` function, then the test `path_rules` under it. Each line of that test is one rule, such as "never open `.obsidian/`".

## Step 2, chunk 1: one door to the vault

**What was built:** a single interface, `VaultStorage`, that every part of the app will use to reach your notes: list them, read one, write one, and check its size and date. Today there is one version of it, for folders on a PC.

**Files:**

- [`src-tauri/src/storage.rs`](../../src-tauri/src/storage.rs): the interface (a Rust *trait*) and `FsVault`, the PC version.

**The one new idea:** a *trait* is a promise of what something can do, without saying how. Windows keeps notes in ordinary folders; Android hands out `content://` addresses instead. Both will keep the same promise, so the editor, search and the rest never need to know which phone or PC they run on.

**Look at this file:** [`src-tauri/src/storage.rs`](../../src-tauri/src/storage.rs). Read the four lines inside `pub trait VaultStorage`, then see how `FsVault` fills each one in.

## Step 2, chunk 2: the note index

**What was built:** a list FoxNotes keeps of every note, with its size, date and a fingerprint of its text. It is saved between launches, so opening the app does not mean reading every note again.

**Files:**

- [`src-tauri/src/index.rs`](../../src-tauri/src/index.rs): the index, its `refresh`, and saving and loading it.
- [`src-tauri/src/vault.rs`](../../src-tauri/src/vault.rs): the folder listing now hands over each note's size and date as it goes.

**The one new idea:** *check cheaply first.* Reading every note is slow; asking the folder for each note's size and date is almost free. FoxNotes only reads a note when its size or date changed, and a *hash* (a short fingerprint of the text) tells a real edit from a file that was only touched. The first version still looked up each note separately, and measuring showed it was too slow (239 ms for 1,000 notes, budget 200 ms). Taking the size and date from the listing instead brought it to under 3 ms.

**Look at this file:** [`src-tauri/src/index.rs`](../../src-tauri/src/index.rs), the `refresh` function, then the test `index_budget_for_1000_notes`, which is how the speed was measured.

## Step 2, chunk 3: noticing outside changes

**What was built:** on the PC, FoxNotes can now notice when a note changes outside it, for example when you edit it in Obsidian or a sync tool brings a new version.

**Files:**

- [`src-tauri/src/watcher.rs`](../../src-tauri/src/watcher.rs): the watcher and its rules.

**The one new idea:** *debouncing.* One save can make the system fire several events in a row. FoxNotes waits 300 ms for things to go quiet, then reports each changed note once. The same idea is used for typing later (autosave).

**Look at this file:** [`src-tauri/src/watcher.rs`](../../src-tauri/src/watcher.rs), the test `note_paths_follow_the_vault_rules`: each line is one rule for what gets reported.

## Step 2, chunk 4: commands the screen can call

**What was built:** four *commands*: open a vault folder, list its notes, read a note, save a note. They are the only way the screen part of FoxNotes (JavaScript) can ask the Rust part to touch your files.

**Files:**

- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): the commands and `OpenVault`, which remembers the open vault.
- [`src-tauri/src/lib.rs`](../../src-tauri/src/lib.rs): `generate_handler!` lists the four commands.

**The one new idea:** *shared state behind a lock.* Two commands can arrive at the same moment. `OpenVault` keeps the open vault inside a `Mutex`, a lock that lets only one command use it at a time, so a save and a listing never trip over each other.

**Look at this file:** [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs). Each `#[tauri::command]` function is one line long; the real work is in `OpenVault` above them, which is why the test can run without opening the app.

## Step 2, chunk 5: telling the screen about changes

**What was built:** when you open a vault on the PC, FoxNotes starts watching it. When a note changes outside the app, the Rust part sends the screen a message called `notes-changed` with the notes that changed.

**Files:**

- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): `open_vault` starts the watcher; `Watching` keeps it alive.

**The one new idea:** *events go the other way.* A command is the screen asking Rust for something. An event is Rust telling the screen something without being asked. Together they make a two-way conversation.

**Look at this file:** [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs), the `open_vault` function and its `emit("notes-changed", ...)` line.

## Step 3, chunk 1: the first thing you can click

**What was built:** an "Open vault" button. It asks Windows for a folder, opens it as the vault and lists every note. If you change notes in Obsidian while FoxNotes is open, the list updates by itself.

**Files:**

- [`src/vault.ts`](../../src/vault.ts): the screen's side of the commands from step 2.
- [`src/App.tsx`](../../src/App.tsx): the button and the list.
- [`src-tauri/capabilities/desktop.json`](../../src-tauri/capabilities/desktop.json): what the screen is allowed to ask for.

**The one new idea:** *permissions.* The screen can only do what the capability file allows: show the window, listen for events, open the folder picker. Anything not listed is refused, even if someone sneaks code into the page.

**Look at this file:** [`src/vault.ts`](../../src/vault.ts). Each function is one command, and `await import(...)` loads Tauri's code only when it is first needed, which keeps start-up fast.

## Step 3, chunk 2: remembering your vault

**What was built:** FoxNotes now remembers which vault you opened and opens it again next time, so you only pick the folder once.

**Files:**

- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): `open_vault` saves the path; `last_vault` reads it back.
- [`src/App.tsx`](../../src/App.tsx): asks for the last vault when the app starts.

**The one new idea:** *the app's own folder.* Settings like "last vault" live in a folder that belongs to FoxNotes (on Windows under `%APPDATA%\app.foxnotes.notes`), never inside your vault. Your vault stays only your notes, so Obsidian never sees FoxNotes' files.

**Look at this file:** [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs), the `last_vault` function: three lines that read one saved value.

## Step 3, chunk 3: writing

**What was built:** click a note and you can type in it. FoxNotes saves half a second after you stop typing, when you switch notes, and when you close the window.

**Files:**

- [`src/editor/editor.ts`](../../src/editor/editor.ts): the editor (CodeMirror) set up for Markdown.
- [`src/editor/autosave.ts`](../../src/editor/autosave.ts): when to save; its test file shows each rule.

**The one new idea:** *lazy loading.* The editor is big (about 100 KB). FoxNotes starts without it and fetches it the first time you open a note, so the window appears fast. Look for `import("./editor/editor")` in `App.tsx`.

**Look at this file:** [`src/editor/autosave.test.ts`](../../src/editor/autosave.test.ts). The third test proves that if saving fails, what you typed is kept and saved on the next try.

## Step 3, chunk 4: a new note

**What was built:** a "New note" button. It makes an empty note called Untitled and opens it so you can start typing.

**Files:**

- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): `create` picks the first free name.

**The one new idea:** *never overwrite.* Before creating `Untitled.md`, FoxNotes checks whether it already exists, and tries `Untitled 1.md`, `Untitled 2.md` and so on until a name is free. The test writes a note called Untitled first and checks it is still there afterwards.

**Look at this file:** [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs), the `create` function. `(0..)` counts up forever and `.find(...)` stops at the first free name.

## Step 3, chunk 5: keeping up with Obsidian

**What was built:** if you edit the open note in Obsidian, FoxNotes shows the new text within a moment.

**Files:**

- [`src/App.tsx`](../../src/App.tsx): `reloadOpenNote` decides whether to reload.
- [`src/editor/editor.ts`](../../src/editor/editor.ts): `replaceText` swaps in the new text.
- [`src/editor/autosave.ts`](../../src/editor/autosave.ts): `busy()` says whether FoxNotes still has typing to save.

**The one new idea:** *a race.* Your save and the "file changed" message can arrive in either order. If FoxNotes reloaded while your newest words were still being saved, it could put older text back on screen. So it only reloads when nothing of yours is waiting or being saved.

**Look at this file:** [`src/editor/autosave.test.ts`](../../src/editor/autosave.test.ts), the test "is busy while text waits or a save runs".

## Step 3, chunk 6: renaming

**What was built:** the note's name sits above the text. Change it and press Enter, and the file is renamed.

**Files:**

- [`src-tauri/src/vault.rs`](../../src-tauri/src/vault.rs): `renamed_path` and `rename_note`, with the test `rename_rules`.

**The one new idea:** *check input at the border.* The name comes from you, so Rust checks it before touching any file: not empty, not hidden, none of the characters Windows forbids (`:`, `?`, `*` and others), and never the name of another note.

**Look at this file:** [`src-tauri/src/vault.rs`](../../src-tauri/src/vault.rs), the test `rename_rules`: the `for bad in [...]` line lists names that must be refused.

## Step 3, chunk 7: the designed look

**What was built:** FoxNotes now looks like the main Windows screen on the design canvas: the dotted-font logo, a round + button, the note list with an orange dot on the open note, and a big title above your text.

**Files:**

- [`src/app.css`](../../src/app.css): all the styles, using colour tokens only.
- [`src/App.tsx`](../../src/App.tsx): the screen's parts, using those class names.

**The one new idea:** *test the screen without the app.* The page was opened in a normal browser with a pretend Rust side that answers the commands. Typing there showed the save status stuck on "edited", a bug the unit tests didn't catch. It was fixed before merging.

**Look at this file:** [`src/app.css`](../../src/app.css). Find `.note-link[aria-current="page"]`: the open note gets its look from the same attribute that tells screen readers which note is open.

## Step 4, chunk 1: jump to any note

**What was built:** press Ctrl P, type a few letters of a note's name, press Enter. Typos and words in the wrong order still find it.

**Files:**

- [`src/switcher/rank.ts`](../../src/switcher/rank.ts): which notes match, best first.
- [`src/switcher/Switcher.tsx`](../../src/switcher/Switcher.tsx): the pop-up and its keys.

**The one new idea:** *fuzzy matching.* Instead of an exact search, a small library (uFuzzy) scores how well your letters fit each name, allowing one slip per word. It is only loaded the first time you press Ctrl P.

**Look at this file:** [`src/switcher/rank.test.ts`](../../src/switcher/rank.test.ts): "roadmpa" still finds "FoxNotes roadmap".

## Step 4, chunk 2: the link map

**What was built:** FoxNotes now reads every note's `[[links]]` and remembers them, so it can answer "which notes link to this one?" straight away.

**Files:**

- [`src-tauri/src/links.rs`](../../src-tauri/src/links.rs): finds the targets in a note's text.
- [`src-tauri/src/index.rs`](../../src-tauri/src/index.rs): stores the links with each note and answers `backlinks`.

**The one new idea:** *a version number on a cache.* The index is only a saved copy, so when its shape changes, FoxNotes throws the old copy away and rebuilds it. Without a version, an old copy would quietly have no links at all.

**Look at this file:** [`src-tauri/src/links.rs`](../../src-tauri/src/links.rs), the test `finds_targets_aliases_headings_and_embeds`: `[[Home#Top]]` counts as `Home`, and `[[Projects/Plan|the plan]]` as `Projects/Plan`.

## Step 4, chunk 3: following links

**What was built:** hold Ctrl and click a `[[link]]` to jump to that note. Under each note, a line says how many notes link to it.

**Files:**

- [`src/editor/links.ts`](../../src/editor/links.ts): which link is under the mouse, and which note it means.
- [`src/editor/editor.ts`](../../src/editor/editor.ts): the Ctrl+click handler.

**The one new idea:** *one rule in two places.* The Rust index and the screen both decide what a link points to. They use the same rule (last part of the name, any case), so the backlinks count and Ctrl+click always agree.

**Look at this file:** [`src/editor/links.test.ts`](../../src/editor/links.test.ts).

## Step 4, chunk 4: searching inside notes

**What was built:** the Rust part can now find every line, in every note, that contains all the words you type.

**Files:**

- [`src-tauri/src/search.rs`](../../src-tauri/src/search.rs): the search and its test.

**The one new idea:** *start simple, measure, then speed up.* This search reads every note each time. That is fine for a few thousand notes. If it gets slow, a word index can be added later, and the `shortcut:` comment marks where.

**Look at this file:** [`src-tauri/src/search.rs`](../../src-tauri/src/search.rs), the line with `words.iter().all(...)`: every word must be on the line.

## Step 4, chunk 5: the search screen

**What was built:** press Ctrl Shift F, type some words, and every line that has them shows up. Enter opens that note.

**Files:**

- [`src/switcher/Search.tsx`](../../src/switcher/Search.tsx): the pop-up.

**The one new idea:** *wait until typing stops.* The search runs 200 ms after the last key, not on every key, and an answer that arrives for an older query is thrown away. That keeps the screen calm and the results right.

**Look at this file:** [`src/switcher/Search.tsx`](../../src/switcher/Search.tsx), the `changed` function.

## Step 4, chunk 6: delete with undo

**What was built:** a Delete button above the note. It deletes straight away, and the bar then offers Undo.

**Files:**

- [`src-tauri/src/vault.rs`](../../src-tauri/src/vault.rs): `delete_note`.
- [`src/App.tsx`](../../src/App.tsx): `remove` and `undoDelete`.

**The one new idea:** *undo instead of "are you sure?".* A question before every delete trains you to click Yes without reading. Deleting at once and offering Undo is faster and safer. Here Rust hands back the deleted text, and Undo simply writes it again.

**Look at this file:** [`src/App.tsx`](../../src/App.tsx), the `undoDelete` function: it refuses if a new note took the same name meanwhile.

## Step 4, chunk 7: rename keeps links working

**What was built:** rename a note and every `[[link]]` to it in other notes changes too, so nothing breaks.

**Files:**

- [`src-tauri/src/links.rs`](../../src-tauri/src/links.rs): `rewrite` changes just the target and keeps `|shown words` and `#heading`.
- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): `OpenVault::rename`.

**The one new idea:** *order matters when several files change.* FoxNotes checks the new name is free first, then fixes the links, and renames the file last. If anything fails halfway, the old note is still there under its old name.

**Look at this file:** [`src-tauri/src/links.rs`](../../src-tauri/src/links.rs), the test `rewrite_keeps_alias_heading_folder_and_embeds`.

## Step 4, chunk 8: reading tags

**What was built:** FoxNotes now notices every `#tag` in your notes, including tags listed at the top of a note under `tags:`, and counts how many notes use each.

**Files:**

- [`src-tauri/src/tags.rs`](../../src-tauri/src/tags.rs): finds the tags in a note.
- [`src-tauri/src/index.rs`](../../src-tauri/src/index.rs): `tags` and `tagged`.

**The one new idea:** *the rules come from the other app.* `# Heading`, `#2024` and `url.com/#x` are not tags in Obsidian, so they are not tags here either. Matching Obsidian means your tags look the same in both apps.

**Look at this file:** [`src-tauri/src/tags.rs`](../../src-tauri/src/tags.rs), the test `inline_and_frontmatter_tags`.

## Step 4, chunk 9: the tags list

**What was built:** a Tags switch above the note list. It shows every tag and how many notes use it. Click one and the list shows only those notes, until you click the `×`.

**Files:**

- [`src/App.tsx`](../../src/App.tsx): `tagList`, `tagFilter` and `shownNotes`.

**The one new idea:** *filter, do not copy.* The filtered list is worked out from the full note list each time (`shownNotes`), so it can never drift out of date.

**Look at this file:** [`src/App.tsx`](../../src/App.tsx), the `shownNotes` function.

## Step 4, chunk 10: ask, then allow undo

**What was built:** before a rename changes links in other notes, FoxNotes shows which notes and asks. Afterwards an Undo button puts everything back.

**Files:**

- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): `rename_preview` and `undo_rename`.
- [`src/App.tsx`](../../src/App.tsx): the sheet and `undoLastRename`.

**The one new idea:** *keep what you need to undo.* The rename returns each changed note's old text, so Undo can write it back exactly. Undo moves the file back first: if that fails, nothing else is touched.

**Look at this file:** [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs), the test `rename_updates_links_then_the_file`.

## Step 5, chunk 1: today's note

**What was built:** a Today button. It opens the note named after today's date, like `2026-12-18.md`, and makes it if it is not there yet.

**Files:**

- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): `daily`.
- [`src/App.tsx`](../../src/App.tsx): `openToday`.

**The one new idea:** *check the input at the border.* The date arrives from the screen as text. Rust checks it is exactly `YYYY-MM-DD` before using it as a file name, so a bad value can never reach another folder.

**Look at this file:** [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs), the test `daily_note_is_created_once_and_kept`.

## Step 5, chunk 2: the Journal

**What was built:** a Journal button. It shows your daily notes like a diary, newest first, each with its date and the start of what you wrote.

**Files:**

- [`src/journal/Journal.tsx`](../../src/journal/Journal.tsx): the feed.
- [`src/journal/entries.ts`](../../src/journal/entries.ts): which notes are daily notes, and the preview text.

**The one new idea:** *create files late.* Opening today's entry no longer makes a file. The file appears when you type the first letter, so just looking never leaves empty notes in your vault.

**Look at this file:** [`src/journal/entries.test.ts`](../../src/journal/entries.test.ts).

## Step 5, chunk 3: yesterday and tomorrow

**What was built:** on a daily note, two buttons step to the day before or after.

**Files:**

- [`src/journal/entries.ts`](../../src/journal/entries.ts): `shiftDay`.

**The one new idea:** *let the date library do date maths.* `new Date(2026, 11, 31 + 1)` is 1 January 2027: JavaScript rolls the month and year over for you, so there is no table of month lengths to get wrong.

**Look at this file:** [`src/journal/entries.test.ts`](../../src/journal/entries.test.ts), the test about months and years.

## Step 5, chunk 4: jot a line

**What was built:** at the bottom of the Journal you can type a quick line. It is added to today's note with the time, like `- 14:03 Had coffee with Ana`, without opening the editor.

**Files:**

- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): `append_daily`.
- [`src/journal/Journal.tsx`](../../src/journal/Journal.tsx): the bar.

**The one new idea:** *an error is not an empty file.* If reading today's note fails for some odd reason, treating it as empty would replace your whole day with one line. So only a note that truly does not exist starts empty; any other error stops.

**Look at this file:** [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs), `append_daily`.

## Step 5, chunk 5: on this day

**What was built:** the Journal now shows links to what you wrote on this same date a month ago, a year ago, and so on.

**Files:**

- [`src/journal/entries.ts`](../../src/journal/entries.ts): `onThisDay`.

**The one new idea:** *count months, then name them.* The code counts how many whole months back an entry is, then says "years" when that is a multiple of 12. One number gives both labels.

**Look at this file:** [`src/journal/entries.test.ts`](../../src/journal/entries.test.ts), the On this day test.

## Step 5, chunk 6: finding your tasks

**What was built:** FoxNotes now spots every unticked checkbox (`- [ ] buy milk`) in every note, and notices a due date written like `📅 2026-12-20`.

**Files:**

- [`src-tauri/src/tasks.rs`](../../src-tauri/src/tasks.rs): finds the tasks.
- [`src-tauri/src/index.rs`](../../src-tauri/src/index.rs): `open_tasks`.

**The one new idea:** *sorting with a key.* To put dated tasks first, the sort compares the pair (has no date, date). `false` comes before `true`, so tasks with a date go first, and then the dates order themselves.

**Look at this file:** [`src-tauri/src/tasks.rs`](../../src-tauri/src/tasks.rs), the test `finds_open_tasks_and_due_dates`.

## Step 5, chunk 7: the task list

**What was built:** a Tasks button. It lists every unticked checkbox from all your notes, grouped by when it is due. Tick one and it is ticked in its note too.

**Files:**

- [`src/tasks/Tasks.tsx`](../../src/tasks/Tasks.tsx): the list.
- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): `complete_task`.

**The one new idea:** *check before you change.* Between showing the list and your click, the note might have changed in Obsidian. So FoxNotes checks that line still holds the same task before ticking it, and otherwise asks you to refresh.

**Look at this file:** [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs), the test `complete_task_ticks_only_the_same_task`.

## Step 6, chunk 1: choosing the look

**What was built:** Settings, with a choice of the four looks: Nature Fox (orange) and Space Fox (purple), each dark or light. The change shows at once and is remembered.

**Files:**

- [`src/theme.ts`](../../src/theme.ts): the four sets of colours.
- [`src/settings/Settings.tsx`](../../src/settings/Settings.tsx): the screen.

**The one new idea:** *colour by name.* Every part of the app asks for `--accent` or `--bg`, never a fixed colour. Switching the look only swaps what those names mean, so the whole app changes in one step.

**Look at this file:** [`src/theme.ts`](../../src/theme.ts), `applyTheme`.

## Step 6, chunk 2: gentle movement

**What was built:** pop-ups and screens now fade in softly instead of appearing all at once.

**Files:**

- [`src/app.css`](../../src/app.css): the `@media (prefers-reduced-motion: no-preference)` block at the end.

**The one new idea:** *respect reduce-motion.* Some people feel ill from movement on screen and turn it off in Windows. The animations sit inside a rule that only applies when that setting is off, so for them nothing moves.

**Look at this file:** [`src/app.css`](../../src/app.css), the last block.

## Step 6, chunk 3: the welcome screen

**What was built:** the first thing you see before any vault is open: the FoxNotes logo, one line about what it is, and an Open vault button.

**Files:**

- [`src/App.tsx`](../../src/App.tsx): the `welcome` block.
- [`src/app.css`](../../src/app.css): `.welcome`.

**The one new idea:** *an empty state is a screen too.* When there is nothing to show yet, the app should say what it is for and offer the one next step.

**Look at this file:** [`src/App.tsx`](../../src/App.tsx), search for `welcome`.

## Step 7, chunk 1: reading properties

**What was built:** FoxNotes now reads the properties at the top of each note (the block between `---` lines, like `status: draft`). Nothing shows yet; the table view will use them next.

**Files:**

- [`src-tauri/src/props.rs`](../../src-tauri/src/props.rs): the reader and its test.

**The one new idea:** *do the simple 90% first.* Real YAML has many forms. This reader handles the common ones and says in a `shortcut:` comment what it skips and when to upgrade.

**Look at this file:** [`src-tauri/src/props.rs`](../../src-tauri/src/props.rs).

## Step 7, chunk 2: the table

**What was built:** a Table button. It shows every note as a row and its properties (like `status` or `pages`) as columns. Click a column name to sort by it.

**Files:**

- [`src/table/rows.ts`](../../src/table/rows.ts): which columns to show and how to sort.
- [`src/table/Table.tsx`](../../src/table/Table.tsx): the screen.

**The one new idea:** *keep the logic apart from the screen.* Sorting lives in a small file with no screen code, so a test can check it in a millisecond.

**Look at this file:** [`src/table/rows.ts`](../../src/table/rows.ts), `sortRows`.

## Step 7, chunk 3: saving a view

**What was built:** type a name on the Table screen and press Save. FoxNotes writes a `.base` file, the format Obsidian uses for its own table views, remembering the columns and the sort.

**Files:**

- [`src/table/rows.ts`](../../src/table/rows.ts): `toBase` writes the file text.
- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): `save_base` writes the file.

**The one new idea:** *never overwrite by surprise.* Saving refuses a name that already exists, so an old view is never lost.

**Look at this file:** [`src/table/rows.ts`](../../src/table/rows.ts), `toBase`.

## Step 7, chunk 4: opening saved views

**What was built:** the Table screen now shows a button for each saved `.base` view. Pick one and the table shows just its columns, sorted the way it was saved.

**Files:**

- [`src/table/rows.ts`](../../src/table/rows.ts): `fromBase` reads a view back.

**The one new idea:** *a round-trip test.* The test writes a view with `toBase`, reads it with `fromBase`, and checks it comes back the same. If either side changes, the test catches it.

**Look at this file:** [`src/table/rows.test.ts`](../../src/table/rows.test.ts).

## Step 7, chunk 5: the board

**What was built:** on the Table screen, Layout can switch to a board. Pick a property like `status` and your notes sit in columns, one per value: "reading", "done" and so on.

**Files:**

- [`src/table/rows.ts`](../../src/table/rows.ts): `groupRows` puts notes into columns.

**The one new idea:** *one set of data, many layouts.* The table and the board use the same rows. Only the way they are drawn changes.

**Look at this file:** [`src/table/Table.tsx`](../../src/table/Table.tsx), the `board` block.

## Step 7, chunk 6: moving cards

**What was built:** drag a card on the board to another column and FoxNotes changes that property in the note, for example `status: reading` becomes `status: done`. Each card also has a small Move menu, so it works without a mouse.

**Files:**

- [`src-tauri/src/props.rs`](../../src-tauri/src/props.rs): `set` changes one line of the note's properties.

**The one new idea:** *change the least you can.* Only the one line changes. Everything else in the note stays byte for byte the same, so Obsidian and sync tools see a tiny, safe edit.

**Look at this file:** [`src-tauri/src/props.rs`](../../src-tauri/src/props.rs), the test `sets_one_property_and_keeps_the_rest`.

## Step 7, chunk 7: the gallery

**What was built:** a Gallery layout that shows each note as a card with its cover picture (the `cover:` property).

**Files:**

- [`src/table/Cover.tsx`](../../src/table/Cover.tsx): loads one picture.
- [`src/table/rows.ts`](../../src/table/rows.ts): `coverPath` finds the picture file.

**The one new idea:** *send pictures as bytes, not text.* Pictures travel from Rust to the screen as raw bytes, which is much cheaper than turning them into text first.

**Look at this file:** [`src/table/Cover.tsx`](../../src/table/Cover.tsx).

## Step 7, chunk 8: the calendar

**What was built:** a Calendar layout. Pick a date property (like `date` or `due`) and your notes appear on a month grid on their day.

**Files:**

- [`src/table/rows.ts`](../../src/table/rows.ts): `monthGrid` lays out the days, `dateColumns` finds date properties.

**The one new idea:** *always draw six weeks.* Every month fits in six rows, so the grid never jumps in height when you move between months.

**Look at this file:** [`src/table/rows.ts`](../../src/table/rows.ts), `monthGrid`.

## Step 7, chunk 9: views remember their layout

**What was built:** a saved view now remembers whether it was a table, board, gallery or calendar, and opens that way again.

**Files:**

- [`src/table/rows.ts`](../../src/table/rows.ts): `toBase` and `fromBase`.

**The one new idea:** *speak the other app's language where you can.* Obsidian has its own gallery (it calls it `cards`), so FoxNotes writes that. For board and calendar, which Obsidian lacks, it adds one extra line and keeps a plain table underneath.

**Look at this file:** [`src/table/rows.test.ts`](../../src/table/rows.test.ts), the layout test.

## Step 8, chunk 1: drawing

**What was built:** a Draw button that opens a drawing surface. Press harder with a pen and the line gets thicker. Your palm resting on the screen is ignored while the pen is down.

**Files:**

- [`src/drawing/strokes.ts`](../../src/drawing/strokes.ts): line width from pressure, palm rejection, painting.
- [`src/drawing/Drawing.tsx`](../../src/drawing/Drawing.tsx): the screen.

**The one new idea:** *pointer events.* One kind of event covers mouse, finger and pen. Each one says which it is (`pointerType`) and how hard it presses (`pressure`), so the same code serves all three.

**Look at this file:** [`src/drawing/strokes.ts`](../../src/drawing/strokes.ts).

## Step 8, chunk 2: saving a drawing

**What was built:** a Save PNG button. The drawing becomes a picture file in your vault that Obsidian can show.

**Files:**

- [`src-tauri/src/vault.rs`](../../src-tauri/src/vault.rs): `create_png` and `write_file`.
- [`src/vault.ts`](../../src/vault.ts): `savePng`.

**The one new idea:** *check what you are given.* Rust checks that the bytes really start like a PNG file and that the name is safe before writing anything.

**Look at this file:** [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs), `save_png`.

## Step 8, chunk 3: ink colours

**What was built:** colour dots on the Draw screen: the theme's own colour plus black, white and five more.

**Files:**

- [`src/drawing/strokes.ts`](../../src/drawing/strokes.ts): `INKS`.

**The one new idea:** *interface colours and content colours are different.* Buttons follow the theme, so they use colour names like `--accent`. Ink is part of your picture, so it is a fixed colour that looks the same everywhere.

**Look at this file:** [`src/drawing/strokes.ts`](../../src/drawing/strokes.ts), `INKS`.

## Step 8, chunk 4: layers

**What was built:** layers, like sheets of clear film stacked on top of each other. Draw on one, hide another, and the eraser only touches the layer you are on.

**Files:**

- [`src/drawing/layers.ts`](../../src/drawing/layers.ts): new layers and undo.
- [`src/drawing/Drawing.tsx`](../../src/drawing/Drawing.tsx): one canvas per layer.

**The one new idea:** *one canvas per layer.* Each layer is its own picture, stacked by the browser. Saving draws them onto one picture, bottom first.

**Look at this file:** [`src/drawing/layers.ts`](../../src/drawing/layers.ts).

## Step 8, chunk 5: data for the graph

**What was built:** FoxNotes can now list every link between your notes as pairs, ready for the graph picture that comes next.

**Files:**

- [`src-tauri/src/index.rs`](../../src-tauri/src/index.rs): `graph`.

**The one new idea:** *reuse what you already have.* The links were already collected for backlinks, so the graph needs no new reading of your notes.

**Look at this file:** [`src-tauri/src/index.rs`](../../src-tauri/src/index.rs), `graph`.

## Step 8, chunk 6: the graph picture

**What was built:** a Graph screen: your notes as dots, links as lines. Scroll to zoom, click a dot to open the note.

**Files:**

- [`src/graph/layout.ts`](../../src/graph/layout.ts): where each dot goes.
- [`src/graph/Graph.tsx`](../../src/graph/Graph.tsx): the screen.

**The one new idea:** *a force layout.* Every dot pushes the others away, every link pulls its two dots together. After a few hundred small steps, linked notes end up in clusters.

**Look at this file:** [`src/graph/layout.ts`](../../src/graph/layout.ts).

## Step 8, chunk 7: moodboard files

**What was built:** FoxNotes can read and write `.canvas` files, the board format Obsidian uses. The board screen comes next.

**Files:**

- [`src/moodboard/canvas.ts`](../../src/moodboard/canvas.ts): reading and writing a board.

**The one new idea:** *keep what you don't understand.* Obsidian and plugins may store extra settings in a board. FoxNotes keeps every one of them when it saves, so nothing gets lost.

**Look at this file:** [`src/moodboard/canvas.test.ts`](../../src/moodboard/canvas.test.ts), the first test.

## Step 8, chunk 8: PSD files

**What was built:** Save now writes two files: a flat PNG that Obsidian shows, and a PSD with every layer that drawing apps like Photoshop can open.

**Files:**

- [`src/drawing/Drawing.tsx`](../../src/drawing/Drawing.tsx): `save`.
- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): `save_drawing`.

**The one new idea:** *file signatures.* Every PNG starts with the same 8 bytes and every PSD with `8BPS`. Checking them stops anything else being saved under that name.

**Look at this file:** [`src/drawing/Drawing.tsx`](../../src/drawing/Drawing.tsx), `save`.

## Step 8, chunk 9: the moodboard screen

**What was built:** a Boards screen. Make a board, add text cards, and drag cards around (or move them with the arrow keys). Each move is saved at once, and Obsidian can open the same board.

**Files:**

- [`src/moodboard/Moodboard.tsx`](../../src/moodboard/Moodboard.tsx): the screen.

**The one new idea:** *moving with `transform`.* Cards are moved with a CSS `transform`, which the browser can do without re-measuring the whole page. That keeps dragging smooth.

**Look at this file:** [`src/moodboard/Moodboard.tsx`](../../src/moodboard/Moodboard.tsx), `move`.

## Step 8, chunk 10: pictures on boards

**What was built:** drop pictures onto a board (or pick them with "Add pictures"). FoxNotes copies each one into your vault and puts it on the board.

**Files:**

- [`src/moodboard/Moodboard.tsx`](../../src/moodboard/Moodboard.tsx): `addPictures`.
- [`src/moodboard/canvas.ts`](../../src/moodboard/canvas.ts): `pictureName`.

**The one new idea:** *never overwrite, try the next name.* If `Sky.png` already exists, FoxNotes saves `Sky 2.png` instead, so you never lose a picture.

**Look at this file:** [`src/moodboard/Moodboard.tsx`](../../src/moodboard/Moodboard.tsx), `savePicture`.

## Step 8, chunk 11: scale and rotate cards

**What was built:** click a card on a board, then make it smaller or larger, or turn it in 15° steps. The `-`, `+`, `[` and `]` keys do the same.

**Files:**

- [`src/moodboard/canvas.ts`](../../src/moodboard/canvas.ts): `scale`, `rotate`, `bounds`.
- [`src/moodboard/Moodboard.tsx`](../../src/moodboard/Moodboard.tsx): the selected card and its buttons.

**The one new idea:** *add your own key to an open format.* A `.canvas` file has no place for an angle, so FoxNotes adds `foxnotes-rotation`. Obsidian does not use it and shows the card upright.

**Look at this file:** [`src/moodboard/canvas.ts`](../../src/moodboard/canvas.ts), `scale`.

## Step 8, chunk 12: colour swatches from the pictures

**What was built:** press "Colours from pictures" on a board and FoxNotes shows the main colours of its pictures under the board. Click one to add it to the board as a card.

**Files:**

- [`src/moodboard/swatches.ts`](../../src/moodboard/swatches.ts): `palette`, `samplePicture`, `inkOn`, and its tests.
- [`src/moodboard/Moodboard.tsx`](../../src/moodboard/Moodboard.tsx): the button, the swatch row and the swatch cards.

**The one new idea:** *count colours in groups.* A photo has thousands of slightly different colours, so similar ones are put in one group and the biggest groups become the swatches.

**Look at this file:** [`src/moodboard/swatches.ts`](../../src/moodboard/swatches.ts), `palette`.

## Step 8, chunk 13: link cards to notes

**What was built:** type a note's name in "Note card" on a board and press "Add note". Double-click the new card, or press Enter on it, to open the note.

**Files:**

- [`src/moodboard/notes.ts`](../../src/moodboard/notes.ts): `findNote`, and its tests.
- [`src/moodboard/Moodboard.tsx`](../../src/moodboard/Moodboard.tsx): the form, the note card and opening it.

**The one new idea:** *a card can point to a file.* The board saves only the note's path, not its text, so the note stays in one place. If the note is moved or deleted, the card says "Note not found".

**Look at this file:** [`src/moodboard/notes.ts`](../../src/moodboard/notes.ts), `findNote`.

## Step 8, chunk 14: group frames

**What was built:** select a card on a board and press "Add group" to put a frame around it. Drag the frame and everything inside comes along. Type in "Group name" to rename it.

**Files:**

- [`src/moodboard/canvas.ts`](../../src/moodboard/canvas.ts): `inside`, and its tests.
- [`src/moodboard/Moodboard.tsx`](../../src/moodboard/Moodboard.tsx): the button, the name box and moving a group.

**The one new idea:** *a group does not keep a list of its cards.* The file saves only the frame's rectangle. When you start to drag it, the app checks which cards lie fully inside.

**Look at this file:** [`src/moodboard/canvas.ts`](../../src/moodboard/canvas.ts), `inside`.

## Step 8, chunk 15: renaming a note updates boards

**What was built:** rename a note that has a card on a board, and the card now follows it. The sheet that asks before a rename lists the boards too, and Undo puts them back.

**Files:**

- [`src-tauri/src/canvas.rs`](../../src-tauri/src/canvas.rs): `repoint`, and its tests.
- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): `rename` and `rename_preview` now go through the boards as well.
- [`src/App.tsx`](../../src/App.tsx): the sheet says "notes and boards" when both change.

**The one new idea:** *change only the bytes you need.* The app could read the whole board and write it out again, but that might change spacing or numbers you never touched. Instead it finds where the old path sits in the file, swaps just that piece, and copies the rest as it is.

**Look at this file:** [`src-tauri/src/canvas.rs`](../../src-tauri/src/canvas.rs), `repoint`.

## Step 8, chunk 16: deleting cards, with Undo

**What was built:** select a card on a board and press "Delete card", or press the Delete key. "Undo delete" brings it back. The picture or note behind the card stays in your vault.

**Files:**

- [`src/moodboard/canvas.ts`](../../src/moodboard/canvas.ts): `removeNode` and `restoreNode`, and their tests.
- [`src/moodboard/Moodboard.tsx`](../../src/moodboard/Moodboard.tsx): the two buttons and the keys.

**The one new idea:** *to undo, keep what you took out and where it was.* The app remembers the card, its lines and their places in the lists, so it can put them back in the same order.

**Look at this file:** [`src/moodboard/canvas.ts`](../../src/moodboard/canvas.ts), `removeNode`.

## Step 8, chunk 17: names with letters like š

**What was fixed:** renaming "šuo" to "Šuo" was refused, and a link written `[[šuo]]` was missed when the note was called "Šuo". Both work now.

**Files:**

- [`src-tauri/src/links.rs`](../../src-tauri/src/links.rs): `same_name`.
- [`src-tauri/src/vault.rs`](../../src-tauri/src/vault.rs): `is_taken`.

**The one new idea:** *plain English letters are not the whole alphabet.* The old code only knew that `a` and `A` are the same letter, not `š` and `Š`. A test with Lithuanian names now guards against it.

**Look at this file:** [`src-tauri/src/links.rs`](../../src-tauri/src/links.rs), `same_name`.

## Step 8, chunk 18: quick capture

**What was built:** press Ctrl Shift N (or "Capture"), type a thought, press Ctrl Enter. It lands in today's note in the `inbox` folder, and the note you were reading stays open.

**Files:**

- [`src/capture/Capture.tsx`](../../src/capture/Capture.tsx): the small window.
- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): `capture_note`.
- [`src-tauri/src/vault.rs`](../../src-tauri/src/vault.rs): `ensure_folder`.
- [`src/App.tsx`](../../src/App.tsx): the shortcut, the button and `saveCapture`.

**The one new idea:** *adding is safer than rewriting.* The new text goes at the end, and everything already in the note stays exactly as it was, even the kind of line breaks it uses.

**Look at this file:** [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs), `capture_note`.

## Step 8, chunk 19: capture from any program

**What was built:** while FoxNotes is running, press Win Alt N in any other program and the capture window opens in front. Its new "Paste clipboard" button puts copied text where your cursor is.

**Files:**

- [`src-tauri/src/lib.rs`](../../src-tauri/src/lib.rs): `register_capture_shortcut`.
- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): `capture_shortcut` and `read_clipboard`.
- [`src/App.tsx`](../../src/App.tsx): opens capture when the shortcut is pressed.
- [`src/capture/Capture.tsx`](../../src/capture/Capture.tsx): the key labels and the button.
- [`src/capture/paste.ts`](../../src/capture/paste.ts): tidies the line breaks in pasted text.

**The one new idea:** *ask Windows, and accept a no.* A normal shortcut only works while its own window is in front. For this one, FoxNotes asks Windows to pass on the key from anywhere. Only one program can have a key, so the answer can be no; then FoxNotes starts as usual, just without that shortcut.

**Look at this file:** [`src-tauri/src/lib.rs`](../../src-tauri/src/lib.rs), `register_capture_shortcut`.

## Step 8, chunk 20: screenshot to note

**What was built:** press "Screenshot" in the capture window. FoxNotes steps aside, Windows' own snipping tool opens, and the piece of screen you pick lands in your text as a picture. "Paste clipboard" now takes copied pictures too.

**Files:**

- [`src-tauri/src/snip.rs`](../../src-tauri/src/snip.rs): opens the snipping tool and waits for the picture.
- [`src-tauri/src/picture.rs`](../../src-tauri/src/picture.rs): turns the picture into a PNG file.
- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): `take_screenshot`, `paste_picture` and `save_picture`.
- [`src/capture/Capture.tsx`](../../src/capture/Capture.tsx): the button.
- [`src/capture/paste.ts`](../../src/capture/paste.ts): puts the picture's link on its own line.

**The one new idea:** *keep the deciding apart from the looking.* The snipping tool never tells FoxNotes "the user cancelled", so FoxNotes has to work it out from what it sees: which window is in front, and whether the clipboard changed. The part that looks needs a real Windows screen. The part that decides is plain code, so a test can play out every ending without taking a single snip.

**Look at this file:** [`src-tauri/src/snip.rs`](../../src-tauri/src/snip.rs), `Watch`.

## Step 8, chunk 21: web clipper

**What was built:** a bookmark called "Clip to FoxNotes". Press it on any web page and the capture window opens with the page's title, its link and the text you selected. You turn it on in Settings.

**Files:**

- [`src-tauri/src/clip.rs`](../../src-tauri/src/clip.rs): checks the link and keeps the clip until the window takes it.
- [`src-tauri/src/lib.rs`](../../src-tauri/src/lib.rs): `listen_for_clips`, and `started_again` for a second start of FoxNotes.
- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): `take_clip`, `clip_link_on` and `turn_on_clip_link`.
- [`src/capture/clip.ts`](../../src/capture/clip.ts): the bookmark's code, and the text a clip becomes.
- [`src/capture/Capture.tsx`](../../src/capture/Capture.tsx): `addClip` puts it after your draft.
- [`src/settings/Settings.tsx`](../../src/settings/Settings.tsx): the "Web clipper" section.

**The one new idea:** *a door anyone can knock on.* The bookmark talks to FoxNotes through a link that starts with `foxnotes://`. Any website can open such a link, not only your bookmark. So FoxNotes checks what comes in, throws away anything odd, and only fills the capture window. Saving stays your decision.

**Look at this file:** [`src-tauri/src/clip.rs`](../../src-tauri/src/clip.rs), `parse`.

## Step 8, chunk 22: export as a zip

**What was built:** Settings has an "Export" button. Pick the whole vault or one folder, choose where to save, and FoxNotes puts all your notes, pictures and drawings into one zip file. Obsidian's settings are left out.

**Files:**

- [`src-tauri/src/export.rs`](../../src-tauri/src/export.rs): walks through the folders and writes the zip.
- [`src-tauri/src/vault.rs`](../../src-tauri/src/vault.rs): `list_folders` and `resolve_folder`.
- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): `export_zip` opens the save dialog and starts the work.
- [`src/export/Export.tsx`](../../src/export/Export.tsx): the window.
- [`src/export/summary.ts`](../../src/export/summary.ts): the "Saved ..." line.

**The one new idea:** *all or nothing.* A backup that quietly misses one file is worse than no backup, because you find out when you need it. So FoxNotes writes to a hidden temp file first. If anything can't be read, it deletes that file and tells you which one was the problem. Only a complete zip gets its real name.

**Look at this file:** [`src-tauri/src/export.rs`](../../src-tauri/src/export.rs), `write_zip_with`.

## Step 8, chunk 23: export as web pages

**What was built:** the Export window now offers a second format, "HTML". Every note becomes a web page, and the links between notes still work. Unzip it, open `index.html`, and you can read your notes in any browser, without FoxNotes and without internet.

**Files:**

- [`src-tauri/src/html.rs`](../../src-tauri/src/html.rs): turns notes into pages and works out where each link goes.
- [`src-tauri/src/export.rs`](../../src-tauri/src/export.rs): finds the files and writes the zip, for both formats.
- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): `export_zip` now takes the format.
- [`src/export/Export.tsx`](../../src/export/Export.tsx): the two format cards.

**The one new idea:** *don't trust the text.* A note can hold something you clipped from a website, and a web page can run code. So the export doesn't look for bad things to remove, because you always miss one. It has a short list of what is allowed, and everything else is shown as plain text.

**Look at this file:** [`src-tauri/src/html.rs`](../../src-tauri/src/html.rs), `harmless_tag` and `place`.

## Step 8, chunk 24: import a folder and text files

**What was built:** the Export window is now "Export and import". You can copy a folder of notes into the vault, or turn `.txt` files into notes in your inbox. Your original files stay where they are.

**Files:**

- [`src-tauri/src/import.rs`](../../src-tauri/src/import.rs): copies the folder and turns text files into notes.
- [`src-tauri/src/export.rs`](../../src-tauri/src/export.rs): the import uses its list of visible files, and only one export or import can run at a time.
- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): `import_folder` and `import_texts` open the Windows dialogs.
- [`src/export/Export.tsx`](../../src/export/Export.tsx): the "Import from" column.

**The one new idea:** *don't check, then act.* "Is this name free? Then use it" has a gap: another program can take the name between the two steps, and its file would be lost. So the import asks Windows to do both at once: "give it this name, but only if nothing has it". If something does, it tries the next number.

**Look at this file:** [`src-tauri/src/import.rs`](../../src-tauri/src/import.rs), `place` and `rename_new`.

## Step 8, chunk 25: one bad file must not stop the rest

**What was fixed:** if a single note couldn't be read, FoxNotes showed no notes at all. A note can be unreadable because it was saved in an old text encoding, or because another program has it locked. Now that note stays in the list, and everything else works.

**Files:**

- [`src-tauri/src/index.rs`](../../src-tauri/src/index.rs): marks a note it couldn't read and tries again next time.
- [`src-tauri/src/vault.rs`](../../src-tauri/src/vault.rs): skips a folder it can't read, and explains the encoding error.
- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): a rename reads all linking notes before it writes any.
- [`src-tauri/src/import.rs`](../../src-tauri/src/import.rs): no longer refuses such a file.

**The one new idea:** *one bad item shouldn't fail the whole list.* In Rust, `?` means "if this fails, stop and pass the error up". That is right for saving one file, but inside a loop over a thousand notes it throws away the other 999. There, handle the error for that one note and carry on. Where a half-done job would be worse, as in a rename, do all the reading first and only then write.

**Look at this file:** [`src-tauri/src/index.rs`](../../src-tauri/src/index.rs), `refresh`.

## Step 8, chunk 26: import a Notion export

**What was built:** a "Notion export" button next to the other imports. Notion can save your pages as a zip of Markdown and CSV files, but they are full of long ids, and the links only work in that folder. FoxNotes unpacks the zip into a new folder, cleans up the names, and turns links, properties and callouts into the form Obsidian uses.

**Files:**

- [`src-tauri/src/notion.rs`](../../src-tauri/src/notion.rs): reads the zip, picks the new names and rewrites the pages.
- [`src-tauri/src/import.rs`](../../src-tauri/src/import.rs): shares its hidden folder and safe rename.
- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): the `import_notion` command, which asks for the zip.
- [`src/export/Export.tsx`](../../src/export/Export.tsx): the new button.

**The one new idea:** *don't trust a file from outside.* A zip is a list of names and contents, and anyone can write any name in it, such as `../../something`. A program that unpacks it without looking would write outside the folder you chose. This trick is called "zip slip". So FoxNotes checks every name first, reads no more than each file says it holds, and stops when the total gets too big.

**Look at this file:** [`src-tauri/src/notion.rs`](../../src-tauri/src/notion.rs), `safe_path`.

## Step 8, chunk 27: save a note as a PDF

**What was built:** when a note is open, the export window has a new first choice, "This note", which saves it as a PDF. FoxNotes makes a web page of the note, opens it in a window you never see, and asks Windows' own web view to print that page to a file.

**Files:**

- [`src-tauri/src/pdf.rs`](../../src-tauri/src/pdf.rs): the hidden window, the printing and the saving.
- [`src-tauri/src/html.rs`](../../src-tauri/src/html.rs): the page for paper, next to the one for the HTML export.
- [`src-tauri/src/lib.rs`](../../src-tauri/src/lib.rs): lets only the main window use the app's commands.
- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): the `export_pdf` command, which asks where to save.
- [`src/export/Export.tsx`](../../src/export/Export.tsx): the new choice.

**The one new idea:** *give each part only what it needs.* A note can hold text copied from any website, so the hidden window is treated as a stranger. It can't run scripts, reach the internet or call the app. It can only ask for "the page" or "picture 0, 1, 2", never for a file by its name. If something bad ever gets into a note, there is nothing in that window for it to use. This is called "least privilege".

**Look at this file:** [`src-tauri/src/pdf.rs`](../../src-tauri/src/pdf.rs), `answer`.

## Step 8, chunk 28: a calendar with your events

**What was built:** a Calendar screen. It shows a month, with a dot on each day that has a daily note. Pick a day to open its note or write one. You can also add a calendar file (`.ics`), which most calendar apps can export, and its events show up on their days.

**Files:**

- [`src-tauri/src/ics.rs`](../../src-tauri/src/ics.rs): reads a calendar file and works out which events fall on the days you see.
- [`src-tauri/src/calendars.rs`](../../src-tauri/src/calendars.rs): the files you added, and what was in them.
- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): the commands to add, list and remove files and to get the events.
- [`src/calendar/Calendar.tsx`](../../src/calendar/Calendar.tsx): the screen.
- [`src/calendar/days.ts`](../../src/calendar/days.ts): small sums with days, such as which days an event covers.

**The one new idea:** *a time on the clock is not a moment.* "Every Monday at 09:30" is a time on the clock. The real moment depends on the time zone, and it moves by an hour when the clocks change. If FoxNotes added exactly 7 days of 24 hours each time, the event would jump to 10:30 in spring. So it first works out the repeats on the clock, and only then turns each one into a real moment.

**Look at this file:** [`src-tauri/src/ics.rs`](../../src-tauri/src/ics.rs), `moment`.

## Step 8, chunk 29: a note for a meeting

**What was built:** press an event in the Calendar, then "Meeting note". You get a note with the event's title and time already in it, ready to type in. Next time, the event shows a link to that note. The day panel also lists the notes created or last edited on that day.

**Files:**

- [`src-tauri/src/meeting.rs`](../../src-tauri/src/meeting.rs): checks an event and writes the text of its note.
- [`src-tauri/src/safe.rs`](../../src-tauri/src/safe.rs): turns any text into a safe file name or property. The Notion import uses it too.
- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): finds the event's note, or creates it.
- [`src-tauri/src/vault.rs`](../../src-tauri/src/vault.rs): saves a new note without ever replacing a file.
- [`src/calendar/days.ts`](../../src/calendar/days.ts): which notes belong to a day or an event.
- [`src/calendar/Calendar.tsx`](../../src/calendar/Calendar.tsx): the day panel.

**The one new idea:** *don't look first and then act.* If FoxNotes checked "is this name free?" and then saved the file, another program could make a file with that name in between, and it would be overwritten. So it asks Windows for one single step: "make this file, but only if it doesn't exist". If the answer is no, it tries the next name. The gap between looking and acting is called a "race condition".

**Look at this file:** [`src-tauri/src/vault.rs`](../../src-tauri/src/vault.rs), `create_note`.

## Step 3, note dates: when was this written?

**What was built:** every note now remembers when it was created and last edited. The dates are two properties at the top of the note, so Obsidian can read them too. In the editor they are folded to one small row, "Properties · 2". Settings has a switch to turn this off.

**Files:**

- [`src-tauri/src/dates.rs`](../../src-tauri/src/dates.rs): the rule for what is written, and when to leave a note alone.
- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): uses that rule wherever a note is made or changed.
- [`src/editor/disk.ts`](../../src/editor/disk.ts): saves the text, then shows the new date in the open note.
- [`src/editor/properties.ts`](../../src/editor/properties.ts): the folded row.
- [`src/settings/Dates.tsx`](../../src/settings/Dates.tsx): the switch.

**The one new idea:** *test a promise with thousands of made-up examples.* The promise is: "take the dates out again, and you have exactly the text you wrote". A few examples picked by hand would miss the strange cases. So a test builds 50,000 odd little notes from random pieces, adds the dates, takes them out and compares. This is called a "property-based test"; here "property" means a promise that is always true, not the properties of a note.

**Look at this file:** [`src-tauri/src/dates.rs`](../../src-tauri/src/dates.rs), `taking_the_dates_out_gives_the_note_back`.

**A small fix afterwards:** Windows programs often end a line with two hidden characters, others with one. The editor uses only one while you type, so saving used to change every line of such a note. You couldn't see it, but a sync tool saw a whole new file. Now `save` in [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs) looks at the file first and keeps its kind.

## Step 3, dates under the title: when was that?

**What was built:** under a note's title there is now a quiet line, "Created 16 Dec · Edited 2h ago". Press it and "Note info" opens below: the full dates, how many words and links the note has, how many notes link to it, and where the file is.

**Files:**

- [`src-tauri/src/dates.rs`](../../src-tauri/src/dates.rs): picks the date to show, from the note or from its file.
- [`src/editor/noteDates.ts`](../../src/editor/noteDates.ts): turns a date into words such as "yesterday".
- [`src/editor/noteCounts.ts`](../../src/editor/noteCounts.ts): counts words and links.
- [`src/editor/NoteInfo.tsx`](../../src/editor/NoteInfo.tsx): the line and Note info.
- [`src/App.tsx`](../../src/App.tsx): asks for the dates at the right moments.

**The one new idea:** *give the clock to the function.* "2h ago" depends on what time it is now, which makes it hard to test. So the function doesn't read the clock itself: it is told what "now" is. A test can then say "it is five past midnight on New Year's Day" and check the answer, on any day of the year.

**Look at this file:** [`src/editor/noteDates.ts`](../../src/editor/noteDates.ts), `ago`.

## Step 3, date settings: dates for your old notes

**What was built:** in Settings you can choose what the two date properties are called. A new button, "Add dates to old notes", gives notes from before FoxNotes their dates too. It first tells you how many notes would change, and afterwards there is an Undo.

**Files:**

- [`src-tauri/src/old_dates.rs`](../../src-tauri/src/old_dates.rs): counts, adds the dates and takes them out again.
- [`src-tauri/src/dates.rs`](../../src-tauri/src/dates.rs): the rule for the names, and which dates a note misses.
- [`src/settings/Dates.tsx`](../../src/settings/Dates.tsx): the fields and buttons.
- [`src/settings/oldDates.ts`](../../src/settings/oldDates.ts): the sentences with the counts.

**The one new idea:** *write down what you are going to do before you do it.* Changing a thousand notes takes a while, and the computer can lose power in the middle. So before each note is changed, one line goes into a small file: which note, what is added and where. After a crash that file still knows about every changed note, so Undo works. It is called a "journal", and databases work the same way.

**Look at this file:** [`src-tauri/src/old_dates.rs`](../../src-tauri/src/old_dates.rs), `add_one`: the line is written first, the note after it.

## Step 3, note list by date: what did I write yesterday?

**What was built:** at the top of the note list there is now "Sort". Choose "Last edited" or "Created" and the newest notes come first, under headings such as "Today", "Yesterday" and "November".

**Files:**

- [`src-tauri/src/dates.rs`](../../src-tauri/src/dates.rs): the rule for a note's dates, now also used for the list.
- [`src-tauri/src/index.rs`](../../src-tauri/src/index.rs): remembers the little that rule needs from each note.
- [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs): gives the app every note's date.
- [`src/noteOrder.ts`](../../src/noteOrder.ts): sorts the notes and picks the headings.
- [`src/App.tsx`](../../src/App.tsx): the "Sort" control and the list.

**The one new idea:** *one rule, one place.* The line under the title and the list must never disagree about a date. So the rule was not copied for the list. Both call the same function, and a test makes a few hundred odd notes and checks that the two answers match.

**Look at this file:** [`src-tauri/src/dates.rs`](../../src-tauri/src/dates.rs), `shown` and `shown_from`.

## Step 8, reopen drawings: go on where you stopped

**What was built:** the Draw screen has "New" and "Open". Pick a drawing from the list, draw more, and Save puts it back in the same files. If the file holds something FoxNotes can't keep, Save makes a new drawing and leaves the old one alone.

**Files:**

- [`src/drawing/psd.ts`](../../src/drawing/psd.ts): reads a PSD and decides whether it can be saved back.
- [`src/drawing/Drawing.tsx`](../../src/drawing/Drawing.tsx): the list, the question about unsaved changes, and Save.
- [`src/drawing/layers.ts`](../../src/drawing/layers.ts): a layer with the old pixels under the new strokes.
- [`src/drawing/strokes.ts`](../../src/drawing/strokes.ts): finds where the pen is in the drawing.
- [`src-tauri/src/vault.rs`](../../src-tauri/src/vault.rs): replaces a file only when that is safe.

**The one new idea:** *an allow-list.* A PSD can hold hundreds of kinds of things. A list of the bad ones would always miss some, and a missed one would be lost at Save. So the list names the few things FoxNotes does know, and everything else counts as "can't keep". When the list is wrong, you get an extra copy and lose nothing.

**Look at this file:** [`src/drawing/psd.ts`](../../src/drawing/psd.ts), `PLAIN_LAYER` and `isPlain`.

## Step 8, layer controls: a drawing that waits for you

**What was built:** each layer can be moved up or down, locked, made see-through and blended with the layers under it. And a drawing you haven't saved is still there after you looked at a note. A dot on "Draw" reminds you, and closing the window asks first.

**Files:**

- [`src/drawing/layers.ts`](../../src/drawing/layers.ts): moves a layer, and refuses changes to a locked one.
- [`src/drawing/Drawing.tsx`](../../src/drawing/Drawing.tsx): the controls, and what happens when the screen is left.
- [`src/drawing/psd.ts`](../../src/drawing/psd.ts): writes the lock into the PSD and reads it again.
- [`src/App.tsx`](../../src/App.tsx): keeps the drawing, shows the dot and asks before closing.

**The one new idea:** *hidden is not the same as gone.* Normally FoxNotes throws a screen away when you leave it, which frees memory. A drawing with unsaved strokes exists only in that screen, so throwing it away would lose them. Now the screen stays but is not shown, only for as long as something in it is unsaved. The rule is written once, where the Draw screen is placed on the page, so a new screen added later can't forget it.

**Look at this file:** [`src/App.tsx`](../../src/App.tsx), `keptDrawing`.

## Step 1, first Android build: the same code in another box

**What was built:** the first FoxNotes file for a phone, an `.apk`. It hasn't been started on a phone yet, and it can't open a vault yet.

**Files:**

- [`src-tauri/gen/android/`](../../src-tauri/gen/android): the Android project that Tauri made.
- [`src-tauri/gen/android/app/src/main/AndroidManifest.xml`](../../src-tauri/gen/android/app/src/main/AndroidManifest.xml): what the app tells Android about itself, such as its name and permissions.

**The one new idea:** *cross-compiling.* Your PC and your phone have different kinds of processors, and a program made for one can't run on the other. The Rust "targets" you installed let this PC make programs for the phone's processor. The screens needed no change: they are web pages, and Android can show those too.

**Look at this file:** [`src-tauri/src/lib.rs`](../../src-tauri/src/lib.rs), the line with `mobile_entry_point`: where the Android app starts the Rust code.

## Next

Back to the [course start](README.md).
