import type { Stroke } from "./strokes";

export type Layer = { id: number; name: string; visible: boolean; strokes: Stroke[] };

/** A new empty layer, numbered after the highest so far ("Layer 3"). */
export function newLayer(layers: Layer[]): Layer {
  const id = Math.max(0, ...layers.map((l) => l.id)) + 1;
  return { id, name: `Layer ${id}`, visible: true, strokes: [] };
}

/** Undo the latest stroke across all layers: `history` lists the layer id of each stroke drawn. */
export function undo(layers: Layer[], history: number[]): number | undefined {
  const id = history.pop();
  layers.find((l) => l.id === id)?.strokes.pop();
  return id;
}
