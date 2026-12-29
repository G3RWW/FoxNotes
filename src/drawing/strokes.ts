export type Point = { x: number; y: number; p: number };
export type Stroke = { color: string; size: number; erase: boolean; points: Point[] };

/**
 * Line width for one point. A pen reports pressure 0–1; a mouse reports 0.5 while pressed, so
 * it draws at about the set size. With pressure off every point uses the set size.
 */
export function widthAt(p: number, size: number, pressure: boolean): number {
  if (!pressure) return size;
  return Math.max(0.5, size * Math.min(1, Math.max(0, p)) * 2);
}

/**
 * Where a pointer is in the drawing, in the drawing's own pixels. `box` is the canvas as it is on
 * screen, which can be smaller than the drawing.
 */
export function toDrawing(
  pointer: { clientX: number; clientY: number },
  box: { left: number; top: number; width: number; height: number },
  size: { width: number; height: number },
): { x: number; y: number } {
  return {
    x: ((pointer.clientX - box.left) / box.width) * size.width,
    y: ((pointer.clientY - box.top) / box.height) * size.height,
  };
}

/** Palm rejection: while a pen is touching, finger touches are ignored. */
export function accepts(pointerType: string, penDown: boolean): boolean {
  return !(penDown && pointerType === "touch");
}

/** Paint strokes on a 2D context, each segment as wide as the pressure at its end. */
export function paint(ctx: CanvasRenderingContext2D, strokes: Stroke[], pressure: boolean) {
  ctx.lineCap = "round";
  ctx.lineJoin = "round";
  for (const s of strokes) {
    ctx.globalCompositeOperation = s.erase ? "destination-out" : "source-over";
    ctx.strokeStyle = s.color;
    ctx.fillStyle = s.color;
    const [first] = s.points;
    if (s.points.length === 1 && first) {
      ctx.beginPath();
      ctx.arc(first.x, first.y, widthAt(first.p, s.size, pressure) / 2, 0, Math.PI * 2);
      ctx.fill();
    }
    for (let i = 1; i < s.points.length; i++) {
      const a = s.points[i - 1];
      const b = s.points[i];
      if (!a || !b) continue;
      ctx.lineWidth = widthAt(b.p, s.size, pressure);
      ctx.beginPath();
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(b.x, b.y);
      ctx.stroke();
    }
  }
  ctx.globalCompositeOperation = "source-over";
}

/** A new drawing's file name (no extension): plain ASCII, sorts by time, e.g. "Drawing 2026-12-18 224501". */
export function drawingName(d: Date): string {
  const two = (n: number) => String(n).padStart(2, "0");
  return `Drawing ${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}${two(d.getMinutes())}${two(d.getSeconds())}`;
}

/** Whether FoxNotes gave a PSD its name. Rust checks the same before it replaces one. */
export const isOwnName = (path: string) =>
  /^Drawing \d{4}-\d\d-\d\d \d{6}\.psd$/.test(path.slice(path.lastIndexOf("/") + 1));

/**
 * Ink colours. These are drawing content saved into the PNG, not interface colours, so they are
 * fixed values that look the same in every theme and in Obsidian. "" means the theme's text colour.
 */
export const INKS: [name: string, color: string][] = [
  ["Theme", ""],
  ["Black", "#111111"],
  ["White", "#FFFFFF"],
  ["Orange", "#F28C3A"],
  ["Purple", "#7C5CFF"],
  ["Red", "#E5484D"],
  ["Blue", "#3E8BFF"],
  ["Green", "#30A46C"],
];
