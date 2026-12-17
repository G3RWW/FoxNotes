# Learn to build FoxNotes

A beginner course for the owner of FoxNotes. It starts at "what is a terminal?" and ends with you being able to read the code, make a small change, and open a pull request.

## Who this is for

You have zero programming experience. You do not need any. Every new word is explained the first time it appears, and again in the [glossary](09-glossary.md).

You do not have to write the whole app. Claude builds it with an automatic loop. This course helps you understand what Claude builds, check it, and change small things yourself.

## Chapters

1. [Computer basics](01-computer-basics.md): files, folders, paths, the terminal, running a command, source code vs an app.
2. [Git and GitHub](02-git-and-github.md): save points, branches, pull requests, and how this repo uses them.
3. [How an app is made](03-how-an-app-is-made.md): frontend vs backend, the four languages, compiling, packages, dev vs build.
4. [How Tauri works](04-how-tauri-works.md): the core chapter. A Rust program, a web page in a window, and how they talk.
5. [The frontend: Solid and CodeMirror](05-the-frontend-solid-and-codemirror.md): screens, signals, the text editor, CSS and the fox colours.
6. [The backend: Rust and the vault](06-the-backend-rust-and-the-vault.md): basic Rust, safe paths, and saving without losing a note.
7. [Tools setup](07-tools-setup.md): what to install on Windows, and what each tool is for.
8. [Working with Claude](08-working-with-claude.md): the build loop, usage limits, /handoff and /pickup, reviewing a PR, making a small change.
9. [Glossary](09-glossary.md): every term, A to Z.
10. [Build log](10-build-log.md): a short lesson added after each build chunk.

## How to use it

- Read the chapters in order. Each one builds on the one before.
- Each chapter starts with "What you'll learn" and ends with a "Next" link. A chapter takes 10 to 20 minutes.
- Do the **Try it** boxes. They are safe: they only look at things or make a throwaway folder.
- If a word is unclear, look it up in the glossary or ask Claude: "Explain this file to me like I am a beginner."

## This course grows

The app is not built yet. Only the planning documents exist (see [Build log, step 0](10-build-log.md)). Where a chapter talks about code that does not exist yet, it says "when step N is built, this will be in `<file>`". The step numbers come from the build plan in [PROGRESS.md](../../PROGRESS.md).

After each chunk of the app is built, a new short lesson is added to the [Build log](10-build-log.md) (chapter 10 and on).

Next: [01 Computer basics](01-computer-basics.md)
