# 9. Glossary

**What you'll learn:** quick meanings for every term used in this course, A to Z. Come back here whenever a word is unclear.

**Try it:** pick three terms you are unsure about and explain each out loud in your own words. Then check against the entry.

## A

- **Absolute path:** a full address starting from the drive, such as `C:\Users\you\file.md`.
- **Android WebView:** the web page viewer built into Android. Tauri uses it on phones.
- **Argument:** the value you give a command or function to act on.
- **Async:** code that can wait for something slow (a file, the network) without freezing everything else.
- **Atomic save:** saving that either fully happens or not at all, done by writing a temp file and renaming it.
- **Attribute (Rust):** a label like `#[tauri::command]` placed above code to give it a special role.

## B

- **Backend:** the part that does the work behind the scenes. In FoxNotes it is the Rust program.
- **Biome:** a tool that checks and formats code so all files look alike.
- **Branch:** a separate line of commits, used to work without touching main.
- **Build:** turning source code into a runnable app. Also called compiling.
- **Bundle:** many source files joined and shrunk into a few files for the web page.

## C

- **Capability:** a JSON file that lists which permissions a window has.
- **Cargo:** Rust's package manager and build tool.
- **Clone:** download a repo from GitHub to your PC.
- **CodeMirror:** the library that gives FoxNotes its text editor.
- **Commit:** one save point in git, with a message.
- **Command (Tauri):** a Rust function marked `#[tauri::command]` that the frontend can call.
- **Command (terminal):** a line of text that tells the computer to do one thing.
- **Compiler:** a program that turns source code into machine code.
- **Component:** a reusable piece of screen, written as a function.
- **Conflict check:** comparing a file's saved time and hash before writing, so changes made elsewhere are not overwritten.
- **CSP (Content Security Policy):** a rule list for what a web page may load.
- **CSS:** the language that controls how things look.
- **Crate:** a Rust package.

## D

- **Dependency:** a package your project uses.
- **Dev mode:** running the app so it reloads when you save a file. For working, not releasing.
- **Directory:** another word for folder.

## E

- **Electron:** another app framework. It ships a whole browser inside each app, so apps are bigger than Tauri apps.
- **Environment variable:** a named setting that programs can read, such as `JAVA_HOME`.
- **Event:** a named announcement sent from one half of the app to the other.
- **Extension (file):** the letters after the last dot in a file name.

## F

- **Fetch:** ask GitHub what is new without changing your files.
- **File:** a named piece of stored information.
- **Folder:** a container for files and other folders.
- **Framework:** a ready-made base that you build an app on.
- **Frontend:** the part you see and touch. In FoxNotes it is a web page in the window.
- **Frontmatter:** a block of YAML settings at the top of a note, between `---` lines.
- **Function:** a named piece of code that does one job.

## G

- **GFM:** GitHub Flavored Markdown. Adds tables, task lists and strikethrough to Markdown.
- **Git:** the program that keeps the history of a folder.
- **GitHub:** the website that stores git repos online.

## H

- **Handoff:** passing the build from one PC to the other, with `/handoff` and `/pickup`.
- **Hash:** a short fingerprint of a file's contents. If the contents change, the hash changes.
- **Hidden file:** by convention, one whose name starts with a dot.
- **HTML:** the language that describes the structure of a page.

## I

- **Identifier (Tauri):** a unique ID for the app, set in `tauri.conf.json`.
- **IPC:** inter-process communication. The messages between frontend and backend.
- **Invoke:** the TypeScript function that calls a Rust command.

## J

- **JavaScript:** the language web pages run. TypeScript is turned into it.
- **JSON:** a simple text format for data, with `{ "name": "value" }` pairs.
- **JSX / TSX:** HTML-like tags written inside JavaScript / TypeScript. FoxNotes screen files end in `.tsx`.

## L

- **Lazy loading:** loading a feature only when it is first needed, to keep startup fast.
- **Lezer:** the parser CodeMirror uses to understand text structure.
- **Library:** a package of ready-made code. Another word for package.
- **Linker:** the tool that joins compiled pieces into the final program.

## M

- **Main:** the main branch. It should always work.
- **Markdown:** a plain text way to write formatted notes, with `# Heading`, `**bold**` and so on. Notes are `.md` files.
- **Merge:** bring the commits of one branch into another.

## N

- **Node.js:** a program that runs JavaScript outside a browser. Developer tools run on it.
- **npm:** the package manager that comes with Node.js.
- **NDK:** Native Development Kit. Lets Rust be compiled for Android.

## O

- **Obsidian:** a note app that stores notes as Markdown files in a vault. FoxNotes reads the same files.
- **Option (command):** a flag such as `--version` that changes how a command behaves.
- **Option (Rust):** a value that is either something or nothing.
- **Origin:** the usual name for the GitHub copy of a repo.

## P

- **Package:** ready-made code shared for others to use.
- **Path:** the address of a file or folder.
- **Path traversal:** an attack that uses `..` to reach files outside the allowed folder.
- **Payload:** the data that comes with an event.
- **Permission (Tauri):** a named right, such as letting the dialog plugin open a folder picker.
- **Plugin (Tauri):** an add-on that gives the app an extra ability, such as file dialogs.
- **PowerShell:** the program in the Windows terminal that runs your commands.
- **Program:** a file of instructions the computer can run.
- **Prompt:** the line in the terminal that waits for your command.
- **Pull:** fetch, then bring new commits into your branch.
- **Pull request (PR):** a proposal to merge a branch into main, with a view of the changes.
- **Push:** upload your commits to GitHub.

## R

- **Relative path:** an address starting from where you are, such as `Ideas/Fox.md`.
- **Remote:** the copy of a repo on GitHub.
- **Repo (repository):** a folder tracked by git.
- **Result (Rust):** a value that is either `Ok` with the answer or `Err` with an error.
- **Rust:** the language of FoxNotes' backend. Fast and strict.
- **rustup:** the tool that installs and updates Rust.

## S

- **SAF (Storage Access Framework):** Android's way to let an app use a folder the user picked.
- **SDK:** Software Development Kit. A bundle of tools for one platform.
- **Signal (Solid):** a box holding a value that updates the screen when it changes.
- **Skill (Claude):** a saved set of instructions in `.claude/skills/`, such as `/build-loop`.
- **SolidJS:** the UI framework used for FoxNotes screens.
- **Source code:** the text files that people write. A build turns them into an app.
- **Struct (Rust):** a group of named values.
- **Symlink:** a shortcut file that points to another place.

## T

- **Tauri:** the framework that joins a Rust program to a web page in a window.
- **Terminal:** a window where you type commands.
- **Test:** a small piece of code that checks another piece gives the right answer.
- **Token (design):** a name for a colour's role, such as `bg` or `accent`.
- **Trait (Rust):** a list of abilities that different types can each provide.
- **TypeScript:** JavaScript with types added, which catches mistakes early.
- **Type:** the kind of a value: text, number, true or false.

## U

- **URI:** an address for a thing, such as `content://...` on Android.

## V

- **Vault:** the folder of notes that FoxNotes and Obsidian open.
- **VaultStorage:** the planned Rust trait that hides how notes are read and written on Windows vs Android.
- **Version:** the numbers that identify a release, such as `2.13.1`.
- **Vite:** the tool that bundles and serves the frontend.
- **Vitest:** the tool that runs the TypeScript tests.

## W

- **WebView:** the system component that shows a web page inside an app window.
- **WebView2:** the Windows WebView, made by Microsoft and built into Windows 11.
- **Wikilink:** a link to another note written `[[Note name]]`.
- **Worktree (git):** an extra working folder for another branch of the same repo, so you can work on two branches at once.

## Y

- **YAML:** a simple text format for settings, used in note frontmatter.

## Next

Next: [10 Build log](10-build-log.md)
