# Obsidian compatibility plan

FoxNotes and Obsidian must be able to open the same vault, at the same time, on any device, without either app breaking the other's work. This document says what "compatible" means, what is already done, and how the hard parts will work.

Design screens for the flows below live on the **Android** page of the design canvas ("Conflict and rename").

## Ground rules

These are non-negotiable and every change is checked against them.

1. **Files are the only truth.** No database, no copies. Anything FoxNotes keeps (search index, link index) is a cache that can be deleted and rebuilt from the files.
2. **Never write inside `.obsidian/`** or any hidden folder (`.trash/`, `.git/`, …). FoxNotes may *read* Obsidian's settings there, never change them.
3. **Opening and saving a note without editing it changes nothing.** Same bytes: line endings, BOM, trailing newline, frontmatter order, quoting and comments all preserved.
4. **Never lose text.** If FoxNotes and something else both changed a note, keep both versions until the user decides.
5. **Write what Obsidian would write.** Links, properties and new files follow the vault's own Obsidian settings, so a note edited in FoxNotes looks like it was edited in Obsidian.

## Status today

| Area | Status |
|---|---|
| Read/write plain `.md` files in the vault folder | Built |
| Ignore hidden folders; refuse non-`.md` and `..` paths | Built, tested |
| Atomic save (temp file + rename) | Built |
| Links saved as `[[Note]]` / `[[Note\|shown text]]` | Designed |
| Tags, status, due as frontmatter by tapping | Designed |
| Auto-find vaults on first launch | Designed |
| Everything below | Planned |

## Phase 1: must have before real use

### 1.1 Changes made outside FoxNotes (conflicts)

Obsidian, Obsidian Sync, iCloud, Syncthing or git can change a note while FoxNotes has it open. Today FoxNotes would overwrite those changes on its next autosave. This is the biggest data-loss risk.

**How it works**

- When a note is opened, remember its **base**: the text, its hash and its modified time.
- **Watching:** on desktop, watch the vault with the `notify` crate. On Android, re-check open notes' modified time when the app returns to the foreground, and every few seconds while a note is open (cheap `stat`, no full read).
- **Ignore our own writes:** remember the hash FoxNotes last wrote; an event for a file whose content hash matches it is ours.
- **Check before every save:** if the file on disk no longer matches the base, do not write. Go to "both changed" below.

**What the user sees**

| Situation | Behaviour |
|---|---|
| Note changed outside, no unsaved edits in FoxNotes | Reload silently. Keep cursor and scroll. A dot blinks once (same as "saved"). |
| Both changed, edits touch different lines | Merge automatically (three-way merge against the base). Toast: "Merged changes from another app" with **Undo**. |
| Both changed, same lines | Banner on the note: "This note also changed in another app." Buttons: **Review**, **Keep both**. Autosave pauses for this note only. |
| Review | Side-by-side (desktop) or stacked (phone) view of the two versions; pick per change, or take one whole version. |
| Keep both | FoxNotes saves its version as `Note (FoxNotes 2026-12-16 1432).md` next to the original and links it from the banner. Nothing is lost. |
| Note deleted outside | Banner: "This note was deleted in another app." **Restore** writes FoxNotes' copy back; **Close** discards it. |
| Note renamed outside | Follow the rename if the watcher reports it; otherwise treat as delete + new file. |

Sync tools also create their own conflict copies (for example `Note (conflicted copy).md`). FoxNotes shows them in the list with a small "conflict copy" label so they are easy to find and remove.

**Tests:** scripted scenarios against a temp vault: external edit while idle, while typing, same-line edit, delete, rename, rapid repeated writes (sync tools often write twice).

### 1.2 Android vault access

Obsidian on Android usually keeps vaults in shared storage (for example `Documents/`). The current Rust code uses normal file paths, which Android only allows with special permission.

**Options**

| Option | Pros | Cons |
|---|---|---|
| A. Storage Access Framework: user picks the vault folder once (`ACTION_OPEN_DOCUMENT_TREE`), FoxNotes keeps a persistent permission | Play Store friendly, no scary permission, standard Android behaviour | Slower than plain file access for big vaults; needs a native Kotlin plugin; no file watching |
| B. "All files access" (`MANAGE_EXTERNAL_STORAGE`) | Same Rust code as desktop, fast | Play Store restricts this permission and requires a declaration; feels invasive |
| C. Vault inside FoxNotes' own app folder | Simple | Obsidian can't see it, so not really compatible |

**Plan:** go with **A**. Build a small Tauri plugin in Kotlin that lists, reads, writes and renames files through `DocumentsContract` queries (not the slow `DocumentFile` helper), and expose the same `list_notes` / `read_note` / `write_note` commands so the frontend doesn't care which platform it's on.

**Spike first (before more UI work):** open a 2,000-note vault through SAF on a mid-range phone and measure list time, read time and save time. Target: note list under 300 ms after the first load, save under 50 ms. If SAF can't get close, revisit **B** for direct-download builds only.

First-launch design changes on Android: "found your vaults" becomes "Pick your vault folder" with a short explanation, since Android can't scan for folders without permission. Desktop keeps auto-discovery (reading Obsidian's own vault list where available; to verify per OS).

### 1.3 Rename and move without breaking links

Obsidian updates every link to a note when you rename or move it (setting: "Automatically update internal links"). FoxNotes must do the same.

**How it works**

- Keep a **link index** in Rust: for every note, the links it contains and where. Build it at startup in the background (cheap regex scan, not a full Markdown parse) and update it on every save and watcher event.
- On rename or move:
  1. Find every note that links to the old name.
  2. Rewrite only the link target, keep the shown text: `[[Old|my words]]` → `[[New|my words]]`; `[[Old]]` → `[[New|Old]]` only if the user wants the old wording kept (default: `[[New]]`).
  3. Write the link format the vault uses (see 2.1).
  4. Rename the file last.
- **What the user sees:** rename the title in place. Sheet: "Update 4 links in 3 notes?" with the list, **Rename** as the main button. Toast after: "Renamed, 4 links updated" with **Undo** (undo reverts every file it touched).
- If the vault has automatic link updates turned off in Obsidian, follow that and only rename the file, telling the user how many links now point nowhere.

**Status:** built on Windows with the sheet and Undo; wikilinks and embeds only, Markdown links not yet (2026-12-18).

**Tests:** rename with links in many folders, with aliases, with heading links (`[[Old#Part]]`), with embeds (`![[Old]]`), and with Markdown links (`[x](Old.md)`).

## Phase 2: write like Obsidian

### 2.1 Read the vault's Obsidian settings (read-only)

Read these from `.obsidian/` when a vault opens, and fall back to Obsidian's defaults if missing. Setting names below must be checked against a current Obsidian vault before use.

| Setting | Used for |
|---|---|
| `app.json` → new link format (shortest / relative / absolute) | How link targets are written |
| `app.json` → use Markdown links instead of wikilinks | `[[Note]]` vs `[Note](Note.md)` |
| `app.json` → default location for new notes, attachment folder | Where "Create note" and pasted images go |
| `app.json` → automatically update internal links | Rename behaviour (1.3) |
| `app.json` → deleted files (system trash / `.trash` / delete) | What Delete does |
| `daily-notes.json` → folder, date format, template | The "Today" note |
| `types.json` → property types | Showing the right picker per property (date, checkbox, list…) |

### 2.2 Resolving links the way Obsidian does

- `[[Name]]` matches a note by file name anywhere in the vault. When two notes share a name, write the **shortest path that is unique** (`[[Work/Plan]]`), as Obsidian does with the default setting.
- Also match `aliases:` from frontmatter, both for following links and for link suggestions.
- Case: match file names case-insensitively, like Obsidian on Windows and macOS.
- Links to missing notes are fine (they're Obsidian's "unresolved links"); show them in grey with a dashed underline, and tapping one offers "Create note".

**Tests:** a fixture vault with duplicate names, nested folders and aliases, plus a table of expected results checked by hand against Obsidian once.

### 2.3 Link types

| Syntax | Phase |
|---|---|
| `[[Note]]`, `[[Note\|text]]` | 1 |
| `[[Note#Heading]]` | 2: picker gets a second step "Link to a heading?" |
| `[[Note#^block]]` | 3: show and follow; creating block IDs later |
| `![[Note]]`, `![[image.png]]` embeds | 2: show images inline; note embeds as a collapsed preview |
| `[text](Note.md)` Markdown links | 2: read, follow and rename; written only if the vault prefers them |

### 2.4 Properties and tags without reformatting

Tapping tags and status (see design) must edit the YAML **surgically**:

- Change only the lines for the property that changed. Keep key order, quotes, comments, blank lines and list style (`tags: [a, b]` vs block list).
- If the frontmatter is invalid YAML, don't touch it; show "Properties can't be edited here" and leave the text editable.
- Tags: frontmatter `tags:` plus inline `#tags` in the text, including nested tags like `#project/fox`. Tag chips show both; tapping adds to frontmatter.
- Respect property types from `types.json`.

## Phase 3: show Obsidian's extra Markdown nicely

These are already safe (stored as plain text and never changed), but should display well:

- Callouts (`> [!note]`), `==highlights==`, `%%comments%%` (hidden in reading view), math (`$…$`, `$$…$$`), footnotes, task lists with custom statuses.
- Canvas (`.canvas`): opened and edited on the Boards screen; keys FoxNotes does not know are kept.
- Other non-note files: listed as "open in Obsidian", never edited.

## File-level details

- **Line endings and encoding:** detect per file (LF/CRLF, BOM) and write back the same.
- **File names:** block characters Windows/Android can't store (`\ / : * ? " < > |`) and characters that break links (`# ^ [ ] |`) when creating or renaming, with a clear message.
- **Big vaults:** list and link index must handle 10,000 notes; index in the background, list shows as soon as names are read.

## Verification

- **Round-trip test:** open and save every file of a copied real vault with no edits; every file must be byte-identical.
- **Fixture vaults** in `src-tauri/tests/vaults/` covering duplicates, aliases, all link types, odd YAML, CRLF files, unicode names.
- **Manual check with Obsidian open** on the same vault for each phase: edit in both, rename in both, delete in both.

## Order of work

1. Android SAF spike (1.2): decides the file layer for every platform.
2. Conflict handling (1.1) and the round-trip test.
3. Link index + rename (1.3).
4. Obsidian settings + link resolution (2.1, 2.2), then link types and properties (2.3, 2.4).
5. Extra Markdown display (3).
