# 2. Git and GitHub

**What you'll learn:** what git and GitHub are, the words commit, branch, pull request and merge, how to copy the FoxNotes repo to your PC, and how this project uses these ideas.

## The problem git solves

Imagine writing a long document. You want to try a big change but keep the old version safe. You might save copies: `Notes-v2`, `Notes-final`, `Notes-final-REAL`. That gets messy fast.

**Git** is a program that does this properly. It keeps the full history of a folder. Think of **save points in a video game**: you can go back to any earlier one, and you can see what changed between them.

A folder that git is tracking is called a **repository**, or **repo**. FoxNotes is one repo.

## Commits

A **commit** is one save point. It records which files changed and a short message about why. Example message: `Add note list`.

Commits are cheap, so there are many. Each one has an ID, a long string of letters and numbers like `81ac4d1`.

## Branches

A **branch** is a separate line of save points. Think of a parallel universe: you can try something there without touching the main story.

The main line in this repo is called **main**. It should always work. New work happens on other branches, and only joins main when it is ready.

Why: if a change breaks something, main is still fine. Two people (or two PCs) can work on different branches at the same time.

## GitHub

**GitHub** is a website that stores git repos online. It is a backup, and a meeting place: everyone can see the repo from anywhere. Git is the tool; GitHub is the place on the internet. The FoxNotes repo is at `G3RWW/FoxNotes` and it is **private**, so only you (and tools you log in) can see it.

Your PC has a **local** copy. GitHub has the **remote** copy, usually named **origin**.

## Moving work around

| Word | What it does |
| --- | --- |
| **clone** | Download a repo from GitHub to your PC for the first time. |
| **fetch** | Ask GitHub what is new, without changing your files. |
| **pull** | Fetch, then bring the new commits into your current branch. |
| **push** | Upload your commits to GitHub. |

## Pull requests and merging

A **pull request**, or **PR**, is a proposal: "Please add the commits from my branch into main." On GitHub a PR shows exactly which lines changed, in green (added) and red (removed). Someone reviews it, and then it is **merged**: its commits become part of main.

Why not just push to main? A PR is a pause for checking. It gives you a clear list of what changed and a place to say "no".

## How FoxNotes uses this

- **One chunk per PR.** The build loop (chapter 8) builds one small piece of the app, checks it, opens a PR and merges it into main. You can read the history as a list of small steps.
- **Branch names.** Build work goes on branches named `build/<step>-<short-name>`, for example `build/1-scaffold` (an illustration; the real names come from the loop). This course lives on a `docs/...` branch.
- **The `handoff` branch.** You use two PCs, but only one should build at a time. A branch named `handoff` holds one file, `HANDOFF.md`. It says which PC is building, which branch has unfinished work, and what to do next. `/handoff` writes it and `/pickup` reads it. Chapter 8 explains these.
- **Rules.** The build never force-pushes (overwrites history) and never rewrites main or `handoff`.

## Try it: clone the repo

First check git is installed:

```powershell
git --version
```

If it is missing, install "Git for Windows" from git-scm.com, then reopen PowerShell.

To clone from a private repo you need to be logged in to GitHub. The easiest way is the GitHub command-line tool, `gh`:

```powershell
gh auth status
```

If it says you are logged in, continue. If not, run `gh auth login` and follow the prompts. Then:

```powershell
cd ~\Documents
gh repo clone G3RWW/FoxNotes
cd FoxNotes
```

Line by line:

1. `cd ~\Documents` goes to your Documents folder. (`~` means your home folder.)
2. `gh repo clone G3RWW/FoxNotes` downloads the repo into a new folder called `FoxNotes`.
3. `cd FoxNotes` goes into it.

The plain-git version is `git clone https://github.com/G3RWW/FoxNotes.git`. Git may then ask you to log in.

One warning from TECH.md: the repo path must be short, because the Windows linker fails on very long paths. Use a short location such as `C:\fn` if building later. (Check TECH.md for the current advice.)

## Try it: look at the history

These commands only read.

```powershell
git status
git log --oneline -10
git branch -a
```

- `git status` shows the current branch and any changed files.
- `git log --oneline -10` shows the last 10 commits, one line each.
- `git branch -a` lists all branches, local and remote.

Press `q` if the screen shows a `:` or `(END)`: it is a pager, and `q` leaves it.

## The commands you will use most

```powershell
git status        # what changed?
git pull          # get the latest
git switch -c my-change   # make a new branch and move to it
git add .         # mark all changed files for the next commit
git commit -m "Fix a typo"   # make the save point
git push -u origin my-change # upload the branch
```

Do not run these yet. Chapter 8 walks through them with a real small change. A `#` starts a comment: the computer ignores the rest of the line.

## Next

Next: [03 How an app is made](03-how-an-app-is-made.md)
