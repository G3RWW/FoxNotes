import { expect, it } from "vitest";
import { groupTasks } from "./group";

it("groups tasks by due date", () => {
  const item = (text: string, due: string | null) => ({
    path: "a.md",
    task: { line: 1, text, due },
  });
  const groups = groupTasks(
    [
      item("late", "2026-12-01"),
      item("now", "2026-12-18"),
      item("soon", "2026-12-20"),
      item("whenever", null),
    ],
    "2026-12-18",
  );
  expect(groups.map((g) => [g.name, g.items.map((i) => i.task.text)])).toEqual([
    ["Overdue", ["late"]],
    ["Today", ["now"]],
    ["Upcoming", ["soon"]],
    ["No date", ["whenever"]],
  ]);
});
