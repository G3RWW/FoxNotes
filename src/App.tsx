import { createSignal, For, onCleanup, Show } from "solid-js";
import type { Autosave } from "./editor/autosave";
import {
  createNote,
  lastVault,
  listNotes,
  type NoteEntry,
  onNotesChanged,
  openVault,
  pickVaultFolder,
  readNote,
  renameNote,
  writeNote,
} from "./vault";

// Step 3: pick a vault, list its notes, edit one with autosave. The sidebar and editor
// chrome from the design canvas replace this plain layout in later chunks.
export function App() {
  const [notes, setNotes] = createSignal<NoteEntry[] | null>(null);
  const [current, setCurrent] = createSignal<string | null>(null);
  const [error, setError] = createSignal("");
  let stopWatching: (() => void) | undefined;
  let editorHost!: HTMLDivElement;
  let editor: import("@codemirror/view").EditorView | undefined;
  let autosave: Autosave | undefined;

  onCleanup(() => {
    stopWatching?.();
    autosave?.flush();
    editor?.destroy();
  });

  async function open(folder: string) {
    setNotes(await openVault(folder));
    stopWatching ??= await onNotesChanged(async (paths) => {
      setNotes(await listNotes());
      const path = current();
      if (path && paths.includes(path)) await reloadOpenNote(path);
    });
  }

  // The open note changed on disk (Obsidian, sync, or our own save). Show the disk version,
  // but never while FoxNotes has typing waiting or being saved: that text wins.
  // shortcut: a real both-sides-edited conflict keeps ours silently; file recovery adds the diff.
  async function reloadOpenNote(path: string) {
    if (!editor || autosave?.busy()) return;
    try {
      const text = await readNote(path);
      if (current() !== path || autosave?.busy()) return;
      const { replaceText } = await import("./editor/editor");
      replaceText(editor, text);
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

  async function openNote(path: string) {
    setError("");
    try {
      await autosave?.flush();
      const [text, { createEditor }, { createAutosave }] = await Promise.all([
        readNote(path),
        import("./editor/editor"),
        import("./editor/autosave"),
      ]);
      editor?.destroy();
      const saver = createAutosave(
        (t) => writeNote(path, t),
        500,
        (e) => setError(`Couldn't save ${path}: ${e}`),
      );
      autosave = saver;
      editor = createEditor(editorHost, text, (t) => saver.changed(t));
      setCurrent(path);
    } catch (e) {
      setError(String(e));
    }
  }

  if ("__TAURI_INTERNALS__" in window) {
    // Closing waits for this handler, so text typed just before closing is saved. If the save
    // fails the window stays open with the error showing, so nothing typed is lost.
    import("@tauri-apps/api/window").then(({ getCurrentWindow }) =>
      getCurrentWindow().onCloseRequested(async (event) => {
        if (autosave && !(await autosave.flush())) event.preventDefault();
      }),
    );
  }

  const noteName = (path: string) => path.slice(path.lastIndexOf("/") + 1).replace(/\.md$/i, "");

  async function rename(input: HTMLInputElement) {
    const path = current();
    if (!path || input.value.trim() === noteName(path)) return;
    setError("");
    try {
      await autosave?.flush();
      const newPath = await renameNote(path, input.value);
      setNotes(await listNotes());
      await openNote(newPath);
    } catch (e) {
      input.value = noteName(path);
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

  return (
    <div
      style={{
        display: "flex",
        height: "100vh",
        background: "var(--bg)",
        color: "var(--text)",
        "font-family": "Inter, system-ui, sans-serif",
      }}
    >
      <nav
        aria-label="Notes"
        style={{
          width: "280px",
          "flex-shrink": 0,
          padding: "24px 16px",
          "overflow-y": "auto",
          "border-right": "1px solid var(--border)",
        }}
      >
        <h1 style={{ "font-size": "28px", "font-weight": 600, margin: "0 0 16px" }}>FoxNotes</h1>
        <button
          type="button"
          onClick={chooseVault}
          style={{
            "min-height": "40px",
            padding: "0 16px",
            "border-radius": "8px",
            border: "none",
            background: "var(--accent)",
            color: "var(--accent-text)",
            "font-size": "14px",
            "font-weight": 500,
            cursor: "pointer",
          }}
        >
          {notes() ? "Open another vault" : "Open vault"}
        </button>
        <Show when={notes()}>
          {(list) => (
            <>
              <button
                type="button"
                onClick={newNote}
                style={{
                  display: "block",
                  "margin-top": "8px",
                  "min-height": "40px",
                  padding: "0 16px",
                  "border-radius": "8px",
                  border: "1px solid var(--border)",
                  background: "transparent",
                  color: "var(--text)",
                  "font-size": "14px",
                  "font-weight": 500,
                  cursor: "pointer",
                }}
              >
                New note
              </button>
              <p
                style={{
                  "font-family": "'JetBrains Mono', monospace",
                  "font-size": "12px",
                  "text-transform": "uppercase",
                  color: "var(--text-muted)",
                  margin: "24px 0 8px",
                }}
              >
                {list().length} notes
              </p>
              <ul style={{ "list-style": "none", margin: 0, padding: 0 }}>
                <For each={list()}>
                  {(note) => (
                    <li>
                      <button
                        type="button"
                        title={note.path}
                        aria-current={current() === note.path ? "page" : undefined}
                        onClick={() => openNote(note.path)}
                        style={{
                          width: "100%",
                          "min-height": "40px",
                          padding: "8px",
                          "text-align": "left",
                          border: "none",
                          "border-radius": "8px",
                          background: current() === note.path ? "var(--surface-2)" : "transparent",
                          color: "var(--text)",
                          "font-size": "15px",
                          cursor: "pointer",
                        }}
                      >
                        {note.name}
                      </button>
                    </li>
                  )}
                </For>
              </ul>
            </>
          )}
        </Show>
      </nav>
      <main style={{ flex: 1, "min-width": 0, padding: "48px", "overflow-y": "auto" }}>
        <Show when={error()}>
          <p role="alert" style={{ color: "var(--text)", margin: "0 0 16px" }}>
            {error()}
          </p>
        </Show>
        <Show when={!current()}>
          <p style={{ color: "var(--text-muted)" }}>
            {notes() ? "Pick a note to start writing." : "Open a vault to see your notes."}
          </p>
        </Show>
        <Show when={current()}>
          {(path) => (
            <input
              aria-label="Note name"
              value={noteName(path())}
              onChange={(e) => rename(e.currentTarget)}
              onKeyDown={(e) => {
                if (e.key === "Enter") e.currentTarget.blur();
              }}
              style={{
                display: "block",
                width: "100%",
                "max-width": "720px",
                margin: "0 auto 16px",
                padding: 0,
                border: "none",
                background: "transparent",
                color: "var(--text)",
                "font-family": "Inter, system-ui, sans-serif",
                "font-size": "32px",
                "font-weight": 600,
                outline: "none",
              }}
            />
          )}
        </Show>
        <div ref={editorHost} style={{ "max-width": "720px", margin: "0 auto" }} />
      </main>
    </div>
  );
}
