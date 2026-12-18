import { createSignal, For, onSettled, Show } from "solid-js";
import type { NoteEntry } from "../vault";
import { dailyEntries, onThisDay, preview } from "./entries";

// The Journal: daily notes as a diary feed, newest first, each with its date and a preview.
// shortcut: shows the newest 30 only; load more on scroll when vaults with years of entries need it.
export function Journal(props: {
  notes: NoteEntry[];
  read: (path: string) => Promise<string>;
  onOpen: (path: string) => void;
  onToday: () => void;
  /** Add a line to today's entry; resolves once the note list is fresh. */
  onAdd: (line: string) => Promise<void>;
}) {
  const entries = () => dailyEntries(props.notes).slice(0, 30);
  const [texts, setTexts] = createSignal<string[]>([]);
  const [failed, setFailed] = createSignal("");
  // Read when the Journal opens and after each quick-add.
  const load = () =>
    Promise.all(entries().map((e) => props.read(e.path).catch(() => ""))).then(setTexts);
  onSettled(() => {
    load();
  });

  async function add(input: HTMLInputElement) {
    const text = input.value.trim();
    if (!text) return;
    const now = new Date();
    const time = `${String(now.getHours()).padStart(2, "0")}:${String(now.getMinutes()).padStart(2, "0")}`;
    setFailed("");
    try {
      await props.onAdd(`- ${time} ${text}`);
      input.value = "";
      await load();
    } catch (e) {
      setFailed(String(e));
    }
  }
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
      <Show when={onThisDay(dailyEntries(props.notes), new Date())}>
        {(past) => (
          <Show when={past().length}>
            <nav class="on-this-day" aria-label="On this day">
              <span class="meta accent">On this day</span>
              <For each={past()}>
                {(e) => (
                  <button
                    type="button"
                    class="bar-button"
                    title={heading.format(e.date)}
                    onClick={() => props.onOpen(e.path)}
                  >
                    {e.ago}
                  </button>
                )}
              </For>
            </nav>
          </Show>
        )}
      </Show>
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
      <form
        class="journal-add"
        onSubmit={(e) => {
          e.preventDefault();
          add(e.currentTarget.elements.namedItem("line") as HTMLInputElement);
        }}
      >
        <input
          name="line"
          class="journal-add-input"
          aria-label="Add a line to today"
          placeholder="Add to today…"
          autocomplete="off"
        />
        <button type="submit" class="bar-button accent">
          Add
        </button>
      </form>
      <Show when={failed()}>
        <p role="alert" class="error">
          {failed()}
        </p>
      </Show>
    </section>
  );
}
