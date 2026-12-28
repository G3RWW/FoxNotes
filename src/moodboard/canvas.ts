// JSON Canvas 1.0 (https://jsoncanvas.org/spec/1.0/), the `.canvas` format Obsidian opens.
// Keys FoxNotes does not use are kept as they were, so saving never drops Obsidian's data.

type Extra = { [key: string]: unknown };
export type CanvasNode = Extra & {
  id: string;
  type: "text" | "file" | "link" | "group";
  x: number;
  y: number;
  width: number;
  height: number;
  text?: string;
  file?: string;
  url?: string;
  label?: string;
  color?: string;
};
export type CanvasEdge = Extra & { id: string; fromNode: string; toNode: string };
export type Canvas = Extra & { nodes: CanvasNode[]; edges: CanvasEdge[] };

const TYPES = new Set(["text", "file", "link", "group"]);
const isNode = (n: unknown): n is CanvasNode => {
  const v = n as CanvasNode;
  return (
    !!v &&
    typeof v.id === "string" &&
    TYPES.has(v.type) &&
    [v.x, v.y, v.width, v.height].every((k) => typeof k === "number" && Number.isFinite(k))
  );
};

/** Read a `.canvas` file; an empty file is an empty board. Throws on anything that is not a canvas. */
export function parseCanvas(text: string): Canvas {
  if (!text.trim()) return { nodes: [], edges: [] };
  const data = JSON.parse(text) as Canvas;
  if (!data || typeof data !== "object" || Array.isArray(data))
    throw new Error("not a canvas file");
  const nodes = data.nodes ?? [];
  const edges = data.edges ?? [];
  if (!Array.isArray(nodes) || !nodes.every(isNode)) throw new Error("canvas has a bad node");
  if (!Array.isArray(edges)) throw new Error("canvas has bad edges");
  return { ...data, nodes, edges };
}

/** Write a canvas as Obsidian does: tab-indented JSON. */
export const toCanvasText = (c: Canvas) => JSON.stringify(c, null, "\t");

/** A short random id like Obsidian's (16 hex characters). */
export const newId = () =>
  Array.from(crypto.getRandomValues(new Uint8Array(8)), (b) =>
    b.toString(16).padStart(2, "0"),
  ).join("");

// JSON Canvas has no rotation, so this is a FoxNotes-only key: whole degrees clockwise.
const ROTATION = "foxnotes-rotation";
const MIN_SIDE = 40;
const MAX_SIDE = 4000;

/** A card's angle in (-180, 180]; a missing or broken value is 0. */
export function rotation(n: CanvasNode): number {
  const v = n[ROTATION];
  if (typeof v !== "number" || !Number.isFinite(v)) return 0;
  const a = ((Math.round(v) % 360) + 360) % 360;
  return a > 180 ? a - 360 : a;
}

export const resetRotation = (n: CanvasNode) => {
  delete n[ROTATION];
};

export function rotate(n: CanvasNode, delta: number) {
  n[ROTATION] = rotation(n) + delta;
  const a = rotation(n);
  if (a) n[ROTATION] = a;
  else resetRotation(n);
}

/** Resize about the centre, keeping the shape; stops at the smallest and largest card sizes. */
export function scale(n: CanvasNode, factor: number) {
  const f =
    factor < 1
      ? Math.max(factor, Math.min(1, MIN_SIDE / Math.min(n.width, n.height)))
      : Math.min(factor, Math.max(1, MAX_SIDE / Math.max(n.width, n.height)));
  if (f === 1) return;
  const width = Math.round(n.width * f);
  const height = Math.round(n.height * f);
  n.x = Math.round(n.x + (n.width - width) / 2);
  n.y = Math.round(n.y + (n.height - height) / 2);
  n.width = width;
  n.height = height;
}

/** The upright box around the rotated card. */
export function bounds(n: CanvasNode) {
  const r = (rotation(n) * Math.PI) / 180;
  const cos = Math.abs(Math.cos(r));
  const sin = Math.abs(Math.sin(r));
  const width = n.width * cos + n.height * sin;
  const height = n.width * sin + n.height * cos;
  return { x: n.x + (n.width - width) / 2, y: n.y + (n.height - height) / 2, width, height };
}

/** The nodes, other groups included, whose upright box lies fully within the group's rectangle. */
export function inside(group: CanvasNode, nodes: CanvasNode[]): CanvasNode[] {
  // A little slack: the box of a card turned a quarter is off by a rounding error.
  const slack = 0.001;
  return nodes.filter((n) => {
    if (n === group) return false;
    const b = bounds(n);
    return (
      b.x >= group.x - slack &&
      b.y >= group.y - slack &&
      b.x + b.width <= group.x + group.width + slack &&
      b.y + b.height <= group.y + group.height + slack
    );
  });
}

/** A picture file's vault name and kind: plain ASCII (the name travels in a request header). */
export function pictureName(file: string): [string, string] | null {
  const m = /^(.*)\.(png|jpe?g|gif|webp)$/i.exec(file);
  if (!m) return null;
  const base = (m[1] ?? "").replace(/[^A-Za-z0-9 _-]+/g, "-").replace(/^[-\s]+|[-\s]+$/g, "");
  return [base || "Picture", (m[2] ?? "").toLowerCase()];
}

export type Removed = {
  node: CanvasNode;
  index: number;
  edges: { edge: CanvasEdge; index: number }[];
};

/** Take a node and the edges touching it out of the canvas; returns what undo needs, or null. */
export function removeNode(c: Canvas, id: string): Removed | null {
  const index = c.nodes.findIndex((n) => n.id === id);
  const node = c.nodes[index];
  if (!node) return null;
  c.nodes.splice(index, 1);
  const edges: Removed["edges"] = [];
  const kept = c.edges.filter((edge, i) => {
    if (edge.fromNode !== id && edge.toNode !== id) return true;
    edges.push({ edge, index: i });
    return false;
  });
  c.edges.splice(0, c.edges.length, ...kept);
  return { node, index, edges };
}

/** Put a removed node back, with those of its edges whose other end is still there. */
export function restoreNode(c: Canvas, { node, index, edges }: Removed) {
  if (c.nodes.some((n) => n.id === node.id)) return;
  // splice clamps an index past the end.
  c.nodes.splice(index, 0, node);
  const ids = new Set(c.nodes.map((n) => n.id));
  // In their old order, so each lands where it was.
  for (const e of edges)
    if (ids.has(e.edge.fromNode) && ids.has(e.edge.toNode)) c.edges.splice(e.index, 0, e.edge);
}
