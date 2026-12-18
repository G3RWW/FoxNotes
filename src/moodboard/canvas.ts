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

/** A picture file's vault name and kind: plain ASCII (the name travels in a request header). */
export function pictureName(file: string): [string, string] | null {
  const m = /^(.*)\.(png|jpe?g|gif|webp)$/i.exec(file);
  if (!m) return null;
  const base = (m[1] ?? "").replace(/[^A-Za-z0-9 _-]+/g, "-").replace(/^[-\s]+|[-\s]+$/g, "");
  return [base || "Picture", (m[2] ?? "").toLowerCase()];
}
