import { createSignal, For, onCleanup, onSettled, Show } from "solid-js";
import { type SearchHit, searchNotes } from "../vault";

// Search inside notes (Ctrl Shift F): same pop-up as the quick switcher. Runs 200 ms after
// typing stops; arrows choose, Enter opens the note, Esc closes.
export function Search(props: { onPick: (path: string) => void; onClose: () => void }) {
  const [query, setQuery] = createSignal("");
  const [hits, setHits] = createSignal<SearchHit[]>([]);
  const [active, setActive] = createSignal(0);
  let input!: HTMLInputElement;
  let timer: ReturnType<typeof setTimeout> | undefined;
  onSettled(() => input.focus());
  onCleanup(() => clearTimeout(timer));

  function changed(q: string) {
    setQuery(q);
    clearTimeout(timer);
    timer = setTimeout(async () => {
      const found = await searchNotes(q).catch(() => []);
      // Ignore answers to an older query.
      if (query() === q) {
        setHits(found);
        setActive(0);
      }
    }, 200);
  }

  function onKey(e: KeyboardEvent) {
    const count = hits().length;
    if (e.key === "Escape") props.onClose();
    else if (e.key === "ArrowDown" && count) setActive((active() + 1) % count);
    else if (e.key === "ArrowUp" && count) setActive((active() - 1 + count) % count);
    else if (e.key === "Enter" && count) props.onPick(hits()[active()].path);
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
      <div class="popup" role="dialog" aria-label="Search notes" onKeyDown={onKey}>
        <label class="popup-search">
          <span class="meta accent">SEARCH</span>
          <input
            ref={input}
            aria-label="Search inside notes"
            aria-controls="search-results"
            aria-activedescendant={hits().length ? `search-${active()}` : undefined}
            placeholder="Words to find"
            value={query()}
            onInput={(e) => changed(e.currentTarget.value)}
          />
        </label>
        <div id="search-results" role="listbox" class="popup-list">
          <For each={hits()}>
            {(hit, i) => (
              <div
                id={`search-${i()}`}
                role="option"
                aria-selected={i() === active() ? "true" : "false"}
                class="popup-option popup-hit"
                tabindex={-1}
                onKeyDown={onKey}
                onMouseMove={() => setActive(i())}
                onClick={() => props.onPick(hit.path)}
              >
                <span class="popup-hint">
                  {hit.path.replace(/\.md$/i, "")} · {hit.line}
                </span>
                <span>{hit.text}</span>
              </div>
            )}
          </For>
        </div>
        <Show when={query().trim() && !hits().length}>
          <p class="popup-empty">Nothing found for "{query()}".</p>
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
