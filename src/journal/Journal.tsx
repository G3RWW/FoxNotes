import { createSignal, For, onSettled, Show } from "solid-js";
import type { NoteEntry } from "../vault";
import { dailyEntries, preview } from "./entries";

// The Journal: daily notes as a diary feed, newest first, each with its date and a preview.
// shortcut: shows the newest 30 only; load more on scroll when vaults with years of entries need it.
export function Journal(props: {
  notes: NoteEntry[];
  read: (path: string) => Promise<string>;
  onOpen: (path: string) => void;
  onToday: () => void;
}) {
  const entries = () => dailyEntries(props.notes).slice(0, 30);
  const [texts, setTexts] = createSignal<string[]>([]);
  // Read once when the Journal opens; reopening it shows new entries.
  onSettled(() => {
    Promise.all(entries().map((e) => props.read(e.path).catch(() => ""))).then(setTexts);
  });
  const heading = new Intl.DateTimeFormat(undefined, {
    weekday: "long",
    day: "numeric",
    month: "long",
    year: "numeric",
  });

  return (
    <section class="article journal" aria-label="Journal">
      <div class="journal-head">
        <h1 class="note-title journal-title">Journal</h1>
        <button type="button" class="primary-button" onClick={() => props.onToday()}>
          Write today
        </button>
      </div>
      <Show when={entries().length} fallback={<p class="meta">No daily notes yet.</p>}>
        <For each={entries()}>
          {(entry, i) => (
            <button type="button" class="journal-entry" onClick={() => props.onOpen(entry.path)}>
              <span class="meta accent">{heading.format(entry.date)}</span>
              <span class="journal-preview">{preview(texts()[i()] ?? "")}</span>
            </button>
          )}
        </For>
      </Show>
    </section>
  );
}
