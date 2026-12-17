# DiDonate Design System — Dark Studio & Circular Orb Nav

Built under **Hallmark** + **Impeccable** craft & dark-mode discipline. Every color and font flows strictly from `:root` tokens.

## Palette & Surfaces

| Token | Value | Role |
| :--- | :--- | :--- |
| `--bg-canvas` | `#0f0e13` | Primary dark studio canvas (never `#000`) |
| `--bg-surface` | `#181620` | Elevated cards and panels (+3% lightness over canvas) |
| `--bg-surface-2` | `#211e2b` | Tactile wells, inputs, recessed pills |
| `--bg-contrast` | `#242030` | Highlighted studio surface |
| `--border-subtle` | `#2e2a3b` | Hairline container borders and horizontal rules |
| `--border-strong` | `#433d54` | Secondary button and control borders |
| `--ink-primary` | `#f3eff8` | Primary text and headings (never `#fff`) |
| `--ink-secondary` | `#b8b0c6` | Body prose and descriptions |
| `--ink-muted` | `#857c96` | Form captions and quiet metadata |
| `--ink-on-dark` | `#f3eff8` | Text on dark elevated panels |
| `--accent` | `#f47153` | Fresh coral-peach primary CTA fill |
| `--accent-hover` | `#ff8569` | Hover fill for primary buttons |
| `--accent-ink` | `#161216` | High-contrast dark ink inside `--accent` controls (>7:1) |
| `--accent-soft` | `rgba(244, 113, 83, 0.14)` | Soft active tint |
| `--rose` | `#d95b96` | Restrained berry accent |
| `--ok` | `#4ec496` | Positive confirmation and copied states |
| `--danger` | `#e56b7a` | Errors and destructive actions |

## Typography & Navigation

- **Display (`--font-display`):** `Onest` (`500`, `600`, `700`), tracking `-0.025em` on headings.
- **Body (`--font-body`):** `Golos Text` (`400`, `500`, `600`), body measure around `65ch`.
- **Mono (`--font-mono`):** `JetBrains Mono` (`400`, `500`, `600`) with `tabular-nums`, reserved for card numbers, comments, and `/u/slug` paths.
- **Navigation (`FloatingOrbNav`):** Fixed top-left circular logo orb whose navigation buttons fan out horizontally.
