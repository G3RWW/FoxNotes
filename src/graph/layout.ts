export type Node = { path: string; x: number; y: number };

/**
 * Place notes so linked ones sit close: start on a circle (same input, same picture), then a fixed
 * number of force steps: every pair pushes apart, every link pulls together. Runs once per open,
 * never while idle (TECH.md).
 * shortcut: O(n²) per step; fine for a few thousand notes, upgrade to a grid/quadtree past that.
 */
export function layout(paths: string[], edges: [string, string][], steps = 200): Node[] {
  const nodes = paths.map((path, i) => {
    const a = (i / Math.max(1, paths.length)) * Math.PI * 2;
    return { path, x: Math.cos(a) * 200, y: Math.sin(a) * 200 };
  });
  const at = new Map(nodes.map((n) => [n.path, n]));
  const links = edges.flatMap(([a, b]) => {
    const [na, nb] = [at.get(a), at.get(b)];
    return na && nb ? [[na, nb] as const] : [];
  });
  for (let s = 0; s < steps; s++) {
    const heat = 1 - s / steps;
    for (let i = 0; i < nodes.length; i++) {
      for (let j = i + 1; j < nodes.length; j++) {
        const [a, b] = [nodes[i], nodes[j]];
        if (!a || !b) continue;
        const dx = a.x - b.x || 0.01;
        const dy = a.y - b.y;
        const d2 = Math.max(dx * dx + dy * dy, 1);
        const push = (900 / d2) * heat;
        a.x += dx * push;
        a.y += dy * push;
        b.x -= dx * push;
        b.y -= dy * push;
      }
    }
    for (const [a, b] of links) {
      const dx = (b.x - a.x) * 0.05 * heat;
      const dy = (b.y - a.y) * 0.05 * heat;
      a.x += dx;
      a.y += dy;
      b.x -= dx;
      b.y -= dy;
    }
  }
  return nodes;
}
