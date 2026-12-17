# FoxNotes

A note-taking app that works on Obsidian vaults. Built with Tauri; Windows 11 and Android first.

## Before you start

- Read [FEATURES.md](FEATURES.md). It lists every feature, its status, the product decisions and the open questions. Don't re-derive or re-discuss anything it already settles.
- The UI design lives on the design canvas linked at the top of FEATURES.md. Read only the artboards the task needs.
- Read [DESIGN.md](DESIGN.md) before any design or UI work. It holds the two themes (Nature Fox, Space Fox), each in dark and light, and the colour tokens, type and spacing rules. Use token names, never raw colours.
- Read [TECH.md](TECH.md) before writing app code: stack, versions, performance budget, and deprecated APIs to avoid. Update it when a version or library choice changes.
- Read [PROGRESS.md](PROGRESS.md) for what was done last and what to do next. Update it at the end of each working session.

## Keep FEATURES.md current

Update FEATURES.md in the same change whenever you:
- add, design, build or drop a feature (move it to the right status: Designed, Planned, Dropped, or Built once code exists),
- make or change a product decision (add a row with the reason),
- answer or add an open question.

Edit the existing row rather than adding a duplicate, keep entries to one line, and update the "Last updated" date.

Update DESIGN.md in the same change whenever you change a theme, colour token, font or spacing rule.

## Rules that always apply

- Never read or write the vault's `.obsidian/` folder.
- Notes stay plain Markdown that Obsidian can open.
- Drawings: PSD working file + flattened PNG for Obsidian. Never convert raster images to vector.
- Copy Obsidian's ideas, not its code or look.
- Stay inside the performance budget in TECH.md: lazy-load heavy features, no idle work, animate only transform and opacity.
