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

/**
 * The table as an Obsidian Bases file: one table view with these columns and this sort.
 * Strings are written JSON-quoted, which YAML reads as double-quoted strings.
 * shortcut: not yet opened in Obsidian itself (TECH.md open question on Bases); check the
 * `order` / `sort` keys there before relying on round trips.
 */
export function toBase(
  name: string,
  cols: string[],
  sort: { key: string; ascending: boolean },
): string {
  const q = JSON.stringify;
  const lines = [
    "views:",
    "  - type: table",
    `    name: ${q(name)}`,
    "    order:",
    "      - file.name",
  ];
  for (const c of cols) lines.push(`      - ${q(c)}`);
  if (sort.key) {
    lines.push(
      "    sort:",
      `      - property: ${q(sort.key)}`,
      `        direction: ${sort.ascending ? "ASC" : "DESC"}`,
    );
  }
  return `${lines.join("\n")}\n`;
}
