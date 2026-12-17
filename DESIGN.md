# DiDonate Design System — Porcelain Studio & Circular Orb Nav

Built under **Hallmark** + **Impeccable** craft discipline in a fresh, sunlit light-porcelain studio palette. Every color and font flows strictly from `:root` tokens.

## Palette & Surfaces

| Token | Value | Role |
| :--- | :--- | :--- |
| `--bg-canvas` | `#f7f7fa` | Primary airy porcelain canvas |
| `--bg-surface` | `#ffffff` | Elevated cards and panels |
| `--bg-surface-2` | `#efedf5` | Tactile wells, inputs, recessed pills |
| `--bg-contrast` | `#16141e` | Bold dark studio-ink band and orb menu frame |
| `--border-subtle` | `#e4e1ed` | Hairline container borders and horizontal rules |
| `--border-strong` | `#cdc7dc` | Secondary button and control borders |
| `--ink-primary` | `#16141e` | Primary text and headings |
| `--ink-secondary` | `#4e4960` | Body prose and descriptions |
| `--ink-muted` | `#756f87` | Form captions and quiet metadata |
| `--ink-on-dark` | `#f7f6fb` | High-contrast ink inside `--bg-contrast` surfaces |
| `--accent` | `#e64e32` | Coral-peach primary CTA fill (≥4.6:1 with white ink) |
| `--accent-hover` | `#d13e23` | Hover fill for primary buttons |
| `--accent-ink` | `#ffffff` | Text inside `--accent` controls |
| `--accent-soft` | `rgba(230, 78, 50, 0.10)` | Soft active tint |
| `--rose` | `#d93f87` | Restrained berry accent |
| `--ok` | `#0d9668` | Positive confirmation and copied states |
| `--danger` | `#d9384e` | Errors and destructive actions |

## Typography & Navigation

- **Display (`--font-display`):** `Onest` (`500`, `600`, `700`), tracking `-0.025em` on headings.
- **Body (`--font-body`):** `Golos Text` (`400`, `500`, `600`), body measure around `65ch`.
- **Mono (`--font-mono`):** `JetBrains Mono` (`400`, `500`, `600`) with `tabular-nums`, reserved for card numbers, comments, and `/u/slug` paths.
- **Navigation (`FloatingOrbNav`):** Replaces the full-width top header with a fixed top-left circular logo orb whose navigation buttons fan out horizontally.
