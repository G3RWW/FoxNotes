import { createSignal, For, onSettled } from "solid-js";
import { type Layer, newLayer, undo } from "./layers";
import { accepts, drawingName, INKS, paint, type Stroke } from "./strokes";

// A drawing surface with layers (one canvas each, stacked): pen with pressure, eraser, undo, clear.
// Save writes the visible layers, flattened, as a PNG for Obsidian, and every layer as a PSD
// working file beside it (CLAUDE.md: PSD + PNG).
export function Drawing(props: {
  save: (name: string, kind: "png" | "psd", bytes: ArrayBuffer) => Promise<string>;
}) {
  let stack!: HTMLDivElement;
  const canvases = new Map<number, HTMLCanvasElement>();
  const history: number[] = [];
  const [layers, setLayers] = createSignal<Layer[]>([newLayer([])]);
  const [active, setActive] = createSignal(1);
  const layer = () => layers().find((l) => l.id === active());
  let current: Stroke | null = null;
  let penDown = false;
  const [erase, setErase] = createSignal(false);
  const [size, setSize] = createSignal(4);
  const [ink, setInk] = createSignal("");
  const [pressure, setPressure] = createSignal(true);
  const [count, setCount] = createSignal(0);
  const [status, setStatus] = createSignal("");
  async function save() {
    setStatus("");
    try {
      // Flatten the visible layers, bottom first, into one image.
      const [first] = canvases.values();
      if (!first) throw new Error("nothing to save");
      const flat = document.createElement("canvas");
      flat.width = first.width;
      flat.height = first.height;
      for (const l of layers()) {
        const c = canvases.get(l.id);
        if (l.visible && c) flat.getContext("2d")?.drawImage(c, 0, 0);
      }
      const blob = await new Promise<Blob | null>((done) => flat.toBlob(done, "image/png"));
      if (!blob) throw new Error("could not make the image");
      const name = drawingName(new Date());
      const png = await props.save(name, "png", await blob.arrayBuffer());
      // The PSD writer is only loaded when a drawing is saved.
      const { writePsd } = await import("ag-psd");
      const psd = writePsd({
        width: flat.width,
        height: flat.height,
        canvas: flat,
        children: layers().map((l) => ({
          name: l.name,
          hidden: !l.visible,
          canvas: canvases.get(l.id),
        })),
      });
      setStatus(`Saved ${png} and ${await props.save(name, "psd", psd)}`);
    } catch (e) {
      setStatus(String(e));
    }
  }

  const ctx = (id: number) => canvases.get(id)?.getContext("2d");
  // Size a layer's canvas to the stack once, for sharp lines on high-DPI screens.
  const sizeCanvas = (c: HTMLCanvasElement) => {
    const ratio = window.devicePixelRatio || 1;
    const box = stack.getBoundingClientRect();
    c.width = Math.round(box.width * ratio);
    c.height = Math.round(box.height * ratio);
    c.getContext("2d")?.scale(ratio, ratio);
  };
  const redraw = () => {
    for (const l of layers()) {
      const c = ctx(l.id);
      const canvas = canvases.get(l.id);
      if (!c || !canvas) continue;
      c.save();
      c.setTransform(1, 0, 0, 1, 0, 0);
      c.clearRect(0, 0, canvas.width, canvas.height);
      c.restore();
      paint(c, l.strokes, pressure());
    }
    setCount(history.length);
  };
  onSettled(() => {
    for (const c of canvases.values()) sizeCanvas(c);
  });
  const addLayer = () => {
    const l = newLayer(layers());
    setLayers([...layers(), l]);
    setActive(l.id);
  };
  const toggle = (id: number) =>
    setLayers(layers().map((l) => (l.id === id ? { ...l, visible: !l.visible } : l)));

  const point = (e: PointerEvent) => {
    const box = stack.getBoundingClientRect();
    return { x: e.clientX - box.left, y: e.clientY - box.top, p: e.pressure || 0.5 };
  };
  const down = (e: PointerEvent) => {
    const target = layer();
    if (!target?.visible || !accepts(e.pointerType, penDown)) return;
    if (e.pointerType === "pen") penDown = true;
    // Keep the stroke when the pen leaves the canvas; ignore pointers the browser cannot capture.
    try {
      stack.setPointerCapture(e.pointerId);
    } catch {}
    const theme = getComputedStyle(document.documentElement).getPropertyValue("--text").trim();
    current = { color: ink() || theme || "#000", size: size(), erase: erase(), points: [point(e)] };
    target.strokes.push(current);
    history.push(target.id);
    redraw();
  };
  const move = (e: PointerEvent) => {
    if (!current || !accepts(e.pointerType, penDown)) return;
    // Pens report many points between frames; take them all for smooth lines. Some events carry
    // none, so fall back to the event itself.
    const coalesced = e.getCoalescedEvents?.() ?? [];
    const events = coalesced.length ? coalesced : [e];
    for (const ev of events) current.points.push(point(ev));
    const c = ctx(active());
    if (c) paint(c, [{ ...current, points: current.points.slice(-1 - events.length) }], pressure());
  };
  const up = (e: PointerEvent) => {
    if (e.pointerType === "pen") penDown = false;
    current = null;
  };

  return (
    <section class="article drawing" aria-label="Drawing">
      <div class="drawing-tools">
        <button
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
              setPressure(e.currentTarget.checked);
              redraw();
            }}
          />{" "}
          Pressure
        </label>
        <button
          type="button"
          class="bar-button"
          disabled={count() === 0}
          onClick={() => {
            undo(layers(), history);
            redraw();
          }}
        >
          Undo
        </button>
        <button
          type="button"
          class="bar-button"
          onClick={() => {
            const target = layer();
            if (target) target.strokes.length = 0;
            history.splice(0, history.length, ...history.filter((id) => id !== active()));
            redraw();
          }}
        >
          Clear
        </button>
        <button type="button" class="bar-button accent" disabled={count() === 0} onClick={save}>
          Save
        </button>
        <span class="meta" role="status">
          {status()}
        </span>
      </div>
      <div class="drawing-body">
        <div
          ref={stack}
          class="drawing-canvas"
          role="img"
          aria-label="Drawing canvas"
          onPointerDown={down}
          onPointerMove={move}
          onPointerUp={up}
          onPointerCancel={up}
        >
          <For each={layers()}>
            {(l) => (
              <canvas
                ref={(c) => {
                  canvases.set(l.id, c);
                  if (stack.isConnected) sizeCanvas(c);
                }}
                class="drawing-layer"
                hidden={!l.visible}
              />
            )}
          </For>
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
    </section>
  );
}
