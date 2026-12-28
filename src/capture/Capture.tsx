import { createSignal, onSettled, Show } from "solid-js";
import { dayName } from "../journal/entries";

// Quick capture (Ctrl Shift N): jot something into the inbox without leaving the current note.
// Loaded on first use.

/** Unsaved text, kept in memory so reopening shows it again. */
let draft = "";

export function Capture(props: { save: (text: string) => Promise<void>; onClose: () => void }) {
  const [text, setText] = createSignal(draft);
  const [saving, setSaving] = createSignal(false);
  const [error, setError] = createSignal("");
  let dialog!: HTMLDialogElement;
  let input!: HTMLTextAreaElement;
  let before: Element | null = null;
  // A plain flag too: a second Ctrl Enter can arrive before the `saving` signal updates.
  let busy = false;

  onSettled(() => {
    before = document.activeElement;
    dialog.showModal();
    input.focus();
  });

  // Tells the app at once: the browser's own close event can come late, and the shortcut pressed
  // in between would be ignored.
  let gone = false;
  function close() {
    if (gone) return;
    gone = true;
    dialog.close();
    props.onClose();
    if (before instanceof HTMLElement) before.focus();
  }

  async function save() {
    const value = input.value;
    if (busy || !value.trim()) return;
    busy = true;
    setSaving(true);
    setError("");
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
      <h2 id="capture-title" class="capture-title">
        capture
      </h2>
      <textarea
        ref={input}
        aria-label="Capture text"
        value={text()}
        readonly={saving()}
        onInput={(e) => {
          draft = e.currentTarget.value;
          setText(draft);
        }}
      />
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
          disabled={saving() || !text().trim()}
          onClick={save}
        >
          Save · Ctrl Enter
        </button>
      </div>
    </dialog>
  );
}
