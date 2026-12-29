---
name: build-loop
description: One firing of the FoxNotes auto build. Run it as `/loop /build-loop`. Checks plan usage, then builds one small chunk of the next unfinished step in PROGRESS.md, merges it, and schedules the next firing.
---

# FoxNotes build loop: one firing

Run from the root of a FoxNotes checkout. Each firing:

1. **Handoff lock.** `git fetch origin`. Read `HANDOFF.md` on `origin/handoff` (if the branch exists). If its `Status:` is `active` and `PC:` is not this computer's name (`hostname`), another PC owns the build: do no work, stop the loop (ScheduleWakeup `stop: true`) and tell the owner to run `/handoff` on the other PC first, or `/pickup force` here.

2. **Usage.** Call `mcp__ccd_session_mgmt__get_usage`.
   - "Weekly · all models" `percentUsed` >= 40: stop the loop and report what was built and what is next.
   - "5-hour limit" `percentUsed` >= 60: do no work. ScheduleWakeup with `noop: true` for min(3600, seconds until `resetsAt` + 120).
   - If the tool is missing (for example in a cloud session), do one chunk only and stop the loop.

3. **One chunk.** Do ONE small chunk of the next unfinished item in PROGRESS.md "Next launch: build plan, in order" (steps 1–9). Follow CLAUDE.md, TECH.md, FEATURES.md and DESIGN.md, read from `origin/main`.
   - If `HANDOFF.md` names a work-in-progress branch, continue on it. Otherwise work in a git worktree on a new branch off `origin/main` named `build/<step>-<short-name>`.
   - The old scaffold is already ported (`src-tauri/src/vault.rs`, `src/editor/markdown-lite.ts`). Build on those; never copy a whole old scaffold back.
   - Routine code goes to `auto-model-router:router-sonnet` workers; hard parts (Android SAF, vault core, sync) to an Opus worker with `effort: "medium"` set on the Agent call. Never use a higher model or effort than Opus 5.6 medium: no Fable, no Opus at high, xhigh or max (owner, 2026-12-29). Verify their output yourself.

4. **Merge.** When the chunk builds and passes Biome and Vitest / `cargo test`: commit, push, open a PR, and merge it into main (owner approved merging on 2026-12-17). Update PROGRESS.md with what is done and what is next in the same PR. Run `npm run progress` so the README bars match FEATURES.md, and raise the `steps-done` number in README.md when a build step finishes. Also add a short lesson to `docs/learn/10-build-log.md` in the same PR, for an owner who is a beginner: what was built, which files to look at, and the one new idea it teaches, in plain words. If the chunk changes something an earlier chapter in `docs/learn/` describes as planned, update that chapter too. Then clear the WIP branch from `HANDOFF.md` on the `handoff` branch.

5. **Owner-only work.** Anything only the owner can do (installing the Android SDK/NDK or accepting licenses, connecting a phone, signing keys, the open decisions in FEATURES.md such as reading `.obsidian` or the sync method): record it under "Waiting on owner" in PROGRESS.md and move on to work that does not need it. If nothing is left that does not need it, stop the loop and report.

6. **Rules.** Never read or write a vault's `.obsidian` folder. Never touch `~/Documents/GlucoFace-key-backup`. Never force-push or rewrite main or `handoff`.

7. **Next firing.** ScheduleWakeup (`noop: false`) about 60–120 s later with the prompt `/loop /build-loop`.
