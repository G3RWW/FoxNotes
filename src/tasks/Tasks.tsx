import { createSignal, For, onSettled, Show } from "solid-js";
import { dayName } from "../journal/entries";
import type { Task } from "../vault";
import { groupTasks, type Item } from "./group";

// Open tasks from every note, grouped by due date. Ticking one marks it done in its note.
export function Tasks(props: {
  load: () => Promise<[string, Task][]>;
  complete: (path: string, task: Task) => Promise<void>;
  onOpen: (path: string) => void;
}) {
  const [items, setItems] = createSignal<Item[] | null>(null);
  const [failed, setFailed] = createSignal("");
  const refresh = async () => {
    try {
      setItems((await props.load()).map(([path, task]) => ({ path, task })));
    } catch (e) {
      setFailed(String(e));
    }
  };
  onSettled(() => {
    refresh();
  });

  async function tick(item: Item) {
    setFailed("");
    try {
      await props.complete(item.path, item.task);
    } catch (e) {
      setFailed(String(e));
    }
    await refresh();
  }

  return (
    <section class="article journal" aria-label="Tasks">
      <h1 class="note-title journal-title">Tasks</h1>
      <Show when={failed()}>
        <p role="alert" class="error">
          {failed()}
        </p>
      </Show>
      <Show when={items()}>
        {(list) => (
          <Show
            when={list().length}
            fallback={<p class="meta">No open tasks. Type - [ ] in a note.</p>}
          >
            <For each={groupTasks(list(), dayName(new Date()))}>
              {(group) => (
                <section class="task-group" aria-label={group.name}>
                  <h2 class="meta accent">{group.name}</h2>
                  <ul class="task-list">
                    <For each={group.items}>
                      {(item) => (
                        <li class="task">
                          <input
                            type="checkbox"
                            aria-label={`Done: ${item.task.text}`}
                            onChange={() => tick(item)}
                          />
                          <button
                            type="button"
                            class="task-text"
                            onClick={() => props.onOpen(item.path)}
                          >
                            {item.task.text}
                          </button>
                          <span class="meta">{item.path.replace(/\.md$/i, "")}</span>
                        </li>
                      )}
                    </For>
                  </ul>
                </section>
              )}
            </For>
          </Show>
        )}
      </Show>
    </section>
  );
}
