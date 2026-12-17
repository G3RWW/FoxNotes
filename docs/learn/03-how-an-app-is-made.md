# 3. How an app is made

**What you'll learn:** the two halves of an app (frontend and backend), what the four languages in FoxNotes do, what compiling means, what packages are, and the difference between dev mode and a real build.

## Frontend and backend

Most apps have two halves.

- The **frontend** is what you see and touch: buttons, the note list, the text editor, colours. It reacts to you.
- The **backend** does the work behind the scenes: reading files from disk, saving, searching the notes.

Analogy: a restaurant. The frontend is the dining room and the menu. The backend is the kitchen. You order from the menu; the kitchen cooks. The dining room should not do the cooking.

In FoxNotes:

- Frontend: lives in the `src/` folder. Written in TypeScript, HTML and CSS.
- Backend: lives in the `src-tauri/` folder. Written in Rust.

(These folders do not exist on `main` yet. When build step 1 is made, they will be created. See PROGRESS.md.)

## The four languages

A **programming language** is a way to write instructions a computer can follow. Each has strict rules, like grammar.

| Language | What it does in FoxNotes |
| --- | --- |
| **HTML** | Describes the structure of a screen: this is a button, this is a list. |
| **CSS** | Describes how things look: colours, fonts, spacing. |
| **TypeScript** | Describes behaviour: what happens when you click, how the list updates. |
| **Rust** | The backend. Reads and writes files, keeps the index, talks to Windows and Android. |

HTML and CSS are not really "programming": they describe. TypeScript and Rust are programming languages.

**TypeScript** is **JavaScript** with types added. JavaScript is the language web pages use. A **type** says what kind of thing a value is: text, number, true/false. TypeScript checks types before the code runs and catches mistakes early. Browsers do not run TypeScript, so a tool converts it to JavaScript first.

**Rust** is a language known for speed and for catching mistakes before the program runs. It is stricter than TypeScript. That strictness is useful for code that handles your notes, because a bug there could lose data.

### A tiny taste of each

HTML:

```html
<button>Save</button>
```

A button that says "Save". `<button>` opens it and `</button>` closes it.

CSS:

```css
button {
  background: orange;
}
```

Every button gets an orange background. (The real app uses named colour tokens, see chapter 5.)

TypeScript:

```ts
const name: string = "Fox";
console.log("Hello " + name);
```

1. `const name` creates a named box that will not change.
2. `: string` says it holds text.
3. `= "Fox"` puts the text in.
4. `console.log(...)` prints a message, handy for finding bugs.

## Compiling

Computers run machine code, a long list of numbers. People write source code. A **compiler** translates one into the other.

- Rust is **compiled** ahead of time into a fast program. Compiling Rust takes a while, sometimes minutes the first time.
- TypeScript is converted to JavaScript, then **bundled**: many small files are joined and shrunk into a few files the web page loads. A tool called **Vite** does this.

The result of building is the app: an `.exe` on Windows, and an `.apk` / `.aab` on Android. (See TECH.md for the size targets.)

## Packages and dependencies

Nobody writes everything from scratch. Programmers share ready-made code as **packages** (also called **libraries** or **crates**). Your project's **dependencies** are the packages it uses.

Examples in FoxNotes: SolidJS (screens), CodeMirror (the text editor), `notify` (watching files for changes). TECH.md lists them all with versions.

Two package managers:

| For | Tool | List file | Download folder |
| --- | --- | --- | --- |
| TypeScript side | **npm** (comes with Node.js) | `package.json` | `node_modules/` |
| Rust side | **cargo** (comes with Rust) | `Cargo.toml` | `target/` |

- **Node.js** is a program that runs JavaScript outside a browser. Developer tools like Vite run on it.
- A **version** such as `2.13.1` has three numbers. Changing the first number may break things; the later ones are usually fixes. That is why TECH.md says to pin exact versions.
- `node_modules/` and `target/` are large and can be recreated, so git ignores them (they are listed in `.gitignore`).

You install the dependencies with:

```powershell
npm install
```

(Only when the app exists and tools are installed, see chapter 7.) Cargo downloads Rust crates by itself when you build.

## Dev mode vs build

- **Dev mode** (`npm run tauri dev` is the typical Tauri command, check TECH.md when step 1 is built): starts the app quickly and **reloads when you save a file**. Not optimised. For working on the app.
- **Build** (`npm run tauri build`): makes the final, small, fast installer. Slow. For releasing.

An analogy: dev mode is a rehearsal with the script in your hand. Build is the show.

`npm run <name>` runs a **script**: a shortcut defined in `package.json`. The names are the project's choice, so look inside `package.json` when it exists.

## Tests and checks

Two kinds of automatic checking exist in this project:

- **Tests** run small pieces of code and check the answer. **Vitest** tests the TypeScript, `cargo test` tests the Rust. The build loop only merges when they pass.
- **Biome** checks and formats code style, so all files look alike.

## Try it

When the repo is cloned, open `TECH.md` in a text editor. Find the table "App". For each row, say whether it belongs to the frontend or the backend. (Answer: Tauri is the shell that joins them. Solid, Vite, TypeScript, CodeMirror are frontend. Rust crates are backend.)

## Next

Next: [04 How Tauri works](04-how-tauri-works.md)
