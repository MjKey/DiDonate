# DiDonate Design System — Broadcast Desk / Studio Hardware

Built under **Hallmark** + **Impeccable** craft & dark-mode discipline: no purple-neon slop, no glassmorphism halos, no decorative filler. Every color and font flows from `:root` tokens.

## Palette & Surfaces

Dark theme built on elevation lightness (+3% steps) and crisp hairline borders instead of drop-shadow glow:

| Token | Value | Role |
| :--- | :--- | :--- |
| `--bg-canvas` | `#121014` | Primary studio canvas (never `#000`) |
| `--bg-surface` | `#1A171E` | Elevated cards and panels (lighter than canvas) |
| `--bg-surface-2` | `#221E28` | Wells, inputs, control groups |
| `--border-subtle` | `#2E2836` | Hairline container borders and horizontal rules |
| `--border-strong` | `#42394D` | Interactive control borders |
| `--ink-primary` | `#F3EEF6` | Primary text and headings (never `#fff`) |
| `--ink-secondary` | `#B5ABC0` | Secondary prose and descriptions |
| `--ink-muted` | `#827890` | Form captions and quiet metadata |
| `--accent` | `#F28B66` | Primary peach CTA and active indicator |
| `--accent-hover` | `#F79E7D` | Hover fill for primary buttons |
| `--accent-ink` | `#181214` | High-contrast text inside `--accent` controls |
| `--accent-soft` | `rgba(242, 139, 102, 0.12)` | Subtle active background tint |
| `--rose` | `#C95B8A` | Restrained secondary badge/tag tone |
| `--ok` | `#4EC496` | Positive confirmation and copied states |
| `--danger` | `#E56B7A` | Errors and destructive actions |

## Typography

- **Display (`--font-display`):** `Onest` (`500`, `600`, `700`), tracking `-0.025em` on headings.
- **Body (`--font-body`):** `Golos Text` (`400`, `500`, `600`), body measure capped around `65ch`.
- **Mono (`--font-mono`):** `JetBrains Mono` (`400`, `500`, `600`) with `tabular-nums`, reserved strictly for card numbers, transfer comments, and `/u/slug` paths.

## Non-Negotiable Floor

1. Every color and font comes from `:root` tokens.
2. No gradient text, no rainbow buttons, no `backdrop-blur` glass cards, no zero-offset colored box-shadows.
3. No floating particle constellations, dot grids, or decorative orbs.
4. No eyebrow pills above headings, no middle-dot metadata strings, no arrows glued onto link text, no decorative `01 / 02 / 03` section numbers.
5. No identical 4-card icon grids and no nested cards inside cards.
6. `overflow-x: clip` on `html` and `body`.
7. Instant `:focus-visible` outline (`2px solid var(--accent)`, offset `2px`) and `prefers-reduced-motion: reduce` support.
