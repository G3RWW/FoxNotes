import { createMemo, createSignal, For, onSettled, Show } from "solid-js";
import type { NoteEntry } from "../vault";
import { columns, fromBase, groupRows, type Row, sortRows, toBase } from "./rows";

// Every note as a row and its frontmatter properties as columns. Click a header to sort.
export function Table(props: {
  load: () => Promise<[string, Record<string, string>][]>;
  onOpen: (path: string) => void;
  save: (name: string, text: string) => Promise<string>;
  bases: () => Promise<NoteEntry[]>;
  read: (path: string) => Promise<string>;
}) {
  const [rows, setRows] = createSignal<Row[] | null>(null);
  const [failed, setFailed] = createSignal("");
  const [sort, setSort] = createSignal({ key: "", ascending: true });
  onSettled(() => {
    props
      .load()
      .then((all) => setRows(all.map(([path, p]) => ({ path, props: p }))))
      .catch((e) => setFailed(String(e)));
  });
  const [views, setViews] = createSignal<NoteEntry[]>([]);
  const [picked, setPicked] = createSignal<{ path: string; cols: string[] } | null>(null);
  const loadViews = () =>
    props
      .bases()
      .then(setViews)
      .catch((e) => setFailed(String(e)));
  onSettled(() => {
    loadViews();
  });
  async function openView(path: string) {
    setFailed("");
    try {
      const view = fromBase(await props.read(path));
      setPicked({ path, cols: view.cols });
      setSort(view.sort);
    } catch (e) {
      setFailed(String(e));
    }
  }
  const cols = createMemo(() => picked()?.cols ?? columns(rows() ?? []));
  const sorted = createMemo(() => sortRows(rows() ?? [], sort().key, sort().ascending));
  const by = (key: string) =>
    setSort((s) => ({ key, ascending: s.key === key ? !s.ascending : true }));
  const [saved, setSaved] = createSignal("");
  // "" shows the table; a property name shows a board grouped by it.
  const [board, setBoard] = createSignal("");
  async function saveView(e: SubmitEvent) {
    e.preventDefault();
    const input = (e.currentTarget as HTMLFormElement).elements.namedItem(
      "view",
    ) as HTMLInputElement;
    setFailed("");
    try {
      setSaved(await props.save(input.value, toBase(input.value.trim(), cols(), sort())));
      loadViews();
      input.value = "";
    } catch (err) {
      setFailed(String(err));
    }
  }
  const mark = (key: string) =>
    sort().key === key ? (sort().ascending ? "ascending" : "descending") : "none";

  return (
    <section class="article table-view" aria-label="Table">
      <h1 class="note-title journal-title">Table</h1>
      <div class="sidebar-tabs">
        <button
          type="button"
          class="bar-button"
          aria-pressed={picked() ? "false" : "true"}
          onClick={() => setPicked(null)}
        >
          All properties
        </button>
        <For each={views()}>
          {(v) => (
            <button
              type="button"
              class="bar-button"
              aria-pressed={picked()?.path === v.path ? "true" : "false"}
              onClick={() => openView(v.path)}
            >
              {v.name}
            </button>
          )}
        </For>
      </div>
      <form class="journal-add" onSubmit={saveView}>
        <input
          class="journal-add-input"
          name="view"
          required
          placeholder="Save as a view (.base)…"
          aria-label="View name"
        />
        <button type="submit" class="bar-button">
          Save
        </button>
      </form>
      <Show when={saved()}>
        <p class="meta" role="status">
          Saved {saved()}
        </p>
      </Show>
      <Show when={failed()}>
        <p role="alert" class="error">
          {failed()}
        </p>
      </Show>
      <label class="meta board-pick">
        Layout{" "}
        <select value={board()} onChange={(e) => setBoard(e.currentTarget.value)}>
          <option value="">Table</option>
          <For each={cols()}>{(key) => <option value={key}>Board by {key}</option>}</For>
        </select>
      </label>
      <Show when={rows() && board()}>
        <div class="board">
          <For each={groupRows(sorted(), board())}>
            {([value, items]) => (
              <section class="board-column" aria-label={value || "No value"}>
                <h2 class="meta accent">
                  {value || "No value"} · {items.length}
                </h2>
                <For each={items}>
                  {(row) => (
                    <button type="button" class="board-card" onClick={() => props.onOpen(row.path)}>
                      {row.path.replace(/\.md$/i, "")}
                    </button>
                  )}
                </For>
              </section>
            )}
          </For>
        </div>
      </Show>
      <Show
        when={!board() && rows()}
        fallback={
          <Show when={!rows()}>
            <p class="meta">Loading…</p>
          </Show>
        }
      >
        <div class="table-scroll">
          <table class="notes-table">
            <thead>
              <tr>
                <th aria-sort={mark("")}>
                  <button type="button" class="table-sort" onClick={() => by("")}>
                    Note
                  </button>
                </th>
                <For each={cols()}>
                  {(key) => (
                    <th aria-sort={mark(key)}>
                      <button type="button" class="table-sort" onClick={() => by(key)}>
                        {key}
                      </button>
                    </th>
                  )}
                </For>
              </tr>
            </thead>
            <tbody>
              <For each={sorted()}>
                {(row) => (
                  <tr>
                    <td>
                      <button
                        type="button"
                        class="task-text"
                        onClick={() => props.onOpen(row.path)}
                      >
                        {row.path.replace(/\.md$/i, "")}
                      </button>
                    </td>
                    <For each={cols()}>{(key) => <td>{row.props[key] ?? ""}</td>}</For>
                  </tr>
                )}
              </For>
            </tbody>
          </table>
        </div>
      </Show>
    </section>
  );
}
