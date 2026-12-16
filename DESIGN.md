# FoxNotes style guide

The look and type every screen follows. Read this before designing or building any screen. Change it here first, then the screens.

Status: **agreed** on 2026-12-16. Colours below are proposed values, checked for text contrast (all text pairs pass WCAG AA, 4.5:1). Nature Fox light accent darkened from #B5540F to #A84E0E so it also passes on `surface-2`.

## Themes

FoxNotes has two themes. Each has a dark and a light mode, so there are four looks in total.

| Theme | Accent | Mood |
| --- | --- | --- |
| **Nature Fox** (default) | Orange | Warm, earthy |
| **Space Fox** | Purple | Cool, night sky |

The owner picks the theme and mode in Settings, and each device keeps its own choice unless synced.

## Colour tokens

Use token names in code and design, never raw hex values.

### Nature Fox, dark

| Token | Hex | Use |
| --- | --- | --- |
| `bg` | #14110E | App background |
| `surface` | #1E1A16 | Panels, cards, sheets |
| `surface-2` | #2A2420 | Hover, selected row, inputs |
| `text` | #F2ECE4 | Primary text |
| `text-muted` | #A89E92 | Labels, metadata |
| `accent` | #F28C3A | Buttons, links, selected state |
| `accent-text` | #14110E | Text on accent |
| `border` | #3A322B | Dividers and outlines |

### Nature Fox, light

| Token | Hex | Use |
| --- | --- | --- |
| `bg` | #FBF7F1 | App background |
| `surface` | #FFFFFF | Panels, cards, sheets |
| `surface-2` | #F1EAE0 | Hover, selected row, inputs |
| `text` | #1E1A16 | Primary text |
| `text-muted` | #6B6259 | Labels, metadata |
| `accent` | #A84E0E | Buttons, links, selected state |
| `accent-text` | #FFFFFF | Text on accent |
| `border` | #E0D6C8 | Dividers and outlines |

### Space Fox, dark

| Token | Hex | Use |
| --- | --- | --- |
| `bg` | #0E0B17 | App background |
| `surface` | #17132A | Panels, cards, sheets |
| `surface-2` | #231D3B | Hover, selected row, inputs |
| `text` | #ECE9F5 | Primary text |
| `text-muted` | #9A94AD | Labels, metadata |
| `accent` | #A98BFF | Buttons, links, selected state |
| `accent-text` | #0E0B17 | Text on accent |
| `border` | #332B4D | Dividers and outlines |

### Space Fox, light

| Token | Hex | Use |
| --- | --- | --- |
| `bg` | #F7F5FC | App background |
| `surface` | #FFFFFF | Panels, cards, sheets |
| `surface-2` | #ECE8F6 | Hover, selected row, inputs |
| `text` | #1B1726 | Primary text |
| `text-muted` | #6A6480 | Labels, metadata |
| `accent` | #5B34C9 | Buttons, links, selected state |
| `accent-text` | #FFFFFF | Text on accent |
| `border` | #D9D3E8 | Dividers and outlines |

### Status colours (same in all themes)

| Token | Use | Dark | Light |
| --- | --- | --- | --- |
| `danger` | Delete, errors | #FF7A70 | #B3261E |
| `success` | Saved, done | #7BD389 | #1E7A34 |

Danger is deliberately not the accent colour, so the accent never looks like a warning.

## Type

| Role | Font | Size and weight |
| --- | --- | --- |
| Logo | Doto | 900 weight, only on the app's own logo and splash |
| Short headings (section titles in Settings, empty-state headings) | Doto | 700 weight, 24–32px |
| Note titles | Inter | 600 weight, 28–40px |
| Body text | Inter | 400 weight, 16–17px, line height 1.7 |
| UI labels, buttons | Inter | 500 weight, 14–15px |
| Metadata, keys, counts, paths | JetBrains Mono | 400 weight, 12–13px, uppercase for labels |

Rules:
- Smallest text is 12px, on every device.
- Doto is never used for body text, labels or note titles.
- Use Inter on every platform. Don't use Segoe UI, so Windows screens match phone and web.

## Shape and spacing

- Base spacing unit: 4px. Use multiples: 4, 8, 12, 16, 24, 32, 48.
- Corners: 8px for cards and inputs, 12px for panels, full round for chips and round buttons.
- Touch targets: at least 44px on phone and tablet, 40px on desktop.
- Shadows: only on floating things (menus, sheets, pop-ups). Flat everywhere else.

## Motion

- Follow the reduce-motion setting: when it's on, drop slides and fades and keep only instant changes.
- Keep transitions under 250ms.

## Accessibility

- Text contrast at least 4.5:1, large text at least 3:1.
- Colour never carries meaning on its own (always pair it with a label or icon).
- Every icon-only button has a label for screen readers.

## Open

- Light and dark variants of the logo in each theme.
- Whether the picture placeholders and moodboard background change per theme.
- Icon set: pick one (outline style suggested) and use it everywhere.
