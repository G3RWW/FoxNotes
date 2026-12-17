# FoxNotes progress

What has been done, and what to do on the next launch. Read after [FEATURES.md](FEATURES.md); update at the end of each working session.

- Last updated: 2026-12-17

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

## Next launch: do these in order

1. **Prove the risky parts before building the app.** Make three small throwaway tests:
   - A minimal Tauri app that draws with a pen and logs `pointerEvent.pressure`, run on the Windows 11 PC (Wacom with Windows Ink on) and on the Android device.
   - Write a two-layer PSD from code and open it in Photoshop, Clip Studio Paint, Paint Tool SAI and Krita; check that layers, names and blend modes survive.
   - Write a `.base` file from code and open it in Obsidian; check that the table view shows.
   If a test fails, update FEATURES.md and the affected screens before going further.
2. **Answer the open questions** in FEATURES.md that block code: how notes sync between devices, and where the encryption key is kept.
3. **Start the app:** set up the Tauri project (Windows 11 and Android targets) with the core loop first: open a vault folder, list notes, edit and autosave Markdown, follow wikilinks. Move features to **Built** in FEATURES.md as they land.
4. **Smaller design work, any time:**
   - Phone and tablet screens still missing: table view, focus mode, split view, code/maths/table editing, import, property types, note icons.
   - Light-theme versions of the screens (the canvas shows Nature Fox dark; the Appearance screens show all four themes).
   - Pick the map tile source.
   - Palm rejection and speed-based pressure are behaviour, to settle during the pen test.

## Checking the canvas layout

Download the canvas artboards and its runtime (`artifact-type/dc-runtime.js`, saved as `support.js`) into one folder, then run:

```sh
sh tools/canvas-check/run.sh <that folder>
```

It needs Chrome and Git Bash. Known, intended flags: literal `{{date}}`/`{{title}}` text in the template screens, an ellipsis in the calendar view, and a footnote under the edge of the scrolling reading view.
