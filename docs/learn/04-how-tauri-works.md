# 4. How Tauri works

**What you'll learn:** what Tauri is, why FoxNotes uses it, how the two halves (TypeScript and Rust) talk through `invoke` and events, and how permissions keep the app safe. This is the most important chapter.

## What Tauri is

**Tauri** is a framework for making desktop and phone apps. A **framework** is a ready-made base that you build on, so you do not start from nothing.

A Tauri app is two things joined together:

1. A **Rust program** (the backend). It starts first, opens a native window, and can use the computer: files, notifications and so on.
2. A **web page** (the frontend) shown inside that window. It is built with HTML, CSS and TypeScript, like a website, but it ships inside the app and does not need the internet.

Something has to draw the web page. Tauri does not bring its own browser. It uses the one already in the system, called a **WebView**:

- Windows: **WebView2**, made by Microsoft and built into Windows 11.
- Android: **Android WebView**, which is part of Android.

The app window is basically a frame around a WebView, and the Rust program is the engine behind it.

## Why this is light compared to Electron

**Electron** is another well-known framework (VS Code and Obsidian are built with it). Electron packs a whole copy of the Chrome browser and Node.js into every app. That adds roughly a hundred megabytes and uses a lot of memory.

Tauri skips that copy and uses the browser the system already has. So the installer is small and memory use is low. TECH.md sets the goal: an installer under 10 MB on Windows, and under 200 MB of memory with a 1,000-note vault. That matters here because the owner wants the app to open fast and feel smooth.

The trade-off: the WebView differs a little on each system, so the app must be tested on both Windows and Android.

## The two halves and how they talk

The frontend runs inside the WebView. The backend is a normal Rust program. They are separate, like two people in different rooms. They talk through messages, called **IPC** (inter-process communication).

```
  Frontend (TypeScript, in the WebView)
        |   invoke("read_note", {...})    ^  returns the answer
        v                                 |
  Backend (Rust, a #[tauri::command] function)
        |   emit("note-changed", ...)  --->  frontend listens
```

There are two directions:

- **Frontend asks, backend answers:** the frontend calls `invoke`, which runs a **command** (a Rust function marked for this) and returns its result. Like ordering at a counter: you ask, you wait, you get the answer.
- **Backend tells the frontend:** the backend sends an **event** (a named announcement), and the frontend **listens** for it. Like a doorbell. FoxNotes will use events for things like "a file changed on disk". TECH.md says: send little over IPC, small paths and JSON, and use events only for notifications.

### A small example

This is a simplified command that reads a note. It is for learning. The real one (chapter 6) first checks the path is safe.

**Rust** (a file in `src-tauri/src/`; when build step 1 is built, see `src-tauri/src/lib.rs`):

```rust
#[tauri::command]
fn read_note(vault: String, path: String) -> Result<String, String> {
    let full = std::path::Path::new(&vault).join(&path);
    std::fs::read_to_string(full).map_err(|e| e.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![read_note])
        .run(tauri::generate_context!())
        .expect("error while running the app");
}
```

Line by line:

1. `#[tauri::command]` is an **attribute**: a label on the next function. It tells Tauri "the frontend may call this".
2. `fn read_note(vault: String, path: String)` defines a function named `read_note` that takes two pieces of text.
3. `-> Result<String, String>` says what it gives back: either the note text (success) or an error message (failure). Chapter 6 explains `Result`.
4. `Path::new(&vault).join(&path)` builds the full path by joining the vault folder and the note's relative path. **This short example is not safe:** a path like `../../secret.txt` would step outside the vault. The real app checks every path first (chapter 6, "path rules").
5. `std::fs::read_to_string(full)` reads the whole file as text. It might fail (file missing), so it also returns a `Result`.
6. `.map_err(|e| e.to_string())` turns a failure into a plain text message the frontend can show.
7. `pub fn run()` starts the app. `tauri::Builder::default()` begins setting it up.
8. `.invoke_handler(tauri::generate_handler![read_note])` registers `read_note` in the list of commands the frontend may call. A command that is not in this list cannot be called.
9. `.run(tauri::generate_context!())` opens the window using the settings in `tauri.conf.json`.
10. `.expect("...")` stops with that message if starting fails.

**TypeScript** (a file in `src/`):

```ts
import { invoke } from "@tauri-apps/api/core";

async function openNote(vault: string, path: string): Promise<string> {
  const text = await invoke<string>("read_note", { vault, path });
  return text;
}
```

Line by line:

1. `import { invoke } from "@tauri-apps/api/core"` brings in the `invoke` function from the Tauri package. This is the Tauri 2 import path.
2. `async function` marks a function that waits for slow things. `Promise<string>` means "will give you text later".
3. `await invoke<string>("read_note", { vault, path })` calls the Rust command by its name `"read_note"`. The object `{ vault, path }` holds the arguments. `<string>` says the answer is text. `await` pauses until the answer arrives.
4. `return text` hands it back.

Two rules to remember:

- The name in `invoke` must match the Rust function name exactly.
- Argument names must match too. Rust uses `snake_case` (`note_path`) while TypeScript writes `camelCase` (`notePath`); Tauri converts between them by default. Single-word names like `vault` need no conversion.

If the Rust function returns an error, `invoke` throws an error in TypeScript. You catch it with `try { ... } catch (e) { ... }`.

### Events, the other direction

Rust sends:

```rust
use tauri::Emitter;

#[tauri::command]
fn announce(app: tauri::AppHandle) {
    app.emit("note-changed", "Projects/Roadmap.md").unwrap();
}
```

TypeScript listens:

```ts
import { listen } from "@tauri-apps/api/event";

const stop = await listen<string>("note-changed", (event) => {
  console.log("Changed:", event.payload);
});
```

- `AppHandle` is a handle to the running app that Tauri passes in for you.
- `emit(name, payload)` broadcasts an event. The **payload** is the data that rides along.
- `listen` runs your function each time that event arrives. It returns a function (`stop` here) that you call to stop listening.

This is a sketch of the pattern. How FoxNotes will actually watch files and send events is in TECH.md ("File watching": desktop uses `notify`; Android has no watching and re-scans on resume).

## Plugins

Tauri's core is small. Extra abilities come as **plugins**: separate packages with a Rust half and a TypeScript half. Examples from TECH.md:

- **dialog**: the "pick a folder" window, used to choose the vault.
- **fs**: file access from the frontend (desktop).
- **store**: saves FoxNotes' own settings.
- **notification**: reminders.
- **opener**: opens links and files.

TECH.md has the full table, with versions and which work on Android. Each plugin is added to `Cargo.toml` and `package.json`, registered in Rust with `.plugin(...)`, and given permission to run (next section).

## Capabilities and permissions

A web page can be dangerous: if a bad script ever ran in the window, it could try to read your files. Tauri's answer is **deny by default**. The frontend can do nothing risky unless you say so.

You say so in **capability** files: small JSON files in `src-tauri/capabilities/`. A capability lists which **permissions** a window gets. A permission is a named right, like "the dialog plugin may open a folder picker".

```json
{
  "identifier": "default",
  "description": "What the main window may do",
  "windows": ["main"],
  "permissions": ["core:default", "dialog:default"]
}
```

1. `identifier` is the capability's name.
2. `windows` says which windows it applies to. `main` is the main window.
3. `permissions` is the list of rights. `core:default` is the basic set; `dialog:default` allows the dialog plugin.

For FoxNotes, TECH.md says to use one file for desktop and one for mobile (`"platforms": ["android"]`) listing exact permissions, and to set `build.removeUnusedCommands: true`, which drops commands the app never calls. The principle: **give the app only what it needs**. The window can only touch what the capability allows, and Rust code checks paths again (chapter 6).

The exact permission names to be used are decided when each feature is built (check TECH.md and the plugin docs then).

## The config file: `tauri.conf.json`

`src-tauri/tauri.conf.json` is the settings file for the whole app. It holds things like:

- the app's name and **identifier** (a unique ID like `com.something.foxnotes`),
- how to start the frontend in dev mode and where the built frontend files are,
- window settings: size, title, whether it starts hidden,
- the **CSP** (Content Security Policy): a rule list of what the page may load. TECH.md asks for a strict one, `default-src 'self'`, meaning "only load things that come from the app itself",
- bundle settings: the Windows installer type (NSIS) and Android options.

TECH.md also says to create the window hidden with a dark background and show it once the UI has painted, to avoid a white flash at start (check TECH.md for the exact config keys, they are marked "verify").

Do not guess keys. When step 1 is built, open the real file and read the comments in TECH.md next to it.

## The folders

When build step 1 is done, the repo will look roughly like this (check PROGRESS.md for the current state):

```
FoxNotes/
  src/              the frontend: TypeScript, CSS, screens
  src-tauri/        the backend and Tauri settings
    src/            Rust code
    capabilities/   permission files (JSON)
    Cargo.toml      Rust dependencies
    tauri.conf.json app settings
  index.html        the page the WebView first loads
  package.json      TypeScript dependencies and scripts
  vite.config.ts    Vite settings
  docs/             plans and this course
```

This matches the standard Tauri 2 layout. It is a picture of the plan, not of what exists today.

## Desktop and mobile builds

Tauri 2 builds for desktop (Windows) and mobile (Android) from the same code.

- On Windows, the Rust program is the app's `.exe`.
- On Android, the Rust code is compiled into a library, and a thin Android app loads it. The code reaches it through a function marked with `#[cfg_attr(mobile, tauri::mobile_entry_point)]`. That line is in [`src-tauri/src/lib.rs`](../../src-tauri/src/lib.rs). It means "on mobile, start here".
- Some plugins exist only on desktop (window-state, global-shortcut). TECH.md has a Windows and Android column.
- Android has its own file rules (chapter 6, VaultStorage).

Building for Android needs extra tools (chapter 7). The first Android build was made on 2026-12-29.

## Try it

The old scaffold was removed once it was ported (build step 1). To see it, run `git show df0834b:reference/old-scaffold/vault-lib.rs` in the FoxNotes folder. Find:

1. every line with `#[tauri::command]`. How many commands are there? (Three: `list_notes`, `read_note`, `write_note`.)
2. the line with `generate_handler!`. Notice it lists the same three names.

## Next

Next: [05 The frontend: Solid and CodeMirror](05-the-frontend-solid-and-codemirror.md)
