export type Row = { path: string; props: Record<string, string> };

/** Every property name used by any note, most used first, then by name. */
export function columns(rows: Row[]): string[] {
  const count = new Map<string, number>();
  for (const r of rows) for (const k of Object.keys(r.props)) count.set(k, (count.get(k) ?? 0) + 1);
  return [...count].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0])).map(([k]) => k);
}

/** Rows sorted by a column ("" = note name); empty values always last. Numbers compare as numbers. */
export function sortRows(rows: Row[], key: string, ascending: boolean): Row[] {
  const value = (r: Row) => (key ? (r.props[key] ?? "") : r.path);
  return [...rows].sort((a, b) => {
    const [x, y] = [value(a), value(b)];
    if (!x || !y) return x ? -1 : y ? 1 : 0;
    const order = x.localeCompare(y, undefined, { numeric: true, sensitivity: "base" });
    return ascending ? order : -order;
  });
}
