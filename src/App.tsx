import { createSignal, For, onCleanup, Show } from "solid-js";
import {
  lastVault,
  listNotes,
  type NoteEntry,
  onNotesChanged,
  openVault,
  pickVaultFolder,
} from "./vault";

// Step 3, chunk 1: pick a vault folder and list its notes. The sidebar and editor from the
// design canvas replace this plain list in the next chunks.
export function App() {
  const [notes, setNotes] = createSignal<NoteEntry[] | null>(null);
  const [error, setError] = createSignal("");
  let stopWatching: (() => void) | undefined;
  onCleanup(() => stopWatching?.());

  async function open(folder: string) {
    setNotes(await openVault(folder));
    stopWatching ??= await onNotesChanged(async () => setNotes(await listNotes()));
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

  // Reopen last session's vault. If it moved or was deleted, just show the button.
  // shortcut: no "vault missing" screen yet; the designed one comes with the vault switcher.
  if ("__TAURI_INTERNALS__" in window) {
    lastVault()
      .then((folder) => (folder ? open(folder) : undefined))
      .catch(() => {});
  }

  return (
    <main
      style={{
        "min-height": "100vh",
        background: "var(--bg)",
        color: "var(--text)",
        "font-family": "Inter, system-ui, sans-serif",
        padding: "24px",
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
      <Show when={error()}>
        <p role="alert" style={{ color: "var(--text)" }}>
          Couldn't open that folder: {error()}
        </p>
      </Show>
      <Show when={notes()}>
        {(list) => (
          <section style={{ "margin-top": "24px" }}>
            <p
              style={{
                "font-family": "'JetBrains Mono', monospace",
                "font-size": "12px",
                "text-transform": "uppercase",
                color: "var(--text-muted)",
              }}
            >
              {list().length} notes
            </p>
            <ul style={{ "list-style": "none", margin: 0, padding: 0 }}>
              <For each={list()}>
                {(note) => (
                  <li
                    title={note.path}
                    style={{
                      padding: "8px 0",
                      "border-bottom": "1px solid var(--border)",
                      "font-size": "15px",
                    }}
                  >
                    {note.name}
                  </li>
                )}
              </For>
            </ul>
          </section>
        )}
      </Show>
    </main>
  );
}
