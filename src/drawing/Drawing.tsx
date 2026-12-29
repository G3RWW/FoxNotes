import { createSignal, For, flush, onCleanup, onSettled, Show, untrack } from "solid-js";
import { Cover } from "../table/Cover";
import type { DrawingStat, NoteEntry } from "../vault";
import { canvasBlend, cssBlend, type Layer, newLayer, shown, undo } from "./layers";
import { openPsd, psdLayers } from "./psd";
import { accepts, drawingName, INKS, isOwnName, paint, type Stroke, toDrawing } from "./strokes";

/** The drawing on screen. Another one is another object, so nothing late can touch the wrong one. */
type Doc = {
  width: number;
  height: number;
  /** The PSD that Save replaces, and what it was when last read or written. */
  file: { path: string; stat: DrawingStat } | null;
  /** Never saved and not opened from a file. */
  fresh: boolean;
};

const PAGE = 24;
/** The largest side a new drawing gets; larger ones can't be opened again. */
const MAX_SIDE = 8192;

const reason = (e: unknown) => (e instanceof Error ? e.message : String(e));

// A drawing surface with layers (one canvas each, stacked): pen with pressure, eraser, undo, clear.
// Save writes the visible layers, flattened, as a PNG for Obsidian, and every layer as a PSD
// working file beside it (CLAUDE.md: PSD + PNG). Open reads such a PSD again. It is saved over
// itself only when nothing in it would be lost (psd.ts); otherwise Save makes a new drawing.
export function Drawing(props: {
  save: (name: string, kind: "png" | "psd", bytes: ArrayBuffer) => Promise<string>;
  list: () => Promise<NoteEntry[]>;
  read: (path: string) => Promise<ArrayBuffer>;
  stat: (path: string) => Promise<DrawingStat>;
  replace: (
    path: string,
    kind: "png" | "psd",
    bytes: ArrayBuffer,
    opened: DrawingStat,
  ) => Promise<DrawingStat>;
  readImage: (path: string) => Promise<ArrayBuffer>;
}) {
  let view!: HTMLDivElement;
  let grid: HTMLDivElement | undefined;
  let penButton!: HTMLButtonElement;
  let newButton!: HTMLButtonElement;
  let openButton!: HTMLButtonElement;
  let saveButton!: HTMLButtonElement;
  let backButton: HTMLButtonElement | undefined;
  let askSave: HTMLButtonElement | undefined;
  const canvases = new Map<number, HTMLCanvasElement>();
  const history: number[] = [];
  // Counts changes; the drawing is saved when `savedAt` is the same.
  let changes = 0;
  let savedAt = 0;
  let current: Stroke | null = null;
  let penDown = false;
  let withPressure = true;
  let saving = false;
  // The last drawing asked for wins; Back and leaving the screen ask for none.
  let asked = 0;
  // What waits for the answer to "This drawing has unsaved changes."
  let waiting: { go: () => void; from: HTMLElement } | null = null;

  const [doc, setDoc] = createSignal<Doc | null>(null);
  const [layers, setLayers] = createSignal<Layer[]>([]);
  const [active, setActive] = createSignal(1);
  const layer = () => layers().find((l) => l.id === active());
  const [erase, setErase] = createSignal(false);
  const [size, setSize] = createSignal(4);
  const [ink, setInk] = createSignal("");
  const [pressure, setPressure] = createSignal(true);
  const [count, setCount] = createSignal(0);
  const [unsaved, setUnsaved] = createSignal(false);
  const [busy, setBusy] = createSignal(false);
  const [asking, setAsking] = createSignal(false);
  const [note, setNote] = createSignal("");
  const [status, setStatus] = createSignal("");
  const [canCopy, setCanCopy] = createSignal(false);
  const [listing, setListing] = createSignal(false);
  const [found, setFound] = createSignal<NoteEntry[] | null>(null);
  const [limit, setLimit] = createSignal(PAGE);
  const [listStatus, setListStatus] = createSignal("");
  const [ratio, setRatio] = createSignal(window.devicePixelRatio || 1);

  /** After every change, save and switch. A new drawing with nothing on it has nothing to lose. */
  const touch = (by = 1) => {
    changes += by;
    setCount(history.length);
    setUnsaved(changes !== savedAt && (history.length > 0 || !doc()?.fresh));
  };

  function show(next: Doc, its: Layer[]) {
    canvases.clear();
    history.length = 0;
    changes = 0;
    savedAt = 0;
    current = null;
    setDoc(next);
    setLayers(its);
    setActive((its.filter((l) => l.visible).pop() ?? its[its.length - 1])?.id ?? 1);
    setNote("");
    setStatus("");
    setCanCopy(false);
    setCount(0);
    setUnsaved(false);
  }

  /** An empty drawing as large as the room for it, sharp on high-DPI screens. */
  function startNew() {
    const box = view.getBoundingClientRect();
    const pixels = (n: number) =>
      Math.min(MAX_SIDE, Math.max(1, Math.round(n * (window.devicePixelRatio || 1))));
    show({ width: pixels(box.width), height: pixels(box.height), file: null, fresh: true }, [
      newLayer([]),
    ]);
  }

  const onResize = () => setRatio(window.devicePixelRatio || 1);
  onSettled(() => {
    startNew();
    window.addEventListener("resize", onResize);
  });
  onCleanup(() => {
    asked++;
    window.removeEventListener("resize", onResize);
  });

  function repaint(l: Layer) {
    const canvas = canvases.get(l.id);
    const c = canvas?.getContext("2d");
    if (!canvas || !c) return;
    c.clearRect(0, 0, canvas.width, canvas.height);
    const { base, strokes } = shown(l);
    if (base)
      c.putImageData(new ImageData(base.data, base.width, base.height), base.left, base.top);
    paint(c, strokes, withPressure);
  }

  /** Save; false when it failed or one is running. `copy`: as a new drawing, whatever is open. */
  async function save(copy = false): Promise<boolean> {
    const d = doc();
    if (!d || saving) return false;
    saving = true;
    setBusy(true);
    setStatus("");
    setCanCopy(false);
    try {
      // The PSD writer is only loaded when it is needed. Everything is read from the canvases at
      // one moment after that, so a stroke drawn meanwhile can't be in only one of the files.
      const { writePsd } = await import("ag-psd");
      const now = changes;
      const flat = document.createElement("canvas");
      flat.width = d.width;
      flat.height = d.height;
      const c = flat.getContext("2d");
      for (const l of layers()) {
        const canvas = canvases.get(l.id);
        if (!c || !canvas) throw new Error("could not make the image");
        if (!l.visible) continue;
        c.globalAlpha = l.opacity;
        c.globalCompositeOperation = canvasBlend(l.blend);
        c.drawImage(canvas, 0, 0);
      }
      const picture = new Promise<Blob | null>((done) => flat.toBlob(done, "image/png"));
      const psd = writePsd(
        {
          width: d.width,
          height: d.height,
          canvas: flat,
          children: psdLayers(layers(), (l) => canvases.get(l.id)),
        },
        { noBackground: true },
      );
      const blob = await picture;
      if (!blob) throw new Error("could not make the image");
      const png = await blob.arrayBuffer();

      let saved: () => Promise<unknown>;
      if (d.file && !copy) {
        const { file } = d;
        try {
          file.stat = await props.replace(file.path, "psd", psd, file.stat);
        } catch (e) {
          setCanCopy(true);
          throw e;
        }
        saved = async () => {
          file.stat = await props.replace(file.path, "png", png, file.stat);
        };
      } else {
        const name = drawingName(new Date());
        const path = await props.save(name, "psd", psd);
        d.file = { path, stat: await props.stat(path) };
        d.fresh = false;
        setNote("");
        saved = () => props.save(name, "png", png);
      }
      const { path } = d.file;
      try {
        await saved();
      } catch (e) {
        touch(0);
        setStatus(`${path} is saved, but its PNG picture is not: ${reason(e)}. Save to try again.`);
        return false;
      }
      savedAt = now;
      touch(0);
      setStatus(`Saved ${path} and its PNG picture`);
      return true;
    } catch (e) {
      setStatus(`Not saved: ${reason(e)}`);
      return false;
    } finally {
      saving = false;
      setBusy(false);
      flush();
      // Save is off once everything is saved, and "Save a copy" is gone.
      if (!listing() && [document.body, saveButton].includes(document.activeElement as HTMLElement))
        (saveButton.disabled ? openButton : saveButton).focus();
    }
  }

  /** Do `go`, which replaces the drawing, but first ask about unsaved changes. */
  function leave(from: HTMLElement, go: () => void) {
    if (saving) return;
    if (!unsaved()) return go();
    waiting = { go, from };
    setAsking(true);
    flush();
    askSave?.focus();
  }

  async function answer(what: "save" | "discard" | "cancel") {
    const asker = waiting;
    if (!asker) return;
    if (what !== "cancel") {
      if (saving) return;
      if (what === "save") {
        const saved = await save();
        if (waiting !== asker) return; // Cancelled meanwhile.
        if (!saved) {
          // The reason is on the drawing's own screen.
          waiting = null;
          setAsking(false);
          closeList();
          saveButton.focus();
          return;
        }
      }
    }
    waiting = null;
    setAsking(false);
    flush();
    if (what === "cancel") asker.from.focus();
    else asker.go();
  }

  const makeNew = () => {
    // The messages take room from the drawing, so they go before it is measured.
    setNote("");
    setStatus("");
    setCanCopy(false);
    flush();
    startNew();
    flush();
    newButton.focus();
  };

  async function showList() {
    if (waiting) void answer("cancel");
    setListing(true);
    setFound(null);
    setLimit(PAGE);
    setListStatus("");
    flush();
    backButton?.focus();
    try {
      setFound(await props.list());
    } catch (e) {
      setListStatus(`Couldn't list the drawings: ${reason(e)}`);
    }
  }

  function closeList() {
    asked++;
    if (waiting) {
      waiting = null;
      setAsking(false);
    }
    setListing(false);
    flush();
    openButton.focus();
  }

  async function open(path: string) {
    const mine = ++asked;
    setListStatus(`Opening ${path}…`);
    try {
      // Before reading: a change in between is then noticed at Save.
      const stat = await props.stat(path);
      const bytes = await props.read(path);
      const { readPsd } = await import("ag-psd");
      if (mine !== asked) return;
      const { width, height, layers: its, plain } = openPsd(readPsd, bytes);
      const own = isOwnName(path);
      const file = plain && own ? { path, stat } : null;
      show({ width, height, file, fresh: false }, its);
      if (!plain) {
        setNote("FoxNotes can't keep everything in this file, so Save makes a copy.");
      } else if (!own) setNote("Save makes a copy.");
      setStatus(`Opened ${path}`);
      closeList();
      penButton.focus();
    } catch (e) {
      if (mine === asked) setListStatus(`Couldn't open ${path}: ${reason(e)}`);
    }
  }

  function showMore() {
    const before = limit();
    setLimit(before + PAGE);
    flush();
    (grid?.children[before] as HTMLElement | undefined)?.focus();
  }

  const addLayer = () => {
    const l = newLayer(layers());
    setLayers([...layers(), l]);
    setActive(l.id);
    touch();
  };
  const toggle = (id: number) => {
    setLayers(layers().map((l) => (l.id === id ? { ...l, visible: !l.visible } : l)));
    touch();
  };

  const points = (events: PointerEvent[], page: HTMLElement, d: Doc) => {
    const box = page.getBoundingClientRect();
    return events.map((e) => ({ ...toDrawing(e, box, d), p: e.pressure || 0.5 }));
  };
  const down = (e: PointerEvent & { currentTarget: HTMLElement }, d: Doc) => {
    const target = layer();
    if (!target?.visible || !accepts(e.pointerType, penDown)) return;
    if (e.pointerType === "pen") penDown = true;
    // Keep the stroke when the pen leaves the canvas; ignore pointers the browser cannot capture.
    try {
      e.currentTarget.setPointerCapture(e.pointerId);
    } catch {}
    const theme = getComputedStyle(document.documentElement).getPropertyValue("--text").trim();
    current = {
      color: ink() || theme || "#000",
      // The size is in screen pixels, the drawing in its own.
      size: size() * ratio(),
      erase: erase(),
      points: points([e], e.currentTarget, d),
    };
    target.strokes.push(current);
    history.push(target.id);
    const c = canvases.get(target.id)?.getContext("2d");
    if (c) paint(c, [current], withPressure);
    touch();
  };
  const move = (e: PointerEvent & { currentTarget: HTMLElement }, d: Doc) => {
    if (!current || !accepts(e.pointerType, penDown)) return;
    // Pens report many points between frames; take them all for smooth lines. Some events carry
    // none, so fall back to the event itself.
    const coalesced = e.getCoalescedEvents?.() ?? [];
    const added = points(coalesced.length ? coalesced : [e], e.currentTarget, d);
    current.points.push(...added);
    const c = canvases.get(history[history.length - 1] ?? 0)?.getContext("2d");
    const last = { ...current, points: current.points.slice(-1 - added.length) };
    if (c) paint(c, [last], withPressure);
  };
  const up = (e: PointerEvent) => {
    if (e.pointerType === "pen") penDown = false;
    // The stroke grew since it was counted, and a save may have run meanwhile.
    if (current) touch();
    current = null;
  };

  return (
    <section
      class="article drawing"
      aria-label="Drawing"
      tabindex={-1}
      onKeyDown={(e) => {
        if (e.key !== "Escape") return;
        if (waiting) void answer("cancel");
        else if (listing()) closeList();
      }}
    >
      <Show when={asking()}>
        <div class="drawing-tools">
          <span role="alert">This drawing has unsaved changes.</span>
          <button
            ref={askSave}
            type="button"
            class="bar-button accent"
            disabled={busy()}
            onClick={() => answer("save")}
          >
            Save
          </button>
          <button
            type="button"
            class="bar-button"
            disabled={busy()}
            onClick={() => answer("discard")}
          >
            Discard
          </button>
          <button type="button" class="bar-button" onClick={() => answer("cancel")}>
            Cancel
          </button>
        </div>
      </Show>
      <div class="drawing-tools" hidden={listing()}>
        <button
          ref={newButton}
          type="button"
          class="bar-button"
          disabled={busy()}
          onClick={() => leave(newButton, makeNew)}
        >
          New
        </button>
        <button ref={openButton} type="button" class="bar-button" onClick={showList}>
          Open
        </button>
        <button
          ref={penButton}
          type="button"
          class="bar-button"
          aria-pressed={erase() ? "false" : "true"}
          onClick={() => setErase(false)}
        >
          Pen
        </button>
        <button
          type="button"
          class="bar-button"
          aria-pressed={erase() ? "true" : "false"}
          onClick={() => setErase(true)}
        >
          Eraser
        </button>
        <div class="drawing-inks">
          <For each={INKS}>
            {([name, color]) => (
              <button
                type="button"
                class="drawing-ink"
                aria-label={`${name} ink`}
                aria-pressed={ink() === color && !erase() ? "true" : "false"}
                style={{ background: color || "var(--text)" }}
                onClick={() => {
                  setInk(color);
                  setErase(false);
                }}
              />
            )}
          </For>
        </div>
        <label class="meta">
          Size{" "}
          <input
            type="range"
            min="1"
            max="40"
            value={size()}
            onInput={(e) => setSize(+e.currentTarget.value)}
          />
        </label>
        <label class="meta">
          <input
            type="checkbox"
            checked={pressure()}
            onChange={(e) => {
              withPressure = e.currentTarget.checked;
              setPressure(withPressure);
              for (const l of layers()) repaint(l);
              touch();
            }}
          />{" "}
          Pressure
        </label>
        <button
          type="button"
          class="bar-button"
          disabled={count() === 0}
          onClick={() => {
            const id = undo(layers(), history);
            const l = layers().find((one) => one.id === id);
            if (l) repaint(l);
            current = null;
            touch();
          }}
        >
          Undo
        </button>
        <button
          type="button"
          class="bar-button"
          onClick={() => {
            const target = layer();
            if (!target) return;
            const { base, strokes } = shown(target);
            if (!base && !strokes.length) return;
            target.strokes.push("clear");
            history.push(target.id);
            repaint(target);
            touch();
          }}
        >
          Clear
        </button>
        <button
          ref={saveButton}
          type="button"
          class="bar-button accent"
          disabled={!unsaved() || busy()}
          onClick={() => save()}
        >
          Save
        </button>
        <Show when={note()}>
          <span role="note">{note()}</span>
        </Show>
        <span class="meta" role="status">
          {status()}
        </span>
        <Show when={canCopy()}>
          <button type="button" class="bar-button accent" onClick={() => save(true)}>
            Save a copy
          </button>
        </Show>
      </div>
      <div class="drawing-body" hidden={listing()}>
        <div ref={view} class="drawing-view">
          <Show when={doc()} keyed>
            {(d) => (
              <div
                class="drawing-page"
                role="img"
                aria-label="Drawing canvas"
                style={{
                  width: `min(${d.width / ratio()}px, 100cqw, ${(100 * d.width) / d.height}cqh)`,
                  "aspect-ratio": `${d.width} / ${d.height}`,
                }}
                onPointerDown={(e) => down(e, d)}
                onPointerMove={(e) => move(e, d)}
                onPointerUp={up}
                onPointerCancel={up}
              >
                <div class="drawing-stack">
                  <For each={layers()} keyed={(l) => l.id}>
                    {(l) => (
                      <canvas
                        ref={(c) => {
                          const its = untrack(l);
                          canvases.set(its.id, c);
                          c.width = d.width;
                          c.height = d.height;
                          repaint(its);
                        }}
                        class="drawing-layer"
                        hidden={!l().visible}
                        style={{ opacity: l().opacity, "mix-blend-mode": cssBlend(l().blend) }}
                      />
                    )}
                  </For>
                </div>
              </div>
            )}
          </Show>
        </div>
        <section class="drawing-layers" aria-label="Layers">
          <For each={[...layers()].reverse()}>
            {(l) => (
              <div class="drawing-layer-row">
                <button
                  type="button"
                  class="bar-button"
                  aria-pressed={l.id === active() ? "true" : "false"}
                  onClick={() => setActive(l.id)}
                >
                  {l.name}
                </button>
                <button
                  type="button"
                  class="bar-button meta"
                  aria-label={`${l.visible ? "Hide" : "Show"} ${l.name}`}
                  onClick={() => toggle(l.id)}
                >
                  {l.visible ? "Hide" : "Show"}
                </button>
              </div>
            )}
          </For>
          <button type="button" class="bar-button" onClick={addLayer}>
            + Layer
          </button>
        </section>
      </div>
      <Show when={listing()}>
        <div class="drawing-tools">
          <button ref={backButton} type="button" class="bar-button" onClick={closeList}>
            Back
          </button>
          <span class="meta" role="status">
            {listStatus()}
          </span>
        </div>
        <section class="drawing-list" aria-label="Drawings">
          <Show when={found()?.length === 0}>
            <p>No drawings yet.</p>
          </Show>
          <div ref={grid} class="gallery">
            <For each={(found() ?? []).slice(0, limit())}>
              {(d) => (
                <button
                  type="button"
                  class="gallery-card"
                  onClick={(e) => leave(e.currentTarget, () => open(d.path))}
                >
                  <Cover path={d.path.replace(/psd$/i, "png")} read={props.readImage} />
                  <span>{d.path.replace(/\.psd$/i, "")}</span>
                </button>
              )}
            </For>
          </div>
          <Show when={(found()?.length ?? 0) > limit()}>
            <button type="button" class="bar-button" onClick={showMore}>
              Show more
            </button>
          </Show>
        </section>
      </Show>
    </section>
  );
}
