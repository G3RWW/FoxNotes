# FoxNotes build handoff

Status: active
PC: Umbra
Updated: 2026-12-18T09:00:00Z
WIP branch: none

## Where the build is
Build step 4 (find and navigate), chunk 1 done: the Ctrl P quick switcher (PR #31). Steps 1–3 are done on Windows; step 2 and step 3's Android parts wait on the owner's Android setup.

## Next action
Step 4, chunk 2: a link index in Rust. Scan each note for `[[wikilinks]]`, `![[embeds]]` and `#tags`, keep it in `OpenVault` next to the note index, and expose it through a command. Then Ctrl+click a wikilink to open its note, and show a backlink count on the note. Start from `src-tauri/src/index.rs` and `src-tauri/src/commands.rs`.

## Notes
- Android is still waiting on the owner: Android SDK/NDK, licences, the phone, the signing key, and the SAF speed test on 2,000 notes (PROGRESS.md "Waiting on owner").
- Windows checks: `cargo test` (11), clippy, rustfmt, Biome, tsc, Vitest (11) all pass on main at 0bd99ca.
- The two browser-pane checks used a mocked backend; the real app has been started and reopens a seeded vault, but typing and clicking in the native window have not been tried by hand.
- Open decisions in FEATURES.md (sync method, encryption key, reading `.obsidian`) are still open.
