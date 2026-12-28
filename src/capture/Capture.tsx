import { createSignal, onSettled, Show } from "solid-js";
import { dayName } from "../journal/entries";
import {
  type Clip,
  captureShortcut,
  isWindowsApp,
  pastePicture,
  readClipboard,
  takeScreenshot,
} from "../vault";
import { withClip } from "./clip";
import { plainLines, stampName, withPicture } from "./paste";

// Quick capture (Ctrl Shift N, or Win Alt N from any program): jot something into the inbox without leaving the current note.
// Loaded on first use.

/** Unsaved text, kept in memory so reopening shows it again. */
let draft = "";

// Waiting for the clipboard or a screenshot. Shared by every opening of the window: it can be
// closed and opened again while a snip is still going on. The plain flag is for a second press
// that arrives before the signal updates.
let waiting = false;
const [isWaiting, setIsWaiting] = createSignal(false);

/** The open capture window, for a picture that arrives after the one that asked for it closed. */
let live: {
  input: HTMLTextAreaElement;
  setText: (text: string) => void;
  setStatus: (text: string) => void;
  setError: (text: string) => void;
} | null = null;

/** The save going on, if any. Shared too: the window can be gone before its save is done. */
let saveRun: Promise<void> | null = null;

/** Link a saved picture at the cursor, or at the end of the draft when the window is closed. */
function addPicture(path: string) {
  // After a selection, not over it: a picture must not replace what was typed.
  const next = withPicture(draft, live ? live.input.selectionEnd : draft.length, path);
  draft = next.text;
  if (!live) return;
  live.input.value = draft;
  live.input.setSelectionRange(next.cursor, next.cursor);
  live.setText(draft);
}

/** Add a page from the web clipper after the draft. Waits for a running save first: that save
 * holds the draft as it was, and empties it when done. */
export async function addClip(clip: Clip) {
  while (saveRun) await saveRun;
  draft = withClip(draft, clip);
  if (!live) return;
  const { input } = live;
  // A screenshot on its way goes where the cursor was, so leave the cursor there.
  const cursor = waiting ? input.selectionEnd : draft.length;
  input.value = draft;
  input.setSelectionRange(cursor, cursor);
  input.scrollTop = input.scrollHeight;
  live.setText(draft);
  live.setStatus("");
}

/** Run one clipboard or screenshot job, with its errors shown and the cursor back in the text. */
async function waitFor(job: () => Promise<void>, failed: string) {
  waiting = true;
  setIsWaiting(true);
  live?.setError("");
  live?.setStatus("");
  // The pressed button turns off, which would drop the focus.
  live?.input.focus();
  try {
    await job();
  } catch (e) {
    live?.setError(`${failed}: ${e}`);
  }
  waiting = false;
  setIsWaiting(false);
  live?.input.focus();
}

export function Capture(props: { save: (text: string) => Promise<void>; onClose: () => void }) {
  const [text, setText] = createSignal(draft);
  const [saving, setSaving] = createSignal(false);
  const [error, setError] = createSignal("");
  const [status, setStatus] = createSignal("");
  const [hasShortcut, setHasShortcut] = createSignal(false);
  let dialog!: HTMLDialogElement;
  let input!: HTMLTextAreaElement;
  let before: Element | null = null;
  // A plain flag too: a second Ctrl Enter can arrive before the `saving` signal updates.
  let busy = false;

  onSettled(() => {
    before = document.activeElement;
    dialog.showModal();
    input.focus();
    live = { input, setText, setStatus, setError };
    // A clip or picture can have arrived while the window was opening.
    if (input.value !== draft) {
      input.value = draft;
      setText(draft);
    }
    captureShortcut().then(setHasShortcut, () => {});
  });

  // Tells the app at once: the browser's own close event can come late, and the shortcut pressed
  // in between would be ignored.
  let gone = false;
  function close() {
    if (gone) return;
    gone = true;
    live = null;
    dialog.close();
    props.onClose();
    // A pop-up can have opened underneath meanwhile (the rename sheet): focus belongs there.
    const popup = document.querySelector(".popup");
    const back =
      popup && !popup.contains(before) ? popup.querySelector("input, .primary-button") : before;
    if (back instanceof HTMLElement) back.focus();
  }

  function paste() {
    if (busy || waiting) return;
    waitFor(async () => {
      const added = plainLines(await readClipboard());
      if (gone) return;
      if (added) {
        input.setRangeText(added, input.selectionStart, input.selectionEnd, "end");
        draft = input.value;
        setText(draft);
        return;
      }
      const picture = await pastePicture(stampName(new Date()));
      if (picture) addPicture(picture);
      else live?.setStatus("Nothing to paste");
    }, "Couldn't paste the clipboard");
  }

  function screenshot() {
    if (busy || waiting) return;
    waitFor(async () => {
      const picture = await takeScreenshot(stampName(new Date()));
      if (picture) addPicture(picture);
      else live?.setStatus("No screenshot taken");
    }, "Couldn't take a screenshot");
  }

  function save() {
    const value = input.value;
    // Not while the clipboard or a screenshot is awaited: the save would miss it.
    if (busy || waiting || !value.trim()) return;
    busy = true;
    setSaving(true);
    setError("");
    setStatus("");
    saveRun = runSave(value).finally(() => {
      saveRun = null;
    });
  }

  async function runSave(value: string) {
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
      <div class="capture-tools">
        <button
          type="button"
          class="capture-paste"
          disabled={saving() || isWaiting()}
          onClick={paste}
        >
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
        <Show when={isWindowsApp}>
          <button
            type="button"
            class="capture-paste"
            disabled={saving() || isWaiting()}
            onClick={screenshot}
          >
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
              <path d="M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM3 17l5-5 4 4 3-3 6 6M16 8h.01" />
            </svg>
            Screenshot
          </button>
        </Show>
      </div>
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
          disabled={saving() || isWaiting() || !text().trim()}
          onClick={save}
        >
          Save · Ctrl Enter
        </button>
      </div>
    </dialog>
  );
}
