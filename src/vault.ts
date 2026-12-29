// The front end's only door to the vault: the Rust commands in src-tauri/src/commands.rs.
// Tauri modules are imported on first use, so they stay out of the first load.
import type { NoteDates } from "./editor/noteDates";

export type NoteEntry = { path: string; name: string; size: number; modifiedMs: number };

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<T>(command, args);
}

/** Ask for a folder; returns null if the picker was cancelled. */
export async function pickVaultFolder(): Promise<string | null> {
  const { open } = await import("@tauri-apps/plugin-dialog");
  const picked = await open({ directory: true, title: "Open a vault folder" });
  return typeof picked === "string" ? picked : null;
}

export const lastVault = () => call<string | null>("last_vault");
export const openVault = (path: string) => call<NoteEntry[]>("open_vault", { path });
export const listNotes = () => call<NoteEntry[]>("list_notes");
export const readNote = (path: string) => call<string>("read_note", { path });
/** The note's created and edited dates, from its properties or else its file; only reads. */
export const noteDates = (path: string) => call<NoteDates>("note_dates", { path });
/** Every note's path with its date for one of the list's date orders, or none. */
export const noteDateOrder = (order: "edited" | "created") =>
  call<[path: string, at: string | null][]>("note_order", { order });
export type SearchHit = { path: string; line: number; text: string };
export const searchNotes = (query: string) => call<SearchHit[]>("search_notes", { query });
export const backlinks = (path: string) => call<string[]>("backlinks", { path });
/** Today's (or any day's) daily note, created if missing. `date` is YYYY-MM-DD. */
export const dailyNote = (date: string) => call<string>("daily_note", { date });
/** Add one line to the end of a daily note, creating it if missing. */
export const appendDaily = (date: string, line: string) =>
  call<string>("append_daily", { date, line });
/** Add text to `inbox/{date} capture.md`; returns that path. */
export const captureNote = (date: string, text: string) =>
  call<string>("capture_note", { date, text });
/** Whether Win+Alt+N opens quick capture from any program. */
export const captureShortcut = () => call<boolean>("capture_shortcut");
/** The clipboard's text, empty when it holds none. Call it only when the user asks to paste. */
export const readClipboard = () => call<string>("read_clipboard");
/** Save the clipboard's picture at the vault root; null when it holds none. `stamp` is the local
 * time as `YYYY-MM-DD HHMMSS`. */
export const pastePicture = (stamp: string) => call<string | null>("paste_picture", { stamp });
/** Windows only. Let the user take a snip and save it at the vault root; null when cancelled. */
export const takeScreenshot = (stamp: string) => call<string | null>("take_screenshot", { stamp });
/** The Windows app: the web clipper and screenshots exist only there. */
export const isWindowsApp =
  "__TAURI_INTERNALS__" in window && navigator.userAgent.includes("Windows");
export type Clip = { url: string; title: string; text: string };
/** Windows only. The page the web clipper sent, once; null when none is waiting. */
export const takeClip = () => call<Clip | null>("take_clip");
/** Windows only. Whether `foxnotes://` links, which the web clipper opens, start this app. */
export const clipLinkOn = () => call<boolean>("clip_link_on");
export const turnOnClipLink = () => call<void>("turn_on_clip_link");
/** Every visible folder in the vault, sorted. */
export const listFolders = () => call<string[]>("list_folders");
export type Exported = { name: string; files: number; size: number; links: number };
/** Ask where to save, then write a zip of `folder`, or of the whole vault when it is empty; null
 * when the user cancelled. */
export const exportZip = (folder: string, format: "markdown" | "html") =>
  call<Exported | null>("export_zip", { folder, format });
/** Windows only. Ask where to save, then print a note as a PDF; null when the user cancelled. */
export const exportPdf = (path: string) =>
  call<Pick<Exported, "name" | "size"> | null>("export_pdf", { path });
export type Imported = { folder: string; files: number; links: number };
/** Ask for a folder and copy it into the vault as a new folder; null when the user cancelled. */
export const importFolder = () => call<Imported | null>("import_folder");
/** Ask for .txt files and save them as notes in the inbox; null when the user cancelled. */
export const importTexts = () => call<Imported | null>("import_texts");
/** Ask for the zip of a Notion export and unpack it into a new folder; null when the user
 * cancelled. */
export const importNotion = () => call<Imported | null>("import_notion");
/** An added calendar file (.ics). `problem` says why nothing from it is shown; `skipped` counts its
 * events that couldn't be read. */
export type CalendarFile = { path: string; name: string; problem: string | null; skipped: number };
/** An event in local time: `YYYY-MM-DDTHH:MM`, or `YYYY-MM-DD` for an all-day one, whose `end` is
 * the day after it. */
export type CalendarEvent = {
  title: string;
  calendar: string;
  allDay: boolean;
  start: string;
  end: string;
  /** The `event` property a meeting note for it has: the title, cleaned. */
  eventProperty: string;
};
export type CalendarEvents = { events: CalendarEvent[]; cut: boolean };
/** Windows only. Ask for a calendar file and add it to the list; false when the user cancelled. */
export const addCalendarFile = () => call<boolean>("add_calendar_file");
export const calendarFiles = () => call<CalendarFile[]>("calendar_files");
/** Take a file off the list; the file itself stays. */
export const removeCalendarFile = (path: string) => call<void>("remove_calendar_file", { path });
/** Events on the days `from` to `to` (YYYY-MM-DD, both included, 62 at most). */
export const calendarEvents = (from: string, to: string) =>
  call<CalendarEvents>("calendar_events", { from, to });
/** Windows only. Create an event's note, or find the one it has; returns its path. */
export const meetingNote = (event: CalendarEvent) => call<string>("meeting_note", { event });
export const createNote = () => call<string>("create_note");
/** Rename a note in its folder; returns its new path. */
export const deleteNote = (path: string) => call<string>("delete_note", { path });
export type Task = { line: number; text: string; due: string | null };
/** Every open `- [ ]` task across the vault as [path, task] pairs, dated ones first. */
export const openTasks = () => call<[string, Task][]>("open_tasks");
export const completeTask = (path: string, task: Task) =>
  call<void>("complete_task", { path, line: task.line, text: task.text });
/** Every note's top-level frontmatter properties as display text, as [path, properties] pairs. */
/** Save a view as `{name}.base` at the vault root; refuses an existing name. Returns the path. */
/** Every `.base` view file in the vault. */
export const listBases = () => call<NoteEntry[]>("list_bases");
/** Set one frontmatter property; refused when the note's value is no longer `from`. */
export const setProperty = (path: string, key: string, from: string, to: string) =>
  call<void>("set_property", { path, key, from, to });
/** An image in the vault as raw bytes (gallery covers). */
export const readImage = (path: string) => call<ArrayBuffer>("read_image", { path });
/** Save a new drawing (`png` / `psd`) or picture (`png`, `jpg`, `jpeg`, `gif`, `webp`) as
 * `{name}.{kind}` at the vault root; the bytes go raw. */
export async function saveDrawing(name: string, kind: string, bytes: ArrayBuffer) {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<string>("save_drawing", bytes, { headers: { "x-name": name, "x-kind": kind } });
}
/** Every `.psd` in the vault, the last changed first. */
export const listDrawings = () => call<NoteEntry[]>("list_drawings");
/** A `.psd` as raw bytes; refused over 200 MB. */
export const readDrawing = (path: string) => call<ArrayBuffer>("read_drawing", { path });
/** What a PSD was when it was opened or saved, to notice changes by other programs. */
export type DrawingStat = { size: number; modifiedMs: number };
export const drawingStat = (path: string) => call<DrawingStat>("drawing_stat", { path });
/** Save FoxNotes' own drawing over itself: the PSD at `path`, or the PNG beside it. Refused when
 * the PSD is no longer as `opened`; returns what it is now. */
export async function replaceDrawing(
  path: string,
  kind: "psd" | "png",
  bytes: ArrayBuffer,
  opened: DrawingStat,
) {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<DrawingStat>("replace_drawing", bytes, {
    headers: {
      "x-path": encodeURIComponent(path),
      "x-kind": kind,
      "x-size": String(opened.size),
      "x-modified": String(opened.modifiedMs),
    },
  });
}
/** Links between existing notes as [from, to] path pairs, for the graph view. */
export const linkGraph = () => call<[string, string][]>("link_graph");
/** Every `.canvas` moodboard; read and write them with `readNote` / `writeNote`. */
export const listCanvases = () => call<NoteEntry[]>("list_canvases");
export const saveBase = (name: string, text: string) => call<string>("save_base", { name, text });
export const noteProperties = () => call<[string, Record<string, string>][]>("note_properties");
/** Every tag with its note count, as [tag, count] pairs. */
export const listTags = () => call<[string, number][]>("list_tags");
export const taggedNotes = (tag: string) => call<string[]>("tagged_notes", { tag });
export type Renamed = { path: string; linksUpdated: number; originals: [string, string][] };
export const renameNote = (path: string, name: string) =>
  call<Renamed>("rename_note", { path, name });
/** Notes and boards a rename would change, as [path, link count] pairs. */
export const renamePreview = (path: string) => call<[string, number][]>("rename_preview", { path });
export const undoRename = (path: string, from: string, originals: [string, string][]) =>
  call<void>("undo_rename", { path, from, originals });
/** Write a file exactly as given; typed text goes through `saveNote`. */
export const writeNote = (path: string, content: string) =>
  call<void>("write_note", { path, content });
/** Save typed text, with the note's dates unless `date` is null; returns the text as written. */
export const saveNote = (path: string, text: string, date: "new" | "edited" | null) =>
  call<string>("save_note", { path, text, date });
/** Whether FoxNotes writes when a note was created and last edited in its properties. */
export const recordDates = () => call<boolean>("record_dates");
export const setRecordDates = (on: boolean) => call<void>("set_record_dates", { on });
/** The names of the two date properties FoxNotes adds, and every name a note can have for the
 * first, in lower case and in the order they count. */
export type DateNames = { created: string; updated: string; knownCreated: string[] };
export const dateNames = () => call<DateNames>("date_names");
/** Change one name; empty is the usual one. The error says why it can't be used. */
export const setDateName = (which: "created" | "updated", name: string) =>
  call<DateNames>("set_date_name", { which, name });
/** Notes that were left alone, with the paths of the first few. */
export type LeftNotes = { count: number; paths: string[] };
/** How many notes get which dates; `have` counts those that need none. */
export type OldDatesPreview = {
  both: number;
  edited: number;
  created: number;
  have: number;
  /** Notes in a templates folder, which get none. */
  templates: number;
  left: LeftNotes;
};
export type OldDatesAdded = { added: number; failed: LeftNotes };
export type OldDatesRemoved = { removed: number; changed: number; failed: LeftNotes };
// `vault` is the folder of the open vault; Rust refuses when another one is open by then.
export const previewOldDates = (vault: string) =>
  call<OldDatesPreview>("preview_old_dates", { vault });
export const addOldDates = (vault: string) => call<OldDatesAdded>("add_old_dates", { vault });
export const undoOldDates = (vault: string) => call<OldDatesRemoved>("undo_old_dates", { vault });
/** How many notes `undoOldDates` can take the dates out of again; null when there is no undo. */
export const oldDatesAdded = (vault: string) => call<number | null>("old_dates_added", { vault });

/** Desktop: run `onChange` when notes change outside FoxNotes. Returns a function that stops listening. */
export async function onNotesChanged(onChange: (paths: string[]) => void): Promise<() => void> {
  const { listen } = await import("@tauri-apps/api/event");
  return listen<string[]>("notes-changed", (e) => onChange(e.payload));
}

/** Desktop: run `onPress` when Win+Alt+N is pressed in any program. Returns a function that stops listening. */
export async function onQuickCapture(onPress: () => void): Promise<() => void> {
  const { listen } = await import("@tauri-apps/api/event");
  return listen("quick-capture", () => onPress());
}

/** Desktop: run `onClip` when the web clipper sent a page; `takeClip` then returns it. */
export async function onClipped(onClip: () => void): Promise<() => void> {
  const { listen } = await import("@tauri-apps/api/event");
  return listen("clip", () => onClip());
}
