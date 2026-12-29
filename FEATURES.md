# FoxNotes features and decisions

The single list of every feature idea, its status, and the decisions behind it.
Read this before working on FoxNotes; update it when a feature or decision changes (see [CLAUDE.md](CLAUDE.md)).

- Design canvas: [FoxNotes app design](https://claude.ai/artifact/Neyih8KJV5qXChYPw44D1C) (pages: Web, Windows 11, Android, Android tablet)
- Last updated: 2026-12-29 (layer controls)

Status key: **Built** = code exists (platforms named) · **Designed** = on the design canvas · **Planned** = agreed, not designed yet · **Dropped** = decided against

## Product decisions

| Decision | Why |
| --- | --- |
| Works on an Obsidian vault: plain `.md` files, `[[wikilinks]]`, `![[embeds]]`, YAML frontmatter, `#tags` | Notes open in both FoxNotes and Obsidian |
| Never touch the `.obsidian/` folder; FoxNotes keeps its own settings (bookmarks, snapshots) elsewhere | Don't break the user's Obsidian setup |
| Built with Tauri 2, SolidJS 2, Vite 8, TypeScript 7 and CodeMirror 6; versions and what to avoid are in [TECH.md](TECH.md) | Light, fast native shell using the system webview; researched 2026-12-17 |
| The app must feel instant and smooth and use as few resources as possible: open to an editable note in under 1 s on PC and 1.5 s on Android, 60 fps scrolling, no typing lag, near-zero CPU when idle, small memory and installer. Budget in TECH.md; breaking it is a bug | Owner priority from the start: load time and smoothness matter most |
| Load only what a screen needs: editor, graph, map, drawing, moodboard and exporters are loaded on first use | Keeps startup and memory low |
| No background work while idle: file watching on desktop, re-check on resume on Android, reminders through the OS scheduler | Battery and CPU |
| Target platforms: Windows 11 and Android first; web also designed | Devices the owner has |
| Every feature works on every device (PC, Android phone, tablet, web). Only the controls change (shortcuts become gestures on touch) | Owner wants to work on any note from any device |
| FoxNotes is for the owner first; sharing with others may come later | Personal app, not a product yet |
| Linux pen pressure is not a priority | WebKitGTK reports no pen pressure; not a target |
| Drawings saved as **PSD** (layered working file) + a flattened **PNG** next to it for Obsidian | PSD opens in Photoshop, Clip Studio Paint, Krita, GIMP; Obsidian can only show the PNG |
| A reopened drawing is saved in place only when nothing would be lost: FoxNotes' own file name, only parts FoxNotes writes, and unchanged since it was opened; otherwise Save makes a copy | Other drawing apps put things in a PSD that FoxNotes can't keep, and the original must survive |
| Drawing effects stay as FoxNotes settings per layer; the PSD gets only layer pixels, opacity and blend mode | PSD effect support differs between apps |
| Moodboards saved as JSON Canvas (`.canvas`) | Obsidian's open format, opens in Obsidian |
| Database views saved as Obsidian Bases (`.base`), built from note frontmatter | Views open in Obsidian; board, gallery and calendar are FoxNotes extras that Obsidian shows as a table |
| Raster pictures are never converted to vector; rotation only changes how they're shown | Owner requirement |
| A moodboard card's angle is saved as the extra key `foxnotes-rotation` in the `.canvas` file | JSON Canvas 1.0 has no rotation; Obsidian shows the card upright |
| A colour swatch on a board is a text card holding its hex code, with the standard `color` field | Obsidian can open it |
| Copy Obsidian's ideas, never its code or look | Obsidian is proprietary |
| Every note records `created` and `updated` in its frontmatter, written in the same save as the text; old notes are never bulk-edited without a preview and undo. A missing `created` is not guessed when an old note is edited, and a note that already has another common name for these dates (such as `modified` or `date created`) keeps it. Dates for old notes come from the file's times, and the file's modified time is put back after writing | Obsidian has no reliable created/edited dates; file times are reset by sync tools. Without putting the time back, every old note would look edited today |
| The first-launch tutorial practises on an in-memory sample note that is never saved unless the owner taps "Keep this note" | Learning must not touch the vault |
| Device calendar events are read-only and never copied into the vault; only a "Meeting note" the owner creates is saved | Keep the vault plain notes; no calendar sync to manage |
| Calendar events come from `.ics` files the owner picks. The list of files stays on the PC, not in the vault, and the files are only read | Windows does hand its calendar to an ordinary program, but it is empty: the Mail and Calendar app that filled it was retired, and the new Outlook doesn't seem to |
| A meeting note is linked to its event by the properties `event` (the title) and `start` | Obsidian shows them, and the link still works after renaming or moving the note. Each time of a repeating event has its own note. An event that gets another time or title loses its link |
| No separate proof tests for pen pressure, PSD output or `.base` files; each is checked when its feature is built | Owner's choice (2026-12-17): start building directly |
| Quick captures go to one note per day, `inbox/YYYY-MM-DD capture.md` | Quick jottings don't litter the vault |
| Screenshots use Windows' own snipping tool | Familiar, and no screen-grabbing code of our own |
| The web clipper is a bookmark and a `foxnotes://` link that only fills the capture window | Works in every browser, no extension to publish, and no website can write to the vault |
| An export is complete or it fails: a file that can't be read stops it and no zip is left | People keep the zip as a backup |
| A PDF export loads nothing from the web: web pictures become links, and scripts are off | Notes can hold text clipped from websites, and exporting must not tell those sites anything |
| An import never overwrites: a folder is copied into a new folder of its own, a text file into a new note in `inbox/`, and a failed import leaves nothing visible behind | Trying an import can't harm the notes already there, and it is easy to delete again |
| What isn't clearly understood in a Notion export stays exactly as Notion wrote it | A wrong guess would change someone's notes without them noticing; text that was left alone can still be fixed by hand |
| A note that can't be read (not UTF-8, or locked) stays in the list and is never written over; a rename that would need to change it is refused | One bad file must not hide the other notes or lose its own content |

## Core

| Feature | Status |
| --- | --- |
| Open a vault folder, read and write `.md` directly | Built (Windows: picker, note list, read/write commands, file watcher); Android waits on SAF |
| Wikilinks, embeds, frontmatter, tags kept intact | Built for links and tags (Windows: indexed; Ctrl+click follows links; tags in the sidebar) |
| Launch animation, onboarding / vault picker | Welcome screen Built (Windows: logo, one-line pitch, Open vault, rises in); auto-find vaults Designed |
| First-launch tutorial: hands-on 5-step tour (link, @, properties, undo, find), skippable, replay from Settings | Designed (Windows, Android phone, web) |
| Vault switcher, vault missing, folder access lost and regrant | Designed |
| Start page, note list, folders | Designed |
| New note, daily note | Built (Windows: Untitled.md at the vault root; Today opens YYYY-MM-DD.md at the root, created on the first keystroke; Obsidian's defaults until the settings question is decided) |
| Settings, keyboard shortcuts, right-click menu | Designed |
| Motion rules and transitions per platform | Built on Windows for pop-ups and views (fades under 250 ms, opacity and transform only, off with reduce-motion); per-platform tuning Designed |

## Find and navigate

| Feature | Status |
| --- | --- |
| Quick switcher (Ctrl P) | Built (Windows: fuzzy names, folder hint, keyboard only) |
| Command palette (Ctrl Shift P) | Designed |
| Full-text search and empty state | Built (Windows: Ctrl Shift F, all words per line, opens the note; no jump to line yet) |
| Tags view | Built (Windows: Notes/Tags switch in the sidebar, tag counts, pick a tag to filter notes incl. nested) |
| Bookmarks: notes, headings, saved searches (Ctrl D) | Designed (Windows, Android phone) |
| Graph view: local depth, whole vault, filters, zoom | Whole vault, zoom, click to open Built (Windows); local depth, filters Designed |

## Write

| Feature | Status |
| --- | --- |
| Editor with autosave | Built (Windows: plain Markdown editor, saves 500 ms after typing stops and on close); designed chrome to come |
| Reading mode (Ctrl E) | Designed |
| Outline | Designed |
| Properties panel | Designed |
| Templates from `templates/` with `{{date}}`, `{{title}}` (Ctrl Alt T) | Designed (Windows, Android phone) |
| Slash commands (`/` writes plain Markdown) | Designed (Windows, Android phone) |
| Word count, characters, reading time, selection count | Designed (Windows, Android phone) |

## Links

| Feature | Status |
| --- | --- |
| Link picker for selected words (Ctrl K), select words to link | Designed |
| Drag a note onto text to link | Designed |
| Link preview on hover | Designed |
| Link to a missing note (create it) | Designed |
| Backlinks | Built (Windows: count under the note, hover lists them); full panel Designed |
| Outgoing links and unlinked mentions | Designed (Windows, Android phone) |
| Rename and update links | Built (Windows: "Update N links in M notes?" sheet, wikilinks, embeds and moodboard cards updated, then the file; Undo reverts all; Markdown links and links inside text cards not yet) |

## Organise and safety

| Feature | Status |
| --- | --- |
| Move to folder, note actions (long-press) | Designed |
| Delete with undo | Built (Windows: Delete in the top bar, Undo until the next delete; no recycle bin yet) |
| Conflict review when a note changed in Obsidian / on disk | Designed |
| File recovery: snapshot every 5 min, kept 7 days, diff, restore (undoable), stored outside the vault | Designed (Windows, Android phone) |

## Android extras

| Feature | Status |
| --- | --- |
| Share into FoxNotes | Designed |
| Home-screen widgets | Designed |
| Image viewer | Designed |

## Drawing

| Feature | Status |
| --- | --- |
| Pen input with pressure and tilt (Windows Ink, Android stylus) | Pressure Built (Windows: Draw screen, every coalesced pen point); tilt Designed; not yet tried with a real pen |
| Tools: pen, highlighter, eraser, lasso, text box, insert picture | Designed (Windows, Android tablet, Android phone) |
| Colours, pen width, pressure on/off | Built (Windows: theme ink plus 7 fixed colours, width, pressure on/off); custom colour picker not yet |
| Layers: show/hide, lock, reorder, blend mode, opacity, add | Built (Windows: all of them, for the active layer; a locked layer refuses strokes, Clear and Undo; the lock is the PSD's own "Lock all") |
| Per-layer effects: drop shadow, blur, colour adjust | Designed |
| Save as PSD + PNG copy for Obsidian, and open it again | Built (Windows: Save writes the layered PSD beside the flattened PNG; New and Open, with a list of the drawings; later saves replace the same two files; an unsaved drawing stays while other screens are open, and closing the window asks about it) |
| Drawing embedded in a note as PNG, "Edit layers" opens the PSD | Designed (Windows) |
| Palm rejection: ignore touch while the pen is down | Built (Windows) |
| Speed-based pressure when the pen reports none | Planned |
| Android phone drawing screen | Designed |

## Moodboard

| Feature | Status |
| --- | --- |
| Board with raster pictures, free move, scale, rotate | Pictures shown, free move (drag or arrow keys), scale and rotate Built (Windows) |
| Rotate controls (±15°, reset) | Built (Windows); Designed (Android phone, Android tablet) |
| Text cards, link cards to notes, group frames | Built (Windows: add text cards, note cards that open their note, and named groups that move with their contents; all card types shown) |
| Colour swatches taken from the pictures | Built (Windows: "Colours from pictures" shows up to 5; click one to add it as a card); Designed (Android phone, Android tablet) |
| Drop images onto the board (saved to the vault's attachments folder) | Built (Windows: drop or "Add pictures"; saved at the vault root until the `.obsidian` question is answered) |
| Delete cards, with Undo | Built (Windows: "Delete card", or Delete / Backspace on a card; "Undo delete" brings back the last one with its lines; a group loses only its frame); Android planned |
| Moodboard on Android tablet and phone | Designed |

## Design gaps (from the review)

| Item | Status |
| --- | --- |
| Web and Windows editor screens are not interactive | Planned (owner said not now) |
| Themes: Nature Fox and Space Fox, each dark and light; Appearance settings and theme overview | Built (Windows: Settings › Look switches all four, kept per device); full Appearance screen Designed |
| Use Doto only for logo and short headings; note titles in Inter | Designed (all screens) |
| Web page missing a links section (backlinks, rename, delete with undo) | Planned |
| iOS and macOS screens | Not decided |
| Design system with shared colour and type tokens | Designed (DESIGN.md tokens) |

## Notion views and page look

Notion's features taken on, except collaboration, AI, and relations, rollups and formulas.

| Feature | Status |
| --- | --- |
| Table view of notes with properties as columns | Built (Windows: Table in the sidebar, every note with its properties, click a header to sort; Save writes `{name}.base` with columns and sort; saved views listed on the Table and open with their columns and sort); filters and editing cells not yet |
| Board view, grouped by a property (e.g. `status`) | Built (Windows: Table › Layout › Board by any property; drag a card or use its Move menu to change the value in the note; saved in `.base` as a `foxnotes-layout` key); Android Designed |
| Gallery view, notes as cards with a cover image | Built (Windows: Table › Layout › Gallery, covers loaded when shown); Android Designed |
| Calendar view, notes placed by a date property | Built (Windows: Table › Layout › Calendar by any all-date property, month grid with ‹ ›, today outlined); Android Designed |
| Timeline view, notes placed by start and end dates | Designed (Windows, Android phone) |
| Map view, notes placed by a `place` property | Designed (Windows, Android phone) |
| Covers and icons, stored in frontmatter (`cover:`, `icon:`) | Covers Built in the gallery (`[[img.png]]` or a path; web addresses ignored); icons Planned |

## Capture

| Feature | Status |
| --- | --- |
| Quick capture into the inbox | Built (Windows: Ctrl Shift N, the Capture button, or Win Alt N from any app opens a small window; Paste clipboard adds copied text or a copied picture; Screenshot adds a snip; Ctrl Enter adds the text to today's `inbox/YYYY-MM-DD capture.md`); Android planned |
| Voice note, with optional dictation into text | Designed (Android phone) |
| Scan a document with the camera into a picture or PDF in the note | Designed (Android phone) |
| Clipboard to note | Built (Windows: Paste clipboard in quick capture: text, or else a picture, saved as a PNG at the vault root; the clipboard is read only when it is pressed); Android phone designed |
| Screenshot to note (Windows) | Built (Windows: Screenshot in quick capture opens Windows' snipping tool; the snip is saved as `Screenshot YYYY-MM-DD HHMMSS.png` at the vault root and linked in the text) |
| Global capture shortcut (Windows) | Built (Windows: Win Alt N, while FoxNotes is running; off when another program has the key) |
| Web clipper: save a page as a note with its link and title | Built (Windows: a "Clip to FoxNotes" bookmark, set up in Settings, puts the page's title, link and selected text in the capture window; long selections are shortened); Android via share designed |

## Tasks and time

| Feature | Status |
| --- | --- |
| Checklists collected across notes into a Today view, with due dates | Built (Windows: Tasks view grouped Overdue / Today / Upcoming / No date; tick to mark done in the note; `📅 YYYY-MM-DD` read as due; setting a due date not yet) |
| Reminders and notifications for tasks and daily notes | Designed (Windows, Android phone); build waits on the task due-date question |
| Natural-language dates in text ("next Monday" becomes a date property) | Designed (Windows, Android phone) |
| Created and edited dates recorded automatically in every note (`created`, `updated`), shown under the title, Settings › Dates | Built (Windows: written in the same save as the text, with the switch "Record dates in notes"; the properties at the top of a note are folded to one row in the editor; the line of dates under the title opens Note info; the names of the two properties can be chosen; "Add dates to old notes" shows a count first and can be undone; the note list can be sorted by Name, Last edited or Created, under date headings). Android phone Designed |
| Journal: diary feed of daily notes, week strip, quick-add timestamped line, On this day, yesterday/tomorrow, optional mood | Feed, Yesterday / Tomorrow, quick-add and On this day Built (Windows: newest 30 with date and preview, Write today; day buttons on any daily note; quick-add appends `- HH:MM text` to today; On this day links to the same date in past months and years); week strip and mood Designed (Windows, Android phone, web) |
| Device calendar events on calendar days (read-only) with "Meeting note" | Calendar screen with events from `.ics` files Built (Windows: month grid with journal dots and events, day panel, repeating events, time zones). "Meeting note", and the notes created or last edited on the day, Built (Windows). Android phone Designed |

## Files and attachments

| Feature | Status |
| --- | --- |
| Viewers for PDF, audio and video inside notes | Designed (Windows; PDF on Android phone) |
| Export a note or the vault to PDF, HTML or zip | Zip of the vault or one folder Built (Windows: from Settings, everything except hidden folders such as `.obsidian/`); HTML Built (Windows: a zip with one page per note, links kept, comments left out, opens offline from `index.html`); PDF of the open note Built (Windows: plain print style, A4, web pictures become links); PDF of a folder or the vault, PDF in the current theme, one note as HTML or zip, and export on Android phone Designed |
| Import from Notion export, Markdown folders and plain text | Built (Windows: from Settings; a Notion "Markdown & CSV" zip goes into a new folder `Notion import`, with links, properties and callouts converted; a folder is copied into a new folder in the vault; `.txt` files become notes in `inbox/`) |

## Writing extras

| Feature | Status |
| --- | --- |
| Focus mode and typewriter scrolling | Designed (Windows) |
| Code blocks with syntax highlighting | Designed (Windows) |
| LaTeX maths | Designed (Windows) |
| Tables with a grid editor | Designed (Windows) |
| Spell check in several languages | Designed (Windows) |
| Split view: several notes side by side | Designed (Windows) |

## Privacy

| Feature | Status |
| --- | --- |
| Lock a single note with fingerprint or Windows Hello | Designed (Windows, Android phone) |
| Encrypt selected notes so they stay unreadable in the vault files | Designed (Windows) |

## Organise extras

| Feature | Status |
| --- | --- |
| Saved searches as smart folders | Designed (Windows, Android phone) |
| Autocomplete for tags and property values | Designed (Windows, Android phone) |
| Property types: date, number, select, checkbox | Designed (Windows) |

## Dropped

| Idea | Why |
| --- | --- |
| SVG as the drawing format | Needed raster, layers and effects; replaced by PSD + PNG |
| OpenRaster (`.ora`) as the working file | Photoshop and probably Clip Studio Paint can't open it |
| Excalidraw as the drawing format | Only shows in Obsidian with the plugin installed |
| Obsidian Sync, Publish, community plugins | Out of scope |
| Notion collaboration, comments, permissions, forms, publishing | Not wanted for a personal app |
| Notion AI | Paid add-on; cloud dependency |
| Notion relations, rollups and formulas | Complex, hard to keep compatible with Obsidian; revisit later |

## Open questions

- How should a single task carry a due date? FoxNotes reads the Obsidian Tasks plugin form `📅 2026-12-20` today (so existing vaults work); choose whether FoxNotes also writes that form or something else.
- May FoxNotes read (never write) `.obsidian/app.json` and `daily-notes.json` to follow the vault's link and daily-note settings automatically? CLAUDE.md forbids reading `.obsidian/` today, so until decided these are FoxNotes settings.
- Check that Obsidian keeps the unknown `foxnotes-rotation` key when it saves a board.
- May FoxNotes fetch a calendar from its web address (Google and Outlook offer a private one), so events stay up to date without a new export? It would be the app's first own use of the internet.
- Reading the Windows calendar doesn't need package identity (checked 2026-12-28: `AppointmentManager` with `AllCalendarsReadOnly` works from an unpackaged program), but it had no events in a whole year, so FoxNotes doesn't use it.
- Android reminders must use inexact alarms (Play forbids exact alarms for notes apps), so they can fire a few minutes late.

- Do Clip Studio Paint and Paint Tool SAI import FoxNotes PSD layers correctly? Check when PSD export is built.
- Does pen pressure reach the Tauri webview on the owner's Windows 11 PC and Android device (Wacom needs "Use Windows Ink" on)? Check when drawing is built.
- How notes sync between devices: a folder-sync tool (OneDrive, Dropbox, Syncthing) or FoxNotes' own sync.
- Where the encryption key is kept, and what happens if it's lost; and whether locked notes are encrypted or only hidden behind Windows Hello.
- Phone and tablet layouts still missing for: table view, focus mode, split view, code/maths/table editing, import, property types, icons.
- Where map tiles come from (needs internet; which provider), and whether places can be picked offline.
- Whether Journal gets its own slot in the Android bottom bar (today NOTES · TAGS · VAULT), or stays reached from Home and Today.
- Plans for the newest features: [docs/dates-journal-calendar.md](docs/dates-journal-calendar.md) and [docs/obsidian-compatibility.md](docs/obsidian-compatibility.md).
