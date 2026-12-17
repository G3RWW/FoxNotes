---
name: handoff
description: Stop the FoxNotes build loop on this PC and push everything to GitHub so the other PC can continue with /pickup. Use when the owner types /handoff or says they are switching PCs.
---

# Hand the build off to the other PC

Run from the root of a FoxNotes checkout.

1. **Stop the loop.** Call ScheduleWakeup with `stop: true`. If a worker agent is still running, wait for it to finish or stop it.

2. **Save work in progress.** If a `build/...` branch has uncommitted or unpushed work:
   - Commit it as-is with a message starting `WIP:` (it does not need to pass tests).
   - Push the branch. Never push to main directly and never force-push.

3. **Write HANDOFF.md** on the `handoff` branch (create it from `origin/main` if it does not exist; work in a separate worktree so the current checkout is untouched). Use exactly this shape:

   ```markdown
   # FoxNotes build handoff

   Status: free
   PC: <hostname of this PC>
   Updated: <ISO date and time>
   WIP branch: <branch name, or "none">

   ## Where the build is
   <step number and name from PROGRESS.md, and the chunk in progress>

   ## Next action
   <the exact next thing to do, in one or two lines>

   ## Notes
   <anything the next PC needs: failing test, half-done decision, waiting on owner>
   ```

   Commit and push the `handoff` branch (normal push, no force).

4. **Report** to the owner in two or three lines: what was pushed, the WIP branch, and "On the other PC, open the FoxNotes folder, pull, and type /pickup".
