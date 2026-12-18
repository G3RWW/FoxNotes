# FoxNotes build handoff

Status: free
PC: Umbra
Updated: 2026-12-18T21:22:17Z
WIP branch: none

## Where the build is
Build step 8 (heavier features), chunks 1–10 done and merged to main (latest: PR #72, pictures on moodboards). Chunk in progress: none. Remaining step 8 work, in order: moodboard scale and rotate (±15°, reset), then colour swatches, then the rest of the moodboard, then capture and share, widgets, locked notes, export and import, device calendar. Map waits on the owner. Steps 1–7 are done (step 2 and step 3's Android parts wait on the owner's Android setup).

## Next action
Step 8, moodboard chunk 11: scale and rotate cards in `src/moodboard/Moodboard.tsx` (rotation is a `rotate` in the card's transform, the angle stored in a FoxNotes-only key on the card, since JSON Canvas 1.0 has no rotation field; the key is `x-rotate`, which Obsidian keeps). Read PROGRESS.md "Next launch" first.

## Notes
- Nothing is unpushed. Main is at c6d4764 and has every merged chunk; no build branches are open.
- Waiting on owner (PROGRESS.md "Waiting on owner"): the map tile source (a local PMTiles file or an online service); Android SDK/NDK and the phone; the Android signing key; the app id `app.foxnotes.notes`; the reminders due-date decision.
- Packages installed and merged: `ag-psd` 34.2.8, `maplibre-gl` 6.22.0, `pmtiles` 4.5.0.
- Open question: does Obsidian's attachment setting live in `.obsidian` (reading it is not allowed without owner approval), so pictures and drawings currently go in the vault root.
- Untested in the real app window: PSD opening in Photoshop / Clip Studio / SAI; the drawing save path through real IPC; pictures dropped in the real window.
