import { createSignal, onSettled } from "solid-js";
import { layout, type Node } from "./layout";

// Every note as a dot, every link as a line. Scroll to zoom, click a dot to open its note.
export function Graph(props: {
  notes: string[];
  load: () => Promise<[string, string][]>;
  onOpen: (path: string) => void;
}) {
  let canvas!: HTMLCanvasElement;
  let nodes: Node[] = [];
  let edges: [string, string][] = [];
  const [zoom, setZoom] = createSignal(1);
  const [failed, setFailed] = createSignal("");

  const draw = () => {
    const c = canvas.getContext("2d");
    if (!c) return;
    const css = getComputedStyle(document.documentElement);
    const ratio = window.devicePixelRatio || 1;
    c.setTransform(ratio, 0, 0, ratio, 0, 0);
    c.clearRect(0, 0, canvas.width, canvas.height);
    const box = canvas.getBoundingClientRect();
    c.translate(box.width / 2, box.height / 2);
    c.scale(zoom(), zoom());
    const at = new Map(nodes.map((n) => [n.path, n]));
    c.strokeStyle = css.getPropertyValue("--border");
    c.lineWidth = 1 / zoom();
    c.beginPath();
    for (const [a, b] of edges) {
      const [na, nb] = [at.get(a), at.get(b)];
      if (!na || !nb) continue;
      c.moveTo(na.x, na.y);
      c.lineTo(nb.x, nb.y);
    }
    c.stroke();
    c.fillStyle = css.getPropertyValue("--accent");
    for (const n of nodes) {
      c.beginPath();
      c.arc(n.x, n.y, 4 / zoom(), 0, Math.PI * 2);
      c.fill();
    }
    if (zoom() >= 1.5) {
      c.fillStyle = css.getPropertyValue("--text-muted");
      c.font = `${12 / zoom()}px sans-serif`;
      for (const n of nodes)
        c.fillText(n.path.replace(/\.md$/i, ""), n.x + 6 / zoom(), n.y + 4 / zoom());
    }
  };

  onSettled(() => {
    const ratio = window.devicePixelRatio || 1;
    const box = canvas.getBoundingClientRect();
    canvas.width = Math.round(box.width * ratio);
    canvas.height = Math.round(box.height * ratio);
    props
      .load()
      .then((all) => {
        edges = all;
        nodes = layout(props.notes, edges);
        draw();
      })
      .catch((e) => setFailed(String(e)));
  });

  const nodeAt = (e: MouseEvent) => {
    const box = canvas.getBoundingClientRect();
    const x = (e.clientX - box.left - box.width / 2) / zoom();
    const y = (e.clientY - box.top - box.height / 2) / zoom();
    return nodes.find((n) => Math.hypot(n.x - x, n.y - y) < 8 / zoom());
  };

  return (
    <section class="article drawing" aria-label="Graph">
      <p class="meta">
        {props.notes.length} notes · scroll to zoom, click a dot to open it
        {failed() ? ` · ${failed()}` : ""}
      </p>
      <canvas
        ref={canvas}
        class="drawing-canvas"
        role="img"
        aria-label={`Graph of ${props.notes.length} notes and their links`}
        onWheel={(e) => {
          e.preventDefault();
          setZoom(Math.min(8, Math.max(0.2, zoom() * (e.deltaY < 0 ? 1.15 : 1 / 1.15))));
          draw();
        }}
        onClick={(e) => {
          const n = nodeAt(e);
          if (n) props.onOpen(n.path);
        }}
      />
    </section>
  );
}
