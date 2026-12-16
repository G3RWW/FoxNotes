# FoxNotes features and decisions

The single list of every feature idea, its status, and the decisions behind it.
Read this before working on FoxNotes; update it when a feature or decision changes (see [CLAUDE.md](CLAUDE.md)).

- Design canvas: [FoxNotes app design](https://claude.ai/artifact/Neyih8KJV5qXChYPw44D1C) (pages: Web, Windows 11, Android, Android tablet)
- Last updated: 2026-12-16

Status key: **Designed** = on the design canvas · **Planned** = agreed, not designed yet · **Dropped** = decided against

## Product decisions

| Decision | Why |
| --- | --- |
| Works on an Obsidian vault: plain `.md` files, `[[wikilinks]]`, `![[embeds]]`, YAML frontmatter, `#tags` | Notes open in both FoxNotes and Obsidian |
| Never touch the `.obsidian/` folder; FoxNotes keeps its own settings (bookmarks, snapshots) elsewhere | Don't break the user's Obsidian setup |
| Built with Tauri (UI in the system webview) | Planned stack |
| Target platforms: Windows 11 and Android first; web also designed | Devices the owner has |
| Linux pen pressure is not a priority | WebKitGTK reports no pen pressure; not a target |
| Drawings saved as **PSD** (layered working file) + a flattened **PNG** next to it for Obsidian | PSD opens in Photoshop, Clip Studio Paint, Krita, GIMP; Obsidian can only show the PNG |
| Drawing effects stay as FoxNotes settings per layer; the PSD gets only layer pixels, opacity and blend mode | PSD effect support differs between apps |
| Moodboards saved as JSON Canvas (`.canvas`) | Obsidian's open format, opens in Obsidian |
| Raster pictures are never converted to vector; rotation only changes how they're shown | Owner requirement |
| Copy Obsidian's ideas, never its code or look | Obsidian is proprietary |

## Core

| Feature | Status |
| --- | --- |
| Open a vault folder, read and write `.md` directly | Designed |
| Wikilinks, embeds, frontmatter, tags kept intact | Designed |
| Launch animation, onboarding / vault picker | Designed |
| Vault switcher, vault missing, folder access lost and regrant | Designed |
| Start page, note list, folders | Designed |
| New note, daily note | Designed |
| Settings, keyboard shortcuts, right-click menu | Designed |
| Motion rules and transitions per platform | Designed |

## Find and navigate

| Feature | Status |
| --- | --- |
| Quick switcher (Ctrl P) | Designed |
| Command palette (Ctrl Shift P) | Designed |
| Full-text search and empty state | Designed |
| Tags view | Designed |
| Bookmarks: notes, headings, saved searches (Ctrl D) | Designed (Windows) |
| Graph view: local depth, whole vault, filters, zoom | Designed (Windows) |

## Write

| Feature | Status |
| --- | --- |
| Editor with autosave | Designed |
| Reading mode (Ctrl E) | Designed |
| Outline | Designed |
| Properties panel | Designed |
| Templates from `templates/` with `{{date}}`, `{{title}}` (Ctrl Alt T) | Designed (Windows) |
| Slash commands (`/` writes plain Markdown) | Designed (Windows) |
| Word count, characters, reading time, selection count | Designed (Windows) |

## Links

| Feature | Status |
| --- | --- |
| Link picker for selected words (Ctrl K), select words to link | Designed |
| Drag a note onto text to link | Designed |
| Link preview on hover | Designed |
| Link to a missing note (create it) | Designed |
| Backlinks | Designed |
| Outgoing links and unlinked mentions | Designed (Windows) |
| Rename and update links | Designed |

## Organise and safety

| Feature | Status |
| --- | --- |
| Move to folder, note actions (long-press) | Designed |
| Delete with undo | Designed |
| Conflict review when a note changed in Obsidian / on disk | Designed |
| File recovery: snapshot every 5 min, kept 7 days, diff, restore (undoable), stored outside the vault | Designed (Windows) |

## Android extras

| Feature | Status |
| --- | --- |
| Share into FoxNotes | Designed |
| Home-screen widgets | Designed |
| Image viewer | Designed |

## Drawing

| Feature | Status |
| --- | --- |
| Pen input with pressure and tilt (Windows Ink, Android stylus) | Designed |
| Tools: pen, highlighter, eraser, lasso, text box, insert picture | Designed (Windows, Android tablet) |
| Colours, pen width, pressure on/off | Designed |
| Layers: show/hide, lock, reorder, blend mode, opacity, add | Designed (Windows, Android tablet) |
| Per-layer effects: drop shadow, blur, colour adjust | Designed |
| Save as PSD + PNG copy for Obsidian | Designed |
| Drawing embedded in a note as PNG, "Edit layers" opens the PSD | Designed (Windows) |
| Palm rejection: ignore touch while the pen is down | Planned |
| Speed-based pressure when the pen reports none | Planned |
| Android phone drawing screen | Planned |

## Moodboard

| Feature | Status |
| --- | --- |
| Board with raster pictures, free move, scale, rotate | Designed (Windows) |
| Rotate controls (±15°, reset) | Designed (Windows) |
| Text cards, link cards to notes, group frames | Designed (Windows) |
| Colour swatches taken from the pictures | Designed (Windows) |
| Drop images onto the board (saved to the vault's attachments folder) | Designed (Windows) |
| Moodboard on Android tablet and phone | Planned |

## Design gaps (from the review)

| Item | Status |
| --- | --- |
| Web and Windows editor screens are not interactive | Planned (owner said not now) |
| Light theme (Settings has "Appearance" but every screen is dark) | Planned |
| Use Doto only for logo and short headings, not note titles | Planned |
| Web page missing a links section (backlinks, rename, delete with undo) | Planned |
| iOS and macOS screens | Not decided |
| Design system with shared colour and type tokens | Not decided |

## Dropped

| Idea | Why |
| --- | --- |
| SVG as the drawing format | Needed raster, layers and effects; replaced by PSD + PNG |
| OpenRaster (`.ora`) as the working file | Photoshop and probably Clip Studio Paint can't open it |
| Excalidraw as the drawing format | Only shows in Obsidian with the plugin installed |
| Obsidian Sync, Publish, community plugins | Out of scope |

## Open questions

- Confirm Clip Studio Paint and Paint Tool SAI import FoxNotes PSD layers correctly (test file).
- Confirm pen pressure reaches the Tauri webview on the owner's Windows 11 PC and Android device (Wacom needs "Use Windows Ink" on).
