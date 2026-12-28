import { createSignal, For, flush, onSettled, Show, untrack } from "solid-js";
import {
  exportPdf,
  exportZip,
  type Imported,
  importFolder,
  importNotion,
  importTexts,
  listFolders,
} from "../vault";
import { importedText, savedPdfText, savedText } from "./summary";

// Export and import (Settings, "Your notes"). Export: the open note as a PDF, or a zip of the
// vault or of one folder, as Markdown or as web pages. Import: a Notion export, a copy of a
// folder, or text files as notes. Rust opens the Windows dialogs and does the work. Loaded on
// first use.

export function Export(props: {
  /** The open note, when it can be exported as a PDF. */
  note?: string;
  /** Save pending typing; an error stops the export. */
  prepare: () => Promise<void>;
  /** Show the new notes in the app; deals with its own errors. */
  onImported: () => Promise<void>;
  onClose: () => void;
}) {
  // Kept from the start: a note deleted meanwhile must give an error, not another export.
  const note = untrack(() => props.note);
  const [scope, setScope] = createSignal<"note" | "vault" | "folder">(note ? "note" : "vault");
  const [folders, setFolders] = createSignal<string[]>([]);
  const [folder, setFolder] = createSignal("");
  const [format, setFormat] = createSignal<"markdown" | "html">("markdown");
  const [stage, setStage] = createSignal<"form" | "busy" | "done">("form");
  const [status, setStatus] = createSignal("");
  const [error, setError] = createSignal("");
  let dialog!: HTMLDialogElement;
  let statusLine!: HTMLParagraphElement;
  let exportButton: HTMLButtonElement | undefined;
  let notionButton: HTMLButtonElement | undefined;
  let folderButton: HTMLButtonElement | undefined;
  let textsButton: HTMLButtonElement | undefined;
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

  // `work` returns the line to show when done, or nothing when the user cancelled.
  async function run(
    label: string,
    failure: string,
    work: () => Promise<string>,
    pressed: () => HTMLButtonElement | undefined,
  ) {
    if (busy) return;
    busy = true;
    setStage("busy");
    setError("");
    setStatus(label);
    // The pressed button turns off, which would drop the focus out of the window.
    statusLine.focus();
    let result = "";
    let failed = "";
    try {
      result = await work();
    } catch (e) {
      failed = `${failure}: ${e instanceof Error ? e.message : e}`;
    }
    busy = false;
    setStatus(result);
    setError(failed);
    setStage(result ? "done" : "form");
    flush();
    (result ? doneButton : pressed())?.focus();
  }

  const runExport = () =>
    run(
      "Exporting…",
      "Couldn't export",
      async () => {
        await props.prepare();
        if (scope() === "note" && note) {
          const saved = await exportPdf(note);
          return saved ? savedPdfText(saved) : "";
        }
        const done = await exportZip(scope() === "folder" ? folder() : "", format());
        return done ? savedText(done) : "";
      },
      () => exportButton,
    );

  const runImport = (
    pick: () => Promise<Imported | null>,
    pressed: () => HTMLButtonElement | undefined,
  ) =>
    run(
      "Importing…",
      "Couldn't import",
      async () => {
        const done = await pick();
        if (!done) return "";
        await props.onImported();
        return importedText(done);
      },
      pressed,
    );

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
        Export and import
      </h2>
      <div class="export-columns">
        <div>
          <fieldset class="export-part" disabled={stage() !== "form"}>
            <legend class="meta">What</legend>
            <div class="export-scope">
              <Show when={note}>
                <label class="export-pill">
                  <input
                    type="radio"
                    name="export-scope"
                    checked={scope() === "note"}
                    onChange={() => setScope("note")}
                  />
                  This note
                </label>
              </Show>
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
              <Show
                when={scope() !== "note"}
                fallback={
                  <label class="export-card">
                    <input type="radio" name="export-note-format" checked />
                    <span>
                      PDF
                      <small>Plain print style, A4</small>
                    </span>
                  </label>
                }
              >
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
                      Notes, attachments and drawings, as in the vault. Obsidian's settings are left
                      out.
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
              </Show>
            </div>
          </fieldset>
        </div>
        <fieldset class="export-part" disabled={stage() !== "form"}>
          <legend class="meta">Import from</legend>
          <div class="export-formats">
            <button
              type="button"
              class="export-card"
              ref={notionButton}
              onClick={() => runImport(importNotion, () => notionButton)}
            >
              <UploadIcon />
              <span>
                Notion export
                <small>.zip of Markdown and CSV</small>
              </span>
            </button>
            <button
              type="button"
              class="export-card"
              ref={folderButton}
              onClick={() => runImport(importFolder, () => folderButton)}
            >
              <UploadIcon />
              <span>
                Markdown folder
                <small>Copies into the vault</small>
              </span>
            </button>
            <button
              type="button"
              class="export-card"
              ref={textsButton}
              onClick={() => runImport(importTexts, () => textsButton)}
            >
              <UploadIcon />
              <span>
                Text files
                <small>.txt become .md, in the inbox</small>
              </span>
            </button>
          </div>
        </fieldset>
      </div>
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
                onClick={runExport}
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

const UploadIcon = () => (
  <svg
    width="16"
    height="16"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <path d="M12 16V4M7 9l5-5 5 5M4 16v3a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3" />
  </svg>
);
