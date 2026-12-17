# 10. Build log

**What you'll learn:** what has been built so far and the one new idea each step teaches. This chapter grows: Claude adds a short entry after each build chunk.

## How entries work

After each chunk of the app is built and merged, a short lesson is added here. Each entry has:

- **What was built:** one or two lines.
- **Files:** which files were added or changed.
- **The one new idea:** a single concept the chunk teaches.
- **Look at this file:** a pointer to the best file to open and read.

Newest entries go at the bottom. Read from the top to follow the app being made step by step.

## Step 0: planning

**What was built:** nothing runs yet. Four planning documents exist, plus a design canvas of screens.

**Files:**

- [`TECH.md`](../../TECH.md): the stack, versions, performance budget, architecture rules, and APIs to avoid. Researched on 2026-12-17.
- [`FEATURES.md`](../../FEATURES.md): every feature with its status (Designed, Planned, Dropped), the product decisions with reasons, and open questions.
- [`DESIGN.md`](../../DESIGN.md): the two themes (Nature Fox and Space Fox, each dark and light), colour tokens, type, spacing, motion and accessibility rules.
- [`PROGRESS.md`](../../PROGRESS.md): what was done and the build plan in nine steps. Also the "Switching PCs" rules.
- Also: `CLAUDE.md` (rules for Claude), `docs/obsidian-compatibility.md` and `docs/dates-journal-calendar.md` (how notes stay Obsidian-compatible, and the plan for dates and journal), and `reference/old-scaffold/` (old Rust and TypeScript code to reuse).

**Why design and research came first:**

- The owner's priority is an app that opens fast and feels smooth. That is easier to guarantee when the budget is written down before the first line of code (TECH.md).
- Screens designed first mean the build can follow a clear picture, so Claude does not have to guess and redo.
- Researching versions first avoids using old or deprecated tools (TECH.md "Deprecated or avoid"). For example, Solid 2 replaced several Solid 1 features, and `serde_yaml` is archived.
- Writing decisions down (FEATURES.md) means they are not argued again in every session.
- The owner chose to skip three throwaway proof tests (pen pressure, PSD round-trip, `.base` in Obsidian). Each is checked when its feature is built.

**The one new idea:** plan before you build. A document is cheaper to change than code.

**Look at this file:** open [`PROGRESS.md`](../../PROGRESS.md) and read "Next launch: build plan, in order". That is the list of steps, and the next entries in this log follow it:

1. Fresh project on the current stack
2. Vault core
3. Editor loop
4. Find and navigate
5. Daily notes and Journal
6. First-launch tutorial, settings
7. Views
8. Heavier features
9. Web build and release

## Step 1: fresh project (not built yet)

The first real entry will land here after build step 1. It will point to the Tauri config, the first Rust command, and the first Solid component, and connect them to chapters 4 to 6.

## Next

Back to the [course start](README.md).
