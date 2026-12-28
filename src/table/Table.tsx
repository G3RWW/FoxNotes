import { createMemo, createSignal, For, onSettled, Show } from "solid-js";
import { dayName } from "../journal/entries";
import type { NoteEntry } from "../vault";
import { Cover } from "./Cover";
import {
  columns,
  coverPath,
  dateColumns,
  fromBase,
  groupRows,
  monthGrid,
  type Row,
  sortRows,
  toBase,
} from "./rows";

// Layout values (see `Layout` in rows.ts): "", "gallery", "board:<key>", "calendar:<key>".
const GALLERY = "gallery";
const CALENDAR = "calendar:";
const BOARD = "board:";

// Every note as a row and its frontmatter properties as columns. Click a header to sort.
export function Table(props: {
  load: () => Promise<[string, Record<string, string>][]>;
  onOpen: (path: string) => void;
  save: (name: string, text: string) => Promise<string>;
  bases: () => Promise<NoteEntry[]>;
  read: (path: string) => Promise<string>;
  setProperty: (path: string, key: string, from: string, to: string) => Promise<void>;
  readImage: (path: string) => Promise<ArrayBuffer>;
}) {
  const [rows, setRows] = createSignal<Row[] | null>(null);
  const [failed, setFailed] = createSignal("");
  const [sort, setSort] = createSignal({ key: "", ascending: true });
  const reload = () =>
    props
      .load()
      .then((all) => setRows(all.map(([path, p]) => ({ path, props: p }))))
      .catch((e) => setFailed(String(e)));
  onSettled(() => {
    reload();
  });
  // A card moved to another board column: write the new value into the note, then reload.
  async function move(path: string, to: string) {
    const key = board().slice(BOARD.length);
    const from = rows()?.find((r) => r.path === path)?.props[key] ?? "";
    if (from === to) return;
    setFailed("");
    try {
      await props.setProperty(path, key, from, to);
    } catch (e) {
      setFailed(String(e));
    }
    await reload();
  }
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
      setBoard(view.layout);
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
  const today = dayName(new Date());
  const [month, setMonth] = createSignal({ y: new Date().getFullYear(), m: new Date().getMonth() });
  const shiftMonth = (by: number) =>
    setMonth(({ y, m }) => {
      const d = new Date(y, m + by, 1);
      return { y: d.getFullYear(), m: d.getMonth() };
    });
  // "" shows the table, "gallery" the gallery; a property name shows a board grouped by it.
  const [board, setBoard] = createSignal("");
  async function saveView(e: SubmitEvent) {
    e.preventDefault();
    const input = (e.currentTarget as HTMLFormElement).elements.namedItem(
      "view",
    ) as HTMLInputElement;
    setFailed("");
    try {
      setSaved(await props.save(input.value, toBase(input.value.trim(), cols(), sort(), board())));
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
          <option value={GALLERY}>Gallery</option>
          <For each={dateColumns(rows() ?? [], cols())}>
            {(key) => <option value={CALENDAR + key}>Calendar by {key}</option>}
          </For>
          <For each={cols()}>{(key) => <option value={BOARD + key}>Board by {key}</option>}</For>
        </select>
      </label>
      <Show when={rows() && board() === GALLERY}>
        <div class="gallery">
          <For each={sorted()}>
            {(row) => (
              <button type="button" class="gallery-card" onClick={() => props.onOpen(row.path)}>
                <Cover path={coverPath(row.path, row.props.cover)} read={props.readImage} />
                <span>{row.path.replace(/\.md$/i, "")}</span>
              </button>
            )}
          </For>
        </div>
      </Show>
      <Show when={rows() && board().startsWith(CALENDAR)}>
        <div class="calendar-head">
          <button
            type="button"
            class="bar-button"
            aria-label="Previous month"
            onClick={() => shiftMonth(-1)}
          >
            ‹
          </button>
          <h2 class="meta accent">
            {new Date(month().y, month().m, 1).toLocaleDateString(undefined, {
              month: "long",
              year: "numeric",
            })}
          </h2>
          <button
            type="button"
            class="bar-button"
            aria-label="Next month"
            onClick={() => shiftMonth(1)}
          >
            ›
          </button>
        </div>
        <div class="calendar">
          <For each={monthGrid(month().y, month().m)}>
            {(day) => (
              <div
                class={{
                  "calendar-day": true,
                  "calendar-other": +day.slice(5, 7) !== month().m + 1,
                  "calendar-today": day === today,
                }}
              >
                <span class="meta">{+day.slice(8)}</span>
                <For
                  each={sorted().filter(
                    (r) => (r.props[board().slice(CALENDAR.length)] ?? "").slice(0, 10) === day,
                  )}
                >
                  {(row) => (
                    <button
                      type="button"
                      class="task-text calendar-note"
                      onClick={() => props.onOpen(row.path)}
                    >
                      {row.path.replace(/\.md$/i, "")}
                    </button>
                  )}
                </For>
              </div>
            )}
          </For>
        </div>
      </Show>
      <Show when={rows() && board().startsWith(BOARD)}>
        <div class="board">
          <For each={groupRows(sorted(), board().slice(BOARD.length))}>
            {([value, items]) => (
              <section
                class="board-column"
                aria-label={value || "No value"}
                onDragOver={(e) => e.preventDefault()}
                onDrop={(e) => {
                  e.preventDefault();
                  const path = e.dataTransfer?.getData("text/plain");
                  if (path) move(path, value);
                }}
              >
                <h2 class="meta accent">
                  {value || "No value"} · {items.length}
                </h2>
                <For each={items}>
                  {(row) => (
                    // biome-ignore lint/a11y/noStaticElementInteractions: dragging is a mouse shortcut; the Move-to menu is the keyboard path
                    <div
                      class="board-card"
                      draggable="true"
                      onDragStart={(e) => e.dataTransfer?.setData("text/plain", row.path)}
                    >
                      <button
                        type="button"
                        class="task-text"
                        onClick={() => props.onOpen(row.path)}
                      >
                        {row.path.replace(/\.md$/i, "")}
                      </button>
                      <select
                        class="board-move"
                        aria-label={`Move ${row.path.replace(/\.md$/i, "")} to`}
                        value={value}
                        onChange={(e) => move(row.path, e.currentTarget.value)}
                      >
                        <For
                          each={groupRows(sorted(), board().slice(BOARD.length)).map(([v]) => v)}
                        >
                          {(v) => <option value={v}>{v || "No value"}</option>}
                        </For>
                      </select>
                    </div>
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
