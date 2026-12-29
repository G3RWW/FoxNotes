# Dates, journal and device calendar

What this fixes from Obsidian:
- Notes don't reliably know when they were made or changed.
- There's no calendar.
- Using it as a diary is awkward, especially on a phone.

The answer: dates on every note, a journal, and calendar events, all kept in plain Markdown, so the vault still works in Obsidian.

## 1. Every note records when it was created and edited

**Created and updated properties.** Each note's properties get:
```yaml
created: 2026-12-16T14:03:00
updated: 2026-12-16T18:41:00
```

**When they're written**
- **New note:** FoxNotes writes `created` and `updated` straight away. This covers notes made from the calendar, journal, share sheet and widgets.
- **Editing in FoxNotes:** `updated` is refreshed in the same save as the text, so there's no extra write and no extra sync conflict. Only real text changes count; opening or scrolling a note does not, nor does typing something and undoing it. An old note without `created` doesn't get one, because it would be a guess.
- **Left as they are:** Undo of a delete or rename, links updated by a rename, imported folders and Notion exports. A note that starts with `---` but doesn't plainly have properties is never touched.
- **While you edit the properties:** the date waits until the cursor is out of them. If you type over or delete a date (or a `---`) yourself, FoxNotes leaves that note's dates alone until you open it again.
- **Notes changed outside FoxNotes**, for example in Obsidian: the date is shown from the file's modified time and nothing is written. The property is filled in next time the note is edited in FoxNotes.
- **Old notes with no dates:** shown using the file's times, marked "about" because sync tools reset file times. Nothing is written in bulk unless the user runs **Settings → Dates → Add dates to old notes**. That shows a preview count first and can be undone (built on Windows):
  - Only missing dates are added, from the file's times. The creation time is left out when it is later than the last edit, because then the file is a copy.
  - The file's modified time stays as it was. A note is skipped when its top is unclear or it can't be read or written. Notes in a folder called `templates` or `template` are left alone, because new notes would copy their dates.
  - Undo takes the dates out of every note that didn't change since, and puts the modified time back. It still works after a restart, until dates are added again. Its record is kept in the app's own data folder and holds no note text.

**Property names**
- If the note already uses another common name, FoxNotes keeps it: `date created` or `creation date`, and `modified`, `date modified`, `last modified`, `date updated` or `edited`, in any case.
- Such a date is refreshed in the form it has (`YYYY-MM-DD`, with or without a time). Anything else, such as a quoted date or one with a time zone, stays as it is.
- The names FoxNotes adds can be changed in **Settings → Dates** (built on Windows). A chosen name counts first; the common ones above stay known. A name that Obsidian or FoxNotes uses for something else, such as `tags` or `due`, is refused.
- The format follows Obsidian's datetime property type, so dates show correctly in Obsidian.

**Visibility**
- In the editor the properties are folded to one row, "Properties · 3". Click it, press Enter on it, or move up into it with the arrow keys to unfold it.
- Every note shows "Created 16 Dec · Edited 2h ago" under its title. Pressing it opens Note info: created, edited, words, links, backlinks and the file path (built on Windows).
- The note list sorts by Name, Last edited or Created; the two date orders put the newest first under date headings (built on Windows).

**Setting:** "Record dates in notes", on by default, can be switched off. When off, FoxNotes only reads file times.

## 2. Calendar

The existing calendar view (FEATURES.md) gains these day details:

- **Month view.** Each day shows small dots for the notes that touched it: an accent dot for that day's journal entry, and muted dots for notes created or edited. A legend labels them, because colour never carries meaning on its own (DESIGN.md).
- **Tap a day** to open a sheet (Android) or side panel (desktop) with:
  - that day's journal entry, or "Write about this day"
  - notes created that day
  - notes edited that day
  - notes with a date property set to that day, such as `due`
- **Week strip.** A compact week strip on Home and in the Journal header; swipe it to move between weeks.
- **Any note with a date property** shows up on its day. Due dates set by tapping, as in the Properties design, appear on the calendar automatically.
- **Phase 2: device calendar.** Read the phone's or PC's calendar events, with permission and read-only, and show them on each day. Tapping an event shows "Meeting note", which creates a note linked to the event's title and time. Android uses CalendarContract. On Windows the events come from `.ics` files the owner picks, because the Windows calendar is empty since the Mail and Calendar app was retired. Events are never written into the vault unless a note is made.

## 3. Journal (diary that's easy on a phone)

- **Journal tab:** a scrolling feed of journal entries, newest first, each with its date header and a preview. It reads like a diary, not a file list.
- **Writing today's entry**
  - One tap on Write today, or the home-screen widget, opens today's entry with the keyboard up. The file is created on the first keystroke, not on tap, so no empty notes are left behind.
  - Entries are Obsidian-style daily notes. They follow the vault's daily-notes folder, date format and template, read from Obsidian's settings, so Obsidian's own Daily notes and Calendar see the same files.
  - A quick-add bar at the bottom of the feed adds a timestamped line to today, for example `- 14:03 Had coffee with Ana`, without opening the editor.
- **Moving between days**
  - Swipe left or right in an entry to go to the previous or next day.
  - Yesterday and Tomorrow pills.
  - Tap the date to open the calendar.
- **On this day:** a card in the Journal shows entries from the same date in past months and years.
- **Mood or other daily fields** (optional): a row of chips saved as properties, for example `mood: good`. Off by default; turned on in Settings.

## 4. Views

Table, board, gallery, calendar, timeline and map views are already designed separately. See "Notion views and page look" in FEATURES.md. The dates from section 1 feed their Created and Edited columns and the calendar.

## 5. Where Journal lives

- **Windows and web:** a Journal item (Ctrl J) at the top of the sidebar.
- **Android:** reached from Home and Today for now.
- Open question: whether Journal gets its own place in the Android bottom bar, which today is NOTES · TAGS · VAULT.

## Build order

1. Created and updated properties, sort by them, Note info. Small, and everything else depends on it.
2. Journal tab and quick-add, using the daily-note settings from the Obsidian compatibility plan.
3. Calendar month view and day sheet.
4. Device calendar events (phase 2).
