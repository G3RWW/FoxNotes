// Fuzzy ranking for the quick switcher (uFuzzy, ~4 KB; TECH.md). Loaded with the switcher.
import uFuzzy from "@leeoniya/ufuzzy";

// intraMode 1 forgives one typo per word ("roadmpa" still finds "roadmap").
const fuzzy = new uFuzzy({ intraMode: 1 });

/** Indexes into `names`, best match first. An empty query keeps the given order. */
export function rank(names: string[], query: string, limit = 20): number[] {
  const q = query.trim();
  if (!q) return names.slice(0, limit).map((_, i) => i);
  const [idxs, info, order] = fuzzy.search(names, q, 1);
  if (!idxs) return [];
  if (info && order) return order.slice(0, limit).map((i) => info.idx[i]);
  return idxs.slice(0, limit);
}
