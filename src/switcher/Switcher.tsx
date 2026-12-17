import { createMemo, createSignal, For, onSettled, Show } from "solid-js";
import type { NoteEntry } from "../vault";
import { rank } from "./rank";

// Quick switcher (Ctrl P): type part of a name, arrows to choose, Enter to open, Esc to close.
// Loaded on first Ctrl P, so uFuzzy stays out of the first load.
export function Switcher(props: {
  notes: NoteEntry[];
  onPick: (path: string) => void;
  onClose: () => void;
}) {
  const [query, setQuery] = createSignal("");
  const [active, setActive] = createSignal(0);
  const names = createMemo(() => props.notes.map((n) => n.name));
  const results = createMemo(() => rank(names(), query()).map((i) => props.notes[i]));
  let input!: HTMLInputElement;
  onSettled(() => input.focus());

  function onKey(e: KeyboardEvent) {
    const count = results().length;
    if (e.key === "Escape") props.onClose();
    else if (e.key === "ArrowDown" && count) setActive((active() + 1) % count);
    else if (e.key === "ArrowUp" && count) setActive((active() - 1 + count) % count);
    else if (e.key === "Enter" && count) props.onPick(results()[active()].path);
    else return;
    e.preventDefault();
  }

  return (
    <div class="scrim">
      <button
        type="button"
        class="scrim-close"
        aria-label="Close"
        tabindex={-1}
        onClick={() => props.onClose()}
      />
      <div class="popup" role="dialog" aria-label="Open a note" onKeyDown={onKey}>
        <label class="popup-search">
          <span class="meta accent">OPEN</span>
          <input
            ref={input}
            aria-label="Find a note"
            aria-controls="switcher-results"
            aria-activedescendant={results().length ? `switcher-${active()}` : undefined}
            placeholder="Note name"
            value={query()}
            onInput={(e) => {
              setQuery(e.currentTarget.value);
              setActive(0);
            }}
          />
        </label>
        <div id="switcher-results" role="listbox" class="popup-list">
          <For each={results()}>
            {(note, i) => (
              <div
                id={`switcher-${i()}`}
                role="option"
                aria-selected={i() === active() ? "true" : "false"}
                class="popup-option"
                tabindex={-1}
                onKeyDown={onKey}
                onMouseMove={() => setActive(i())}
                onClick={() => props.onPick(note.path)}
              >
                <span>{note.name}</span>
                <Show when={note.path.includes("/")}>
                  <span class="popup-hint">· {note.path.slice(0, note.path.lastIndexOf("/"))}</span>
                </Show>
              </div>
            )}
          </For>
        </div>
        <Show when={!results().length}>
          <p class="popup-empty">No note matches "{query()}".</p>
        </Show>
        <div class="meta popup-keys">
          <span>↑↓ CHOOSE</span>
          <span>ENTER OPEN</span>
          <span>ESC CLOSE</span>
        </div>
      </div>
    </div>
  );
}
