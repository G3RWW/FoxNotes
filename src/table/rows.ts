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
  layout: Layout = "",
): string {
  const q = JSON.stringify;
  const lines = [
    "views:",
    `  - type: ${layout === "gallery" ? "cards" : "table"}`,
    `    name: ${q(name)}`,
    ...(layout.startsWith("board:") || layout.startsWith("calendar:")
      ? [`    foxnotes-layout: ${q(layout)}`]
      : []),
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

/**
 * How FoxNotes draws a view: "" table, "gallery" (Obsidian's `cards`), "board:<key>" or
 * "calendar:<key>". Board and calendar are FoxNotes extras kept in a `foxnotes-layout` key on a
 * `table` view, so Obsidian still has a table to show.
 * shortcut: whether Obsidian keeps unknown view keys is an open TECH.md question; check before
 * relying on a board saved here surviving an edit in Obsidian.
 */
export type Layout = string;

export type View = { cols: string[]; sort: { key: string; ascending: boolean }; layout: Layout };

/**
 * The first view of a `.base` file: its `order` columns (without `file.name`) and first sort.
 * shortcut: reads only the shape `toBase` writes (and Obsidian's plain block lists); filters,
 * formulas and other views are ignored until a YAML parser is added for views.
 */
export function fromBase(text: string): View {
  const view: View = { cols: [], sort: { key: "", ascending: true }, layout: "" };
  const unquote = (v: string) => {
    const t = v.trim();
    if (t.startsWith('"')) {
      try {
        return JSON.parse(t) as string;
      } catch {
        return t.slice(1, -1);
      }
    }
    return t.replace(/^'(.*)'$/, "$1");
  };
  let section = "";
  let views = 0;
  for (const line of text.replace(/\r\n/g, "\n").split("\n")) {
    const type = /^\s*- type:\s*(\w+)/.exec(line);
    if (type && ++views > 1) break;
    if (type?.[1] === "cards") view.layout = "gallery";
    const extra = /^\s*foxnotes-layout:\s*(.+)$/.exec(line);
    if (extra) {
      view.layout = unquote(extra[1]);
      continue;
    }
    const key = /^\s*(order|sort|filters|properties|formulas):\s*$/.exec(line);
    if (key) {
      section = key[1];
      continue;
    }
    const item = /^\s*-\s+(?:property:\s*)?(.+)$/.exec(line);
    const dir = /^\s*direction:\s*(\w+)/.exec(line);
    if (section === "order" && item) {
      const col = unquote(item[1]).replace(/^note\./, "");
      if (col !== "file.name") view.cols.push(col);
    } else if (section === "sort" && item && !view.sort.key) {
      view.sort.key = unquote(item[1]).replace(/^note\./, "");
    } else if (section === "sort" && dir) {
      view.sort.ascending = dir[1].toUpperCase() !== "DESC";
    } else if (!/^\s+-/.test(line) && !/^\s{6,}/.test(line)) {
      section = "";
    }
  }
  if (view.sort.key === "file.name") view.sort.key = "";
  return view;
}

/** Board columns: rows grouped by one property's value, in sorted order; "" (no value) last. */
export function groupRows(rows: Row[], key: string): [string, Row[]][] {
  const groups = new Map<string, Row[]>();
  for (const r of rows) {
    const value = r.props[key] ?? "";
    groups.set(value, [...(groups.get(value) ?? []), r]);
  }
  return [...groups].sort(([a], [b]) =>
    !a || !b ? (a ? -1 : b ? 1 : 0) : a.localeCompare(b, undefined, { numeric: true }),
  );
}

/**
 * The vault path of a note's `cover:` image: `[[name.png]]`, `name.png` (beside the note) or
 * `folder/name.png` (from the vault root). Web addresses return null: covers stay offline.
 * shortcut: a bare name is looked for beside the note only, not anywhere in the vault like
 * Obsidian does; add a vault-wide lookup when attachments get their own index.
 */
export function coverPath(notePath: string, cover: string | undefined): string | null {
  const name = (cover ?? "")
    .trim()
    .replace(/^!?\[\[(.*?)(\|.*)?\]\]$/, "$1")
    .trim();
  if (!name || /^[a-z]+:\/\//i.test(name)) return null;
  if (name.includes("/")) return name.replace(/^\/+/, "");
  const folder = notePath.includes("/") ? notePath.slice(0, notePath.lastIndexOf("/") + 1) : "";
  return folder + name;
}

/** Properties whose every value is a date (`YYYY-MM-DD`, optionally followed by a time). */
export function dateColumns(rows: Row[], cols: string[]): string[] {
  const date = /^\d{4}-\d{2}-\d{2}([T ].*)?$/;
  return cols.filter((c) => {
    const values = rows.map((r) => r.props[c]).filter(Boolean);
    return values.length > 0 && values.every((v) => date.test(v));
  });
}

/** The 42 days (6 weeks, Monday first) shown for a month, as `YYYY-MM-DD`; `month` is 0-11. */
export function monthGrid(year: number, month: number): string[] {
  const first = new Date(year, month, 1);
  const back = (first.getDay() + 6) % 7;
  const two = (n: number) => String(n).padStart(2, "0");
  return Array.from({ length: 42 }, (_, i) => {
    const d = new Date(year, month, 1 - back + i);
    return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
  });
}
