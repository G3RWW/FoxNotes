import { createSignal, For, onSettled, Show } from "solid-js";
import { Cover } from "../table/Cover";
import type { NoteEntry } from "../vault";
import {
  bounds,
  type Canvas,
  type CanvasNode,
  newId,
  parseCanvas,
  pictureName,
  resetRotation,
  rotate,
  rotation,
  scale,
  toCanvasText,
} from "./canvas";
import { findNote } from "./notes";
import { inkOn, palette, samplePicture, swatchColour } from "./swatches";

const IMAGE = /\.(png|jpe?g|gif|webp|avif|bmp)$/i;
const STEP = 10;

const isNote = (n: CanvasNode) => n.type === "file" && /\.md$/i.test(n.file ?? "");

// Moodboards: `.canvas` files (JSON Canvas). Pick or create a board, drag cards (or move them with
// the arrow keys), scale and rotate the selected card, add text cards, note cards and colour
// swatches. Every change is saved to the file straight away.
export function Moodboard(props: {
  list: () => Promise<NoteEntry[]>;
  read: (path: string) => Promise<string>;
  write: (path: string, text: string) => Promise<void>;
  readImage: (path: string) => Promise<ArrayBuffer>;
  savePicture: (name: string, kind: string, bytes: ArrayBuffer) => Promise<string>;
  notes: () => NoteEntry[];
  openNote: (path: string) => void;
}) {
  const [boards, setBoards] = createSignal<NoteEntry[]>([]);
  const [path, setPath] = createSignal("");
  const [board, setBoard] = createSignal<Canvas | null>(null);
  // Cards are moved in place (so a dragged card keeps its pointer); `tick` redraws their positions.
  const [tick, setTick] = createSignal(0);
  const [status, setStatus] = createSignal("");
  const [name, setName] = createSignal("");
  const [text, setText] = createSignal("");
  const [noteText, setNoteText] = createSignal("");
  // The note list is only built while its input has focus.
  const [noteFocus, setNoteFocus] = createSignal(false);
  const [selected, setSelected] = createSignal("");
  const [colours, setColours] = createSignal<string[]>([]);
  // Counts board switches, so colours read for an earlier board are thrown away.
  let opened = 0;
  const current = () => board()?.nodes.find((n) => n.id === selected());

  const fail = (e: unknown) => setStatus(String(e));
  const refresh = () => props.list().then(setBoards).catch(fail);
  onSettled(() => {
    refresh();
  });

  const open = async (p: string) => {
    setStatus("");
    try {
      setBoard(parseCanvas(await props.read(p)));
      if (p !== path()) {
        setSelected("");
        setColours([]);
        opened++;
      }
      setPath(p);
    } catch (e) {
      fail(e);
    }
  };
  const save = async () => {
    const b = board();
    if (!b) return;
    try {
      await props.write(path(), toCanvasText(b));
      setStatus("Saved");
    } catch (e) {
      fail(e);
    }
  };
  const create = async (e: SubmitEvent) => {
    e.preventDefault();
    const n = name().trim();
    if (!n || /[/\\:]|^\./.test(n)) return setStatus("Use a name without / \\ : or a leading dot");
    const p = `${n}.canvas`;
    // shortcut: the existence check is here, not in Rust; fine for one user, move it to a
    // create-only command if boards are ever made from two devices at once.
    if (boards().some((b) => b.path.toLowerCase() === p.toLowerCase()))
      return setStatus(`${p} already exists`);
    try {
      await props.write(p, toCanvasText({ nodes: [], edges: [] }));
      setName("");
      await refresh();
      await open(p);
    } catch (err) {
      fail(err);
    }
  };
  // A new card goes under all the others.
  const addCard = (
    card: Pick<CanvasNode, "type" | "width" | "height" | "text" | "file" | "color">,
  ) => {
    const b = board();
    if (!b) return;
    const y = Math.max(0, ...b.nodes.map((n) => n.y + n.height)) + 20;
    b.nodes.push({ id: newId(), x: 0, y, ...card });
    setBoard({ ...b });
    save();
  };
  const addText = (e: SubmitEvent) => {
    e.preventDefault();
    if (!board() || !text().trim()) return;
    addCard({ type: "text", text: text().trim(), width: 250, height: 60 });
    setText("");
  };
  const addNote = (e: SubmitEvent) => {
    e.preventDefault();
    const wanted = noteText().trim();
    if (!board() || !wanted) return;
    const [note, ...others] = findNote(props.notes(), wanted);
    if (!note) return setStatus(`No note called ${wanted}`);
    if (others.length)
      return setStatus(`Several notes are called ${wanted}; pick one from the list`);
    addCard({ type: "file", file: note.path.replaceAll("\\", "/"), width: 230, height: 110 });
    setNoteText("");
  };

  // The vault's note a card points at; Windows and Obsidian ignore case in paths.
  const linked = (n: CanvasNode) => {
    const file = n.file?.toLowerCase();
    return props.notes().find((note) => note.path.toLowerCase() === file);
  };
  const openCard = (n: CanvasNode) => {
    const note = linked(n);
    if (note) props.openNote(note.path);
    else setStatus(`Note not found: ${n.file}`);
  };

  const pictures = () => [
    ...new Set(
      (board()?.nodes ?? []).flatMap((n) =>
        n.type === "file" && n.file && IMAGE.test(n.file) ? [n.file] : [],
      ),
    ),
  ];
  // One picture at a time, so only one is ever decoded in memory.
  const readColours = async () => {
    const start = opened;
    const pixels: Uint8ClampedArray[] = [];
    let skipped = 0;
    setStatus("Reading colours…");
    for (const file of pictures()) {
      try {
        pixels.push(await samplePicture(await props.readImage(file)));
      } catch {
        skipped++;
      }
      if (start !== opened) return;
    }
    const found = palette(pixels);
    setColours(found);
    setStatus(
      skipped
        ? `Skipped ${skipped} unreadable ${skipped === 1 ? "picture" : "pictures"}`
        : found.length
          ? ""
          : "No colours found",
    );
  };

  // Save each picture into the vault, then add it as a file card under the others, at most 300 wide.
  const addPictures = async (files: Iterable<File>) => {
    const b = board();
    if (!b) return;
    for (const file of files) {
      const parts = pictureName(file.name);
      if (!parts) {
        setStatus(`${file.name}: only PNG, JPEG, GIF and WebP pictures`);
        continue;
      }
      try {
        const bytes = await file.arrayBuffer();
        const bitmap = await createImageBitmap(new Blob([bytes]));
        const scale = Math.min(1, 300 / bitmap.width);
        const [width, height] = [
          Math.round(bitmap.width * scale),
          Math.round(bitmap.height * scale),
        ];
        bitmap.close();
        const saved = await savePicture(parts, bytes);
        const y = Math.max(0, ...b.nodes.map((n) => n.y + n.height)) + 20;
        b.nodes.push({ id: newId(), type: "file", file: saved, x: 0, y, width, height });
        setBoard({ ...b });
        await save();
      } catch (e) {
        fail(`${file.name}: ${e}`);
      }
    }
  };
  // A name already taken gets " 2", " 3"… (Rust never overwrites, so the first free one wins).
  const savePicture = async ([base, kind]: [string, string], bytes: ArrayBuffer) => {
    for (let i = 1; ; i++) {
      try {
        return await props.savePicture(i === 1 ? base : `${base} ${i}`, kind, bytes);
      } catch (e) {
        if (i >= 20 || !String(e).includes("already exists")) throw e;
      }
    }
  };

  // Board coordinates can be negative; shift so the top-left card sits at the surface's corner.
  const origin = () => {
    tick();
    const nodes = (board()?.nodes ?? []).map(bounds);
    return {
      x: Math.min(0, ...nodes.map((n) => n.x)) - 20,
      y: Math.min(0, ...nodes.map((n) => n.y)) - 20,
    };
  };
  const place = (n: CanvasNode) => {
    tick();
    const o = origin();
    return `translate(${n.x - o.x}px, ${n.y - o.y}px) rotate(${rotation(n)}deg)`;
  };
  const size = (side: number) => {
    tick();
    return `${side}px`;
  };
  const angle = () => {
    tick();
    const n = current();
    return n ? rotation(n) : 0;
  };
  const canRotate = () => !!current() && current()?.type !== "group";
  const change = (n: CanvasNode, edit: (n: CanvasNode) => void) => {
    edit(n);
    setTick(tick() + 1);
    save();
  };

  const changeSelected = (edit: (n: CanvasNode) => void) => {
    const n = current();
    if (n) change(n, edit);
  };

  let drag: { node: CanvasNode; x: number; y: number; moved: boolean } | null = null;
  // How far the last press moved: a drag ending in a double-click must not open the note.
  let travel = 0;
  const down = (n: CanvasNode, e: PointerEvent) => {
    setSelected(n.id);
    travel = 0;
    drag = { node: n, x: e.clientX, y: e.clientY, moved: false };
    try {
      (e.currentTarget as Element).setPointerCapture(e.pointerId);
    } catch {}
  };
  const move = (e: PointerEvent) => {
    if (!drag) return;
    travel += Math.abs(e.clientX - drag.x) + Math.abs(e.clientY - drag.y);
    drag.node.x = Math.round(drag.node.x + e.clientX - drag.x);
    drag.node.y = Math.round(drag.node.y + e.clientY - drag.y);
    drag.x = e.clientX;
    drag.y = e.clientY;
    drag.moved = true;
    setTick(tick() + 1);
  };
  const up = () => {
    if (drag?.moved) save();
    drag = null;
  };
  const key = (n: CanvasNode, e: KeyboardEvent) => {
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    if (e.key === "Enter" && isNote(n)) {
      e.preventDefault();
      openCard(n);
      return;
    }
    const factor = { "-": 1 / 1.1, "+": 1.1, "=": 1.1 }[e.key];
    const turn = n.type === "group" ? undefined : { "[": -15, "]": 15 }[e.key];
    if (factor || turn) {
      e.preventDefault();
      change(n, (c) => (factor ? scale(c, factor) : rotate(c, turn ?? 0)));
      return;
    }
    const d = {
      ArrowLeft: [-STEP, 0],
      ArrowRight: [STEP, 0],
      ArrowUp: [0, -STEP],
      ArrowDown: [0, STEP],
    }[e.key];
    if (!d) return;
    e.preventDefault();
    n.x += d[0] ?? 0;
    n.y += d[1] ?? 0;
    setTick(tick() + 1);
    save();
  };

  const label = (n: CanvasNode) =>
    n.type === "text"
      ? (n.text ?? "")
      : n.type === "file"
        ? (n.file ?? "")
        : n.type === "link"
          ? (n.url ?? "")
          : (n.label ?? "Group");

  return (
    <section class="article moodboard" aria-label="Moodboard">
      <div class="drawing-tools">
        <For each={boards()}>
          {(b) => (
            <button
              type="button"
              class="bar-button"
              aria-pressed={b.path === path() ? "true" : "false"}
              onClick={() => open(b.path)}
            >
              {b.name}
            </button>
          )}
        </For>
        <form class="moodboard-form" onSubmit={create}>
          <input
            class="journal-add-input"
            aria-label="New board name"
            placeholder="New board"
            value={name()}
            onInput={(e) => setName(e.currentTarget.value)}
          />
          <button type="submit" class="bar-button">
            Create
          </button>
        </form>
        <Show when={board()}>
          <form class="moodboard-form" onSubmit={addText}>
            <input
              class="journal-add-input"
              aria-label="Text card"
              placeholder="Text card"
              value={text()}
              onInput={(e) => setText(e.currentTarget.value)}
            />
            <button type="submit" class="bar-button">
              Add
            </button>
          </form>
        </Show>
        <Show when={board()}>
          <form class="moodboard-form" onSubmit={addNote}>
            <input
              class="journal-add-input"
              aria-label="Note card"
              placeholder="Note card"
              list="moodboard-notes"
              value={noteText()}
              onInput={(e) => setNoteText(e.currentTarget.value)}
              onFocus={() => setNoteFocus(true)}
              onBlur={() => setNoteFocus(false)}
            />
            <datalist id="moodboard-notes">
              <Show when={noteFocus()}>
                <For each={props.notes()}>{(note) => <option value={note.path} />}</For>
              </Show>
            </datalist>
            <button type="submit" class="bar-button">
              Add note
            </button>
          </form>
        </Show>
        <Show when={board()}>
          <label class="bar-button">
            Add pictures
            <input
              type="file"
              class="visually-hidden"
              accept=".png,.jpg,.jpeg,.gif,.webp"
              multiple
              onChange={(e) => {
                addPictures([...(e.currentTarget.files ?? [])]);
                e.currentTarget.value = "";
              }}
            />
          </label>
        </Show>
        <Show when={board()}>
          <button
            type="button"
            class="bar-button"
            disabled={pictures().length === 0}
            onClick={readColours}
          >
            Colours from pictures
          </button>
        </Show>
        {/* Always there while a board is open, so selecting a card never shifts the board. */}
        <Show when={board()}>
          <button
            type="button"
            class="bar-button"
            disabled={!current()}
            onClick={() => changeSelected((c) => scale(c, 1 / 1.1))}
          >
            Smaller
          </button>
          <button
            type="button"
            class="bar-button"
            disabled={!current()}
            onClick={() => changeSelected((c) => scale(c, 1.1))}
          >
            Larger
          </button>
          <button
            type="button"
            class="bar-button"
            disabled={!canRotate()}
            onClick={() => changeSelected((c) => rotate(c, -15))}
          >
            Rotate −15°
          </button>
          <button
            type="button"
            class="bar-button"
            disabled={!canRotate()}
            onClick={() => changeSelected((c) => rotate(c, 15))}
          >
            Rotate +15°
          </button>
          <button
            type="button"
            class="bar-button"
            disabled={!canRotate() || angle() === 0}
            onClick={() => changeSelected(resetRotation)}
          >
            Reset rotation
          </button>
        </Show>
        <span class="meta" role="status">
          {status()}
        </span>
      </div>
      <Show when={board()} fallback={<p class="meta">Pick a board or create one.</p>}>
        {(b) => (
          <section
            class="moodboard-surface"
            aria-label="Board. Drop pictures here."
            onDragOver={(e) => e.preventDefault()}
            onDrop={(e) => {
              e.preventDefault();
              addPictures([...(e.dataTransfer?.files ?? [])]);
            }}
          >
            <For each={b().nodes}>
              {(n) => {
                const fill = swatchColour(n);
                return (
                  <button
                    type="button"
                    class={{ "moodboard-card": true, "moodboard-group": n.type === "group" }}
                    aria-label={`${n.type} card: ${label(n)}. Arrow keys move it, minus and plus resize it${n.type === "group" ? "" : ", [ and ] rotate it"}.${isNote(n) ? " Enter opens it." : ""}`}
                    aria-pressed={selected() === n.id ? "true" : "false"}
                    style={{
                      width: size(n.width),
                      height: size(n.height),
                      transform: place(n),
                      ...(fill ? { "background-color": fill, color: inkOn(fill) } : {}),
                    }}
                    onFocus={() => setSelected(n.id)}
                    onPointerDown={(e) => down(n, e)}
                    onPointerMove={move}
                    onPointerUp={up}
                    onPointerCancel={up}
                    onKeyDown={(e) => key(n, e)}
                    onDblClick={() => {
                      if (isNote(n) && travel <= 4) openCard(n);
                    }}
                  >
                    <Show
                      when={n.type === "file" && IMAGE.test(n.file ?? "")}
                      fallback={
                        <Show when={isNote(n)} fallback={<span>{label(n)}</span>}>
                          <span class="moodboard-note-kind">Link · note</span>
                          <span class="moodboard-note-name">
                            {(n.file ?? "").replace(/^.*\//, "").replace(/\.md$/i, "")}
                          </span>
                          <Show when={!linked(n)}>
                            <span class="moodboard-note-missing">Note not found</span>
                          </Show>
                        </Show>
                      }
                    >
                      <Cover path={n.file ?? null} read={props.readImage} />
                    </Show>
                  </button>
                );
              }}
            </For>
          </section>
        )}
      </Show>
      <Show when={colours().length > 0}>
        <section class="moodboard-swatches" aria-label="Swatches from pictures">
          <span class="meta">Swatches · from pictures</span>
          <div class="moodboard-swatch-row">
            <For each={colours()}>
              {(colour) => (
                <button
                  type="button"
                  class="moodboard-swatch"
                  aria-label={`Add ${colour} to the board`}
                  onClick={() =>
                    addCard({ type: "text", text: colour, color: colour, width: 100, height: 100 })
                  }
                >
                  <span class="moodboard-swatch-colour" style={{ "background-color": colour }} />
                  <span class="meta">{colour}</span>
                </button>
              )}
            </For>
          </div>
        </section>
      </Show>
    </section>
  );
}
