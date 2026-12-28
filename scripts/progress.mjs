// Rewrites the progress bars in README.md from FEATURES.md. Run: npm run progress
// A feature counts as done when its status starts with "Built" and nothing in it is still
// Designed, Planned, "not yet" or waiting; half when it is partly built.
import { readFileSync, writeFileSync } from "node:fs";

const features = readFileSync("FEATURES.md", "utf8").replace(/\r\n/g, "\n");
let section = "";
const count = { built: 0, part: 0, todo: 0 };
for (const line of features.split("\n")) {
  if (line.startsWith("## ")) section = line.slice(3);
  const m = /^\| (.+?) \| (.+?) \|$/.exec(line);
  if (!m || m[1] === "Feature" || /Decision|Question|Reason|gaps/i.test(section)) continue;
  const status = m[2];
  if (!/Built|Designed|Planned/.test(status) || /^Dropped/.test(status)) continue;
  if (/^Built/.test(status) && !/Designed|Planned|not yet|wait/i.test(status)) count.built++;
  else if (/Built/.test(status)) count.part++;
  else count.todo++;
}
const total = count.built + count.part + count.todo;
if (total === 0) throw new Error("no feature rows found in FEATURES.md");

const bar = (done, of) => {
  const pct = Math.round((done / of) * 100);
  const filled = Math.round(pct / 5);
  return `${"█".repeat(filled)}${"░".repeat(20 - filled)} ${pct}%`;
};
const steps = readFileSync("README.md", "utf8").match(/<!-- steps-done: ([\d.]+) of (\d+) -->/);
if (!steps) throw new Error("README.md has no <!-- steps-done: N of M --> marker");
const block = [
  "<!-- progress:start -->",
  "```text",
  `Build plan  ${bar(Number(steps[1]), Number(steps[2]))}  (${steps[1]} of ${steps[2]} steps, Windows)`,
  `Features    ${bar(count.built + count.part / 2, total)}  (${count.built} built, ${count.part} partly, ${count.todo} to do)`,
  "```",
  "<!-- progress:end -->",
].join("\n");
const readme = readFileSync("README.md", "utf8").replace(/\r\n/g, "\n");
const next = readme.replace(/<!-- progress:start -->[\s\S]*?<!-- progress:end -->/, block);
if (next === readme && !readme.includes(block)) throw new Error("README.md has no progress markers");
writeFileSync("README.md", next);
console.log(block);
