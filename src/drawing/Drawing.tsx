import { createSignal, For, onSettled } from "solid-js";
import { accepts, drawingName, INKS, paint, type Stroke } from "./strokes";

// A drawing surface: pen with pressure, eraser, undo, clear; Save writes a PNG into the vault.
export function Drawing(props: { save: (name: string, png: ArrayBuffer) => Promise<string> }) {
  let canvas!: HTMLCanvasElement;
  const strokes: Stroke[] = [];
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
      const blob = await new Promise<Blob | null>((done) => canvas.toBlob(done, "image/png"));
      if (!blob) throw new Error("could not make the image");
      setStatus(`Saved ${await props.save(drawingName(new Date()), await blob.arrayBuffer())}`);
    } catch (e) {
      setStatus(String(e));
    }
  }

  const ctx = () => canvas.getContext("2d");
  const redraw = () => {
    const c = ctx();
    if (!c) return;
    c.clearRect(0, 0, canvas.width, canvas.height);
    paint(c, strokes, pressure());
    setCount(strokes.length);
  };
  onSettled(() => {
    const ratio = window.devicePixelRatio || 1;
    const box = canvas.getBoundingClientRect();
    canvas.width = Math.round(box.width * ratio);
    canvas.height = Math.round(box.height * ratio);
    ctx()?.scale(ratio, ratio);
  });

  const point = (e: PointerEvent) => {
    const box = canvas.getBoundingClientRect();
    return { x: e.clientX - box.left, y: e.clientY - box.top, p: e.pressure || 0.5 };
  };
  const down = (e: PointerEvent) => {
    if (!accepts(e.pointerType, penDown)) return;
    if (e.pointerType === "pen") penDown = true;
    // Keep the stroke when the pen leaves the canvas; ignore pointers the browser cannot capture.
    try {
      canvas.setPointerCapture(e.pointerId);
    } catch {}
    const theme = getComputedStyle(document.documentElement).getPropertyValue("--text").trim();
    current = { color: ink() || theme || "#000", size: size(), erase: erase(), points: [point(e)] };
    strokes.push(current);
    redraw();
  };
  const move = (e: PointerEvent) => {
    if (!current || !accepts(e.pointerType, penDown)) return;
    // Pens report many points between frames; take them all for smooth lines. Some events carry
    // none, so fall back to the event itself.
    const coalesced = e.getCoalescedEvents?.() ?? [];
    const events = coalesced.length ? coalesced : [e];
    for (const ev of events) current.points.push(point(ev));
    const c = ctx();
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
            strokes.pop();
            redraw();
          }}
        >
          Undo
        </button>
        <button
          type="button"
          class="bar-button"
          onClick={() => {
            strokes.length = 0;
            redraw();
          }}
        >
          Clear
        </button>
        <button type="button" class="bar-button accent" disabled={count() === 0} onClick={save}>
          Save PNG
        </button>
        <span class="meta" role="status">
          {status()}
        </span>
      </div>
      <canvas
        ref={canvas}
        class="drawing-canvas"
        aria-label="Drawing canvas"
        onPointerDown={down}
        onPointerMove={move}
        onPointerUp={up}
        onPointerCancel={up}
      />
    </section>
  );
}
