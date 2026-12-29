# FoxNotes build guide

What we build FoxNotes with, which versions, what to install, and which old or deprecated APIs to avoid. Read before writing app code. Researched on 2026-12-17 from official docs, crates.io, npm and release notes. Re-check versions when starting a new phase.

Items marked *(verify)* could not be confirmed from a primary source. Test them before relying on them.

## Performance budget

These are hard targets. FEATURES.md explains why.

| Measure | Windows 11 | Android |
| --- | --- | --- |
| Cold start to an editable note | < 1 s | < 1.5 s |
| First paint (no white flash) | < 300 ms | < 500 ms |
| Typing latency | < 16 ms per key | < 16 ms per key |
| Scrolling note list and editor | 60 fps | 60 fps |
| Idle CPU | ~0 % (no polling, no timers) | ~0 % |
| Memory, app + webview, 1,000-note vault | < 200 MB | < 150 MB |
| Installer | < 10 MB (NSIS) | < 15 MB (AAB download) |
| First JS load (gzip) | < 50 KB | < 50 KB |
| Editor chunk, lazy (gzip) | < 120 KB | < 120 KB |
| Index 1,000 notes, first open / cached | < 1 s / < 200 ms | < 3 s / < 300 ms |

How we meet them:
- Load only what the screen needs. The editor, Markdown reading view, YAML, graph, map, drawing, PSD writer and moodboard are each a lazy `import()`.
- Do no work while idle. Desktop watches files with `notify`. Android re-checks on resume. Reminders use the OS scheduler.
- Keep the vault index in Rust, cached on disk between launches. Update it incrementally: compare mtime and size, and hash only when they differ.
- Send little over IPC. Send paths and small JSON. Use `tauri::ipc::Response` for binary data and `ipc::Channel` for streams. Use events only for notifications.
- Animate only `transform` and `opacity`. Use `content-visibility: auto` on long lists. Decorate only CodeMirror's `visibleRanges`.
- Measure every release: startup time, bundle size (`vite build` report) and memory. A change that breaks the budget is a bug.

## Stack and versions

### Toolchain to install

| Tool | Version | Notes |
| --- | --- | --- |
| Rust | latest stable (1.100.x *(verify)*) | `rustup update`. Crates use edition 2024 with `rust-version = "1.94"`, the minimum for Tauri plugins. |
| Node.js | 24 LTS | Vite 8, Solid 2 and Vitest 5 need ≥ 22.12. |
| Tauri CLI | `@tauri-apps/cli` 2.13.x | Keep it on the same minor version as the `tauri` crate. |
| Windows | WebView2 Evergreen (built into Windows 11), MSVC Build Tools | Build with `CARGO_TARGET_DIR=C:/fn-target`, because the repo path is too long for the linker. Rust finds the MSVC linker itself; `cl` does not need to be on PATH. |
| Android | Android Studio (its bundled JBR as `JAVA_HOME`), SDK Platform 37 (what the generated project compiles with), Build-Tools, Platform-Tools, Command-line Tools, NDK 30, Gradle 9.9 (comes with the project) | Set `ANDROID_HOME`, `NDK_HOME` and `JAVA_HOME`, and turn on Windows Developer Mode (the build makes symbolic links). Test build: `npx tauri android build --debug --apk --target aarch64`. Keep 15 GB free. Install the rust targets `aarch64-linux-android armv7-linux-androideabi i686-linux-android x86_64-linux-android`. |

### App

| Part | Choice | Version |
| --- | --- | --- |
| Shell | Tauri 2 | `tauri` 2.13.x, `@tauri-apps/api` 2.13.x. Stay on 2.x; Tauri 3 is alpha. |
| UI | SolidJS **2** | `solid-js` 2.0.x, `@solidjs/web` 2.0.x, `@solidjs/vite-plugin` 3.0.x |
| Build | Vite 8 (Rolldown + Oxc) | 8.4.x |
| Language | TypeScript 7 (native) | 7.0.x |
| Fonts | Bundled with `@fontsource-variable/inter` 5.3, `@fontsource-variable/jetbrains-mono` 5.3, `@fontsource/doto` 5.3 (900 only) | The CSP blocks Google Fonts; files load only when used |
| Editor | CodeMirror 6 + `@lezer/markdown` (GFM), without `@codemirror/lang-markdown` | view 6.44.x, state 6.7.x, language 6.13.x, commands 6.11.x, autocomplete 6.20.x, search 6.7.x, @lezer/markdown 1.8.x |
| Lint and format | Biome | 2.6.x |
| Tests | Vitest 5 (unit), `cargo test` (Rust), `tauri-driver` (end to end) | Vitest 5.1.x |

Why Solid 2:
- New projects get it by default; `npm i solid-js` now installs 2.x.
- The scaffold is tiny, so migrating now is cheap.
- Starting on 1.9 would mean a forced migration later.

Solid 2 is four weeks old, so pin exact versions.

### Frontend libraries (all lazy-loaded except the first)

| Need | Use | Avoid |
| --- | --- | --- |
| Long lists | Our own windowing (scaffold), or `@solid-primitives/virtual` 1.1.x | `@tanstack/solid-virtual` (Solid 1 only) |
| Fuzzy switcher | uFuzzy 1.0.x (4 KB) in JS, or `nucleo` in Rust for big vaults | – |
| Frontmatter YAML | `yaml` 2.9.x with `parseDocument`, which keeps comments and order | anything that re-serialises the whole block |
| Dates | Native `Temporal` (WebView2 and Android WebView 144+), with `temporal-polyfill` for older Android WebViews | `moment` (maintenance only) |
| Daily-note file names | A small Moment-token formatter of our own (YYYY MM DD MMMM ddd [text]) | the `moment` package |
| Reading view | Render from the lezer tree we already load | markdown-it (41 KB) |
| PSD export and import | `ag-psd` 34.x (installed 34.2.8) in the webview; we supply the flattened composite ourselves | a Rust writer (none is maintained) |
| Maps | `maplibre-gl` 6.x + `pmtiles` 4.x (installed 6.22.0, 4.5.0), loaded only when Map view opens | tile.openstreetmap.org for offline or bulk use (forbidden) |

### Rust crates

| Need | Crate | Version |
| --- | --- | --- |
| File watching (desktop) | `notify` + `notify-debouncer-full` | 9.0 / 0.8 |
| Change hashing | `blake3` (only when mtime or size changed) | 1.8 |
| YAML in Rust, if needed | `serde-saphyr` | 3.1. Do not use `serde_yaml` (archived) or `serde_yaml_ng` (stale). |
| Fuzzy matching | `nucleo` | 0.5 |
| Full-text index | Start with a simple in-memory index; consider `tantivy` 0.27 only for vaults far above 10k notes | – |
| Encryption | `age` (passphrase / X25519), files `*.md.age` | 0.13 |
| Windows APIs (Hello) | `windows` + `windows-core`, same version | 0.101 |
| Screenshots: opening Windows' snipping tool, watching the clipboard (`snip.rs`). Import: old text encodings, renaming without replacing (`import.rs`). Calendar files: time zones by their Windows names (`ics.rs`) | `windows-sys`, Windows only | 0.101 |
| Clipboard pictures as PNG (`picture.rs`) | `png` | 0.18 |
| Export as a zip (`export.rs`), reading a Notion export (`notion.rs`) | `zip`, desktop only, default features off, only `deflate-flate2-zlib-rs` | 9.10. Streams, writes files over 4 GB (zip64), and its deflate is pure Rust |
| Notes as web pages in an export (`html.rs`), finding links and code in a Notion export (`notion.rs`) | `pulldown-cmark`, desktop only, default features off, only `html` | 0.13. Small, pure Rust, reads Obsidian's wikilinks, tables, tasks and footnotes, and hands over each piece so unsafe HTML and addresses can be stopped |
| A note as a PDF (`pdf.rs`): WebView2's own `PrintToPdf` | `webview2-com` and `windows` (default features off, only `Win32_Foundation`), Windows only | 0.39.1 and 0.62.2, the versions Tauri already brings in through `wry`. No PDF library needed. Update them only together with Tauri, because its WebView2 objects fit only the same version |
| Local time of files in a zip | `time` with `local-offset`, desktop only | 0.3. Tauri already brings it in |
| Repeating events in calendar files (`ics.rs`) | `rrule`, desktop only, default features off, with `chrono` and `chrono-tz` | 0.14.0. Repeat rules are hard to get right, and the crate is pure Rust. `chrono` and `chrono-tz` are there because its API uses their types; keep them at the versions it uses. `chrono` also gives the local time for the dates in notes (`dates.rs`), so it is not desktop only. FoxNotes reads the file itself, checks each rule first and sets its own limits, because a hostile rule could keep the crate busy for minutes. Adds 2.5 MB to the program (5.0 to 7.5 MB), because it brings a regex engine and the time zone data |
| Key storage on Windows | `keyring` 4.x *(verify Windows backend features)* or DPAPI | – |

### Tauri plugins

| Plugin | Version | Windows | Android | Use |
| --- | --- | --- | --- | --- |
| dialog | 2.9 | ✓ | ✓ | Folder and file pickers. The dialogs for export and import open from Rust, so the web view never supplies a path |
| fs | 2.8 | ✓ | app folders only | Desktop vault I/O, with the `watch` feature |
| store | 2.5 | ✓ | ✓ | FoxNotes' own settings |
| window-state | 2.5 | ✓ | – | Window size and position |
| single-instance | 2.5 | ✓ | – | A second start only brings the running window forward and passes on its `foxnotes://` link. First plugin, with the `deep-link` feature. From Rust only: no npm package or permission |
| global-shortcut | 2.4 | ✓ | – | Win+Alt+N quick capture. From Rust only: no npm package or permission |
| notification | 2.8 | ✓ (installed builds only) | ✓ | Reminders |
| clipboard-manager | 2.5 | ✓ | ✓ | "Paste clipboard" and "Screenshot" in quick capture. From Rust only (`read_clipboard`, `paste_picture`, `take_screenshot`): no npm package or permission |
| opener | 2.5+ | ✓ | ✓ | Open links and files. Replaces `shell.open`. |
| deep-link | 2.6 | ✓ | ✓ | `foxnotes://clip` links from the web clipper. From Rust only (`take_clip`, `clip_link_on`, `turn_on_clip_link`): no npm package or permission. The Windows installer registers the link; the app itself does so only on "Turn on" in Settings |
| biometric | 2.5 | – | ✓ | Locked notes on Android |
| updater | 2.14 | ✓ | – (Play Store) | Signed updates |
| `tauri-plugin-android-fs` (community) | 31.x | – | ✓ | The vault through the Storage Access Framework. Fallback: our own Kotlin plugin. |

## Architecture rules

- **Vault storage behind one trait.** A Rust `VaultStorage` trait with two backends:
  - `std::fs` on Windows.
  - Storage Access Framework on Android: the user picks a folder once, we keep the permission with `takePersistableUriPermission`, and read and write `content://` URIs.
  The rest of the app never sees paths or URIs directly.
- **Android has no file watching** on `content://`. Re-scan changed folders on resume and before every save; the conflict check covers the rest.
- **Commands are `async`** with owned arguments. Blocking file work goes in `tauri::async_runtime::spawn_blocking`. Never start a second Tokio runtime.
- **Saving:** write a temp file, then rename it over the note. Before writing, compare the baseline mtime and hash (see docs/obsidian-compatibility.md).
- **Capabilities:** a desktop file and a mobile file (`"platforms": ["android"]`), listing exact permissions. Set `build.removeUnusedCommands: true`.
- **Window start:** the window is created with `"visible": false` and `"backgroundColor": "#14110E"` in tauri.conf.json; `src/main.tsx` calls `getCurrentWindow().show()` after two animation frames. Checked on Windows 11 on 2026-12-17. `withGlobalTauri: false`.
- **CSP:** strict (`default-src 'self'`). `style-src 'unsafe-inline'` is allowed only because CodeMirror injects styles.
- **Release profile:** `codegen-units = 1`, `lto = true`, `opt-level = "s"`, `panic = "abort"`, `strip = true`.

## Platform notes

**Windows 11**
- Ship an NSIS per-user installer, with `webviewInstallMode` left at the default (download bootstrapper, 0 MB).
- Sign every release with the same certificate. Smart App Control blocks unsigned apps.
- Toast notifications only show from an installed build, not `tauri dev`.
- Windows Hello: `UserConsentVerifier` through the interop `RequestVerificationForWindowAsync(hwnd)`.
- The Windows calendar can be read without package identity, but nothing fills it since Mail and Calendar was retired. Events come from `.ics` files instead (`ics.rs`).

**Android**
- **SDK levels:** `targetSdk 36` is required by Google Play since 2026-08-31. Set `minSdkVersion` deliberately; Tauri's default is 24.
- **Edge-to-edge is enforced:** use CSS `env(safe-area-inset-*)` and handle the keyboard inset in the editor with `EditorView.cursorScrollMargin`.
- **Predictive back:** handle the back button through Tauri's back-button listener.
- **Large screens:** orientation locks are ignored on screens ≥ 600 dp, so layouts must adapt (the tablet page).
- **Reminders:** use inexact alarms or WorkManager. `USE_EXACT_ALARM` is not allowed for notes apps, and `SCHEDULE_EXACT_ALARM` is off by default.
- **Permissions:** `POST_NOTIFICATIONS` and `READ_CALENDAR` are runtime permissions, asked for in context.
- **Biometrics:** `BiometricPrompt` with `setAllowedAuthenticators`. `FingerprintManager` and `setDeviceCredentialAllowed` are deprecated.
- **Share target and widgets:** each needs a small Kotlin plugin (community options `tauri-plugin-mobile-sharetarget`, `tauri-plugin-widgets` *(verify maturity)*). Widgets read a cached snapshot and never start the webview.
- **Origin:** never change `androidTauriProtocolHostname` after release. It resets the webview's storage.

## File formats

- **Notes:** Obsidian-flavoured Markdown, which covers:
  - wikilinks, embeds and `^block-id`
  - callouts, `%%comments%%`, `==highlights==`, footnotes and tasks
- **Properties:** YAML frontmatter.
  - Types: text, list, number, checkbox, date (`YYYY-MM-DD`) and date & time (`YYYY-MM-DDTHH:MM:SS`).
  - Write `tags`, `aliases` and `cssclasses`, never the old singular names.
  - `created` and `updated` use date & time format in local time.
- **Bases (`.base`):** YAML with `filters`, `formulas`, `properties`, `summaries` and `views`.
  - View types: table, cards, list and kanban (Obsidian 1.14+), plus map (plugin).
  - Edit with a round-trip YAML layer so unknown keys survive.
  - Obsidian now has kanban, so use it for board views.
- **Canvas (`.canvas`):** JSON Canvas 1.0.
  - Nodes: text, file, link and group. Edges: from and to sides, ends, colour and label.
  - There is no rotation field, so picture rotation is a FoxNotes-only extra key *(verify Obsidian keeps unknown keys)*.
- **Drawings:**
  - PSD written by `ag-psd`, 8-bit RGB, top-level layers only, with the PNG flattened beside it. A locked layer is written as "Lock all" (`lspf`); a file with a lock on only a part of a layer is saved as a copy.
  - Read by `ag-psd` too, with `useImageData` so no pixel changes on the way. It drops what it doesn't know without an error, so `src/drawing/psd.ts` decides whether a file can be saved in place. Check that list again when `ag-psd` is updated.
  - Limits for opening: 200 MB, 8192 pixels on a side, 1 GB for all layers.
  - Safe blend modes: normal, multiply, screen, overlay, darken, lighten, soft light, hard light, difference.
- **Encrypted notes:** age format, `*.md.age`, so they can be opened with the standard `age` or `rage` tools.

## Deprecated or avoid

| Avoid | Use instead |
| --- | --- |
| `serde_yaml`, `serde_yaml_ng` | `serde-saphyr` or YAML in JS |
| Tauri `shell` plugin for opening links | `opener` plugin |
| Tauri `data_store_identifier` APIs, tray `iconAsTemplate`, `app.macOSPrivateApi`, `bundle.windows.nsis.minimumWebview2Version` | profile APIs; `bundle.windows.minimumWebview2Version` |
| `vite-plugin-solid` on Solid 2 | `@solidjs/vite-plugin` |
| Solid 1 APIs in new code: `classList`, `use:` directives, `createResource`, `Suspense`, `onMount`, `mergeProps` / `splitProps`, `batch` | `class={{…}}`, async memos with `<Loading>`, `onSettled`, `merge` / `omit` |
| `solid-js/web` import path | `@solidjs/web` |
| Vite `build.rollupOptions`, `esbuild` options, object `manualChunks` | `build.rolldownOptions`, `oxc`, `codeSplitting` |
| TypeScript `baseUrl`, `moduleResolution: node`, `esModuleInterop: false`, ES5 target | `moduleResolution: bundler`, `verbatimModuleSyntax`, ES2022+ |
| typescript-eslint under TS 7 | Biome |
| `@codemirror/lang-markdown` (pulls in HTML, CSS and JS parsers) | our `markdown-lite.ts` |
| `moment` | `Temporal` + our own token formatter |
| Exact alarms on Android | inexact alarms / WorkManager |
| Android `FingerprintManager` | `BiometricPrompt` |
| tile.openstreetmap.org for offline maps | PMTiles files |
| Rolling our own encryption format | age |

## Open technical questions

- Daily-note and link settings live in `.obsidian/daily-notes.json` and `app.json`. CLAUDE.md currently forbids reading `.obsidian/`, so for now FoxNotes asks for these in its own settings. Reading them read-only would match Obsidian automatically; the owner decides.
- SAF performance on a 2,000-note vault: listing speed and whether the community plugin covers listing and writing. If not, write our own Kotlin plugin.
- Whether Obsidian keeps unknown keys in `.base` and `.canvas` files.

## Sources

- Tauri:
  - https://v2.tauri.app (config, capabilities, size, calling Rust, plugins, prerequisites, Google Play, Windows installer and signing)
  - https://github.com/tauri-apps/tauri/releases
- Android:
  - https://developer.android.com/google/play/requirements/target-sdk
  - https://developer.android.com/about/versions/16/behavior-changes-16
  - https://developer.android.com/about/versions/14/changes/schedule-exact-alarms
  - https://developer.android.com/identity/sign-in/biometric-auth
- Windows:
  - https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution
  - https://learn.microsoft.com/en-us/uwp/api/windows.security.credentials.ui.userconsentverifier
- Frontend:
  - https://vite.dev/blog/announcing-vite8
  - https://vite.dev/guide/migration
  - https://devblogs.microsoft.com/typescript/announcing-typescript-7-0/
  - https://github.com/solidjs/solid/releases
  - https://codemirror.net/docs/ref/
- Obsidian and formats:
  - https://obsidian.md/help/obsidian-flavored-markdown
  - https://obsidian.md/help/properties
  - https://obsidian.md/help/bases/syntax
  - https://jsoncanvas.org/spec/1.0/
  - https://github.com/Agamnentzar/ag-psd
  - https://github.com/FiloSottile/age
- Maps:
  - https://operations.osmfoundation.org/policies/tiles/
  - https://docs.protomaps.com/pmtiles/
- Version numbers: crates.io and the npm registry, read 2026-12-17.
