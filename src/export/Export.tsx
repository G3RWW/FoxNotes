import { createSignal, For, flush, onSettled, Show } from "solid-js";
import { exportZip, listFolders } from "../vault";
import { savedText } from "./summary";

// Export (Settings, "Your notes"): a zip of the vault or of one folder, as Markdown or as web
// pages. Rust asks where to save it and writes it. Loaded on first use.

export function Export(props: {
  /** Save pending typing; an error stops the export. */
  prepare: () => Promise<void>;
  onClose: () => void;
}) {
  const [scope, setScope] = createSignal<"vault" | "folder">("vault");
  const [folders, setFolders] = createSignal<string[]>([]);
  const [folder, setFolder] = createSignal("");
  const [format, setFormat] = createSignal<"markdown" | "html">("markdown");
  const [stage, setStage] = createSignal<"form" | "busy" | "done">("form");
  const [status, setStatus] = createSignal("");
  const [error, setError] = createSignal("");
  let dialog!: HTMLDialogElement;
  let statusLine!: HTMLParagraphElement;
  let exportButton: HTMLButtonElement | undefined;
  let doneButton: HTMLButtonElement | undefined;
  let before: Element | null = null;
  // A plain flag too: a second press can arrive before the `stage` signal updates.
  let busy = false;

  onSettled(() => {
    before = document.activeElement;
    dialog.showModal();
    listFolders().then(
      (list) => {
        setFolder(list[0] ?? "");
        setFolders(list);
      },
      (e) => setError(`Couldn't list the folders: ${e}`),
    );
  });

  // Tells the app at once: the browser's own close event can come late.
  let gone = false;
  function close() {
    if (gone || busy) return;
    gone = true;
    dialog.close();
    props.onClose();
    if (before instanceof HTMLElement) before.focus();
  }

  async function run() {
    if (busy) return;
    busy = true;
    setStage("busy");
    setError("");
    setStatus("Exporting…");
    // The pressed button turns off, which would drop the focus out of the window.
    statusLine.focus();
    let saved = "";
    let failed = "";
    try {
      await props.prepare();
      const done = await exportZip(scope() === "folder" ? folder() : "", format());
      if (done) saved = savedText(done);
    } catch (e) {
      failed = `Couldn't export: ${e instanceof Error ? e.message : e}`;
    }
    busy = false;
    setStatus(saved);
    setError(failed);
    setStage(saved ? "done" : "form");
    flush();
    (saved ? doneButton : exportButton)?.focus();
  }

  return (
    <dialog
      ref={dialog}
      class="capture export"
      aria-labelledby="export-title"
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
      onKeyDown={(e) => {
        // The browser lets a second Esc through `cancel`, so stop the key itself.
        if (e.key === "Escape" && busy) e.preventDefault();
      }}
      onClose={() => {
        if (busy) dialog.showModal();
        else close();
      }}
    >
      <h2 id="export-title" class="sheet-title">
        Export
      </h2>
      <fieldset class="export-part" disabled={stage() !== "form"}>
        <legend class="meta">What</legend>
        <div class="export-scope">
          <label class="export-pill">
            <input
              type="radio"
              name="export-scope"
              checked={scope() === "vault"}
              onChange={() => setScope("vault")}
            />
            Whole vault
          </label>
          <label class="export-pill">
            <input
              type="radio"
              name="export-scope"
              checked={scope() === "folder"}
              disabled={!folders().length}
              onChange={() => setScope("folder")}
            />
            Folder
          </label>
          <Show when={scope() === "folder"}>
            <select aria-label="Folder" onChange={(e) => setFolder(e.currentTarget.value)}>
              <For each={folders()}>
                {(path) => (
                  <option value={path} selected={path === folder()}>
                    {path}
                  </option>
                )}
              </For>
            </select>
          </Show>
        </div>
      </fieldset>
      <fieldset class="export-part" disabled={stage() !== "form"}>
        <legend class="meta">Format</legend>
        <div class="export-formats">
          <label class="export-card">
            <input
              type="radio"
              name="export-format"
              checked={format() === "markdown"}
              onChange={() => setFormat("markdown")}
            />
            <span>
              Zip of Markdown
              <small>
                Notes, attachments and drawings, as in the vault. Obsidian's settings are left out.
              </small>
            </span>
          </label>
          <label class="export-card">
            <input
              type="radio"
              name="export-format"
              checked={format() === "html"}
              onChange={() => setFormat("html")}
            />
            <span>
              HTML
              <small>One page per note, links kept. Unzip it and open index.html.</small>
            </span>
          </label>
        </div>
      </fieldset>
      <Show when={error()}>
        <p role="alert" class="error">
          {error()}
        </p>
      </Show>
      <div class="sheet-actions">
        <p ref={statusLine} role="status" class="export-status" tabindex="-1">
          {status()}
        </p>
        <Show
          when={stage() === "done"}
          fallback={
            <>
              <button
                type="button"
                class="bar-button"
                disabled={stage() === "busy"}
                onClick={close}
              >
                Cancel
              </button>
              <button
                type="button"
                class="primary-button"
                ref={exportButton}
                disabled={stage() === "busy"}
                onClick={run}
              >
                Export
              </button>
            </>
          }
        >
          <button type="button" class="primary-button" ref={doneButton} onClick={close}>
            Done
          </button>
        </Show>
      </div>
    </dialog>
  );
}
