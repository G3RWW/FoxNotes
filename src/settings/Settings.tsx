import { createSignal, For, flush, onSettled, Show } from "solid-js";
import { bookmarkCode } from "../capture/clip";
import { applyTheme, savedTheme, type ThemeId, themes } from "../theme";
import { clipLinkOn, isWindowsApp, recordDates, setRecordDates, turnOnClipLink } from "../vault";

// Settings. The look (DESIGN.md themes) applies at once and is kept on this device.
export function Settings(props: { onExport: (() => void) | undefined }) {
  const [theme, setTheme] = createSignal(savedTheme());
  const pick = (id: ThemeId) => {
    applyTheme(id);
    setTheme(id);
  };

  return (
    <section class="article journal" aria-label="Settings">
      <h1 class="note-title journal-title">Settings</h1>
      <fieldset class="settings-group">
        <legend class="meta accent">Look</legend>
        <For each={Object.entries(themes) as [ThemeId, (typeof themes)[ThemeId]][]}>
          {([id, look]) => (
            <label class="theme-option">
              <input type="radio" name="theme" checked={theme() === id} onChange={() => pick(id)} />
              <span
                class="theme-swatch"
                style={{ background: look.tokens.bg, "border-color": look.tokens.border }}
              >
                <span style={{ background: look.tokens.accent }} />
              </span>
              {look.name}
            </label>
          )}
        </For>
      </fieldset>
      <Show when={props.onExport}>
        <fieldset class="settings-group clipper">
          <legend class="meta accent">Your notes</legend>
          <button type="button" class="primary-button" onClick={() => props.onExport?.()}>
            Export and import
          </button>
        </fieldset>
      </Show>
      <Show when={"__TAURI_INTERNALS__" in window}>
        <Dates />
      </Show>
      <Show when={isWindowsApp}>
        <WebClipper />
      </Show>
    </section>
  );
}

// Whether Rust writes `created` and `updated` in notes. Kept on this PC, like the vault's place.
function Dates() {
  // Null until the setting is read.
  const [on, setOn] = createSignal<boolean | null>(null);
  const [error, setError] = createSignal("");

  onSettled(() => {
    recordDates().then(setOn, (e) => setError(`Couldn't read this setting: ${e}`));
  });

  async function change(box: HTMLInputElement) {
    const wanted = box.checked;
    setError("");
    try {
      await setRecordDates(wanted);
      setOn(wanted);
    } catch (e) {
      box.checked = !wanted;
      setError(`Couldn't change this setting: ${e}`);
    }
  }

  return (
    <fieldset class="settings-group">
      <legend class="meta accent">Dates</legend>
      <label class="theme-option">
        <input
          type="checkbox"
          role="switch"
          aria-describedby="dates-about"
          checked={on() === true}
          aria-checked={on() ? "true" : "false"}
          disabled={on() === null}
          onChange={(e) => change(e.currentTarget)}
        />
        Record dates in notes
      </label>
      <p id="dates-about" class="settings-about">
        Writes when a note was created and last edited in its properties.
      </p>
      <Show when={error()}>
        <p role="alert" class="error">
          {error()}
        </p>
      </Show>
    </fieldset>
  );
}

// The web clipper (Windows): a bookmark that sends the page to the capture window through a
// `foxnotes://` link. The link is registered with Windows only when "Turn on" is pressed.
function WebClipper() {
  // Null until Windows has answered.
  const [on, setOn] = createSignal<boolean | null>(null);
  const [error, setError] = createSignal("");
  const [status, setStatus] = createSignal("");
  let copyButton: HTMLButtonElement | undefined;

  onSettled(() => {
    clipLinkOn().then(setOn, (e) => setError(`Couldn't check the web clipper: ${e}`));
  });

  async function turnOn() {
    setError("");
    try {
      await turnOnClipLink();
      setOn(true);
      setStatus("Web clipper is on");
      // The pressed button is gone, which would drop the focus.
      flush();
      copyButton?.focus();
    } catch (e) {
      setError(`Couldn't turn on the web clipper: ${e}`);
    }
  }

  async function copy() {
    setError("");
    setStatus("");
    try {
      await navigator.clipboard.writeText(bookmarkCode());
      setStatus("Bookmark code copied");
    } catch (e) {
      setError(`Couldn't copy the bookmark code: ${e}`);
    }
  }

  return (
    <fieldset class="settings-group clipper">
      <legend class="meta accent">Web clipper</legend>
      <p>
        A bookmark that sends the page you're reading, with any text you selected, to the capture
        window.
      </p>
      <Show when={on() === false}>
        <button type="button" class="primary-button" onClick={turnOn}>
          Turn on
        </button>
      </Show>
      <Show when={on()}>
        <button type="button" class="primary-button" ref={copyButton} onClick={copy}>
          Copy bookmark code
        </button>
        <ol>
          <li>Make a new bookmark in your browser.</li>
          <li>Name it "Clip to FoxNotes".</li>
          <li>Paste the code as its address.</li>
        </ol>
        <p>Long selections are shortened; copy those and use Paste clipboard.</p>
      </Show>
      <p role="status" class="capture-status">
        {status()}
      </p>
      <Show when={error()}>
        <p role="alert" class="error">
          {error()}
        </p>
      </Show>
    </fieldset>
  );
}
