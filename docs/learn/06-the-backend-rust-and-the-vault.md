# 6. The backend: Rust and the vault

**What you'll learn:** just enough Rust to read the code, then two real safety ideas from the old scaffold: path rules (a note can never escape the vault) and atomic save (a crash never corrupts a note). Also why storage sits behind a `VaultStorage` idea.

The code here is quoted from the first scaffold. Build step 1 ported it into [`src-tauri/src/vault.rs`](../../src-tauri/src/vault.rs), which differs a little: it lists folders with the standard library instead of `walkdir`, flushes the temp file to disk before the rename, and has no Tauri commands yet (they come with step 2).

## Rust basics, only what we need

### Functions and types

```rust
fn add(a: i32, b: i32) -> i32 {
    a + b
}
```

1. `fn` starts a function. `add` is its name.
2. `a: i32` means the input `a` is a whole number (`i32` is a 32-bit integer).
3. `-> i32` says it gives back a whole number.
4. The last line, `a + b`, has no semicolon. That means "this is the value I return".

Common types:

- `String`: text that the program owns and can change.
- `&str`: a borrowed view of some text. The `&` means "borrow, do not take".
- `bool`: true or false.
- `Vec<T>`: a growing list of `T`, for example `Vec<NoteEntry>`.
- `PathBuf` / `Path`: a file path (owned / borrowed).

### Variables

```rust
let name = "Fox";        // cannot be changed
let mut count = 0;       // `mut` means it can change
count += 1;
```

Rust values are fixed unless you say `mut`. This stops accidental changes.

### Structs

A **struct** groups named values. From the file:

```rust
#[derive(Serialize)]
pub struct NoteEntry {
    path: String,
    name: String,
}
```

A `NoteEntry` has a path and a name. `#[derive(Serialize)]` asks Rust to write code that turns a `NoteEntry` into JSON, so it can be sent to the frontend through `invoke`.

### Result: handling errors

Many things can fail: a file may not exist. Rust does not hide this. A function that can fail returns a **Result**:

```rust
Result<String, String>
```

It is either `Ok(some text)` or `Err(an error message)`. Think of a parcel that is either the item or a "could not deliver" note. The code must deal with both before it can use the item.

Three shortcuts you will see:

- `?` at the end of an expression: "if this is an error, return that error from my function now; if it is fine, unwrap the value and continue".
- `.map_err(|e| e.to_string())`: change the error into a text message.
- `.ok_or("invalid path")?`: turn "nothing" (`None`) into an error.

Rust also has `Option`, meaning "a value or nothing", used for things like "the parent folder, if there is one".

### Tests

A function marked `#[test]` is a test. `cargo test` runs them all. `assert!(x)` fails the test if `x` is false. The file ends with tests for the path rules and for saving.

## The vault and why paths need rules

A **vault** is the user's folder of notes. The frontend asks the backend for notes by path, such as `Projects/Roadmap.md`. What if something asks for `../../Windows/system.ini`, or for `.obsidian/workspace.json`? The `..` climbs out of the vault. This is called **path traversal**, a classic security bug.

FoxNotes' rule from CLAUDE.md: never read or write the `.obsidian/` folder; notes stay plain Markdown. So every read and write goes through one function, `resolve`, that turns a relative path into a full path, or refuses.

```rust
fn resolve(vault: &str, path: &str) -> Result<PathBuf, String> {
    let rel = Path::new(path);
    if path.is_empty() || rel.is_absolute() {
        return Err("invalid path".into());
    }
```

1. `resolve` takes the vault folder and the relative note path.
2. `Path::new(path)` treats the text as a path.
3. If the path is empty or absolute (like `C:/Windows/x.md`), refuse. `.into()` turns the message into a `String`.

```rust
    let all_visible_normal = rel.components().all(|c| match c {
        Component::Normal(s) => !is_hidden(s),
        _ => false,
    });
    if !all_visible_normal {
        return Err("invalid path".into());
    }
```

1. A path is a list of **components** (the pieces between slashes).
2. `.all(...)` checks every piece.
3. `Component::Normal(s)` is a normal name like `Projects`. It is allowed only if it is not hidden (`is_hidden` checks for a leading dot).
4. `_ => false` means any other kind of piece, such as `..` (parent), `.` or a drive letter, is refused.

So `../outside.md` and `.obsidian/x.md` both fail here.

```rust
    let is_md = rel.extension().and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("md")) == Some(true);
    if !is_md {
        return Err("only .md notes can be opened".into());
    }
```

Only files ending in `.md` (any capital letters) are allowed. A picture `image.png` is refused.

```rust
    let root = fs::canonicalize(vault).map_err(|e| e.to_string())?;
    let full = root.join(rel);
    // ... find the folder that exists ...
    let canon = fs::canonicalize(&anchor).map_err(|e| e.to_string())?;
    if !canon.starts_with(&root) {
        return Err("path escapes vault".into());
    }
    Ok(full)
}
```

1. `canonicalize` finds the **real** path: it resolves shortcuts (**symlinks**) and `..`.
2. The code joins the vault root and the relative path.
3. It canonicalizes the existing folder that the note lives in (the note may not exist yet if we are creating it).
4. `starts_with(&root)` checks that the real location is still inside the vault. A symlink inside the vault that points outside would be caught here.
5. If all checks pass, return the full path.

The tests show the rules in action:

```rust
assert!(resolve(vs, "Note.md").is_ok());
assert!(resolve(vs, "../outside.md").is_err());
assert!(resolve(vs, ".obsidian/workspace.json").is_err());
assert!(resolve(vs, "notes..v2.md").is_ok());
```

The last one is a thoughtful edge case: `notes..v2.md` has two dots in the file name, but no `..` component, so it is fine. Tests like this protect the rule from future mistakes.

### Try it

Read the test `path_rules` in [`src-tauri/src/vault.rs`](../../src-tauri/src/vault.rs). For each line, say before looking at the answer whether it should pass (`is_ok`) or fail (`is_err`) and why.

## Atomic save: never lose a note

Writing a file takes time. If the power fails or the app crashes halfway, a half-written note is destroyed. The old content is gone and the new content is incomplete.

The fix is an **atomic** save: it either fully happens or does not happen at all. The recipe:

1. Write the new text to a **temporary file** beside the note.
2. **Rename** the temporary file over the real note. A rename is one quick step that the operating system does in one go.

Analogy: do not erase the page and rewrite it in place. Write the new page on a fresh sheet, and only when it is complete, swap the sheets.

```rust
#[tauri::command]
fn write_note(vault: String, path: String, content: String) -> Result<(), String> {
    let full = resolve(&vault, &path)?;
    let dir = full.parent().ok_or("invalid path")?;
    let file_name = full.file_name().ok_or("invalid path")?.to_string_lossy();
    let tmp = dir.join(format!(".{file_name}.foxnotes.tmp"));
    fs::write(&tmp, content).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &full).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })
}
```

Line by line:

1. It is a command the frontend can call. It returns `Result<(), String>`: `()` means "nothing to return on success".
2. `resolve(...)?` checks the path first. If it is bad, stop with the error.
3. `full.parent()` is the folder the note is in. `file_name()` is the note's name. `ok_or(...)?` turns a missing value into an error.
4. `tmp` is the temporary file name: the same folder, a leading dot and the note name, plus `.foxnotes.tmp`. The dot hides it. It is in the same folder because a rename within the same disk is atomic.
5. `fs::write(&tmp, content)` writes the new text into the temporary file. If this fails or the app crashes here, the real note is untouched.
6. `fs::rename(&tmp, &full)` swaps it in. If that fails, the temporary file is deleted (`remove_file`) and the error is returned. `let _ =` means "ignore the result of deleting".

The old scaffold's test `write_then_read_and_list` saves twice, reads the note back and checks that the second text won.

TECH.md adds a rule on top: before writing, compare the baseline modified time and hash of the file with what we last read (a **conflict check**), so a change made by Obsidian or a sync tool is not overwritten blindly. That check is not in the old scaffold. It will be added in build step 3 ("conflict detection before every save"). See `docs/obsidian-compatibility.md`.

TECH.md also says commands should be `async`, with blocking file work run on a worker thread (`spawn_blocking`). The old scaffold's commands are plain `fn`, so the rebuilt version will change this. This is an example of why the code is ported, not copied.

## Windows files vs Android: the VaultStorage idea

On Windows, a vault is a normal folder, and Rust reads and writes it with `std::fs`, as above.

Android is different. Apps cannot freely read any folder. Instead the user picks a folder once, and Android grants a lasting permission through the **Storage Access Framework (SAF)**. Files are then not paths like `C:\...` but addresses like `content://...` (called **URIs**), and you read and write them through Android's own interface.

If every part of the app dealt with both worlds, the code would be a mess. TECH.md's rule solves it:

> Vault storage behind one trait.

A **trait** in Rust is a list of abilities: "anything that can do these things". A `VaultStorage` trait would list actions such as list notes, read, and write. Then there are two implementations:

- one that uses `std::fs` (Windows),
- one that uses SAF (Android).

The rest of the app asks `VaultStorage` and never sees paths or URIs. Analogy: a power plug adapter. The laptop has one plug; the adapter deals with each country's socket.

Per PROGRESS.md this is build step 2, "Vault core". The speed of SAF on a 2,000-note vault must be measured first. When it is built, it will be in `src-tauri/` (check the build log for the file).

Another consequence: Android cannot watch files for changes, so the app re-scans when you come back to it and before every save.

## Next

Next: [07 Tools setup](07-tools-setup.md)
