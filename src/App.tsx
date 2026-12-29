import { createEffect, createSignal, For, flush, onCleanup, Show } from "solid-js";
import type { Calendar } from "./calendar/Calendar";
import type { Capture } from "./capture/Capture";
import type { Drawing, DrawingControls } from "./drawing/Drawing";
import type { Autosave } from "./editor/autosave";
import type { Dating } from "./editor/disk";
import { NoteDatesLine } from "./editor/NoteInfo";
import type { NoteDates } from "./editor/noteDates";
import type { Export } from "./export/Export";
import type { Graph } from "./graph/Graph";
import { dayName, shiftDay } from "./journal/entries";
import type { Journal } from "./journal/Journal";
import type { Moodboard } from "./moodboard/Moodboard";
import {
  groupNotes,
  type NoteGroup,
  type NoteOrder,
  sameGroups,
  savedOrder,
  saveOrder,
} from "./noteOrder";
import type { Settings } from "./settings/Settings";
import type { Search } from "./switcher/Search";
import type { Switcher } from "./switcher/Switcher";
import type { Table } from "./table/Table";
import type { Tasks } from "./tasks/Tasks";
import {
  addCalendarFile,
  appendDaily,
  backlinks,
  calendarEvents,
  calendarFiles,
  captureNote,
  completeTask,
  createNote,
  dailyNote,
  dateNames,
  deleteNote,
  drawingStat,
  isWindowsApp,
  lastVault,
  linkGraph,
  listBases,
  listCanvases,
  listDrawings,
  listNotes,
  listTags,
  meetingNote,
  type NoteEntry,
  noteDateOrder,
  noteDates,
  noteProperties,
  onClipped,
  onNotesChanged,
  onQuickCapture,
  openTasks,
  openVault,
  pickVaultFolder,
  type Renamed,
  readDrawing,
  readImage,
  readNote,
  removeCalendarFile,
  renameNote,
  renamePreview,
  replaceDrawing,
  saveBase,
  saveDrawing,
  saveNote,
  setProperty,
  taggedNotes,
  takeClip,
  undoRename,
  writeNote,
} from "./vault";

// The main Windows screen (design canvas: WinMain): notes sidebar, editor with its name and
// save state. Search, folders, tags and backlinks come with their own build steps.
export function App() {
  const [notes, setNotes] = createSignal<NoteEntry[] | null>(null);
  const [current, setCurrent] = createSignal<string | null>(null);
  const [error, setError] = createSignal("");
  const [linkedFrom, setLinkedFrom] = createSignal<string[]>([]);
  const [notice, setNotice] = createSignal("");
  // The Journal feed, loaded on first use; shown in place of the editor while set.
  const [journalView, setJournalView] = createSignal<typeof Journal | null>(null);
  const [calendarView, setCalendarView] = createSignal<typeof Calendar | null>(null);
  // The Tasks list, the same way.
  const [tasksView, setTasksView] = createSignal<typeof Tasks | null>(null);
  const [settingsView, setSettingsView] = createSignal<typeof Settings | null>(null);
  const [tableView, setTableView] = createSignal<typeof Table | null>(null);
  const [drawingView, setDrawingView] = createSignal<typeof Drawing | null>(null);
  // A drawing with unsaved changes stays mounted, hidden, while another screen is open.
  const [keptDrawing, setKeptDrawing] = createSignal<typeof Drawing | null>(null);
  const hiddenDrawing = () => !drawingView() && !!keptDrawing();
  let drawing: DrawingControls | undefined;
  // The vault that files are written to; it changes before Rust is asked to open another one.
  let drawingVault = "";
  const [graphView, setGraphView] = createSignal<typeof Graph | null>(null);
  const [moodboardView, setMoodboardView] = createSignal<typeof Moodboard | null>(null);
  // The last rename, for Undo; cleared when another note opens.
  const [lastRename, setLastRename] = createSignal<(Renamed & { from: string }) | null>(null);
  // "Update N links?" sheet: the pending rename and the notes and boards it would change.
  const [sheet, setSheet] = createSignal<{
    input: HTMLInputElement;
    preview: [string, number][];
  } | null>(null);
  // Sidebar shows tags instead of notes while this holds the tag list.
  const [tagList, setTagList] = createSignal<[string, number][] | null>(null);
  // The note list shows only these paths while a tag is picked.
  const [tagFilter, setTagFilter] = createSignal<{ tag: string; paths: string[] } | null>(null);
  const shownNotes = () => {
    const f = tagFilter();
    return (notes() ?? []).filter((n) => !f || f.paths.includes(n.path));
  };

  async function refreshTags() {
    if (tagList()) setTagList(await listTags());
    const f = tagFilter();
    if (f) setTagFilter({ tag: f.tag, paths: await taggedNotes(f.tag) });
  }

  async function pickTag(tag: string) {
    setError("");
    try {
      setTagFilter({ tag, paths: await taggedNotes(tag) });
      setTagList(null);
    } catch (e) {
      setError(String(e));
    }
  }

  async function showTags(on: boolean) {
    setError("");
    try {
      setTagList(on ? await listTags() : null);
    } catch (e) {
      setError(String(e));
    }
  }
  const [deleted, setDeleted] = createSignal<{ path: string; text: string } | null>(null);
  const [vaultName, setVaultName] = createSignal("");
  const [vaultFolder, setVaultFolder] = createSignal<string>();
  const [saveState, setSaveState] = createSignal<"saved" | "edited" | "saving">("saved");
  let stopWatching: (() => void) | undefined;
  let editorHost!: HTMLDivElement;
  let editor: import("@codemirror/view").EditorView | undefined;
  let autosave: Autosave | undefined;
  let edits = 0;
  // The open note as our last save wrote it, until something else changes the file.
  let ours: string | null = null;
  // The dates under the title, with the note they belong to.
  const [dates, setDates] = createSignal<(NoteDates & { path: string }) | null>(null);
  // Moves only when dates are fetched and when the window gets focus: no timer.
  const [now, setNow] = createSignal(new Date());
  const [infoOpen, setInfoOpen] = createSignal(false);
  const [counts, setCounts] = createSignal<{ words: number; links: number } | null>(null);
  // The note the editor holds, which `current` names a moment later.
  let shown = "";
  let datesAsked = 0;
  let opening = 0;

  // A late answer, or one for a note that is no longer open, is dropped. No answer, no line.
  async function loadDates(path: string) {
    if (path !== shown) return;
    const asked = ++datesAsked;
    const found = await noteDates(path).catch(() => null);
    if (asked !== datesAsked || path !== shown) return;
    setNow(new Date());
    setDates(found && { ...found, path });
  }

  // For Note info, from the editor's text without the properties.
  async function count() {
    const view = editor;
    if (!view) return;
    const [{ blockOf }, { countLinks, countWords }] = await Promise.all([
      import("./editor/properties"),
      import("./editor/noteCounts"),
    ]);
    if (editor !== view) return;
    const { doc } = view.state;
    const block = blockOf(doc);
    const text = block ? doc.sliceString(block.body ?? doc.length) : doc.toString();
    setCounts({ words: countWords(text), links: countLinks(text) });
  }

  function showInfo(open: boolean) {
    setInfoOpen(open);
    setCounts(null);
    if (open) count();
  }

  // After a save or a change on disk.
  function noteChanged(path: string) {
    loadDates(path);
    if (infoOpen() && path === shown) count();
  }

  const onWindowFocus = () => setNow(new Date());
  window.addEventListener("focus", onWindowFocus);

  const [noteOrder, setNoteOrder] = createSignal<NoteOrder>(savedOrder());
  // Each note's date for the chosen order; null when sorted by name, or when asking failed.
  const [dated, setDated] = createSignal<Map<string, string | null> | null>(null);
  // The list under its date headings; null shows it by name.
  const [groups, setGroups] = createSignal<NoteGroup[] | null>(null);
  let arranged: NoteGroup[] | null = null;
  let orderAsked = 0;
  let sidebar!: HTMLElement;

  // Asked again whenever the list is read again, which a save also leads to. A late answer is
  // dropped.
  createEffect(
    () => [notes(), noteOrder()] as const,
    ([list, order]) => {
      const asked = ++orderAsked;
      if (!list || order === "name") {
        setDated(null);
        return;
      }
      noteDateOrder(order).then(
        (found) => asked === orderAsked && setDated(new Map(found)),
        () => asked === orderAsked && setDated(null),
      );
    },
  );

  // Worked out again for another day too. An unchanged list is left alone; a changed one keeps the
  // focus on the same note and stays where it was scrolled to.
  createEffect(
    () => {
      const found = dated();
      now();
      return found && groupNotes(shownNotes(), found, new Date());
    },
    (next) => {
      if (sameGroups(arranged, next)) return;
      const focused = document.activeElement as HTMLElement | null;
      const path = focused && sidebar.contains(focused) ? focused.dataset.path : undefined;
      const top = arranged && next ? sidebar.querySelector(".note-list:not([hidden])") : null;
      const scrolled = top?.scrollTop ?? 0;
      arranged = next;
      setGroups(next);
      // After the list is redrawn.
      queueMicrotask(() => {
        if (top) top.scrollTop = scrolled;
        if (path === undefined || focused === document.activeElement) return;
        const same = [...sidebar.querySelectorAll<HTMLElement>("[data-path]")];
        same.find((button) => button.dataset.path === path)?.focus({ preventScroll: true });
      });
    },
  );

  // The quick switcher component, loaded on first Ctrl P; null while closed.
  const [switcher, setSwitcher] = createSignal<typeof Switcher | null>(null);

  const [search, setSearch] = createSignal<typeof Search | null>(null);

  // Quick capture, loaded on first use; null while closed.
  const [capture, setCapture] = createSignal<typeof Capture | null>(null);

  async function showCapture() {
    try {
      const { Capture } = await import("./capture/Capture");
      setCapture(() => Capture);
    } catch (e) {
      setError(String(e));
    }
  }

  // Export, opened from Settings and loaded on first use; null while closed.
  const [exporter, setExporter] = createSignal<typeof Export | null>(null);

  async function showExport() {
    try {
      const { Export } = await import("./export/Export");
      setExporter(() => Export);
    } catch (e) {
      setError(String(e));
    }
  }

  // The note that was open when Settings took its place, for "This note" in the export window.
  // Only once it has a file: a new daily note gets one with the first typing.
  const [noteBefore, setNoteBefore] = createSignal<string | null>(null);
  const exportNote = () => {
    const path = noteBefore();
    return isWindowsApp && path && notes()?.some((n) => n.path === path) ? path : undefined;
  };

  // After a change on disk. Never touches the open note, so typing stays.
  async function refreshNotes() {
    setNotes(await listNotes());
    await refreshTags().catch(() => {});
    const path = current();
    if (path) setLinkedFrom(await backlinks(path).catch(() => []));
  }

  // While many notes change at once, the list is read again only after the last one.
  let changingNotes = false;
  async function changeNotes<T>(work: () => Promise<T>) {
    await saveOpenNote();
    changingNotes = true;
    try {
      return await work();
    } finally {
      changingNotes = false;
      await refreshNotes().catch((e) => setError(String(e)));
    }
  }

  // Export and dates for old notes work with the files on disk, so typing must be saved first.
  async function saveOpenNote() {
    if (autosave && !(await autosave.flush())) throw new Error(`${current()} couldn't be saved`);
  }

  // Web clipper: a page sent from the browser goes into the capture window. Only the user saves it.
  async function receiveClip() {
    try {
      const clip = await takeClip();
      if (!clip) return;
      const { addClip } = await import("./capture/Capture");
      await addClip(clip);
      await showCapture();
    } catch (e) {
      setError(String(e));
    }
  }

  // Throws only when nothing was captured, so the window keeps the text for another try.
  async function saveCapture(text: string) {
    const date = dayName(new Date());
    const open = current();
    const isOpen = open?.toLowerCase() === `inbox/${date} capture.md`;
    // The open note is the capture note: save its typing first, so neither overwrites the other.
    if (isOpen && autosave && !(await autosave.flush())) {
      throw new Error(`Couldn't save ${open}, so nothing was captured.`);
    }
    const path = await captureNote(date, text);
    if (isOpen && open) await reloadOpenNote(open);
    setNotice(`Captured to ${path}`);
    try {
      setNotes(await listNotes());
    } catch (e) {
      setError(String(e));
    }
  }

  window.addEventListener("keydown", async (e) => {
    // Nothing else opens behind the capture or export window.
    if ((capture() || exporter()) && e.ctrlKey && ["f", "p"].includes(e.key.toLowerCase())) {
      e.preventDefault();
      return;
    }
    if (e.ctrlKey && e.shiftKey && !e.altKey && e.key.toLowerCase() === "n" && notes()) {
      e.preventDefault();
      await showCapture();
      return;
    }
    if (e.ctrlKey && e.shiftKey && !e.altKey && e.key.toLowerCase() === "f" && notes()) {
      e.preventDefault();
      const { Search } = await import("./switcher/Search");
      setSearch(() => Search);
      return;
    }
    if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "p" && notes()) {
      e.preventDefault();
      const { Switcher } = await import("./switcher/Switcher");
      setSwitcher(() => Switcher);
    }
  });

  // Win+Alt+N in any program: Rust brings the window forward, then this opens capture.
  let stopShortcut: (() => void) | undefined;
  let stopClips: (() => void) | undefined;
  let disposed = false;
  if ("__TAURI_INTERNALS__" in window) {
    onQuickCapture(() => {
      if (notes()) showCapture();
    })
      .then((stop) => {
        if (disposed) stop();
        else stopShortcut = stop;
      })
      // Android has no such shortcut and refuses to listen; Ctrl Shift N and the button still work.
      .catch(() => {});
  }
  // Without an open vault the clip stays in Rust; `open` asks for it.
  const clipWaits = () => {
    if (notes()) receiveClip();
  };
  if (isWindowsApp) {
    onClipped(clipWaits)
      .then((stop) => {
        if (disposed) return stop();
        stopClips = stop;
        // One can have come after the vault opened but before this listened.
        clipWaits();
      })
      .catch((e) => setError(String(e)));
  }

  onCleanup(() => {
    disposed = true;
    window.removeEventListener("focus", onWindowFocus);
    stopShortcut?.();
    stopClips?.();
    stopWatching?.();
    autosave?.flush();
    editor?.destroy();
  });

  async function open(folder: string) {
    // A save that runs still belongs to the vault it began in.
    await drawing?.settled();
    drawingVault = folder;
    setNotes(await openVault(folder));
    setNoteBefore(null);
    setVaultName(folder.split(/[\\/]/).filter(Boolean).pop() ?? folder);
    // A clip that came before the vault was open, or that started the app.
    if (isWindowsApp) receiveClip();
    setVaultFolder(folder);
    stopWatching ??= await onNotesChanged(async (paths) => {
      if (!changingNotes) await refreshNotes();
      const path = current();
      if (path && paths.includes(path)) await reloadOpenNote(path);
    });
  }

  // The open note changed on disk (Obsidian, sync, or our own save). Show the disk version,
  // but never while FoxNotes has typing waiting or being saved: that text wins.
  // shortcut: a real both-sides-edited conflict keeps ours silently; file recovery adds the diff.
  async function reloadOpenNote(path: string) {
    const view = editor;
    if (!view || autosave?.busy()) return;
    const at = edits;
    try {
      const { replaceText } = await import("./editor/editor");
      const text = await readNote(path);
      if (editor !== view || current() !== path || autosave?.busy() || edits !== at) return;
      // Only our own save, whose dates the editor may not show yet; the next one brings them.
      if (text === ours) return;
      if (view.composing || view.compositionStarted) {
        // A change now would break off the word that is being composed.
        setTimeout(() => reloadOpenNote(path), 500);
        return;
      }
      ours = null;
      replaceText(view, text);
      noteChanged(path);
    } catch {
      // Deleted or moved outside FoxNotes: keep what is on screen; autosave recreates it on typing.
    }
  }

  async function chooseVault() {
    setError("");
    try {
      const folder = await pickVaultFolder();
      if (folder) await open(folder);
    } catch (e) {
      setError(String(e));
    }
  }

  async function followLink(target: string) {
    const { resolveLink } = await import("./editor/links");
    const note = resolveLink(notes() ?? [], target);
    // shortcut: a link to a missing note only says so; creating it comes with unresolved links.
    if (note) await openNote(note.path);
    else setError(`No note called "${target}" yet.`);
  }

  // `fresh`: the note has no file yet (a new daily note); the first save creates it.
  // `atEnd`: ready to type after the text the note already has.
  async function openNote(path: string, fresh = false, atEnd = false) {
    setJournalView(null);
    setCalendarView(null);
    setTasksView(null);
    setSettingsView(null);
    setTableView(null);
    setDrawingView(null);
    setGraphView(null);
    setMoodboardView(null);
    setError("");
    setNotice("");
    setLastRename(null);
    // The note asked for last wins; a slower one before it must not take over its title.
    const asked = ++opening;
    try {
      // Typing that can't be saved stays on screen, with the error, instead of being dropped.
      if (autosave && !(await autosave.flush())) return;
      const [text, { createEditor, createSaver }, { createAutosave }] = await Promise.all([
        fresh ? "" : readNote(path),
        import("./editor/editor"),
        import("./editor/autosave"),
      ]);
      if (asked !== opening) return;
      editor?.destroy();
      ours = null;
      const saver = createAutosave(
        async (t) => {
          const at = edits;
          setSaveState("saving");
          await save(t);
          noteChanged(path);
          // It worked this time, so an earlier failure is no longer true.
          setError((e) => (e.startsWith(`Couldn't save ${path}: `) ? "" : e));
          // Typing during the save leaves the note edited, not saved.
          setSaveState(edits === at ? "saved" : "edited");
        },
        500,
        (e) => setError(`Couldn't save ${path}: ${e}`),
      );
      autosave = saver;
      editor = createEditor(
        editorHost,
        text,
        (t) => {
          edits++;
          setSaveState("edited");
          saver.changed(t);
        },
        followLink,
      );
      const view = editor;
      const write = async (t: string, date: Dating | null) => {
        const written = await saveNote(path, t, date);
        if (editor === view) ours = written;
        return written;
      };
      const save = createSaver(view, write, fresh);
      shown = path;
      setDates(null);
      showInfo(false);
      // Both before the note is named, so its line doesn't push the text down a moment later.
      const [linked] = await Promise.all([backlinks(path).catch(() => []), loadDates(path)]);
      // Another note was opened, or this one was closed or deleted.
      if (asked !== opening || editor !== view) return;
      setLinkedFrom(linked);
      setSaveState("saved");
      setCurrent(path);
      if (atEnd) {
        view.dispatch({ selection: { anchor: view.state.doc.length } });
        // The editor is hidden until the note is shown.
        flush();
        view.focus();
      }
    } catch (e) {
      if (asked === opening) setError(String(e));
    }
  }

  if ("__TAURI_INTERNALS__" in window) {
    // Closing waits for this handler, so text typed just before closing is saved. If the save
    // fails the window stays open with the error showing, so nothing typed is lost.
    import("@tauri-apps/api/window").then(({ getCurrentWindow }) =>
      getCurrentWindow().onCloseRequested(async (event) => {
        if (autosave && !(await autosave.flush())) return event.preventDefault();
        if (!keptDrawing()) return;
        event.preventDefault();
        await askAboutDrawing(async () => {
          if (!autosave || (await autosave.flush())) await getCurrentWindow().destroy();
        });
      }),
    );
  }

  // Before the window closes: the drawing screen, with its question about unsaved changes.
  async function askAboutDrawing(close: () => void) {
    cancelRename();
    setSwitcher(null);
    setSearch(null);
    if (!drawingView()) await showDrawing();
    flush();
    if (drawingView()) drawing?.close(close);
  }

  const noteName = (path: string) => path.slice(path.lastIndexOf("/") + 1).replace(/\.md$/i, "");

  async function rename(input: HTMLInputElement) {
    const path = current();
    if (!path || input.value.trim() === noteName(path)) return;
    setError("");
    try {
      await autosave?.flush();
      const preview = await renamePreview(path);
      if (preview.length) setSheet({ input, preview });
      else await doRename(input);
    } catch (e) {
      input.value = noteName(path);
      setError(String(e));
    }
  }

  async function doRename(input: HTMLInputElement) {
    const path = current();
    if (!path) return;
    setSheet(null);
    setError("");
    try {
      const done = await renameNote(path, input.value);
      setNotes(await listNotes());
      await openNote(done.path);
      const n = done.linksUpdated;
      setNotice(n ? `Renamed, ${n} ${n === 1 ? "link" : "links"} updated` : "Renamed");
      setLastRename({ ...done, from: path });
    } catch (e) {
      input.value = noteName(path);
      setError(String(e));
    }
  }

  const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;
  const linksTitle = (p: [string, number][]) => {
    const links = p.reduce((n, [, c]) => n + c, 0);
    const boards = p.filter(([path]) => /\.canvas$/i.test(path)).length;
    const files =
      boards && boards < p.length
        ? `${p.length} notes and boards`
        : plural(p.length, boards ? "board" : "note");
    return `Update ${plural(links, "link")} in ${files}?`;
  };

  function cancelRename() {
    const s = sheet();
    const path = current();
    if (s && path) s.input.value = noteName(path);
    setSheet(null);
  }

  async function undoLastRename() {
    const r = lastRename();
    if (!r) return;
    setError("");
    try {
      await autosave?.flush();
      await undoRename(r.path, r.from, r.originals);
      setNotes(await listNotes());
      await openNote(r.from);
    } catch (e) {
      setError(String(e));
    }
  }

  // Delete without asking; the bar offers Undo until the next delete.
  async function remove() {
    const path = current();
    if (!path) return;
    setError("");
    try {
      // Save pending typing first, so Undo brings back exactly what was on screen.
      if (autosave && !(await autosave.flush())) return;
      const text = await deleteNote(path);
      setNotice("");
      editor?.destroy();
      editor = undefined;
      autosave = undefined;
      setCurrent(null);
      setDeleted({ path, text });
      setNotes(await listNotes());
    } catch (e) {
      setError(String(e));
    }
  }

  async function undoDelete() {
    const gone = deleted();
    if (!gone) return;
    setError("");
    try {
      if (notes()?.some((n) => n.path.toLowerCase() === gone.path.toLowerCase())) {
        throw new Error(`${gone.path} exists again, so Undo would replace it.`);
      }
      await writeNote(gone.path, gone.text);
      setDeleted(null);
      setNotes(await listNotes());
      await openNote(gone.path);
    } catch (e) {
      setError(String(e));
    }
  }

  const openToday = () => openDay(dayName(new Date()));

  // Open the daily note for `date` (YYYY-MM-DD); a missing one opens empty and is created on the
  // first keystroke.
  async function openDay(date: string) {
    setError("");
    try {
      const path = await dailyNote(date);
      await openNote(path, !notes()?.some((n) => n.path === path));
    } catch (e) {
      setError(String(e));
    }
  }

  // Save and close the open note so a full-pane view can take its place.
  async function closeEditor() {
    if (autosave && !(await autosave.flush())) return false;
    editor?.destroy();
    editor = undefined;
    autosave = undefined;
    setCurrent(null);
    setNotice("");
    return true;
  }

  async function showJournal() {
    setError("");
    try {
      const { Journal } = await import("./journal/Journal");
      if (!(await closeEditor())) return;
      setCalendarView(null);
      setTasksView(null);
      setSettingsView(null);
      setTableView(null);
      setDrawingView(null);
      setGraphView(null);
      setMoodboardView(null);
      setJournalView(() => Journal);
    } catch (e) {
      setError(String(e));
    }
  }

  async function showCalendar() {
    setError("");
    try {
      const { Calendar } = await import("./calendar/Calendar");
      if (!(await closeEditor())) return;
      setJournalView(null);
      setTasksView(null);
      setSettingsView(null);
      setTableView(null);
      setDrawingView(null);
      setGraphView(null);
      setMoodboardView(null);
      setCalendarView(() => Calendar);
    } catch (e) {
      setError(String(e));
    }
  }

  async function showTasks() {
    setError("");
    try {
      const { Tasks } = await import("./tasks/Tasks");
      if (!(await closeEditor())) return;
      setJournalView(null);
      setCalendarView(null);
      setSettingsView(null);
      setTableView(null);
      setDrawingView(null);
      setGraphView(null);
      setMoodboardView(null);
      setTasksView(() => Tasks);
    } catch (e) {
      setError(String(e));
    }
  }

  async function showTable() {
    setError("");
    try {
      const { Table } = await import("./table/Table");
      if (!(await closeEditor())) return;
      setJournalView(null);
      setCalendarView(null);
      setTasksView(null);
      setSettingsView(null);
      setDrawingView(null);
      setGraphView(null);
      setMoodboardView(null);
      setTableView(() => Table);
    } catch (e) {
      setError(String(e));
    }
  }

  async function showDrawing() {
    setError("");
    try {
      const { Drawing } = await import("./drawing/Drawing");
      if (!(await closeEditor())) return;
      setJournalView(null);
      setCalendarView(null);
      setTasksView(null);
      setSettingsView(null);
      setTableView(null);
      setGraphView(null);
      setMoodboardView(null);
      setDrawingView(() => Drawing);
    } catch (e) {
      setError(String(e));
    }
  }

  async function showMoodboard() {
    setError("");
    try {
      const { Moodboard } = await import("./moodboard/Moodboard");
      if (!(await closeEditor())) return;
      setJournalView(null);
      setCalendarView(null);
      setTasksView(null);
      setSettingsView(null);
      setTableView(null);
      setDrawingView(null);
      setGraphView(null);
      setMoodboardView(() => Moodboard);
    } catch (e) {
      setError(String(e));
    }
  }

  async function showGraph() {
    setError("");
    try {
      const { Graph } = await import("./graph/Graph");
      if (!(await closeEditor())) return;
      setJournalView(null);
      setCalendarView(null);
      setTasksView(null);
      setSettingsView(null);
      setTableView(null);
      setDrawingView(null);
      setMoodboardView(null);
      setGraphView(() => Graph);
    } catch (e) {
      setError(String(e));
    }
  }

  async function showSettings() {
    setError("");
    try {
      const { Settings } = await import("./settings/Settings");
      // Pressing Settings again there keeps the note.
      const open = settingsView() ? noteBefore() : current();
      if (!(await closeEditor())) return;
      setNoteBefore(open);
      setJournalView(null);
      setCalendarView(null);
      setTasksView(null);
      setTableView(null);
      setDrawingView(null);
      setGraphView(null);
      setMoodboardView(null);
      setSettingsView(() => Settings);
    } catch (e) {
      setError(String(e));
    }
  }

  async function newNote() {
    setError("");
    try {
      const path = await createNote();
      setNotes(await listNotes());
      await openNote(path);
    } catch (e) {
      setError(String(e));
    }
  }

  // Reopen last session's vault. If it moved or was deleted, just show the button.
  // shortcut: no "vault missing" screen yet; the designed one comes with the vault switcher.
  if ("__TAURI_INTERNALS__" in window) {
    lastVault()
      .then((folder) => (folder ? open(folder) : undefined))
      .catch(() => {});
  }

  const plus = (
    <svg
      width="16"
      height="16"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="2.4"
      stroke-linecap="round"
      aria-hidden="true"
    >
      <path d="M12 5v14M5 12h14" />
    </svg>
  );

  const noteButton = (path: string, name: string) => (
    <button
      type="button"
      class="note-link"
      title={path}
      data-path={path}
      aria-current={current() === path ? "page" : undefined}
      onClick={() => openNote(path)}
    >
      {name}
    </button>
  );

  return (
    <div class="app">
      <aside class="sidebar">
        <div class="sidebar-head">
          <span class="logo">foxnotes</span>
          <Show when={notes()}>
            <button
              type="button"
              class="round-button"
              aria-label="New note"
              title="New note"
              onClick={newNote}
            >
              {plus}
            </button>
          </Show>
        </div>
        <nav
          ref={sidebar}
          aria-label="Notes"
          style={{ flex: 1, "min-height": 0, display: "flex", "flex-direction": "column" }}
        >
          <Show when={notes()}>
            <div class="meta sidebar-tabs">
              <button
                type="button"
                class="bar-button"
                aria-pressed={tagList() ? "false" : "true"}
                onClick={() => showTags(false)}
              >
                Notes
              </button>
              <button
                type="button"
                class="bar-button"
                aria-pressed={tagList() ? "true" : "false"}
                onClick={() => showTags(true)}
              >
                Tags
              </button>
              <button
                type="button"
                class="bar-button"
                title="Open today’s daily note"
                onClick={openToday}
              >
                Today
              </button>
              <button
                type="button"
                class="bar-button"
                title="Quick capture (Ctrl Shift N)"
                onClick={showCapture}
              >
                Capture
              </button>
              <button
                type="button"
                class="bar-button"
                aria-pressed={journalView() ? "true" : "false"}
                onClick={showJournal}
              >
                Journal
              </button>
              <button
                type="button"
                class="bar-button"
                aria-pressed={calendarView() ? "true" : "false"}
                onClick={showCalendar}
              >
                Calendar
              </button>
              <button
                type="button"
                class="bar-button"
                aria-pressed={tasksView() ? "true" : "false"}
                onClick={showTasks}
              >
                Tasks
              </button>
              <button
                type="button"
                class="bar-button"
                aria-pressed={tableView() ? "true" : "false"}
                onClick={showTable}
              >
                Table
              </button>
              <button
                type="button"
                class="bar-button"
                aria-pressed={drawingView() ? "true" : "false"}
                aria-label={hiddenDrawing() ? "Draw, unsaved drawing" : undefined}
                title={hiddenDrawing() ? "Unsaved drawing" : undefined}
                onClick={showDrawing}
              >
                Draw
                <Show when={hiddenDrawing()}>
                  <span class="unsaved-dot" />
                </Show>
              </button>
              <button
                type="button"
                class="bar-button"
                aria-pressed={graphView() ? "true" : "false"}
                onClick={showGraph}
              >
                Graph
              </button>
              <button
                type="button"
                class="bar-button"
                aria-pressed={moodboardView() ? "true" : "false"}
                onClick={showMoodboard}
              >
                Boards
              </button>
              <Show when={!tagList() && tagFilter()}>
                {(f) => (
                  <button
                    type="button"
                    class="bar-button accent"
                    aria-label={`Show all notes, not only #${f().tag}`}
                    onClick={() => setTagFilter(null)}
                  >
                    #{f().tag} ×
                  </button>
                )}
              </Show>
            </div>
          </Show>
          <Show when={tagList()}>
            {(tags) => (
              <ul class="note-list">
                <For each={tags()}>
                  {([tag, count]) => (
                    <li>
                      <button type="button" class="note-link" onClick={() => pickTag(tag)}>
                        <span style={{ flex: 1 }}>#{tag}</span>
                        <span class="meta">{count}</span>
                      </button>
                    </li>
                  )}
                </For>
                <Show when={!tags().length}>
                  <li class="meta tag-empty">No tags yet. Type #tag in a note.</li>
                </Show>
              </ul>
            )}
          </Show>
          <Show when={notes() && !tagList()}>
            <label class="meta note-sort">
              Sort
              <select
                value={noteOrder()}
                onChange={(e) => {
                  const order = e.currentTarget.value as NoteOrder;
                  saveOrder(order);
                  setNoteOrder(order);
                }}
              >
                <option value="name">Name</option>
                <option value="edited">Last edited</option>
                <option value="created">Created</option>
              </select>
            </label>
          </Show>
          <Show
            when={groups()}
            fallback={
              <ul class="note-list" hidden={!!tagList()}>
                <For each={shownNotes()}>
                  {(note) => <li>{noteButton(note.path, note.name)}</li>}
                </For>
              </ul>
            }
          >
            {(all) => (
              <div class="note-list" hidden={!!tagList()}>
                {/* By id and path, so that a button stays while its note stays under a heading. */}
                <For each={all().map((group) => group.id)}>
                  {(id) => {
                    const group = () => all().find((g) => g.id === id);
                    return (
                      <>
                        <h2 class="meta note-group" id={`notes-${id}`}>
                          {group()?.label}
                        </h2>
                        <ul class="note-group-list" aria-labelledby={`notes-${id}`}>
                          <For each={group()?.paths ?? []}>
                            {(path) => <li>{noteButton(path, noteName(path))}</li>}
                          </For>
                        </ul>
                      </>
                    );
                  }}
                </For>
              </div>
            )}
          </Show>
        </nav>
        <div class="sidebar-foot">
          <Show when={notes()}>
            {(list) => (
              <button
                type="button"
                class="meta vault-button"
                title="Open another vault"
                onClick={chooseVault}
              >
                {vaultName()} · {list().length} notes
              </button>
            )}
          </Show>
          <button
            type="button"
            class="meta vault-button settings-button"
            aria-pressed={settingsView() ? "true" : "false"}
            onClick={showSettings}
          >
            Settings
          </button>
        </div>
      </aside>
      <main class="editor-pane">
        <div class="meta editor-bar">
          <span>{current() ?? ""}</span>
          <Show when={current() && shiftDay(noteName(current() ?? ""), 0)}>
            {(day) => (
              <>
                <button
                  type="button"
                  class="bar-button"
                  onClick={() => openDay(shiftDay(day(), -1) ?? day())}
                >
                  ‹ Yesterday
                </button>
                <button
                  type="button"
                  class="bar-button"
                  onClick={() => openDay(shiftDay(day(), 1) ?? day())}
                >
                  Tomorrow ›
                </button>
              </>
            )}
          </Show>
          <span style={{ flex: 1 }} />
          <Show when={current()}>
            <span role="status">{notice() || saveState()}</span>
            <Show when={lastRename()}>
              <button type="button" class="bar-button accent" onClick={undoLastRename}>
                Undo
              </button>
            </Show>
            <button type="button" class="bar-button" onClick={remove}>
              Delete
            </button>
          </Show>
          <Show when={!current() && notice()}>
            <span role="status">{notice()}</span>
          </Show>
          <Show when={!current() && deleted()}>
            {(gone) => (
              <span role="status">
                Deleted {noteName(gone().path)}.{" "}
                <button type="button" class="bar-button accent" onClick={undoDelete}>
                  Undo
                </button>
              </span>
            )}
          </Show>
        </div>
        <div class="editor-scroll">
          <Show when={journalView()}>
            {(View) => {
              const Component = View();
              return (
                <Component
                  notes={notes() ?? []}
                  read={readNote}
                  onOpen={(path) => openNote(path)}
                  onToday={openToday}
                  onAdd={async (line) => {
                    await appendDaily(dayName(new Date()), line);
                    setNotes(await listNotes());
                  }}
                />
              );
            }}
          </Show>
          <Show when={calendarView()}>
            {(View) => {
              const Component = View();
              return (
                <Component
                  notes={notes() ?? []}
                  properties={noteProperties}
                  createdNames={async () => (await dateNames()).knownCreated}
                  onOpen={(path) => openNote(path)}
                  onWrite={openDay}
                  files={
                    isWindowsApp
                      ? {
                          list: calendarFiles,
                          events: calendarEvents,
                          add: addCalendarFile,
                          remove: removeCalendarFile,
                          meet: async (event) => {
                            const path = await meetingNote(event);
                            setNotes(await listNotes());
                            await openNote(path, false, true);
                          },
                        }
                      : undefined
                  }
                />
              );
            }}
          </Show>
          <Show when={tasksView()}>
            {(View) => {
              const Component = View();
              return (
                <Component
                  load={openTasks}
                  complete={completeTask}
                  onOpen={(path) => openNote(path)}
                />
              );
            }}
          </Show>
          <Show when={moodboardView()}>
            {(View) => {
              const Component = View();
              return (
                <Component
                  list={listCanvases}
                  savePicture={saveDrawing}
                  read={readNote}
                  write={writeNote}
                  readImage={readImage}
                  notes={() => notes() ?? []}
                  openNote={(path) => openNote(path)}
                />
              );
            }}
          </Show>
          <Show when={graphView()}>
            {(View) => {
              const Component = View();
              return (
                <Component
                  notes={(notes() ?? []).map((n) => n.path)}
                  load={linkGraph}
                  onOpen={(path) => openNote(path)}
                />
              );
            }}
          </Show>
          <Show when={drawingView() ?? keptDrawing()}>
            {(View) => {
              const Component = View();
              return (
                <Component
                  shown={!!drawingView()}
                  onKeep={(keep) => setKeptDrawing(() => (keep ? Component : null))}
                  controls={(controls) => {
                    drawing = controls;
                  }}
                  vault={() => drawingVault}
                  save={saveDrawing}
                  list={listDrawings}
                  read={readDrawing}
                  stat={drawingStat}
                  replace={replaceDrawing}
                  readImage={readImage}
                />
              );
            }}
          </Show>
          <Show when={tableView()}>
            {(View) => {
              const Component = View();
              return (
                <Component
                  load={noteProperties}
                  onOpen={(path) => openNote(path)}
                  save={saveBase}
                  bases={listBases}
                  read={readNote}
                  setProperty={setProperty}
                  readImage={readImage}
                />
              );
            }}
          </Show>
          <Show when={settingsView()}>
            {(View) => {
              const Component = View();
              return (
                <Component
                  onExport={notes() ? showExport : undefined}
                  vault={vaultFolder()}
                  changeNotes={changeNotes}
                />
              );
            }}
          </Show>
          <article
            class="article"
            hidden={
              !!journalView() ||
              !!calendarView() ||
              !!tasksView() ||
              !!settingsView() ||
              !!tableView() ||
              !!drawingView() ||
              !!graphView() ||
              !!moodboardView()
            }
          >
            <Show when={error()}>
              <p role="alert" class="error">
                {error()}
              </p>
            </Show>
            <Show when={!current()}>
              <div class="empty">
                <Show
                  when={notes()}
                  fallback={
                    <div class="welcome">
                      <h1 class="welcome-logo">foxnotes</h1>
                      <p class="welcome-lead">
                        Your notes, as plain Markdown files in a folder you own.
                      </p>
                      <p style={{ margin: 0 }}>
                        Pick a folder of notes. An Obsidian vault works as it is, and any empty
                        folder can start a new one.
                      </p>
                      <button type="button" class="primary-button" onClick={chooseVault}>
                        Open vault
                      </button>
                    </div>
                  }
                >
                  <p style={{ margin: 0 }}>Pick a note, or start a new one.</p>
                  <button type="button" class="primary-button" onClick={newNote}>
                    New note
                  </button>
                </Show>
              </div>
            </Show>
            <Show when={current()}>
              {(path) => (
                <input
                  class="note-title"
                  aria-label="Note name"
                  value={noteName(path())}
                  onChange={(e) => rename(e.currentTarget)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") e.currentTarget.blur();
                  }}
                />
              )}
            </Show>
            <Show when={dates()?.path === current() && dates()}>
              {(found) => (
                <NoteDatesLine
                  dates={found()}
                  now={now()}
                  open={infoOpen()}
                  counts={counts()}
                  linkedFrom={linkedFrom().length}
                  path={found().path}
                  onOpen={showInfo}
                />
              )}
            </Show>
            <div ref={editorHost} />
          </article>
        </div>
        <Show when={current()}>
          <div class="meta editor-bar" title={linkedFrom().join("\n")}>
            {linkedFrom().length} {linkedFrom().length === 1 ? "backlink" : "backlinks"}
          </div>
        </Show>
      </main>
      <Show when={sheet()}>
        {(s) => (
          <div class="scrim">
            <button
              type="button"
              class="scrim-close"
              aria-label="Cancel rename"
              tabindex={-1}
              onClick={cancelRename}
            />
            <div
              class="popup sheet"
              role="dialog"
              aria-modal="true"
              aria-labelledby="rename-sheet-title"
              onKeyDown={(e) => {
                if (e.key === "Escape") cancelRename();
              }}
            >
              <h2 id="rename-sheet-title" class="sheet-title">
                {linksTitle(s().preview)}{" "}
              </h2>
              <ul class="sheet-list">
                <For each={s().preview}>
                  {([path, count]) => (
                    <li>
                      {path.replace(/\.md$/i, "")} <span class="meta">· {count}</span>
                    </li>
                  )}
                </For>
              </ul>
              <div class="sheet-actions">
                <button type="button" class="bar-button" onClick={cancelRename}>
                  Cancel
                </button>
                <button
                  type="button"
                  class="primary-button"
                  ref={(b) => queueMicrotask(() => b.focus())}
                  onClick={() => doRename(s().input)}
                >
                  Rename
                </button>
              </div>
            </div>
          </div>
        )}
      </Show>
      <Show when={capture()}>
        {(Window) => {
          const Component = Window();
          return <Component save={saveCapture} onClose={() => setCapture(null)} />;
        }}
      </Show>
      <Show when={exporter()}>
        {(Window) => {
          const Component = Window();
          return (
            <Component
              note={exportNote()}
              prepare={saveOpenNote}
              // The watcher doesn't report a folder that is renamed into place.
              onImported={async () => {
                await refreshNotes().catch((e) => setError(String(e)));
              }}
              onClose={() => setExporter(null)}
            />
          );
        }}
      </Show>
      <Show when={search()}>
        {(Finder) => {
          const Component = Finder();
          return (
            <Component
              onClose={() => setSearch(null)}
              onPick={(path) => {
                setSearch(null);
                openNote(path);
              }}
            />
          );
        }}
      </Show>
      <Show when={switcher()}>
        {(Picker) => {
          const Component = Picker();
          return (
            <Component
              notes={notes() ?? []}
              onClose={() => setSwitcher(null)}
              onPick={(path) => {
                setSwitcher(null);
                openNote(path);
              }}
            />
          );
        }}
      </Show>
    </div>
  );
}
