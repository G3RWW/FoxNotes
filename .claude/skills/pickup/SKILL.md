---
name: pickup
description: Continue the FoxNotes build loop on this PC after /handoff on the other one. Pulls the latest state from GitHub, claims the build, and starts /loop /build-loop. Use when the owner types /pickup, or /pickup force.
---

# Pick the build up on this PC

Run from the root of a FoxNotes checkout. If there is no checkout yet, clone `G3RWW/FoxNotes` first and work from it.

1. **Pull.** `git fetch origin`, then fast-forward `main` (`git pull --ff-only` on main; never reset or discard local changes; if main has local changes, stop and ask the owner).

2. **Read the handoff.** Read `HANDOFF.md` from `origin/handoff`.
   - If there is none, the build starts fresh from PROGRESS.md.
   - If `Status:` is `active` and `PC:` is another computer, that PC did not hand off. Stop and tell the owner to run `/handoff` there, unless they typed `/pickup force`.

3. **Check out the work.** If `WIP branch:` names a branch, check it out in a worktree. Tell the owner in one line which step and chunk the build is on and what the next action is.

4. **Claim it.** On the `handoff` branch set `Status: active`, `PC: <this hostname>`, `Updated: <now>`. Commit and push (normal push, no force).

5. **Check the toolchain** quickly (`node -v`, `cargo -V`). If something TECH.md needs is missing, list it for the owner and ask before installing anything.

6. **Start the loop** by invoking the loop skill with `/build-loop` (that is, `/loop /build-loop`).
