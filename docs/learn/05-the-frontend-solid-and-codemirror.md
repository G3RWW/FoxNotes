# 5. The frontend: Solid and CodeMirror

**What you'll learn:** what a UI framework does, how SolidJS keeps the screen in step with your data using signals, what CodeMirror is, and how CSS and the fox colour tokens style it all.

## What a UI framework does

Without a framework, you must update the page by hand: "the note title changed, so find the title element and change its text". That gets confusing quickly.

A **UI framework** (user interface framework) lets you describe the screen as a function of your data. When the data changes, the screen updates itself. FoxNotes uses **SolidJS** (version 2, see TECH.md).

## Components

A **component** is a reusable piece of screen: a button, a note row, the whole sidebar. It is a function that returns what to show. You build big screens by putting components inside components, like building blocks.

Solid files with screen code use the extension `.tsx` (TypeScript with HTML-like tags inside, called **JSX**).

## Signals

A **signal** is a box that holds a value and tells the screen when the value changes. Anything that reads the box is updated automatically when it changes.

A spreadsheet is a good analogy: if cell C1 is `=A1+B1`, changing A1 updates C1 without you doing anything. Signals work the same way.

A tiny counter:

```tsx
import { createSignal } from "solid-js";

function Counter() {
  const [count, setCount] = createSignal(0);

  return (
    <button onClick={() => setCount(count() + 1)}>
      Clicked {count()} times
    </button>
  );
}
```

Line by line:

1. `import { createSignal } from "solid-js"` brings in the tool that makes a signal.
2. `function Counter()` is a component.
3. `createSignal(0)` makes a box holding `0`. It gives back two things: `count` (a function that reads the box) and `setCount` (a function that changes it). `const [count, setCount] = ...` names them.
4. `<button ...>` is the HTML button.
5. `onClick={() => setCount(count() + 1)}` says: when clicked, read the count, add one, store it.
6. `{count()}` shows the current value in the text. Note the parentheses: you **call** `count()` to read it. This is how Solid knows this spot depends on the signal.

Only the text that shows `count()` is updated on a click. Solid does not rebuild the whole screen. That is a big reason it is fast, which matters for the performance budget in TECH.md.

(This is the basic `createSignal` form, which Solid 2 still has. TECH.md lists Solid 1 features that were replaced in Solid 2, like `createResource`, `Suspense`, `onMount`, `classList`. Do not use those in new code, see TECH.md "Deprecated or avoid".)

### Try it

You cannot run this yet (the app does not exist). Instead, read the counter again and answer: what would happen if you wrote `{count}` without the parentheses? (It would show the function, not the number, and would not update.)

## Showing data: lists and conditions

Typical needs, in Solid:

- A list of notes: Solid has a `<For each={notes()}>` tag that makes one row per note.
- Show something only sometimes: `<Show when={isOpen()}>`.

These are imported from `solid-js`. In Solid 2, the web-specific parts (like `render`, which puts your app into the page) come from `@solidjs/web`, not the old `solid-js/web` (TECH.md). When step 1 is built, `src/index.tsx` or similar will start the app (check that file then).

## CodeMirror, the text editor

Typing into a plain text box gives you no colour, no shortcuts, and poor behaviour with large text. **CodeMirror 6** is a library that gives you a proper editor inside a web page. FoxNotes uses it for editing notes. It supplies:

- cursor and selection, undo and redo,
- fast handling of long notes (it only draws what is on screen),
- ways to colour Markdown: `# Heading` big and bold, `**bold**` bold, links coloured.

CodeMirror splits into small parts so you load only what you need:

- **state**: the text and the selection, as data.
- **view**: draws the state on screen.
- **language**: understands a language's grammar.
- **commands**, **autocomplete**, **search**: extra abilities.

The grammar for Markdown comes from `@lezer/markdown`. **Lezer** is the parser CodeMirror uses: it reads text and builds a tree of "this is a heading, this is a list item".

TECH.md says not to use the usual `@codemirror/lang-markdown` package, because it drags in HTML, CSS and JavaScript parsers (about 170 KB when compressed) that notes do not need. Instead the project has its own small file. This is the real code, now in [`src/editor/markdown-lite.ts`](../../src/editor/markdown-lite.ts):

```ts
import { Language, LanguageSupport, defineLanguageFacet } from "@codemirror/language";
import { parser, GFM } from "@lezer/markdown";

const data = defineLanguageFacet({ commentTokens: { block: { open: "<!--", close: "-->" } } });

const markdownLanguage = new Language(data, parser.configure(GFM), [], "markdown");

export function markdown(): LanguageSupport {
  return new LanguageSupport(markdownLanguage);
}
```

Line by line:

1. Import the two CodeMirror language tools.
2. Import the Markdown parser, and `GFM`, an extension adding GitHub-style Markdown: tables, task lists, strikethrough. Obsidian notes use these.
3. `defineLanguageFacet(...)` records a setting: block comments in Markdown are written `<!-- ... -->`.
4. `new Language(...)` builds the language from the parser. `parser.configure(GFM)` turns on the GFM extras.
5. `export function markdown()` is the function the rest of the app calls to get this language and give it to the editor.

Why this matters: it is a small example of the project's main habit, **keep it small and fast**. The editor is also **lazy-loaded**: TECH.md says it loads only when you open a note, so the first screen stays tiny (first JS load under 50 KB compressed).

When step 3 ("Editor loop") is built, the editor will be in a file under `src/` (check PROGRESS.md and the build log).

## CSS and the fox colours

**CSS** controls appearance. A **rule** picks things and sets properties:

```css
.note-title {
  font-size: 32px;
  color: var(--text);
}
```

1. `.note-title` picks every element with the class `note-title`.
2. `font-size: 32px;` sets the size.
3. `color: var(--text);` uses a **CSS variable**. `var(--text)` means "whatever value the variable `--text` holds right now".

CSS variables are how themes work. DESIGN.md defines **colour tokens**: names for the roles that colours play, such as `bg`, `surface`, `text`, `text-muted`, `accent`, `border`. Each theme gives each token a value:

| Token | Nature Fox dark | Space Fox dark |
| --- | --- | --- |
| `bg` | #14110E | #0E0B17 |
| `accent` | #F28C3A | #A98BFF |

(Values are from DESIGN.md; check it for all of them, including the light modes.)

The code only ever names the token, `var(--accent)`. To switch theme, the app swaps which values the variables hold. No other code changes. That is why DESIGN.md says: **use token names, never raw colours**.

Other rules to know from DESIGN.md and TECH.md:

- Fonts: Inter for text and titles, Doto only for the logo and short headings, JetBrains Mono for metadata.
- Spacing comes in multiples of 4px.
- Animate only `transform` and `opacity`. Those are cheap for the computer; animating others makes things stutter.
- Respect the system's reduce-motion setting.

### Try it

Open DESIGN.md. Find the token `danger`. Why is it not the same as the accent colour? (DESIGN.md: so the accent never looks like a warning.)

## Where this will live

Per PROGRESS.md: build step 1 creates the project; step 3 builds the editor and the theme tokens ("Nature Fox dark first"). Their files will be named in the [build log](10-build-log.md) as they land.

## Next

Next: [06 The backend: Rust and the vault](06-the-backend-rust-and-the-vault.md)
