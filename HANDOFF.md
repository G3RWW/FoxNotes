# FoxNotes build handoff

Status: active
PC: Umbra
Updated: 2026-12-29T07:21:35Z
WIP branch: none

## Where the build is
Step 8 (heavier features): chunks 1–29 are merged. What is left of it waits on the owner (map, locked notes, Android widgets and phone calendar). The build went back to a leftover of step 3, note dates: `created` / `updated` are written automatically (PR #95) and notes keep their line endings (PR #96). Chunk in progress: none.

## Next action
Step 3, note dates: show "Created 16 Dec · Edited 2h ago" under the note's title (`docs/dates-journal-calendar.md` section 1). After that, in Settings: the names of the date properties, and dates for old notes with a preview and undo. Then the "later" items in PROGRESS.md, then step 9.

## Notes
- Nothing is unpushed. Main is at 248a16a and has every merged chunk; no build branches are open.
- Usage limits are the account's, not the PC's. At the handoff: 5-hour 58% (resets 2026-12-28 15:10 UTC), weekly 17%. The loop does no work from 60% of the 5-hour limit and stops at 40% of the weekly one.
- Last checks on main's code: cargo test 164, Vitest 142, clippy, fmt, Biome and build all pass.
- Waiting on owner (full list in PROGRESS.md): Android setup, how locked notes are protected, the map tile source, the reminders due-date format, the app id `app.foxnotes.notes` before the first release.
- Android setup is per PC. On Umbra the SDK and NDK are installed; the environment variables, the Rust targets and Developer Mode were still to do.
- Not tried in the real app window: note dates (use a copy of a vault), Meeting note, a real `.ics` calendar, a real Notion export, the PDF, export and import dialogs, Win+Alt+N, the clipboard and screenshots.
