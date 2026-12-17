# 8. Working with Claude

**What you'll learn:** how the automatic build loop works and when it pauses, how to switch PCs with `/handoff` and `/pickup`, how to review a PR on GitHub, how to ask Claude to explain a file, and how to make a tiny change yourself.

## The auto build loop

Claude builds FoxNotes in a loop. You start it with:

```
/loop /build-loop
```

`/loop` repeats a task. `/build-loop` is a **skill**: a saved set of instructions in `.claude/skills/build-loop/SKILL.md`. Each time it runs ("one firing"), it does this:

1. **Handoff check.** Is another PC currently building? If so, do nothing and stop.
2. **Usage check.** Look at how much of your Claude usage has been spent (below).
3. **One chunk.** Build one small piece of the next unfinished step in the plan in PROGRESS.md.
4. **Merge.** When it builds and the tests and Biome checks pass, commit, push, open a PR and merge it into main. PROGRESS.md is updated in the same PR.
5. **Owner-only work.** If something needs you (install the Android SDK, plug in a phone, make a decision from FEATURES.md), it writes it under "Waiting on owner" in PROGRESS.md and moves on to other work.
6. **Schedule the next firing** about one to two minutes later.

Safety rules it follows: never touch a vault's `.obsidian/` folder, never force-push, never rewrite main or `handoff`.

## Usage limits

Claude plans have limits. The loop reads your usage and stops itself early so it never uses everything:

- **5-hour limit at 60% used:** it does no work and waits, up to an hour at a time, until the window resets.
- **Weekly limit (all models) at 60% used:** it stops the loop and reports what was built and what is next.

These numbers are in the skill file, so you can change them there if you want a different cap. You can check your own usage in the Claude app.

## Switching PCs: /handoff and /pickup

You use two PCs, but never at the same time. Only one should run the loop, or the two would build the same thing and collide. Two commands move the work:

**On the PC you are leaving, type `/handoff`:**

1. It stops the loop.
2. It saves any unfinished work on a `build/...` branch as a commit starting with `WIP:` and pushes it.
3. It writes `HANDOFF.md` on the `handoff` branch: which PC, the branch with unfinished work, where the build is, and the exact next action.

**On the other PC, open the FoxNotes folder and type `/pickup`:**

1. It pulls the latest state.
2. It reads `HANDOFF.md`. If the other PC never handed off, it stops and tells you, unless you type `/pickup force`.
3. It checks out the unfinished branch, and claims the build by writing `Status: active` and this PC's name.
4. It checks that tools such as `node` and `cargo` are installed and asks before installing anything.
5. It starts the loop again.

Think of passing a baton. `HANDOFF.md` is the note that goes with it.

## Reviewing a PR on GitHub

You do not have to read code to review. Open the repo on GitHub, click **Pull requests**, and open one.

1. Read the **title and description**: what was built and why.
2. Open the **Files changed** tab. Green lines were added, red lines removed. You can click a line and ask a question in a comment.
3. Look for the checks. A green tick means tests passed.
4. If something looks wrong, leave a comment. If it is fine, it can be merged (the loop does this for its own PRs, since you approved that on 2026-12-17).

Useful questions to ask in a PR or in chat:

- "What does this change do, in plain words?"
- "Which file should I read first?"
- "What could go wrong with this?"

From the terminal you can list PRs with:

```powershell
gh pr list
gh pr view 12
```

(`12` is a PR number. These only read.)

## Ask Claude to explain a file

Claude is a good tutor for this repo. Try prompts like:

- "Explain `src-tauri/src/lib.rs` to me line by line. I'm a beginner."
- "I don't understand the word 'trait'. Explain it using FoxNotes as the example."
- "Add a lesson to docs/learn/10-build-log.md for what you just built."

It helps to name the file, name the exact lines that confuse you, and say your level.

## Make a tiny change yourself

A safe first change is to fix a typo in a document. Use a branch so main is never touched.

```powershell
cd ~\Documents\FoxNotes
git switch main
git pull
git switch -c docs/my-first-fix
```

1. Go to the repo folder.
2. Switch to `main`, and get the latest.
3. Make and move to a new branch named `docs/my-first-fix`.

Now open a file (for example `docs\learn\README.md`) in a text editor, fix the typo, and save. Then:

```powershell
git status
git diff
```

`git status` lists the changed file. `git diff` shows exactly which lines changed (press `q` to leave). Check it is what you meant. Then:

```powershell
git add docs/learn/README.md
git commit -m "Fix typo in learn README"
git push -u origin docs/my-first-fix
gh pr create --fill
```

1. `git add` chooses what goes in the save point.
2. `git commit -m` makes the save point with a message.
3. `git push -u origin docs/my-first-fix` uploads the branch. `-u` links your local branch to the remote one.
4. `gh pr create --fill` opens a PR, using your commit message for the title.

Then open the PR on GitHub and look at "Files changed". You have made a change.

If you get stuck, do not try random fixes. Run `git status` and show Claude the output. Nothing is lost until it is committed and pushed, and even then it can be undone.

Tips:

- Keep one idea per branch.
- Do not commit to `main` directly.
- Do not run commands you do not understand that contain `--force`, `reset --hard` or `rm`/`Remove-Item -Recurse`. Ask first.
- Do not edit while the loop is building a chunk on the same file: wait or use `/handoff`.

## Next

Next: [09 Glossary](09-glossary.md)
