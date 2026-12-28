import { createSignal, onSettled, Show } from "solid-js";
import { dayName } from "../journal/entries";
import { captureShortcut, readClipboard } from "../vault";
import { plainLines } from "./paste";

// Quick capture (Ctrl Shift N, or Win Alt N from any program): jot something into the inbox without leaving the current note.
// Loaded on first use.

/** Unsaved text, kept in memory so reopening shows it again. */
let draft = "";

export function Capture(props: { save: (text: string) => Promise<void>; onClose: () => void }) {
  const [text, setText] = createSignal(draft);
  const [saving, setSaving] = createSignal(false);
  const [error, setError] = createSignal("");
  const [status, setStatus] = createSignal("");
  const [pasting, setPasting] = createSignal(false);
  const [hasShortcut, setHasShortcut] = createSignal(false);
  let dialog!: HTMLDialogElement;
  let input!: HTMLTextAreaElement;
  let before: Element | null = null;
  // A plain flag too: a second Ctrl Enter can arrive before the `saving` signal updates.
  let busy = false;
  let reading = false;

  onSettled(() => {
    before = document.activeElement;
    dialog.showModal();
    input.focus();
    captureShortcut().then(setHasShortcut, () => {});
  });

  // Tells the app at once: the browser's own close event can come late, and the shortcut pressed
  // in between would be ignored.
  let gone = false;
  function close() {
    if (gone) return;
    gone = true;
    dialog.close();
    props.onClose();
    // A pop-up can have opened underneath meanwhile (the rename sheet): focus belongs there.
    const popup = document.querySelector(".popup");
    const back =
      popup && !popup.contains(before) ? popup.querySelector("input, .primary-button") : before;
    if (back instanceof HTMLElement) back.focus();
  }

  async function paste() {
    if (busy || reading) return;
    reading = true;
    setPasting(true);
    setError("");
    setStatus("");
    try {
      const added = plainLines(await readClipboard());
      if (gone) return;
      if (added) {
        input.setRangeText(added, input.selectionStart, input.selectionEnd, "end");
        draft = input.value;
        setText(draft);
      } else setStatus("No text on the clipboard");
    } catch (e) {
      if (!gone) setError(`Couldn't read the clipboard: ${e}`);
    }
    reading = false;
    setPasting(false);
    if (!gone) input.focus();
  }

  async function save() {
    const value = input.value;
    // Not while the clipboard is being read: the save would miss its text.
    if (busy || reading || !value.trim()) return;
    busy = true;
    setSaving(true);
    setError("");
    setStatus("");
    try {
      await props.save(value);
      draft = "";
      close();
    } catch (e) {
      setError(String(e));
      setSaving(false);
      busy = false;
    }
  }

  return (
    <dialog
      ref={dialog}
      class="capture"
      aria-labelledby="capture-title"
      onCancel={(e) => {
        e.preventDefault();
        if (!busy) close();
      }}
      onClose={close}
      onKeyDown={(e) => {
        if (e.key === "Enter" && e.ctrlKey) {
          e.preventDefault();
          save();
        }
      }}
    >
      <div class="capture-head">
        <h2 id="capture-title" class="capture-title">
          capture
        </h2>
        <Show when={hasShortcut()}>
          <div class="capture-keys" aria-hidden="true">
            <span>Win</span>
            <span>Alt</span>
            <span>N</span>
          </div>
        </Show>
      </div>
      <textarea
        ref={input}
        aria-label="Capture text"
        value={text()}
        readonly={saving()}
        onInput={(e) => {
          draft = e.currentTarget.value;
          setText(draft);
          setStatus("");
        }}
      />
      <button type="button" class="capture-paste" disabled={saving()} onClick={paste}>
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
          <path d="M9 4H7a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V6a2 2 0 0 0-2-2h-2M9 3h6v4H9z" />
        </svg>
        Paste clipboard
      </button>
      <p role="status" class="capture-status">
        {status()}
      </p>
      <p class="meta capture-path">Save to inbox/{dayName(new Date())} capture.md</p>
      <Show when={error()}>
        <p role="alert" class="error">
          {error()}
        </p>
      </Show>
      <div class="sheet-actions">
        <button type="button" class="bar-button" disabled={saving()} onClick={close}>
          Cancel
        </button>
        <button
          type="button"
          class="primary-button"
          disabled={saving() || pasting() || !text().trim()}
          onClick={save}
        >
          Save · Ctrl Enter
        </button>
      </div>
    </dialog>
  );
}
