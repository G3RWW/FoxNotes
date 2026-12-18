import type { Task } from "../vault";

export type Item = { path: string; task: Task };
export const GROUPS = ["Overdue", "Today", "Upcoming", "No date"] as const;

/** Split tasks by due date against `today` (YYYY-MM-DD); keeps the given order inside a group. */
export function groupTasks(items: Item[], today: string) {
  const groups = new Map<(typeof GROUPS)[number], Item[]>(GROUPS.map((g) => [g, []]));
  for (const item of items) {
    const due = item.task.due;
    const g = !due ? "No date" : due < today ? "Overdue" : due === today ? "Today" : "Upcoming";
    groups.get(g)?.push(item);
  }
  return GROUPS.map((name) => ({ name, items: groups.get(name) ?? [] })).filter(
    (g) => g.items.length,
  );
}
